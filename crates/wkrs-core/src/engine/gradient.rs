//! Lightweight CSS `linear-gradient(...)` parser for native vector PDF gradient painting.

use crate::engine::{GradientStop, Rgba};

/// Parsed CSS `linear-gradient(...)` specification.
#[derive(Debug, Clone, PartialEq)]
pub struct ParsedLinearGradient {
    /// CSS angle in degrees (`0` = to top, `90` = to right, `180` = to bottom, `270` = to left).
    pub angle_deg: f32,
    pub stops: Vec<GradientStop>,
}

/// Extracts and parses the first `linear-gradient(...)` function from a CSS `background` or
/// `background-image` value (or full inline `style` attribute string).
pub fn parse_linear_gradient_from_style(style: &str, opacity: f32) -> Option<ParsedLinearGradient> {
    let lower = style.to_ascii_lowercase();
    let start = lower.find("linear-gradient(")?;
    let args_start = start + "linear-gradient(".len();

    // Match closing `)` accounting for nested `rgb(...)` / `rgba(...)` parentheses.
    let mut depth = 1usize;
    let mut end_idx = None;
    for (rel, ch) in style[args_start..].char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    end_idx = Some(args_start + rel);
                    break;
                }
            }
            _ => {}
        }
    }
    let args = &style[args_start..end_idx?];
    parse_linear_gradient_args(args, opacity)
}

fn parse_linear_gradient_args(args: &str, opacity: f32) -> Option<ParsedLinearGradient> {
    let parts = split_top_level_commas(args);
    if parts.is_empty() {
        return None;
    }

    let mut angle_deg = 180.0_f32; // CSS default: `to bottom`.
    let mut stop_start = 0usize;

    if let Some(dir_angle) = parse_direction_or_angle(parts[0]) {
        angle_deg = dir_angle;
        stop_start = 1;
    }

    let mut raw_stops: Vec<(Option<f32>, Rgba)> = Vec::new();
    for part in &parts[stop_start..] {
        if let Some(stop) = parse_color_stop(part, opacity) {
            raw_stops.push(stop);
        }
    }

    if raw_stops.len() < 2 {
        return None;
    }

    let last = raw_stops.len() - 1;
    let mut offsets: Vec<Option<f32>> = raw_stops.iter().map(|(o, _)| *o).collect();
    if offsets[0].is_none() {
        offsets[0] = Some(0.0);
    }
    if offsets[last].is_none() {
        offsets[last] = Some(1.0);
    }

    // Linearly interpolate any unspecified intermediate stop offsets.
    let mut i = 0;
    while i < offsets.len() {
        if offsets[i].is_some() {
            i += 1;
            continue;
        }
        let start_known = offsets[i - 1].unwrap_or(0.0);
        let mut j = i + 1;
        while j < offsets.len() && offsets[j].is_none() {
            j += 1;
        }
        let end_known = offsets[j].unwrap_or(1.0);
        let span = (j - (i - 1)) as f32;
        for (k, slot) in offsets[i..j].iter_mut().enumerate() {
            *slot = Some(start_known + (end_known - start_known) * ((k + 1) as f32 / span));
        }
        i = j + 1;
    }

    let mut prev_offset = 0.0_f32;
    let stops: Vec<GradientStop> = raw_stops
        .into_iter()
        .zip(offsets)
        .map(|((_, color), off)| {
            let clamped = off.unwrap_or(0.0).clamp(prev_offset, 1.0);
            prev_offset = clamped;
            GradientStop {
                offset: clamped,
                color,
            }
        })
        .collect();

    Some(ParsedLinearGradient { angle_deg, stops })
}

/// Computes `(x1, y1, x2, y2)` endpoints inside `[x, x + w] × [y, y + h]` for a CSS angle
/// (`0deg` = to top, `90deg` = to right, `180deg` = to bottom, `270deg` = to left).
pub fn css_gradient_endpoints(
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    angle_deg: f32,
) -> (f32, f32, f32, f32) {
    let rad = angle_deg.to_radians();
    // In screen/PDF coordinates (+Y down): 0deg points straight up (0, -1), 90deg points right (1, 0).
    let dx = rad.sin();
    let dy = -rad.cos();
    let half_len = (dx.abs() * w + dy.abs() * h) * 0.5;
    let cx = x + w * 0.5;
    let cy = y + h * 0.5;
    (
        cx - dx * half_len,
        cy - dy * half_len,
        cx + dx * half_len,
        cy + dy * half_len,
    )
}

