//! Native vector SVG parsing powered by `usvg` (paired with `krilla-svg` in `pdf.rs`).
//! Remains 100% WebAssembly-portable by gating system font discovery on native targets.

use std::sync::Arc;
#[cfg(all(not(target_arch = "wasm32"), feature = "system-fonts"))]
use std::sync::OnceLock;

use tracing::warn;
use usvg::{Options, Tree};

#[cfg(all(not(target_arch = "wasm32"), feature = "system-fonts"))]
static SYSTEM_SVG_FONTDB: OnceLock<Arc<usvg::fontdb::Database>> = OnceLock::new();

#[cfg(all(not(target_arch = "wasm32"), feature = "system-fonts"))]
fn shared_svg_fontdb() -> &'static Arc<usvg::fontdb::Database> {
    SYSTEM_SVG_FONTDB.get_or_init(|| {
        let mut db = usvg::fontdb::Database::new();
        db.load_system_fonts();
        Arc::new(db)
    })
}

/// Parsed vector SVG tree with integer intrinsic pixel dimensions derived from `viewBox`/`width`/`height`.
#[derive(Debug, Clone)]
pub struct ParsedSvg {
    pub tree: Arc<Tree>,
    pub intrinsic_width: u32,
    pub intrinsic_height: u32,
}

/// Parses raw SVG XML bytes into a vector [`ParsedSvg`].
pub fn parse_svg_bytes(bytes: &[u8]) -> Option<ParsedSvg> {
    #[cfg_attr(
        not(all(not(target_arch = "wasm32"), feature = "system-fonts")),
        allow(unused_mut)
    )]
    let mut opts = Options::default();
    #[cfg(all(not(target_arch = "wasm32"), feature = "system-fonts"))]
    {
        opts.fontdb = Arc::clone(shared_svg_fontdb());
    }
    let tree = match Tree::from_data(bytes, &opts) {
        Ok(t) => t,
        Err(err) => {
            warn!(error = %err, "failed to parse SVG bytes with usvg");
            return None;
        }
    };
    let size = tree.size();
    let w = size.width().ceil().max(1.0) as u32;
    let h = size.height().ceil().max(1.0) as u32;
    Some(ParsedSvg {
        tree: Arc::new(tree),
        intrinsic_width: w,
        intrinsic_height: h,
    })
}

/// Parses an SVG XML string into a vector [`ParsedSvg`].
pub fn parse_svg_str(xml: &str) -> Option<ParsedSvg> {
    parse_svg_bytes(xml.as_bytes())
}

/// Returns `true` when raw bytes look like an SVG XML document (skipping BOM and whitespace).
pub fn looks_like_svg(bytes: &[u8]) -> bool {
    let mut slice = bytes;
    if slice.starts_with(&[0xEF, 0xBB, 0xBF]) {
        slice = &slice[3..];
    }
    let head_len = slice.len().min(512);
    let head = String::from_utf8_lossy(&slice[..head_len]);
    let trimmed = head.trim_start().to_ascii_lowercase();
    trimmed.starts_with("<svg")
        || (trimmed.starts_with("<?xml") && trimmed.contains("<svg"))
        || (trimmed.starts_with("<!doctype svg"))
}

/// Decodes a `data:image/svg+xml` URI payload (both `;base64` and URL-encoded / raw UTF-8).
pub fn decode_svg_data_uri(meta_lower: &str, payload: &str) -> Option<Vec<u8>> {
    if meta_lower.contains(";base64") {
        crate::engine::images::decode_base64(payload)
    } else {
        Some(percent_decode(payload))
    }
}

