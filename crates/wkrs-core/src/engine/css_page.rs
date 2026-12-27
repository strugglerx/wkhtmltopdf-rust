//! Lightweight CSS `@page` rule parser supporting `size` and `margin` declarations
//! (including `@page :first` overrides) without requiring full Paged Media support in Stylo.

use crate::types::{Orientation, PageSize};

/// Parsed CSS `@page` / `@page :first` overrides extracted from `<style>` blocks.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CssPageRules {
    pub size: Option<PageSize>,
    pub orientation: Option<Orientation>,
    /// `[top, right, bottom, left]` margins in millimeters from `@page { margin*: ... }`.
    pub margins_mm: Option<[Option<f32>; 4]>,
    /// `[top, right, bottom, left]` margin overrides in millimeters from `@page :first`.
    pub first_margins_mm: Option<[Option<f32>; 4]>,
    /// Set when `@page :first` specifies zero top/bottom margin or explicit suppression hints.
    pub first_hide_header_footer: bool,
}

impl CssPageRules {
    pub fn is_empty(&self) -> bool {
        self.size.is_none()
            && self.orientation.is_none()
            && self.margins_mm.is_none()
            && self.first_margins_mm.is_none()
            && !self.first_hide_header_footer
    }
}

/// Extracts `@page` and `@page :first` rules from `<style>` blocks in an HTML document.
pub fn parse_css_page_rules(html: &str) -> CssPageRules {
    let mut rules = CssPageRules::default();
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
        let css = strip_css_comments(&html[css_start..css_start + close_rel]);
        parse_at_page_blocks(&css, &mut rules);
        search_from = css_start + close_rel + "</style>".len();
    }

    rules
}

