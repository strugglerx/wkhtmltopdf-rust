use std::collections::HashMap;
use std::sync::Arc;

use anyhow::{Context, Result, anyhow};
use krilla::action::LinkAction;
use krilla::annotation::{LinkAnnotation as KrillaLinkAnnotation, Target};
use krilla::color::rgb;
use krilla::destination::XyzDestination;
use krilla::geom::{PathBuilder, Point, Rect, Size, Transform};
use krilla::image::Image as KrillaImage;
use krilla::metadata::Metadata;
use krilla::num::NormalizedF32;
use krilla::outline::Outline;
use krilla::page::PageSettings;
use krilla::paint::{
    Fill, FillRule, LineCap, LinearGradient, SpreadMethod, Stop, Stroke, StrokeDash,
};
use krilla::surface::Surface;
use krilla::text::{GlyphId, KrillaGlyph};
use krilla::{Data, Document};
use krilla_svg::{SurfaceExt, SvgSettings};
use tracing::warn;

use crate::engine::fonts::KrillaFontCache;
use crate::engine::gradient::css_gradient_endpoints;
use crate::engine::images::compute_image_draw_rect;
use crate::engine::overlay::{paint_paging_seal, paint_stamp, paint_watermark};
use crate::engine::{
    BorderStyle, ChromeBand, ComposedPage, DisplayItem, DocumentOverlays, GradientStop,
    ImageFormat, LinkTarget, PaginatedDocument, PdfMetadata, RenderOptions, Rgba, ShapedGlyph,
};

/// Cubic Bezier control point constant for quarter-circle rounded rectangle arcs.
const KAPPA: f32 = 0.552_284_8;

fn to_krilla_glyph(g: &ShapedGlyph, font_size_pt: f32) -> KrillaGlyph {
    let inv_size = if font_size_pt > 0.001 {
        1.0 / font_size_pt
    } else {
        0.0
    };
    KrillaGlyph::new(
        GlyphId::new(g.id),
        g.x_advance * inv_size,
        g.x_offset * inv_size,
        -g.y_offset * inv_size,
        0.0,
        g.text_range.clone(),
        None,
    )
}

/// Pure Krilla vector PDF backend for a single [`PaginatedDocument`].
pub fn render_to_pdf(paginated: &PaginatedDocument, options: &RenderOptions) -> Result<Vec<u8>> {
    let pages: Vec<ComposedPage> = paginated
        .pages
        .iter()
        .map(|slice| ComposedPage {
            items: paginated.items.clone(),
            slice: slice.clone(),
            options: options.clone(),
            header: None,
            footer: None,
            allow_overlays: true,
        })
        .collect();
    render_document_to_pdf_with_metadata(
        &pages,
        None,
        &DocumentOverlays::default(),
        &options.metadata,
    )
}

/// Renders an assembled multi-segment document into ONE `krilla::Document` with shared font
/// caching, optional PDF Outline bookmarks, and enterprise overlays.
pub fn render_document_to_pdf(
    pages: &[ComposedPage],
    outline: Option<Outline>,
    overlays: &DocumentOverlays,
) -> Result<Vec<u8>> {
    render_document_to_pdf_with_metadata(pages, outline, overlays, &PdfMetadata::default())
}

