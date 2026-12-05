//! Placing a photo in a cell: rotation, Fit / Fill / Stretch, pan and zoom.

use crate::geometry::{RectMm, UvRect};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum FitMode {
    /// Fit inside the cell, keeping the aspect ratio; may leave blank space.
    Fit,
    /// Fill the cell, keeping the aspect ratio; the excess is cropped.
    #[default]
    Fill,
    /// Stretch to fill the cell, ignoring the aspect ratio.
    Stretch,
}

impl FitMode {
    pub const ALL: [FitMode; 3] = [FitMode::Fit, FitMode::Fill, FitMode::Stretch];

    pub fn label(self) -> &'static str {
        match self {
            FitMode::Fit => "Fit",
            FitMode::Fill => "Fill",
            FitMode::Stretch => crate::i18n::tr("Kéo giãn", "Stretch"),
        }
    }
}

/// Number of 90° clockwise rotations (0..=3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Rotation(pub u8);

impl Rotation {
    pub fn quarter_turns(self) -> u8 {
        self.0 % 4
    }

    pub fn cw(self) -> Self {
        Rotation((self.0 + 1) % 4)
    }

    pub fn ccw(self) -> Self {
        Rotation((self.0 + 3) % 4)
    }

    /// 90° or 270° rotations swap width and height.
    pub fn swaps_sides(self) -> bool {
        self.quarter_turns() % 2 == 1
    }

    /// Photo size after rotation.
    pub fn rotated_size(self, w: u32, h: u32) -> (u32, u32) {
        if self.swaps_sides() {
            (h, w)
        } else {
            (w, h)
        }
    }

    /// Map a point (u, v) of the rotated photo back to normalized coordinates of the original.
    pub fn to_source_uv(self, u: f32, v: f32) -> (f32, f32) {
        match self.quarter_turns() {
            0 => (u, v),
            1 => (v, 1.0 - u),
            2 => (1.0 - u, 1.0 - v),
            _ => (1.0 - v, u),
        }
    }
}

/// Placement result: draw region `src` of the (rotated) photo into `dst` on the page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    /// Position on the page, mm.
    pub dst: RectMm,
    /// Region of the rotated photo, 0..1 coordinates.
    pub src: UvRect,
}

/// Place an `img_w` x `img_h` photo (pixels, already EXIF-rotated) into `cell`.
///
/// `pan`, from -1 to 1 on each axis, picks which part shows when cropped
/// (0 = center). `zoom` >= 1 zooms in further in Fill mode.
pub fn place(
    cell: RectMm,
    img_w: u32,
    img_h: u32,
    rotation: Rotation,
    mode: FitMode,
    pan: [f32; 2],
    zoom: f32,
) -> Placement {
    let (iw, ih) = rotation.rotated_size(img_w.max(1), img_h.max(1));
    let (iw, ih) = (iw as f32, ih as f32);
    match mode {
        FitMode::Stretch => Placement { dst: cell, src: UvRect::FULL },
        FitMode::Fit => {
            let s = (cell.w / iw).min(cell.h / ih);
            let (w, h) = (iw * s, ih * s);
            let dst = RectMm::new(cell.x + (cell.w - w) / 2.0, cell.y + (cell.h - h) / 2.0, w, h);
            Placement { dst, src: UvRect::FULL }
        }
        FitMode::Fill => {
            // zoom = 1: the photo just covers the cell. zoom > 1: zoom in; zoom < 1: zoom out,
            // and along any axis where the photo is smaller than the cell it is centered.
            let s = (cell.w / iw).max(cell.h / ih) * zoom.clamp(MIN_ZOOM, MAX_ZOOM);
            let (x, w, u0, u1) = fill_axis(cell.x, cell.w, iw * s, pan[0]);
            let (y, h, v0, v1) = fill_axis(cell.y, cell.h, ih * s, pan[1]);
            Placement { dst: RectMm::new(x, y, w, h), src: UvRect { u0, v0, u1, v1 } }
        }
    }
}

