//! The window: status, target picker, key tester and the required footer.
//! The remapping itself runs on the hook thread (see `hook.rs`), so it keeps
//! working while this window is hidden in the tray.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use eframe::egui;

use crate::hook::{self, HookState, Shared};
use crate::i18n::{self, Lang, Strings, fill};
use crate::keys::{self, Kind, MEDIA_KEYS, Target};

const WIDTH: f32 = 520.0;
const HEIGHT: f32 = 560.0;

pub fn run(args: Vec<String>) -> eframe::Result<()> {
    let tray = crate::startup::wants_tray(&args);
    // A second copy would double-handle every key press; wake the first.
    // (A sign-in or post-update launch with --tray just exits quietly.)
    if hook::already_running(!tray) {
        return Ok(());
    }
    let viewport = egui::ViewportBuilder::default()
        .with_title("Right Ctrl Back")
        .with_inner_size([WIDTH, HEIGHT])
        .with_min_inner_size([420.0, 420.0])
        .with_icon(egui::IconData {
            rgba: include_bytes!("../assets/icon-64.rgba").to_vec(),
            width: 64,
            height: 64,
        })
        .with_visible(!tray);
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "Right Ctrl Back",
        options,
        Box::new(|cc| Ok(Box::new(App::new(cc.egui_ctx.clone())))),
    )
}

pub struct App {
    settings: crate::settings::Settings,
    version: String,
    /// "What would make this better?" (src/feedback.rs).
    feedback: crate::feedback::Feedback,
    shared: Arc<Shared>,
    lang: Lang,
    t: &'static Strings,
}

/// One line saying what the app is doing right now.
pub fn status_line(state: HookState, paused: bool, target: &Target, t: &Strings) -> (String, bool) {
    match state {
        HookState::Starting => (t.status_starting.into(), true),
        HookState::Failed => (t.status_failed.into(), false),
        HookState::Running if paused => (t.status_paused.into(), true),
        HookState::Running if target.incomplete() => (t.status_waiting.into(), true),
        HookState::Running => (
            fill(t.status_active, &[("target", &target.describe(t))]),
            true,
        ),
    }
}

impl App {
    fn new(ctx: egui::Context) -> Self {
        let settings = crate::settings::load();
        let lang = settings.language.unwrap_or_else(Lang::system);
        i18n::set_current(lang);
        crate::theme::install_fonts(&ctx, &[lang, Lang::system()]);
        crate::startup::apply(settings.start_with_windows);
        let shared = hook::start(ctx, settings.target.clone());
        Self {
            settings,
            version: crate::update::current_version(),
            feedback: {
                let mut f = crate::feedback::Feedback::default();
                f.set_texts(lang.feedback_texts());
                f
            },
            shared,
            lang,
            t: lang.strings(),
        }
    }

    fn set_language(&mut self, lang: Lang, ctx: &egui::Context) {
        self.lang = lang;
        self.t = lang.strings();
        i18n::set_current(lang);
        self.feedback.set_texts(lang.feedback_texts());
        crate::theme::install_fonts(ctx, &[lang, Lang::system()]);
        self.shared.refresh_tray();
        self.settings.language = Some(lang);
        crate::settings::save(&self.settings);
    }

    fn set_target(&mut self, t: Target) {
        if t != self.settings.target {
            self.settings.target = t.clone();
            self.shared.set_target(t);
            crate::settings::save(&self.settings);
        }
    }

    fn toggle_pause(&self) {
        let now = !self.shared.paused.load(Ordering::SeqCst);
        self.shared.set_paused(now);
    }

    fn main_ui(&mut self, ui: &mut egui::Ui) {
        let t = self.t;
        ui.heading("Right Ctrl Back");
        ui.label(t.tagline);
        ui.add_space(8.0);

        // Status + pause.
        let paused = self.shared.paused.load(Ordering::SeqCst);
        let (text, ok) = status_line(self.shared.state(), paused, &self.settings.target, t);
        ui.horizontal(|ui| {
            if ok {
                ui.label(text);
            } else {
                ui.colored_label(ui.visuals().error_fg_color, text);
            }
        });
        ui.horizontal(|ui| {
            let label = if paused { t.resume_btn } else { t.pause_btn };
            if ui.button(label).clicked() {
                self.toggle_pause();
            }
            if ui.button(t.quit_btn).clicked() {
                hook::quit();
            }
        });
        ui.add_space(10.0);
        ui.separator();

        self.target_ui(ui);

        ui.add_space(10.0);
        ui.separator();
        self.tester_ui(ui);

        ui.add_space(10.0);
        ui.separator();
        let mut start = self.settings.start_with_windows;
        if ui
            .checkbox(&mut start, t.start_with_windows)
            .on_hover_text(t.start_hint)
            .changed()
        {
            self.settings.start_with_windows = start;
            crate::startup::apply(start);
            crate::settings::save(&self.settings);
        }
        ui.weak(t.tray_note);
        ui.weak(t.admin_limit);
    }

