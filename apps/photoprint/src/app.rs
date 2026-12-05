//! App state and the main frame loop.

use crate::loader::{collect_images, Loaded, Loader};
use crate::printing::{MetricsKey, PrintMsg, PrintWorker};
use crate::settings::{Settings, ThemeMode, KEY};
use bpp_core::{tr, trf, trn, Lang};
use bpp_core::{
    CellRef, Document, FitMode, GridLayout, Orientation, PageSetup, PaperSize, PhotoId,
};
use bpp_print_win::{Capabilities, PageMetrics, PrintSettings, PrinterInfo};
use bpp_ui::theme;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// What is being dragged: a photo from the list, or the photo in a cell.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DragPayload {
    Photo(PhotoId),
    Cell(CellRef),
}

/// Every change goes through here so it can be undone.
#[derive(Clone, Debug)]
pub enum Action {
    Assign(CellRef, PhotoId),
    Swap(CellRef, CellRef),
    Clear(CellRef),
    Rotate(CellRef, bool),
    SetMode(CellRef, FitMode),
    /// Start of a continuous drag/zoom: save one undo checkpoint.
    BeginContinuousEdit,
    Pan(CellRef, [f32; 2]),
    Zoom(CellRef, f32),
    SetLayout(GridLayout, bool),
    SetPaper(PaperSize),
    SetOrientation(Orientation),
    SetMargin(f32),
    SetGap(f32),
    AddPage,
    RemovePage,
    GoPage(usize),
    Select(Option<CellRef>),
    AddFiles(Vec<PathBuf>),
    RemovePhoto(PhotoId),
    /// Remove the photos selected in the list.
    RemovePhotos(Vec<PhotoId>),
    /// Click on a photo in the list: (photo, Ctrl held, Shift held, visible list).
    ClickPhoto(PhotoId, bool, bool, Vec<PhotoId>),
    SelectPhotos(Vec<PhotoId>),
    PlaceNext(PhotoId),
    Undo,
    Redo,
    OpenPrint,
    PickFiles,
}

pub struct PrintUi {
    pub open: bool,
    pub settings: PrintSettings,
    pub printer_idx: usize,
    pub metrics: Option<(MetricsKey, PageMetrics, Capabilities)>,
    /// Last settings sent for measuring (in progress or already measured).
    pub metrics_pending: Option<MetricsKey>,
    pub metrics_error: Option<String>,
    /// 0 = all, 1 = current page, 2 = custom range.
    pub range_mode: usize,
    pub range_text: String,
    pub progress: Option<(usize, usize)>,
    pub printing: bool,
    pub error: Option<String>,
}

pub struct LayoutUi {
    pub custom_rows: u8,
    pub custom_cols: u8,
    pub apply_all: bool,
}

pub struct App {
    pub doc: Document,
    undo: Vec<Document>,
    redo: Vec<Document>,
    pub page: usize,
    pub selected: Option<CellRef>,
    /// Photos selected in the list (to remove several at once).
    pub photo_sel: HashSet<PhotoId>,
    photo_anchor: Option<PhotoId>,
    pub library_tab: usize,
    pub thumbs: HashMap<PhotoId, egui::TextureHandle>,
    /// Sharp copies of the photos on the current page: (long side in px, texture).
    /// A 512 px thumbnail stretched over a large cell looks much blurrier than the print.
    pub previews: HashMap<PhotoId, (u32, egui::TextureHandle)>,
    /// Previews being loaded: photo -> requested long side.
    pub preview_pending: HashMap<PhotoId, u32>,
    pub failed: HashMap<PhotoId, String>,
    loading: HashSet<PhotoId>,
    loader: Loader,
    /// The open "add photos" dialog: its result arrives here.
    file_dialog: Option<std::sync::mpsc::Receiver<Vec<PathBuf>>>,
    pub printers: Vec<PrinterInfo>,
    pub printers_loaded: bool,
    pub print: PrintUi,
    pub about: crate::about::AboutUi,
    pub worker: PrintWorker,
    pub layout_ui: LayoutUi,
    toast: Option<(String, Instant)>,
    /// Page area in the middle of the window (previous frame), to place toasts bottom-right.
    pub canvas_rect: Option<egui::Rect>,
    pub theme_mode: ThemeMode,
    /// Language the UI is shown in.
    pub lang: Lang,
    /// Language the user picked; `None` follows the system language.
    lang_choice: Option<Lang>,
    pub license: crate::license::LicenseManager,
    pub hwnd: isize,
    actions: Vec<Action>,
    demo: Option<crate::app::Demo>,
}

