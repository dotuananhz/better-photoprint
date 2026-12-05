//! Core of Better PhotoPrint: paper sizes, cell layouts, placing photos in cells,
//! and the multi-page document. All measurements are in millimeters.
//!
//! This crate knows nothing about egui or Windows, so the preview and the print
//! share exactly the same math.

pub mod document;
pub mod geometry;
pub mod i18n;
pub mod layout;
pub mod paper;
pub mod placement;

pub use document::{CellContent, CellRef, Document, Page, PhotoId, PhotoMeta};
pub use i18n::{lang, set_lang, tr, Lang};
pub use geometry::{RectMm, UvRect};
pub use layout::{CellSpec, GridLayout, LayoutPreset};
pub use paper::{Orientation, PageSetup, PaperSize};
pub use placement::{place, FitMode, Placement, Rotation};
