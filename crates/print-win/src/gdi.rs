//! Printing with Win32 GDI.
//!
//! Flow: DEVMODE (DocumentPropertiesW) -> CreateDCW -> GetDeviceCaps ->
//! StartDocW -> per page StartPage, StretchDIBits per photo, EndPage -> EndDoc.

use crate::{
    mm_to_device, render_pixels, Capabilities, PageMetrics, PrintError, PrintPage, PrintSettings,
    PrinterInfo,
};
use bpp_core::{tr, Orientation, PageSetup, RectMm};
use std::sync::atomic::{AtomicBool, Ordering};
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Graphics::Printing::*;
use windows::Win32::Storage::Xps::*;

/// Blocking error message box, usable before any window exists.
pub fn show_error_box(title: &str, text: &str) {
    use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK, MB_SETFOREGROUND};
    let (title, text) = (wide(title), wide(text));
    unsafe {
        MessageBoxW(None, PCWSTR(text.as_ptr()), PCWSTR(title.as_ptr()), MB_OK | MB_ICONERROR | MB_SETFOREGROUND);
    }
}

/// No Windows "has stopped working" dialog if this process crashes: the launcher
/// handles it, and the dialog would only delay the fallback.
pub fn suppress_crash_dialog() {
    use windows::Win32::System::Diagnostics::Debug::{SetErrorMode, SEM_FAILCRITICALERRORS, SEM_NOGPFAULTERRORBOX};
    unsafe {
        SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX);
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn from_wide(p: PWSTR) -> String {
    if p.is_null() {
        return String::new();
    }
    unsafe { p.to_string().unwrap_or_default() }
}

fn win_err(what: &str) -> PrintError {
    PrintError::Win32(format!("{what}: {}", windows::core::Error::from_thread()))
}

// ---- printers ---------------------------------------------------------------

pub fn list_printers() -> Result<Vec<PrinterInfo>, PrintError> {
    let flags = PRINTER_ENUM_LOCAL | PRINTER_ENUM_CONNECTIONS;
    let mut needed = 0u32;
    let mut count = 0u32;
    unsafe {
        // The first call only asks for the size; a "buffer too small" error is expected.
        let _ = EnumPrintersW(flags, PCWSTR::null(), 4, None, &mut needed, &mut count);
    }
    if needed == 0 {
        return Ok(Vec::new());
    }
    // Vec<u64> so the buffer is always aligned enough for PRINTER_INFO_4W.
    let mut buf = vec![0u64; (needed as usize).div_ceil(8)];
    let bytes = unsafe { std::slice::from_raw_parts_mut(buf.as_mut_ptr() as *mut u8, buf.len() * 8) };
    unsafe { EnumPrintersW(flags, PCWSTR::null(), 4, Some(bytes), &mut needed, &mut count) }
        .map_err(|e| PrintError::Win32(e.to_string()))?;
    let infos = unsafe { std::slice::from_raw_parts(buf.as_ptr() as *const PRINTER_INFO_4W, count as usize) };
    let default = default_printer();
    Ok(infos
        .iter()
        .map(|i| {
            let name = from_wide(i.pPrinterName);
            let is_default = default.as_deref() == Some(name.as_str());
            PrinterInfo { label: name.clone(), name, is_default }
        })
        .collect())
}

fn default_printer() -> Option<String> {
    let mut len = 0u32;
    unsafe {
        let _ = GetDefaultPrinterW(None, &mut len);
    }
    if len == 0 {
        return None;
    }
    let mut buf = vec![0u16; len as usize];
    let ok = unsafe { GetDefaultPrinterW(Some(PWSTR(buf.as_mut_ptr())), &mut len) };
    ok.as_bool().then(|| String::from_utf16_lossy(&buf[..(len as usize).saturating_sub(1)]))
}

pub fn capabilities(s: &PrintSettings) -> Capabilities {
    let name = wide(&s.printer);
    let duplex = unsafe { DeviceCapabilitiesW(PCWSTR(name.as_ptr()), PCWSTR::null(), DC_DUPLEX, None, None) };
    // Borderless and paper type are chosen in the driver's own dialog on Windows.
    Capabilities { duplex: duplex == 1, ..Default::default() }
}

// ---- DEVMODE --------------------------------------------------------------

/// 4-byte aligned DEVMODE buffer (DEVMODEW + the driver's private data).
struct DevMode {
    buf: Vec<u32>,
}

impl DevMode {
    fn with_len(bytes: usize) -> Self {
        Self { buf: vec![0u32; bytes.div_ceil(4).max(std::mem::size_of::<DEVMODEW>().div_ceil(4))] }
    }

    fn from_bytes(bytes: &[u8]) -> Self {
        let mut d = Self::with_len(bytes.len());
        let dst = unsafe { std::slice::from_raw_parts_mut(d.buf.as_mut_ptr() as *mut u8, bytes.len()) };
        dst.copy_from_slice(bytes);
        d
    }

    fn ptr(&self) -> *const DEVMODEW {
        self.buf.as_ptr() as *const DEVMODEW
    }

    fn ptr_mut(&mut self) -> *mut DEVMODEW {
        self.buf.as_mut_ptr() as *mut DEVMODEW
    }

    fn dm(&mut self) -> &mut DEVMODEW {
        unsafe { &mut *self.ptr_mut() }
    }

    fn total_len(&self) -> usize {
        let dm = unsafe { &*self.ptr() };
        dm.dmSize as usize + dm.dmDriverExtra as usize
    }

    fn to_bytes(&self) -> Vec<u8> {
        let len = self.total_len().min(self.buf.len() * 4);
        unsafe { std::slice::from_raw_parts(self.buf.as_ptr() as *const u8, len) }.to_vec()
    }
}

/// An open printer, closed when dropped.
struct Printer {
    handle: PRINTER_HANDLE,
    name: Vec<u16>,
}

impl Printer {
    fn open(name: &str) -> Result<Self, PrintError> {
        let wname = wide(name);
        let mut handle = PRINTER_HANDLE::default();
        unsafe { OpenPrinterW(PCWSTR(wname.as_ptr()), &mut handle, None) }
            .map_err(|e| PrintError::Win32(format!("OpenPrinter: {e}")))?;
        Ok(Self { handle, name: wname })
    }

    fn pname(&self) -> PCWSTR {
        PCWSTR(self.name.as_ptr())
    }

    fn devmode_len(&self) -> Result<usize, PrintError> {
        let n = unsafe { DocumentPropertiesW(None, self.handle, self.pname(), None, None, 0) };
        if n <= 0 {
            return Err(win_err("DocumentProperties"));
        }
        Ok(n as usize)
    }

    /// The printer's default DEVMODE, or `input` validated again by the driver.
    fn devmode(&self, input: Option<&DevMode>, hwnd: Option<HWND>, prompt: bool) -> Result<Option<DevMode>, PrintError> {
        let mut out = DevMode::with_len(self.devmode_len()?);
        let mut mode = DM_OUT_BUFFER.0;
        if input.is_some() {
            mode |= DM_IN_BUFFER.0;
        }
        if prompt {
            mode |= DM_IN_PROMPT.0;
        }
        let r = unsafe {
            DocumentPropertiesW(hwnd, self.handle, self.pname(), Some(out.ptr_mut()), input.map(|d| d.ptr()), mode)
        };
        // IDOK = 1, IDCANCEL = 2
        match r {
            r if r < 0 => Err(win_err("DocumentProperties")),
            2 if prompt => Ok(None),
            _ => Ok(Some(out)),
        }
    }
}

impl Drop for Printer {
    fn drop(&mut self) {
        unsafe {
            let _ = ClosePrinter(self.handle);
        }
    }
}

/// Complete DEVMODE for `s`: start from the driver settings (if any), overwrite
/// the fields the app manages, then let the driver validate it.
fn build_devmode(p: &Printer, s: &PrintSettings) -> Result<DevMode, PrintError> {
    let base = match &s.driver_devmode {
        Some(bytes) => p.devmode(Some(&DevMode::from_bytes(bytes)), None, false)?,
        None => p.devmode(None, None, false)?,
    }
    .ok_or_else(|| PrintError::Other(tr("Driver không trả về thiết lập", "The printer driver returned no settings").into()))?;
    let mut dm = base;
    {
        let d = dm.dm();
        let mut fields = d.dmFields;
        unsafe {
            let f = &mut d.Anonymous1.Anonymous1;
            f.dmOrientation = match s.orientation {
                Orientation::Portrait => DMORIENT_PORTRAIT as i16,
                Orientation::Landscape => DMORIENT_LANDSCAPE as i16,
            };
            fields |= DM_ORIENTATION;
            if !s.keep_driver_paper {
                match s.paper.dm_paper() {
                    Some(code) => {
                        f.dmPaperSize = code;
                        fields |= DM_PAPERSIZE;
                        fields = DEVMODE_FIELD_FLAGS(fields.0 & !(DM_PAPERLENGTH.0 | DM_PAPERWIDTH.0));
                    }
                    None => {
                        // Size without a standard code: give the dimensions, in units of 0.1 mm.
                        let (w, h) = s.paper.size_mm();
                        f.dmPaperSize = DMPAPER_USER as i16;
                        f.dmPaperWidth = (w * 10.0).round() as i16;
                        f.dmPaperLength = (h * 10.0).round() as i16;
                        fields |= DM_PAPERSIZE | DM_PAPERWIDTH | DM_PAPERLENGTH;
                    }
                }
            }
            f.dmCopies = s.copies.clamp(1, 999) as i16;
            fields |= DM_COPIES;
            if s.high_quality {
                f.dmPrintQuality = DMRES_HIGH as i16;
                fields |= DM_PRINTQUALITY;
            }
        }
        d.dmColor = if s.color { DMCOLOR_COLOR } else { DMCOLOR_MONOCHROME };
        fields |= DM_COLOR;
        d.dmDuplex = if s.duplex { DMDUP_VERTICAL } else { DMDUP_SIMPLEX };
        fields |= DM_DUPLEX;
        d.dmFields = fields;
    }
    p.devmode(Some(&dm), None, false)?
        .ok_or_else(|| PrintError::Other(tr("Driver từ chối thiết lập", "The printer driver rejected the settings").into()))
}

pub fn edit_driver_settings(hwnd: isize, s: &mut PrintSettings) -> Result<bool, PrintError> {
    let p = Printer::open(&s.printer)?;
    let current = build_devmode(&p, s)?;
    let hwnd = (hwnd != 0).then_some(HWND(hwnd as *mut core::ffi::c_void));
    let Some(edited) = p.devmode(Some(&current), hwnd, true)? else {
        return Ok(false);
    };
    s.driver_devmode = Some(edited.to_bytes());
    // If the user picked a driver paper size (e.g. "A4 borderless") with the same
    // dimensions as the app's paper size, keep that driver code.
    s.keep_driver_paper = false;
    if let Ok(m) = page_metrics_raw(&p, &edited) {
        let setup = PageSetup { paper: s.paper, orientation: s.orientation, ..Default::default() };
        let (w, h) = setup.page_size_mm();
        s.keep_driver_paper = (m.paper_w_mm - w).abs() < 3.0 && (m.paper_h_mm - h).abs() < 3.0;
    }
    Ok(true)
}

// ---- page geometry ---------------------------------------------------------

struct Dc(HDC);

impl Drop for Dc {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteDC(self.0);
        }
    }
}