/// Renders an assembled multi-segment document with optional PDF document metadata
/// (`/Title`, `/Author`, `/Subject`).
pub fn render_document_to_pdf_with_metadata(
    pages: &[ComposedPage],
    outline: Option<Outline>,
    overlays: &DocumentOverlays,
    metadata: &PdfMetadata,
) -> Result<Vec<u8>> {
    let mut pdf = Document::new();
    let mut krilla_meta = Metadata::new()
        .creator("wkrs".to_string())
        .producer("wkhtmltopdf-rust (krilla)".to_string());
    if let Some(title) = metadata
        .title
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        krilla_meta = krilla_meta.title(title.to_string());
    }
    if let Some(author) = metadata
        .author
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        krilla_meta = krilla_meta.authors(vec![author.to_string()]);
    }
    if let Some(subject) = metadata
        .subject
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        krilla_meta = krilla_meta.description(subject.to_string());
    }
    pdf.set_metadata(krilla_meta);
    let mut font_cache = KrillaFontCache::new();
    let mut image_cache: HashMap<(usize, usize), Option<KrillaImage>> = HashMap::new();

    let overlay_total_pages = pages.iter().filter(|p| p.allow_overlays).count();
    let body_start_page_0idx = pages.iter().position(|p| p.allow_overlays).unwrap_or(0);
    let total_pages = pages.len();
    let mut overlay_page_idx: usize = 0;

    for composed in pages {
        let (page_w, page_h) = composed.options.page_dimensions_pt();
        let content_w = composed.options.content_width_pt();
        let margin_left = composed.options.margins.left_pt;
        let margin_top = composed.options.margins.top_pt;

        let settings = PageSettings::from_wh(page_w, page_h)
            .ok_or_else(|| anyhow!("invalid PDF page dimensions: {page_w}x{page_h}"))?;

        let mut page = pdf.start_page_with(settings);
        let mut page_links: Vec<(Rect, LinkTarget)> = Vec::new();
        let mut surface = page.surface();

        // 1. Optional repeated `<thead>` band at top of table continuation page.
        let mut body_offset_y = 0.0_f32;
        if let Some(ref rh) = composed.slice.repeated_header {
            let rh_h = rh.height();
            if rh_h > 0.5 {
                paint_clipped_band(
                    &mut surface,
                    &mut font_cache,
                    &mut image_cache,
                    &rh.items,
                    margin_left,
                    margin_top,
                    content_w,
                    rh_h,
                    rh.header_top,
                    rh.header_bottom,
                    &mut page_links,
                );
                body_offset_y = rh_h;
            }
        }

        // 2. Main body slice.
        let slice_h = (composed.slice.end_y - composed.slice.start_y).max(1.0);
        paint_clipped_band(
            &mut surface,
            &mut font_cache,
            &mut image_cache,
            &composed.items,
            margin_left,
            margin_top + body_offset_y,
            content_w,
            slice_h,
            composed.slice.start_y,
            composed.slice.end_y,
            &mut page_links,
        );

        // 3. Optional running header band inside top margin.
        if let Some(ref header) = composed.header {
            paint_chrome_band(
                &mut surface,
                &mut font_cache,
                &mut image_cache,
                header,
                &mut page_links,
            );
        }

        // 4. Optional running footer band inside bottom margin.
        if let Some(ref footer) = composed.footer {
            paint_chrome_band(
                &mut surface,
                &mut font_cache,
                &mut image_cache,
                footer,
                &mut page_links,
            );
        }

        // 5. Optional enterprise overlays (watermark, official stamp, cross-page paging seal).
        if composed.allow_overlays {
            if let (Some(wm), Some(font)) = (&overlays.watermark, &overlays.watermark_font) {
                paint_watermark(&mut surface, page_w, page_h, font, wm);
            }
            if let Some(stamp) = &overlays.stamp {
                paint_stamp(
                    &mut surface,
                    page_w,
                    page_h,
                    overlay_page_idx + 1,
                    overlay_total_pages,
                    stamp,
                )?;
            }
            if let Some(seal) = &overlays.paging_seal {
                paint_paging_seal(
                    &mut surface,
                    page_w,
                    page_h,
                    overlay_page_idx,
                    overlay_total_pages,
                    seal,
                )?;
            }
            overlay_page_idx += 1;
        }

        surface.finish();

        for (raw_rect, target) in page_links {
            let x0 = raw_rect.left().clamp(0.0, page_w);
            let y0 = raw_rect.top().clamp(0.0, page_h);
            let x1 = raw_rect.right().clamp(0.0, page_w);
            let y1 = raw_rect.bottom().clamp(0.0, page_h);
            if x1 - x0 <= 0.5 || y1 - y0 <= 0.5 {
                continue;
            }
            let Some(rect) = Rect::from_ltrb(x0, y0, x1, y1) else {
                continue;
            };
            let krilla_target = match target {
                LinkTarget::Uri(uri) => Target::Action(LinkAction::new(uri).into()),
                LinkTarget::InternalPage { page_1based, y_pt } => {
                    if total_pages == 0 {
                        continue;
                    }
                    let physical_page =
                        (body_start_page_0idx + page_1based.saturating_sub(1)).min(total_pages - 1);
                    let target_margin_top = pages[physical_page].options.margins.top_pt;
                    let dest_y = (target_margin_top + y_pt.max(0) as f32).max(0.0);
                    Target::Destination(
                        XyzDestination::new(physical_page, Point::from_xy(0.0, dest_y)).into(),
                    )
                }
            };
            page.add_annotation(KrillaLinkAnnotation::new(rect, krilla_target).into());
        }

        page.finish();
    }

    if let Some(outline) = outline {
        pdf.set_outline(outline);
    }

    pdf.finish()
        .map_err(|err| anyhow!("krilla failed to finalize PDF document: {err:?}"))
        .context("PDF serialization error")
}

