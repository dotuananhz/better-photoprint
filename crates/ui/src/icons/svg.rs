//! Minimal SVG reader for stroke icons (Lucide style): `path`, `line`, `rect`,
//! `circle`, `ellipse`, `polyline`, `polygon` on a 24 × 24 grid, stroked with
//! `currentColor`. No fills, gradients or transforms.

use tiny_skia as sk;

/// Read the shapes of an SVG into a tiny-skia path (viewBox coordinates).
pub fn parse(src: &str) -> Result<Vec<sk::Path>, String> {
    let mut out = Vec::new();
    let mut rest = src;
    while let Some(start) = rest.find('<') {
        rest = &rest[start + 1..];
        let end = rest.find('>').ok_or("thẻ chưa đóng")?;
        let tag = &rest[..end];
        rest = &rest[end + 1..];
        if tag.starts_with('!') || tag.starts_with('/') || tag.starts_with('?') {
            continue;
        }
        let name = tag.split(|c: char| c.is_whitespace() || c == '/').next().unwrap_or("");
        // Non-drawing elements (metadata, title, defs…): skip them and everything inside.
        // Some file-copy tools inject <metadata> into SVGs, so this must cope with it.
        if matches!(name, "metadata" | "title" | "desc" | "defs" | "style" | "script") {
            if !tag.ends_with('/') {
                let close = format!("</{name}");
                match rest.find(&close) {
                    Some(i) => rest = &rest[i..],
                    None => break,
                }
            }
            continue;
        }
        let a = |k: &str| attr(tag, k);
        let n = |k: &str| a(k).and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
        let mut pb = sk::PathBuilder::new();
        match name {
            "svg" | "g" => continue,
            "path" => path_data(&mut pb, a("d").ok_or("path thiếu d")?)?,
            "line" => {
                pb.move_to(n("x1"), n("y1"));
                pb.line_to(n("x2"), n("y2"));
            }
            "circle" => {
                if let Some(c) = sk::PathBuilder::from_circle(n("cx"), n("cy"), n("r")) {
                    out.push(c);
                }
                continue;
            }
            "ellipse" => {
                if let Some(r) = sk::Rect::from_xywh(n("cx") - n("rx"), n("cy") - n("ry"), 2.0 * n("rx"), 2.0 * n("ry")) {
                    if let Some(p) = sk::PathBuilder::from_oval(r) {
                        out.push(p);
                    }
                }
                continue;
            }
            "rect" => {
                let (x, y, w, h) = (n("x"), n("y"), n("width"), n("height"));
                let rx = a("rx").or(a("ry")).and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0).min(w / 2.0).min(h / 2.0);
                rounded_rect(&mut pb, x, y, w, h, rx);
            }
            "polyline" | "polygon" => {
                let nums = numbers(a("points").unwrap_or(""));
                for (i, xy) in nums.as_chunks::<2>().0.iter().enumerate() {
                    if i == 0 {
                        pb.move_to(xy[0], xy[1]);
                    } else {
                        pb.line_to(xy[0], xy[1]);
                    }
                }
                if name == "polygon" {
                    pb.close();
                }
            }
            other => {
                log::debug!("bỏ qua thẻ SVG <{other}>");
                continue;
            }
        }
        if let Some(p) = pb.finish() {
            out.push(p);
        }
    }
    Ok(out)
}

fn attr<'a>(tag: &'a str, key: &str) -> Option<&'a str> {
    let mut search = tag;
    loop {
        let i = search.find(key)?;
        let before = search[..i].chars().last();
        let after = &search[i + key.len()..];
        if before.is_some_and(|c| c.is_whitespace()) && after.trim_start().starts_with('=') {
            let v = after.trim_start()[1..].trim_start();
            let q = v.chars().next()?;
            let v = &v[1..];
            return v.find(q).map(|e| &v[..e]);
        }
        search = after;
    }
}

