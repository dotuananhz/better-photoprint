//! Tài liệu in: danh sách ảnh và các trang, mỗi trang có một bố cục và
//! nội dung từng ô.

use crate::geometry::RectMm;
use crate::layout::{GridLayout, LayoutPreset};
use crate::paper::PageSetup;
use crate::placement::{auto_rotation, place, FitMode, Placement, Rotation};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub type PhotoId = u64;

/// Một ảnh đã nhập. `width`/`height` là kích thước sau khi xoay theo EXIF;
/// bằng 0 khi ảnh chưa đọc xong.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PhotoMeta {
    pub id: PhotoId,
    pub path: PathBuf,
    pub name: String,
    pub width: u32,
    pub height: u32,
}

impl PhotoMeta {
    pub fn is_loaded(&self) -> bool {
        self.width > 0 && self.height > 0
    }
}

/// Ảnh đặt trong một ô và cách hiển thị nó.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CellContent {
    pub photo: PhotoId,
    pub rotation: Rotation,
    pub mode: FitMode,
    pub pan: [f32; 2],
    pub zoom: f32,
}

impl CellContent {
    pub fn new(photo: PhotoId, mode: FitMode) -> Self {
        Self { photo, rotation: Rotation(0), mode, pan: [0.0; 2], zoom: 1.0 }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Page {
    pub layout: GridLayout,
    /// Cùng độ dài với `layout.cells`.
    pub cells: Vec<Option<CellContent>>,
}

impl Page {
    pub fn new(layout: GridLayout) -> Self {
        let n = layout.cell_count();
        Self { layout, cells: vec![None; n] }
    }

    pub fn filled(&self) -> usize {
        self.cells.iter().filter(|c| c.is_some()).count()
    }
}

/// Vị trí một ô: (trang, ô).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CellRef {
    pub page: usize,
    pub cell: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Document {
    pub setup: PageSetup,
    pub pages: Vec<Page>,
    pub photos: Vec<PhotoMeta>,
    /// Chế độ mặc định cho ảnh mới đặt vào ô.
    pub default_mode: FitMode,
    next_id: PhotoId,
}

impl Default for Document {
    fn default() -> Self {
        Self::new(PageSetup::default())
    }
}

impl Document {
    /// Tài liệu mới: một trang A4 với bố cục 2 hàng (2 ảnh A5).
    pub fn new(setup: PageSetup) -> Self {
        Self {
            setup,
            pages: vec![Page::new(LayoutPreset::TwoRows.layout())],
            photos: Vec::new(),
            default_mode: FitMode::Fill,
            next_id: 1,
        }
    }

    // ---- ảnh ------------------------------------------------------------

    pub fn add_photo(&mut self, path: PathBuf) -> PhotoId {
        let id = self.next_id;
        self.next_id += 1;
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| format!("Ảnh {id}"));
        self.photos.push(PhotoMeta { id, path, name, width: 0, height: 0 });
        id
    }

    pub fn photo(&self, id: PhotoId) -> Option<&PhotoMeta> {
        self.photos.iter().find(|p| p.id == id)
    }

    pub fn set_photo_size(&mut self, id: PhotoId, width: u32, height: u32) {
        if let Some(p) = self.photos.iter_mut().find(|p| p.id == id) {
            p.width = width;
            p.height = height;
        }
    }

    /// Xoá ảnh khỏi danh sách và khỏi mọi ô.
    pub fn remove_photo(&mut self, id: PhotoId) {
        self.photos.retain(|p| p.id != id);
        for page in &mut self.pages {
            for c in &mut page.cells {
                if c.is_some_and(|c| c.photo == id) {
                    *c = None;
                }
            }
        }
    }

    /// Các trang (đánh số từ 0) đang dùng ảnh `id`.
    pub fn pages_using(&self, id: PhotoId) -> Vec<usize> {
        self.pages
            .iter()
            .enumerate()
            .filter(|(_, p)| p.cells.iter().any(|c| c.is_some_and(|c| c.photo == id)))
            .map(|(i, _)| i)
            .collect()
    }

    pub fn is_placed(&self, id: PhotoId) -> bool {
        self.pages.iter().any(|p| p.cells.iter().any(|c| c.is_some_and(|c| c.photo == id)))
    }

    pub fn unplaced_count(&self) -> usize {
        self.photos.iter().filter(|p| !self.is_placed(p.id)).count()
    }

    // ---- hình học -------------------------------------------------------

    pub fn cell_rects(&self, page: usize) -> Vec<RectMm> {
        match self.pages.get(page) {
            Some(p) => p.layout.cell_rects(self.setup.content_rect(), self.setup.gap_mm),
            None => Vec::new(),
        }
    }

    pub fn cell(&self, r: CellRef) -> Option<&CellContent> {
        self.pages.get(r.page)?.cells.get(r.cell)?.as_ref()
    }

    pub fn cell_mut(&mut self, r: CellRef) -> Option<&mut CellContent> {
        self.pages.get_mut(r.page)?.cells.get_mut(r.cell)?.as_mut()
    }

    /// Cách đặt ảnh trong ô `r`, nếu ô có ảnh đã đọc xong.
    pub fn placement(&self, r: CellRef) -> Option<(Placement, &CellContent, &PhotoMeta)> {
        let content = self.cell(r)?;
        let photo = self.photo(content.photo)?;
        if !photo.is_loaded() {
            return None;
        }
        let rect = *self.cell_rects(r.page).get(r.cell)?;
        let p = place(rect, photo.width, photo.height, content.rotation, content.mode, content.pan, content.zoom);
        Some((p, content, photo))
    }

    // ---- sửa ô ----------------------------------------------------------

    /// Đặt ảnh vào ô, tự xoay cho cùng hướng với ô.
    pub fn assign(&mut self, r: CellRef, photo: PhotoId) {
        let Some(rect) = self.cell_rects(r.page).get(r.cell).copied() else { return };
        let mut content = CellContent::new(photo, self.default_mode);
        if let Some(p) = self.photo(photo).filter(|p| p.is_loaded()) {
            content.rotation = auto_rotation(rect, p.width, p.height);
        }
        if let Some(slot) = self.pages.get_mut(r.page).and_then(|p| p.cells.get_mut(r.cell)) {
            *slot = Some(content);
        }
    }

    pub fn clear_cell(&mut self, r: CellRef) {
        if let Some(slot) = self.pages.get_mut(r.page).and_then(|p| p.cells.get_mut(r.cell)) {
            *slot = None;
        }
    }

    /// Đổi chỗ nội dung hai ô (kéo ảnh từ ô này sang ô kia).
    pub fn swap_cells(&mut self, a: CellRef, b: CellRef) {
        if a == b {
            return;
        }
        let ca = self.pages.get(a.page).and_then(|p| p.cells.get(a.cell)).copied().flatten();
        let cb = self.pages.get(b.page).and_then(|p| p.cells.get(b.cell)).copied().flatten();
        let reset = |c: Option<CellContent>| c.map(|c| CellContent { pan: [0.0; 2], zoom: 1.0, ..c });
        if let Some(slot) = self.pages.get_mut(a.page).and_then(|p| p.cells.get_mut(a.cell)) {
            *slot = reset(cb);
        }
        if let Some(slot) = self.pages.get_mut(b.page).and_then(|p| p.cells.get_mut(b.cell)) {
            *slot = reset(ca);
        }
        // Tính lại hướng xoay cho ô mới.
        for r in [a, b] {
            if let Some(c) = self.cell(r).copied() {
                self.assign(r, c.photo);
                if let Some(n) = self.cell_mut(r) {
                    n.mode = c.mode;
                }
            }
        }
    }

    /// Xoay lại tự động mọi ô (sau khi đổi hướng giấy hoặc bố cục).
    pub fn reorient_all(&mut self) {
        for page in 0..self.pages.len() {
            for cell in 0..self.pages[page].cells.len() {
                let r = CellRef { page, cell };
                if let Some(c) = self.cell(r).copied() {
                    self.assign(r, c.photo);
                    if let Some(n) = self.cell_mut(r) {
                        n.mode = c.mode;
                    }
                }
            }
        }
    }

    // ---- trang ----------------------------------------------------------

    pub fn add_page(&mut self, after: usize) -> usize {
        let layout = self
            .pages
            .get(after)
            .map(|p| p.layout.clone())
            .unwrap_or_else(|| LayoutPreset::TwoRows.layout());
        let at = (after + 1).min(self.pages.len());
        self.pages.insert(at, Page::new(layout));
        at
    }

    pub fn remove_page(&mut self, page: usize) {
        if self.pages.len() > 1 && page < self.pages.len() {
            self.pages.remove(page);
        } else if let Some(p) = self.pages.get_mut(page) {
            p.cells.iter_mut().for_each(|c| *c = None);
        }
    }

    /// Đổi bố cục của một trang hoặc mọi trang. Ảnh đang có được giữ theo
    /// thứ tự; ảnh không còn chỗ chuyển sang trang mới thêm phía sau.
    pub fn set_layout(&mut self, page: usize, layout: GridLayout, all_pages: bool) {
        let range: Vec<usize> = if all_pages { (0..self.pages.len()).collect() } else { vec![page] };
        if all_pages {
            let contents: Vec<CellContent> =
                self.pages.iter().flat_map(|p| p.cells.iter().flatten().copied()).collect();
            let per = layout.cell_count().max(1);
            let n_pages = contents.len().div_ceil(per).max(1);
            self.pages = (0..n_pages).map(|_| Page::new(layout.clone())).collect();
            for (i, c) in contents.into_iter().enumerate() {
                self.pages[i / per].cells[i % per] = Some(c);
            }
        } else if let Some(&p) = range.first() {
            if p >= self.pages.len() {
                return;
            }
            let contents: Vec<CellContent> = self.pages[p].cells.iter().flatten().copied().collect();
            let per = layout.cell_count().max(1);
            let mut chunks = contents.chunks(per);
            let mut new_page = Page::new(layout.clone());
            if let Some(first) = chunks.next() {
                for (i, c) in first.iter().enumerate() {
                    new_page.cells[i] = Some(*c);
                }
            }
            self.pages[p] = new_page;
            let mut at = p;
            for chunk in chunks {
                at += 1;
                let mut extra = Page::new(layout.clone());
                for (i, c) in chunk.iter().enumerate() {
                    extra.cells[i] = Some(*c);
                }
                self.pages.insert(at, extra);
            }
        }
        self.reorient_all();
    }

    /// Xếp các ảnh chưa dùng vào ô trống, thêm trang khi hết chỗ.
    /// Trả về số ảnh đã xếp.
    pub fn auto_fill(&mut self) -> usize {
        let pending: Vec<PhotoId> =
            self.photos.iter().filter(|p| !self.is_placed(p.id)).map(|p| p.id).collect();
        let mut placed = 0;
        let mut queue = pending.into_iter();
        let mut page = 0;
        'outer: loop {
            if page >= self.pages.len() {
                let last = self.pages.len() - 1;
                self.add_page(last);
            }
            for cell in 0..self.pages[page].cells.len() {
                if self.pages[page].cells[cell].is_none() {
                    match queue.next() {
                        Some(id) => {
                            self.assign(CellRef { page, cell }, id);
                            placed += 1;
                        }
                        None => break 'outer,
                    }
                }
            }
            page += 1;
            if queue.len() == 0 {
                break;
            }
        }
        placed
    }

