use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use tracing::warn;

/// Supported raster image formats for direct PDF XObject embedding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ImageFormat {
    Png,
    Jpeg,
}

/// CSS `object-fit` mode for replaced `<img>` content sizing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum ImageFit {
    #[default]
    Fill,
    Contain,
    Cover,
    None,
    ScaleDown,
}

/// Computes the inner `(draw_x, draw_y, draw_w, draw_h)` rect in PDF points for drawing an
/// image with intrinsic size `(intrinsic_w_pt, intrinsic_h_pt)` inside CSS content box
/// `(box_x, box_y, box_w, box_h)` under the given [`ImageFit`] mode (centered `50% 50%`).
pub fn compute_image_draw_rect(
    box_x: f32,
    box_y: f32,
    box_w: f32,
    box_h: f32,
    intrinsic_w_pt: f32,
    intrinsic_h_pt: f32,
    fit: ImageFit,
) -> (f32, f32, f32, f32) {
    if intrinsic_w_pt <= 0.0 || intrinsic_h_pt <= 0.0 || box_w <= 0.0 || box_h <= 0.0 {
        return (box_x, box_y, box_w, box_h);
    }

    let (draw_w, draw_h) = match fit {
        ImageFit::Fill => (box_w, box_h),
        ImageFit::Contain => {
            let scale = (box_w / intrinsic_w_pt).min(box_h / intrinsic_h_pt);
            (intrinsic_w_pt * scale, intrinsic_h_pt * scale)
        }
        ImageFit::Cover => {
            let scale = (box_w / intrinsic_w_pt).max(box_h / intrinsic_h_pt);
            (intrinsic_w_pt * scale, intrinsic_h_pt * scale)
        }
        ImageFit::None => (intrinsic_w_pt, intrinsic_h_pt),
        ImageFit::ScaleDown => {
            let scale = (box_w / intrinsic_w_pt)
                .min(box_h / intrinsic_h_pt)
                .min(1.0);
            (intrinsic_w_pt * scale, intrinsic_h_pt * scale)
        }
    };

    let draw_x = box_x + (box_w - draw_w) * 0.5;
    let draw_y = box_y + (box_h - draw_h) * 0.5;
    (draw_x, draw_y, draw_w, draw_h)
}

/// Decoded image payload (raster PNG/JPEG bytes or parsed vector `usvg::Tree`) with
/// intrinsic pixel dimensions extracted without full RGBA decompression.
#[derive(Debug, Clone)]
pub enum LoadedImageData {
    Raster {
        data: Arc<Vec<u8>>,
        format: ImageFormat,
    },
    Svg(Arc<usvg::Tree>),
}

#[derive(Debug, Clone)]
pub struct LoadedImage {
    pub content: LoadedImageData,
    pub intrinsic_width: u32,
    pub intrinsic_height: u32,
}

/// Resolves an HTML `<img src="...">` attribute from either a Base64 `data:` URI
/// (`data:image/png;base64,...`, `data:image/jpeg;base64,...`) or a local file path
/// (resolved relative to `base_dir` when present).
pub fn load_image_src(src: &str, base_dir: Option<&Path>) -> Option<LoadedImage> {
    load_image_src_with_cache(src, base_dir, None)
}

/// Resolves an HTML `<img src="...">` attribute checking `preloaded` remote image bytes
/// first (zero-copy `Arc` clone), then Base64 `data:` URIs, then local file paths relative
/// to `base_dir`.
pub fn load_image_src_with_cache(
    src: &str,
    base_dir: Option<&Path>,
    preloaded: Option<&HashMap<String, Arc<Vec<u8>>>>,
) -> Option<LoadedImage> {
    let trimmed = src.trim();
    if trimmed.is_empty() {
        return None;
    }

    if let Some(cache) = preloaded
        && let Some(bytes) = cache.get(trimmed)
    {
        return parse_image_bytes_arc(Arc::clone(bytes));
    }

    let raw_bytes = if let Some(rest) = trimmed.strip_prefix("data:") {
        decode_data_uri(rest)?
    } else if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        warn!(
            src = trimmed,
            "skipping remote image URL (offline local/data-URI mode)"
        );
        return None;
    } else {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let path = Path::new(trimmed);
            let resolved = if path.is_absolute() {
                path.to_path_buf()
            } else if let Some(dir) = base_dir {
                dir.join(path)
            } else {
                path.to_path_buf()
            };
            match std::fs::read(&resolved) {
                Ok(bytes) => bytes,
                Err(err) => {
                    warn!(path = %resolved.display(), error = %err, "failed to read local image");
                    return None;
                }
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = base_dir;
            warn!(
                src = trimmed,
                "local filesystem image loading is disabled on wasm32; use data: URIs"
            );
            return None;
        }
    };

    parse_image_bytes(raw_bytes)
}

