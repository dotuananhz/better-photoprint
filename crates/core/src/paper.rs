//! Paper sizes, orientation and page setup.

use crate::geometry::RectMm;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum PaperSize {
    A3,
    #[default]
    A4,
    A5,
    A6,
    Letter,
    /// 10 x 15 cm photo paper (4 x 6 inch).
    Photo10x15,
    /// 13 x 18 cm photo paper (5 x 7 inch).
    Photo13x18,
}

impl PaperSize {
    pub const ALL: [PaperSize; 7] = [
        PaperSize::A4,
        PaperSize::A5,
        PaperSize::A3,
        PaperSize::A6,
        PaperSize::Letter,
        PaperSize::Photo10x15,
        PaperSize::Photo13x18,
    ];

    /// Portrait size (width, height) in mm.
    pub fn size_mm(self) -> (f32, f32) {
        match self {
            PaperSize::A3 => (297.0, 420.0),
            PaperSize::A4 => (210.0, 297.0),
            PaperSize::A5 => (148.0, 210.0),
            PaperSize::A6 => (105.0, 148.0),
            PaperSize::Letter => (215.9, 279.4),
            PaperSize::Photo10x15 => (101.6, 152.4),
            PaperSize::Photo13x18 => (127.0, 177.8),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            PaperSize::A3 => "A3",
            PaperSize::A4 => "A4",
            PaperSize::A5 => "A5",
            PaperSize::A6 => "A6",
            PaperSize::Letter => "Letter",
            PaperSize::Photo10x15 => "10 × 15 cm",
            PaperSize::Photo13x18 => "13 × 18 cm",
        }
    }

    /// Full label for menus, e.g. "A4 · 210 × 297 mm".
    pub fn label(self) -> String {
        let (w, h) = self.size_mm();
        format!("{} · {} × {} mm", self.name(), fmt_mm(w), fmt_mm(h))
    }

    /// Windows `DMPAPER_*` code, if there is a standard one.
    pub fn dm_paper(self) -> Option<i16> {
        match self {
            PaperSize::Letter => Some(1),
            PaperSize::A3 => Some(8),
            PaperSize::A4 => Some(9),
            PaperSize::A5 => Some(11),
            PaperSize::A6 => Some(70),
            PaperSize::Photo10x15 | PaperSize::Photo13x18 => None,
        }
    }
}

/// Compact mm display: 210 instead of 210.0, 215.9 stays as is.
pub fn fmt_mm(v: f32) -> String {
    if (v - v.round()).abs() < 0.05 {
        format!("{}", v.round() as i32)
    } else {
        format!("{v:.1}")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Orientation {
    #[default]
    Portrait,
    Landscape,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PageSetup {
    pub paper: PaperSize,
    pub orientation: Orientation,
    /// Margin around the photo area, mm.
    pub margin_mm: f32,
    /// Spacing between cells, mm.
    pub gap_mm: f32,
}

impl Default for PageSetup {
    fn default() -> Self {
        Self {
            paper: PaperSize::A4,
            orientation: Orientation::Portrait,
            margin_mm: 3.0,
            gap_mm: 3.0,
        }
    }
}

impl PageSetup {
    /// Page size in the chosen orientation (width, height), mm.
    pub fn page_size_mm(&self) -> (f32, f32) {
        let (w, h) = self.paper.size_mm();
        match self.orientation {
            Orientation::Portrait => (w, h),
            Orientation::Landscape => (h, w),
        }
    }

    pub fn page_rect(&self) -> RectMm {
        let (w, h) = self.page_size_mm();
        RectMm::new(0.0, 0.0, w, h)
    }

    /// Photo area: the page minus the margins.
    pub fn content_rect(&self) -> RectMm {
        self.page_rect().shrink(self.margin_mm.max(0.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn landscape_swaps_sides() {
        let s = PageSetup {
            orientation: Orientation::Landscape,
            ..Default::default()
        };
        assert_eq!(s.page_size_mm(), (297.0, 210.0));
    }

    #[test]
    fn labels() {
        assert_eq!(PaperSize::A4.label(), "A4 · 210 × 297 mm");
        assert_eq!(PaperSize::Letter.label(), "Letter · 215.9 × 279.4 mm");
    }
}
