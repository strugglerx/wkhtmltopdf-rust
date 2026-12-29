use anyhow::Result;
use krilla::destination::XyzDestination;
use krilla::geom::Point;
use krilla::outline::{Outline, OutlineNode};

pub use crate::types::TocTheme;

/// A heading entry discovered during layout pagination for TOC and PDF outline generation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeadingEntry {
    /// Heading level: 1 for `<h1>`, 2 for `<h2>`, 3 for `<h3>`.
    pub level: u8,
    /// Visible heading text.
    pub title: String,
    /// 1-based page number within the body section.
    pub page: usize,
    /// Vertical offset in points from the top of the body content area.
    pub y_pt: i32,
}

/// Configuration for automatic Table of Contents generation.
#[derive(Debug, Clone)]
pub struct TocOptions {
    pub title: String,
    /// Optional subtitle shown beneath the TOC title (omitted completely when `None` or blank).
    pub subtitle: Option<String>,
    /// Built-in visual theme (`modern`, `classic`, `executive`, `minimal`).
    pub theme: TocTheme,
    pub max_depth: u8,
    pub page_offset: i32,
    pub custom_css: Option<String>,
    pub custom_html_template: Option<String>,
}

impl Default for TocOptions {
    fn default() -> Self {
        Self {
            title: "目录".to_string(),
            subtitle: None,
            theme: TocTheme::Word,
            max_depth: 3,
            page_offset: 0,
            custom_css: None,
            custom_html_template: None,
        }
    }
}

/// Computes the displayed page number for a body heading entry, matching the body footer's `{{page}}`.
pub fn displayed_page_number(body_page_1based: usize, page_offset: i32) -> i32 {
    body_page_1based as i32 + page_offset
}

/// Finds the active `h1`/`h2` section title for a 1-based body page number (used for `{{section}}`).
/// Prefers the first `h1`/`h2` starting on the page, falling back to the latest `h1`/`h2` from earlier pages.
pub fn active_section_for_page(entries: &[HeadingEntry], body_page_1based: usize) -> String {
    if let Some(first_on_page) = entries
        .iter()
        .find(|e| e.page == body_page_1based && e.level <= 2)
    {
        return first_on_page.title.clone();
    }
    let mut current = String::new();
    for entry in entries {
        if entry.page < body_page_1based && entry.level <= 2 {
            current = entry.title.clone();
        }
    }
    current
}

