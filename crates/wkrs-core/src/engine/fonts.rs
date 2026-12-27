use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, OnceLock, RwLock};

use blitz_dom::FontContext;
use krilla::Data;
use krilla::text::Font;
use parley::fontique::{
    Blob, Collection, CollectionOptions, FamilyId, GenericFamily, SourceCache, SourceCacheOptions,
};
use tracing::warn;

use crate::engine::FontHandle;

/// Known system CJK font locations checked as fallback if a minimal environment
/// lacks complete system font discovery (macOS & Linux).
#[cfg(all(feature = "system-fonts", not(target_arch = "wasm32")))]
const FALLBACK_CJK_FONT_PATHS: &[&str] = &[
    "/System/Library/Fonts/Hiragino Sans GB.ttc",
    "/System/Library/Fonts/STHeiti Medium.ttc",
    "/System/Library/Fonts/STHeiti Light.ttc",
    "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc",
];

static SYSTEM_FONT_CONTEXT: OnceLock<FontContext> = OnceLock::new();
/// Keyed by `(len, sampled_content_hash)` rather than `Blob::id()` because `fontique`'s
/// `SourceCache` stores `WeakBlob`s and mints a fresh `Blob::id()` whenever a font is
/// re-mapped on a later request.
type FontBlobMap = HashMap<(usize, u64), Arc<Vec<u8>>>;

static SYSTEM_FONT_BLOBS: OnceLock<RwLock<FontBlobMap>> = OnceLock::new();

fn system_font_blobs() -> &'static RwLock<FontBlobMap> {
    SYSTEM_FONT_BLOBS.get_or_init(|| RwLock::new(HashMap::new()))
}

/// Fast deterministic content fingerprint (`(len, fnv1a_hash)` over head/middle/tail samples).
fn blob_fingerprint(data: &[u8]) -> (usize, u64) {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let feed = |h: &mut u64, slice: &[u8]| {
        for &b in slice {
            *h ^= b as u64;
            *h = h.wrapping_mul(0x0100_0000_01b3);
        }
    };
    const SAMPLE: usize = 256;
    if data.len() <= SAMPLE * 3 {
        feed(&mut hash, data);
    } else {
        let mid = data.len() / 2 - SAMPLE / 2;
        feed(&mut hash, &data[..SAMPLE]);
        feed(&mut hash, &data[mid..mid + SAMPLE]);
        feed(&mut hash, &data[data.len() - SAMPLE..]);
    }
    (data.len(), hash)
}

/// Per-document (and cross-request for system fonts) shared font state.
///
/// Reuses one `shared: true` `parley::FontContext` (`O(1)` clone backed by `Arc`) and
/// deduplicates copied font blobs (`Arc<Vec<u8>>`) by `Blob::id()` both within a document
/// and process-wide for shared system fonts (zero re-copying on warm `--serve` requests).
pub struct SharedFontState {
    font_ctx: FontContext,
    blob_cache: HashMap<u64, Arc<Vec<u8>>>,
    use_global_blob_cache: bool,
    first_custom_font: Option<Font>,
}

impl SharedFontState {
    pub fn new(font_dir: Option<&Path>) -> Self {
        Self::new_with_bytes(font_dir, &[])
    }

    pub fn new_with_bytes(font_dir: Option<&Path>, custom_fonts: &[Vec<u8>]) -> Self {
        let mut font_ctx = build_font_context(font_dir);
        let mut first_custom_font = None;
        let mut registered_families: Vec<FamilyId> = Vec::new();
        for bytes in custom_fonts {
            if bytes.is_empty() {
                continue;
            }
            let shared_bytes = Arc::new(bytes.clone());
            if first_custom_font.is_none() {
                first_custom_font = Font::new(Data::from(Arc::clone(&shared_bytes)), 0);
            }
            let blob = Blob::new(shared_bytes);
            let families = font_ctx.collection.register_fonts(blob, None);
            for (family_id, _) in families {
                if !registered_families.contains(&family_id) {
                    registered_families.push(family_id);
                }
            }
        }
        // Map custom in-memory fonts into CSS generic fallback families so `sans-serif`,
        // `serif`, `monospace`, and `system-ui` resolve cleanly even when `system_fonts: false`
        // (such as inside WebAssembly / browser sandboxes).
        if !registered_families.is_empty() {
            for generic in [
                GenericFamily::SansSerif,
                GenericFamily::Serif,
                GenericFamily::Monospace,
                GenericFamily::SystemUi,
            ] {
                font_ctx
                    .collection
                    .append_generic_families(generic, registered_families.iter().copied());
            }
        }
        Self {
            font_ctx,
            blob_cache: HashMap::new(),
            use_global_blob_cache: font_dir.is_none() && custom_fonts.is_empty(),
            first_custom_font,
        }
    }