/// Zoom limits in Fill mode.
pub const MIN_ZOOM: f32 = 0.2;
pub const MAX_ZOOM: f32 = 5.0;

/// One axis of Fill mode: a photo `size` mm long placed into `[start, start+len]`.
/// Returns (position, length) of the printed part and the matching 0..1 photo range.
///
/// Photo longer than the cell: `pan` picks the visible part. Photo shorter than the
/// cell (zoomed below 100%): `pan` moves it inside the cell, -1 against the start, 1
/// against the end; the rest of the cell stays blank.
fn fill_axis(start: f32, len: f32, size: f32, pan: f32) -> (f32, f32, f32, f32) {
    let pan = pan.clamp(-1.0, 1.0);
    if size >= len {
        let vis = len / size;
        let c = 0.5 + pan * (1.0 - vis) / 2.0;
        (start, len, c - vis / 2.0, c + vis / 2.0)
    } else {
        (start + (len - size) * (1.0 + pan) / 2.0, size, 0.0, 1.0)
    }
}

/// Change of `pan` when the photo is dragged inside its cell by `drag` (as a fraction
/// of the cell size, e.g. 0.1 = a tenth of the cell width). The photo follows the
/// pointer in both cases: photo larger than the cell (changes the crop) and photo
/// smaller than the cell (moves it within the cell).
pub fn pan_delta(cell: RectMm, p: &Placement, drag: [f32; 2]) -> [f32; 2] {
    let axis = |drag: f32, span: f32, dst: f32, len: f32| {
        if span < 0.999 {
            -drag * span * 2.0 / (1.0 - span)
        } else if dst < len * 0.999 {
            drag * 2.0 / (1.0 - dst / len)
        } else {
            0.0
        }
    };
    [
        axis(drag[0], p.src.width(), p.dst.w, cell.w),
        axis(drag[1], p.src.height(), p.dst.h, cell.h),
    ]
}

/// Automatic rotation so the photo matches the cell: landscape photo in a portrait cell is rotated 90°.
pub fn auto_rotation(cell: RectMm, img_w: u32, img_h: u32) -> Rotation {
    let img_portrait = img_h > img_w;
    let cell_portrait = cell.is_portrait();
    if img_w == img_h || (cell.w - cell.h).abs() < 0.5 || img_portrait == cell_portrait {
        Rotation(0)
    } else {
        Rotation(1)
    }
}

