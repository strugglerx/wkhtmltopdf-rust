use std::sync::Arc;

use anyhow::Result;
use tracing::debug;

use crate::engine::chrome::{
    ChromeConfig, PageTemplateContext, render_all_footer_bands, render_all_header_bands,
};
use crate::engine::css_page::parse_css_page_rules;
use crate::engine::fonts::SharedFontState;
use crate::engine::layout::layout_html_with_fonts;
use crate::engine::overlay::{
    PagingSealConfig, StampConfig, WatermarkConfig, resolve_watermark_font,
};
use crate::engine::paginate::paginate_display_list;
use crate::engine::pdf::render_document_to_pdf_with_metadata;
use crate::engine::{
    ComposedPage, DisplayItem, DocumentOverlays, Margins, Orientation, PageSize, PageSlice,
    RenderOptions, mm_to_pt,
};
use crate::pipeline::toc::{
    HeadingEntry, TocOptions, TocTheme, active_section_for_page, build_outline,
    displayed_page_number, render_toc_html,
};
use crate::types::PdfMetadata;

/// Full multi-segment document pipeline request shared by CLI, HTTP server, and WASM modes.
#[derive(Debug, Clone)]
pub struct DocumentPipelineRequest {
    pub body_html: String,
    pub cover_html: Option<String>,
    pub back_cover_html: Option<String>,
    pub toc: bool,
    pub toc_title: String,
    pub toc_subtitle: Option<String>,
    pub toc_theme: TocTheme,
    pub toc_depth: u8,
    pub toc_css: Option<String>,
    pub toc_html: Option<String>,
    /// When `true` (or when `toc_header_html`/`toc_footer_html` is provided), render running
    /// headers/footers on TOC pages as well (`{{section}}` = `toc_title`).
    pub toc_header_footer: bool,
    pub toc_header_html: Option<String>,
    pub toc_footer_html: Option<String>,
    pub options: RenderOptions,
    pub chrome: ChromeConfig,
    pub watermark: Option<WatermarkConfig>,
    pub stamp: Option<StampConfig>,
    pub paging_seal: Option<PagingSealConfig>,
}

struct BodySegmentPage {
    items: Arc<Vec<DisplayItem>>,
    slice: PageSlice,
    options: RenderOptions,
}

