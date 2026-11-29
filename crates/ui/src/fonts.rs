//! App font: Inter (SIL OFL 1.1 license, see `assets/fonts/LICENSE-INTER.txt`),
//! with full Vietnamese diacritics.

use std::sync::Arc;

const INTER: &[u8] = include_bytes!("../assets/fonts/Inter.ttf");

pub fn install(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert("inter".into(), Arc::new(egui::FontData::from_static(INTER)));
    for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
        if let Some(list) = fonts.families.get_mut(&family) {
            list.insert(0, "inter".into());
        }
    }
    ctx.set_fonts(fonts);
}
