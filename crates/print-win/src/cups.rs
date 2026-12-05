//! Printing on macOS through CUPS, the macOS printing system (libcups, part of macOS).
//!
//! The pages are drawn into a PDF at the sheet's exact size (see `pdf.rs`) and
//! sent to the printer with scaling turned off, so every photo comes out at the
//! size it has on screen. The printable area, borderless support and paper
//! types come from the printer itself (IPP / its PPD), through CUPS.
//!
//! For testing without a printer, set `BPP_PDF_PRINTER` to a folder: a
//! "PDF (thử nghiệm)" printer then appears and writes each job there as a PDF.

use crate::pdf::{PdfImage, PdfWriter};
use crate::{render_pixels, Capabilities, PageMetrics, PrintError, PrintItem, PrintPage, PrintSettings, PrinterInfo};
use bpp_core::{tr, Orientation, RectMm};
use image::imageops;
use std::ffi::{c_char, c_int, c_uint, c_void, CStr, CString};
use std::io::{self, Write};
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, Ordering};

// ---- libcups -----------------------------------------------------------------

#[repr(C)]
struct CupsOption {
    name: *mut c_char,
    value: *mut c_char,
}

#[repr(C)]
struct CupsDest {
    name: *mut c_char,
    instance: *mut c_char,
    is_default: c_int,
    num_options: c_int,
    options: *mut CupsOption,
}

/// `cups_size_t`: a paper size and its margins, in hundredths of a mm.
#[repr(C)]
struct CupsSize {
    media: [c_char; 128],
    width: c_int,
    length: c_int,
    bottom: c_int,
    left: c_int,
    right: c_int,
    top: c_int,
}

/// `http_t`, `cups_dinfo_t`, `ipp_attribute_t`: only used through pointers.
type Http = c_void;
type DInfo = c_void;
type IppAttr = c_void;

/// `CUPS_HTTP_DEFAULT`: the connection CUPS picks for the destination.
const HTTP_DEFAULT: *mut Http = null_mut();
const MEDIA_FLAGS_DEFAULT: c_uint = 0;
const MEDIA_FLAGS_BORDERLESS: c_uint = 1;
const HTTP_STATUS_CONTINUE: c_int = 100;
/// IPP status codes below this are successes.
const IPP_STATUS_ERROR_START: c_int = 0x0400;
const IPP_RES_PER_CM: c_int = 4;