/// Executes the full multi-segment PDF pipeline:
/// `[Optional full-bleed Cover] + [Optional Auto-TOC] + [Body (supporting mixed Portrait/Landscape sections) with running Header/Footer] + [Optional full-bleed Back Cover]`
/// assembled into a single `krilla::Document` with shared font subsetting, PDF Outlines,
/// and enterprise overlays (watermark, official stamp, cross-page paging seal / 骑缝章).
pub fn render_document(req: &DocumentPipelineRequest) -> Result<Vec<u8>> {
    let mut fonts =
        SharedFontState::new_with_bytes(req.options.font_dir.as_deref(), &req.options.custom_fonts);
    let mut composed_pages: Vec<ComposedPage> = Vec::new();

    // 0. Apply CSS `@page` rules when request uses default geometry (explicit options take precedence).
    let css_page = parse_css_page_rules(&req.body_html);
    let mut base_options = req.options.clone();
    if base_options.page_size == PageSize::A4
        && let Some(sz) = css_page.size
    {
        base_options.page_size = sz;
    }
    if base_options.orientation == Orientation::Portrait
        && let Some(ori) = css_page.orientation
    {
        base_options.orientation = ori;
    }
    if base_options.margins == Margins::default()
        && let Some([t, r, b, l]) = css_page.margins_mm
    {
        if let Some(v) = t {
            base_options.margins.top_pt = mm_to_pt(v).max(0.0);
        }
        if let Some(v) = r {
            base_options.margins.right_pt = mm_to_pt(v).max(0.0);
        }
        if let Some(v) = b {
            base_options.margins.bottom_pt = mm_to_pt(v).max(0.0);
        }
        if let Some(v) = l {
            base_options.margins.left_pt = mm_to_pt(v).max(0.0);
        }
    }

    // 1. Optional Cover (full-bleed zero margins, no running header/footer, no overlays).
    let cover_page_count = if let Some(ref cover_html) = req.cover_html {
        let cover_opts = base_options.with_margins(Margins::zero());
        let cover_dl = layout_html_with_fonts(cover_html, &cover_opts, &mut fonts)?;
        let cover_paginated = paginate_display_list(cover_dl, cover_opts.content_height_pt());
        let count = cover_paginated.pages.len();
        for slice in cover_paginated.pages {
            composed_pages.push(ComposedPage {
                items: cover_paginated.items.clone(),
                slice,
                options: cover_opts.clone(),
                header: None,
                footer: None,
                allow_overlays: false,
            });
        }
        count
    } else {
        0
    };

    // 2. Body layout & pagination (supports mixed `<section data-orientation="landscape|portrait">`).
    let segments = split_orientation_sections(&req.body_html, base_options.orientation);
    let mut body_pages: Vec<BodySegmentPage> = Vec::new();
    let mut all_headings: Vec<HeadingEntry> = Vec::new();
    let mut body_title = String::new();

    for (seg_orientation, seg_html) in segments {
        let mut seg_opts = base_options.clone();
        seg_opts.orientation = seg_orientation;

        let seg_dl = layout_html_with_fonts(&seg_html, &seg_opts, &mut fonts)?;
        if body_title.is_empty()
            && let Some(t) = seg_dl.title.clone()
        {
            body_title = t;
        }
        let seg_paginated = paginate_display_list(seg_dl, seg_opts.content_height_pt());
        let page_base = body_pages.len();

        for mut h in seg_paginated.headings {
            h.page += page_base;
            all_headings.push(h);
        }
        for slice in seg_paginated.pages {
            body_pages.push(BodySegmentPage {
                items: seg_paginated.items.clone(),
                slice,
                options: seg_opts.clone(),
            });
        }
    }

    let total_body_pages = body_pages.len();

    let date_str = current_date_ymd();

    // 3. Optional Auto-TOC (two-pass: uses exact body heading page numbers matching body footers).
    let toc_page_count = if req.toc && !all_headings.is_empty() {
        let toc_html = render_toc_html(
            &all_headings,
            &TocOptions {
                title: req.toc_title.clone(),
                subtitle: req.toc_subtitle.clone(),
                theme: req.toc_theme,
                max_depth: req.toc_depth.clamp(1, 3),
                page_offset: req.chrome.page_offset,
                custom_css: req.toc_css.clone(),
                custom_html_template: req.toc_html.clone(),
            },
        )?;
        let toc_dl = layout_html_with_fonts(&toc_html, &base_options, &mut fonts)?;
        let toc_paginated = paginate_display_list(toc_dl, base_options.content_height_pt());
        let count = toc_paginated.pages.len();

        let use_toc_chrome =
            req.toc_header_footer || req.toc_header_html.is_some() || req.toc_footer_html.is_some();

        let (mut toc_headers, mut toc_footers) = if use_toc_chrome {
            let mut toc_chrome = req.chrome.clone();
            toc_chrome.no_header_on_first_page = false;
            toc_chrome.no_footer_on_first_page = false;
            if let Some(ref hdr) = req.toc_header_html {
                toc_chrome.header_html = Some(hdr.clone());
            }
            if let Some(ref ftr) = req.toc_footer_html {
                toc_chrome.footer_html = Some(ftr.clone());
            }

            let toc_contexts: Vec<PageTemplateContext> = (0..count)
                .map(|idx| PageTemplateContext {
                    page: (idx + 1) as i32,
                    total_pages: count as i32,
                    title: body_title.clone(),
                    section: req.toc_title.clone(),
                    date: date_str.clone(),
                })
                .collect();

            let hdrs = if toc_chrome.has_header() {
                render_all_header_bands(&toc_chrome, &toc_contexts, &base_options, &mut fonts)?
            } else {
                vec![None; count]
            };
            let ftrs = if toc_chrome.has_footer() {
                render_all_footer_bands(&toc_chrome, &toc_contexts, &base_options, &mut fonts)?
            } else {
                vec![None; count]
            };
            (hdrs, ftrs)
        } else {
            (vec![None; count], vec![None; count])
        };

        for (idx, slice) in toc_paginated.pages.into_iter().enumerate() {
            composed_pages.push(ComposedPage {
                items: toc_paginated.items.clone(),
                slice,
                options: base_options.clone(),
                header: toc_headers[idx].take(),
                footer: toc_footers[idx].take(),
                allow_overlays: false,
            });
        }
        count
    } else {
        0
    };

    let body_start_page_0idx = cover_page_count + toc_page_count;
    let total_displayed_pages = total_body_pages as i32;

    // 4. Compose Body pages with batched running headers & footers (grouped by orientation
    //    so Landscape pages get full-width 841.89pt headers/footers and Portrait pages get 595.28pt!).
    let template_contexts: Vec<PageTemplateContext> = (0..total_body_pages)
        .map(|idx| {
            let body_page_1based = idx + 1;
            PageTemplateContext {
                page: displayed_page_number(body_page_1based, req.chrome.page_offset),
                total_pages: total_displayed_pages,
                title: body_title.clone(),
                section: active_section_for_page(&all_headings, body_page_1based),
                date: date_str.clone(),
            }
        })
        .collect();

    let mut headers = vec![None; total_body_pages];
    let mut footers = vec![None; total_body_pages];

    for orientation in [Orientation::Portrait, Orientation::Landscape] {
        let indices: Vec<usize> = body_pages
            .iter()
            .enumerate()
            .filter(|(_, p)| p.options.orientation == orientation)
            .map(|(i, _)| i)
            .collect();
        if indices.is_empty() {
            continue;
        }
        let mut ori_opts = base_options.clone();
        ori_opts.orientation = orientation;
        let sub_contexts: Vec<PageTemplateContext> = indices
            .iter()
            .map(|&i| template_contexts[i].clone())
            .collect();

        let suppress_first_chrome = css_page.first_hide_header_footer;
        if req.chrome.has_header() {
            let mut sub_headers =
                render_all_header_bands(&req.chrome, &sub_contexts, &ori_opts, &mut fonts)?;
            for (sub_i, &orig_i) in indices.iter().enumerate() {
                if orig_i == 0 && (req.chrome.no_header_on_first_page || suppress_first_chrome) {
                    continue;
                }
                headers[orig_i] = sub_headers[sub_i].take();
            }
        }
        if req.chrome.has_footer() {
            let mut sub_footers =
                render_all_footer_bands(&req.chrome, &sub_contexts, &ori_opts, &mut fonts)?;
            for (sub_i, &orig_i) in indices.iter().enumerate() {
                if orig_i == 0 && (req.chrome.no_footer_on_first_page || suppress_first_chrome) {
                    continue;
                }
                footers[orig_i] = sub_footers[sub_i].take();
            }
        }
    }

    for (idx, mut bp) in body_pages.into_iter().enumerate() {
        if idx == 0
            && let Some([t, r, b, l]) = css_page.first_margins_mm
        {
            if let Some(v) = t {
                bp.options.margins.top_pt = mm_to_pt(v).max(0.0);
            }
            if let Some(v) = r {
                bp.options.margins.right_pt = mm_to_pt(v).max(0.0);
            }
            if let Some(v) = b {
                bp.options.margins.bottom_pt = mm_to_pt(v).max(0.0);
            }
            if let Some(v) = l {
                bp.options.margins.left_pt = mm_to_pt(v).max(0.0);
            }
        }
        composed_pages.push(ComposedPage {
            items: bp.items,
            slice: bp.slice,
            options: bp.options,
            header: headers[idx].take(),
            footer: footers[idx].take(),
            allow_overlays: true,
        });
    }

    // 5. Optional Back Cover (full-bleed zero margins, no running header/footer, no overlays).
    let back_cover_page_count = if let Some(ref back_cover_html) = req.back_cover_html {
        let back_opts = base_options.with_margins(Margins::zero());
        let back_dl = layout_html_with_fonts(back_cover_html, &back_opts, &mut fonts)?;
        let back_paginated = paginate_display_list(back_dl, back_opts.content_height_pt());
        let count = back_paginated.pages.len();
        for slice in back_paginated.pages {
            composed_pages.push(ComposedPage {
                items: back_paginated.items.clone(),
                slice,
                options: back_opts.clone(),
                header: None,
                footer: None,
                allow_overlays: false,
            });
        }
        count
    } else {
        0
    };

    let total_physical_pages = composed_pages.len();
    let outline = build_outline(
        &all_headings,
        body_start_page_0idx,
        total_physical_pages,
        base_options.margins.top_pt,
    );

    let effective_metadata = PdfMetadata {
        title: req.options.metadata.title.clone().or_else(|| {
            if body_title.trim().is_empty() {
                None
            } else {
                Some(body_title.clone())
            }
        }),
        author: req.options.metadata.author.clone(),
        subject: req.options.metadata.subject.clone(),
    };

    let watermark_font = if req.watermark.is_some() {
        fonts
            .first_custom_krilla_font()
            .or_else(|| resolve_watermark_font(base_options.font_dir.as_deref()))
    } else {
        None
    };

    let overlays = DocumentOverlays {
        watermark: req.watermark.clone(),
        watermark_font,
        stamp: req.stamp.clone(),
        paging_seal: req.paging_seal.clone(),
    };

    debug!(
        cover_pages = cover_page_count,
        toc_pages = toc_page_count,
        body_pages = total_body_pages,
        back_cover_pages = back_cover_page_count,
        total_physical_pages,
        has_outline = outline.is_some(),
        has_watermark = overlays.watermark.is_some(),
        has_stamp = overlays.stamp.is_some(),
        has_paging_seal = overlays.paging_seal.is_some(),
        "rendering unified multi-segment PDF document"
    );

    render_document_to_pdf_with_metadata(&composed_pages, outline, &overlays, &effective_metadata)
}