fn split_top_level_commas(s: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut start = 0usize;
    for (idx, ch) in s.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                let piece = s[start..idx].trim();
                if !piece.is_empty() {
                    parts.push(piece);
                }
                start = idx + 1;
            }
            _ => {}
        }
    }
    let tail = s[start..].trim();
    if !tail.is_empty() {
        parts.push(tail);
    }
    parts
}

fn parse_direction_or_angle(token: &str) -> Option<f32> {
    let t = token.trim().to_ascii_lowercase();
    if let Some(dir) = t.strip_prefix("to ") {
        let mut has_top = false;
        let mut has_bottom = false;
        let mut has_left = false;
        let mut has_right = false;
        for word in dir.split_whitespace() {
            match word {
                "top" => has_top = true,
                "bottom" => has_bottom = true,
                "left" => has_left = true,
                "right" => has_right = true,
                _ => return None,
            }
        }
        return match (has_top, has_bottom, has_left, has_right) {
            (true, false, false, false) => Some(0.0),
            (false, true, false, false) => Some(180.0),
            (false, false, true, false) => Some(270.0),
            (false, false, false, true) => Some(90.0),
            (true, false, false, true) => Some(45.0),
            (false, true, false, true) => Some(135.0),
            (false, true, true, false) => Some(225.0),
            (true, false, true, false) => Some(315.0),
            _ => None,
        };
    }

    if let Some(n) = t.strip_suffix("deg") {
        n.trim().parse::<f32>().ok().filter(|v| v.is_finite())
    } else if let Some(n) = t.strip_suffix("rad") {
        n.trim()
            .parse::<f32>()
            .ok()
            .filter(|v| v.is_finite())
            .map(f32::to_degrees)
    } else if let Some(n) = t.strip_suffix("turn") {
        n.trim()
            .parse::<f32>()
            .ok()
            .filter(|v| v.is_finite())
            .map(|v| v * 360.0)
    } else {
        None
    }
}

fn parse_color_stop(raw: &str, opacity: f32) -> Option<(Option<f32>, Rgba)> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }

    // Split color token from optional trailing offset percentage (keeping `rgba(...)` intact).
    let (color_str, offset_str) = if let Some(close_paren) = trimmed.find(')') {
        let color = &trimmed[..=close_paren];
        let rest = trimmed[close_paren + 1..].trim();
        (color, if rest.is_empty() { None } else { Some(rest) })
    } else if let Some((c, off)) = trimmed.split_once(char::is_whitespace) {
        (c.trim(), Some(off.trim()))
    } else {
        (trimmed, None)
    };

    let color = parse_css_color(color_str, opacity)?;
    let offset = offset_str.and_then(|s| {
        let first = s.split_whitespace().next()?;
        if let Some(pct) = first.strip_suffix('%') {
            pct.trim()
                .parse::<f32>()
                .ok()
                .map(|v| (v / 100.0).clamp(0.0, 1.0))
        } else {
            None
        }
    });
    Some((offset, color))
}

fn parse_css_color(raw: &str, opacity: f32) -> Option<Rgba> {
    let s = raw.trim().to_ascii_lowercase();
    if s == "transparent" {
        return Some(Rgba {
            r: 0,
            g: 0,
            b: 0,
            a: 0.0,
        });
    }
    if s == "white" {
        return Some(Rgba {
            r: 255,
            g: 255,
            b: 255,
            a: opacity.clamp(0.0, 1.0),
        });
    }
    if s == "black" {
        return Some(Rgba {
            r: 0,
            g: 0,
            b: 0,
            a: opacity.clamp(0.0, 1.0),
        });
    }
    if let Some(hex) = s.strip_prefix('#') {
        return parse_hex_color(hex, opacity);
    }
    if let Some(inner) = s
        .strip_prefix("rgba(")
        .or_else(|| s.strip_prefix("rgb("))
        .and_then(|r| r.strip_suffix(')'))
    {
        let normalized = inner.replace('/', ",");
        let vals: Vec<&str> = normalized
            .split([',', ' '])
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .collect();
        if vals.len() >= 3 {
            let r = parse_u8_channel(vals[0])?;
            let g = parse_u8_channel(vals[1])?;
            let b = parse_u8_channel(vals[2])?;
            let a = vals
                .get(3)
                .and_then(|v| {
                    if let Some(pct) = v.strip_suffix('%') {
                        pct.trim().parse::<f32>().ok().map(|p| p / 100.0)
                    } else {
                        v.parse::<f32>().ok()
                    }
                })
                .unwrap_or(1.0);
            return Some(Rgba {
                r,
                g,
                b,
                a: (a * opacity).clamp(0.0, 1.0),
            });
        }
    }
    None
}