#[link(name = "cups")]
extern "C" {
    fn cupsGetDests2(http: *mut Http, dests: *mut *mut CupsDest) -> c_int;
    fn cupsFreeDests(num_dests: c_int, dests: *mut CupsDest);
    fn cupsGetDest(name: *const c_char, instance: *const c_char, num_dests: c_int, dests: *mut CupsDest) -> *mut CupsDest;
    fn cupsGetOption(name: *const c_char, num_options: c_int, options: *mut CupsOption) -> *const c_char;
    fn cupsCopyDestInfo(http: *mut Http, dest: *mut CupsDest) -> *mut DInfo;
    fn cupsFreeDestInfo(dinfo: *mut DInfo);
    fn cupsCheckDestSupported(
        http: *mut Http,
        dest: *mut CupsDest,
        dinfo: *mut DInfo,
        option: *const c_char,
        value: *const c_char,
    ) -> c_int;
    fn cupsGetDestMediaBySize(
        http: *mut Http,
        dest: *mut CupsDest,
        dinfo: *mut DInfo,
        width: c_int,
        length: c_int,
        flags: c_uint,
        size: *mut CupsSize,
    ) -> c_int;
    fn cupsGetDestMediaDefault(
        http: *mut Http,
        dest: *mut CupsDest,
        dinfo: *mut DInfo,
        flags: c_uint,
        size: *mut CupsSize,
    ) -> c_int;
    fn cupsFindDestDefault(http: *mut Http, dest: *mut CupsDest, dinfo: *mut DInfo, option: *const c_char) -> *mut IppAttr;
    fn cupsFindDestSupported(http: *mut Http, dest: *mut CupsDest, dinfo: *mut DInfo, option: *const c_char) -> *mut IppAttr;
    fn cupsLocalizeDestValue(
        http: *mut Http,
        dest: *mut CupsDest,
        dinfo: *mut DInfo,
        option: *const c_char,
        value: *const c_char,
    ) -> *const c_char;
    fn ippGetCount(attr: *mut IppAttr) -> c_int;
    fn ippGetString(attr: *mut IppAttr, element: c_int, language: *mut *const c_char) -> *const c_char;
    fn ippGetResolution(attr: *mut IppAttr, element: c_int, yres: *mut c_int, units: *mut c_int) -> c_int;
    fn cupsAddOption(name: *const c_char, value: *const c_char, num_options: c_int, options: *mut *mut CupsOption) -> c_int;
    fn cupsFreeOptions(num_options: c_int, options: *mut CupsOption);
    fn cupsCreateDestJob(
        http: *mut Http,
        dest: *mut CupsDest,
        dinfo: *mut DInfo,
        job_id: *mut c_int,
        title: *const c_char,
        num_options: c_int,
        options: *mut CupsOption,
    ) -> c_int;
    fn cupsStartDestDocument(
        http: *mut Http,
        dest: *mut CupsDest,
        dinfo: *mut DInfo,
        job_id: c_int,
        docname: *const c_char,
        format: *const c_char,
        num_options: c_int,
        options: *mut CupsOption,
        last_document: c_int,
    ) -> c_int;
    fn cupsWriteRequestData(http: *mut Http, buffer: *const c_char, length: usize) -> c_int;
    fn cupsFinishDestDocument(http: *mut Http, dest: *mut CupsDest, dinfo: *mut DInfo) -> c_int;
    fn cupsCancelDestJob(http: *mut Http, dest: *mut CupsDest, job_id: c_int) -> c_int;
    fn cupsLastErrorString() -> *const c_char;
}

fn cstr(s: &str) -> CString {
    CString::new(s.replace('\0', "")).unwrap_or_default()
}

/// Copy a C string from CUPS (null gives `None`).
fn owned(p: *const c_char) -> Option<String> {
    (!p.is_null()).then(|| unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned())
}

fn last_error(what: &str) -> PrintError {
    let msg = owned(unsafe { cupsLastErrorString() }).unwrap_or_default();
    PrintError::Cups(if msg.is_empty() { what.to_string() } else { format!("{what}: {msg}") })
}

/// All destinations CUPS knows, freed on drop.
struct Dests {
    list: *mut CupsDest,
    count: c_int,
}

impl Dests {
    fn get() -> Self {
        let mut list = null_mut();
        let count = unsafe { cupsGetDests2(HTTP_DEFAULT, &mut list) };
        Self { list, count: count.max(0) }
    }

    fn iter(&self) -> impl Iterator<Item = &CupsDest> {
        let slice: &[CupsDest] =
            if self.list.is_null() { &[] } else { unsafe { std::slice::from_raw_parts(self.list, self.count as usize) } };
        slice.iter()
    }
}

impl Drop for Dests {
    fn drop(&mut self) {
        if !self.list.is_null() {
            unsafe { cupsFreeDests(self.count, self.list) };
        }
    }
}

/// One printer and what it supports. `dest` points into `dests`.
struct Printer {
    info: *mut DInfo,
    dest: *mut CupsDest,
    /// Owns `dest`; only held so it outlives it. Dropped after `info` is freed.
    _dests: Dests,
}

impl Printer {
    fn open(name: &str) -> Result<Self, PrintError> {
        let dests = Dests::get();
        let cname = cstr(name);
        let dest = unsafe { cupsGetDest(cname.as_ptr(), null(), dests.count, dests.list) };
        if dest.is_null() {
            return Err(PrintError::NoPrinter);
        }
        let info = unsafe { cupsCopyDestInfo(HTTP_DEFAULT, dest) };
        if info.is_null() {
            return Err(last_error(&bpp_core::trf!("không kết nối được máy in \"{name}\"", "could not connect to printer \"{name}\"")));
        }
        Ok(Self { info, dest, _dests: dests })
    }