/// Renders the entire body HTML as a single continuous tall PDF page (no page breaks),
/// intended to be rasterized into a single tall PNG/JPEG (`--long-image` / `wkhtmltoimage` mode).
pub fn render_long_image_pdf(req: &DocumentPipelineRequest) -> Result<Vec<u8>> {
    let mut fonts =
        SharedFontState::new_with_bytes(req.options.font_dir.as_deref(), &req.options.custom_fonts);
    let body_dl = layout_html_with_fonts(&req.body_html, &req.options, &mut fonts)?;
    let content_h = body_dl.total_height_pt.max(32.0);
    // PDF 1.7 standard page height cap (14,400 pt = 200 inches).
    let total_page_h =
        (content_h + req.options.margins.top_pt + req.options.margins.bottom_pt).min(14_400.0);

    let mut tall_opts = req.options.clone();
    tall_opts.custom_page_height_pt = Some(total_page_h);

    let slice = PageSlice {
        start_y: 0.0,
        end_y: content_h
            .min(total_page_h - tall_opts.margins.top_pt - tall_opts.margins.bottom_pt)
            .max(32.0),
        repeated_header: None,
    };

    let watermark_font = if req.watermark.is_some() {
        fonts
            .first_custom_krilla_font()
            .or_else(|| resolve_watermark_font(req.options.font_dir.as_deref()))
    } else {
        None
    };

    let overlays = DocumentOverlays {
        watermark: req.watermark.clone(),
        watermark_font,
        stamp: req.stamp.clone(),
        paging_seal: None,
    };

    let page = ComposedPage {
        items: Arc::new(body_dl.items),
        slice,
        options: tall_opts,
        header: None,
        footer: None,
        allow_overlays: true,
    };

    render_document_to_pdf_with_metadata(&[page], None, &overlays, &req.options.metadata)
}

