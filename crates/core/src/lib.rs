//! Lõi của Better PhotoPrint: khổ giấy, bố cục chia ô, cách đặt ảnh vào ô,
//! và tài liệu nhiều trang. Mọi số đo đều bằng milimét.
//!
//! Crate này không biết gì về egui hay Windows, nên preview và bản in
//! dùng chung đúng một phép tính.

pub mod document;
pub mod geometry;
pub mod layout;
pub mod paper;
pub mod placement;

pub use document::{CellContent, CellRef, Document, Page, PhotoId, PhotoMeta};
pub use geometry::{RectMm, UvRect};
pub use layout::{CellSpec, GridLayout, LayoutPreset};
pub use paper::{Orientation, PageSetup, PaperSize};
pub use placement::{place, FitMode, Placement, Rotation};
