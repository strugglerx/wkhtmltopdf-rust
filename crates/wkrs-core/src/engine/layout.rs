use std::collections::HashMap;
use std::ops::Range;
use std::path::Path;
use std::sync::Arc;

use anyhow::Result;
use blitz_dom::net::Resource;
use blitz_dom::util::ImageType;
use blitz_dom::{BaseDocument, DocumentConfig, NodeData};
use blitz_html::HtmlDocument;
use blitz_traits::shell::{ColorScheme, Viewport};
use parley::layout::PositionedLayoutItem;
use tracing::debug;

use crate::engine::fonts::SharedFontState;
use crate::engine::gradient::{ParsedLinearGradient, parse_linear_gradient_from_style};
use crate::engine::images::{ImageFit, LoadedImage, LoadedImageData, load_image_src_with_cache};
use crate::engine::svg::{parse_svg_str, rewrite_inline_svgs_as_img};
use crate::engine::{
    BorderStyle, DisplayItem, DisplayList, FontHandle, HeadingAnchor, LinkTarget, RenderOptions,
    RepeatingHeader, Rgba, ShapedGlyph, TextDecoration,
};

/// Standard CSS px (96 DPI) to PDF pt (72 DPI) conversion factor.
const PT_PER_PX: f32 = 72.0 / 96.0;

struct TableCapture {
    table_top: f32,
    table_bottom: f32,
    header_top: f32,
    header_bottom: f32,
    border_collapse: bool,
    /// Drawn horizontal border segments `(y, x0, x1)` for `border-collapse: collapse` dedup.
    drawn_h_edges: Vec<(f32, f32, f32)>,
    /// Drawn vertical border segments `(x, y0, y1)` for `border-collapse: collapse` dedup.
    drawn_v_edges: Vec<(f32, f32, f32)>,
    items: Vec<DisplayItem>,
}

impl TableCapture {
    fn collapse_border_widths(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        mut widths: [f32; 4],
    ) -> [f32; 4] {
        if !self.border_collapse {
            return widths;
        }
        // Top edge: (y, x..x+w)
        if widths[0] > 0.01 {
            if is_edge_covered(&self.drawn_h_edges, y, x, x + w) {
                widths[0] = 0.0;
            } else {
                self.drawn_h_edges.push((y, x, x + w));
            }
        }
        // Right edge: (x+w, y..y+h)
        if widths[1] > 0.01 {
            if is_edge_covered(&self.drawn_v_edges, x + w, y, y + h) {
                widths[1] = 0.0;
            } else {
                self.drawn_v_edges.push((x + w, y, y + h));
            }
        }
        // Bottom edge: (y+h, x..x+w)
        if widths[2] > 0.01 {
            if is_edge_covered(&self.drawn_h_edges, y + h, x, x + w) {
                widths[2] = 0.0;
            } else {
                self.drawn_h_edges.push((y + h, x, x + w));
            }
        }
        // Left edge: (x, y..y+h)
        if widths[3] > 0.01 {
            if is_edge_covered(&self.drawn_v_edges, x, y, y + h) {
                widths[3] = 0.0;
            } else {
                self.drawn_v_edges.push((x, y, y + h));
            }
        }
        widths
    }
}

/// Returns `true` if the segment `[start, end]` at coordinate `axis` is completely covered
/// (within `1.0 pt` tolerance) by previously drawn edges along the same axis line.
fn is_edge_covered(edges: &[(f32, f32, f32)], axis: f32, start: f32, end: f32) -> bool {
    const AXIS_TOL: f32 = 1.25;
    const SPAN_TOL: f32 = 1.0;
    if end - start <= SPAN_TOL {
        return false;
    }
    let mut intervals: Vec<(f32, f32)> = edges
        .iter()
        .filter(|(a, s, e)| {
            (*a - axis).abs() <= AXIS_TOL && *e > start - SPAN_TOL && *s < end + SPAN_TOL
        })
        .map(|(_, s, e)| (*s, *e))
        .collect();
    if intervals.is_empty() {
        return false;
    }
    intervals.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut covered_until = start;
    for (s, e) in intervals {
        if s > covered_until + SPAN_TOL {
            return false;
        }
        if e > covered_until {
            covered_until = e;
        }
        if covered_until >= end - SPAN_TOL {
            return true;
        }
    }
    covered_until >= end - SPAN_TOL
}

struct PageBreakRules {
    break_before_selectors: Vec<String>,
    break_inside_avoid_selectors: Vec<String>,
    gradient_rules: Vec<(String, String)>,
}

impl PageBreakRules {
    fn from_html(html: &str) -> Self {
        let mut break_before_selectors = Vec::new();
        let mut break_inside_avoid_selectors = Vec::new();
        let mut gradient_rules = Vec::new();

        let lower = html.to_ascii_lowercase();
        let mut search_from = 0;
        while let Some(open_rel) = lower[search_from..].find("<style") {
            let open_idx = search_from + open_rel;
            let Some(gt_rel) = lower[open_idx..].find('>') else {
                break;
            };
            let css_start = open_idx + gt_rel + 1;
            let Some(close_rel) = lower[css_start..].find("</style>") else {
                break;
            };
            let css = &html[css_start..css_start + close_rel];
            for block in css.split('}') {
                let Some((sel_part, decl_part)) = block.split_once('{') else {
                    continue;
                };
                let decl_lower = decl_part.to_ascii_lowercase();
                let has_break_before = decl_lower.contains("page-break-before")
                    && (decl_lower.contains("always") || decl_lower.contains("page"))
                    || (decl_lower.contains("break-before") && decl_lower.contains("page"));
                let has_break_inside = (decl_lower.contains("break-inside")
                    || decl_lower.contains("page-break-inside"))
                    && decl_lower.contains("avoid");
                let has_gradient = decl_lower.contains("linear-gradient(");

                if !has_break_before && !has_break_inside && !has_gradient {
                    continue;
                }
                for sel in sel_part.split(',') {
                    let s = sel.trim();
                    if s.is_empty() {
                        continue;
                    }
                    if has_break_before {
                        break_before_selectors.push(s.to_string());
                    }
                    if has_break_inside {
                        break_inside_avoid_selectors.push(s.to_string());
                    }
                    if has_gradient {
                        gradient_rules.push((s.to_string(), decl_part.to_string()));
                    }
                }
            }
            search_from = css_start + close_rel + "</style>".len();
        }

        Self {
            break_before_selectors,
            break_inside_avoid_selectors,
            gradient_rules,
        }
    }

    fn matches_element(selector: &str, tag: &str, classes: &[&str], id: Option<&str>) -> bool {
        let sel = selector.trim();
        if let Some(id_name) = sel.strip_prefix('#') {
            return id == Some(id_name);
        }
        if let Some(cls_name) = sel.strip_prefix('.') {
            return classes.contains(&cls_name);
        }
        if let Some((sel_tag, cls_name)) = sel.split_once('.') {
            return sel_tag.eq_ignore_ascii_case(tag) && classes.contains(&cls_name);
        }
        sel.eq_ignore_ascii_case(tag)
    }

    fn has_break_before(
        &self,
        tag: &str,
        classes: &[&str],
        id: Option<&str>,
        inline_style: Option<&str>,
    ) -> bool {
        if let Some(style) = inline_style {
            let s = style.to_ascii_lowercase();
            if (s.contains("page-break-before") && (s.contains("always") || s.contains("page")))
                || (s.contains("break-before") && s.contains("page"))
            {
                return true;
            }
        }
        self.break_before_selectors
            .iter()
            .any(|sel| Self::matches_element(sel, tag, classes, id))
    }

    fn has_break_inside_avoid(
        &self,
        tag: &str,
        classes: &[&str],
        id: Option<&str>,
        inline_style: Option<&str>,
    ) -> bool {
        if let Some(style) = inline_style {
            let s = style.to_ascii_lowercase();
            if (s.contains("break-inside") || s.contains("page-break-inside"))
                && s.contains("avoid")
            {
                return true;
            }
        }
        self.break_inside_avoid_selectors
            .iter()
            .any(|sel| Self::matches_element(sel, tag, classes, id))
    }

    fn find_linear_gradient(
        &self,
        tag: &str,
        classes: &[&str],
        id: Option<&str>,
        opacity: f32,
    ) -> Option<ParsedLinearGradient> {
        self.gradient_rules
            .iter()
            .rev()
            .find(|(sel, _)| Self::matches_element(sel, tag, classes, id))
            .and_then(|(_, decls)| parse_linear_gradient_from_style(decls, opacity))
    }
}

struct WalkContext<'a> {
    fonts: &'a mut SharedFontState,
    node_images: HashMap<usize, LoadedImage>,
    content_height_pt: f32,
    items: Vec<DisplayItem>,
    title: Option<String>,
    headings: Vec<HeadingAnchor>,
    keep_together: Vec<(f32, f32)>,
    page_breaks: Vec<f32>,
    repeating_headers: Vec<RepeatingHeader>,
    break_rules: PageBreakRules,
    active_table: Option<TableCapture>,
    in_table_header_cell: bool,
    max_y_pt: f32,
}