/// Automated mode for taking screenshots (development only):
/// BPP_DEMO=<photo folder> BPP_SCREENSHOT=<file.png> BPP_SCENE=main|layout|cell|print
pub struct Demo {
    out: PathBuf,
    scene: String,
    frames: u32,
    requested: bool,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::install(&cc.egui_ctx);
        let mut settings: Settings = cc.storage.and_then(|s| eframe::get_value(s, KEY)).unwrap_or_default();
        // BPP_THEME=light|dark forces a theme (used for demo screenshots).
        match std::env::var("BPP_THEME").as_deref() {
            Ok("light") => settings.theme = ThemeMode::Light,
            Ok("dark") => settings.theme = ThemeMode::Dark,
            _ => {}
        }
        settings.theme = settings.theme.resolve(cc.egui_ctx.system_theme());
        cc.egui_ctx.set_theme(settings.theme.preference());
        // BPP_LANG=vi|en forces a language (used for demo screenshots).
        match std::env::var("BPP_LANG").as_deref() {
            Ok("vi") => settings.lang = Some(Lang::Vi),
            Ok("en") => settings.lang = Some(Lang::En),
            _ => {}
        }
        let lang = settings.lang.unwrap_or_else(crate::settings::system_lang);
        bpp_core::set_lang(lang);
        let mut doc = Document::new(settings.setup);
        doc.default_mode = settings.default_mode;
        if let Some(layout) = settings.layout.clone() {
            doc.pages[0] = bpp_core::Page::new(layout);
        }
        let mut print_settings = PrintSettings::new(
            settings.printer.clone().unwrap_or_default(),
            doc.setup.paper,
            doc.setup.orientation,
        );
        print_settings.high_quality = settings.high_quality;
        print_settings.color = settings.color;

        let worker = PrintWorker::new();
        worker.load_printers(&cc.egui_ctx);
        crate::watchdog::start(cc.egui_ctx.clone());

        let mut app = Self {
            doc,
            undo: Vec::new(),
            redo: Vec::new(),
            page: 0,
            selected: None,
            photo_sel: HashSet::new(),
            photo_anchor: None,
            library_tab: 0,
            thumbs: HashMap::new(),
            previews: HashMap::new(),
            preview_pending: HashMap::new(),
            failed: HashMap::new(),
            loading: HashSet::new(),
            loader: Loader::new(),
            file_dialog: None,
            printers: Vec::new(),
            printers_loaded: false,
            about: Default::default(),
            print: PrintUi {
                open: false,
                settings: print_settings,
                printer_idx: 0,
                metrics: None,
                metrics_pending: None,
                metrics_error: None,
                range_mode: 0,
                range_text: String::new(),
                progress: None,
                printing: false,
                error: None,
            },
            worker,
            layout_ui: LayoutUi { custom_rows: 2, custom_cols: 2, apply_all: true },
            toast: None,
            canvas_rect: None,
            theme_mode: settings.theme,
            lang,
            lang_choice: settings.lang,
            license: crate::license::LicenseManager::start(&cc.egui_ctx),
            hwnd: window_handle(cc),
            actions: Vec::new(),
            demo: None,
        };