fn numbers(s: &str) -> Vec<f32> {
    let mut out = Vec::new();
    let mut tok = Tokens::new(s);
    while let Some(v) = tok.number() {
        out.push(v);
    }
    out
}

fn rounded_rect(pb: &mut sk::PathBuilder, x: f32, y: f32, w: f32, h: f32, r: f32) {
    if r <= 0.0 {
        pb.move_to(x, y);
        pb.line_to(x + w, y);
        pb.line_to(x + w, y + h);
        pb.line_to(x, y + h);
        pb.close();
        return;
    }
    let k = 0.552_284_8 * r;
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.cubic_to(x + w - r + k, y, x + w, y + r - k, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.cubic_to(x + w, y + h - r + k, x + w - r + k, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.cubic_to(x + r - k, y + h, x, y + h - r + k, x, y + h - r);
    pb.line_to(x, y + r);
    pb.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
    pb.close();
}

/// Reads numbers and commands from a `d` string one at a time.
struct Tokens<'a> {
    s: &'a [u8],
    i: usize,
}

impl<'a> Tokens<'a> {
    fn new(s: &'a str) -> Self {
        Self { s: s.as_bytes(), i: 0 }
    }
    fn skip(&mut self) {
        while self.i < self.s.len() && (self.s[self.i].is_ascii_whitespace() || self.s[self.i] == b',') {
            self.i += 1;
        }
    }
    fn command(&mut self) -> Option<u8> {
        self.skip();
        let c = *self.s.get(self.i)?;
        if c.is_ascii_alphabetic() {
            self.i += 1;
            Some(c)
        } else {
            None
        }
    }
    fn at_number(&mut self) -> bool {
        self.skip();
        self.s.get(self.i).is_some_and(|c| c.is_ascii_digit() || matches!(c, b'-' | b'+' | b'.'))
    }
    /// Arc command flag: a single 0/1 digit, possibly glued to the next number.
    fn flag(&mut self) -> Option<bool> {
        self.skip();
        let c = *self.s.get(self.i)?;
        self.i += 1;
        match c {
            b'0' => Some(false),
            b'1' => Some(true),
            _ => None,
        }
    }
    fn number(&mut self) -> Option<f32> {
        if !self.at_number() {
            return None;
        }
        let start = self.i;
        let mut seen_dot = false;
        let mut seen_e = false;
        if matches!(self.s[self.i], b'-' | b'+') {
            self.i += 1;
        }
        while self.i < self.s.len() {
            let c = self.s[self.i];
            if c.is_ascii_digit() {
                self.i += 1;
            } else if c == b'.' && !seen_dot && !seen_e {
                seen_dot = true;
                self.i += 1;
            } else if (c == b'e' || c == b'E') && !seen_e {
                seen_e = true;
                self.i += 1;
                if self.i < self.s.len() && matches!(self.s[self.i], b'-' | b'+') {
                    self.i += 1;
                }
            } else {
                break;
            }
        }
        std::str::from_utf8(&self.s[start..self.i]).ok()?.parse().ok()
    }
}

fn path_data(pb: &mut sk::PathBuilder, d: &str) -> Result<(), String> {
    let mut t = Tokens::new(d);
    let (mut cx, mut cy) = (0.0f32, 0.0f32);
    let (mut sx, mut sy) = (0.0f32, 0.0f32);
    // Last control point, to derive the reflected point for S / T.
    let mut last_c: Option<(f32, f32)> = None;
    let mut last_q: Option<(f32, f32)> = None;
    let mut cmd = t.command().ok_or("d phải bắt đầu bằng lệnh")?;
    loop {
        let rel = cmd.is_ascii_lowercase();
        let (ox, oy) = if rel { (cx, cy) } else { (0.0, 0.0) };
        let num = |t: &mut Tokens| t.number().ok_or_else(|| format!("thiếu số sau lệnh {}", cmd as char));
        let mut next_c = None;
        let mut next_q = None;
        match cmd.to_ascii_uppercase() {
            b'M' => {
                cx = ox + num(&mut t)?;
                cy = oy + num(&mut t)?;
                pb.move_to(cx, cy);
                (sx, sy) = (cx, cy);
                // Further coordinate pairs after M are L.
                cmd = if rel { b'l' } else { b'L' };
                if !t.at_number() {
                    match t.command() {
                        Some(c) => cmd = c,
                        None => break,
                    }
                }
                continue;
            }
            b'L' => {
                cx = ox + num(&mut t)?;
                cy = oy + num(&mut t)?;
                pb.line_to(cx, cy);
            }
            b'H' => {
                cx = ox + num(&mut t)?;
                pb.line_to(cx, cy);
            }
            b'V' => {
                cy = (if rel { cy } else { 0.0 }) + num(&mut t)?;
                pb.line_to(cx, cy);
            }
            b'C' => {
                let (x1, y1) = (ox + num(&mut t)?, oy + num(&mut t)?);
                let (x2, y2) = (ox + num(&mut t)?, oy + num(&mut t)?);
                let (x, y) = (ox + num(&mut t)?, oy + num(&mut t)?);
                pb.cubic_to(x1, y1, x2, y2, x, y);
                next_c = Some((x2, y2));
                (cx, cy) = (x, y);
            }
            b'S' => {
                let (x1, y1) = last_c.map_or((cx, cy), |(px, py)| (2.0 * cx - px, 2.0 * cy - py));
                let (x2, y2) = (ox + num(&mut t)?, oy + num(&mut t)?);
                let (x, y) = (ox + num(&mut t)?, oy + num(&mut t)?);
                pb.cubic_to(x1, y1, x2, y2, x, y);
                next_c = Some((x2, y2));
                (cx, cy) = (x, y);
            }
            b'Q' => {
                let (x1, y1) = (ox + num(&mut t)?, oy + num(&mut t)?);
                let (x, y) = (ox + num(&mut t)?, oy + num(&mut t)?);
                pb.quad_to(x1, y1, x, y);
                next_q = Some((x1, y1));
                (cx, cy) = (x, y);
            }
            b'T' => {
                let (x1, y1) = last_q.map_or((cx, cy), |(px, py)| (2.0 * cx - px, 2.0 * cy - py));
                let (x, y) = (ox + num(&mut t)?, oy + num(&mut t)?);
                pb.quad_to(x1, y1, x, y);
                next_q = Some((x1, y1));
                (cx, cy) = (x, y);
            }
            b'A' => {
                let rx = num(&mut t)?;
                let ry = num(&mut t)?;
                let rot = num(&mut t)?;
                let large = t.flag().ok_or("cờ cung tròn sai")?;
                let sweep = t.flag().ok_or("cờ cung tròn sai")?;
                let (x, y) = (ox + num(&mut t)?, oy + num(&mut t)?);
                arc_to(pb, (cx, cy), rx, ry, rot, large, sweep, (x, y));
                (cx, cy) = (x, y);
            }
            b'Z' => {
                pb.close();
                (cx, cy) = (sx, sy);
            }
            _ => return Err(format!("chưa hỗ trợ lệnh {}", cmd as char)),
        }
        last_c = next_c;
        last_q = next_q;
        // The command repeats implicitly while numbers remain.
        if !cmd.eq_ignore_ascii_case(&b'Z') && t.at_number() {
            continue;
        }
        match t.command() {
            Some(c) => cmd = c,
            None => break,
        }
    }
    Ok(())
}

/// SVG elliptical arc, converted to cubic Bézier segments (at most 90° each).
#[allow(clippy::too_many_arguments)]
fn arc_to(pb: &mut sk::PathBuilder, from: (f32, f32), rx: f32, ry: f32, rot_deg: f32, large: bool, sweep: bool, to: (f32, f32)) {
    let (x1, y1) = (from.0 as f64, from.1 as f64);
    let (x2, y2) = (to.0 as f64, to.1 as f64);
    let (mut rx, mut ry) = (rx.abs() as f64, ry.abs() as f64);
    if rx == 0.0 || ry == 0.0 || (x1 == x2 && y1 == y2) {
        pb.line_to(to.0, to.1);
        return;
    }
    let phi = (rot_deg as f64).to_radians();
    let (cos, sin) = (phi.cos(), phi.sin());
    let dx = (x1 - x2) / 2.0;
    let dy = (y1 - y2) / 2.0;
    let x1p = cos * dx + sin * dy;
    let y1p = -sin * dx + cos * dy;
    let lambda = (x1p * x1p) / (rx * rx) + (y1p * y1p) / (ry * ry);
    if lambda > 1.0 {
        rx *= lambda.sqrt();
        ry *= lambda.sqrt();
    }
    let num = rx * rx * ry * ry - rx * rx * y1p * y1p - ry * ry * x1p * x1p;
    let den = rx * rx * y1p * y1p + ry * ry * x1p * x1p;
    let mut coef = (num / den).max(0.0).sqrt();
    if large == sweep {
        coef = -coef;
    }
    let cxp = coef * rx * y1p / ry;
    let cyp = -coef * ry * x1p / rx;
    let cx = cos * cxp - sin * cyp + (x1 + x2) / 2.0;
    let cy = sin * cxp + cos * cyp + (y1 + y2) / 2.0;
    let angle = |ux: f64, uy: f64, vx: f64, vy: f64| (ux * vy - uy * vx).atan2(ux * vx + uy * vy);
    let ux = (x1p - cxp) / rx;
    let uy = (y1p - cyp) / ry;
    let vx = (-x1p - cxp) / rx;
    let vy = (-y1p - cyp) / ry;
    let theta1 = angle(1.0, 0.0, ux, uy);
    let mut delta = angle(ux, uy, vx, vy);
    if !sweep && delta > 0.0 {
        delta -= std::f64::consts::TAU;
    } else if sweep && delta < 0.0 {
        delta += std::f64::consts::TAU;
    }
    let segments = (delta.abs() / std::f64::consts::FRAC_PI_2).ceil().max(1.0) as usize;
    let step = delta / segments as f64;
    let k = 4.0 / 3.0 * (step / 4.0).tan();
    let point = |t: f64| {
        let (ct, st) = (t.cos(), t.sin());
        (cx + rx * ct * cos - ry * st * sin, cy + rx * ct * sin + ry * st * cos)
    };
    let deriv = |t: f64| {
        let (ct, st) = (t.cos(), t.sin());
        (-rx * st * cos - ry * ct * sin, -rx * st * sin + ry * ct * cos)
    };
    let mut t0 = theta1;
    for _ in 0..segments {
        let t1 = t0 + step;
        let p0 = point(t0);
        let p1 = point(t1);
        let d0 = deriv(t0);
        let d1 = deriv(t1);
        pb.cubic_to(
            (p0.0 + k * d0.0) as f32,
            (p0.1 + k * d0.1) as f32,
            (p1.0 - k * d1.0) as f32,
            (p1.1 - k * d1.1) as f32,
            p1.0 as f32,
            p1.1 as f32,
        );
        t0 = t1;
    }
}

/// Render an icon as a white image with alpha, `px` pixels square.
pub fn rasterize(paths: &[sk::Path], px: u32, stroke_width: f32) -> Option<egui::ColorImage> {
    let mut pixmap = sk::Pixmap::new(px, px)?;
    let scale = px as f32 / 24.0;
    let transform = sk::Transform::from_scale(scale, scale);
    let mut paint = sk::Paint::default();
    paint.set_color_rgba8(255, 255, 255, 255);
    paint.anti_alias = true;
    let stroke = sk::Stroke {
        width: stroke_width,
        line_cap: sk::LineCap::Round,
        line_join: sk::LineJoin::Round,
        ..Default::default()
    };
    for p in paths {
        pixmap.stroke_path(p, &paint, &stroke, transform, None);
    }
    // The pixmap is premultiplied RGBA, exactly the format egui expects.
    let data = pixmap.data();
    let pixels = data.as_chunks::<4>().0.iter().map(|c| egui::Color32::from_rgba_premultiplied(c[0], c[1], c[2], c[3])).collect();
    Some(egui::ColorImage::new([px as usize, px as usize], pixels))
}

/// Colors of the app logo (RGB), from the Kahald logo kit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct LogoColors {
    /// The tile (kit "lime").
    pub tile: [u8; 3],
    /// The printer glyph (kit "icon ink").
    pub ink: [u8; 3],
    /// Thin inset border of the tile, so it holds on light backgrounds (kit "charcoal").
    pub border: Option<[u8; 3]>,
}