impl<'a> WalkContext<'a> {
    fn new(
        fonts: &'a mut SharedFontState,
        break_rules: PageBreakRules,
        node_images: HashMap<usize, LoadedImage>,
        content_height_pt: f32,
    ) -> Self {
        Self {
            fonts,
            node_images,
            content_height_pt,
            items: Vec::new(),
            title: None,
            headings: Vec::new(),
            keep_together: Vec::new(),
            page_breaks: Vec::new(),
            repeating_headers: Vec::new(),
            break_rules,
            active_table: None,
            in_table_header_cell: false,
            max_y_pt: 0.0,
        }
    }

    fn push_item(&mut self, item: DisplayItem) {
        if self.in_table_header_cell
            && let Some(capture) = self.active_table.as_mut()
        {
            capture.items.push(item.clone());
        }
        self.items.push(item);
    }
}

/// Parses HTML/CSS using Blitz (`blitz-html` + `blitz-dom` + Taffy + Parley),
/// resolves layout at the target page content width, and emits a backend-agnostic [`DisplayList`].
pub fn layout_html(html: &str, options: &RenderOptions) -> Result<DisplayList> {
    let mut fonts = SharedFontState::new(options.font_dir.as_deref());
    layout_html_with_fonts(html, options, &mut fonts)
}

/// Layouts HTML/CSS reusing a shared [`SharedFontState`] across document segments and chrome bands.
pub fn layout_html_with_fonts(
    html: &str,
    options: &RenderOptions,
    fonts: &mut SharedFontState,
) -> Result<DisplayList> {
    layout_html_with_size_and_fonts(
        html,
        options.content_width_pt(),
        options.content_height_pt(),
        options,
        fonts,
    )
}

/// Layouts HTML/CSS into a specific `(width_pt, height_pt)` viewport box reusing [`SharedFontState`].
pub fn layout_html_with_size_and_fonts(
    html: &str,
    width_pt: f32,
    height_pt: f32,
    options: &RenderOptions,
    fonts: &mut SharedFontState,
) -> Result<DisplayList> {
    let viewport_w_px = (width_pt / PT_PER_PX).ceil().max(32.0) as u32;
    let viewport_h_px = (height_pt / PT_PER_PX).ceil().max(16.0) as u32;

    let base_url = resolve_base_url(options.base_dir.as_deref());

    let config = DocumentConfig {
        viewport: Some(Viewport::new(
            viewport_w_px,
            viewport_h_px,
            1.0,
            ColorScheme::Light,
        )),
        base_url: Some(base_url),
        font_ctx: Some(fonts.clone_font_context()),
        ..Default::default()
    };

    let normalized_html = ensure_html_doctype(&normalize_non_table_display_table(
        &rewrite_inline_svgs_as_img(html),
    ));
    let mut doc = HtmlDocument::from_html(&normalized_html, config);
    let node_images = preload_document_images(
        &mut doc,
        options.base_dir.as_deref(),
        &options.preloaded_images,
    );
    doc.resolve(0.0);

    let mut ctx = WalkContext::new(
        fonts,
        PageBreakRules::from_html(&normalized_html),
        node_images,
        height_pt,
    );
    let root_id = doc.root_element().id;
    ctx.title = extract_document_title(&doc, root_id);

    collect_node(&doc, root_id, 0.0, 0.0, 1.0, None, None, &mut ctx);

    let total_height_pt = ctx.max_y_pt.max(1.0);
    debug!(
        items = ctx.items.len(),
        headings = ctx.headings.len(),
        repeating_headers = ctx.repeating_headers.len(),
        page_breaks = ctx.page_breaks.len(),
        total_height_pt,
        "Blitz HTML/CSS layout completed"
    );

    Ok(DisplayList {
        items: ctx.items,
        total_height_pt,
        title: ctx.title,
        headings: ctx.headings,
        keep_together: ctx.keep_together,
        page_breaks: ctx.page_breaks,
        repeating_headers: ctx.repeating_headers,
    })
}

/// Layouts multiple header or footer chrome slots inside a single `HtmlDocument`
/// (avoiding per-page `Stylist`/`BaseDocument` overhead on large multi-page reports).
/// Each slot element must carry `data-wkrs-slot="<index>"`; its returned `DisplayItem`s
/// are normalized to local origin `(0.0, 0.0)` along with the slot's height in PDF points.
pub fn layout_chrome_slots(
    combined_html: &str,
    width_pt: f32,
    slot_height_pt: f32,
    options: &RenderOptions,
    fonts: &mut SharedFontState,
) -> Result<HashMap<usize, (Vec<DisplayItem>, f32)>> {
    let viewport_w_px = (width_pt / PT_PER_PX).ceil().max(32.0) as u32;
    let viewport_h_px = (slot_height_pt / PT_PER_PX).ceil().max(16.0) as u32;

    let base_url = resolve_base_url(options.base_dir.as_deref());

    let config = DocumentConfig {
        viewport: Some(Viewport::new(
            viewport_w_px,
            viewport_h_px,
            1.0,
            ColorScheme::Light,
        )),
        base_url: Some(base_url),
        font_ctx: Some(fonts.clone_font_context()),
        ..Default::default()
    };

    let mut doc = HtmlDocument::from_html(combined_html, config);
    let node_images = preload_document_images(
        &mut doc,
        options.base_dir.as_deref(),
        &options.preloaded_images,
    );
    doc.resolve(0.0);

    let mut slot_nodes: Vec<(usize, usize)> = Vec::new();
    let root_id = doc.root_element().id;
    find_chrome_slot_nodes(&doc, root_id, &mut slot_nodes);

    let mut results = HashMap::with_capacity(slot_nodes.len());
    for (slot_idx, node_id) in slot_nodes {
        let Some(node) = doc.get_node(node_id) else {
            continue;
        };
        let slot_layout = node.final_layout;
        let slot_h_pt = (slot_layout.size.height * PT_PER_PX).max(1.0);
        // Offset parent coordinates by `-slot_layout.location` so the slot renders at (0, 0).
        let mut ctx = WalkContext::new(
            fonts,
            PageBreakRules::from_html(""),
            node_images.clone(),
            slot_height_pt,
        );
        collect_node(
            &doc,
            node_id,
            -slot_layout.location.x,
            -slot_layout.location.y,
            1.0,
            None,
            None,
            &mut ctx,
        );
        results.insert(slot_idx, (ctx.items, slot_h_pt.max(ctx.max_y_pt)));
    }

    Ok(results)
}

fn find_chrome_slot_nodes(doc: &BaseDocument, node_id: usize, out: &mut Vec<(usize, usize)>) {
    let Some(node) = doc.get_node(node_id) else {
        return;
    };
    if let NodeData::Element(el) = &node.data
        && let Some(attr) = el
            .attrs()
            .iter()
            .find(|a| a.name.local.as_ref() == "data-wkrs-slot")
        && let Ok(slot_idx) = attr.value.parse::<usize>()
    {
        out.push((slot_idx, node_id));
        return;
    }
    for &child_id in &node.children {
        find_chrome_slot_nodes(doc, child_id, out);
    }
}