fn create_dc(p: &Printer, dm: &DevMode) -> Result<Dc, PrintError> {
    let hdc = unsafe { CreateDCW(PCWSTR::null(), p.pname(), PCWSTR::null(), Some(dm.ptr())) };
    if hdc.is_invalid() {
        return Err(win_err("CreateDC"));
    }
    Ok(Dc(hdc))
}

struct RawMetrics {
    dpi_x: f32,
    dpi_y: f32,
    off_x: f32,
    off_y: f32,
    paper_w_mm: f32,
    paper_h_mm: f32,
    printable: RectMm,
}

fn metrics_of(hdc: HDC) -> RawMetrics {
    let cap = |i| unsafe { GetDeviceCaps(Some(hdc), i) } as f32;
    let dpi_x = cap(LOGPIXELSX).max(1.0);
    let dpi_y = cap(LOGPIXELSY).max(1.0);
    let to_mm_x = |px: f32| px / dpi_x * 25.4;
    let to_mm_y = |px: f32| px / dpi_y * 25.4;
    let off_x = cap(PHYSICALOFFSETX);
    let off_y = cap(PHYSICALOFFSETY);
    RawMetrics {
        dpi_x,
        dpi_y,
        off_x,
        off_y,
        paper_w_mm: to_mm_x(cap(PHYSICALWIDTH)),
        paper_h_mm: to_mm_y(cap(PHYSICALHEIGHT)),
        printable: RectMm::new(to_mm_x(off_x), to_mm_y(off_y), to_mm_x(cap(HORZRES)), to_mm_y(cap(VERTRES))),
    }
}

