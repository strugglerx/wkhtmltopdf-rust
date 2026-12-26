use anyhow::Result;
use krilla::destination::XyzDestination;
use krilla::geom::Point;
use krilla::outline::{Outline, OutlineNode};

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
    pub max_depth: u8,
    pub page_offset: i32,
    pub custom_css: Option<String>,
    pub custom_html_template: Option<String>,
}

impl Default for TocOptions {
    fn default() -> Self {
        Self {
            title: "目录".to_string(),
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

/// Renders an executive-styled Table of Contents HTML document from `h1`..=`h3` heading entries,
/// complete with level indentation, dot-leaders, and right-aligned printed page numbers.
/// Supports optional `--toc-html` template (`{{toc_title}}`, `{{toc_items}}`) and `--toc-css` overrides.
pub fn render_toc_html(entries: &[HeadingEntry], options: &TocOptions) -> Result<String> {
    let max_depth = options.max_depth.clamp(1, 3);
    let mut rows = String::new();
    for entry in entries.iter().filter(|e| e.level <= max_depth) {
        let page_num = displayed_page_number(entry.page, options.page_offset);
        rows.push_str(&format!(
            r#"<div class="toc-row lvl-{lvl}">
  <span class="toc-label">{title}</span>
  <span class="toc-leader"></span>
  <span class="toc-page">{page_num}</span>
</div>"#,
            lvl = entry.level,
            title = escape_html(&entry.title),
        ));
    }

    let escaped_title = escape_html(&options.title);

    if let Some(ref template) = options.custom_html_template {
        let mut rendered = template
            .replace("{{toc_title}}", &escaped_title)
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

    let extra_css = options.custom_css.as_deref().unwrap_or("");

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
.toc-header {{
  margin-bottom: 22px;
  padding-bottom: 12px;
  border-bottom: 2px solid #1e3a8a;
}}
.toc-kicker {{
  font-size: 10px;
  font-weight: 700;
  color: #3b82f6;
  letter-spacing: 1.5px;
  margin-bottom: 4px;
}}
.toc-title {{
  font-size: 24px;
  font-weight: 700;
  color: #0f172a;
  margin: 0;
}}
.toc-row {{
  display: flex;
  align-items: baseline;
  width: 100%;
  margin-bottom: 7px;
  line-height: 1.5;
}}
.toc-row.lvl-1 {{
  margin-top: 10px;
  font-size: 13px;
  font-weight: 700;
  color: #0f172a;
}}
.toc-row.lvl-2 {{
  padding-left: 18px;
  font-size: 12px;
  font-weight: 600;
  color: #334155;
}}
.toc-row.lvl-3 {{
  padding-left: 36px;
  font-size: 11px;
  font-weight: 400;
  color: #475569;
}}
.toc-label {{
  flex-shrink: 0;
}}
.toc-leader {{
  flex: 1;
  border-bottom: 1px dotted #94a3b8;
  margin: 0 10px;
  height: 1px;
}}
.toc-page {{
  flex-shrink: 0;
  font-weight: 600;
  color: #1e3a8a;
}}
{extra_css}
</style>
</head>
<body>
  <div class="toc-header">
    <div class="toc-kicker">CONTENTS</div>
    <h1 class="toc-title">{escaped_title}</h1>
  </div>
  {rows}
</body>
</html>"#
    );

    Ok(html)
}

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
        let physical_page = (body_start_page_0idx + entry.page.saturating_sub(1))
            .min(total_physical_pages - 1);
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
    }

    #[test]
    fn toc_html_respects_custom_css_template_and_depth() {
        let entries = sample_headings();
        let html = render_toc_html(
            &entries,
            &TocOptions {
                title: "Custom Contents".into(),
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
