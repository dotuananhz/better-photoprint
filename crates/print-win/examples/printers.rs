//! Lists the printers this computer sees, with what each one reports for a paper
//! size: resolution, printable area, duplex, borderless and paper types.
//! With `--print`, also sends a one-page test job (a gray box filling the
//! printable area, with a 10 mm square in each corner of the photo area).
//!
//! cargo run -p bpp-print-win --example printers -- [A4|A5|A6|Letter|10x15|13x18] [--landscape] [--print [printer]]

use bpp_core::{Orientation, PaperSize, RectMm};
use bpp_print_win::{PrintItem, PrintSettings};
use std::sync::atomic::AtomicBool;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let paper = match args.iter().find(|a| !a.starts_with("--")).map(String::as_str) {
        Some("A3") => PaperSize::A3,
        Some("A5") => PaperSize::A5,
        Some("A6") => PaperSize::A6,
        Some("Letter") => PaperSize::Letter,
        Some("10x15") => PaperSize::Photo10x15,
        Some("13x18") => PaperSize::Photo13x18,
        _ => PaperSize::A4,
    };
    let orientation = if args.iter().any(|a| a == "--landscape") { Orientation::Landscape } else { Orientation::Portrait };
    let printers = bpp_print_win::list_printers().expect("list printers");
    if printers.is_empty() {
        println!("No printers.");
    }
    for p in &printers {
        let mut s = PrintSettings::new(&p.name, paper, orientation);
        let caps = bpp_print_win::capabilities(&s);
        println!("{} \"{}\"{}", p.name, p.label, if p.is_default { " (default)" } else { "" });
        println!("  {caps:?}");
        println!("  {} {orientation:?}: {:?}", paper.name(), bpp_print_win::page_metrics(&s));
        if caps.borderless {
            s.borderless = true;
            println!("  borderless: {:?}", bpp_print_win::page_metrics(&s));
        }
    }

    if let Some(i) = args.iter().position(|a| a == "--print") {
        let name = args.get(i + 1).cloned().or_else(|| printers.first().map(|p| p.name.clone())).expect("no printer");
        let s = PrintSettings::new(&name, paper, orientation);
        let m = bpp_print_win::page_metrics(&s).expect("page metrics");
        let gray = |r: RectMm, v: u8| PrintItem {
            dst: r,
            render: Box::new(move |w, h| Some(image::RgbImage::from_pixel(w, h, image::Rgb([v, v, v])))),
        };
        let p = m.printable;
        let mut page = vec![gray(p, 220)];
        for (x, y) in [(p.x, p.y), (p.right() - 10.0, p.y), (p.x, p.bottom() - 10.0), (p.right() - 10.0, p.bottom() - 10.0)] {
            page.push(gray(RectMm::new(x, y, 10.0, 10.0), 40));
        }
        bpp_print_win::print(&s, "Better PhotoPrint test", vec![page], &mut |i, n| println!("page {}/{n}", i + 1), &AtomicBool::new(false))
            .expect("print");
        println!("Sent to {name}.");
    }
}
