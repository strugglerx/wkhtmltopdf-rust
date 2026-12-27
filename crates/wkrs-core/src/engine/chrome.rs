use std::collections::HashMap;

use anyhow::Result;

use crate::engine::fonts::SharedFontState;
use crate::engine::{ChromeBand, Margins, RenderOptions, mm_to_pt};

/// Configuration for running page headers and footers.
#[derive(Debug, Clone)]
pub struct ChromeConfig {
    pub header_html: Option<String>,
    pub footer_html: Option<String>,
    pub header_left: Option<String>,
    pub header_center: Option<String>,
    pub header_right: Option<String>,
    pub header_line: bool,
    pub header_spacing_pt: f32,
    pub footer_left: Option<String>,
    pub footer_center: Option<String>,
    pub footer_right: Option<String>,
    pub footer_line: bool,
    pub footer_spacing_pt: f32,
    pub page_offset: i32,
    pub no_header_on_first_page: bool,
    pub no_footer_on_first_page: bool,
}

impl Default for ChromeConfig {
    fn default() -> Self {
        Self {
            header_html: None,
            footer_html: None,
            header_left: None,
            header_center: None,
            header_right: None,
            header_line: false,
            header_spacing_pt: mm_to_pt(4.0),
            footer_left: None,
            footer_center: None,
            footer_right: None,
            footer_line: false,
            footer_spacing_pt: mm_to_pt(4.0),
            page_offset: 0,
            no_header_on_first_page: false,
            no_footer_on_first_page: false,
        }
    }
}

impl ChromeConfig {
    pub fn has_header(&self) -> bool {
        self.header_html.is_some()
            || self.header_left.is_some()
            || self.header_center.is_some()
            || self.header_right.is_some()
    }

    pub fn has_footer(&self) -> bool {
        self.footer_html.is_some()
            || self.footer_left.is_some()
            || self.footer_center.is_some()
            || self.footer_right.is_some()
    }

    fn header_template(&self) -> Option<String> {
        if let Some(html) = &self.header_html {
            return Some(html.clone());
        }
        build_shorthand_html(
            self.header_left.as_deref(),
            self.header_center.as_deref(),
            self.header_right.as_deref(),
            self.header_line,
            true,
        )
    }

    fn footer_template(&self) -> Option<String> {
        if let Some(html) = &self.footer_html {
            return Some(html.clone());
        }
        build_shorthand_html(
            self.footer_left.as_deref(),
            self.footer_center.as_deref(),
            self.footer_right.as_deref(),
            self.footer_line,
            false,
        )
    }
}

/// Template variables substituted per body page inside running headers and footers.
#[derive(Debug, Clone)]
pub struct PageTemplateContext {
    pub page: i32,
    pub total_pages: i32,
    pub title: String,
    pub section: String,
    pub date: String,
}

/// Substitutes both `{{var}}` and wkhtmltopdf-compatible `[var]` placeholders.
pub fn substitute_vars(template: &str, ctx: &PageTemplateContext) -> String {
    let page_str = ctx.page.to_string();
    let total_str = ctx.total_pages.to_string();
    template
        .replace("{{page}}", &page_str)
        .replace("[page]", &page_str)
        .replace("{{total_pages}}", &total_str)
        .replace("[topage]", &total_str)
        .replace("{{title}}", &ctx.title)
        .replace("[title]", &ctx.title)
        .replace("{{section}}", &ctx.section)
        .replace("[section]", &ctx.section)
        .replace("{{date}}", &ctx.date)
}