/// Detects PNG/JPEG/SVG format from magic bytes and parses intrinsic `(width, height)`.
pub fn parse_image_bytes(bytes: Vec<u8>) -> Option<LoadedImage> {
    parse_image_bytes_arc(Arc::new(bytes))
}

/// Zero-copy variant of [`parse_image_bytes`] that reuses an existing `Arc<Vec<u8>>`.
pub fn parse_image_bytes_arc(bytes: Arc<Vec<u8>>) -> Option<LoadedImage> {
    if let Some((w, h)) = parse_png_dimensions(&bytes) {
        return Some(LoadedImage {
            content: LoadedImageData::Raster {
                data: bytes,
                format: ImageFormat::Png,
            },
            intrinsic_width: w,
            intrinsic_height: h,
        });
    }
    if let Some((w, h)) = parse_jpeg_dimensions(&bytes) {
        return Some(LoadedImage {
            content: LoadedImageData::Raster {
                data: bytes,
                format: ImageFormat::Jpeg,
            },
            intrinsic_width: w,
            intrinsic_height: h,
        });
    }
    if crate::engine::svg::looks_like_svg(&bytes)
        && let Some(parsed) = crate::engine::svg::parse_svg_bytes(&bytes)
    {
        return Some(LoadedImage {
            content: LoadedImageData::Svg(parsed.tree),
            intrinsic_width: parsed.intrinsic_width,
            intrinsic_height: parsed.intrinsic_height,
        });
    }
    warn!("unsupported or malformed image bytes (expected PNG, JPEG, or SVG)");
    None
}

fn decode_data_uri(rest: &str) -> Option<Vec<u8>> {
    let (meta, payload) = rest.split_once(',')?;
    let meta_lower = meta.to_ascii_lowercase();
    if meta_lower.starts_with("image/svg+xml") {
        return crate::engine::svg::decode_svg_data_uri(&meta_lower, payload);
    }
    if !meta_lower.contains(";base64") {
        warn!(meta, "non-base64 image data URI is not supported");
        return None;
    }
    if !meta_lower.starts_with("image/png")
        && !meta_lower.starts_with("image/jpeg")
        && !meta_lower.starts_with("image/jpg")
    {
        warn!(meta, "unsupported image MIME type in data URI");
        return None;
    }
    decode_base64(payload)
}

/// Zero-dependency RFC 4648 Base64 decoder ignoring ASCII whitespace.
pub fn decode_base64(input: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity((input.len() * 3) / 4);
    let mut buf: u32 = 0;
    let mut bits: u8 = 0;

    for b in input.bytes() {
        let val = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => break,
            b' ' | b'\n' | b'\r' | b'\t' => continue,
            _ => return None,
        };
        buf = (buf << 6) | (val as u32);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
            buf &= (1 << bits) - 1;
        }
    }

    Some(out)
}

/// Parses width and height from a PNG IHDR chunk (bytes 16..24).
pub fn parse_png_dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    const PNG_SIG: &[u8; 8] = b"\x89PNG\r\n\x1a\n";
    if bytes.len() < 24 || &bytes[0..8] != PNG_SIG || &bytes[12..16] != b"IHDR" {
        return None;
    }
    let width = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
    let height = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
    if width == 0 || height == 0 {
        return None;
    }
    Some((width, height))
}