fn parse_u8_channel(s: &str) -> Option<u8> {
    if let Some(pct) = s.strip_suffix('%') {
        let p = pct.trim().parse::<f32>().ok()?;
        Some((p.clamp(0.0, 100.0) * 2.55).round() as u8)
    } else {
        let v = s.trim().parse::<f32>().ok()?;
        Some(v.clamp(0.0, 255.0).round() as u8)
    }
}

fn parse_hex_color(hex: &str, opacity: f32) -> Option<Rgba> {
    let bytes = hex.as_bytes();
    let (r, g, b, a) = match bytes.len() {
        3 => {
            let r = u8::from_str_radix(&hex[0..1], 16).ok()? * 17;
            let g = u8::from_str_radix(&hex[1..2], 16).ok()? * 17;
            let b = u8::from_str_radix(&hex[2..3], 16).ok()? * 17;
            (r, g, b, 1.0)
        }
        4 => {
            let r = u8::from_str_radix(&hex[0..1], 16).ok()? * 17;
            let g = u8::from_str_radix(&hex[1..2], 16).ok()? * 17;
            let b = u8::from_str_radix(&hex[2..3], 16).ok()? * 17;
            let a = (u8::from_str_radix(&hex[3..4], 16).ok()? * 17) as f32 / 255.0;
            (r, g, b, a)
        }
        6 => {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            (r, g, b, 1.0)
        }
        8 => {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            let a = u8::from_str_radix(&hex[6..8], 16).ok()? as f32 / 255.0;
            (r, g, b, a)
        }
        _ => return None,
    };
    Some(Rgba {
        r,
        g,
        b,
        a: (a * opacity).clamp(0.0, 1.0),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_angle_hex_and_rgba_stops() {
        let style =
            "background: linear-gradient(135deg, #2563eb 0%, rgba(16, 185, 129, 0.8) 100%);";
        let grad = parse_linear_gradient_from_style(style, 1.0).unwrap();
        assert!((grad.angle_deg - 135.0).abs() < 0.01);
        assert_eq!(grad.stops.len(), 2);
        assert_eq!(grad.stops[0].color.r, 0x25);
        assert!((grad.stops[0].offset - 0.0).abs() < 0.001);
        assert_eq!(grad.stops[1].color.g, 185);
        assert!((grad.stops[1].color.a - 0.8).abs() < 0.001);
    }

    #[test]
    fn parses_direction_keywords_and_interpolates_offsets() {
        let grad = parse_linear_gradient_from_style(
            "background-image: linear-gradient(to right, #fff, #3b82f6, transparent);",
            1.0,
        )
        .unwrap();
        assert!((grad.angle_deg - 90.0).abs() < 0.01);
        assert_eq!(grad.stops.len(), 3);
        assert!((grad.stops[1].offset - 0.5).abs() < 0.001);
        assert_eq!(grad.stops[2].color.a, 0.0);
    }

    #[test]
    fn computes_css_gradient_endpoints_for_cardinal_angles() {
        let (x1, y1, x2, y2) = css_gradient_endpoints(0.0, 0.0, 100.0, 50.0, 90.0);
        assert!((x1 - 0.0).abs() < 0.01 && (x2 - 100.0).abs() < 0.01);
        assert!((y1 - 25.0).abs() < 0.01 && (y2 - 25.0).abs() < 0.01);

        let (_, y1, _, y2) = css_gradient_endpoints(0.0, 0.0, 100.0, 50.0, 180.0);
        assert!((y1 - 0.0).abs() < 0.01 && (y2 - 50.0).abs() < 0.01);
    }
}