/// Builds a clean 3-column Flexbox HTML bar from shorthand `--header-*` / `--footer-*` flags.
pub fn build_shorthand_html(
    left: Option<&str>,
    center: Option<&str>,
    right: Option<&str>,
    line: bool,
    is_header: bool,
) -> Option<String> {
    if left.is_none() && center.is_none() && right.is_none() {
        return None;
    }

    let border_css = if line {
        if is_header {
            "border-bottom: 1px solid #cbd5e1; padding-bottom: 4px;"
        } else {
            "border-top: 1px solid #cbd5e1; padding-top: 4px;"
        }
    } else {
        ""
    };

    let l = escape_html(left.unwrap_or(""));
    let c = escape_html(center.unwrap_or(""));
    let r = escape_html(right.unwrap_or(""));

    Some(format!(
        r#"<!DOCTYPE html>
<html lang="zh-CN">
<head><meta charset="UTF-8"><style>
* {{ box-sizing: border-box; }}
body {{
  margin: 0;
  padding: 0;
  font-family: "PingFang SC", "Hiragino Sans GB", "Noto Sans CJK SC", sans-serif;
  font-size: 10px;
  color: #64748b;
  line-height: 1.4;
}}
.chrome-bar {{
  display: flex;
  justify-content: space-between;
  align-items: center;
  width: 100%;
  {border_css}
}}
.chrome-left {{ flex: 1; text-align: left; }}
.chrome-center {{ flex: 1; text-align: center; }}
.chrome-right {{ flex: 1; text-align: right; }}
</style></head>
<body>
  <div class="chrome-bar">
    <div class="chrome-left">{l}</div>
    <div class="chrome-center">{c}</div>
    <div class="chrome-right">{r}</div>
  </div>
</body>
</html>"#
    ))
}

/// Renders all running header bands for a document in a single batched `HtmlDocument` pass.
pub fn render_all_header_bands(
    chrome: &ChromeConfig,
    contexts: &[PageTemplateContext],
    options: &RenderOptions,
    fonts: &mut SharedFontState,
) -> Result<Vec<Option<ChromeBand>>> {
    let mut out = vec![None; contexts.len()];
    let Some(template) = chrome.header_template() else {
        return Ok(out);
    };
    let available_h = (options.margins.top_pt - chrome.header_spacing_pt).max(0.0);
    if available_h < 8.0 {
        return Ok(out);
    }

    let active_indices: Vec<usize> = (0..contexts.len())
        .filter(|&i| !(i == 0 && chrome.no_header_on_first_page))
        .collect();
    if active_indices.is_empty() {
        return Ok(out);
    }

    let content_w = options.content_width_pt();
    let slots = layout_batched_bands(
        &template,
        contexts,
        &active_indices,
        content_w,
        available_h,
        options,
        fonts,
    )?;

    for idx in active_indices {
        if let Some((items, raw_h)) = slots.get(&idx) {
            let band_h = raw_h.min(available_h).max(1.0);
            let y = (options.margins.top_pt - chrome.header_spacing_pt - band_h).max(4.0);
            out[idx] = Some(ChromeBand {
                items: items.clone(),
                x: options.margins.left_pt,
                y,
                w: content_w,
                h: band_h,
            });
        }
    }
    Ok(out)
}

/// Renders all running footer bands for a document in a single batched `HtmlDocument` pass.
pub fn render_all_footer_bands(
    chrome: &ChromeConfig,
    contexts: &[PageTemplateContext],
    options: &RenderOptions,
    fonts: &mut SharedFontState,
) -> Result<Vec<Option<ChromeBand>>> {
    let mut out = vec![None; contexts.len()];
    let Some(template) = chrome.footer_template() else {
        return Ok(out);
    };
    let available_h = (options.margins.bottom_pt - chrome.footer_spacing_pt).max(0.0);
    if available_h < 8.0 {
        return Ok(out);
    }

    let active_indices: Vec<usize> = (0..contexts.len())
        .filter(|&i| !(i == 0 && chrome.no_footer_on_first_page))
        .collect();
    if active_indices.is_empty() {
        return Ok(out);
    }

    let content_w = options.content_width_pt();
    let (_, page_h) = options.page_dimensions_pt();
    let slots = layout_batched_bands(
        &template,
        contexts,
        &active_indices,
        content_w,
        available_h,
        options,
        fonts,
    )?;

    for idx in active_indices {
        if let Some((items, raw_h)) = slots.get(&idx) {
            let band_h = raw_h.min(available_h).max(1.0);
            let y = (page_h - options.margins.bottom_pt + chrome.footer_spacing_pt)
                .min(page_h - band_h - 4.0)
                .max(page_h - options.margins.bottom_pt);
            out[idx] = Some(ChromeBand {
                items: items.clone(),
                x: options.margins.left_pt,
                y,
                w: content_w,
                h: band_h,
            });
        }
    }
    Ok(out)
}