    fn supports(&self, option: &str, value: &str) -> bool {
        let (o, v) = (cstr(option), cstr(value));
        unsafe { cupsCheckDestSupported(HTTP_DEFAULT, self.dest, self.info, o.as_ptr(), v.as_ptr()) != 0 }
    }

    fn media_by_size(&self, w_mm: f32, h_mm: f32, flags: c_uint) -> Option<CupsSize> {
        let mut size: CupsSize = unsafe { std::mem::zeroed() };
        let (w, h) = ((w_mm * 100.0).round() as c_int, (h_mm * 100.0).round() as c_int);
        let ok = unsafe { cupsGetDestMediaBySize(HTTP_DEFAULT, self.dest, self.info, w, h, flags, &mut size) };
        (ok != 0).then_some(size)
    }

    fn media_default(&self) -> Option<CupsSize> {
        let mut size: CupsSize = unsafe { std::mem::zeroed() };
        let ok = unsafe { cupsGetDestMediaDefault(HTTP_DEFAULT, self.dest, self.info, MEDIA_FLAGS_DEFAULT, &mut size) };
        (ok != 0).then_some(size)
    }

    /// The printer's resolution in DPI: its default, or with `best` the highest it offers.
    fn resolution(&self, best: bool) -> Option<f32> {
        let opt = cstr("printer-resolution");
        let attr = unsafe {
            if best {
                cupsFindDestSupported(HTTP_DEFAULT, self.dest, self.info, opt.as_ptr())
            } else {
                cupsFindDestDefault(HTTP_DEFAULT, self.dest, self.info, opt.as_ptr())
            }
        };
        if attr.is_null() {
            return None;
        }
        let count = unsafe { ippGetCount(attr) };
        (0..count)
            .map(|i| {
                let (mut y, mut units) = (0, 0);
                let x = unsafe { ippGetResolution(attr, i, &mut y, &mut units) };
                let dpi = x.min(y) as f32;
                if units == IPP_RES_PER_CM { dpi * 2.54 } else { dpi }
            })
            .filter(|&d| d > 0.0)
            .reduce(f32::max)
    }

    fn media_types(&self) -> Vec<(String, String)> {
        let opt = cstr("media-type");
        let attr = unsafe { cupsFindDestSupported(HTTP_DEFAULT, self.dest, self.info, opt.as_ptr()) };
        if attr.is_null() {
            return Vec::new();
        }
        let count = unsafe { ippGetCount(attr) };
        (0..count)
            .filter_map(|i| {
                let value = unsafe { ippGetString(attr, i, null_mut()) };
                let key = owned(value)?;
                let label = media_type_label(&key)
                    .map(str::to_string)
                    .or_else(|| {
                        // The printer's own name for it (often in English), when it has one.
                        let l = unsafe { cupsLocalizeDestValue(HTTP_DEFAULT, self.dest, self.info, opt.as_ptr(), value) };
                        owned(l).filter(|l| !l.is_empty() && *l != key)
                    })
                    .unwrap_or_else(|| key.clone());
                Some((key, label))
            })
            .collect()
    }
}

impl Drop for Printer {
    fn drop(&mut self) {
        unsafe { cupsFreeDestInfo(self.info) };
        // `dests` (which owns `dest`) is dropped after this.
    }
}

/// CUPS job options, freed on drop.
struct Options {
    list: *mut CupsOption,
    count: c_int,
}

impl Options {
    fn new() -> Self {
        Self { list: null_mut(), count: 0 }
    }

    fn add(&mut self, name: &str, value: &str) {
        let (n, v) = (cstr(name), cstr(value));
        self.count = unsafe { cupsAddOption(n.as_ptr(), v.as_ptr(), self.count, &mut self.list) };
    }
}

impl Drop for Options {
    fn drop(&mut self) {
        if !self.list.is_null() {
            unsafe { cupsFreeOptions(self.count, self.list) };
        }
    }
}

