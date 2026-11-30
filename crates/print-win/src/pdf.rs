//! A minimal PDF writer for print jobs: each page is one sheet of paper with
//! JPEG photos placed at exact positions in mm, so the printer prints them at
//! their true size (the job is sent with `print-scaling=none`).
//!
//! Pages are always written in the paper's portrait shape. A landscape page is
//! drawn rotated onto it, so the layout never depends on how a driver would
//! rotate it: the top of a landscape page lies along the left edge of the sheet.

use bpp_core::RectMm;
use image::RgbImage;
use std::io::{self, Write};

const PT_PER_MM: f32 = 72.0 / 25.4;
/// JPEG quality of the photos inside the PDF: visually lossless for prints.
const JPEG_QUALITY: u8 = 95;

/// A photo on a page: where it goes (mm, from the top-left of the page as the
/// user sees it) and its pixels.
pub struct PdfImage {
    pub rect: RectMm,
    pub jpeg: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

impl PdfImage {
    pub fn from_rgb(rect: RectMm, img: &RgbImage) -> io::Result<Self> {
        let mut jpeg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, JPEG_QUALITY)
            .encode_image(img)
            .map_err(io::Error::other)?;
        Ok(Self { rect, jpeg, width: img.width(), height: img.height() })
    }
}

/// Writes a PDF to `out` page by page, so a long job never sits in memory.
pub struct PdfWriter<W: Write> {
    out: W,
    pos: usize,
    /// Byte offset of each object; index = object number - 1.
    offsets: Vec<usize>,
    pages: Vec<u32>,
}

/// Object numbers fixed at the start: the catalog and the page tree.
const CATALOG: u32 = 1;
const PAGES: u32 = 2;