/// Scans JPEG SOF0..SOF15 markers to extract intrinsic `(width, height)`.
pub fn parse_jpeg_dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    if bytes.len() < 4 || bytes[0] != 0xFF || bytes[1] != 0xD8 {
        return None;
    }
    let mut i = 2;
    while i + 3 < bytes.len() {
        if bytes[i] != 0xFF {
            i += 1;
            continue;
        }
        while i < bytes.len() && bytes[i] == 0xFF {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let marker = bytes[i];
        i += 1;

        // Standalone markers without length payload.
        if marker == 0xD8 || marker == 0xD9 || (0xD0..=0xD7).contains(&marker) || marker == 0x01 {
            continue;
        }
        if i + 1 >= bytes.len() {
            break;
        }
        let seg_len = u16::from_be_bytes([bytes[i], bytes[i + 1]]) as usize;
        if seg_len < 2 || i + seg_len > bytes.len() {
            break;
        }

        let is_sof = matches!(
            marker,
            0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF
        );
        if is_sof && seg_len >= 7 {
            let height = u16::from_be_bytes([bytes[i + 3], bytes[i + 4]]) as u32;
            let width = u16::from_be_bytes([bytes[i + 5], bytes[i + 6]]) as u32;
            if width > 0 && height > 0 {
                return Some((width, height));
            }
        }
        i += seg_len;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_base64_png_dimensions() {
        // Minimal valid 1x1 transparent PNG.
        let data_uri = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";
        let img = load_image_src(data_uri, None).expect("should decode 1x1 PNG data URI");
        assert!(matches!(
            img.content,
            LoadedImageData::Raster {
                format: ImageFormat::Png,
                ..
            }
        ));
        assert_eq!(img.intrinsic_width, 1);
        assert_eq!(img.intrinsic_height, 1);
    }

    #[test]
    fn parses_jpeg_sof0_dimensions() {
        // Minimal synthetic JPEG header with SOI + SOF0 (width=320, height=200).
        let jpeg = vec![
            0xFF, 0xD8, // SOI
            0xFF, 0xC0, // SOF0
            0x00, 0x0B, // length = 11
            0x08, // precision
            0x00, 0xC8, // height = 200
            0x01, 0x40, // width = 320
            0x01, 0x01, 0x11, 0x00, // 1 component
            0xFF, 0xD9, // EOI
        ];
        let img = parse_image_bytes(jpeg).expect("should parse JPEG SOF0");
        assert!(matches!(
            img.content,
            LoadedImageData::Raster {
                format: ImageFormat::Jpeg,
                ..
            }
        ));
        assert_eq!(img.intrinsic_width, 320);
        assert_eq!(img.intrinsic_height, 200);
    }

    #[test]
    fn rejects_invalid_image_bytes() {
        assert!(parse_image_bytes(b"not an image".to_vec()).is_none());
    }

    #[test]
    fn computes_object_fit_contain_cover_and_scale_down() {
        // 100x100 square image inside a 200x100 wide box.
        let (x, y, w, h) =
            compute_image_draw_rect(0.0, 0.0, 200.0, 100.0, 100.0, 100.0, ImageFit::Contain);
        assert!(
            (x - 50.0).abs() < 1e-3
                && y.abs() < 1e-3
                && (w - 100.0).abs() < 1e-3
                && (h - 100.0).abs() < 1e-3
        );

        let (x, y, w, h) =
            compute_image_draw_rect(0.0, 0.0, 200.0, 100.0, 100.0, 100.0, ImageFit::Cover);
        assert!(
            x.abs() < 1e-3
                && (y + 50.0).abs() < 1e-3
                && (w - 200.0).abs() < 1e-3
                && (h - 200.0).abs() < 1e-3
        );

        // 50x50 image inside 200x100 box: scale-down must NOT upscale beyond 50x50.
        let (x, y, w, h) =
            compute_image_draw_rect(10.0, 20.0, 200.0, 100.0, 50.0, 50.0, ImageFit::ScaleDown);
        assert!(
            (x - 85.0).abs() < 1e-3
                && (y - 45.0).abs() < 1e-3
                && (w - 50.0).abs() < 1e-3
                && (h - 50.0).abs() < 1e-3
        );
    }
}