/// Splits an HTML document into ordered `(Orientation, html_doc)` segments whenever
/// top-level `<section data-orientation="landscape|portrait">` blocks are present.
/// Returns a single segment `(default_orientation, html)` if no orientation directives exist.
pub fn split_orientation_sections(
    html: &str,
    default_orientation: Orientation,
) -> Vec<(Orientation, String)> {
    let lower = html.to_ascii_lowercase();
    if !lower.contains("data-orientation=") {
        return vec![(default_orientation, html.to_string())];
    }

    let head = if let (Some(hs), Some(he)) = (lower.find("<head"), lower.find("</head>")) {
        &html[hs..he + "</head>".len()]
    } else {
        "<head><meta charset=\"UTF-8\" /></head>"
    };

    let (body_start, body_end) = if let Some(bo) = lower.find("<body") {
        if let Some(gt) = lower[bo..].find('>') {
            let start = bo + gt + 1;
            let end = lower[start..]
                .rfind("</body>")
                .map(|r| start + r)
                .unwrap_or(html.len());
            (start, end)
        } else {
            (0, html.len())
        }
    } else {
        (0, html.len())
    };

    let body = &html[body_start..body_end];
    let body_lower = &lower[body_start..body_end];

    let mut segments: Vec<(Orientation, String)> = Vec::new();
    let mut cursor = 0;

    while let Some(rel_open) = body_lower[cursor..].find("<section") {
        let sec_start = cursor + rel_open;
        let Some(rel_gt) = body_lower[sec_start..].find('>') else {
            break;
        };
        let tag_end = sec_start + rel_gt + 1;
        let open_tag_lower = &body_lower[sec_start..tag_end];

        let sec_orientation = if open_tag_lower.contains("data-orientation=\"landscape\"")
            || open_tag_lower.contains("data-orientation='landscape'")
        {
            Some(Orientation::Landscape)
        } else if open_tag_lower.contains("data-orientation=\"portrait\"")
            || open_tag_lower.contains("data-orientation='portrait'")
        {
            Some(Orientation::Portrait)
        } else {
            None
        };

        let Some(ori) = sec_orientation else {
            cursor = tag_end;
            continue;
        };

        // Emit any preceding non-empty HTML (ignoring HTML comments) under default orientation.
        let before = body[cursor..sec_start].trim();
        if has_visible_html(before) {
            segments.push((default_orientation, wrap_section_html(head, before)));
        }

        // Find matching closing `</section>` (tracking nested `<section>` tags).
        let mut depth = 1usize;
        let mut scan = tag_end;
        let mut sec_close_end = body.len();
        while scan < body_lower.len() && depth > 0 {
            let next_open = body_lower[scan..].find("<section");
            let next_close = body_lower[scan..].find("</section>");
            match (next_open, next_close) {
                (Some(o), Some(c)) if o < c => {
                    depth += 1;
                    scan += o + "<section".len();
                }
                (_, Some(c)) => {
                    depth -= 1;
                    scan += c + "</section>".len();
                    if depth == 0 {
                        sec_close_end = scan;
                    }
                }
                _ => break,
            }
        }

        let section_html = &body[sec_start..sec_close_end];
        segments.push((ori, wrap_section_html(head, section_html)));
        cursor = sec_close_end;
    }

    let trailing = body[cursor..].trim();
    if has_visible_html(trailing) {
        segments.push((default_orientation, wrap_section_html(head, trailing)));
    }

    if segments.is_empty() {
        vec![(default_orientation, html.to_string())]
    } else {
        segments
    }
}