#[allow(clippy::too_many_arguments)]
fn collect_node(
    doc: &BaseDocument,
    node_id: usize,
    parent_x_px: f32,
    parent_y_px: f32,
    inherited_opacity: f32,
    inherited_decoration: Option<TextDecoration>,
    inherited_link: Option<&LinkTarget>,
    ctx: &mut WalkContext,
) {
    let Some(node) = doc.get_node(node_id) else {
        return;
    };

    let layout = node.final_layout;
    let abs_x_px = parent_x_px + layout.location.x;
    let abs_y_px = parent_y_px + layout.location.y;
    let w_px = layout.size.width;
    let h_px = layout.size.height;

    let x_pt = abs_x_px * PT_PER_PX;
    let y_pt = abs_y_px * PT_PER_PX;
    let w_pt = w_px * PT_PER_PX;
    let h_pt = h_px * PT_PER_PX;

    let mut opacity = inherited_opacity;
    let mut bg_color: Option<Rgba> = None;
    let mut bg_gradient: Option<ParsedLinearGradient> = None;
    let mut box_shadows: Vec<(f32, f32, f32, f32, Rgba)> = Vec::new();
    let mut clips_overflow = false;
    let mut border_colors = [Rgba::BLACK; 4];
    let mut border_styles = [BorderStyle::Solid; 4];
    let mut radii = [0.0_f32; 4];
    let mut fallback_text_color = Rgba::BLACK;
    let mut node_decoration = inherited_decoration;
    let mut object_fit = ImageFit::Fill;
    let mut is_border_collapse = false;
    let mut force_break_before = false;
    let mut avoid_break_inside = false;

    if let Some(styles) = node.primary_styles() {
        let box_style = styles.get_box();
        if box_style.display.is_none() {
            return;
        }
        let effects = styles.get_effects();
        opacity *= effects.opacity;
        if opacity <= 0.001 {
            return;
        }

        // Parse outer CSS box-shadows in reverse painter order (first declared paints on top).
        for shadow in effects.box_shadow.0.iter().rev() {
            if shadow.inset {
                continue;
            }
            let sc = abs_color_to_rgba(
                styles.resolve_color(&shadow.base.color).raw_components(),
                opacity,
            );
            if !sc.is_visible() {
                continue;
            }
            let ox = shadow.base.horizontal.px() * PT_PER_PX;
            let oy = shadow.base.vertical.px() * PT_PER_PX;
            let blur = shadow.base.blur.0.px().max(0.0) * PT_PER_PX;
            let spread = shadow.spread.px() * PT_PER_PX;
            box_shadows.push((ox, oy, blur, spread, sc));
        }

        let ox_dbg = format!("{:?}", box_style.overflow_x);
        let oy_dbg = format!("{:?}", box_style.overflow_y);
        clips_overflow = matches!(ox_dbg.as_str(), "Hidden" | "Clip")
            || matches!(oy_dbg.as_str(), "Hidden" | "Clip");

        object_fit = parse_object_fit(&format!("{:?}", styles.get_position().object_fit));
        is_border_collapse = format!("{:?}", styles.get_inherited_table().border_collapse)
            .eq_ignore_ascii_case("Collapse");

        let bg = styles.resolve_color(&styles.get_background().background_color);
        let bg_rgba = abs_color_to_rgba(bg.raw_components(), opacity);
        if bg_rgba.is_visible() {
            bg_color = Some(bg_rgba);
        }

        let border_style = styles.get_border();
        border_styles = [
            parse_border_style(&format!("{:?}", border_style.border_top_style)),
            parse_border_style(&format!("{:?}", border_style.border_right_style)),
            parse_border_style(&format!("{:?}", border_style.border_bottom_style)),
            parse_border_style(&format!("{:?}", border_style.border_left_style)),
        ];
        border_colors = [
            abs_color_to_rgba(
                styles
                    .resolve_color(&border_style.border_top_color)
                    .raw_components(),
                opacity,
            ),
            abs_color_to_rgba(
                styles
                    .resolve_color(&border_style.border_right_color)
                    .raw_components(),
                opacity,
            ),
            abs_color_to_rgba(
                styles
                    .resolve_color(&border_style.border_bottom_color)
                    .raw_components(),
                opacity,
            ),
            abs_color_to_rgba(
                styles
                    .resolve_color(&border_style.border_left_color)
                    .raw_components(),
                opacity,
            ),
        ];

        radii = [
            resolve_radius_pt(&border_style.border_top_left_radius.0.width.0, w_px),
            resolve_radius_pt(&border_style.border_top_right_radius.0.width.0, w_px),
            resolve_radius_pt(&border_style.border_bottom_right_radius.0.width.0, w_px),
            resolve_radius_pt(&border_style.border_bottom_left_radius.0.width.0, w_px),
        ];

        fallback_text_color = abs_color_to_rgba(styles.clone_color().raw_components(), opacity);
        let text_style = styles.get_text();
        let deco_color = abs_color_to_rgba(
            styles
                .resolve_color(&text_style.text_decoration_color)
                .raw_components(),
            opacity,
        );
        if let Some(own_deco) =
            parse_text_decoration(text_style.text_decoration_line.bits(), deco_color)
        {
            node_decoration = Some(own_deco);
        }
    }

    if let NodeData::Element(el) = &node.data {
        let tag = el.name.local.as_ref();
        let class_attr = el
            .attrs()
            .iter()
            .find(|a| a.name.local.as_ref() == "class")
            .map(|a| a.value.as_str());
        let classes: Vec<&str> = class_attr
            .map(|c| c.split_whitespace().collect())
            .unwrap_or_default();
        let id_attr = el
            .attrs()
            .iter()
            .find(|a| a.name.local.as_ref() == "id")
            .map(|a| a.value.as_str());
        let style_attr = el
            .attrs()
            .iter()
            .find(|a| a.name.local.as_ref() == "style")
            .map(|a| a.value.as_str());
        if ctx
            .break_rules
            .has_break_before(tag, &classes, id_attr, style_attr)
        {
            force_break_before = true;
        }
        if ctx
            .break_rules
            .has_break_inside_avoid(tag, &classes, id_attr, style_attr)
        {
            avoid_break_inside = true;
        }
        if let Some(style) = style_attr
            && let Some(grad) = parse_linear_gradient_from_style(style, opacity)
        {
            bg_gradient = Some(grad);
        } else if let Some(grad) = ctx
            .break_rules
            .find_linear_gradient(tag, &classes, id_attr, opacity)
        {
            bg_gradient = Some(grad);
        }
    }

    if force_break_before && y_pt > 1.0 {
        ctx.page_breaks.push(y_pt);
    }
    if avoid_break_inside && h_pt > 0.0 {
        ctx.keep_together.push((y_pt, y_pt + h_pt));
    }

    let tag_name = match &node.data {
        NodeData::Element(el) => Some(el.name.local.as_ref()),
        _ => None,
    };

    let own_link_target: Option<LinkTarget> = if tag_name == Some("a")
        && let NodeData::Element(el) = &node.data
    {
        el.attrs()
            .iter()
            .find(|a| a.name.local.as_ref().eq_ignore_ascii_case("href"))
            .and_then(|a| parse_link_href(&a.value))
    } else {
        None
    };
    let active_link: Option<&LinkTarget> = own_link_target.as_ref().or(inherited_link);

    // Start capturing a table's header cells (`<th>`) so we can repeat them on continuation pages.
    let started_table = if tag_name == Some("table") && h_pt > 0.0 && ctx.active_table.is_none() {
        ctx.active_table = Some(TableCapture {
            table_top: y_pt,
            table_bottom: y_pt + h_pt,
            header_top: f32::INFINITY,
            header_bottom: 0.0,
            border_collapse: is_border_collapse,
            drawn_h_edges: Vec::new(),
            drawn_v_edges: Vec::new(),
            items: Vec::new(),
        });
        true
    } else {
        false
    };

    let prev_in_th = ctx.in_table_header_cell;
    if tag_name == Some("th") && h_pt > 0.0 && ctx.active_table.is_some() {
        ctx.in_table_header_cell = true;
        if let Some(capture) = ctx.active_table.as_mut() {
            capture.header_top = capture.header_top.min(y_pt);
            capture.header_bottom = capture.header_bottom.max(y_pt + h_pt);
        }
    }

    if w_pt > 0.0 && h_pt > 0.0 {
        ctx.max_y_pt = ctx.max_y_pt.max(y_pt + h_pt);

        for (offset_x, offset_y, blur, spread, color) in box_shadows {
            ctx.push_item(DisplayItem::BoxShadow {
                x: x_pt,
                y: y_pt,
                w: w_pt,
                h: h_pt,
                radii,
                offset_x,
                offset_y,
                blur,
                spread,
                color,
            });
        }

        if let Some(color) = bg_color {
            ctx.push_item(DisplayItem::FillRect {
                x: x_pt,
                y: y_pt,
                w: w_pt,
                h: h_pt,
                radii,
                color,
            });
        }

        if let Some(grad) = bg_gradient {
            ctx.push_item(DisplayItem::LinearGradientRect {
                x: x_pt,
                y: y_pt,
                w: w_pt,
                h: h_pt,
                radii,
                angle_deg: grad.angle_deg,
                stops: grad.stops,
            });
        }

        if let Some(img) = ctx.node_images.get(&node_id).cloned() {
            let content_x_pt = (abs_x_px + layout.border.left + layout.padding.left) * PT_PER_PX;
            let content_y_pt = (abs_y_px + layout.border.top + layout.padding.top) * PT_PER_PX;
            let content_w_pt = (w_px
                - layout.border.left
                - layout.border.right
                - layout.padding.left
                - layout.padding.right)
                .max(0.0)
                * PT_PER_PX;
            let content_h_pt = (h_px
                - layout.border.top
                - layout.border.bottom
                - layout.padding.top
                - layout.padding.bottom)
                .max(0.0)
                * PT_PER_PX;
            if content_w_pt > 0.5 && content_h_pt > 0.5 {
                ctx.keep_together.push((y_pt, y_pt + h_pt));
                match img.content {
                    LoadedImageData::Raster { data, format } => {
                        ctx.push_item(DisplayItem::Image {
                            x: content_x_pt,
                            y: content_y_pt,
                            w: content_w_pt,
                            h: content_h_pt,
                            radii,
                            data,
                            format,
                            intrinsic_size: (img.intrinsic_width, img.intrinsic_height),
                            object_fit,
                        });
                    }
                    LoadedImageData::Svg(tree) => {
                        ctx.push_item(DisplayItem::Svg {
                            x: content_x_pt,
                            y: content_y_pt,
                            w: content_w_pt,
                            h: content_h_pt,
                            radii,
                            tree,
                            intrinsic_size: (img.intrinsic_width, img.intrinsic_height),
                            object_fit,
                        });
                    }
                }
            }
        }

        // Handle inline `<svg>...</svg>` elements as native crisp vector graphics.
        if tag_name == Some("svg") {
            let xml = serialize_svg_element(doc, node_id, fallback_text_color);
            if let Some(parsed) = parse_svg_str(&xml) {
                let draw_w_pt = if w_pt > 0.5 {
                    w_pt
                } else {
                    parsed.intrinsic_width as f32 * PT_PER_PX
                };
                let draw_h_pt = if h_pt > 0.5 {
                    h_pt
                } else {
                    parsed.intrinsic_height as f32 * PT_PER_PX
                };
                if draw_w_pt > 0.5 && draw_h_pt > 0.5 {
                    let bottom = y_pt + draw_h_pt;
                    if bottom > ctx.max_y_pt {
                        ctx.max_y_pt = bottom;
                    }
                    ctx.keep_together.push((y_pt, bottom));
                    ctx.push_item(DisplayItem::Svg {
                        x: x_pt,
                        y: y_pt,
                        w: draw_w_pt,
                        h: draw_h_pt,
                        radii,
                        tree: parsed.tree,
                        intrinsic_size: (parsed.intrinsic_width, parsed.intrinsic_height),
                        object_fit: ImageFit::Contain,
                    });
                }
            }
            return;
        }

        let border = layout.border;
        let mut widths = [
            border.top * PT_PER_PX,
            border.right * PT_PER_PX,
            border.bottom * PT_PER_PX,
            border.left * PT_PER_PX,
        ];
        if matches!(tag_name, Some("table" | "td" | "th"))
            && let Some(capture) = ctx.active_table.as_mut()
        {
            widths = capture.collapse_border_widths(x_pt, y_pt, w_pt, h_pt, widths);
        }
        if widths.iter().any(|&bw| bw > 0.01) {
            ctx.push_item(DisplayItem::Border {
                x: x_pt,
                y: y_pt,
                w: w_pt,
                h: h_pt,
                widths,
                styles: border_styles,
                radii,
                colors: border_colors,
            });
        }

        // Protect compact bordered or backgrounded card containers (e.g. QR callout cards)
        // from being sliced across page breaks.
        if matches!(
            tag_name,
            Some("div" | "section" | "article" | "aside" | "figure" | "blockquote")
        ) && (bg_color.is_some() || widths.iter().any(|&bw| bw > 0.01))
            && h_pt >= 24.0
            && h_pt <= ctx.content_height_pt * 0.45
        {
            ctx.keep_together.push((y_pt, y_pt + h_pt));
        }

        if let Some(target) = &own_link_target
            && w_pt > 0.5
            && h_pt > 0.5
        {
            ctx.push_item(DisplayItem::LinkAnnotation {
                x: x_pt,
                y: y_pt,
                w: w_pt,
                h: h_pt,
                target: target.clone(),
            });
        }
    }

    let pushed_clip = if clips_overflow
        && w_pt > 0.5
        && h_pt > 0.5
        && !matches!(tag_name, Some("html" | "body" | "svg"))
    {
        ctx.push_item(DisplayItem::PushClip {
            x: x_pt,
            y: y_pt,
            w: w_pt,
            h: h_pt,
            radii,
        });
        true
    } else {
        false
    };

    if let NodeData::Element(el) = &node.data {
        let tag = el.name.local.as_ref();
        if matches!(tag, "tr" | "thead" | "td" | "th" | "h1" | "h2" | "h3") && h_pt > 0.0 {
            ctx.keep_together.push((y_pt, y_pt + h_pt));
        }
        if let Some(level) = heading_level(tag) {
            let text = collect_plain_text(doc, node_id);
            let trimmed = text.trim();
            if !trimmed.is_empty() {
                ctx.headings.push(HeadingAnchor {
                    level,
                    title: trimmed.to_string(),
                    y_pt,
                });
            }
        }

        if let Some(text_layout) = el.inline_layout_data.as_deref() {
            let content_x_px = abs_x_px + layout.border.left + layout.padding.left;
            let content_y_px = abs_y_px + layout.border.top + layout.padding.top;
            collect_inline_text(
                doc,
                text_layout,
                content_x_px,
                content_y_px,
                opacity,
                fallback_text_color,
                node_decoration,
                active_link,
                ctx,
            );
        }
    }

    let children: Vec<usize> = {
        let lc = node.layout_children.borrow();
        match lc.as_ref() {
            Some(ids) => ids.clone(),
            None => node.children.clone(),
        }
    };

    for child_id in children {
        collect_node(
            doc,
            child_id,
            abs_x_px,
            abs_y_px,
            opacity,
            node_decoration,
            active_link,
            ctx,
        );
    }

    if pushed_clip {
        ctx.push_item(DisplayItem::PopClip);
    }

    ctx.in_table_header_cell = prev_in_th;

    if started_table
        && let Some(capture) = ctx.active_table.take()
        && capture.header_top.is_finite()
        && capture.header_bottom > capture.header_top + 1.0
        && !capture.items.is_empty()
    {
        ctx.repeating_headers.push(RepeatingHeader {
            table_top: capture.table_top,
            table_bottom: capture.table_bottom,
            header_top: capture.header_top,
            header_bottom: capture.header_bottom,
            items: capture.items,
        });
    }
}