    fn target_ui(&mut self, ui: &mut egui::Ui) {
        let t = self.t;
        ui.strong(t.target_heading);
        let mut target = self.settings.target.clone();
        let mut kind = target.kind();
        egui::ComboBox::from_id_salt("kind")
            .selected_text(kind.label(t))
            .width(220.0)
            .show_ui(ui, |ui| {
                for k in Kind::ALL {
                    ui.selectable_value(&mut kind, k, k.label(t));
                }
            });
        if kind != target.kind() {
            self.shared.capturing.store(false, Ordering::SeqCst);
            target = kind.default_target();
        }

        match &mut target {
            Target::RightCtrl => {
                ui.weak(t.right_ctrl_hint);
            }
            Target::Menu => {
                ui.weak(t.menu_hint);
            }
            Target::Media(vk) => {
                egui::ComboBox::from_id_salt("media")
                    .selected_text(keys::vk_name(*vk, t))
                    .width(220.0)
                    .show_ui(ui, |ui| {
                        for v in MEDIA_KEYS {
                            ui.selectable_value(vk, v, t.media_name(v).unwrap_or_default());
                        }
                    });
            }
            Target::Key(vk) => {
                if let Some(c) = self.shared.take_captured() {
                    if c != keys::VK_ESCAPE {
                        *vk = c;
                    }
                }
                let capturing = self.shared.capturing.load(Ordering::SeqCst);
                ui.horizontal(|ui| {
                    ui.label(fill(t.key_label, &[("name", &keys::vk_name(*vk, t))]));
                    let label = if capturing { t.press_key } else { t.choose_key };
                    if ui.button(label).clicked() {
                        self.shared.capturing.store(!capturing, Ordering::SeqCst);
                    }
                });
                ui.weak(t.key_hint);
            }
            Target::Launch(path) => {
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(path)
                            .hint_text(t.launch_hint)
                            .desired_width(300.0),
                    );
                });
                if path.trim().is_empty() {
                    ui.colored_label(ui.visuals().warn_fg_color, t.launch_empty);
                } else {
                    ui.weak(t.launch_note);
                }
            }
        }
        self.set_target(target);
    }

    fn tester_ui(&mut self, ui: &mut egui::Ui) {
        let t = self.t;
        ui.strong(t.tester_heading);
        let on = self.shared.tester_on.load(Ordering::SeqCst);
        ui.horizontal(|ui| {
            if ui.button(if on { t.stop_tester } else { t.start_tester }).clicked() {
                self.shared.tester_on.store(!on, Ordering::SeqCst);
                self.shared.clear_log();
            }
            if on && ui.button(t.clear).clicked() {
                self.shared.clear_log();
            }
        });
        if !on {
            ui.weak(t.tester_info);
            return;
        }
        let lines = self.shared.log_snapshot();
        egui::ScrollArea::vertical()
            .max_height(180.0)
            .stick_to_bottom(true)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                if lines.is_empty() {
                    ui.weak(t.tester_empty);
                }
                for l in lines {
                    ui.horizontal(|ui| {
                        let tag = if l.emitted {
                            egui::RichText::new(t.log_sent).strong()
                        } else {
                            egui::RichText::new(t.log_keyboard).weak()
                        };
                        ui.add_sized([88.0, 18.0], egui::Label::new(tag));
                        if l.emitted {
                            ui.label(l.text);
                        } else {
                            ui.weak(l.text);
                        }
                    });
                }
            });
    }

    fn footer(&mut self, ui: &mut egui::Ui) {
        let t = self.t;
        ui.horizontal(|ui| {
            let mut auto_update = self.settings.auto_update;
            if ui
                .checkbox(&mut auto_update, t.auto_update)
                .on_hover_text(t.auto_update_hint)
                .changed()
            {
                self.settings.auto_update = auto_update;
                crate::settings::save(&self.settings);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let mut chosen = self.lang;
                egui::ComboBox::from_id_salt("language")
                    .selected_text(self.lang.name())
                    .show_ui(ui, |ui| {
                        for lang in Lang::ALL {
                            ui.selectable_value(&mut chosen, lang, lang.name());
                        }
                    })
                    .response
                    .on_hover_text(t.language);
                if chosen != self.lang {
                    self.set_language(chosen, ui.ctx());
                }
            });
        });
        ui.horizontal(|ui| {
            self.feedback.link(ui);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.weak(format!("v{}", self.version));
            });
        });
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui_root: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui_root.ctx().clone();

        // Closing hides to the tray so the key stays remapped.
        if ctx.input(|i| i.viewport().close_requested()) && hook::tray_available(&self.shared) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            self.shared.tester_on.store(false, Ordering::SeqCst);
            self.shared.capturing.store(false, Ordering::SeqCst);
            self.shared.clear_log();
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::P)) {
            self.toggle_pause();
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::Q)) {
            hook::quit();
        }

        egui::Panel::bottom("footer").show(ui_root, |ui| self.footer(ui));
        egui::CentralPanel::default().show(ui_root, |ui| self.main_ui(ui));
            let feedback_ctx = ui_root.ctx().clone();
        self.feedback.show(&feedback_ctx, &self.version, false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_active() {
        let t = Lang::En.strings();
        let (s, ok) = status_line(HookState::Running, false, &Target::RightCtrl, t);
        assert!(ok);
        assert!(s.contains("Right Ctrl"));
    }

    #[test]
    fn status_paused_and_failed() {
        let t = Lang::En.strings();
        let (s, _) = status_line(HookState::Running, true, &Target::RightCtrl, t);
        assert!(s.starts_with("Paused"));
        let (_, ok) = status_line(HookState::Failed, false, &Target::RightCtrl, t);
        assert!(!ok);
    }

    #[test]
    fn status_launch_without_path() {
        let t = Lang::En.strings();
        let (s, _) = status_line(HookState::Running, false, &Target::Launch(String::new()), t);
        assert!(s.contains("choose a program"));
    }
}