    /// Cheap `O(1)` handle clone sharing the same underlying font collection & source cache.
    pub fn clone_font_context(&self) -> FontContext {
        self.font_ctx.clone()
    }

    /// Returns a deduplicated `Arc<Vec<u8>>` for a Parley font blob so large `.ttc` CJK
    /// collections (e.g. 25–60 MB) are copied at most once per document (and once per
    /// process for system fonts).
    pub fn blob_bytes(&mut self, blob: &Blob<u8>) -> Arc<Vec<u8>> {
        let id = blob.id();
        if let Some(cached) = self.blob_cache.get(&id) {
            return Arc::clone(cached);
        }

        if self.use_global_blob_cache {
            let key = blob_fingerprint(blob.data());
            let global = system_font_blobs();
            if let Some(cached) = global
                .read()
                .unwrap_or_else(|e| e.into_inner())
                .get(&key)
                .cloned()
            {
                self.blob_cache.insert(id, Arc::clone(&cached));
                return cached;
            }
            let copied = Arc::new(blob.data().to_vec());
            global
                .write()
                .unwrap_or_else(|e| e.into_inner())
                .insert(key, Arc::clone(&copied));
            self.blob_cache.insert(id, Arc::clone(&copied));
            return copied;
        }

        let copied = Arc::new(blob.data().to_vec());
        self.blob_cache.insert(id, Arc::clone(&copied));
        copied
    }

    /// Returns a `krilla::text::Font` from the first in-memory custom font (if provided).
    pub fn first_custom_krilla_font(&self) -> Option<Font> {
        self.first_custom_font.clone()
    }
}

/// Builds (or clones from the process-wide shared cache) a `parley::FontContext`
/// with `shared: true` collection & source cache plus optional `--font-dir` custom fonts.
pub fn build_font_context(font_dir: Option<&Path>) -> FontContext {
    if font_dir.is_none() {
        return SYSTEM_FONT_CONTEXT
            .get_or_init(init_system_font_context)
            .clone();
    }

    #[cfg(not(target_arch = "wasm32"))]
    {
        let mut font_ctx = init_system_font_context();
        if let Some(dir) = font_dir {
            register_font_directory(&mut font_ctx, dir);
        }
        font_ctx
    }

    #[cfg(target_arch = "wasm32")]
    {
        init_system_font_context()
    }
}

fn init_system_font_context() -> FontContext {
    let use_system_fonts = cfg!(all(feature = "system-fonts", not(target_arch = "wasm32")));
    #[allow(unused_mut)]
    let mut font_ctx = FontContext {
        collection: Collection::new(CollectionOptions {
            shared: true,
            system_fonts: use_system_fonts,
        }),
        source_cache: SourceCache::new(SourceCacheOptions { shared: true }),
    };

    #[cfg(all(feature = "system-fonts", not(target_arch = "wasm32")))]
    {
        if font_ctx.collection.family_names().next().is_none() {
            for candidate in FALLBACK_CJK_FONT_PATHS {
                let path = Path::new(candidate);
                if path.is_file() {
                    register_font_file(&mut font_ctx, path);
                }
            }
        }

        // Ensure `monospace` (`<pre>`/`<code>`) falls back to a CJK font so Chinese
        // comments and JSON strings never render as tofu (`□□□`).
        let cjk_candidates = [
            "PingFang SC",
            "Hiragino Sans GB",
            "STHeiti",
            "Noto Sans CJK SC",
            "Noto Sans SC",
            "Microsoft YaHei",
            "WenQuanYi Zen Hei",
        ];
        let mut mono_cjk_ids = Vec::new();
        for name in cjk_candidates {
            if let Some(id) = font_ctx.collection.family_id(name) {
                mono_cjk_ids.push(id);
            }
        }
        if !mono_cjk_ids.is_empty() {
            font_ctx
                .collection
                .append_generic_families(GenericFamily::Monospace, mono_cjk_ids.into_iter());
        }
    }

    font_ctx
}