fn layout_batched_bands(
    template: &str,
    contexts: &[PageTemplateContext],
    active_indices: &[usize],
    width_pt: f32,
    height_pt: f32,
    base_options: &RenderOptions,
    fonts: &mut SharedFontState,
) -> Result<HashMap<usize, (Vec<crate::engine::DisplayItem>, f32)>> {
    let (head_styles, body_template) = split_template_head_and_body(template);

    let mut combined = String::with_capacity(template.len() + active_indices.len() * 256);
    combined.push_str("<!DOCTYPE html><html lang=\"zh-CN\"><head><meta charset=\"UTF-8\" />");
    combined.push_str(&head_styles);
    combined.push_str(
        "<style>html,body{margin:0!important;padding:0!important;}.wkrs-chrome-slot{width:100%;display:block;}</style></head><body>",
    );
    for &idx in active_indices {
        let substituted = substitute_vars(&body_template, &contexts[idx]);
        combined.push_str(&format!(
            "<div class=\"wkrs-chrome-slot\" data-wkrs-slot=\"{idx}\">{substituted}</div>"
        ));
    }
    combined.push_str("</body></html>");

    let opts = RenderOptions {
        margins: Margins::zero(),
        font_dir: base_options.font_dir.clone(),
        base_dir: base_options.base_dir.clone(),
        preloaded_images: base_options.preloaded_images.clone(),
        ..Default::default()
    };
    crate::engine::layout::layout_chrome_slots(&combined, width_pt, height_pt, &opts, fonts)
}

/// Extracts `<style>...</style>` blocks and `<body>...</body>` inner HTML from a chrome template.
fn split_template_head_and_body(template: &str) -> (String, String) {
    let lower = template.to_ascii_lowercase();
    let mut styles = String::new();
    let mut pos = 0;
    while let Some(open_rel) = lower[pos..].find("<style") {
        let open_idx = pos + open_rel;
        if let Some(close_rel) = lower[open_idx..].find("</style>") {
            let end_idx = open_idx + close_rel + "</style>".len();
            styles.push_str(&template[open_idx..end_idx]);
            pos = end_idx;
        } else {
            break;
        }
    }

    let body = if let Some(body_open) = lower.find("<body") {
        if let Some(gt_rel) = lower[body_open..].find('>') {
            let inner_start = body_open + gt_rel + 1;
            let inner_end = lower[inner_start..]
                .rfind("</body>")
                .map(|r| inner_start + r)
                .unwrap_or(template.len());
            template[inner_start..inner_end].to_string()
        } else {
            template.to_string()
        }
    } else {
        template.to_string()
    };

    (styles, body)
}

fn escape_html(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn substitutes_mustache_and_wkhtmltopdf_placeholders() {
        let ctx = PageTemplateContext {
            page: 3,
            total_pages: 12,
            title: "年度报告".into(),
            section: "2. 架构演进".into(),
            date: "2026-12-26".into(),
        };
        let rendered = substitute_vars(
            "{{title}} | {{section}} | 第 {{page}} 页 / 共 {{total_pages}} 页 | [page]/[topage] | [title] | [section] | {{date}}",
            &ctx,
        );
        assert_eq!(
            rendered,
            "年度报告 | 2. 架构演进 | 第 3 页 / 共 12 页 | 3/12 | 年度报告 | 2. 架构演进 | 2026-12-26"
        );
    }

    #[test]
    fn builds_shorthand_header_html_with_divider_line() {
        let html = build_shorthand_html(Some("Left"), None, Some("Page {{page}}"), true, true)
            .expect("should generate shorthand HTML");
        assert!(html.contains("border-bottom: 1px solid"));
        assert!(html.contains("Left"));
        assert!(html.contains("Page {{page}}"));
    }

    #[test]
    fn shorthand_returns_none_when_all_slots_empty() {
        assert!(build_shorthand_html(None, None, None, true, true).is_none());
    }
}