/// Names of the standard IPP paper types (PWG 5100.7), in the UI language.
fn media_type_label(key: &str) -> Option<&'static str> {
    Some(match key {
        "auto" => tr("Tự động", "Automatic"),
        "stationery" => tr("Giấy thường", "Plain paper"),
        "stationery-heavyweight" => tr("Giấy thường loại dày", "Heavyweight plain paper"),
        "stationery-lightweight" => tr("Giấy thường loại mỏng", "Lightweight plain paper"),
        "stationery-letterhead" => tr("Giấy tiêu đề", "Letterhead"),
        "stationery-coated" => tr("Giấy tráng phủ", "Coated paper"),
        "stationery-inkjet" => tr("Giấy in phun", "Inkjet paper"),
        "stationery-recycled" => tr("Giấy tái chế", "Recycled paper"),
        "cardstock" => tr("Giấy bìa", "Cardstock"),
        "envelope" => tr("Phong bì", "Envelope"),
        "labels" => tr("Giấy nhãn dán", "Labels"),
        "transparency" => tr("Phim trong", "Transparency"),
        "photographic" => tr("Giấy ảnh", "Photo paper"),
        "photographic-glossy" => tr("Giấy ảnh bóng", "Glossy photo paper"),
        "photographic-high-gloss" => tr("Giấy ảnh siêu bóng", "High-gloss photo paper"),
        "photographic-semi-gloss" => tr("Giấy ảnh bán bóng", "Semi-gloss photo paper"),
        "photographic-satin" => tr("Giấy ảnh lụa (satin)", "Satin photo paper"),
        "photographic-matte" => tr("Giấy ảnh mờ", "Matte photo paper"),
        "photographic-film" => tr("Phim ảnh", "Photo film"),
        "other" => tr("Loại khác", "Other"),
        _ => return None,
    })
}

// ---- the sheet -----------------------------------------------------------------

/// The sheet the printer will use: portrait size and margins in mm.
#[derive(Clone, Debug, PartialEq)]
struct Sheet {
    w: f32,
    h: f32,
    left: f32,
    right: f32,
    top: f32,
    bottom: f32,
    dpi: f32,
}

impl Sheet {
    fn from_size(size: &CupsSize, dpi: f32) -> Self {
        let mm = |v: c_int| v.max(0) as f32 / 100.0;
        Self {
            w: mm(size.width),
            h: mm(size.length),
            left: mm(size.left),
            right: mm(size.right),
            top: mm(size.top),
            bottom: mm(size.bottom),
            dpi,
        }
    }

    fn is_borderless(&self) -> bool {
        self.left + self.right + self.top + self.bottom < 0.01
    }

    /// The page as the user lays it out. A landscape page lies on the sheet with
    /// its top along the sheet's left edge (as `pdf.rs` draws it).
    fn metrics(&self, orientation: Orientation) -> PageMetrics {
        let (paper_w_mm, paper_h_mm, printable) = match orientation {
            Orientation::Portrait => {
                (self.w, self.h, RectMm::new(self.left, self.top, self.w - self.left - self.right, self.h - self.top - self.bottom))
            }
            Orientation::Landscape => (
                self.h,
                self.w,
                RectMm::new(self.bottom, self.left, self.h - self.bottom - self.top, self.w - self.left - self.right),
            ),
        };
        PageMetrics { dpi_x: self.dpi, dpi_y: self.dpi, paper_w_mm, paper_h_mm, printable }
    }
}

/// Fallback when the printer reports nothing: 300 DPI, 600 for high quality.
fn default_dpi(high_quality: bool) -> f32 {
    if high_quality { 600.0 } else { 300.0 }
}