#[allow(clippy::too_many_arguments)]
fn collect_inline_text(
    doc: &BaseDocument,
    text_layout: &blitz_dom::node::TextLayout,
    content_x_px: f32,
    content_y_px: f32,
    opacity: f32,
    fallback_color: Rgba,
    inherited_decoration: Option<TextDecoration>,
    inherited_link: Option<&LinkTarget>,
    ctx: &mut WalkContext,
) {
    let text_arc: Arc<str> = Arc::from(text_layout.text.as_str());

    for line in text_layout.layout.lines() {
        let metrics = line.metrics();
        let line_top_pt = (content_y_px + metrics.min_coord) * PT_PER_PX;
        let line_bottom_pt = (content_y_px + metrics.max_coord) * PT_PER_PX;
        ctx.max_y_pt = ctx.max_y_pt.max(line_bottom_pt);

        let mut run_cursors: Vec<(usize, usize)> = Vec::new();

        for item in line.items() {
            let PositionedLayoutItem::GlyphRun(glyph_run) = item else {
                continue;
            };

            let run = glyph_run.run();
            let run_idx = run.index();
            let cursor = match run_cursors.iter_mut().find(|(idx, _)| *idx == run_idx) {
                Some((_, c)) => c,
                None => {
                    run_cursors.push((run_idx, 0));
                    &mut run_cursors.last_mut().unwrap().1
                }
            };

            let glyph_count = glyph_run.glyphs().count();
            if glyph_count == 0 {
                continue;
            }

            let font_data = run.font();
            let font_size_pt = run.font_size() * PT_PER_PX;
            if font_size_pt <= 0.01 {
                *cursor += glyph_count;
                continue;
            }

            let brush_node_id = glyph_run.style().brush.id;
            let brush_styles = doc.get_node(brush_node_id).and_then(|n| n.primary_styles());
            let color = brush_styles
                .as_deref()
                .map(|s| abs_color_to_rgba(s.clone_color().raw_components(), opacity))
                .unwrap_or(fallback_color);
            let decoration = brush_styles
                .as_deref()
                .and_then(|s| {
                    let ts = s.get_text();
                    let deco_color = abs_color_to_rgba(
                        s.resolve_color(&ts.text_decoration_color).raw_components(),
                        opacity,
                    );
                    parse_text_decoration(ts.text_decoration_line.bits(), deco_color)
                })
                .or(inherited_decoration);
            let inline_link = find_ancestor_link(doc, brush_node_id);
            let effective_link = inline_link.as_ref().or(inherited_link);

            let mut shaped_glyphs = Vec::with_capacity(glyph_count);
            for (glyph, cluster_range) in run
                .visual_clusters()
                .flat_map(|cluster| {
                    let range = cluster.text_range();
                    cluster.glyphs().map(move |g| (g, range.clone()))
                })
                .skip(*cursor)
                .take(glyph_count)
            {
                let safe_range = clamp_text_range(&text_arc, cluster_range);
                shaped_glyphs.push(ShapedGlyph {
                    id: glyph.id,
                    x_advance: glyph.advance * PT_PER_PX,
                    x_offset: glyph.x * PT_PER_PX,
                    y_offset: glyph.y * PT_PER_PX,
                    text_range: safe_range,
                });
            }

            *cursor += glyph_count;

            if shaped_glyphs.is_empty() {
                continue;
            }

            let blob_id = font_data.data.id();
            let font_bytes = ctx.fonts.blob_bytes(&font_data.data);

            let font = FontHandle {
                blob_id,
                data: font_bytes,
                index: font_data.index,
            };

            let start_x_pt = (content_x_px + glyph_run.offset()) * PT_PER_PX;
            let baseline_y_pt = (content_y_px + glyph_run.baseline()) * PT_PER_PX;
            let run_w_pt: f32 = shaped_glyphs.iter().map(|g| g.x_advance).sum();

            ctx.push_item(DisplayItem::GlyphRun {
                x: start_x_pt,
                y_baseline: baseline_y_pt,
                line_top: line_top_pt,
                line_bottom: line_bottom_pt,
                font,
                font_size: font_size_pt,
                color,
                text: Arc::clone(&text_arc),
                glyphs: shaped_glyphs,
                decoration,
            });

            if let Some(target) = effective_link
                && run_w_pt > 0.5
                && line_bottom_pt - line_top_pt > 0.5
            {
                ctx.push_item(DisplayItem::LinkAnnotation {
                    x: start_x_pt,
                    y: line_top_pt,
                    w: run_w_pt,
                    h: line_bottom_pt - line_top_pt,
                    target: target.clone(),
                });
            }
        }
    }
}

