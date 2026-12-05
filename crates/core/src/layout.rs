//! Cell layouts: a grid with weighted rows/columns, where each cell can span
//! several rows or columns (like Windows 11 Snap Layouts).

use crate::geometry::RectMm;
use crate::i18n::tr;
use serde::{Deserialize, Serialize};

/// One cell in the grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CellSpec {
    pub row: u8,
    pub col: u8,
    pub row_span: u8,
    pub col_span: u8,
}

impl CellSpec {
    pub const fn at(row: u8, col: u8) -> Self {
        Self { row, col, row_span: 1, col_span: 1 }
    }

    pub const fn span(row: u8, col: u8, row_span: u8, col_span: u8) -> Self {
        Self { row, col, row_span, col_span }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GridLayout {
    /// Name in the language it was created in; show [`GridLayout::label`] instead.
    pub name: String,
    pub row_weights: Vec<f32>,
    pub col_weights: Vec<f32>,
    /// Cells in reading order (left to right, top to bottom).
    pub cells: Vec<CellSpec>,
}

impl GridLayout {
    /// Uniform `rows` x `cols` grid.
    pub fn uniform(rows: u8, cols: u8) -> Self {
        let rows = rows.clamp(1, 12);
        let cols = cols.clamp(1, 12);
        let mut cells = Vec::with_capacity(rows as usize * cols as usize);
        for r in 0..rows {
            for c in 0..cols {
                cells.push(CellSpec::at(r, c));
            }
        }
        Self {
            name: uniform_label(rows as usize, cols as usize),
            row_weights: vec![1.0; rows as usize],
            col_weights: vec![1.0; cols as usize],
            cells,
        }
    }

    /// Name shown in the UI, in the current language. Built from the grid's shape,
    /// so a layout saved under one language reads correctly in the other; falls
    /// back to the stored `name` for shapes that are not known.
    pub fn label(&self) -> String {
        let same = |o: &GridLayout| o.cells == self.cells && o.row_weights == self.row_weights && o.col_weights == self.col_weights;
        if same(&GridLayout::uniform(self.rows() as u8, self.cols() as u8)) {
            return uniform_label(self.rows(), self.cols());
        }
        for preset in LayoutPreset::ALL {
            if same(&preset.layout()) {
                return preset.layout().name;
            }
        }
        self.name.clone()
    }

    pub fn rows(&self) -> usize {
        self.row_weights.len()
    }

    pub fn cols(&self) -> usize {
        self.col_weights.len()
    }

    pub fn cell_count(&self) -> usize {
        self.cells.len()
    }

    /// Rectangle (mm) of each cell inside `area`, `gap` mm apart.
    pub fn cell_rects(&self, area: RectMm, gap: f32) -> Vec<RectMm> {
        let gap = gap.max(0.0);
        let xs = tracks(area.x, area.w, gap, &self.col_weights);
        let ys = tracks(area.y, area.h, gap, &self.row_weights);
        self.cells
            .iter()
            .map(|c| {
                let c0 = (c.col as usize).min(xs.len() - 1);
                let c1 = (c.col as usize + c.col_span.max(1) as usize - 1).min(xs.len() - 1);
                let r0 = (c.row as usize).min(ys.len() - 1);
                let r1 = (c.row as usize + c.row_span.max(1) as usize - 1).min(ys.len() - 1);
                let (x0, _) = xs[c0];
                let (x1s, x1w) = xs[c1];
                let (y0, _) = ys[r0];
                let (y1s, y1h) = ys[r1];
                RectMm::new(x0, y0, x1s + x1w - x0, y1s + y1h - y0)
            })
            .collect()
    }

    /// Cells in normalized 0..1 coordinates (for drawing previews).
    pub fn normalized_rects(&self, gap_frac: f32) -> Vec<RectMm> {
        self.cell_rects(RectMm::new(0.0, 0.0, 1.0, 1.0), gap_frac)
    }
}

/// Name of a uniform `rows` x `cols` grid in the current language.
fn uniform_label(rows: usize, cols: usize) -> String {
    let n = rows * cols;
    match (rows, cols) {
        (1, 1) => tr("1 ô", "1 cell").to_string(),
        (1, c) => crate::trf!("{c} cột", "{c} columns"),
        (r, 1) => crate::trf!("{r} hàng", "{r} rows"),
        _ => crate::trf!("{n} ô ({rows} × {cols})", "{n} cells ({rows} × {cols})"),
    }
}

/// Split `[start, start + len]` into weighted tracks separated by `gap`.
/// Returns (start, length) of each track.
fn tracks(start: f32, len: f32, gap: f32, weights: &[f32]) -> Vec<(f32, f32)> {
    let n = weights.len().max(1);
    let total_w: f32 = weights.iter().map(|w| w.max(0.0)).sum::<f32>().max(f32::EPSILON);
    let usable = (len - gap * (n as f32 - 1.0)).max(0.0);
    let mut out = Vec::with_capacity(n);
    let mut pos = start;
    for w in weights {
        let size = usable * w.max(0.0) / total_w;
        out.push((pos, size));
        pos += size + gap;
    }
    if out.is_empty() {
        out.push((start, len));
    }
    out
}

/// Built-in layouts in the layout panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LayoutPreset {
    Single,
    TwoCols,
    TwoRows,
    OnePlusTwo,
    TwoPlusOne,
    SplitTwoOne,
    Grid2x2,
    Grid2x3,
    Grid3x2,
    ThreeCols,
    ThreeRows,
    Grid3x3,
}

impl LayoutPreset {
    pub const ALL: [LayoutPreset; 12] = [
        LayoutPreset::Single,
        LayoutPreset::TwoCols,
        LayoutPreset::TwoRows,
        LayoutPreset::OnePlusTwo,
        LayoutPreset::TwoPlusOne,
        LayoutPreset::SplitTwoOne,
        LayoutPreset::Grid2x2,
        LayoutPreset::Grid2x3,
        LayoutPreset::Grid3x2,
        LayoutPreset::ThreeCols,
        LayoutPreset::ThreeRows,
        LayoutPreset::Grid3x3,
    ];