/// Renders a themed Table of Contents HTML document from `h1`..=`h3` heading entries.
/// Supports 4 built-in themes (`modern`, `classic`, `executive`, `minimal`), optional
/// `subtitle` (never injects a hardcoded `"CONTENTS"` kicker), `--toc-css` overrides
/// appended after theme styles, and `--toc-html` full template override.
pub fn render_toc_html(entries: &[HeadingEntry], options: &TocOptions) -> Result<String> {
    let max_depth = options.max_depth.clamp(1, 3);
    let mut rows = String::new();
    for entry in entries.iter().filter(|e| e.level <= max_depth) {
        let page_num = displayed_page_number(entry.page, options.page_offset);
        rows.push_str(&format!(
            r#"<a class="toc-link" href="wkrs-page://{body_page}#{y_pt}">
<div class="toc-row lvl-{lvl}">
  <span class="toc-label">{title}</span>
  <span class="toc-leader"></span>
  <span class="toc-page">{page_num}</span>
</div>
</a>"#,
            body_page = entry.page,
            y_pt = entry.y_pt.max(0),
            lvl = entry.level,
            title = escape_html(&entry.title),
        ));
    }

    let escaped_title = escape_html(&options.title);
    let subtitle_html = options
        .subtitle
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("\n    <div class=\"toc-subtitle\">{}</div>", escape_html(s)))
        .unwrap_or_default();

    if let Some(ref template) = options.custom_html_template {
        let mut rendered = template
            .replace("{{toc_title}}", &escaped_title)
            .replace("{{toc_subtitle}}", &subtitle_html)
            .replace("{{toc_items}}", &rows);
        if let Some(ref extra_css) = options.custom_css {
            let style_block = format!("<style>\n{extra_css}\n</style>");
            if let Some(pos) = rendered.to_ascii_lowercase().find("</head>") {
                rendered.insert_str(pos, &style_block);
            } else {
                rendered = format!("{style_block}\n{rendered}");
            }
        }
        return Ok(rendered);
    }

    let theme_css = theme_stylesheet(options.theme);
    let extra_css = options.custom_css.as_deref().unwrap_or("");
    let theme_class = options.theme.as_str();

    let html = format!(
        r#"<!DOCTYPE html>
<html lang="zh-CN">
<head>
<meta charset="UTF-8" />
<style>
* {{ box-sizing: border-box; }}
body {{
  margin: 0;
  padding: 0;
  font-family: "PingFang SC", "Hiragino Sans GB", "Noto Sans CJK SC", "Microsoft YaHei", sans-serif;
  color: #0f172a;
  background: #ffffff;
}}
.toc-link {{
  display: block;
  text-decoration: none;
  color: inherit;
}}
.toc-row {{
  display: flex;
  align-items: baseline;
  width: 100%;
  line-height: 1.5;
}}
.toc-label {{
  flex-shrink: 0;
}}
.toc-leader {{
  flex: 1;
  height: 1px;
}}
.toc-page {{
  flex-shrink: 0;
}}
{theme_css}
{extra_css}
</style>
</head>
<body class="toc-theme-{theme_class}">
  <div class="toc-header">
    <h1 class="toc-title">{escaped_title}</h1>{subtitle_html}
  </div>
  <div class="toc-list">
    {rows}
  </div>
</body>
</html>"#
    );

    Ok(html)
}

fn theme_stylesheet(theme: TocTheme) -> &'static str {
    match theme {
        TocTheme::Word => WORD_THEME_CSS,
        TocTheme::Modern => MODERN_THEME_CSS,
        TocTheme::Classic => CLASSIC_THEME_CSS,
        TocTheme::Executive => EXECUTIVE_THEME_CSS,
        TocTheme::Minimal => MINIMAL_THEME_CSS,
    }
}

/// Classic Microsoft Word / formal Chinese publication Table of Contents (default).
/// Zero banners, zero pills, zero background boxes, zero colored vertical bars — pure
/// black/charcoal typography with crisp dotted leaders and right-aligned page numbers.
const WORD_THEME_CSS: &str = r#"
body {
  font-family: "PingFang SC", "Hiragino Sans GB", "Noto Sans CJK SC", "Microsoft YaHei", sans-serif;
  color: #111111;
}
.toc-header {
  text-align: center;
  margin-top: 8px;
  margin-bottom: 24px;
}
.toc-title {
  font-size: 21px;
  font-weight: 700;
  letter-spacing: 6px;
  color: #000000;
  margin: 0;
}
.toc-subtitle {
  margin-top: 6px;
  font-size: 12px;
  font-weight: 400;
  color: #555555;
  letter-spacing: 0.5px;
}
.toc-row {
  margin-bottom: 8px;
  line-height: 1.65;
}
.toc-row.lvl-1 {
  margin-top: 8px;
  margin-bottom: 6px;
  padding-left: 0;
  font-size: 14px;
  font-weight: 400;
  color: #111111;
}
.toc-row.lvl-2 {
  padding-left: 22px;
  font-size: 13.5px;
  font-weight: 400;
  color: #111111;
}
.toc-row.lvl-3 {
  padding-left: 44px;
  font-size: 13px;
  font-weight: 400;
  color: #222222;
}
.toc-leader {
  border-bottom: 1px dotted #666666;
  margin: 0 8px;
}
.toc-page {
  font-weight: 400;
  color: #111111;
  min-width: 16px;
  text-align: right;
}
"#;

