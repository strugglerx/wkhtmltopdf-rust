use serde::{Deserialize, Serialize};

/// Standard PDF/image page sizes, thermal receipt presets, shipping labels, and custom dimensions.
#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum PageSize {
    #[default]
    #[serde(alias = "a4")]
    A4,
    #[serde(alias = "letter", alias = "Letter")]
    Letter,
    #[serde(alias = "legal", alias = "Legal")]
    Legal,
    #[serde(alias = "a3")]
    A3,
    #[serde(alias = "a5")]
    A5,
    /// 58mm POS thermal receipt roll (`58.0 × 210.0 mm`).
    #[serde(alias = "58mm", alias = "58MM", alias = "receipt58")]
    Receipt58,
    /// 80mm POS thermal receipt roll (`80.0 × 297.0 mm`).
    #[serde(alias = "80mm", alias = "80MM", alias = "receipt80")]
    Receipt80,
    /// Standard thermal shipping label (`100.0 × 180.0 mm`).
    #[serde(alias = "100x180", alias = "100X180", alias = "label100x180")]
    Label100x180,
    /// Explicit custom page dimensions in millimeters.
    Custom { width_mm: f32, height_mm: f32 },
}

impl PageSize {
    /// Returns portrait `(width_mm, height_mm)` for this page size.
    pub fn dimensions_mm(self) -> (f32, f32) {
        match self {
            PageSize::A4 => (210.0, 297.0),
            PageSize::Letter => (215.9, 279.4),
            PageSize::Legal => (215.9, 355.6),
            PageSize::A3 => (297.0, 420.0),
            PageSize::A5 => (148.0, 210.0),
            PageSize::Receipt58 => (58.0, 210.0),
            PageSize::Receipt80 => (80.0, 297.0),
            PageSize::Label100x180 => (100.0, 180.0),
            PageSize::Custom {
                width_mm,
                height_mm,
            } => (width_mm.max(1.0), height_mm.max(1.0)),
        }
    }

    /// Resolves optional explicit width/height overrides (in millimeters) against this preset.
    /// Returns `self` unchanged when neither override is provided.
    pub fn resolve_custom(self, width_mm: Option<f32>, height_mm: Option<f32>) -> PageSize {
        if width_mm.is_none() && height_mm.is_none() {
            return self;
        }
        let (base_w, base_h) = self.dimensions_mm();
        let w = width_mm
            .filter(|v| v.is_finite() && *v > 0.0)
            .unwrap_or(base_w)
            .max(1.0);
        let h = height_mm
            .filter(|v| v.is_finite() && *v > 0.0)
            .unwrap_or(base_h)
            .max(1.0);
        PageSize::Custom {
            width_mm: w,
            height_mm: h,
        }
    }

    /// Returns portrait `(width_pt, height_pt)` in standard PDF points (1 pt = 1/72 inch).
    pub fn dimensions_pt(self) -> (f32, f32) {
        match self {
            PageSize::A4 => (595.28, 841.89),
            PageSize::Letter => (612.0, 792.0),
            PageSize::Legal => (612.0, 1008.0),
            PageSize::A3 => (841.89, 1190.55),
            PageSize::A5 => (419.53, 595.28),
            PageSize::Receipt58 => (mm_to_pt(58.0), mm_to_pt(210.0)),
            PageSize::Receipt80 => (mm_to_pt(80.0), mm_to_pt(297.0)),
            PageSize::Label100x180 => (mm_to_pt(100.0), mm_to_pt(180.0)),
            PageSize::Custom {
                width_mm,
                height_mm,
            } => (mm_to_pt(width_mm.max(1.0)), mm_to_pt(height_mm.max(1.0))),
        }
    }

    /// Parses a CSS `@page { size: <name>; }` page size keyword.
    pub fn from_css_name(name: &str) -> Option<PageSize> {
        match name.trim().to_ascii_lowercase().as_str() {
            "a4" => Some(PageSize::A4),
            "a3" => Some(PageSize::A3),
            "a5" => Some(PageSize::A5),
            "letter" => Some(PageSize::Letter),
            "legal" => Some(PageSize::Legal),
            "58mm" | "receipt58" => Some(PageSize::Receipt58),
            "80mm" | "receipt80" => Some(PageSize::Receipt80),
            "100x180" | "label100x180" => Some(PageSize::Label100x180),
            _ => None,
        }
    }