/// The sheet for these settings on a real printer.
fn sheet(p: &Printer, s: &PrintSettings) -> Sheet {
    let (w, h) = s.paper.size_mm();
    let dpi = p.resolution(s.high_quality).unwrap_or_else(|| default_dpi(s.high_quality));
    let borderless = s.borderless.then(|| p.media_by_size(w, h, MEDIA_FLAGS_BORDERLESS)).flatten();
    if let Some(size) = borderless.or_else(|| p.media_by_size(w, h, MEDIA_FLAGS_DEFAULT)) {
        return Sheet::from_size(&size, dpi);
    }
    // The printer does not list this paper size: use it anyway, with the margins
    // of the printer's default paper (or a safe guess).
    log::warn!("\"{}\" không có khổ {} trong danh sách, dùng lề mặc định", s.printer, s.paper.name());
    let m = p.media_default().map(|d| Sheet::from_size(&d, dpi));
    let pick = |f: fn(&Sheet) -> f32| m.as_ref().map(f).unwrap_or(5.0);
    Sheet { w, h, left: pick(|m| m.left), right: pick(|m| m.right), top: pick(|m| m.top), bottom: pick(|m| m.bottom), dpi }
}

// ---- the PDF test printer ------------------------------------------------------

const PDF_PRINTER: &str = "PDF (test)";
const PDF_PRINTER_ENV: &str = "BPP_PDF_PRINTER";

fn pdf_printer_dir(name: &str) -> Option<PathBuf> {
    (name == PDF_PRINTER).then(|| std::env::var_os(PDF_PRINTER_ENV).map(PathBuf::from)).flatten()
}

fn pdf_printer_sheet(s: &PrintSettings) -> Sheet {
    let (w, h) = s.paper.size_mm();
    let m = if s.borderless { 0.0 } else { 4.0 };
    Sheet { w, h, left: m, right: m, top: m, bottom: m, dpi: default_dpi(s.high_quality) }
}

// ---- backend API -----------------------------------------------------------------

/// A message box, shown with AppleScript so it works before (or without) a window.
pub fn show_error_box(title: &str, text: &str) {
    eprintln!("{title}: {text}");
    let script = "on run argv\ndisplay alert (item 1 of argv) message (item 2 of argv) as critical\nend run";
    let _ = std::process::Command::new("osascript").args(["-e", script, title, text]).status();
}

pub fn suppress_crash_dialog() {}

pub fn list_printers() -> Result<Vec<PrinterInfo>, PrintError> {
    let dests = Dests::get();
    let key = cstr("printer-info");
    let mut out: Vec<PrinterInfo> = dests
        .iter()
        // Instances (`printer/instance`) are saved option sets of the same printer.
        .filter(|d| d.instance.is_null())
        .filter_map(|d| {
            let name = owned(d.name)?;
            let label = owned(unsafe { cupsGetOption(key.as_ptr(), d.num_options, d.options) })
                .filter(|l| !l.trim().is_empty())
                .unwrap_or_else(|| name.replace('_', " "));
            Some(PrinterInfo { name, label, is_default: d.is_default != 0 })
        })
        .collect();
    if std::env::var_os(PDF_PRINTER_ENV).is_some() {
        out.push(PrinterInfo { name: PDF_PRINTER.into(), label: PDF_PRINTER.into(), is_default: out.is_empty() });
    }
    Ok(out)
}

pub fn capabilities(s: &PrintSettings) -> Capabilities {
    if pdf_printer_dir(&s.printer).is_some() {
        let types = [("stationery", tr("Giấy thường", "Plain paper")), ("photographic-glossy", tr("Giấy ảnh bóng", "Glossy photo paper"))];
        return Capabilities {
            duplex: true,
            borderless: true,
            media_types: types.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
        };
    }
    let Ok(p) = Printer::open(&s.printer) else { return Capabilities::default() };
    let (w, h) = s.paper.size_mm();
    Capabilities {
        duplex: p.supports("sides", "two-sided-long-edge"),
        borderless: p
            .media_by_size(w, h, MEDIA_FLAGS_BORDERLESS)
            .is_some_and(|size| Sheet::from_size(&size, 0.0).is_borderless()),
        media_types: p.media_types(),
    }
}

pub fn page_metrics(s: &PrintSettings) -> Result<PageMetrics, PrintError> {
    let sheet = match pdf_printer_dir(&s.printer) {
        Some(_) => pdf_printer_sheet(s),
        None => sheet(&Printer::open(&s.printer)?, s),
    };
    Ok(sheet.metrics(s.orientation))
}