fn resolve_radius_pt<T>(lp: &T, basis_px: f32) -> f32
where
    T: std::fmt::Debug,
{
    // Parse simple computed pixel/percentage length debug representation cleanly
    // without taking a direct `stylo` crate dependency.
    let dbg = format!("{lp:?}");
    if let Some(rest) = dbg.strip_prefix("Length(")
        && let Some(num_str) = rest
            .split(|c: char| !c.is_ascii_digit() && c != '.' && c != '-')
            .find(|s| !s.is_empty())
        && let Ok(px) = num_str.parse::<f32>()
    {
        return (px * PT_PER_PX).max(0.0);
    }
    if let Some(rest) = dbg.strip_prefix("Percentage(")
        && let Some(num_str) = rest
            .split(|c: char| !c.is_ascii_digit() && c != '.' && c != '-')
            .find(|s| !s.is_empty())
        && let Ok(pct) = num_str.parse::<f32>()
    {
        return (pct * basis_px * PT_PER_PX).max(0.0);
    }
    0.0
}

fn resolve_base_url(base_dir: Option<&Path>) -> String {
    #[cfg(not(target_arch = "wasm32"))]
    {
        base_dir
            .and_then(|d| std::fs::canonicalize(d).ok())
            .map(|abs| format!("file://{}/", abs.display()))
            .unwrap_or_else(|| "file:///".to_string())
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = base_dir;
        "file:///".to_string()
    }
}

fn parse_border_style(dbg: &str) -> BorderStyle {
    match dbg.trim() {
        "Dotted" => BorderStyle::Dotted,
        "Dashed" => BorderStyle::Dashed,
        _ => BorderStyle::Solid,
    }
}

fn parse_text_decoration(bits: u8, color: Rgba) -> Option<TextDecoration> {
    // Stylo TextDecorationLine bitflags: UNDERLINE = 1 << 0, LINE_THROUGH = 1 << 2.
    let underline = (bits & (1 << 0)) != 0;
    let line_through = (bits & (1 << 2)) != 0;
    if !underline && !line_through {
        return None;
    }
    Some(TextDecoration {
        underline,
        line_through,
        color,
    })
}

fn parse_link_href(raw: &str) -> Option<LinkTarget> {
    let href = raw.trim();
    if href.is_empty() {
        return None;
    }
    if let Some(rest) = href.strip_prefix("wkrs-page://") {
        let (page_str, y_str) = rest.split_once('#').unwrap_or((rest, "0"));
        let page_1based = page_str.parse::<usize>().ok()?;
        let y_pt = y_str.parse::<i32>().unwrap_or(0);
        if page_1based >= 1 {
            return Some(LinkTarget::InternalPage { page_1based, y_pt });
        }
        return None;
    }
    let lower = href.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") || lower.starts_with("mailto:")
    {
        return Some(LinkTarget::Uri(href.to_string()));
    }
    None
}

fn find_ancestor_link(doc: &BaseDocument, mut node_id: usize) -> Option<LinkTarget> {
    for _ in 0..8 {
        let node = doc.get_node(node_id)?;
        if let NodeData::Element(el) = &node.data
            && el.name.local.as_ref().eq_ignore_ascii_case("a")
        {
            return el
                .attrs()
                .iter()
                .find(|a| a.name.local.as_ref().eq_ignore_ascii_case("href"))
                .and_then(|a| parse_link_href(&a.value));
        }
        node_id = node.parent?;
    }
    None
}

fn parse_object_fit(dbg: &str) -> ImageFit {
    match dbg.trim() {
        "Contain" => ImageFit::Contain,
        "Cover" => ImageFit::Cover,
        "None" => ImageFit::None,
        "ScaleDown" => ImageFit::ScaleDown,
        _ => ImageFit::Fill,
    }
}

fn preload_document_images(
    doc: &mut BaseDocument,
    base_dir: Option<&Path>,
    preloaded: &HashMap<String, Arc<Vec<u8>>>,
) -> HashMap<usize, LoadedImage> {
    let mut pending: Vec<(usize, String)> = Vec::new();
    let root_id = doc.root_element().id;
    collect_img_sources(doc, root_id, &mut pending);

    let cache = if preloaded.is_empty() {
        None
    } else {
        Some(preloaded)
    };
    let mut loaded = HashMap::new();
    for (node_id, src) in pending {
        if let Some(img) = load_image_src_with_cache(&src, base_dir, cache) {
            doc.load_resource(Resource::Image(
                node_id,
                ImageType::Image,
                img.intrinsic_width,
                img.intrinsic_height,
                Arc::new(Vec::new()),
            ));
            loaded.insert(node_id, img);
        }
    }
    loaded
}

fn collect_img_sources(doc: &BaseDocument, node_id: usize, out: &mut Vec<(usize, String)>) {
    let Some(node) = doc.get_node(node_id) else {
        return;
    };
    if let NodeData::Element(el) = &node.data
        && el.name.local.as_ref().eq_ignore_ascii_case("img")
        && let Some(src_attr) = el
            .attrs()
            .iter()
            .find(|a| a.name.local.as_ref().eq_ignore_ascii_case("src"))
    {
        out.push((node_id, src_attr.value.clone()));
    }
    for &child_id in &node.children {
        collect_img_sources(doc, child_id, out);
    }
}

/// Recursively serializes an inline `<svg>` DOM subtree into standalone SVG XML for `usvg`.
/// Ensures `xmlns="http://www.w3.org/2000/svg"` is present and substitutes `currentColor`.
fn serialize_svg_element(doc: &BaseDocument, node_id: usize, fallback_color: Rgba) -> String {
    let hex_color = format!(
        "#{:02x}{:02x}{:02x}",
        fallback_color.r, fallback_color.g, fallback_color.b
    );
    let mut out = String::with_capacity(512);
    write_svg_node(doc, node_id, true, &hex_color, &mut out);
    out
}

/// Ensures fragments start with `<!DOCTYPE html>` so `blitz-html`'s parser avoids quirks-mode
/// `println!("ERROR: Unexpected token")` output that would corrupt binary `stdout` pipes (`-`).
fn ensure_html_doctype(html: &str) -> String {
    let trimmed = html.trim_start();
    if trimmed.len() >= 9 && trimmed[..9].eq_ignore_ascii_case("<!doctype") {
        html.to_string()
    } else {
        format!("<!DOCTYPE html>\n{html}")
    }
}

/// Rewrites `display: table` (and `display: inline-table`) inside `style="..."` / `style='...'`
/// attributes on non-`<table>` elements (such as `mdnice` / `doocs/md` WeChat
/// `<h2 style="display: table; margin: 4em auto 2em; text-align: center;">`):
/// - `display: table` -> `display: block`. Because `stylo_taffy 0.2.0` maps `width: fit-content`
///   and `max-content` to `AUTO`, elements without an explicit `width:` are wrapped in a
///   minimal flex container (`flex-direction: column; align-items: center|flex-start`) so they
///   shrink-wrap to their content width (e.g. centered title underlines match Chrome) while
///   keeping the original element tag, heading anchor, and box styles intact.
/// - `display: inline-table` -> `display: inline-block`.
///
/// Attributes outside `style` (e.g. `data-display="table"`) are never modified.
fn normalize_non_table_display_table(html: &str) -> String {
    let lower = html.to_ascii_lowercase();
    if !lower.contains("display") || !lower.contains("table") || !lower.contains("style") {
        return html.to_string();
    }

    let mut out = String::with_capacity(html.len() + 64);
    let mut cursor = 0;

    while let Some(rel) = lower[cursor..].find('<') {
        let tag_start = cursor + rel;
        out.push_str(&html[cursor..tag_start]);

        let Some(gt_rel) = lower[tag_start..].find('>') else {
            out.push_str(&html[tag_start..]);
            return out;
        };
        let tag_end = tag_start + gt_rel + 1;
        let tag = &html[tag_start..tag_end];
        let tag_lower = &lower[tag_start..tag_end];

        if is_html_table_open_tag(tag_lower)
            || tag_lower.starts_with("</")
            || tag_lower.starts_with("<!")
            || tag_lower.starts_with("<?")
            || !tag_lower.contains("style")
            || !tag_lower.contains("display")
            || !tag_lower.contains("table")
        {
            out.push_str(tag);
            cursor = tag_end;
            continue;
        }

        let (rewritten_tag, wrap_align) = rewrite_tag_style_display_table(tag, tag_lower);
        if let Some(align) = wrap_align
            && let Some(tag_name) = extract_open_tag_name(tag_lower)
            && !tag_lower.trim_end().ends_with("/>")
            && let Some((inner_end, close_end)) = find_matching_close_tag(&lower, tag_end, tag_name)
        {
            out.push_str(&format!(
                r#"<div style="display: flex; flex-direction: column; align-items: {align};">"#
            ));
            out.push_str(&rewritten_tag);
            out.push_str(&normalize_non_table_display_table(
                &html[tag_end..inner_end],
            ));
            out.push_str(&html[inner_end..close_end]);
            out.push_str("</div>");
            cursor = close_end;
            continue;
        }

        out.push_str(&rewritten_tag);
        cursor = tag_end;
    }

    out.push_str(&html[cursor..]);
    out
}