impl<W: Write> PdfWriter<W> {
    pub fn new(out: W) -> io::Result<Self> {
        let mut w = Self { out, pos: 0, offsets: vec![0, 0], pages: Vec::new() };
        // The binary comment marks the file as binary for transfer tools.
        w.raw(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n")?;
        Ok(w)
    }

    fn raw(&mut self, b: &[u8]) -> io::Result<()> {
        self.out.write_all(b)?;
        self.pos += b.len();
        Ok(())
    }

    fn alloc(&mut self) -> u32 {
        self.offsets.push(0);
        self.offsets.len() as u32
    }

    fn begin(&mut self, id: u32) -> io::Result<()> {
        self.offsets[id as usize - 1] = self.pos;
        self.raw(format!("{id} 0 obj\n").as_bytes())
    }

    fn stream(&mut self, id: u32, dict: &str, data: &[u8]) -> io::Result<()> {
        self.begin(id)?;
        self.raw(format!("<< {dict} /Length {} >>\nstream\n", data.len()).as_bytes())?;
        self.raw(data)?;
        self.raw(b"\nendstream\nendobj\n")
    }

    /// Add one page. `paper_mm` is the sheet in portrait (width < height);
    /// `landscape` says the page is laid out on its side.
    pub fn page(&mut self, paper_mm: (f32, f32), landscape: bool, images: &[PdfImage]) -> io::Result<()> {
        let (sw, sh) = (paper_mm.0 * PT_PER_MM, paper_mm.1 * PT_PER_MM);
        // Height of the page as laid out, for flipping y (PDF's origin is bottom-left).
        let logical_h = if landscape { paper_mm.0 } else { paper_mm.1 };
        let mut content = String::new();
        if landscape {
            // (u, v) on the landscape page -> (sw - v, u) on the portrait sheet.
            content.push_str(&format!("0 1 -1 0 {} 0 cm\n", num(sw)));
        }
        let mut xobjects = String::new();
        let mut ids = Vec::new();
        for (i, img) in images.iter().enumerate() {
            let r = img.rect;
            let (x, y) = (r.x * PT_PER_MM, (logical_h - r.y - r.h) * PT_PER_MM);
            let (w, h) = (r.w * PT_PER_MM, r.h * PT_PER_MM);
            content.push_str(&format!("q {} 0 0 {} {} {} cm /Im{i} Do Q\n", num(w), num(h), num(x), num(y)));
            let id = self.alloc();
            xobjects.push_str(&format!("/Im{i} {id} 0 R "));
            ids.push(id);
        }
        for (img, &id) in images.iter().zip(&ids) {
            let dict = format!(
                "/Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode",
                img.width, img.height
            );
            self.stream(id, &dict, &img.jpeg)?;
        }
        let content_id = self.alloc();
        self.stream(content_id, "", content.as_bytes())?;
        let page_id = self.alloc();
        self.begin(page_id)?;
        self.raw(
            format!(
                "<< /Type /Page /Parent {PAGES} 0 R /MediaBox [0 0 {} {}] /Resources << /XObject << {xobjects}>> >> /Contents {content_id} 0 R >>\nendobj\n",
                num(sw),
                num(sh)
            )
            .as_bytes(),
        )?;
        self.pages.push(page_id);
        Ok(())
    }

    /// Write the page tree, catalog and cross-reference table.
    pub fn finish(mut self) -> io::Result<W> {
        let kids: String = self.pages.iter().map(|id| format!("{id} 0 R ")).collect();
        self.begin(PAGES)?;
        self.raw(format!("<< /Type /Pages /Kids [{kids}] /Count {} >>\nendobj\n", self.pages.len()).as_bytes())?;
        self.begin(CATALOG)?;
        self.raw(format!("<< /Type /Catalog /Pages {PAGES} 0 R >>\nendobj\n").as_bytes())?;
        let xref = self.pos;
        let mut table = format!("xref\n0 {}\n0000000000 65535 f \n", self.offsets.len() + 1);
        for off in &self.offsets {
            table.push_str(&format!("{off:010} 00000 n \n"));
        }
        table.push_str(&format!(
            "trailer\n<< /Size {} /Root {CATALOG} 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            self.offsets.len() + 1
        ));
        self.raw(table.as_bytes())?;
        self.out.flush()?;
        Ok(self.out)
    }
}

/// A number for PDF content: three decimals, no exponent.
fn num(v: f32) -> String {
    let s = format!("{v:.3}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.into() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tiny() -> PdfImage {
        PdfImage::from_rgb(RectMm::new(10.0, 20.0, 50.0, 30.0), &RgbImage::from_pixel(4, 3, image::Rgb([200, 10, 10]))).unwrap()
    }

    #[test]
    fn writes_a_valid_structure() {
        let mut w = PdfWriter::new(Vec::new()).unwrap();
        w.page((210.0, 297.0), false, &[tiny()]).unwrap();
        w.page((210.0, 297.0), true, &[tiny(), tiny()]).unwrap();
        let pdf = w.finish().unwrap();
        let text = String::from_utf8_lossy(&pdf);
        assert!(text.starts_with("%PDF-1.4"));
        assert!(text.contains("/Count 2"));
        // A4 portrait sheet for both pages.
        assert_eq!(text.matches("/MediaBox [0 0 595.276 841.89]").count(), 2);
        // Portrait: 10 mm from the left, 297 - 20 - 30 = 247 mm from the bottom.
        assert!(text.contains("q 141.732 0 0 85.039 28.346 700.157 cm /Im0 Do Q"));
        // Landscape pages are rotated onto the sheet.
        assert!(text.contains("0 1 -1 0 595.276 0 cm"));

        // Every xref entry points at the start of its object.
        // (Offsets are in bytes: look at the raw bytes, not the lossy text.)
        let start: usize = text.rsplit("startxref\n").next().unwrap().lines().next().unwrap().parse().unwrap();
        assert!(pdf[start..].starts_with(b"xref"));
        let tail = std::str::from_utf8(&pdf[start..]).unwrap();
        let entries: Vec<&str> = tail.lines().skip(3).take_while(|l| l.ends_with(" n ")).collect();
        assert_eq!(entries.len(), 2 + 2 * 2 + 3);
        for (i, line) in entries.iter().enumerate() {
            let off: usize = line[..10].parse().unwrap();
            assert!(pdf[off..].starts_with(format!("{} 0 obj", i + 1).as_bytes()), "object {}", i + 1);
        }
    }

    #[test]
    fn numbers() {
        assert_eq!(num(12.0), "12");
        assert_eq!(num(0.5), "0.5");
        assert_eq!(num(-0.0001), "0");
    }
}