fn page_metrics_raw(p: &Printer, dm: &DevMode) -> Result<PageMetrics, PrintError> {
    let dc = create_dc(p, dm)?;
    let m = metrics_of(dc.0);
    Ok(PageMetrics {
        dpi_x: m.dpi_x,
        dpi_y: m.dpi_y,
        paper_w_mm: m.paper_w_mm,
        paper_h_mm: m.paper_h_mm,
        printable: m.printable,
    })
}

pub fn page_metrics(s: &PrintSettings) -> Result<PageMetrics, PrintError> {
    let p = Printer::open(&s.printer)?;
    let dm = build_devmode(&p, s)?;
    page_metrics_raw(&p, &dm)
}

// ---- in -------------------------------------------------------------------

pub fn print(
    s: &PrintSettings,
    job_name: &str,
    pages: Vec<PrintPage>,
    on_page: &mut dyn FnMut(usize, usize),
    cancel: &AtomicBool,
) -> Result<(), PrintError> {
    let p = Printer::open(&s.printer)?;
    let dm = build_devmode(&p, s)?;
    let dc = create_dc(&p, &dm)?;
    let hdc = dc.0;
    let m = metrics_of(hdc);
    log::info!(
        "In ra \"{}\": {}x{} DPI, giấy {:.1}x{:.1} mm, vùng in {:?}",
        s.printer, m.dpi_x, m.dpi_y, m.paper_w_mm, m.paper_h_mm, m.printable
    );

    let doc_name = wide(job_name);
    let info = DOCINFOW {
        cbSize: std::mem::size_of::<DOCINFOW>() as i32,
        lpszDocName: PCWSTR(doc_name.as_ptr()),
        ..Default::default()
    };
    if unsafe { StartDocW(hdc, &info) } <= 0 {
        return Err(win_err("StartDoc"));
    }

    let n = pages.len();
    let result = (|| {
        for (i, page) in pages.into_iter().enumerate() {
            if cancel.load(Ordering::Relaxed) {
                return Err(PrintError::Cancelled);
            }
            on_page(i, n);
            if unsafe { StartPage(hdc) } <= 0 {
                return Err(win_err("StartPage"));
            }
            unsafe {
                SetStretchBltMode(hdc, HALFTONE);
                let _ = SetBrushOrgEx(hdc, 0, 0, None);
            }
            for item in page {
                if cancel.load(Ordering::Relaxed) {
                    return Err(PrintError::Cancelled);
                }
                draw_item(hdc, &m, &item)?;
            }
            if unsafe { EndPage(hdc) } <= 0 {
                return Err(win_err("EndPage"));
            }
        }
        Ok(())
    })();

    match result {
        Ok(()) => {
            if unsafe { EndDoc(hdc) } <= 0 {
                return Err(win_err("EndDoc"));
            }
            Ok(())
        }
        Err(e) => {
            unsafe {
                AbortDoc(hdc);
            }
            Err(e)
        }
    }
}

