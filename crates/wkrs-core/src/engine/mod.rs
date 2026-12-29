pub mod chrome;
pub mod css_page;
pub mod fonts;
pub mod gradient;
pub mod images;
pub mod layout;
pub mod overlay;
pub mod paginate;
pub mod pdf;
#[cfg(feature = "raster")]
pub mod raster;
pub mod svg;

use std::collections::HashMap;
use std::ops::Range;
use std::path::PathBuf;
use std::sync::Arc;

use anyhow::Result;

pub use crate::engine::images::{ImageFit, ImageFormat};
pub use crate::engine::overlay::{PagingSealConfig, StampConfig, StampPageSpec, WatermarkConfig};
use crate::pipeline::toc::HeadingEntry;
pub use crate::types::{Orientation, PageSize, PdfMetadata, mm_to_pt};

/// Page margins in PDF points (1 pt = 1/72 inch).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Margins {
    pub top_pt: f32,
    pub right_pt: f32,
    pub bottom_pt: f32,
    pub left_pt: f32,
}

impl Margins {
    pub fn from_mm(top: f32, right: f32, bottom: f32, left: f32) -> Self {
        Self {
            top_pt: mm_to_pt(top).max(0.0),
            right_pt: mm_to_pt(right).max(0.0),
            bottom_pt: mm_to_pt(bottom).max(0.0),
            left_pt: mm_to_pt(left).max(0.0),
        }
    }

    pub fn zero() -> Self {
        Self {
            top_pt: 0.0,
            right_pt: 0.0,
            bottom_pt: 0.0,
            left_pt: 0.0,
        }
    }
}

impl Default for Margins {
    fn default() -> Self {
        Self::from_mm(15.0, 15.0, 15.0, 15.0)
    }
}

/// Page geometry and rendering configuration shared between CLI, HTTP server, and WASM modes.
#[derive(Debug, Clone)]
pub struct RenderOptions {
    pub page_size: PageSize,
    pub orientation: Orientation,
    pub margins: Margins,
    pub font_dir: Option<PathBuf>,
    /// Base directory for resolving relative `<img src="...">` paths (native only).
    pub base_dir: Option<PathBuf>,
    /// Additional in-memory font files (`.ttf`/`.otf`/`.ttc`) registered directly into Parley
    /// (primary font loading path for WebAssembly / browser workers).
    pub custom_fonts: Vec<Vec<u8>>,
    /// Pre-fetched remote images keyed by HTML-decoded `<img src="...">` attribute value
    /// (populated by `wkrs-cli`'s native HTTP fetcher; keeps `wkrs-core` WASM-portable).
    /// Values are `Arc`-wrapped for zero-copy sharing across headers, footers, and pages.
    pub preloaded_images: Arc<HashMap<String, Arc<Vec<u8>>>>,
    /// Optional explicit page height override in PDF points (used for continuous `--long-image` mode).
    pub custom_page_height_pt: Option<f32>,
    /// Optional PDF metadata (`/Title`, `/Author`, `/Subject`).
    pub metadata: PdfMetadata,
}

impl Default for RenderOptions {
    fn default() -> Self {
        Self {
            page_size: PageSize::A4,
            orientation: Orientation::Portrait,
            margins: Margins::default(),
            font_dir: None,
            base_dir: None,
            custom_fonts: Vec::new(),
            preloaded_images: Arc::new(HashMap::new()),
            custom_page_height_pt: None,
            metadata: PdfMetadata::default(),
        }
    }
}

impl RenderOptions {
    pub fn page_dimensions_pt(&self) -> (f32, f32) {
        let (w, h) = self.page_size.dimensions_pt_with(self.orientation);
        (w, self.custom_page_height_pt.unwrap_or(h))
    }

    pub fn content_width_pt(&self) -> f32 {
        let (w, _) = self.page_dimensions_pt();
        (w - self.margins.left_pt - self.margins.right_pt).max(72.0)
    }

    pub fn content_height_pt(&self) -> f32 {
        let (_, h) = self.page_dimensions_pt();
        (h - self.margins.top_pt - self.margins.bottom_pt).max(72.0)
    }