/// Minimal zero-dependency RFC 3986 percent-decoder for inline `data:image/svg+xml` URIs.
pub fn percent_decode(input: &str) -> Vec<u8> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2]))
        {
            out.push((hi << 4) | lo);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    out
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Rewrites inline `<svg>...</svg>` elements inside an HTML document into replaced
/// `<img src="data:image/svg+xml;base64,..." width="..." height="..." />` tags so Taffy
/// reserves exact intrinsic `width`/`height` space in Flexbox/Grid layouts even when
/// `blitz-dom`'s heavy built-in `svg` feature is disabled. `pdf.rs` still renders every
/// SVG as 100% native vector paths via `usvg` + `krilla-svg`.
pub fn rewrite_inline_svgs_as_img(html: &str) -> String {
    let lower = html.to_ascii_lowercase();
    if !lower.contains("<svg") {
        return html.to_string();
    }

    let mut out = String::with_capacity(html.len() + 256);
    let mut cursor = 0;

    while let Some(rel) = lower[cursor..].find("<svg") {
        let open_start = cursor + rel;
        let after_name = open_start + "<svg".len();
        if let Some(ch) = html[after_name..].chars().next()
            && !ch.is_ascii_whitespace()
            && ch != '>'
            && ch != '/'
        {
            out.push_str(&html[cursor..after_name]);
            cursor = after_name;
            continue;
        }
        // Skip `<svg` appearing inside `<script>` or `<!-- ... -->` comments.
        if is_inside_ignored_context(&lower[..open_start]) {
            out.push_str(&html[cursor..after_name]);
            cursor = after_name;
            continue;
        }

        let Some(gt_rel) = html[open_start..].find('>') else {
            break;
        };
        let open_end = open_start + gt_rel + 1;
        let open_tag = &html[open_start..open_end];
        let self_closing = open_tag.trim_end().ends_with("/>");

        let svg_end = if self_closing {
            open_end
        } else {
            find_matching_svg_end(&lower, open_end).unwrap_or(html.len())
        };

        out.push_str(&html[cursor..open_start]);
        let raw_svg = &html[open_start..svg_end];
        let standalone_svg = ensure_svg_xmlns(raw_svg);

        if let Some(parsed) = parse_svg_str(&standalone_svg) {
            let b64 = encode_base64(standalone_svg.as_bytes());
            out.push_str(r#"<img src="data:image/svg+xml;base64,"#);
            out.push_str(&b64);
            out.push('"');
            out.push_str(&format!(
                r#" width="{}" height="{}""#,
                parsed.intrinsic_width, parsed.intrinsic_height
            ));
            if let Some(style) = extract_tag_attr(open_tag, "style") {
                out.push_str(r#" style=""#);
                out.push_str(style);
                out.push('"');
            }
            if let Some(class) = extract_tag_attr(open_tag, "class") {
                out.push_str(r#" class=""#);
                out.push_str(class);
                out.push('"');
            }
            out.push_str(" />");
        } else {
            out.push_str(raw_svg);
        }

        cursor = svg_end;
    }

    out.push_str(&html[cursor..]);
    out
}

fn is_inside_ignored_context(prefix_lower: &str) -> bool {
    if let Some(last_comment) = prefix_lower.rfind("<!--")
        && !prefix_lower[last_comment..].contains("-->")
    {
        return true;
    }
    if let Some(last_script) = prefix_lower.rfind("<script")
        && !prefix_lower[last_script..].contains("</script>")
    {
        return true;
    }
    false
}

fn find_matching_svg_end(lower: &str, start: usize) -> Option<usize> {
    let mut depth = 1usize;
    let mut pos = start;
    while pos < lower.len() {
        let next_open = lower[pos..].find("<svg").map(|r| pos + r);
        let next_close = lower[pos..].find("</svg>").map(|r| pos + r);
        match (next_open, next_close) {
            (Some(o), Some(c)) if o < c => {
                let after = o + "<svg".len();
                let is_tag = lower[after..]
                    .chars()
                    .next()
                    .is_some_and(|ch| ch.is_ascii_whitespace() || ch == '>' || ch == '/');
                if is_tag {
                    let gt = lower[o..].find('>').map(|r| o + r + 1)?;
                    if !lower[o..gt].trim_end().ends_with("/>") {
                        depth += 1;
                    }
                    pos = gt;
                } else {
                    pos = after;
                }
            }
            (_, Some(c)) => {
                depth -= 1;
                pos = c + "</svg>".len();
                if depth == 0 {
                    return Some(pos);
                }
            }
            _ => return None,
        }
    }
    None
}

fn ensure_svg_xmlns(svg: &str) -> String {
    let Some(gt) = svg.find('>') else {
        return svg.to_string();
    };
    // Fix HTML5-lowercased `viewbox=` back to XML case-sensitive `viewBox=` for `usvg`.
    let open_fixed = if svg[..gt].contains("viewbox=") {
        svg[..gt].replace("viewbox=", "viewBox=")
    } else {
        svg[..gt].to_string()
    };
    if open_fixed.to_ascii_lowercase().contains("xmlns=") {
        let mut out = String::with_capacity(svg.len());
        out.push_str(&open_fixed);
        out.push_str(&svg[gt..]);
        return out;
    }
    let insert_at = if open_fixed.trim_end().ends_with('/') {
        open_fixed.rfind('/').unwrap_or(open_fixed.len())
    } else {
        open_fixed.len()
    };
    let mut out = String::with_capacity(svg.len() + 40);
    out.push_str(&open_fixed[..insert_at]);
    out.push_str(r#" xmlns="http://www.w3.org/2000/svg""#);
    out.push_str(&open_fixed[insert_at..]);
    out.push_str(&svg[gt..]);
    out
}

fn extract_tag_attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let lower = tag.to_ascii_lowercase();
    let needle = format!("{name}=");
    let pos = lower.find(&needle)?;
    let rest = &tag[pos + needle.len()..];
    let first = rest.as_bytes().first()?;
    if *first == b'"' || *first == b'\'' {
        let quote = *first as char;
        let inner = &rest[1..];
        let end = inner.find(quote)?;
        Some(&inner[..end])
    } else {
        let end = rest
            .find(|c: char| c.is_ascii_whitespace() || c == '>' || c == '/')
            .unwrap_or(rest.len());
        Some(&rest[..end])
    }
}

fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    let mut i = 0;
    while i < input.len() {
        let b0 = input[i] as u32;
        let b1 = if i + 1 < input.len() {
            input[i + 1] as u32
        } else {
            0
        };
        let b2 = if i + 2 < input.len() {
            input[i + 2] as u32
        } else {
            0
        };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((n >> 12) & 0x3F) as usize] as char);
        if i + 1 < input.len() {
            out.push(TABLE[((n >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if i + 2 < input.len() {
            out.push(TABLE[(n & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        i += 3;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_inline_svg_and_detects_magic_prefix() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 120 60" width="120" height="60">
            <rect x="4" y="4" width="112" height="52" rx="8" fill="#2563eb" />
            <circle cx="30" cy="30" r="14" fill="#ffffff" />
        </svg>"##;
        assert!(looks_like_svg(svg.as_bytes()));
        assert!(!looks_like_svg(b"\x89PNG\r\n\x1a\n"));

        let parsed = parse_svg_str(svg).expect("should parse valid SVG");
        assert_eq!(parsed.intrinsic_width, 120);
        assert_eq!(parsed.intrinsic_height, 60);
    }

    #[test]
    fn decodes_percent_encoded_svg_data_uri() {
        let raw = "%3Csvg%20xmlns%3D%22http%3A%2F%2Fwww.w3.org%2F2000%2Fsvg%22%20width%3D%2240%22%20height%3D%2220%22%3E%3Crect%20width%3D%2240%22%20height%3D%2220%22%20fill%3D%22red%22%2F%3E%3C%2Fsvg%3E";
        let decoded = decode_svg_data_uri("image/svg+xml;charset=utf-8", raw).unwrap();
        let parsed = parse_svg_bytes(&decoded).expect("should parse decoded SVG");
        assert_eq!(parsed.intrinsic_width, 40);
        assert_eq!(parsed.intrinsic_height, 20);
    }

    #[test]
    fn rewrites_inline_svg_to_sized_data_uri_img() {
        let html = r##"<div><svg width="48" height="24" viewBox="0 0 48 24" class="logo"><rect width="48" height="24" fill="#4f46e5"/></svg></div>"##;
        let rewritten = rewrite_inline_svgs_as_img(html);
        assert!(rewritten.contains(r#"<img src="data:image/svg+xml;base64,"#));
        assert!(rewritten.contains(r#"width="48" height="24""#));
        assert!(rewritten.contains(r#"class="logo""#));
        assert!(!rewritten.contains("<svg"));
    }
}