/// Returns `true` if `fragment` contains any content outside `<!-- ... -->` HTML comments.
fn has_visible_html(fragment: &str) -> bool {
    let mut s = fragment;
    while let Some(start) = s.find("<!--") {
        if !s[..start].trim().is_empty() {
            return true;
        }
        if let Some(end_rel) = s[start + 4..].find("-->") {
            s = &s[start + 4 + end_rel + 3..];
        } else {
            return false;
        }
    }
    !s.trim().is_empty()
}

fn wrap_section_html(head: &str, body_inner: &str) -> String {
    format!("<!DOCTYPE html><html lang=\"zh-CN\">{head}<body>{body_inner}</body></html>")
}

fn current_date_ymd() -> String {
    #[cfg(target_arch = "wasm32")]
    {
        "2026-01-01".to_string()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        use std::time::{SystemTime, UNIX_EPOCH};
        let secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        // Civil date from Unix days (Howard Hinnant's algorithm, UTC).
        let z = secs.div_euclid(86_400) + 719_468;
        let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
        let doe = (z - era * 146_097) as u64;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let y = yoe as i64 + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        let year = if m <= 2 { y + 1 } else { y };
        format!("{year:04}-{m:02}-{d:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_cover_toc_body_and_back_cover_into_single_pdf() {
        let req = DocumentPipelineRequest {
            body_html: "<html><body><h1>Chapter 1</h1><p>Body text</p></body></html>".into(),
            cover_html: Some("<html><body><h1>Cover</h1></body></html>".into()),
            back_cover_html: Some("<html><body><h1>Back Cover</h1></body></html>".into()),
            toc: true,
            toc_title: "Contents".into(),
            toc_subtitle: None,
            toc_theme: TocTheme::Executive,
            toc_depth: 3,
            toc_css: Some(".toc-title { color: #1d4ed8; }".into()),
            toc_html: None,
            toc_header_footer: false,
            toc_header_html: None,
            toc_footer_html: None,
            options: RenderOptions::default(),
            chrome: ChromeConfig::default(),
            watermark: None,
            stamp: None,
            paging_seal: None,
        };
        let pdf = render_document(&req).expect("pipeline should render valid PDF");
        assert!(pdf.starts_with(b"%PDF-"));
        assert!(pdf.windows(9).any(|w| w == b"/Outlines"));
    }

    #[test]
    fn toc_header_footer_renders_only_when_enabled() {
        let mut req = DocumentPipelineRequest {
            body_html: "<html><body><h1>第一章</h1><p>正文内容</p></body></html>".into(),
            cover_html: None,
            back_cover_html: None,
            toc: true,
            toc_title: "目录".into(),
            toc_subtitle: None,
            toc_theme: TocTheme::Executive,
            toc_depth: 3,
            toc_css: None,
            toc_html: None,
            toc_header_footer: false,
            toc_header_html: None,
            toc_footer_html: None,
            options: RenderOptions {
                margins: Margins::from_mm(22.0, 15.0, 20.0, 15.0),
                ..Default::default()
            },
            chrome: ChromeConfig {
                header_left: Some("UNIQUE_HDR_TOKEN".into()),
                header_right: Some("{{section}}".into()),
                footer_left: Some("UNIQUE_FTR_TOKEN".into()),
                footer_right: Some("{{page}}/{{total_pages}}".into()),
                ..Default::default()
            },
            watermark: None,
            stamp: None,
            paging_seal: None,
        };

        let pdf_without = render_document(&req).expect("render without toc chrome");
        req.toc_header_footer = true;
        let pdf_with = render_document(&req).expect("render with toc chrome");

        assert!(pdf_without.starts_with(b"%PDF-"));
        assert!(pdf_with.starts_with(b"%PDF-"));
        // Enabling running headers/footers on the TOC page adds extra vector chrome streams.
        assert!(
            pdf_with.len() > pdf_without.len(),
            "expected larger PDF when toc_header_footer is enabled ({} vs {})",
            pdf_with.len(),
            pdf_without.len()
        );
    }

    #[test]
    fn splits_mixed_portrait_and_landscape_sections() {
        let html = r#"<!DOCTYPE html><html><head><style>body{color:#000;}</style></head><body>
            <section data-orientation="portrait"><h1>Ch 1</h1></section>
            <section data-orientation="landscape"><h1>Appendix</h1></section>
            <section data-orientation="portrait"><h1>Signature</h1></section>
        </body></html>"#;
        let segs = split_orientation_sections(html, Orientation::Portrait);
        assert_eq!(segs.len(), 3);
        assert_eq!(segs[0].0, Orientation::Portrait);
        assert_eq!(segs[1].0, Orientation::Landscape);
        assert_eq!(segs[2].0, Orientation::Portrait);
        assert!(segs[1].1.contains("Appendix"));
    }

    #[test]
    fn renders_css_page_svg_vectors_and_pdf_metadata() {
        let html = r##"<!DOCTYPE html><html><head><style>
            @page { size: A4 landscape; margin: 12mm 16mm; }
        </style></head><body>
            <h1>SVG &amp; Page Rule</h1>
            <svg width="80" height="40" viewBox="0 0 80 40">
                <rect x="2" y="2" width="76" height="36" rx="6" fill="#2563eb" />
                <circle cx="24" cy="20" r="10" fill="#ffffff" />
            </svg>
            <img src="data:image/svg+xml;utf8,%3Csvg%20xmlns%3D%22http%3A%2F%2Fwww.w3.org%2F2000%2Fsvg%22%20width%3D%2240%22%20height%3D%2240%22%3E%3Ccircle%20cx%3D%2220%22%20cy%3D%2220%22%20r%3D%2218%22%20fill%3D%22%2310b981%22%2F%3E%3C%2Fsvg%3E" width="40" height="40" />
        </body></html>"##;

        let req = DocumentPipelineRequest {
            body_html: html.into(),
            cover_html: None,
            back_cover_html: None,
            toc: false,
            toc_title: "目录".into(),
            toc_subtitle: None,
            toc_theme: TocTheme::default(),
            toc_depth: 3,
            toc_css: None,
            toc_html: None,
            toc_header_footer: false,
            toc_header_html: None,
            toc_footer_html: None,
            options: RenderOptions {
                metadata: PdfMetadata {
                    title: Some("WKRS Vector Report".into()),
                    author: Some("Moqi".into()),
                    subject: Some("SVG and CSS @page Verification".into()),
                },
                ..Default::default()
            },
            chrome: ChromeConfig::default(),
            watermark: None,
            stamp: None,
            paging_seal: None,
        };

        let pdf = render_document(&req).expect("should render SVG + @page + metadata PDF");
        assert!(pdf.starts_with(b"%PDF-"));
        assert!(
            pdf.windows(b"WKRS Vector Report".len())
                .any(|w| w == b"WKRS Vector Report")
        );
        assert!(pdf.windows(b"Moqi".len()).any(|w| w == b"Moqi"));
        assert!(
            pdf.windows(b"SVG and CSS @page Verification".len())
                .any(|w| w == b"SVG and CSS @page Verification")
        );
        // A4 landscape MediaBox width is ~841.89 pt.
        assert!(
            pdf.windows(b"841.89".len()).any(|w| w == b"841.89"),
            "expected A4 landscape MediaBox (841.89pt) from CSS @page rule"
        );
    }
}