    pub fn with_margins(&self, margins: Margins) -> Self {
        let mut cloned = self.clone();
        cloned.margins = margins;
        cloned
    }
}

/// Device-independent sRGB color with opacity.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: f32,
}

impl Rgba {
    pub const BLACK: Self = Self {
        r: 0,
        g: 0,
        b: 0,
        a: 1.0,
    };

    pub fn is_visible(self) -> bool {
        self.a > 0.001
    }
}

/// Backend-agnostic handle to a font face (supports `.ttf`, `.otf`, and `.ttc` collections).
#[derive(Debug, Clone)]
pub struct FontHandle {
    pub blob_id: u64,
    pub data: Arc<Vec<u8>>,
    pub index: u32,
}

/// A single positioned glyph in PDF points with its UTF-8 byte span for ToUnicode CMap extraction.
#[derive(Debug, Clone)]
pub struct ShapedGlyph {
    pub id: u32,
    pub x_advance: f32,
    pub x_offset: f32,
    pub y_offset: f32,
    pub text_range: Range<usize>,
}

/// Border line style used by `DisplayItem::Border`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum BorderStyle {
    #[default]
    Solid,
    Dotted,
    Dashed,
}

/// A color stop in a CSS `linear-gradient(...)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GradientStop {
    /// Normalized position in `[0.0, 1.0]`.
    pub offset: f32,
    pub color: Rgba,
}

/// Vector text decoration metadata captured from CSS `text-decoration-line` / `text-decoration-color`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextDecoration {
    pub underline: bool,
    pub line_through: bool,
    pub color: Rgba,
}

/// Target destination for a clickable PDF link annotation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkTarget {
    /// External URI (`http://`, `https://`, `mailto:`).
    Uri(String),
    /// Internal body page jump (1-based body page number, local Y offset in PDF points).
    InternalPage { page_1based: usize, y_pt: i32 },
}

/// Vector paint primitive in the engine's intermediate representation (IR),
/// decoupling HTML/CSS layout (`layout.rs`) from PDF serialization (`pdf.rs`).
#[derive(Debug, Clone)]
pub enum DisplayItem {
    BoxShadow {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        /// `[top_left, top_right, bottom_right, bottom_left]` corner radii in PDF points.
        radii: [f32; 4],
        offset_x: f32,
        offset_y: f32,
        blur: f32,
        spread: f32,
        color: Rgba,
    },
    FillRect {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        /// `[top_left, top_right, bottom_right, bottom_left]` corner radii in PDF points.
        radii: [f32; 4],
        color: Rgba,
    },
    LinearGradientRect {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        /// `[top_left, top_right, bottom_right, bottom_left]` corner radii in PDF points.
        radii: [f32; 4],
        /// CSS angle in degrees (`0` = to top, `90` = to right, `180` = to bottom, `270` = to left).
        angle_deg: f32,
        stops: Vec<GradientStop>,
    },
    Border {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        /// `[top, right, bottom, left]` widths in PDF points.
        widths: [f32; 4],
        /// `[top, right, bottom, left]` border line styles (`solid`, `dotted`, `dashed`).
        styles: [BorderStyle; 4],
        /// `[top_left, top_right, bottom_right, bottom_left]` corner radii in PDF points.
        radii: [f32; 4],
        /// `[top, right, bottom, left]` colors.
        colors: [Rgba; 4],
    },
    GlyphRun {
        x: f32,
        y_baseline: f32,
        line_top: f32,
        line_bottom: f32,
        font: FontHandle,
        font_size: f32,
        color: Rgba,
        text: Arc<str>,
        glyphs: Vec<ShapedGlyph>,
        decoration: Option<TextDecoration>,
    },
    Image {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        /// `[top_left, top_right, bottom_right, bottom_left]` corner radii in PDF points.
        radii: [f32; 4],
        data: Arc<Vec<u8>>,
        format: ImageFormat,
        intrinsic_size: (u32, u32),
        object_fit: ImageFit,
    },
    Svg {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        /// `[top_left, top_right, bottom_right, bottom_left]` corner radii in PDF points.
        radii: [f32; 4],
        tree: Arc<usvg::Tree>,
        intrinsic_size: (u32, u32),
        object_fit: ImageFit,
    },
    PushClip {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        /// `[top_left, top_right, bottom_right, bottom_left]` corner radii in PDF points.
        radii: [f32; 4],
    },
    PopClip,
    LinkAnnotation {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        target: LinkTarget,
    },
}