/// The tile of the Kahald kit in its design units (320 x 340, corner radius 50, quadratic
/// corners), optionally inset by `d`.
fn kit_tile(d: f32) -> Option<sk::Path> {
    let (x0, y0, x1, y1, r) = (d, d, 320.0 - d, 340.0 - d, 50.0);
    let mut pb = sk::PathBuilder::new();
    pb.move_to(r, y0);
    pb.line_to(320.0 - r, y0);
    pb.quad_to(x1, y0, x1, r);
    pb.line_to(x1, 340.0 - r);
    pb.quad_to(x1, y1, 320.0 - r, y1);
    pb.line_to(r, y1);
    pb.quad_to(x0, y1, x0, 340.0 - r);
    pb.line_to(x0, r);
    pb.quad_to(x0, y0, r, y0);
    pb.close();
    pb.finish()
}

fn rrect(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<sk::Path> {
    let mut pb = sk::PathBuilder::new();
    rounded_rect(&mut pb, x, y, w, h, r);
    pb.finish()
}

/// The plate of a macOS app icon, `px` x `px`: Apple's rounded square (a superellipse,
/// |x|^5 + |y|^5 = 1, close to its continuous corners) of 824/1024 of the canvas,
/// centered and filled with `rgb`. The margin around it stays transparent.
pub fn macos_plate_pixmap(px: u32, rgb: [u8; 3]) -> Option<sk::Pixmap> {
    let mut pixmap = sk::Pixmap::new(px, px)?;
    let center = px as f32 / 2.0;
    let half = px as f32 * 412.0 / 1024.0;
    let mut pb = sk::PathBuilder::new();
    const STEPS: usize = 720;
    for i in 0..STEPS {
        let t = i as f32 / STEPS as f32 * std::f32::consts::TAU;
        let (sin, cos) = t.sin_cos();
        // Superellipse point: sign(c) * |c|^(2/n), with n = 5.
        let x = center + half * cos.signum() * cos.abs().powf(0.4);
        let y = center + half * sin.signum() * sin.abs().powf(0.4);
        if i == 0 {
            pb.move_to(x, y);
        } else {
            pb.line_to(x, y);
        }
    }
    pb.close();
    let mut paint = sk::Paint::default();
    paint.set_color_rgba8(rgb[0], rgb[1], rgb[2], 255);
    paint.anti_alias = true;
    pixmap.fill_path(&pb.finish()?, &paint, sk::FillRule::Winding, sk::Transform::identity(), None);
    Some(pixmap)
}

/// The app logo, `px` x `px`, in the style of the Kahald logo kit: a lime rounded tile
/// tilted with skewY(-8deg), holding a solid printer in ink with a photo coming out of it.
/// Drawn in the kit's tile units (320 x 340); the tilted tile (320 x 385) is centered
/// and fills the square's height.
pub fn app_logo_pixmap(px: u32, c: LogoColors) -> Option<sk::Pixmap> {
    let mut pixmap = sk::Pixmap::new(px, px)?;
    let paint = |rgb: [u8; 3]| {
        let mut p = sk::Paint::default();
        p.set_color_rgba8(rgb[0], rgb[1], rgb[2], 255);
        p.anti_alias = true;
        p
    };
    // The kit's tilt: matrix(1 -0.140540835 0 1 0 22.486533552), i.e. skewY(-8deg) with
    // the tile's center (160, 170) left in place.
    let skew = sk::Transform::from_row(1.0, -0.140_540_84, 0.0, 1.0, 0.0, 22.486_534);
    let half = px as f32 / 2.0;
    let s = px as f32 / 385.0;
    let at = sk::Transform::from_translate(half, half).pre_scale(s, s).pre_translate(-160.0, -170.0).pre_concat(skew);
    let fill = |pixmap: &mut sk::Pixmap, path: Option<sk::Path>, rgb: [u8; 3]| {
        if let Some(path) = path {
            pixmap.fill_path(&path, &paint(rgb), sk::FillRule::Winding, at, None);
        }
    };

    // Tile; on light backgrounds the kit adds a border of 1/64 of the tile width.
    match c.border {
        Some(border) => {
            fill(&mut pixmap, kit_tile(0.0), border);
            fill(&mut pixmap, kit_tile(5.0), c.tile);
        }
        None => fill(&mut pixmap, kit_tile(0.0), c.tile),
    }

    // Printer: paper tray on top, body, status light.
    fill(&mut pixmap, rrect(104.0, 60.0, 112.0, 80.0, 12.0), c.ink);
    fill(&mut pixmap, rrect(58.0, 116.0, 204.0, 122.0, 30.0), c.ink);
    fill(&mut pixmap, sk::PathBuilder::from_circle(224.0, 152.0, 11.0), c.tile);
    // The printed photo, cut out of the body by a gap in the tile color.
    fill(&mut pixmap, rrect(86.0, 184.0, 148.0, 112.0, 18.0), c.tile);
    fill(&mut pixmap, rrect(100.0, 198.0, 120.0, 86.0, 8.0), c.ink);
    // On the photo: mountains and a sun, left out at small sizes where they would blur.
    if px >= 48 {
        let mut pb = sk::PathBuilder::new();
        pb.move_to(112.0, 272.0);
        pb.line_to(146.0, 232.0);
        pb.line_to(168.0, 256.0);
        pb.line_to(184.0, 240.0);
        pb.line_to(208.0, 272.0);
        pb.close();
        fill(&mut pixmap, pb.finish(), c.tile);
        fill(&mut pixmap, sk::PathBuilder::from_circle(188.0, 216.0, 9.0), c.tile);
    }
    Some(pixmap)
}

/// Non-premultiplied RGBA of a pixmap (the format window icons and PNG export need).
pub fn unpremultiplied_rgba(pixmap: &sk::Pixmap) -> Vec<u8> {
    pixmap
        .pixels()
        .iter()
        .flat_map(|c| {
            let c = c.demultiply();
            [c.red(), c.green(), c.blue(), c.alpha()]
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_every_bundled_icon() {
        for icon in crate::icons::ALL {
            let paths = parse(icon.svg).unwrap_or_else(|e| panic!("{}: {e}", icon.name));
            assert!(!paths.is_empty(), "{} không có hình nào", icon.name);
            let img = rasterize(&paths, 24, 2.0).expect("vẽ được");
            assert!(img.pixels.iter().any(|c| c.a() > 0), "{} vẽ ra trống", icon.name);
        }
    }

    #[test]
    fn ignores_injected_metadata() {
        // This copy of check.svg got a <metadata> (C2PA) block injected when copied to Windows.
        let src = include_str!("test-c2pa.svg");
        let p = parse(src).unwrap();
        assert_eq!(p.len(), 1);
        assert!(rasterize(&p, 24, 2.0).is_some());
    }

    #[test]
    fn arc_and_relative_commands() {
        let p = parse(r#"<path d="M21 12a9 9 0 1 1-9-9c2.52 0 4.93 1 6.74 2.74L21 8" />"#).unwrap();
        let b = p[0].bounds();
        assert!(b.left() > 2.5 && b.left() < 3.5 && b.right() > 20.5 && b.bottom() > 20.5);
    }
}
