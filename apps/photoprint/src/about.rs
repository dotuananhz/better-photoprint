//! "About" dialog and the update check against GitHub Releases.

use crate::app::App;
use bpp_ui::widgets::muted_text;
use bpp_ui::{dialog_footer, icons, theme, Button, ButtonVariant, Dialog};
use egui::{RichText, Ui};
use std::sync::mpsc::{channel, Receiver};

pub const APP_NAME: &str = "Better PhotoPrint";
pub const MAINTAINER: &str = "Do Tuan Anh";
pub const COPYRIGHT: &str = "© Kahald Team";
/// Open source, free to use, but not for commercial purposes.
pub const LICENSE: &str = "PolyForm Noncommercial 1.0.0";
pub const LICENSE_NOTE: &str = "Mã nguồn mở, miễn phí cho mục đích phi thương mại. Không được dùng để kinh doanh.";
pub const LICENSE_URL: &str = "https://github.com/dotuananhz/better-photoprint/blob/main/LICENSE.md";
pub const REPO: &str = "dotuananhz/better-photoprint";
/// Built for the Microsoft Store (BPP_STORE set at build time): the Store installs
/// updates itself, so the dialog hides the GitHub update check.
pub const STORE_BUILD: bool = option_env!("BPP_STORE").is_some();

/// Version: taken from the tag when GitHub Actions builds a release (BPP_VERSION),
/// otherwise the version in Cargo.toml.
pub fn version() -> &'static str {
    option_env!("BPP_VERSION").map(|v| v.trim_start_matches('v')).unwrap_or(env!("CARGO_PKG_VERSION"))
}

#[derive(Clone, Debug)]
pub enum UpdateState {
    Idle,
    Checking,
    UpToDate,
    Available { version: String, url: String },
    Failed(String),
}

pub struct AboutUi {
    pub open: bool,
    pub state: UpdateState,
    rx: Option<Receiver<UpdateState>>,
}

impl Default for AboutUi {
    fn default() -> Self {
        Self { open: false, state: UpdateState::Idle, rx: None }
    }
}

impl AboutUi {
    fn start_check(&mut self, ctx: &egui::Context) {
        let (tx, rx) = channel();
        self.rx = Some(rx);
        self.state = UpdateState::Checking;
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(check_latest());
            ctx.request_repaint();
        });
    }

    fn poll(&mut self) {
        if let Some(rx) = &self.rx {
            if let Ok(s) = rx.try_recv() {
                self.state = s;
                self.rx = None;
            }
        }
    }
}

pub fn show(app: &mut App, ctx: &egui::Context) {
    app.about.poll();
    if !app.about.open {
        return;
    }
    let mut open = true;
    Dialog::new("about-dialog", "Thông tin ứng dụng").width(420.0).show(ctx, &mut open, |ui| body(app, ui));
    if !open {
        app.about.open = false;
    }
}

fn body(app: &mut App, ui: &mut Ui) {
    let p = theme::palette(ui.ctx());
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(52.0, 52.0), egui::Sense::hover());
        icons::paint_logo(ui.painter(), rect);
        ui.add_space(6.0);
        ui.vertical(|ui| {
            ui.add_space(4.0);
            ui.label(RichText::new(APP_NAME).size(18.0).strong());
            muted_text(ui, format!("Phiên bản {}", version()));
        });
    });
    ui.add_space(14.0);
    info_row(ui, "Người duy trì", MAINTAINER);
    info_row(ui, "Bản quyền", COPYRIGHT);
    ui.horizontal(|ui| {
        ui.set_min_height(28.0);
        muted_text(ui, "Giấy phép");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let link = ui.add(egui::Link::new(LICENSE)).on_hover_text("Xem toàn văn giấy phép");
            if link.clicked() {
                ui.ctx().open_url(egui::OpenUrl::new_tab(LICENSE_URL));
            }
        });
    });
    ui.add(egui::Label::new(RichText::new(LICENSE_NOTE).size(12.5).color(p.muted_foreground)).wrap());
    ui.add_space(10.0);

    // ---- updates ----
    if STORE_BUILD {
        muted_text(ui, "Bản cài từ Microsoft Store tự động cập nhật qua Store.");
    } else {
        update_section(app, ui);
    }

    dialog_footer(ui, |ui| {
        if ui.add(Button::new("Đóng")).clicked() {
            app.about.open = false;
        }
    });
}