fn is_html_table_open_tag(tag_lower: &str) -> bool {
    let Some(rest) = tag_lower.strip_prefix("<table") else {
        return false;
    };
    matches!(
        rest.as_bytes().first().copied(),
        Some(b'>' | b'/' | b' ' | b'\t' | b'\n' | b'\r')
    )
}

fn extract_open_tag_name(tag_lower: &str) -> Option<&str> {
    let rest = tag_lower.strip_prefix('<')?;
    let name_len = rest
        .bytes()
        .take_while(|b| b.is_ascii_alphanumeric() || *b == b'-')
        .count();
    (name_len > 0).then_some(&rest[..name_len])
}

/// Finds the byte range `(inner_end, close_end)` of the matching closing `</tag_name>`
/// starting at `search_from`, handling nested tags of the same name.
fn find_matching_close_tag(
    lower: &str,
    search_from: usize,
    tag_name: &str,
) -> Option<(usize, usize)> {
    let mut depth = 1usize;
    let mut cursor = search_from;
    let name_bytes = tag_name.as_bytes();

    while let Some(rel) = lower[cursor..].find('<') {
        let pos = cursor + rel;
        let bytes = lower.as_bytes();
        let rest = &bytes[pos + 1..];

        if let Some(after_slash) = rest.strip_prefix(b"/") {
            if after_slash.starts_with(name_bytes) {
                let next = after_slash.get(name_bytes.len()).copied();
                if matches!(next, Some(b'>' | b' ' | b'\t' | b'\n' | b'\r')) {
                    let close_gt = lower[pos..].find('>')?;
                    let close_end = pos + close_gt + 1;
                    depth -= 1;
                    if depth == 0 {
                        return Some((pos, close_end));
                    }
                    cursor = close_end;
                    continue;
                }
            }
        } else if rest.starts_with(name_bytes) {
            let next = rest.get(name_bytes.len()).copied();
            if matches!(next, Some(b'>' | b'/' | b' ' | b'\t' | b'\n' | b'\r')) {
                let open_gt = lower[pos..].find('>')?;
                let open_end = pos + open_gt + 1;
                if !lower[pos..open_end].trim_end().ends_with("/>") {
                    depth += 1;
                }
                cursor = open_end;
                continue;
            }
        }

        cursor = pos + 1;
    }

    None
}

/// Scans an opening HTML tag and rewrites only the values of `style="..."` / `style='...'`
/// attributes (ignoring e.g. `data-display="table"` or `data-style="..."`).
/// Returns the rewritten tag and an optional flex `align-items` value when the element
/// should be shrink-wrapped.
fn rewrite_tag_style_display_table(tag: &str, tag_lower: &str) -> (String, Option<&'static str>) {
    let bytes = tag_lower.as_bytes();
    let mut out = String::with_capacity(tag.len() + 16);
    let mut i = 0;
    let mut wrap_align: Option<&'static str> = None;

    while i < bytes.len() {
        let is_attr_boundary = i > 0 && bytes[i - 1].is_ascii_whitespace();
        if is_attr_boundary && bytes[i..].starts_with(b"style") {
            let mut j = i + "style".len();
            while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            if bytes.get(j) == Some(&b'=') {
                j += 1;
                while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                    j += 1;
                }
                if let Some(&quote) = bytes.get(j).filter(|&&b| b == b'"' || b == b'\'') {
                    let val_start = j + 1;
                    if let Some(val_rel) = bytes[val_start..].iter().position(|&b| b == quote) {
                        let val_end = val_start + val_rel;
                        let (rewritten_val, align) = rewrite_style_display_table(
                            &tag[val_start..val_end],
                            &tag_lower[val_start..val_end],
                        );
                        if align.is_some() {
                            wrap_align = align;
                        }
                        out.push_str(&tag[i..val_start]);
                        out.push_str(&rewritten_val);
                        out.push(quote as char);
                        i = val_end + 1;
                        continue;
                    }
                }
            }
        }
        let ch = tag[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }

    (out, wrap_align)
}

fn rewrite_style_display_table(style: &str, style_lower: &str) -> (String, Option<&'static str>) {
    let should_shrink_wrap = !has_explicit_css_width(style_lower);
    let mut out = String::with_capacity(style.len() + 16);
    let mut i = 0;
    let mut wrap_align: Option<&'static str> = None;
    let bytes = style_lower.as_bytes();

    while i < bytes.len() {
        let is_prop_boundary =
            i == 0 || matches!(bytes[i - 1], b';' | b' ' | b'\t' | b'\n' | b'\r');
        if is_prop_boundary && bytes[i..].starts_with(b"display") {
            let mut j = i + "display".len();
            while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            if j < bytes.len() && bytes[j] == b':' {
                j += 1;
                while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                    j += 1;
                }
                if bytes[j..].starts_with(b"inline-table") {
                    let after = j + "inline-table".len();
                    let next_byte = bytes.get(after).copied();
                    let is_bare = matches!(
                        next_byte,
                        None | Some(b';' | b' ' | b'\t' | b'\n' | b'\r' | b'!')
                    );
                    if is_bare {
                        out.push_str(&style[i..j]);
                        out.push_str("inline-block");
                        i = after;
                        continue;
                    }
                } else if bytes[j..].starts_with(b"table") {
                    let after_table = j + "table".len();
                    let next_byte = bytes.get(after_table).copied();
                    let is_bare_table = matches!(
                        next_byte,
                        None | Some(b';' | b' ' | b'\t' | b'\n' | b'\r' | b'!')
                    );
                    if is_bare_table {
                        out.push_str(&style[i..j]);
                        out.push_str("block");
                        i = after_table;
                        if should_shrink_wrap && wrap_align.is_none() {
                            wrap_align = Some(if has_auto_horizontal_margin(style_lower) {
                                "center"
                            } else {
                                "flex-start"
                            });
                        }
                        continue;
                    }
                }
            }
        }
        let ch = style[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }

    (out, wrap_align)
}

/// Returns true if a CSS declaration list contains `margin` (or `margin-left`/`margin-right`)
/// with an `auto` keyword, indicating horizontal centering.
fn has_auto_horizontal_margin(style_lower: &str) -> bool {
    style_lower.split(';').any(|decl| {
        let Some((prop, val)) = decl.split_once(':') else {
            return false;
        };
        let prop = prop.trim();
        let is_horiz_margin = matches!(
            prop,
            "margin" | "margin-left" | "margin-right" | "margin-inline"
        );
        is_horiz_margin && val.split_whitespace().any(|tok| tok == "auto")
    })
}

/// Returns true if a CSS declaration list already contains an explicit `width:` declaration
/// (excluding `min-width`, `max-width`, `border-width`, etc.).
fn has_explicit_css_width(style_lower: &str) -> bool {
    let bytes = style_lower.as_bytes();
    let mut i = 0;
    while let Some(rel) = style_lower[i..].find("width") {
        let pos = i + rel;
        let prev = pos.checked_sub(1).and_then(|idx| bytes.get(idx)).copied();
        let is_bare_prop_name = matches!(prev, None | Some(b';' | b' ' | b'\t' | b'\n' | b'\r'));
        if is_bare_prop_name {
            let mut j = pos + "width".len();
            while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            if bytes.get(j) == Some(&b':') {
                return true;
            }
        }
        i = pos + "width".len();
    }
    false
}