    /// Returns `(width_pt, height_pt)` adjusted for the requested [`Orientation`].
    pub fn dimensions_pt_with(self, orientation: Orientation) -> (f32, f32) {
        let (w, h) = self.dimensions_pt();
        match orientation {
            Orientation::Portrait => (w, h),
            Orientation::Landscape => (h, w),
        }
    }
}

/// Page orientation (`portrait` or `landscape`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Orientation {
    #[default]
    #[serde(alias = "Portrait")]
    Portrait,
    #[serde(alias = "Landscape")]
    Landscape,
}

/// Built-in visual theme for automatically generated Table of Contents pages (`--toc-theme`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum TocTheme {
    /// Classic Microsoft Word / formal Chinese publication TOC (default).
    #[default]
    #[serde(alias = "Word")]
    Word,
    #[serde(alias = "Modern")]
    Modern,
    #[serde(alias = "Classic")]
    Classic,
    #[serde(alias = "Executive")]
    Executive,
    #[serde(alias = "Minimal")]
    Minimal,
}

impl TocTheme {
    pub fn as_str(self) -> &'static str {
        match self {
            TocTheme::Word => "word",
            TocTheme::Modern => "modern",
            TocTheme::Classic => "classic",
            TocTheme::Executive => "executive",
            TocTheme::Minimal => "minimal",
        }
    }
}

/// Optional PDF document metadata (`/Title`, `/Author`, `/Subject`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct PdfMetadata {
    pub title: Option<String>,
    pub author: Option<String>,
    pub subject: Option<String>,
}

impl PdfMetadata {
    pub fn is_empty(&self) -> bool {
        self.title.as_deref().is_none_or(|s| s.trim().is_empty())
            && self.author.as_deref().is_none_or(|s| s.trim().is_empty())
            && self.subject.as_deref().is_none_or(|s| s.trim().is_empty())
    }
}

/// Convert millimeters to PDF points (72 pt / 25.4 mm).
pub fn mm_to_pt(mm: f32) -> f32 {
    mm * (72.0 / 25.4)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn receipt_and_label_preset_dimensions_match_mm() {
        let (w58, h58) = PageSize::Receipt58.dimensions_pt();
        assert!((w58 - mm_to_pt(58.0)).abs() < 0.01);
        assert!((h58 - mm_to_pt(210.0)).abs() < 0.01);

        let (w80, h80) = PageSize::Receipt80.dimensions_pt();
        assert!((w80 - mm_to_pt(80.0)).abs() < 0.01);
        assert!((h80 - mm_to_pt(297.0)).abs() < 0.01);

        let (wl, hl) = PageSize::Label100x180.dimensions_pt();
        assert!((wl - mm_to_pt(100.0)).abs() < 0.01);
        assert!((hl - mm_to_pt(180.0)).abs() < 0.01);
    }

    #[test]
    fn resolve_custom_overrides_individual_or_both_dimensions() {
        assert_eq!(PageSize::A4.resolve_custom(None, None), PageSize::A4);

        let w_only = PageSize::A4.resolve_custom(Some(80.0), None);
        assert_eq!(
            w_only,
            PageSize::Custom {
                width_mm: 80.0,
                height_mm: 297.0
            }
        );

        let both = PageSize::Receipt80.resolve_custom(Some(100.0), Some(150.0));
        assert_eq!(
            both,
            PageSize::Custom {
                width_mm: 100.0,
                height_mm: 150.0
            }
        );
        let (w_pt, h_pt) = both.dimensions_pt();
        assert!((w_pt - mm_to_pt(100.0)).abs() < 0.01);
        assert!((h_pt - mm_to_pt(150.0)).abs() < 0.01);
    }
}