    pub fn layout(self) -> GridLayout {
        let named = |mut g: GridLayout, name: &str| {
            g.name = name.to_string();
            g
        };
        match self {
            LayoutPreset::Single => GridLayout::uniform(1, 1),
            LayoutPreset::TwoCols => named(GridLayout::uniform(1, 2), tr("2 cột", "2 columns")),
            LayoutPreset::TwoRows => named(GridLayout::uniform(2, 1), tr("2 hàng", "2 rows")),
            LayoutPreset::OnePlusTwo => GridLayout {
                name: "1 + 2".into(),
                row_weights: vec![1.0, 1.0],
                col_weights: vec![1.0, 1.0],
                cells: vec![CellSpec::span(0, 0, 2, 1), CellSpec::at(0, 1), CellSpec::at(1, 1)],
            },
            LayoutPreset::TwoPlusOne => GridLayout {
                name: "2 + 1".into(),
                row_weights: vec![1.0, 1.0],
                col_weights: vec![1.0, 1.0],
                cells: vec![CellSpec::at(0, 0), CellSpec::span(0, 1, 2, 1), CellSpec::at(1, 0)],
            },
            LayoutPreset::SplitTwoOne => GridLayout {
                name: tr("Lệch 2 : 1", "Split 2 : 1").into(),
                row_weights: vec![1.0],
                col_weights: vec![2.0, 1.0],
                cells: vec![CellSpec::at(0, 0), CellSpec::at(0, 1)],
            },
            LayoutPreset::Grid2x2 => GridLayout::uniform(2, 2),
            LayoutPreset::Grid2x3 => GridLayout::uniform(2, 3),
            LayoutPreset::Grid3x2 => GridLayout::uniform(3, 2),
            LayoutPreset::ThreeCols => GridLayout::uniform(1, 3),
            LayoutPreset::ThreeRows => GridLayout::uniform(3, 1),
            LayoutPreset::Grid3x3 => GridLayout::uniform(3, 3),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.01
    }

    #[test]
    fn two_a5_on_a4_portrait() {
        // A4 portrait, no margin, no gap: 2 rows = two 210 x 148.5 mm cells.
        let rects = LayoutPreset::TwoRows
            .layout()
            .cell_rects(RectMm::new(0.0, 0.0, 210.0, 297.0), 0.0);
        assert_eq!(rects.len(), 2);
        assert!(approx(rects[0].w, 210.0) && approx(rects[0].h, 148.5));
        assert!(approx(rects[1].y, 148.5));
    }

    #[test]
    fn gap_is_between_cells_only() {
        let rects = GridLayout::uniform(1, 2).cell_rects(RectMm::new(10.0, 10.0, 100.0, 50.0), 4.0);
        assert!(approx(rects[0].x, 10.0) && approx(rects[0].w, 48.0));
        assert!(approx(rects[1].x, 62.0) && approx(rects[1].right(), 110.0));
    }

    #[test]
    fn spans_cover_gap() {
        let rects = LayoutPreset::OnePlusTwo
            .layout()
            .cell_rects(RectMm::new(0.0, 0.0, 100.0, 100.0), 2.0);
        assert!(approx(rects[0].h, 100.0));
        assert!(approx(rects[1].h, 49.0) && approx(rects[2].y, 51.0));
    }

    #[test]
    fn weights() {
        let rects = LayoutPreset::SplitTwoOne
            .layout()
            .cell_rects(RectMm::new(0.0, 0.0, 300.0, 100.0), 0.0);
        assert!(approx(rects[0].w, 200.0) && approx(rects[1].w, 100.0));
    }

    #[test]
    fn label_follows_language() {
        let mut saved = LayoutPreset::TwoRows.layout();
        saved.name = "2 hàng".into();
        crate::i18n::set_lang(crate::i18n::Lang::En);
        assert_eq!(saved.label(), "2 rows");
        assert_eq!(LayoutPreset::SplitTwoOne.layout().label(), "Split 2 : 1");
        assert_eq!(GridLayout::uniform(3, 2).label(), "6 cells (3 × 2)");
    }
}