/// macOS has no separate driver dialog: paper type and borderless are in the app's print dialog.
pub fn edit_driver_settings(_hwnd: isize, _s: &mut PrintSettings) -> Result<bool, PrintError> {
    Ok(false)
}

pub fn print(
    s: &PrintSettings,
    job_name: &str,
    pages: Vec<PrintPage>,
    on_page: &mut dyn FnMut(usize, usize),
    cancel: &AtomicBool,
) -> Result<(), PrintError> {
    if let Some(dir) = pdf_printer_dir(&s.printer) {
        std::fs::create_dir_all(&dir).map_err(|e| PrintError::Other(e.to_string()))?;
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let path = dir.join(format!("{}-{stamp}.pdf", job_name.replace(['/', ':'], "-")));
        let file = std::io::BufWriter::new(std::fs::File::create(&path).map_err(|e| PrintError::Other(e.to_string()))?);
        write_pdf(file, &pdf_printer_sheet(s), s, pages, on_page, cancel)?;
        log::info!("Đã ghi {}", path.display());
        return Ok(());
    }

    let p = Printer::open(&s.printer)?;
    let sheet = sheet(&p, s);
    log::info!("In ra \"{}\": {} DPI, {sheet:?}", s.printer, sheet.dpi);

    let mut opts = Options::new();
    opts.add("copies", &s.copies.clamp(1, 999).to_string());
    // The PDF is already the exact size of the sheet: never scale it.
    opts.add("print-scaling", "none");
    opts.add("print-color-mode", if s.color { "color" } else { "monochrome" });
    opts.add("print-quality", if s.high_quality { "5" } else { "4" });
    if s.duplex {
        opts.add("sides", "two-sided-long-edge");
    }
    // The paper size and margins (zero margins = borderless), and the paper type.
    let hmm = |mm: f32| (mm * 100.0).round() as i64;
    let mut col = format!(
        "{{media-size={{x-dimension={} y-dimension={}}} media-top-margin={} media-bottom-margin={} media-left-margin={} media-right-margin={}",
        hmm(sheet.w),
        hmm(sheet.h),
        hmm(sheet.top),
        hmm(sheet.bottom),
        hmm(sheet.left),
        hmm(sheet.right)
    );
    if let Some(t) = s.media_type.as_deref().filter(|t| !t.is_empty() && !t.contains(['{', '}', ' '])) {
        col.push_str(&format!(" media-type={t}"));
    }
    col.push('}');
    opts.add("media-col", &col);

    let title = cstr(job_name);
    let mut job_id: c_int = 0;
    let status =
        unsafe { cupsCreateDestJob(HTTP_DEFAULT, p.dest, p.info, &mut job_id, title.as_ptr(), opts.count, opts.list) };
    if status >= IPP_STATUS_ERROR_START || job_id <= 0 {
        return Err(last_error(tr("không tạo được lệnh in", "could not create the print job")));
    }
    let format = cstr("application/pdf");
    let http =
        unsafe { cupsStartDestDocument(HTTP_DEFAULT, p.dest, p.info, job_id, title.as_ptr(), format.as_ptr(), 0, null_mut(), 1) };
    if http != HTTP_STATUS_CONTINUE {
        unsafe { cupsCancelDestJob(HTTP_DEFAULT, p.dest, job_id) };
        return Err(last_error(tr("không gửi được tài liệu tới máy in", "could not send the document to the printer")));
    }

    let written = write_pdf(RequestWriter, &sheet, s, pages, on_page, cancel);
    let finished = unsafe { cupsFinishDestDocument(HTTP_DEFAULT, p.dest, p.info) };
    match written {
        Err(e) => {
            unsafe { cupsCancelDestJob(HTTP_DEFAULT, p.dest, job_id) };
            Err(e)
        }
        Ok(()) if finished >= IPP_STATUS_ERROR_START => Err(last_error(tr("máy in không nhận lệnh in", "the printer rejected the print job"))),
        Ok(()) => {
            log::info!("Đã gửi lệnh in #{job_id} tới \"{}\"", s.printer);
            Ok(())
        }
    }
}