    /// Bỏ các trang trống ở cuối (luôn giữ ít nhất một trang).
    pub fn trim_trailing_empty_pages(&mut self) {
        while self.pages.len() > 1 && self.pages.last().is_some_and(|p| p.filled() == 0) {
            self.pages.pop();
        }
    }

    /// Số trang có ít nhất một ảnh.
    pub fn printable_pages(&self) -> Vec<usize> {
        (0..self.pages.len()).filter(|&i| self.pages[i].filled() > 0).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc_with(n: usize) -> Document {
        let mut d = Document::default();
        for i in 0..n {
            let id = d.add_photo(format!("p{i}.jpg").into());
            d.set_photo_size(id, 4000, 3000);
        }
        d
    }

    #[test]
    fn auto_fill_adds_pages() {
        let mut d = doc_with(5);
        assert_eq!(d.auto_fill(), 5);
        assert_eq!(d.pages.len(), 3);
        assert_eq!(d.unplaced_count(), 0);
        assert_eq!(d.pages_using(5), vec![2]);
    }

    #[test]
    fn auto_rotation_on_assign() {
        let mut d = doc_with(1);
        d.set_layout(0, LayoutPreset::TwoCols.layout(), false);
        // Ô 105 x 297 dọc, ảnh ngang => xoay 90°.
        d.assign(CellRef { page: 0, cell: 0 }, 1);
        assert_eq!(d.cell(CellRef { page: 0, cell: 0 }).unwrap().rotation, Rotation(1));
    }

    #[test]
    fn shrinking_layout_spills_to_new_page() {
        let mut d = doc_with(4);
        d.set_layout(0, LayoutPreset::Grid2x2.layout(), false);
        d.auto_fill();
        assert_eq!(d.pages.len(), 1);
        d.set_layout(0, LayoutPreset::Single.layout(), false);
        assert_eq!(d.pages.len(), 4);
        assert!(d.pages.iter().all(|p| p.filled() == 1));
    }

    #[test]
    fn layout_all_pages_repacks() {
        let mut d = doc_with(6);
        d.auto_fill();
        assert_eq!(d.pages.len(), 3);
        d.set_layout(0, LayoutPreset::Grid3x2.layout(), true);
        assert_eq!(d.pages.len(), 1);
        assert_eq!(d.pages[0].filled(), 6);
    }

    #[test]
    fn swap_and_remove() {
        let mut d = doc_with(2);
        d.auto_fill();
        let a = CellRef { page: 0, cell: 0 };
        let b = CellRef { page: 0, cell: 1 };
        d.swap_cells(a, b);
        assert_eq!(d.cell(a).unwrap().photo, 2);
        d.remove_photo(2);
        assert!(d.cell(a).is_none());
    }
}