fn paint_chrome_band(
    surface: &mut Surface,
    font_cache: &mut KrillaFontCache,
    image_cache: &mut HashMap<(usize, usize), Option<KrillaImage>>,
    band: &ChromeBand,
    page_links: &mut Vec<(Rect, LinkTarget)>,
) {
    paint_clipped_band(
        surface,
        font_cache,
        image_cache,
        &band.items,
        band.x,
        band.y,
        band.w,
        band.h,
        0.0,
        band.h + 1.0,
        page_links,
    );
}

#[allow(clippy::too_many_arguments)]
fn paint_clipped_band(
    surface: &mut Surface,
    font_cache: &mut KrillaFontCache,
    image_cache: &mut HashMap<(usize, usize), Option<KrillaImage>>,
    items: &[DisplayItem],
    dest_x: f32,
    dest_y: f32,
    clip_w: f32,
    clip_h: f32,
    src_start_y: f32,
    src_end_y: f32,
    page_links: &mut Vec<(Rect, LinkTarget)>,
) {
    let mut clipped = false;
    if let Some(clip_rect) = Rect::from_xywh(dest_x, dest_y, clip_w, clip_h) {
        let mut pb = PathBuilder::new();
        pb.push_rect(clip_rect);
        if let Some(clip_path) = pb.finish() {
            surface.push_clip_path(&clip_path, &FillRule::NonZero);
            clipped = true;
        }
    }

    let translate = Transform::from_translate(dest_x, dest_y - src_start_y);
    surface.push_transform(&translate);
    let mut clip_stack: Vec<bool> = Vec::new();

    for item in items {
        match item {
            DisplayItem::BoxShadow {
                x,
                y,
                w,
                h,
                radii,
                offset_x,
                offset_y,
                blur,
                spread,
                color,
            } => {
                let pad = blur.max(0.0) + spread.max(0.0);
                let sy0 = *y + *offset_y - pad;
                let sy1 = *y + *h + *offset_y + pad;
                if sy1 <= src_start_y || sy0 >= src_end_y {
                    continue;
                }
                draw_box_shadow(
                    surface, *x, *y, *w, *h, *radii, *offset_x, *offset_y, *blur, *spread, *color,
                );
            }
            DisplayItem::FillRect {
                x,
                y,
                w,
                h,
                radii,
                color,
            } => {
                if *y + *h <= src_start_y || *y >= src_end_y {
                    continue;
                }
                draw_filled_rect(surface, *x, *y, *w, *h, *radii, *color);
            }
            DisplayItem::LinearGradientRect {
                x,
                y,
                w,
                h,
                radii,
                angle_deg,
                stops,
            } => {
                if *y + *h <= src_start_y || *y >= src_end_y {
                    continue;
                }
                draw_linear_gradient_rect(surface, *x, *y, *w, *h, *radii, *angle_deg, stops);
            }
            DisplayItem::Border {
                x,
                y,
                w,
                h,
                widths,
                styles,
                radii,
                colors,
            } => {
                if *y + *h <= src_start_y || *y >= src_end_y {
                    continue;
                }
                draw_borders(surface, *x, *y, *w, *h, *widths, *styles, *radii, *colors);
            }
            DisplayItem::GlyphRun {
                x,
                y_baseline,
                line_top,
                font,
                font_size,
                color,
                text,
                glyphs,
                decoration,
                ..
            } => {
                if *line_top < src_start_y - 0.5 || *line_top >= src_end_y - 0.5 {
                    continue;
                }
                if !color.is_visible() {
                    continue;
                }

                let Some(krilla_font) = font_cache.get_or_load(font) else {
                    continue;
                };

                let krilla_glyphs: Vec<KrillaGlyph> = glyphs
                    .iter()
                    .map(|g| to_krilla_glyph(g, *font_size))
                    .collect();

                surface.set_stroke(None);
                surface.set_fill(Some(rgba_to_fill(*color)));
                surface.draw_glyphs(
                    Point::from_xy(*x, *y_baseline),
                    &krilla_glyphs,
                    krilla_font,
                    text,
                    *font_size,
                    false,
                );

                if let Some(deco) = decoration
                    && deco.color.is_visible()
                {
                    let run_w: f32 = glyphs.iter().map(|g| g.x_advance).sum();
                    if run_w > 0.1 {
                        let thickness = (*font_size * 0.065).clamp(0.45, 2.2);
                        if deco.underline {
                            let uy = *y_baseline + (*font_size * 0.14).max(0.9);
                            draw_filled_rect(
                                surface,
                                *x,
                                uy - thickness * 0.5,
                                run_w,
                                thickness,
                                [0.0; 4],
                                deco.color,
                            );
                        }
                        if deco.line_through {
                            let ly = *y_baseline - *font_size * 0.28;
                            draw_filled_rect(
                                surface,
                                *x,
                                ly - thickness * 0.5,
                                run_w,
                                thickness,
                                [0.0; 4],
                                deco.color,
                            );
                        }
                    }
                }
            }
            DisplayItem::Image {
                x,
                y,
                w,
                h,
                radii,
                data,
                format,
                intrinsic_size,
                object_fit,
            } => {
                if *y + *h <= src_start_y || *y >= src_end_y {
                    continue;
                }
                let Some(krilla_img) = get_or_load_image(image_cache, data, *format) else {
                    continue;
                };

                let (iw, ih) = *intrinsic_size;
                let (draw_x, draw_y, draw_w, draw_h) = compute_image_draw_rect(
                    *x,
                    *y,
                    *w,
                    *h,
                    iw as f32 * 0.75,
                    ih as f32 * 0.75,
                    *object_fit,
                );
                let Some(draw_size) = Size::from_wh(draw_w, draw_h) else {
                    continue;
                };

                // Always clip to the outer CSS content box (preserving border-radius corners).
                let mut img_clipped = false;
                if let Some(clip_path) = build_rect_path(*x, *y, *w, *h, *radii) {
                    surface.push_clip_path(&clip_path, &FillRule::NonZero);
                    img_clipped = true;
                }

                surface.push_transform(&Transform::from_translate(draw_x, draw_y));
                surface.draw_image(krilla_img, draw_size);
                surface.pop();

                if img_clipped {
                    surface.pop();
                }
            }
            DisplayItem::Svg {
                x,
                y,
                w,
                h,
                radii,
                tree,
                intrinsic_size,
                object_fit,
            } => {
                if *y + *h <= src_start_y || *y >= src_end_y {
                    continue;
                }
                let (iw, ih) = *intrinsic_size;
                let (draw_x, draw_y, draw_w, draw_h) = compute_image_draw_rect(
                    *x,
                    *y,
                    *w,
                    *h,
                    iw as f32 * 0.75,
                    ih as f32 * 0.75,
                    *object_fit,
                );
                let Some(draw_size) = Size::from_wh(draw_w, draw_h) else {
                    continue;
                };

                let mut svg_clipped = false;
                if let Some(clip_path) = build_rect_path(*x, *y, *w, *h, *radii) {
                    surface.push_clip_path(&clip_path, &FillRule::NonZero);
                    svg_clipped = true;
                }

                surface.push_transform(&Transform::from_translate(draw_x, draw_y));
                surface.draw_svg(tree, draw_size, SvgSettings::default());
                surface.pop();

                if svg_clipped {
                    surface.pop();
                }
            }
            DisplayItem::PushClip { x, y, w, h, radii } => {
                if let Some(clip_path) = build_rect_path(*x, *y, *w, *h, *radii) {
                    surface.push_clip_path(&clip_path, &FillRule::NonZero);
                    clip_stack.push(true);
                } else {
                    clip_stack.push(false);
                }
            }
            DisplayItem::PopClip => {
                if clip_stack.pop() == Some(true) {
                    surface.pop();
                }
            }
            DisplayItem::LinkAnnotation { x, y, w, h, target } => {
                if *y + *h <= src_start_y || *y >= src_end_y {
                    continue;
                }
                let x0 = (dest_x + *x).max(dest_x);
                let y0 = (dest_y + (*y - src_start_y)).max(dest_y);
                let x1 = (dest_x + *x + *w).min(dest_x + clip_w);
                let y1 = (dest_y + (*y + *h - src_start_y)).min(dest_y + clip_h);
                if x1 - x0 > 0.5
                    && y1 - y0 > 0.5
                    && let Some(rect) = Rect::from_ltrb(x0, y0, x1, y1)
                {
                    page_links.push((rect, target.clone()));
                }
            }
        }
    }

    // Never leak unclosed container clips across page slices.
    while let Some(pushed) = clip_stack.pop() {
        if pushed {
            surface.pop();
        }
    }

    surface.pop(); // transform
    if clipped {
        surface.pop(); // clip path
    }
}