/// Streams the document to CUPS (the request started by `cupsStartDestDocument`).
struct RequestWriter;

impl Write for RequestWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let status = unsafe { cupsWriteRequestData(HTTP_DEFAULT, buf.as_ptr() as *const c_char, buf.len()) };
        if status != HTTP_STATUS_CONTINUE {
            return Err(io::Error::other(owned(unsafe { cupsLastErrorString() }).unwrap_or_else(|| "CUPS".into())));
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Render every page and write the PDF to `out`.
fn write_pdf(
    out: impl Write,
    sheet: &Sheet,
    s: &PrintSettings,
    pages: Vec<PrintPage>,
    on_page: &mut dyn FnMut(usize, usize),
    cancel: &AtomicBool,
) -> Result<(), PrintError> {
    let io_err = |e: io::Error| PrintError::Cups(e.to_string());
    // Large writes: cupsWriteRequestData sends each one as a chunk.
    let mut pdf = PdfWriter::new(io::BufWriter::with_capacity(1 << 16, out)).map_err(io_err)?;
    let m = sheet.metrics(s.orientation);
    let landscape = s.orientation == Orientation::Landscape;
    let n = pages.len();
    for (i, page) in pages.into_iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            return Err(PrintError::Cancelled);
        }
        on_page(i, n);
        let mut images = Vec::new();
        for item in page {
            if cancel.load(Ordering::Relaxed) {
                return Err(PrintError::Cancelled);
            }
            if let Some(img) = render_item(&item, &m).map_err(io_err)? {
                images.push(img);
            }
        }
        pdf.page((sheet.w, sheet.h), landscape, &images).map_err(io_err)?;
    }
    pdf.finish().map_err(io_err)?.flush().map_err(io_err)
}

/// Render one photo at the printer's resolution, keeping only the part inside
/// the printable area (the rest would not reach the paper anyway).
fn render_item(item: &PrintItem, m: &PageMetrics) -> io::Result<Option<PdfImage>> {
    let Some(vis) = item.dst.intersect(&m.printable) else { return Ok(None) };
    let (w, h) = (render_pixels(item.dst.w, m.dpi_x), render_pixels(item.dst.h, m.dpi_y));
    let Some(bmp) = (item.render)(w, h) else {
        log::warn!("Không dựng được ảnh cho ô {:?}", item.dst);
        return Ok(None);
    };
    let (sx, sy) = (bmp.width() as f32 / item.dst.w, bmp.height() as f32 / item.dst.h);
    let x0 = (((vis.x - item.dst.x) * sx).round() as u32).min(bmp.width() - 1);
    let y0 = (((vis.y - item.dst.y) * sy).round() as u32).min(bmp.height() - 1);
    let x1 = (((vis.right() - item.dst.x) * sx).round() as u32).clamp(x0 + 1, bmp.width());
    let y1 = (((vis.bottom() - item.dst.y) * sy).round() as u32).clamp(y0 + 1, bmp.height());
    let part = if (x0, y0, x1, y1) == (0, 0, bmp.width(), bmp.height()) {
        bmp
    } else {
        imageops::crop_imm(&bmp, x0, y0, x1 - x0, y1 - y0).to_image()
    };
    PdfImage::from_rgb(vis, &part).map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn landscape_margins_follow_the_rotation() {
        let s = Sheet { w: 210.0, h: 297.0, left: 3.0, right: 4.0, top: 5.0, bottom: 12.0, dpi: 600.0 };
        let p = s.metrics(Orientation::Portrait);
        assert_eq!((p.paper_w_mm, p.paper_h_mm), (210.0, 297.0));
        assert_eq!(p.printable, RectMm::new(3.0, 5.0, 203.0, 280.0));
        // Landscape: top of the page = left edge of the sheet, left of the page = bottom of the sheet.
        let l = s.metrics(Orientation::Landscape);
        assert_eq!((l.paper_w_mm, l.paper_h_mm), (297.0, 210.0));
        assert_eq!(l.printable, RectMm::new(12.0, 3.0, 280.0, 203.0));
    }
}
