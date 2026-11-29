//! Hình học đơn giản theo milimét.

use serde::{Deserialize, Serialize};

/// Hình chữ nhật theo mm, gốc ở góc trên bên trái tờ giấy.
#[derive(Clone, Copy, Debug, PartialEq, Default, Serialize, Deserialize)]
pub struct RectMm {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl RectMm {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }

    pub fn is_portrait(&self) -> bool {
        self.h > self.w
    }

    /// Thu vào mỗi cạnh `d` mm (không âm).
    pub fn shrink(&self, d: f32) -> Self {
        let w = (self.w - 2.0 * d).max(0.0);
        let h = (self.h - 2.0 * d).max(0.0);
        Self::new(self.x + d, self.y + d, w, h)
    }

    /// Phần giao với `other`, hoặc `None` nếu không chạm nhau.
    pub fn intersect(&self, other: &RectMm) -> Option<RectMm> {
        let x0 = self.x.max(other.x);
        let y0 = self.y.max(other.y);
        let x1 = self.right().min(other.right());
        let y1 = self.bottom().min(other.bottom());
        (x1 > x0 && y1 > y0).then(|| RectMm::new(x0, y0, x1 - x0, y1 - y0))
    }
}

/// Vùng của ảnh theo toạ độ chuẩn hoá 0..1 (sau khi đã xoay).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct UvRect {
    pub u0: f32,
    pub v0: f32,
    pub u1: f32,
    pub v1: f32,
}

impl UvRect {
    pub const FULL: UvRect = UvRect { u0: 0.0, v0: 0.0, u1: 1.0, v1: 1.0 };

    pub fn width(&self) -> f32 {
        self.u1 - self.u0
    }

    pub fn height(&self) -> f32 {
        self.v1 - self.v0
    }
}