fn write_svg_node(
    doc: &BaseDocument,
    node_id: usize,
    is_root: bool,
    current_color: &str,
    out: &mut String,
) {
    let Some(node) = doc.get_node(node_id) else {
        return;
    };
    match &node.data {
        NodeData::Text(t) => {
            escape_xml_text(&t.content, out);
        }
        NodeData::Element(el) => {
            let tag = el.name.local.as_ref();
            out.push('<');
            out.push_str(tag);

            let mut has_xmlns = false;
            for attr in el.attrs() {
                let name = attr.name.local.as_ref();
                if name == "xmlns" {
                    has_xmlns = true;
                }
                let val = if attr.value.contains("currentColor") {
                    attr.value.replace("currentColor", current_color)
                } else {
                    attr.value.clone()
                };
                out.push(' ');
                out.push_str(name);
                out.push_str("=\"");
                escape_xml_attr(&val, out);
                out.push('"');
            }
            if is_root && !has_xmlns {
                out.push_str(r#" xmlns="http://www.w3.org/2000/svg""#);
            }

            if node.children.is_empty() {
                out.push_str("/>");
            } else {
                out.push('>');
                for &child_id in &node.children {
                    write_svg_node(doc, child_id, false, current_color, out);
                }
                out.push_str("</");
                out.push_str(tag);
                out.push('>');
            }
        }
        _ => {}
    }
}

fn escape_xml_text(s: &str, out: &mut String) {
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(ch),
        }
    }
}

fn escape_xml_attr(s: &str, out: &mut String) {
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(ch),
        }
    }
}

fn extract_document_title(doc: &BaseDocument, node_id: usize) -> Option<String> {
    let node = doc.get_node(node_id)?;
    if let NodeData::Element(el) = &node.data
        && el.name.local.as_ref().eq_ignore_ascii_case("title")
    {
        let text = collect_plain_text(doc, node_id);
        let trimmed = text.trim();
        if !trimmed.is_empty() {
            return Some(trimmed.to_string());
        }
    }
    for &child_id in &node.children {
        if let Some(found) = extract_document_title(doc, child_id) {
            return Some(found);
        }
    }
    None
}

fn abs_color_to_rgba(raw: &[f32; 4], opacity: f32) -> Rgba {
    let r = (raw[0].clamp(0.0, 1.0) * 255.0).round() as u8;
    let g = (raw[1].clamp(0.0, 1.0) * 255.0).round() as u8;
    let b = (raw[2].clamp(0.0, 1.0) * 255.0).round() as u8;
    let a = (raw[3].clamp(0.0, 1.0) * opacity).clamp(0.0, 1.0);
    Rgba { r, g, b, a }
}

fn clamp_text_range(text: &str, range: Range<usize>) -> Range<usize> {
    let len = text.len();
    let start = range.start.min(len);
    let end = range.end.min(len).max(start);
    if text.is_char_boundary(start) && text.is_char_boundary(end) {
        start..end
    } else {
        0..0
    }
}

fn heading_level(tag: &str) -> Option<u8> {
    match tag {
        "h1" => Some(1),
        "h2" => Some(2),
        "h3" => Some(3),
        _ => None,
    }
}

fn collect_plain_text(doc: &BaseDocument, node_id: usize) -> String {
    let mut out = String::new();
    collect_plain_text_rec(doc, node_id, &mut out);
    out
}