const MODERN_THEME_CSS: &str = r#"
.toc-header {
  margin-bottom: 22px;
  padding: 2px 0 12px 14px;
  border-left: 4px solid #4f46e5;
  border-bottom: 1.5px solid #e2e8f0;
}
.toc-title {
  font-size: 24px;
  font-weight: 700;
  color: #0f172a;
  margin: 0;
}
.toc-subtitle {
  margin-top: 5px;
  font-size: 12px;
  color: #64748b;
}
.toc-row {
  margin-bottom: 7px;
}
.toc-row.lvl-1 {
  margin-top: 12px;
  margin-bottom: 8px;
  padding: 6px 10px;
  background: #f1f5f9;
  border-left: 3px solid #4f46e5;
  border-radius: 4px;
  font-size: 13px;
  font-weight: 700;
  color: #0f172a;
}
.toc-row.lvl-2 {
  padding: 2px 10px 2px 22px;
  font-size: 12px;
  font-weight: 600;
  color: #334155;
}
.toc-row.lvl-3 {
  padding: 1px 10px 1px 40px;
  font-size: 11px;
  font-weight: 400;
  color: #64748b;
}
.toc-leader {
  border-bottom: 1px dotted #94a3b8;
  margin: 0 10px;
}
.toc-page {
  font-weight: 700;
  color: #4338ca;
  min-width: 18px;
  text-align: right;
}
"#;

const CLASSIC_THEME_CSS: &str = r#"
body {
  font-family: "Songti SC", "STSong", "Noto Serif CJK SC", "PingFang SC", serif;
  color: #111827;
}
.toc-header {
  text-align: center;
  margin-bottom: 26px;
  padding: 14px 0;
  border-top: 2px solid #1f2937;
  border-bottom: 1px solid #1f2937;
}
.toc-title {
  font-size: 24px;
  font-weight: 700;
  letter-spacing: 3px;
  color: #111827;
  margin: 0;
}
.toc-subtitle {
  margin-top: 6px;
  font-size: 12px;
  color: #4b5563;
  letter-spacing: 0.5px;
}
.toc-row {
  margin-bottom: 8px;
}
.toc-row.lvl-1 {
  margin-top: 14px;
  font-size: 13.5px;
  font-weight: 700;
  color: #111827;
}
.toc-row.lvl-2 {
  padding-left: 20px;
  font-size: 12px;
  font-weight: 400;
  color: #1f2937;
}
.toc-row.lvl-3 {
  padding-left: 40px;
  font-size: 11px;
  font-weight: 400;
  color: #4b5563;
}
.toc-leader {
  border-bottom: 1px dotted #6b7280;
  margin: 0 10px;
}
.toc-page {
  font-weight: 600;
  color: #111827;
  min-width: 18px;
  text-align: right;
}
"#;

const EXECUTIVE_THEME_CSS: &str = r#"
.toc-header {
  margin-bottom: 22px;
  padding: 22px 24px;
  background: #0b172a;
  color: #f8fafc;
  border-radius: 8px;
  border-bottom: 3px solid #2563eb;
}
.toc-title {
  font-size: 24px;
  font-weight: 700;
  color: #ffffff;
  margin: 0;
}
.toc-subtitle {
  margin-top: 6px;
  font-size: 12px;
  color: #cbd5e1;
}
.toc-row {
  margin-bottom: 7px;
  align-items: center;
}
.toc-row.lvl-1 {
  margin-top: 12px;
  margin-bottom: 8px;
  padding: 7px 12px;
  background: #f1f5f9;
  border-left: 4px solid #2563eb;
  border-radius: 6px;
  font-size: 13px;
  font-weight: 700;
  color: #0f172a;
}
.toc-row.lvl-1 .toc-page {
  background: #1e3a8a;
  color: #ffffff;
  border-radius: 10px;
  padding: 1px 9px;
  font-size: 11px;
  font-weight: 700;
  text-align: center;
}
.toc-row.lvl-1 .toc-leader {
  border-bottom: none;
}
.toc-row.lvl-2 {
  padding: 2px 12px 2px 24px;
  font-size: 12px;
  font-weight: 600;
  color: #334155;
}
.toc-row.lvl-3 {
  padding: 1px 12px 1px 42px;
  font-size: 11px;
  font-weight: 400;
  color: #64748b;
}
.toc-leader {
  border-bottom: 1px dotted #94a3b8;
  margin: 0 10px;
}
.toc-page {
  font-weight: 700;
  color: #1e3a8a;
  min-width: 22px;
  text-align: right;
}
"#;

