//! Just enough of app-factory's house theme (`template/src/theme.rs`) for the
//! factory's `feedback.rs`, in an app that has not had the design pass yet.
//! It takes its colours from egui's current look and changes nothing else.
//! `main.rs` loads it as `theme` (`#[path = "theme_lite.rs"] mod theme;`);
//! `./factory.ps1 polish` replaces it with the real theme.

use eframe::egui::{self, Color32, FontFamily, Stroke};

#[derive(Clone, Copy)]
pub struct Palette {
    pub surface: Color32,
    pub border: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub on_accent: Color32,
    pub control: Color32,
    pub track: Color32,
    pub error: Color32,
}

pub fn palette(ctx: &egui::Context) -> Palette {
    let v = ctx.style_of(ctx.theme()).visuals.clone();
    Palette {
        surface: v.window_fill,
        border: v.widgets.noninteractive.bg_stroke.color,
        text: v.text_color(),
        muted: v.weak_text_color(),
        accent: v.selection.bg_fill,
        on_accent: Color32::WHITE,
        control: v.widgets.inactive.weak_bg_fill,
        track: v.widgets.inactive.bg_fill,
        error: v.error_fg_color,
    }
}

/// egui's default fonts have no semibold, so this is the regular face.
pub fn semibold() -> FontFamily {
    FontFamily::Proportional
}

pub fn card(p: Palette) -> egui::Frame {
    egui::Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(10)
        .inner_margin(egui::Margin::symmetric(16, 12))
}

/// Adds Windows' East Asian fonts for the given display languages (egui's
/// built-in fonts have no CJK glyphs). The built-in fonts stay first.
pub fn install_fonts(ctx: &egui::Context, languages: &[crate::i18n::Lang]) {
    let dir = std::path::PathBuf::from(std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into())).join("Fonts");
    let mut fonts = egui::FontDefinitions::default();
    for lang in languages {
        let found = lang.system_fonts().iter().find_map(|(file, shift)| {
            if fonts.font_data.contains_key(*file) {
                return Some(*file);
            }
            let bytes = std::fs::read(dir.join(file)).ok()?;
            let data = egui::FontData::from_owned(bytes).tweak(egui::FontTweak {
                y_offset_factor: *shift,
                ..Default::default()
            });
            fonts.font_data.insert((*file).to_owned(), std::sync::Arc::new(data));
            Some(*file)
        });
        if let Some(file) = found {
            for family in [FontFamily::Proportional, FontFamily::Monospace] {
                let list = fonts.families.entry(family).or_default();
                if !list.iter().any(|n| n == file) {
                    list.push(file.to_owned());
                }
            }
        }
    }
    ctx.set_fonts(fonts);
}