fn update_section(app: &mut App, ui: &mut Ui) {
    let p = theme::palette(ui.ctx());
    let state = app.about.state.clone();
    egui::Frame::new().fill(p.muted).corner_radius(theme::RADIUS).inner_margin(egui::Margin::same(12)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            let msg = match &state {
                UpdateState::Idle => "Bấm để kiểm tra bản mới".to_string(),
                UpdateState::Checking => "Đang kiểm tra…".to_string(),
                UpdateState::UpToDate => "Bạn đang dùng bản mới nhất".to_string(),
                UpdateState::Available { version, .. } => format!("Có bản mới: {version}"),
                UpdateState::Failed(e) => format!("Không kiểm tra được: {e}"),
            };
            let strong = matches!(state, UpdateState::Available { .. });
            let text = RichText::new(msg).size(13.0);
            ui.add(egui::Label::new(if strong { text.strong() } else { text.color(p.muted_foreground) }).wrap());
        });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            let checking = matches!(state, UpdateState::Checking);
            let check = Button::new("Kiểm tra cập nhật").icon(icons::REFRESH_CW).variant(ButtonVariant::Outline);
            if ui.add_enabled(!checking, check).clicked() {
                app.about.start_check(ui.ctx());
            }
            if let UpdateState::Available { url, .. } = &state {
                if ui.add(Button::new("Tải bản mới").icon(icons::EXTERNAL_LINK)).clicked() {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(url));
                }
            }
        });
    });
}

fn info_row(ui: &mut Ui, label: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.set_min_height(28.0);
        muted_text(ui, label);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(value);
        });
    });
}

/// Ask GitHub for the latest release. Uses the `curl` that ships with Windows 10/11 and macOS
/// so the app does not pull in an HTTP and TLS stack.
fn check_latest() -> UpdateState {
    let url = format!("https://api.github.com/repos/{REPO}/releases/latest");
    let mut cmd = std::process::Command::new("curl");
    cmd.args(["-sSL", "--max-time", "15", "-H", "Accept: application/vnd.github+json", "-H"])
        .arg(format!("User-Agent: {APP_NAME}/{}", version()))
        .arg(&url);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let out = match cmd.output() {
        Ok(o) => o,
        Err(e) => return UpdateState::Failed(format!("không chạy được curl ({e})")),
    };
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return UpdateState::Failed(if err.is_empty() { "lỗi mạng".into() } else { err });
    }
    parse_release(&String::from_utf8_lossy(&out.stdout), version())
}

/// Parse GitHub's JSON and compare it with the running version.
pub fn parse_release(json: &str, current: &str) -> UpdateState {
    let v: serde_json::Value = match serde_json::from_str(json) {
        Ok(v) => v,
        Err(_) => return UpdateState::Failed("GitHub trả về dữ liệu lạ".into()),
    };
    let Some(tag) = v.get("tag_name").and_then(|t| t.as_str()) else {
        let msg = v.get("message").and_then(|m| m.as_str()).unwrap_or("");
        return if msg == "Not Found" {
            UpdateState::Failed("chưa có bản phát hành nào".into())
        } else {
            UpdateState::Failed(if msg.is_empty() { "không đọc được bản phát hành".into() } else { msg.to_string() })
        };
    };
    let url = v.get("html_url").and_then(|u| u.as_str()).unwrap_or_default().to_string();
    if is_newer(tag, current) {
        UpdateState::Available { version: tag.to_string(), url }
    } else {
        UpdateState::UpToDate
    }
}

/// Whether `latest` is newer than `current` (number by number, ignoring a leading "v").
pub fn is_newer(latest: &str, current: &str) -> bool {
    let parse = |s: &str| -> Vec<u64> {
        s.trim().trim_start_matches(['v', 'V']).split(['.', '-', '+']).map_while(|p| p.parse().ok()).collect()
    };
    let (a, b) = (parse(latest), parse(current));
    for i in 0..a.len().max(b.len()) {
        let (x, y) = (a.get(i).copied().unwrap_or(0), b.get(i).copied().unwrap_or(0));
        if x != y {
            return x > y;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_compare() {
        assert!(is_newer("v0.2.0", "0.1.9"));
        assert!(is_newer("v1.0.0", "0.9"));
        assert!(!is_newer("v0.1.0", "0.1.0"));
        assert!(!is_newer("0.1.0", "0.2.0"));
    }

    #[test]
    fn release_json() {
        let j = r#"{"tag_name":"v0.3.0","html_url":"https://github.com/x/y/releases/tag/v0.3.0"}"#;
        assert!(matches!(parse_release(j, "0.2.0"), UpdateState::Available { .. }));
        assert!(matches!(parse_release(j, "0.3.0"), UpdateState::UpToDate));
        assert!(matches!(parse_release(r#"{"message":"Not Found"}"#, "0.1.0"), UpdateState::Failed(_)));
    }
}