fn get_or_load_image(
    cache: &mut HashMap<(usize, usize), Option<KrillaImage>>,
    data: &Arc<Vec<u8>>,
    format: ImageFormat,
) -> Option<KrillaImage> {
    let key = (Arc::as_ptr(data) as usize, data.len());
    if let Some(cached) = cache.get(&key) {
        return cached.clone();
    }
    let krilla_data = Data::from(Arc::clone(data));
    let decoded = match format {
        ImageFormat::Png => KrillaImage::from_png(krilla_data, true),
        ImageFormat::Jpeg => KrillaImage::from_jpeg(krilla_data, true),
    };
    let image = match decoded {
        Ok(img) => Some(img),
        Err(err) => {
            warn!(error = %err, ?format, "krilla failed to decode raster image");
            None
        }
    };
    cache.insert(key, image.clone());
    image
}

#[allow(clippy::too_many_arguments)]
fn draw_box_shadow(
    surface: &mut Surface,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    radii: [f32; 4],
    offset_x: f32,
    offset_y: f32,
    blur: f32,
    spread: f32,
    color: Rgba,
) {
    if !color.is_visible() || w <= 0.0 || h <= 0.0 {
        return;
    }
    let blur = blur.max(0.0);
    if blur <= 0.1 {
        let lw = (w + 2.0 * spread).max(0.0);
        let lh = (h + 2.0 * spread).max(0.0);
        let lradii = radii.map(|r| if r > 0.1 { (r + spread).max(0.0) } else { 0.0 });
        draw_filled_rect(
            surface,
            x + offset_x - spread,
            y + offset_y - spread,
            lw,
            lh,
            lradii,
            color,
        );
        return;
    }

    // Layered concentric rounded-rect fills approximate a soft Gaussian shadow
    // while remaining 100% vector-sharp and compact in PDF size.
    let steps = ((blur * 0.75).ceil() as usize).clamp(4, 10);
    let step_scale = 2.6 / steps as f32;
    for i in 0..steps {
        let outer_t = 1.0 - i as f32 / steps as f32;
        let inner_t = (i + 1) as f32 / steps as f32;
        let expand = spread + blur * outer_t;
        let lw = (w + 2.0 * expand).max(0.0);
        let lh = (h + 2.0 * expand).max(0.0);
        if lw <= 0.0 || lh <= 0.0 {
            continue;
        }
        let lradii = radii.map(|r| {
            if r > 0.1 {
                (r + expand).max(0.0)
            } else {
                (expand * 0.5).max(0.0)
            }
        });
        let layer_alpha = (color.a * step_scale * inner_t * inner_t).clamp(0.0, 1.0);
        if layer_alpha <= 0.001 {
            continue;
        }
        draw_filled_rect(
            surface,
            x + offset_x - expand,
            y + offset_y - expand,
            lw,
            lh,
            lradii,
            Rgba {
                r: color.r,
                g: color.g,
                b: color.b,
                a: layer_alpha,
            },
        );
    }
}