/// Unpaginated heading anchor captured during DOM traversal (for TOC & PDF outlines).
#[derive(Debug, Clone)]
pub struct HeadingAnchor {
    pub level: u8,
    pub title: String,
    pub y_pt: f32,
}

/// Captured `<thead>` (table header row) primitives to repeat on continuation pages
/// whenever a multi-page table splits across page breaks.
#[derive(Debug, Clone)]
pub struct RepeatingHeader {
    pub table_top: f32,
    pub table_bottom: f32,
    pub header_top: f32,
    pub header_bottom: f32,
    pub items: Vec<DisplayItem>,
}

impl RepeatingHeader {
    pub fn height(&self) -> f32 {
        (self.header_bottom - self.header_top).max(0.0)
    }
}

/// Unpaginated vector display list produced by `layout.rs`.
#[derive(Debug)]
pub struct DisplayList {
    pub items: Vec<DisplayItem>,
    pub total_height_pt: f32,
    pub title: Option<String>,
    pub headings: Vec<HeadingAnchor>,
    /// Vertical `[top_y, bottom_y]` ranges of atomic blocks (e.g. `<tr>`, `<thead>`, `<td>`,
    /// `<th>`, headings, `break-inside: avoid`) kept intact across page breaks.
    pub keep_together: Vec<(f32, f32)>,
    /// Forced vertical page break positions (`break-before: page` / `page-break-before: always`).
    pub page_breaks: Vec<f32>,
    /// Table header bands to repeat automatically at the top of table continuation pages.
    pub repeating_headers: Vec<RepeatingHeader>,
}

/// A vertical slice of the display list corresponding to one physical PDF page.
#[derive(Debug, Clone)]
pub struct PageSlice {
    pub start_y: f32,
    pub end_y: f32,
    /// Optional repeated `<thead>` painted above this slice when continuing a split table.
    pub repeated_header: Option<RepeatingHeader>,
}

/// Paginated display list ready for `pdf.rs` vector rendering.
#[derive(Debug)]
pub struct PaginatedDocument {
    pub items: Arc<Vec<DisplayItem>>,
    pub pages: Vec<PageSlice>,
    pub title: Option<String>,
    pub headings: Vec<HeadingEntry>,
}

/// A laid-out running header or footer band positioned inside the page margin area.
#[derive(Debug, Clone)]
pub struct ChromeBand {
    pub items: Vec<DisplayItem>,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// Optional enterprise overlays (watermark, official stamp, cross-page paging seal)
/// painted across rendered PDF pages.
#[derive(Default)]
pub struct DocumentOverlays {
    pub watermark: Option<WatermarkConfig>,
    pub watermark_font: Option<krilla::text::Font>,
    pub stamp: Option<StampConfig>,
    pub paging_seal: Option<PagingSealConfig>,
}

/// A single fully composed PDF page ready for vector rendering into a shared `krilla::Document`.
#[derive(Debug, Clone)]
pub struct ComposedPage {
    pub items: Arc<Vec<DisplayItem>>,
    pub slice: PageSlice,
    pub options: RenderOptions,
    pub header: Option<ChromeBand>,
    pub footer: Option<ChromeBand>,
    /// Whether enterprise overlays (watermark/stamp/paging-seal) apply to this page
    /// (`false` for full-bleed front/back covers).
    pub allow_overlays: bool,
}

/// End-to-end single-HTML -> Vector PDF bytes rendering façade.
pub fn render_html_to_pdf(html: &str, options: &RenderOptions) -> Result<Vec<u8>> {
    let display_list = layout::layout_html(html, options)?;
    let paginated = paginate::paginate_display_list(display_list, options.content_height_pt());
    pdf::render_to_pdf(&paginated, options)
}