fn draw_item(hdc: HDC, m: &RawMetrics, item: &crate::PrintItem) -> Result<(), PrintError> {
    let x0 = mm_to_device(item.dst.x, m.dpi_x, m.off_x);
    let y0 = mm_to_device(item.dst.y, m.dpi_y, m.off_y);
    let x1 = mm_to_device(item.dst.right(), m.dpi_x, m.off_x);
    let y1 = mm_to_device(item.dst.bottom(), m.dpi_y, m.off_y);
    let (dw, dh) = (x1 - x0, y1 - y0);
    if dw <= 0 || dh <= 0 {
        return Ok(());
    }
    let tw = render_pixels(item.dst.w, m.dpi_x).min(dw as u32);
    let th = render_pixels(item.dst.h, m.dpi_y).min(dh as u32);
    let Some(rgb) = (item.render)(tw, th) else {
        log::warn!("Không dựng được ảnh cho ô {:?}", item.dst);
        return Ok(());
    };
    let (w, h) = (rgb.width(), rgb.height());
    // 24-bit DIB: BGR order, each row padded to a multiple of 4 bytes.
    let stride = (w as usize * 3).div_ceil(4) * 4;
    let mut bits = vec![0u8; stride * h as usize];
    for (y, row) in rgb.rows().enumerate() {
        let line = &mut bits[y * stride..y * stride + w as usize * 3];
        for (px, out) in row.zip(line.as_chunks_mut::<3>().0) {
            out[0] = px.0[2];
            out[1] = px.0[1];
            out[2] = px.0[0];
        }
    }
    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w as i32,
            biHeight: -(h as i32), // negative = first row at the top
            biPlanes: 1,
            biBitCount: 24,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let r = unsafe {
        StretchDIBits(
            hdc,
            x0,
            y0,
            dw,
            dh,
            0,
            0,
            w as i32,
            h as i32,
            Some(bits.as_ptr() as *const core::ffi::c_void),
            &bmi,
            DIB_RGB_COLORS,
            SRCCOPY,
        )
    };
    if r == 0 {
        return Err(win_err("StretchDIBits"));
    }
    Ok(())
}