fn draw_filled_rect(
    surface: &mut Surface,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    radii: [f32; 4],
    color: Rgba,
) {
    if !color.is_visible() || w <= 0.0 || h <= 0.0 {
        return;
    }
    let Some(path) = build_rect_path(x, y, w, h, radii) else {
        return;
    };
    surface.set_stroke(None);
    surface.set_fill(Some(rgba_to_fill(color)));
    surface.draw_path(&path);
}

#[allow(clippy::too_many_arguments)]
fn draw_linear_gradient_rect(
    surface: &mut Surface,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    radii: [f32; 4],
    angle_deg: f32,
    stops: &[GradientStop],
) {
    if w <= 0.0 || h <= 0.0 || stops.len() < 2 {
        return;
    }
    let Some(path) = build_rect_path(x, y, w, h, radii) else {
        return;
    };
    let (x1, y1, x2, y2) = css_gradient_endpoints(x, y, w, h, angle_deg);
    let krilla_stops: Vec<Stop> = stops
        .iter()
        .map(|s| Stop {
            offset: NormalizedF32::new(s.offset.clamp(0.0, 1.0)).unwrap_or(NormalizedF32::ZERO),
            color: rgb::Color::new(s.color.r, s.color.g, s.color.b).into(),
            opacity: NormalizedF32::new(s.color.a.clamp(0.0, 1.0)).unwrap_or(NormalizedF32::ONE),
        })
        .collect();
    let grad = LinearGradient {
        x1,
        y1,
        x2,
        y2,
        transform: Transform::identity(),
        spread_method: SpreadMethod::Pad,
        stops: krilla_stops,
        anti_alias: true,
    };
    surface.set_stroke(None);
    surface.set_fill(Some(Fill {
        paint: grad.into(),
        opacity: NormalizedF32::ONE,
        rule: FillRule::NonZero,
    }));
    surface.draw_path(&path);
}