fn parse_at_page_blocks(css: &str, rules: &mut CssPageRules) {
    let lower = css.to_ascii_lowercase();
    let mut cursor = 0;

    while let Some(rel) = lower[cursor..].find("@page") {
        let at_idx = cursor + rel;
        let after_kw = at_idx + "@page".len();
        if let Some(ch) = css[after_kw..].chars().next()
            && (ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
        {
            cursor = after_kw;
            continue;
        }
        let Some(brace_rel) = css[after_kw..].find('{') else {
            break;
        };
        let selector = css[after_kw..after_kw + brace_rel]
            .trim()
            .to_ascii_lowercase();
        let body_start = after_kw + brace_rel + 1;

        // Walk matching braces (handles nested `@top-left { ... }` margin boxes gracefully).
        let mut depth = 1usize;
        let mut scan = body_start;
        let bytes = css.as_bytes();
        while scan < bytes.len() && depth > 0 {
            match bytes[scan] {
                b'{' => depth += 1,
                b'}' => depth -= 1,
                _ => {}
            }
            scan += 1;
        }
        let body_end = if depth == 0 {
            scan.saturating_sub(1)
        } else {
            bytes.len()
        };
        let top_level_decls = extract_top_level_declarations(&css[body_start..body_end]);

        let is_first = selector.contains(":first");
        if selector.is_empty() {
            apply_page_declarations(&top_level_decls, rules, false);
        } else if is_first {
            apply_page_declarations(&top_level_decls, rules, true);
        }

        cursor = scan;
    }
}

fn extract_top_level_declarations(block: &str) -> String {
    let mut out = String::with_capacity(block.len());
    let mut depth = 0usize;
    for ch in block.chars() {
        match ch {
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            _ if depth == 0 => out.push(ch),
            _ => {}
        }
    }
    out
}

fn apply_page_declarations(decls: &str, rules: &mut CssPageRules, is_first: bool) {
    let mut margins: [Option<f32>; 4] = if is_first {
        rules.first_margins_mm.unwrap_or([None; 4])
    } else {
        rules.margins_mm.unwrap_or([None; 4])
    };
    let mut saw_margin = false;

    for raw in decls.split(';') {
        let Some((prop_raw, val_raw)) = raw.split_once(':') else {
            continue;
        };
        let prop = prop_raw.trim().to_ascii_lowercase();
        let val = val_raw
            .trim()
            .trim_end_matches("!important")
            .trim()
            .to_ascii_lowercase();

        match prop.as_str() {
            "size" if !is_first => {
                let (ps, ori) = parse_page_size_value(&val);
                if ps.is_some() {
                    rules.size = ps;
                }
                if ori.is_some() {
                    rules.orientation = ori;
                }
            }
            "margin" => {
                if let Some(parsed) = parse_margin_shorthand_mm(&val) {
                    margins = parsed.map(Some);
                    saw_margin = true;
                }
            }
            "margin-top" => {
                if let Some(mm) = parse_length_to_mm(&val) {
                    margins[0] = Some(mm);
                    saw_margin = true;
                }
            }
            "margin-right" => {
                if let Some(mm) = parse_length_to_mm(&val) {
                    margins[1] = Some(mm);
                    saw_margin = true;
                }
            }
            "margin-bottom" => {
                if let Some(mm) = parse_length_to_mm(&val) {
                    margins[2] = Some(mm);
                    saw_margin = true;
                }
            }
            "margin-left" => {
                if let Some(mm) = parse_length_to_mm(&val) {
                    margins[3] = Some(mm);
                    saw_margin = true;
                }
            }
            _ => {}
        }
    }

    if saw_margin {
        if is_first {
            rules.first_margins_mm = Some(margins);
            if margins[0].is_some_and(|m| m <= 0.1) && margins[2].is_some_and(|m| m <= 0.1) {
                rules.first_hide_header_footer = true;
            }
        } else {
            rules.margins_mm = Some(margins);
        }
    }
}

fn parse_page_size_value(val: &str) -> (Option<PageSize>, Option<Orientation>) {
    let tokens: Vec<&str> = val.split_whitespace().collect();
    if tokens.is_empty() {
        return (None, None);
    }

    let mut page_size: Option<PageSize> = None;
    let mut orientation: Option<Orientation> = None;
    let mut lengths: Vec<f32> = Vec::new();
    let length_count = tokens
        .iter()
        .filter(|t| parse_length_to_mm(t).is_some())
        .count();

    for tok in tokens {
        match tok {
            "portrait" => orientation = Some(Orientation::Portrait),
            "landscape" => orientation = Some(Orientation::Landscape),
            "auto" => {}
            _ => {
                if length_count >= 2
                    && let Some(mm) = parse_length_to_mm(tok)
                {
                    lengths.push(mm);
                } else if let Some(ps) = PageSize::from_css_name(tok) {
                    page_size = Some(ps);
                } else if let Some(mm) = parse_length_to_mm(tok) {
                    lengths.push(mm);
                }
            }
        }
    }

    if lengths.len() >= 2 {
        let w = lengths[0].max(1.0);
        let h = lengths[1].max(1.0);
        page_size = Some(PageSize::Custom {
            width_mm: w,
            height_mm: h,
        });
    } else if lengths.len() == 1 {
        let side = lengths[0].max(1.0);
        page_size = Some(PageSize::Custom {
            width_mm: side,
            height_mm: side,
        });
    }

    (page_size, orientation)
}

fn parse_margin_shorthand_mm(val: &str) -> Option<[f32; 4]> {
    let vals: Vec<f32> = val
        .split_whitespace()
        .filter_map(parse_length_to_mm)
        .collect();
    match vals.as_slice() {
        [all] => Some([*all, *all, *all, *all]),
        [v, h] => Some([*v, *h, *v, *h]),
        [t, h, b] => Some([*t, *h, *b, *h]),
        [t, r, b, l, ..] => Some([*t, *r, *b, *l]),
        _ => None,
    }
}

/// Converts a CSS length (`mm`, `cm`, `in`, `pt`, `px`, or `0`) to millimeters.
pub fn parse_length_to_mm(token: &str) -> Option<f32> {
    let s = token.trim().to_ascii_lowercase();
    if s == "0" {
        return Some(0.0);
    }
    let (num_str, factor) = if let Some(n) = s.strip_suffix("mm") {
        (n, 1.0_f32)
    } else if let Some(n) = s.strip_suffix("cm") {
        (n, 10.0)
    } else if let Some(n) = s.strip_suffix("in") {
        (n, 25.4)
    } else if let Some(n) = s.strip_suffix("pt") {
        (n, 25.4 / 72.0)
    } else {
        let n = s.strip_suffix("px")?;
        (n, 25.4 / 96.0)
    };
    let num: f32 = num_str.trim().parse().ok()?;
    if !num.is_finite() || num < 0.0 {
        return None;
    }
    Some(num * factor)
}

fn strip_css_comments(css: &str) -> String {
    let mut out = String::with_capacity(css.len());
    let mut rest = css;
    while let Some(start) = rest.find("/*") {
        out.push_str(&rest[..start]);
        if let Some(end_rel) = rest[start + 2..].find("*/") {
            rest = &rest[start + 2 + end_rel + 2..];
        } else {
            return out;
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_named_size_orientation_and_margin_shorthand() {
        let html = r#"<html><head><style>
            @page { size: A4 landscape; margin: 12mm 16mm 14mm; }
        </style></head><body></body></html>"#;
        let rules = parse_css_page_rules(html);
        assert_eq!(rules.size, Some(PageSize::A4));
        assert_eq!(rules.orientation, Some(Orientation::Landscape));
        assert_eq!(
            rules.margins_mm,
            Some([Some(12.0), Some(16.0), Some(14.0), Some(16.0)])
        );
    }

    #[test]
    fn parses_explicit_dimensions_and_page_first_override() {
        let html = r#"<html><head><style>
            /* ignored @page { size: A3; } */
            @page { size: 80mm 160mm; margin: 0.5in; }
            @page :first { margin: 0; }
        </style></head><body></body></html>"#;
        let rules = parse_css_page_rules(html);
        assert_eq!(
            rules.size,
            Some(PageSize::Custom {
                width_mm: 80.0,
                height_mm: 160.0
            })
        );
        let margins = rules.margins_mm.unwrap();
        assert!((margins[0].unwrap() - 12.7).abs() < 0.05);
        assert_eq!(
            rules.first_margins_mm,
            Some([Some(0.0), Some(0.0), Some(0.0), Some(0.0)])
        );
        assert!(rules.first_hide_header_footer);
    }

    #[test]
    fn parses_thermal_preset_and_individual_margin_sides() {
        let html = r#"<style>@page { size: 58mm; margin-top: 2cm; margin-left: 72pt; }</style>"#;
        let rules = parse_css_page_rules(html);
        assert_eq!(rules.size, Some(PageSize::Receipt58));
        let m = rules.margins_mm.unwrap();
        assert!((m[0].unwrap() - 20.0).abs() < 0.01);
        assert!(m[1].is_none());
        assert!((m[3].unwrap() - 25.4).abs() < 0.01);
    }
}