#[cfg(not(target_arch = "wasm32"))]
fn register_font_directory(font_ctx: &mut FontContext, dir: &Path) {
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(err) => {
            warn!(path = %dir.display(), error = %err, "failed to read custom font directory");
            return;
        }
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            register_font_directory(font_ctx, &path);
            continue;
        }
        let is_font = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|ext| {
                matches!(
                    ext.to_ascii_lowercase().as_str(),
                    "ttf" | "otf" | "ttc" | "otc"
                )
            })
            .unwrap_or(false);
        if is_font {
            register_font_file(font_ctx, &path);
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn register_font_file(font_ctx: &mut FontContext, path: &Path) {
    match std::fs::read(path) {
        Ok(bytes) => {
            let blob = Blob::new(Arc::new(bytes));
            let registered = font_ctx.collection.register_fonts(blob, None);
            tracing::debug!(
                path = %path.display(),
                families = registered.len(),
                "registered font file"
            );
        }
        Err(err) => {
            warn!(path = %path.display(), error = %err, "failed to read font file");
        }
    }
}

/// Caches `krilla::text::Font` instances by `(blob_id, ttc_index)` so multi-page documents
/// reuse font objects cleanly and Krilla subsets each font once at document finalization.
#[derive(Default)]
pub struct KrillaFontCache {
    entries: HashMap<(u64, u32), Option<Font>>,
}

impl KrillaFontCache {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get_or_load(&mut self, handle: &FontHandle) -> Option<Font> {
        let key = (handle.blob_id, handle.index);
        if let Some(cached) = self.entries.get(&key) {
            return cached.clone();
        }

        let font = Font::new(Data::from(Arc::clone(&handle.data)), handle.index);
        if font.is_none() {
            warn!(
                blob_id = handle.blob_id,
                index = handle.index,
                "krilla rejected font data"
            );
        }
        self.entries.insert(key, font.clone());
        font
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::layout::layout_html_with_fonts;
    use crate::engine::{DisplayItem, RenderOptions};

    #[test]
    fn custom_fonts_populate_generic_families_without_system_fonts() {
        let candidate = FALLBACK_CJK_FONT_PATHS
            .iter()
            .map(Path::new)
            .find(|p| p.is_file());
        let Some(font_path) = candidate else {
            return;
        };
        let bytes = std::fs::read(font_path).expect("should read test font");

        // Simulate wasm32 (`system_fonts: false`) with only in-memory custom font bytes.
        let mut font_ctx = FontContext {
            collection: Collection::new(CollectionOptions {
                shared: true,
                system_fonts: false,
            }),
            source_cache: SourceCache::new(SourceCacheOptions { shared: true }),
        };
        let families = font_ctx
            .collection
            .register_fonts(Blob::new(Arc::new(bytes)), None);
        let ids: Vec<FamilyId> = families.into_iter().map(|(id, _)| id).collect();
        assert!(!ids.is_empty());
        for generic in [
            GenericFamily::SansSerif,
            GenericFamily::Serif,
            GenericFamily::Monospace,
            GenericFamily::SystemUi,
        ] {
            font_ctx
                .collection
                .append_generic_families(generic, ids.iter().copied());
        }

        let mut state = SharedFontState {
            font_ctx,
            blob_cache: HashMap::new(),
            use_global_blob_cache: false,
            first_custom_font: None,
        };
        let html = r#"<!DOCTYPE html><html><body style="font-family: 'NonExistent', sans-serif;">
            <h1>中文与 English 渲染测试</h1>
        </body></html>"#;
        let dl = layout_html_with_fonts(html, &RenderOptions::default(), &mut state)
            .expect("layout should succeed");
        let glyph_runs = dl
            .items
            .iter()
            .filter(|i| matches!(i, DisplayItem::GlyphRun { glyphs, .. } if !glyphs.is_empty()))
            .count();
        assert!(
            glyph_runs > 0,
            "expected non-empty GlyphRun with generic fallback font"
        );
    }

    #[test]
    fn global_font_blob_cache_deduplicates_distinct_blob_ids_with_same_bytes() {
        let payload = vec![0x42_u8; 4096];
        let b1 = Blob::new(Arc::new(payload.clone()));
        let b2 = Blob::new(Arc::new(payload));
        assert_ne!(b1.id(), b2.id());

        let mut s1 = SharedFontState {
            font_ctx: init_system_font_context(),
            blob_cache: HashMap::new(),
            use_global_blob_cache: true,
            first_custom_font: None,
        };
        let mut s2 = SharedFontState {
            font_ctx: init_system_font_context(),
            blob_cache: HashMap::new(),
            use_global_blob_cache: true,
            first_custom_font: None,
        };

        let a1 = s1.blob_bytes(&b1);
        let a2 = s2.blob_bytes(&b2);
        assert!(
            Arc::ptr_eq(&a1, &a2),
            "expected identical Arc allocation across distinct Blob IDs with matching font bytes"
        );
    }
}