const MINIMAL_THEME_CSS: &str = r#"
.toc-header {
  margin-bottom: 28px;
  padding-bottom: 14px;
  border-bottom: 1px solid #111827;
}
.toc-title {
  font-size: 22px;
  font-weight: 600;
  letter-spacing: 0.5px;
  color: #111827;
  margin: 0;
}
.toc-subtitle {
  margin-top: 6px;
  font-size: 11.5px;
  color: #6b7280;
}
.toc-row {
  padding: 6px 0;
  border-bottom: 0.75px solid #e5e7eb;
}
.toc-row.lvl-1 {
  margin-top: 8px;
  font-size: 13px;
  font-weight: 600;
  color: #111827;
}
.toc-row.lvl-2 {
  padding-left: 18px;
  font-size: 12px;
  font-weight: 400;
  color: #374151;
}
.toc-row.lvl-3 {
  padding-left: 36px;
  font-size: 11px;
  font-weight: 400;
  color: #6b7280;
  border-bottom-color: #f3f4f6;
}
.toc-leader {
  border-bottom: none;
  margin: 0 12px;
}
.toc-page {
  font-weight: 500;
  color: #374151;
  min-width: 20px;
  text-align: right;
}
"#;

/// Builds a nested `krilla::outline::Outline` (`h1` -> `h2` -> `h3`) pointing to exact
/// 0-indexed physical PDF pages (`body_start_page_0idx + entry.page - 1`).
pub fn build_outline(
    entries: &[HeadingEntry],
    body_start_page_0idx: usize,
    total_physical_pages: usize,
    margin_top_pt: f32,
) -> Option<Outline> {
    if entries.is_empty() || total_physical_pages == 0 {
        return None;
    }

    let mut stack: Vec<(u8, OutlineNode)> = Vec::new();
    let mut roots: Vec<OutlineNode> = Vec::new();

    for entry in entries {
        let physical_page =
            (body_start_page_0idx + entry.page.saturating_sub(1)).min(total_physical_pages - 1);
        let y_pt = (margin_top_pt + entry.y_pt.max(0) as f32).max(0.0);
        let dest = XyzDestination::new(physical_page, Point::from_xy(0.0, y_pt));
        let node = OutlineNode::new(entry.title.clone(), dest).with_open(entry.level <= 2);

        while let Some((top_level, _)) = stack.last() {
            if *top_level >= entry.level {
                let (_, finished) = stack.pop().unwrap();
                if let Some((_, parent)) = stack.last_mut() {
                    parent.push_child(finished);
                } else {
                    roots.push(finished);
                }
            } else {
                break;
            }
        }
        stack.push((entry.level, node));
    }

    while let Some((_, finished)) = stack.pop() {
        if let Some((_, parent)) = stack.last_mut() {
            parent.push_child(finished);
        } else {
            roots.push(finished);
        }
    }

    let mut outline = Outline::new();
    for root in roots {
        outline.push_child(root);
    }
    Some(outline)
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

    fn sample_headings() -> Vec<HeadingEntry> {
        vec![
            HeadingEntry {
                level: 1,
                title: "1. 概述".into(),
                page: 1,
                y_pt: 20,
            },
            HeadingEntry {
                level: 2,
                title: "1.1 核心指标".into(),
                page: 1,
                y_pt: 200,
            },
            HeadingEntry {
                level: 3,
                title: "1.1.1 延迟分析".into(),
                page: 2,
                y_pt: 40,
            },
            HeadingEntry {
                level: 1,
                title: "2. 结论".into(),
                page: 3,
                y_pt: 30,
            },
        ]
    }

    #[test]
    fn toc_html_renders_indented_entries_with_exact_page_numbers() {
        let entries = sample_headings();
        let html = render_toc_html(
            &entries,
            &TocOptions {
                title: "目录".into(),
                subtitle: None,
                theme: TocTheme::Modern,
                max_depth: 3,
                page_offset: 0,
                custom_css: None,
                custom_html_template: None,
            },
        )
        .unwrap();
        assert!(html.contains("lvl-1"));
        assert!(html.contains("lvl-2"));
        assert!(html.contains("lvl-3"));
        assert!(html.contains("1. 概述"));
        assert!(html.contains("<span class=\"toc-page\">3</span>"));
        assert!(
            !html.contains("CONTENTS"),
            "must not inject hardcoded CONTENTS kicker"
        );
    }

    #[test]
    fn toc_themes_render_distinct_styles_and_optional_subtitle() {
        let entries = sample_headings();
        assert_eq!(TocTheme::default(), TocTheme::Word);
        for theme in [
            TocTheme::Word,
            TocTheme::Modern,
            TocTheme::Classic,
            TocTheme::Executive,
            TocTheme::Minimal,
        ] {
            let no_sub = render_toc_html(
                &entries,
                &TocOptions {
                    title: "目录".into(),
                    subtitle: None,
                    theme,
                    ..Default::default()
                },
            )
            .unwrap();
            assert!(no_sub.contains(&format!("toc-theme-{}", theme.as_str())));
            assert!(!no_sub.contains("CONTENTS"));
            assert!(!no_sub.contains("toc-subtitle\">"));

            let with_sub = render_toc_html(
                &entries,
                &TocOptions {
                    title: "目录".into(),
                    subtitle: Some("2026 年度评估报告".into()),
                    theme,
                    custom_css: Some(".toc-title { letter-spacing: 2px; }".into()),
                    ..Default::default()
                },
            )
            .unwrap();
            assert!(with_sub.contains("<div class=\"toc-subtitle\">2026 年度评估报告</div>"));
            assert!(with_sub.contains(".toc-title { letter-spacing: 2px; }"));
        }
    }

    #[test]
    fn toc_html_respects_custom_css_template_and_depth() {
        let entries = sample_headings();
        let html = render_toc_html(
            &entries,
            &TocOptions {
                title: "Custom Contents".into(),
                subtitle: None,
                theme: TocTheme::Modern,
                max_depth: 2,
                page_offset: 0,
                custom_css: Some(".toc-page { color: #dc2626; }".into()),
                custom_html_template: Some(
                    "<html><head></head><body><h1>{{toc_title}}</h1><section>{{toc_items}}</section></body></html>"
                        .into(),
                ),
            },
        )
        .unwrap();
        assert!(html.contains("<h1>Custom Contents</h1>"));
        assert!(html.contains(".toc-page { color: #dc2626; }"));
        assert!(html.contains("1.1 核心指标"));
        assert!(!html.contains("1.1.1 延迟分析"));
    }

    #[test]
    fn active_section_tracks_latest_h1_or_h2() {
        let entries = sample_headings();
        assert_eq!(active_section_for_page(&entries, 1), "1. 概述");
        assert_eq!(active_section_for_page(&entries, 2), "1.1 核心指标");
        assert_eq!(active_section_for_page(&entries, 3), "2. 结论");
    }

    #[test]
    fn builds_nested_outline_tree_safely() {
        let entries = sample_headings();
        let outline = build_outline(&entries, 2, 5, 42.0);
        assert!(outline.is_some());
    }
}