fn collect_plain_text_rec(doc: &BaseDocument, node_id: usize, out: &mut String) {
    let Some(node) = doc.get_node(node_id) else {
        return;
    };
    if let NodeData::Text(t) = &node.data {
        out.push_str(&t.content);
    }
    for &child_id in &node.children {
        collect_plain_text_rec(doc, child_id, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::paginate::paginate_display_list;

    #[test]
    fn border_collapse_deduplicates_shared_cell_edges() {
        let html = r#"<!DOCTYPE html><html><head><style>
            table { border-collapse: collapse; width: 300px; }
            th, td { border: 1px solid #334155; padding: 6px; }
        </style></head><body>
            <table>
                <thead><tr><th>A</th><th>B</th></tr></thead>
                <tbody>
                    <tr><td>1</td><td>2</td></tr>
                    <tr><td>3</td><td>4</td></tr>
                </tbody>
            </table>
        </body></html>"#;

        let dl = layout_html(html, &RenderOptions::default()).expect("layout should succeed");
        // Collect all emitted vertical and horizontal border segments.
        let mut h_segments: Vec<(i32, i32, i32)> = Vec::new();
        let mut v_segments: Vec<(i32, i32, i32)> = Vec::new();
        for item in &dl.items {
            if let DisplayItem::Border {
                x, y, w, h, widths, ..
            } = item
            {
                if widths[0] > 0.01 {
                    h_segments.push((y.round() as i32, x.round() as i32, (x + w).round() as i32));
                }
                if widths[2] > 0.01 {
                    h_segments.push((
                        (y + h).round() as i32,
                        x.round() as i32,
                        (x + w).round() as i32,
                    ));
                }
                if widths[3] > 0.01 {
                    v_segments.push((x.round() as i32, y.round() as i32, (y + h).round() as i32));
                }
                if widths[1] > 0.01 {
                    v_segments.push((
                        (x + w).round() as i32,
                        y.round() as i32,
                        (y + h).round() as i32,
                    ));
                }
            }
        }

        // Verify zero duplicate vertical segments (interior shared divider between col A and col B
        // must only appear once per row, never doubled).
        let mut sorted_v = v_segments.clone();
        sorted_v.sort();
        sorted_v.dedup();
        assert_eq!(
            v_segments.len(),
            sorted_v.len(),
            "found duplicate overlapping vertical borders: {v_segments:?}"
        );

        let mut sorted_h = h_segments.clone();
        sorted_h.sort();
        sorted_h.dedup();
        assert_eq!(
            h_segments.len(),
            sorted_h.len(),
            "found duplicate overlapping horizontal borders: {h_segments:?}"
        );
    }

    #[test]
    fn colspan_and_rowspan_table_lays_out_and_paginates_without_overlap() {
        let html = r#"<!DOCTYPE html><html><head><style>
            body { margin: 0; font-family: sans-serif; font-size: 12px; }
            table { border-collapse: collapse; width: 100%; }
            th, td { border: 1px solid #cbd5e1; padding: 6px; }
        </style></head><body>
            <table>
                <thead>
                    <tr><th colspan="3">Summary Header</th></tr>
                    <tr><th>Group</th><th>Item</th><th>Value</th></tr>
                </thead>
                <tbody>
                    <tr>
                        <td rowspan="2">Alpha</td>
                        <td>First</td>
                        <td>100</td>
                    </tr>
                    <tr>
                        <td>Second</td>
                        <td>200</td>
                    </tr>
                    <tr>
                        <td colspan="2">Total</td>
                        <td>300</td>
                    </tr>
                </tbody>
            </table>
        </body></html>"#;

        let dl = layout_html(html, &RenderOptions::default()).expect("layout should succeed");
        let text_runs: Vec<(f32, f32, String)> = dl
            .items
            .iter()
            .filter_map(|item| match item {
                DisplayItem::GlyphRun {
                    x,
                    y_baseline,
                    text,
                    glyphs,
                    ..
                } if !glyphs.is_empty() => {
                    let s: String = glyphs
                        .iter()
                        .filter_map(|g| text.get(g.text_range.clone()))
                        .collect();
                    Some((*x, *y_baseline, s))
                }
                _ => None,
            })
            .collect();

        assert!(!text_runs.is_empty(), "expected laid-out table text runs");
        for label in ["Summary", "Alpha", "First", "Second", "Total", "300"] {
            assert!(
                text_runs.iter().any(|(_, _, s)| s.contains(label)),
                "missing table cell text '{label}' in {text_runs:?}"
            );
        }

        // Verify two distinct text cells don't land on the exact same (x, y) baseline coordinate.
        for i in 0..text_runs.len() {
            for j in (i + 1)..text_runs.len() {
                let (x1, y1, ref s1) = text_runs[i];
                let (x2, y2, ref s2) = text_runs[j];
                let same_pos = (x1 - x2).abs() < 2.0 && (y1 - y2).abs() < 2.0;
                assert!(
                    !same_pos || s1 == s2,
                    "overlapping table cells '{s1}' and '{s2}' at ({x1}, {y1})"
                );
            }
        }

        // Ensure pagination handles the merged table cleanly.
        let paginated = paginate_display_list(dl, 400.0);
        assert_eq!(paginated.pages.len(), 1);
    }

    #[test]
    fn renders_heading_with_display_table_inline_style() {
        let html = r#"<!DOCTYPE html><html><body style="margin:0;background:#fff;">
            <h2 style="display: table; padding: 0 0.2em; margin: 2em auto 1em; font-size: 18px; text-align: center; color: #0F4C81;">
                <span>最佳实践</span>
            </h2>
            <p>Body paragraph</p>
        </body></html>"#;
        let dl = layout_html(html, &RenderOptions::default()).expect("layout should succeed");
        let text: String = dl
            .items
            .iter()
            .filter_map(|item| match item {
                DisplayItem::GlyphRun { text, .. } => Some(text.as_ref()),
                _ => None,
            })
            .collect();
        assert!(
            text.contains("最佳实践"),
            "expected display:table heading text to be laid out, got {text:?}"
        );
        assert!(
            dl.headings.iter().any(|h| h.title.contains("最佳实践")),
            "expected heading anchor to be recorded"
        );
    }

    #[test]
    fn shrink_wraps_display_table_heading_underline_and_centers() {
        let opts = RenderOptions::default();
        let content_width = opts.content_width_pt();
        let html = r#"<!DOCTYPE html><html><body style="margin:0;background:#fff;">
            <h1 style="display: table; border-bottom: 2px solid #0F4C81; margin: 0 auto 1em; font-size: 20px;">
                FastAPI Base Startup
            </h1>
        </body></html>"#;
        let dl = layout_html(html, &opts).expect("layout should succeed");
        let border = dl
            .items
            .iter()
            .find_map(|item| match item {
                DisplayItem::Border { x, w, widths, .. } if widths[2] > 0.5 => Some((*x, *w)),
                _ => None,
            })
            .expect("expected bottom border on display:table h1");
        assert!(
            border.1 < content_width * 0.75,
            "expected shrink-wrapped border width < 75% of content width ({content_width}), got {}",
            border.1
        );
        let center_x = border.0 + border.1 / 2.0;
        let expected_center = content_width / 2.0;
        assert!(
            (center_x - expected_center).abs() < 4.0,
            "expected centered border around {expected_center}, got {center_x} (x={}, w={})",
            border.0,
            border.1
        );
    }

    #[test]
    fn normalizes_display_table_only_inside_style_attributes() {
        let html = r#"<div data-display="display: table" data-style="display: table" style="display: inline-table; color: red;"></div>
            <p style='display: table !important; min-width: 50px'>hi</p>
            <section style="display: table; width: 80%;">keep width</section>
            <table style="display: table;"><tr><td>cell</td></tr></table>"#;
        let out = normalize_non_table_display_table(html);
        assert!(
            out.contains(r#"data-display="display: table""#),
            "must not touch non-style attributes: {out}"
        );
        assert!(
            out.contains(r#"data-style="display: table""#),
            "must not touch data-style attribute: {out}"
        );
        assert!(
            out.contains(r#"style="display: inline-block; color: red;""#),
            "expected inline-table -> inline-block: {out}"
        );
        assert!(
            out.contains(
                r#"<div style="display: flex; flex-direction: column; align-items: flex-start;"><p style='display: block !important; min-width: 50px'>hi</p></div>"#
            ),
            "expected flex shrink-wrap, !important preserved, and min-width ignored: {out}"
        );
        assert!(
            out.contains(r#"<section style="display: block; width: 80%;">keep width</section>"#),
            "expected explicit width preserved without flex wrapper: {out}"
        );
        assert!(
            out.contains(r#"<table style="display: table;">"#),
            "must not modify <table> element: {out}"
        );
    }

    #[test]
    fn captures_outer_box_shadow_and_skips_inset() {
        let html = r#"<!DOCTYPE html><html><body style="margin:0;">
            <div style="width:120px;height:60px;border-radius:8px;box-shadow:2px 4px 12px 1px rgba(15,23,42,0.2), inset 0 1px 2px rgba(0,0,0,0.5);">card</div>
        </body></html>"#;
        let dl = layout_html(html, &RenderOptions::default()).expect("layout should succeed");
        let shadows: Vec<_> = dl
            .items
            .iter()
            .filter_map(|item| match item {
                DisplayItem::BoxShadow {
                    offset_x,
                    offset_y,
                    blur,
                    spread,
                    color,
                    ..
                } => Some((*offset_x, *offset_y, *blur, *spread, *color)),
                _ => None,
            })
            .collect();
        assert_eq!(shadows.len(), 1, "expected 1 outer shadow (inset skipped)");
        let (ox, oy, blur, spread, color) = shadows[0];
        assert!((ox - 1.5).abs() < 0.2, "ox={ox}");
        assert!((oy - 3.0).abs() < 0.2, "oy={oy}");
        assert!((blur - 9.0).abs() < 0.2, "blur={blur}");
        assert!((spread - 0.75).abs() < 0.2, "spread={spread}");
        assert!(color.is_visible());
    }

    #[test]
    fn captures_text_decoration_underline_and_line_through() {
        let html = r#"<!DOCTYPE html><html><body style="margin:0;">
            <p><span style="text-decoration: underline; text-decoration-color: #dc2626;">Underlined</span></p>
            <p><span style="text-decoration: line-through;">Deleted</span></p>
        </body></html>"#;
        let dl = layout_html(html, &RenderOptions::default()).expect("layout should succeed");
        let mut saw_underline = false;
        let mut saw_line_through = false;
        let mut debug_runs = Vec::new();
        for item in &dl.items {
            if let DisplayItem::GlyphRun {
                text, decoration, ..
            } = item
            {
                debug_runs.push((text.to_string(), *decoration));
                if let Some(deco) = decoration {
                    if text.contains("Underlined") && deco.underline && deco.color.r > 180 {
                        saw_underline = true;
                    }
                    if text.contains("Deleted") && deco.line_through {
                        saw_line_through = true;
                    }
                }
            }
        }
        assert!(
            saw_underline,
            "expected underline decoration with red color, got: {debug_runs:?}"
        );
        assert!(
            saw_line_through,
            "expected line-through decoration, got: {debug_runs:?}"
        );
    }

    #[test]
    fn emits_balanced_clips_for_overflow_hidden() {
        let html = r#"<!DOCTYPE html><html><body style="margin:0;">
            <div style="width:120px;height:40px;overflow:hidden;border-radius:6px;">
                <div style="width:200px;height:80px;background:#3b82f6;">clipped</div>
            </div>
        </body></html>"#;
        let dl = layout_html(html, &RenderOptions::default()).expect("layout should succeed");
        let mut depth = 0isize;
        let mut max_depth = 0isize;
        for item in &dl.items {
            match item {
                DisplayItem::PushClip { .. } => {
                    depth += 1;
                    max_depth = max_depth.max(depth);
                }
                DisplayItem::PopClip => {
                    depth -= 1;
                    assert!(depth >= 0, "PopClip without matching PushClip");
                }
                _ => {}
            }
        }
        assert_eq!(depth, 0, "PushClip/PopClip must be balanced");
        assert_eq!(max_depth, 1, "expected overflow:hidden clip");
    }

    #[test]
    fn captures_external_and_internal_link_annotations() {
        let html = r#"<!DOCTYPE html><html><body style="margin:0;">
            <p><a href="https://example.com/docs">Docs</a></p>
            <p><a href="mailto:hi@example.com">Email</a></p>
            <a href="wkrs-page://3#42" style="display:block;height:20px;">Chapter 3</a>
        </body></html>"#;
        let dl = layout_html(html, &RenderOptions::default()).expect("layout should succeed");
        let has_https = dl.items.iter().any(|i| {
            matches!(i, DisplayItem::LinkAnnotation { target: LinkTarget::Uri(u), .. } if u == "https://example.com/docs")
        });
        let has_mailto = dl.items.iter().any(|i| {
            matches!(i, DisplayItem::LinkAnnotation { target: LinkTarget::Uri(u), .. } if u == "mailto:hi@example.com")
        });
        let has_internal = dl.items.iter().any(|i| {
            matches!(
                i,
                DisplayItem::LinkAnnotation {
                    target: LinkTarget::InternalPage {
                        page_1based: 3,
                        y_pt: 42
                    },
                    ..
                }
            )
        });
        assert!(has_https, "expected https URI link annotation");
        assert!(has_mailto, "expected mailto URI link annotation");
        assert!(has_internal, "expected internal TOC page link annotation");
    }

    #[test]
    fn renders_stylesheet_linear_gradient_inside_overflow_hidden() {
        let html = r#"<!DOCTYPE html><html><head><style>
            .card-soft { background: #ffffff; border-radius: 16px; overflow: hidden; }
            .banner { background: linear-gradient(135deg, #2563eb, #38bdf8); color: #ffffff; padding: 18px 24px; }
        </style></head><body style="margin:0;">
            <div class="card-soft">
                <div class="banner">Banner Title</div>
            </div>
        </body></html>"#;
        let dl = layout_html(html, &RenderOptions::default()).expect("layout should succeed");
        let clip_idx = dl
            .items
            .iter()
            .position(|i| matches!(i, DisplayItem::PushClip { .. }))
            .expect("expected PushClip for .card-soft");
        let grad_idx = dl
            .items
            .iter()
            .position(|i| matches!(i, DisplayItem::LinearGradientRect { .. }))
            .expect("expected LinearGradientRect from stylesheet .banner rule");
        let pop_idx = dl
            .items
            .iter()
            .rposition(|i| matches!(i, DisplayItem::PopClip))
            .expect("expected PopClip for .card-soft");
        assert!(
            clip_idx < grad_idx && grad_idx < pop_idx,
            "expected stylesheet gradient painted inside overflow:hidden clip (clip={clip_idx}, grad={grad_idx}, pop={pop_idx})"
        );
    }
}