        if let (Ok(dir), Ok(out)) = (std::env::var("BPP_DEMO"), std::env::var("BPP_SCREENSHOT")) {
            let scene = std::env::var("BPP_SCENE").unwrap_or_else(|_| "main".into());
            app.demo = Some(Demo { out: out.into(), scene, frames: 0, requested: false });
            let files = collect_images(&[PathBuf::from(dir)]);
            app.add_files(&cc.egui_ctx, files);
        }
        app
    }

    pub fn push(&mut self, a: Action) {
        self.actions.push(a);
    }

    /// Make sure there is a preview with a long side of at least `side` px for photo `id`.
    pub fn want_preview(&mut self, ctx: &egui::Context, id: PhotoId, side: u32) {
        let have = self.previews.get(&id).map(|(s, _)| *s).unwrap_or(0);
        let asked = self.preview_pending.get(&id).copied().unwrap_or(0);
        if side <= have || side <= asked {
            return;
        }
        let Some(path) = self.doc.photo(id).map(|p| p.path.clone()) else { return };
        self.preview_pending.insert(id, side);
        self.loader.request_preview(ctx, id, path, side);
    }

    /// Switch the UI language now and remember the choice.
    pub fn set_lang(&mut self, lang: Lang) {
        self.lang = lang;
        self.lang_choice = Some(lang);
        bpp_core::set_lang(lang);
    }

    pub fn toast(&mut self, text: impl Into<String>) {
        self.toast = Some((text.into(), Instant::now()));
    }

    pub fn current_layout(&self) -> &GridLayout {
        &self.doc.pages[self.page.min(self.doc.pages.len() - 1)].layout
    }

    fn checkpoint(&mut self) {
        self.undo.push(self.doc.clone());
        if self.undo.len() > 100 {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    fn add_files(&mut self, ctx: &egui::Context, files: Vec<PathBuf>) {
        let known: HashSet<PathBuf> = self.doc.photos.iter().map(|p| p.path.clone()).collect();
        let mut added = 0;
        for f in files {
            if known.contains(&f) {
                continue;
            }
            let id = self.doc.add_photo(f.clone());
            self.loading.insert(id);
            self.loader.request(ctx, id, f);
            added += 1;
        }
        if added > 0 {
            self.toast(trn!(added, "Đã thêm {added} ảnh", "Added {added} photo", "Added {added} photos"));
        }
    }

    /// First empty cell, preferring the selected cell, then the current page.
    fn next_empty_cell(&self) -> Option<CellRef> {
        if let Some(sel) = self.selected {
            if self.doc.cell(sel).is_none() && sel.page < self.doc.pages.len() {
                return Some(sel);
            }
        }
        let order = std::iter::once(self.page).chain(0..self.doc.pages.len());
        for page in order {
            if let Some(cell) = self.doc.pages.get(page)?.cells.iter().position(|c| c.is_none()) {
                return Some(CellRef { page, cell });
            }
        }
        None
    }

    fn apply(&mut self, ctx: &egui::Context, a: Action) {
        use Action::*;
        match a {
            Assign(r, id) => {
                self.checkpoint();
                self.doc.assign(r, id);
                self.selected = Some(r);
            }
            Swap(a, b) => {
                self.checkpoint();
                self.doc.swap_cells(a, b);
                self.selected = Some(b);
            }
            Clear(r) => {
                if self.doc.cell(r).is_some() {
                    self.checkpoint();
                    self.doc.clear_cell(r);
                }
            }
            Rotate(r, cw) => {
                if self.doc.cell(r).is_some() {
                    self.checkpoint();
                    if let Some(c) = self.doc.cell_mut(r) {
                        c.rotation = if cw { c.rotation.cw() } else { c.rotation.ccw() };
                        c.pan = [0.0; 2];
                    }
                }
            }
            SetMode(r, m) => {
                if self.doc.cell(r).is_some_and(|c| c.mode != m) {
                    self.checkpoint();
                    if let Some(c) = self.doc.cell_mut(r) {
                        c.mode = m;
                    }
                    self.doc.default_mode = m;
                }
            }
            BeginContinuousEdit => self.checkpoint(),
            Pan(r, pan) => {
                if let Some(c) = self.doc.cell_mut(r) {
                    c.pan = [pan[0].clamp(-1.0, 1.0), pan[1].clamp(-1.0, 1.0)];
                }
            }
            Zoom(r, z) => {
                if let Some(c) = self.doc.cell_mut(r) {
                    c.zoom = z.clamp(bpp_core::placement::MIN_ZOOM, bpp_core::placement::MAX_ZOOM);
                }
            }
            SetLayout(layout, all) => {
                self.checkpoint();
                self.doc.set_layout(self.page, layout, all);
                if all {
                    self.page = 0;
                }
                self.selected = None;
            }
            SetPaper(p) => {
                self.checkpoint();
                self.doc.setup.paper = p;
                self.doc.reorient_all();
            }
            SetOrientation(o) => {
                self.checkpoint();
                self.doc.setup.orientation = o;
                self.doc.reorient_all();
            }
            SetMargin(m) => {
                self.checkpoint();
                self.doc.setup.margin_mm = m;
            }
            SetGap(g) => {
                self.checkpoint();
                self.doc.setup.gap_mm = g;
            }
            AddPage => {
                self.checkpoint();
                self.page = self.doc.add_page(self.page);
                self.selected = None;
            }
            RemovePage => {
                self.checkpoint();
                self.doc.remove_page(self.page);
                self.page = self.page.min(self.doc.pages.len() - 1);
                self.selected = None;
            }
            GoPage(p) => {
                self.page = p.min(self.doc.pages.len() - 1);
                self.selected = None;
            }
            Select(r) => {
                self.selected = r;
                if r.is_some() {
                    self.photo_sel.clear();
                }
            }
            AddFiles(files) => self.add_files(ctx, collect_images(&files)),
            RemovePhoto(id) => {
                // Keep the thumbnail so Undo can show the photo right away.
                self.checkpoint();
                self.doc.remove_photo(id);
                self.photo_sel.remove(&id);
            }
            RemovePhotos(ids) => {
                if !ids.is_empty() {
                    self.checkpoint();
                    for id in &ids {
                        self.doc.remove_photo(*id);
                        self.photo_sel.remove(id);
                    }
                    self.selected = self.selected.filter(|r| r.page < self.doc.pages.len());
                    self.toast(trn!(
                        ids.len(),
                        "Đã xoá {} ảnh · {} để hoàn tác",
                        "Removed {} photo · {} to undo",
                        "Removed {} photos · {} to undo",
                        ids.len(),
                        crate::toolbar::shortcut("Z")
                    ));
                }
            }
            ClickPhoto(id, ctrl, shift, visible) => {
                self.selected = None;
                let anchor = self.photo_anchor.and_then(|a| visible.iter().position(|x| *x == a));
                let here = visible.iter().position(|x| *x == id);
                match (shift, anchor, here) {
                    (true, Some(a), Some(h)) => {
                        if !ctrl {
                            self.photo_sel.clear();
                        }
                        self.photo_sel.extend(&visible[a.min(h)..=a.max(h)]);
                    }
                    _ => {
                        if !self.photo_sel.remove(&id) {
                            self.photo_sel.insert(id);
                        }
                        self.photo_anchor = Some(id);
                    }
                }
            }
            SelectPhotos(ids) => {
                self.photo_sel = ids.into_iter().collect();
                self.photo_anchor = None;
            }
            PlaceNext(id) => match self.next_empty_cell() {
                Some(r) => {
                    self.checkpoint();
                    self.doc.assign(r, id);
                    self.page = r.page;
                    self.selected = Some(r);
                }
                None => {
                    self.checkpoint();
                    let last = self.doc.pages.len() - 1;
                    let p = self.doc.add_page(last);
                    let r = CellRef { page: p, cell: 0 };
                    self.doc.assign(r, id);
                    self.page = p;
                    self.selected = Some(r);
                }
            },
            Undo => {
                if let Some(prev) = self.undo.pop() {
                    self.redo.push(std::mem::replace(&mut self.doc, prev));
                    self.page = self.page.min(self.doc.pages.len() - 1);
                    self.selected = None;
                }
            }
            Redo => {
                if let Some(next) = self.redo.pop() {
                    self.undo.push(std::mem::replace(&mut self.doc, next));
                    self.page = self.page.min(self.doc.pages.len() - 1);
                    self.selected = None;
                }
            }
            OpenPrint => {
                if !self.license.state.can_print() {
                    // Trial ended: offer to buy instead of printing.
                    self.license.dialog_open = true;
                } else if self.doc.printable_pages().is_empty() {
                    self.toast(tr("Chưa có ảnh nào trên trang để in", "There are no photos on the pages to print"));
                } else {
                    self.print.open = true;
                    self.print.error = None;
                    self.sync_print_settings(ctx);
                }
            }
            PickFiles => {
                if self.file_dialog.is_some() {
                    return;
                }
                // Not the blocking dialog: on macOS its modal loop runs inside winit's
                // event handler, and an event arriving meanwhile (e.g. dragging a photo
                // in the dialog) makes winit abort the app. The async dialog returns at
                // once; its result comes back through a channel.
                let dialog = rfd::AsyncFileDialog::new()
                    .set_title(tr("Chọn ảnh cần in", "Choose photos to print"))
                    .add_filter(tr("Ảnh", "Images"), &bpp_imaging::EXTENSIONS)
                    .pick_files();
                let (tx, rx) = std::sync::mpsc::channel();
                let ctx = ctx.clone();
                std::thread::spawn(move || {
                    let files = pollster::block_on(dialog).unwrap_or_default();
                    let _ = tx.send(files.into_iter().map(|f| f.path().to_path_buf()).collect());
                    ctx.request_repaint();
                });
                self.file_dialog = Some(rx);
            }
        }
    }

    /// Copy the document's paper size/orientation into the print settings, and
    /// re-measure the printable area when needed.
    pub fn sync_print_settings(&mut self, ctx: &egui::Context) {
        let s = &mut self.print.settings;
        if s.paper != self.doc.setup.paper || s.orientation != self.doc.setup.orientation {
            s.paper = self.doc.setup.paper;
            s.orientation = self.doc.setup.orientation;
            s.keep_driver_paper = false;
        }
        if s.printer.is_empty() {
            return;
        }
        let key = MetricsKey::of(s);
        let fresh = self.print.metrics.as_ref().is_some_and(|(k, ..)| *k == key);
        let pending = self.print.metrics_pending.as_ref() == Some(&key);
        if !fresh && !pending {
            self.print.metrics_pending = Some(key);
            self.worker.query_metrics(ctx, self.print.settings.clone());
        }
    }

    /// Current printable area, if it has been measured for the current settings.
    pub fn current_metrics(&self) -> Option<&PageMetrics> {
        let (k, m, _) = self.print.metrics.as_ref()?;
        (k.paper == self.doc.setup.paper && k.orientation == self.doc.setup.orientation).then_some(m)
    }

    fn handle_background(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.file_dialog {
            match rx.try_recv() {
                Ok(files) => {
                    self.file_dialog = None;
                    if !files.is_empty() {
                        self.add_files(ctx, files);
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.file_dialog = None,
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }
        for msg in self.loader.drain() {
            match msg {
                Loaded::Ok { id, width, height, thumb } => {
                    self.loading.remove(&id);
                    self.doc.set_photo_size(id, width, height);
                    // A cell got the photo before it finished loading: fix its rotation.
                    for page in 0..self.doc.pages.len() {
                        for cell in 0..self.doc.pages[page].cells.len() {
                            let r = CellRef { page, cell };
                            if let Some(c) = self.doc.cell(r).copied().filter(|c| c.photo == id) {
                                self.doc.assign(r, id);
                                if let Some(n) = self.doc.cell_mut(r) {
                                    n.mode = c.mode;
                                }
                            }
                        }
                    }
                    let name = format!("thumb-{id}");
                    let tex = ctx.load_texture(name, thumb, egui::TextureOptions::LINEAR);
                    self.thumbs.insert(id, tex);
                }
                Loaded::Preview { id, side, image } => {
                    self.preview_pending.remove(&id);
                    // Photo removed or no longer on the page: drop it, the next frame cleans up.
                    if self.doc.photo(id).is_some() {
                        let tex = ctx.load_texture(format!("preview-{id}"), image, egui::TextureOptions::LINEAR);
                        self.previews.insert(id, (side, tex));
                    }
                }
                Loaded::Failed { id, error } => {
                    self.loading.remove(&id);
                    let name = self.doc.photo(id).map(|p| p.name.clone()).unwrap_or_default();
                    log::warn!("Không đọc được {name}: {error}");
                    self.failed.insert(id, error);
                    self.toast(trf!("Không đọc được ảnh {name}", "Could not read photo {name}"));
                }
            }
        }
        for msg in self.worker.drain() {
            match msg {
                PrintMsg::Printers(Ok(list)) => {
                    self.printers_loaded = true;
                    let wanted = self.print.settings.printer.clone();
                    self.print.printer_idx = list.iter().position(|p| p.name == wanted).unwrap_or(0);
                    if let Some(p) = list.get(self.print.printer_idx) {
                        self.print.settings.printer = p.name.clone();
                    }
                    self.printers = list;
                    self.sync_print_settings(ctx);
                }
                PrintMsg::Printers(Err(e)) => {
                    self.printers_loaded = true;
                    log::warn!("Không lấy được danh sách máy in: {e}");
                }
                PrintMsg::Metrics { key, result } => {
                    // Do not clear `metrics_pending`: settings already asked about are not asked
                    // again, even on error (an error used to make the app query the driver every frame).
                    match result {
                        Ok((m, caps)) => {
                            self.print.metrics = Some((key, m, caps));
                            self.print.metrics_error = None;
                        }
                        Err(e) => {
                            log::warn!("Không đo được vùng in: {e}");
                            self.print.metrics_error = Some(e.to_string());
                        }
                    }
                }
                PrintMsg::Progress { page, total } => self.print.progress = Some((page, total)),
                PrintMsg::Done(r) => {
                    self.print.printing = false;
                    self.print.progress = None;
                    match r {
                        Ok(n) => {
                            self.print.open = false;
                            let msg = if !bpp_print_win::SIMULATED {
                                let printer = &self.print.settings.printer;
                                let label = self.printers.iter().find(|p| &p.name == printer).map_or(printer, |p| &p.label);
                                trn!(n, "Đã gửi {n} trang tới {label}", "Sent {n} page to {label}", "Sent {n} pages to {label}")
                            } else {
                                let dir = std::env::temp_dir().join("better-photoprint");
                                let dir = dir.display();
                                trn!(n, "Đã ghi {n} trang PNG vào {dir}", "Wrote {n} PNG page to {dir}", "Wrote {n} PNG pages to {dir}")
                            };
                            self.toast(msg);
                        }
                        Err(bpp_print_win::PrintError::Cancelled) => self.toast(tr("Đã huỷ lệnh in", "Print job cancelled")),
                        Err(e) => self.print.error = Some(e.to_string()),
                    }
                }
            }
        }
    }

    fn handle_input(&mut self, ctx: &egui::Context) {
        // Files dragged from Explorer onto the window.
        let dropped: Vec<PathBuf> =
            ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
        if !dropped.is_empty() {
            self.push(Action::AddFiles(dropped));
        }
        if ctx.egui_wants_keyboard_input() || self.print.open {
            return;
        }
        use egui::{Key, KeyboardShortcut, Modifiers};
        let sc = |m, k| KeyboardShortcut::new(m, k);
        let mut acts = Vec::new();
        ctx.input_mut(|i| {
            if i.consume_shortcut(&sc(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z)) {
                acts.push(Action::Redo);
            }
            if i.consume_shortcut(&sc(Modifiers::COMMAND, Key::Z)) {
                acts.push(Action::Undo);
            }
            if i.consume_shortcut(&sc(Modifiers::COMMAND, Key::Y)) {
                acts.push(Action::Redo);
            }
            if i.consume_shortcut(&sc(Modifiers::COMMAND, Key::O)) {
                acts.push(Action::PickFiles);
            }
            if i.consume_shortcut(&sc(Modifiers::COMMAND, Key::P)) {
                acts.push(Action::OpenPrint);
            }
            if i.consume_key(Modifiers::NONE, Key::ArrowLeft) && self.page > 0 {
                acts.push(Action::GoPage(self.page - 1));
            }
            if i.consume_key(Modifiers::NONE, Key::ArrowRight) && self.page + 1 < self.doc.pages.len() {
                acts.push(Action::GoPage(self.page + 1));
            }
            if !self.photo_sel.is_empty() {
                if i.consume_key(Modifiers::NONE, Key::Delete) || i.consume_key(Modifiers::NONE, Key::Backspace) {
                    let mut ids: Vec<_> = self.photo_sel.iter().copied().collect();
                    ids.sort_unstable();
                    acts.push(Action::RemovePhotos(ids));
                }
                if i.consume_key(Modifiers::NONE, Key::Escape) {
                    acts.push(Action::SelectPhotos(Vec::new()));
                }
            }
            if let Some(r) = self.selected {
                if i.consume_key(Modifiers::NONE, Key::Delete) || i.consume_key(Modifiers::NONE, Key::Backspace) {
                    acts.push(Action::Clear(r));
                }
                if i.consume_key(Modifiers::NONE, Key::R) {
                    acts.push(Action::Rotate(r, true));
                }
                if i.consume_key(Modifiers::SHIFT, Key::R) {
                    acts.push(Action::Rotate(r, false));
                }
                if i.consume_key(Modifiers::NONE, Key::Escape) {
                    acts.push(Action::Select(None));
                }
            }
        });
        self.actions.extend(acts);
    }

    fn draw_toast(&mut self, ctx: &egui::Context) {
        let Some((text, at)) = &self.toast else { return };
        let age = at.elapsed();
        if age > Duration::from_secs(4) {
            self.toast = None;
            return;
        }
        ctx.request_repaint_after(Duration::from_millis(250));
        let p = theme::palette(ctx);
        // Bottom-right corner of the page area, level with the page bar.
        let corner = match self.canvas_rect {
            Some(r) => egui::pos2(r.right() - 24.0, r.bottom() - 14.0),
            None => ctx.content_rect().right_bottom() - egui::vec2(24.0, 14.0),
        };
        egui::Area::new(egui::Id::unique("toast"))
            .pivot(egui::Align2::RIGHT_BOTTOM)
            .fixed_pos(corner)
            .order(egui::Order::Foreground)
            .interactable(false)
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(p.foreground)
                    .corner_radius(8)
                    .inner_margin(egui::Margin::symmetric(14, 10))
                    .show(ui, |ui| {
                        // Long text wraps at 380 px instead of being squeezed into a narrow column.
                        let galley = egui::WidgetText::from(egui::RichText::new(text.as_str()).color(p.background).size(13.0))
                            .into_galley(ui, Some(egui::TextWrapMode::Wrap), 380.0, egui::TextStyle::Body);
                        ui.add(egui::Label::new(galley));
                    });
            });
    }

    fn run_demo(&mut self, ctx: &egui::Context) {
        let Some(demo) = &mut self.demo else { return };
        demo.frames += 1;
        let ready = self.loading.is_empty() && self.preview_pending.is_empty() && demo.frames > 20;
        if demo.frames == 25 && self.loading.is_empty() {
            match demo.scene.as_str() {
                "empty" => {}
                _ => {
                    // Pre-place a few photos, leaving an empty cell for the "main" scene.
                    // Only used to set up screenshot scenes.
                    self.doc.auto_fill();
                    if demo.scene == "select" {
                        let ids: Vec<_> = self.doc.photos.iter().skip(1).take(3).map(|p| p.id).collect();
                        self.photo_sel = ids.into_iter().collect();
                    }
                    if demo.scene == "main" {
                        self.doc.clear_cell(CellRef { page: 0, cell: 1 });
                    }
                    if demo.scene == "cell" {
                        self.doc.set_layout(0, bpp_core::LayoutPreset::Grid2x2.layout(), true);
                        self.selected = Some(CellRef { page: 0, cell: 1 });
                        if let Some(c) = self.doc.cell_mut(CellRef { page: 0, cell: 1 }) {
                            c.mode = FitMode::Fill;
                            c.zoom = 0.7;
                        }
                    }
                    if demo.scene == "print" {
                        self.doc.set_orientation_landscape();
                        self.doc.set_layout(0, bpp_core::LayoutPreset::TwoCols.layout(), true);
                        self.actions.push(Action::OpenPrint);
                        self.print.range_mode = 2;
                        self.print.range_text = "1-2, 4".into();
                    }
                    if demo.scene == "toast" {
                        self.toast = Some((trf!("Đã gửi 1 trang tới {}", "Sent 1 page to {}", "HP Smart Tank 580-590 series [FCA4BA]"), Instant::now()));
                    }
                    if demo.scene == "about" {
                        self.about.open = true;
                    }
                    if demo.scene == "purchase" {
                        self.license.dialog_open = true;
                    }
                    if demo.scene == "printjob" {
                        // Really print to the selected printer (on Linux: the simulated printer writes PNGs).
                        self.doc.set_layout(0, bpp_core::LayoutPreset::Grid2x2.layout(), true);
                        self.doc.setup.margin_mm = 5.0;
                        self.actions.push(Action::OpenPrint);
                    }
                    if demo.scene == "layout" {
                        self.doc.set_orientation_landscape();
                        self.doc.set_layout(0, bpp_core::LayoutPreset::TwoCols.layout(), true);
                        ctx.data_mut(|d| d.insert_temp(egui::Id::unique("demo-open-layout"), true));
                    }
                }
            }
        }
        ctx.request_repaint();
        // "stress" scene: toggle Fit/Fill every frame to try to trigger a hang.
        if let Some(d) = self.demo.as_ref().filter(|d| d.scene == "stress" && d.frames > 25 && d.frames < 400) {
            let r = CellRef { page: 0, cell: 1 };
            let m = FitMode::ALL[(d.frames as usize) % 3];
            self.selected = Some(r);
            self.actions.push(Action::SetMode(r, m));
            self.actions.push(Action::Zoom(r, 0.3 + (d.frames % 50) as f32 * 0.05));
            self.library_tab = (d.frames as usize / 2) % 3;
            // Print dialog keeps changing size (page range, switches, warnings).
            if d.frames == 30 {
                self.actions.push(Action::OpenPrint);
            }
            self.print.range_mode = (d.frames as usize / 7) % 3;
            self.print.settings.high_quality = d.frames % 11 < 5;
            if d.frames % 40 == 0 {
                self.actions.push(Action::SetMargin(if d.frames % 80 == 0 { 0.0 } else { 3.0 }));
            }
            if d.frames == 200 {
                self.print.open = false;
                ctx.data_mut(|m| m.insert_temp(egui::Id::unique("demo-open-layout"), true));
            }
            return;
        }
        let (scene_print, frames) = self.demo.as_ref().map(|d| (d.scene == "printjob", d.frames)).unwrap_or_default();
        if scene_print {
            if frames == 40 && !self.print.settings.printer.is_empty() {
                self.print.printing = true;
                let list = crate::print_dialog::selected_pages(self).unwrap_or_default();
                self.worker.print(ctx, self.print.settings.clone(), &self.doc, &list);
            }
            if frames < 40 || self.print.printing {
                return;
            }
        }
        let demo = self.demo.as_mut().expect("demo");
        if ready && demo.frames > 45 && !demo.requested {
            demo.requested = true;
            let out = demo.out.clone();
            let c2 = ctx.clone();
            ctx.request_screenshot(move |img| {
                let [w, h] = img.size;
                let raw: Vec<u8> = img.pixels.iter().flat_map(|c| c.to_array()).collect();
                if let Some(buf) = bpp_imaging::image::RgbaImage::from_raw(w as u32, h as u32, raw) {
                    let _ = buf.save(&out);
                    log::info!("Đã chụp màn hình {}", out.display());
                log::info!(
                    "Khung hình chậm nhất: {} ms",
                    crate::watchdog::SLOWEST_FRAME_MS.load(std::sync::atomic::Ordering::Relaxed)
                );
                }
                c2.send_viewport_cmd(egui::ViewportCommand::Close);
                c2.request_repaint();
            });
        }
        if false {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        #[cfg(target_os = "macos")]
        if !ui.ctx().input(|i| i.viewport().fullscreen.unwrap_or(false)) {
            crate::macos::center_traffic_lights(frame, crate::toolbar::BAR_HEIGHT as f64);
        }
        #[cfg(not(target_os = "macos"))]
        let _ = frame;
        use crate::watchdog::phase;
        let ctx = ui.ctx().clone();
        crate::watchdog::frame_start();
        phase("xử lý ảnh/máy in nền");
        self.handle_background(&ctx);
        self.license.poll();
        phase("phím tắt, kéo thả file");
        self.handle_input(&ctx);
        self.run_demo(&ctx);

        phase("thanh công cụ");
        crate::toolbar::show(self, ui);
        phase("danh sách ảnh");
        crate::library::show(self, ui);
        phase("trang giấy");
        crate::canvas::show(self, ui);
        phase("hộp thoại in");
        crate::print_dialog::show(self, &ctx);
        crate::about::show(self, &ctx);
        crate::purchase::show(self, &ctx);
        phase("thông báo, kéo ảnh");
        self.draw_toast(&ctx);
        crate::library::draw_drag_preview(self, &ctx);
        // macOS keeps its native window frame, which already resizes.
        if !cfg!(target_os = "macos") {
            bpp_ui::widgets::window_resize_edges(ui);
        }

        let actions = std::mem::take(&mut self.actions);
        phase("thực hiện thao tác");
        for a in actions {
            self.apply(&ctx, a);
        }
        phase("đồng bộ thiết lập in");
        self.sync_print_settings(&ctx);
        crate::watchdog::frame_end();
        crate::startup::mark_running();
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        let printer = (!self.print.settings.printer.is_empty()).then(|| self.print.settings.printer.clone());
        let s = Settings {
            setup: self.doc.setup,
            default_mode: self.doc.default_mode,
            layout: Some(self.current_layout().clone()),
            printer,
            high_quality: self.print.settings.high_quality,
            color: self.print.settings.color,
            theme: self.theme_mode,
            lang: self.lang_choice,
        };
        eframe::set_value(storage, KEY, &s);
    }
}

/// HWND of the main window (so the printer driver dialog stays on top of the app).
fn window_handle(cc: &eframe::CreationContext<'_>) -> isize {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match cc.window_handle().map(|h| h.as_raw()) {
        Ok(RawWindowHandle::Win32(h)) => h.hwnd.get(),
        _ => 0,
    }
}

impl PageSetupExt for Document {
    fn set_orientation_landscape(&mut self) {
        self.setup = PageSetup { orientation: Orientation::Landscape, ..self.setup };
    }
}

trait PageSetupExt {
    fn set_orientation_landscape(&mut self);
}