/// Effective resolution (DPI) of the photo when printed at `placement`.
pub fn effective_dpi(p: &Placement, img_w: u32, img_h: u32, rotation: Rotation) -> f32 {
    let (iw, ih) = rotation.rotated_size(img_w, img_h);
    let px_w = iw as f32 * p.src.width();
    let px_h = ih as f32 * p.src.height();
    let dpi_w = px_w / (p.dst.w / 25.4).max(f32::EPSILON);
    let dpi_h = px_h / (p.dst.h / 25.4).max(f32::EPSILON);
    dpi_w.min(dpi_h)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.001
    }

    #[test]
    fn fit_centers_with_bars() {
        let cell = RectMm::new(0.0, 0.0, 100.0, 100.0);
        let p = place(cell, 400, 200, Rotation(0), FitMode::Fit, [0.0; 2], 1.0);
        assert!(approx(p.dst.w, 100.0) && approx(p.dst.h, 50.0) && approx(p.dst.y, 25.0));
        assert_eq!(p.src, UvRect::FULL);
    }

    #[test]
    fn fill_crops_center() {
        let cell = RectMm::new(0.0, 0.0, 100.0, 100.0);
        let p = place(cell, 400, 200, Rotation(0), FitMode::Fill, [0.0; 2], 1.0);
        assert_eq!(p.dst, cell);
        assert!(approx(p.src.u0, 0.25) && approx(p.src.u1, 0.75));
        assert!(approx(p.src.v0, 0.0) && approx(p.src.v1, 1.0));
    }

    #[test]
    fn fill_pan_to_edge() {
        let cell = RectMm::new(0.0, 0.0, 100.0, 100.0);
        let p = place(cell, 400, 200, Rotation(0), FitMode::Fill, [-1.0, 0.0], 1.0);
        assert!(approx(p.src.u0, 0.0) && approx(p.src.u1, 0.5));
    }

    #[test]
    fn zoomed_out_image_pans_inside_cell() {
        let cell = RectMm::new(0.0, 0.0, 100.0, 100.0);
        // Square photo zoomed out to 50%: centered, can be dragged to the top-left and bottom-right.
        let mid = place(cell, 100, 100, Rotation(0), FitMode::Fill, [0.0; 2], 0.5);
        assert!(approx(mid.dst.x, 25.0) && approx(mid.dst.w, 50.0));
        let tl = place(cell, 100, 100, Rotation(0), FitMode::Fill, [-1.0, -1.0], 0.5);
        assert!(approx(tl.dst.x, 0.0) && approx(tl.dst.y, 0.0));
        let br = place(cell, 100, 100, Rotation(0), FitMode::Fill, [1.0, 1.0], 0.5);
        assert!(approx(br.dst.x, 50.0) && approx(br.dst.y, 50.0));
        // Dragging right by 10% of the cell moves the photo 10 mm to the right.
        let d = pan_delta(cell, &mid, [0.1, 0.0]);
        let moved = place(cell, 100, 100, Rotation(0), FitMode::Fill, d, 0.5);
        assert!(approx(moved.dst.x, 35.0));
    }

    #[test]
    fn rotation_swaps_aspect() {
        let cell = RectMm::new(0.0, 0.0, 50.0, 100.0);
        // Landscape 200x100 photo rotated 90° becomes portrait 100x200: Fill fits exactly, no crop.
        let p = place(cell, 200, 100, Rotation(1), FitMode::Fill, [0.0; 2], 1.0);
        assert_eq!(p.src, UvRect::FULL);
    }

    #[test]
    fn source_uv_mapping() {
        // The top-left corner of a photo rotated 90° cw is the bottom-left corner of the original.
        assert_eq!(Rotation(1).to_source_uv(0.0, 0.0), (0.0, 1.0));
        assert_eq!(Rotation(2).to_source_uv(0.0, 0.0), (1.0, 1.0));
        assert_eq!(Rotation(3).to_source_uv(0.0, 0.0), (1.0, 0.0));
    }

    #[test]
    fn auto_rotate_landscape_into_portrait_cell() {
        assert_eq!(auto_rotation(RectMm::new(0.0, 0.0, 148.0, 210.0), 4000, 3000), Rotation(1));
        assert_eq!(auto_rotation(RectMm::new(0.0, 0.0, 210.0, 148.0), 4000, 3000), Rotation(0));
    }

    #[test]
    fn dpi() {
        // 2480 px over 210 mm (8.27 in) = 300 DPI.
        let p = place(RectMm::new(0.0, 0.0, 210.0, 297.0), 2480, 3508, Rotation(0), FitMode::Fit, [0.0; 2], 1.0);
        assert!((effective_dpi(&p, 2480, 3508, Rotation(0)) - 300.0).abs() < 1.0);
    }

    #[test]
    fn fill_zoom_out_shrinks_and_centers() {
        let cell = RectMm::new(0.0, 0.0, 100.0, 100.0);
        let p = place(cell, 2000, 1000, Rotation(0), FitMode::Fill, [0.0; 2], 0.5);
        // Covering needs 200 x 100 mm; zoom 0.5 gives 100 x 50 mm: full width, centered vertically.
        assert!((p.dst.w - 100.0).abs() < 1e-3 && (p.dst.h - 50.0).abs() < 1e-3);
        assert!((p.dst.y - 25.0).abs() < 1e-3);
        assert_eq!(p.src, UvRect::FULL);
        let p = place(cell, 2000, 1000, Rotation(0), FitMode::Fill, [0.0; 2], 0.25);
        assert!((p.dst.w - 50.0).abs() < 1e-3 && (p.dst.x - 25.0).abs() < 1e-3);
    }
}
