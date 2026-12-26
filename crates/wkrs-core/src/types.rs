use serde::{Deserialize, Serialize};

/// Standard PDF page sizes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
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
}

impl PageSize {
    /// Returns portrait `(width_pt, height_pt)` in standard PDF points (1 pt = 1/72 inch).
    pub fn dimensions_pt(self) -> (f32, f32) {
        match self {
            PageSize::A4 => (595.28, 841.89),
            PageSize::Letter => (612.0, 792.0),
            PageSize::Legal => (612.0, 1008.0),
            PageSize::A3 => (841.89, 1190.55),
            PageSize::A5 => (419.53, 595.28),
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

/// Convert millimeters to PDF points (72 pt / 25.4 mm).
pub fn mm_to_pt(mm: f32) -> f32 {
    mm * (72.0 / 25.4)
}