#[allow(clippy::too_many_arguments)]
fn draw_borders(
    surface: &mut Surface,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    widths: [f32; 4],
    styles: [BorderStyle; 4],
    radii: [f32; 4],
    colors: [Rgba; 4],
) {
    let [top_w, right_w, bottom_w, left_w] = widths;
    let [top_s, right_s, bottom_s, left_s] = styles;
    let [top_c, right_c, bottom_c, left_c] = colors;

    let uniform_width = (top_w - right_w).abs() < 0.05
        && (top_w - bottom_w).abs() < 0.05
        && (top_w - left_w).abs() < 0.05
        && top_w > 0.01;
    let uniform_color = top_c == right_c && top_c == bottom_c && top_c == left_c;
    let uniform_solid = matches!(
        styles,
        [
            BorderStyle::Solid,
            BorderStyle::Solid,
            BorderStyle::Solid,
            BorderStyle::Solid
        ]
    );
    let has_radius = radii.iter().any(|&r| r > 0.1);

    if uniform_width && uniform_color && uniform_solid && has_radius {
        if !top_c.is_visible() {
            return;
        }
        let inset = top_w * 0.5;
        let inner_w = (w - top_w).max(0.0);
        let inner_h = (h - top_w).max(0.0);
        let inner_radii = radii.map(|r| (r - inset).max(0.0));
        if let Some(path) = build_rect_path(x + inset, y + inset, inner_w, inner_h, inner_radii) {
            surface.set_fill(None);
            surface.set_stroke(Some(Stroke {
                paint: rgb::Color::new(top_c.r, top_c.g, top_c.b).into(),
                width: top_w,
                opacity: NormalizedF32::new(top_c.a).unwrap_or(NormalizedF32::ONE),
                ..Default::default()
            }));
            surface.draw_path(&path);
        }
        return;
    }

    if top_w > 0.01 {
        draw_border_edge(
            surface,
            x,
            y + top_w * 0.5,
            x + w,
            y + top_w * 0.5,
            top_w,
            top_s,
            top_c,
            true,
        );
    }
    if right_w > 0.01 {
        draw_border_edge(
            surface,
            x + w - right_w * 0.5,
            y,
            x + w - right_w * 0.5,
            y + h,
            right_w,
            right_s,
            right_c,
            false,
        );
    }
    if bottom_w > 0.01 {
        draw_border_edge(
            surface,
            x,
            y + h - bottom_w * 0.5,
            x + w,
            y + h - bottom_w * 0.5,
            bottom_w,
            bottom_s,
            bottom_c,
            true,
        );
    }
    if left_w > 0.01 {
        draw_border_edge(
            surface,
            x + left_w * 0.5,
            y,
            x + left_w * 0.5,
            y + h,
            left_w,
            left_s,
            left_c,
            false,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_border_edge(
    surface: &mut Surface,
    x1: f32,
    y1: f32,
    x2: f32,
    y2: f32,
    width: f32,
    style: BorderStyle,
    color: Rgba,
    horizontal: bool,
) {
    if !color.is_visible() || width <= 0.01 {
        return;
    }
    match style {
        BorderStyle::Solid => {
            if horizontal {
                draw_filled_rect(
                    surface,
                    x1,
                    y1 - width * 0.5,
                    x2 - x1,
                    width,
                    [0.0; 4],
                    color,
                );
            } else {
                draw_filled_rect(
                    surface,
                    x1 - width * 0.5,
                    y1,
                    width,
                    y2 - y1,
                    [0.0; 4],
                    color,
                );
            }
        }
        BorderStyle::Dotted | BorderStyle::Dashed => {
            let mut pb = PathBuilder::new();
            pb.move_to(x1, y1);
            pb.line_to(x2, y2);
            let Some(path) = pb.finish() else {
                return;
            };
            let (dash_array, line_cap) = match style {
                BorderStyle::Dotted => {
                    (vec![width.max(0.9), (width * 2.4).max(2.6)], LineCap::Round)
                }
                BorderStyle::Dashed => (
                    vec![(width * 3.5).max(3.0), (width * 2.0).max(2.0)],
                    LineCap::Butt,
                ),
                BorderStyle::Solid => unreachable!(),
            };
            surface.set_fill(None);
            surface.set_stroke(Some(Stroke {
                paint: rgb::Color::new(color.r, color.g, color.b).into(),
                width,
                line_cap,
                opacity: NormalizedF32::new(color.a).unwrap_or(NormalizedF32::ONE),
                dash: Some(StrokeDash {
                    array: dash_array,
                    offset: 0.0,
                }),
                ..Default::default()
            }));
            surface.draw_path(&path);
        }
    }
}

fn build_rect_path(x: f32, y: f32, w: f32, h: f32, radii: [f32; 4]) -> Option<krilla::geom::Path> {
    if w <= 0.0 || h <= 0.0 {
        return None;
    }

    let max_r = (w * 0.5).min(h * 0.5);
    let [tl, tr, br, bl] = radii.map(|r| r.clamp(0.0, max_r));

    let mut pb = PathBuilder::new();
    if tl <= 0.1 && tr <= 0.1 && br <= 0.1 && bl <= 0.1 {
        let rect = Rect::from_xywh(x, y, w, h)?;
        pb.push_rect(rect);
        return pb.finish();
    }

    let x2 = x + w;
    let y2 = y + h;

    pb.move_to(x + tl, y);
    pb.line_to(x2 - tr, y);
    if tr > 0.1 {
        pb.cubic_to(
            x2 - tr * (1.0 - KAPPA),
            y,
            x2,
            y + tr * (1.0 - KAPPA),
            x2,
            y + tr,
        );
    }
    pb.line_to(x2, y2 - br);
    if br > 0.1 {
        pb.cubic_to(
            x2,
            y2 - br * (1.0 - KAPPA),
            x2 - br * (1.0 - KAPPA),
            y2,
            x2 - br,
            y2,
        );
    }
    pb.line_to(x + bl, y2);
    if bl > 0.1 {
        pb.cubic_to(
            x + bl * (1.0 - KAPPA),
            y2,
            x,
            y2 - bl * (1.0 - KAPPA),
            x,
            y2 - bl,
        );
    }
    pb.line_to(x, y + tl);
    if tl > 0.1 {
        pb.cubic_to(
            x,
            y + tl * (1.0 - KAPPA),
            x + tl * (1.0 - KAPPA),
            y,
            x + tl,
            y,
        );
    }
    pb.close();
    pb.finish()
}

fn rgba_to_fill(color: Rgba) -> Fill {
    Fill {
        paint: rgb::Color::new(color.r, color.g, color.b).into(),
        opacity: NormalizedF32::new(color.a).unwrap_or(NormalizedF32::ONE),
        rule: FillRule::NonZero,
    }
}

#[cfg(test)]
mod tests {
    use crate::engine::DisplayList;
    use crate::engine::paginate::paginate_display_list;
    use crate::engine::pdf::render_to_pdf;
    use crate::engine::{DisplayItem, LinkTarget, RenderOptions, Rgba, render_html_to_pdf};

    #[test]
    fn renders_box_shadow_decoration_clips_and_uri_links_to_pdf() {
        let html = r#"<!DOCTYPE html><html><body style="margin:0;font-family:sans-serif;">
            <div style="width:200px;padding:12px;border-radius:8px;background:#fff;box-shadow:0 4px 12px rgba(0,0,0,0.2);overflow:hidden;">
                <p style="margin:0;"><span style="text-decoration: underline line-through; text-decoration-color: #2563eb;">Decorated</span></p>
                <p style="margin:6px 0 0;"><a href="https://example.com">Example Link</a></p>
            </div>
        </body></html>"#;
        let pdf_bytes =
            render_html_to_pdf(html, &RenderOptions::default()).expect("PDF render should succeed");
        assert!(pdf_bytes.starts_with(b"%PDF-"));
        let raw = String::from_utf8_lossy(&pdf_bytes);
        assert!(raw.contains("/Link"), "expected PDF /Link annotation");
        assert!(
            raw.contains("https://example.com"),
            "expected external URI target in PDF bytes"
        );
    }

    #[test]
    fn unclosed_push_clip_never_panics_across_page_slice() {
        let dl = DisplayList {
            items: vec![
                DisplayItem::PushClip {
                    x: 0.0,
                    y: 0.0,
                    w: 100.0,
                    h: 250.0,
                    radii: [4.0; 4],
                },
                DisplayItem::FillRect {
                    x: 10.0,
                    y: 10.0,
                    w: 80.0,
                    h: 200.0,
                    radii: [0.0; 4],
                    color: Rgba::BLACK,
                },
                DisplayItem::LinkAnnotation {
                    x: 10.0,
                    y: 10.0,
                    w: 80.0,
                    h: 20.0,
                    target: LinkTarget::InternalPage {
                        page_1based: 2,
                        y_pt: 0,
                    },
                },
                DisplayItem::PopClip,
            ],
            total_height_pt: 260.0,
            title: None,
            headings: Vec::new(),
            keep_together: Vec::new(),
            page_breaks: Vec::new(),
            repeating_headers: Vec::new(),
        };
        let paginated = paginate_display_list(dl, 100.0);
        let pdf_bytes =
            render_to_pdf(&paginated, &RenderOptions::default()).expect("render should not panic");
        assert!(pdf_bytes.starts_with(b"%PDF-"));
    }
}
