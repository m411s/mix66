use crate::design::{self, Section};
use crate::egui;
pub use scarlett_rs_desktop::settings::*;
pub trait SettingsUi {
    fn apply(self, ctx: &egui::Context);
    fn show(&mut self, ui: &mut egui::Ui, start: &mut bool, sim: bool);
}
impl SettingsUi for Settings {
    fn apply(self, ctx: &egui::Context) {
        use egui::ThemePreference::*;
        design::set_scheme(ctx, self.scheme);
        ctx.set_theme(match self.theme {
            Theme::Dark => Dark,
            Theme::Light => Light,
            Theme::System => System,
        });
        crate::i18n::set(self.language);
    }
    fn show(&mut self, ui: &mut egui::Ui, start: &mut bool, sim: bool) {
        let l = self.language;
        ui.spacing_mut().interact_size.y = 30.;
        ui.heading(l.text("Settings", "Einstellungen"));
        ui.checkbox(
            &mut self.sync_display,
            crate::i18n::tr("Share language, theme, colour scheme and tray icon"),
        );
        ui.add_space(9.);
        design::panel(
            ui,
            Section::Input,
            l.text("Interface", "Oberfläche"),
            |ui| {
                choice(
                    ui,
                    l.text("Language", "Sprache"),
                    &mut self.language,
                    &[(Lang::De, "Deutsch"), (Lang::En, "English")],
                );
                ui.separator();
                choice(
                    ui,
                    l.text("Appearance", "Darstellung"),
                    &mut self.theme,
                    &[
                        (Theme::System, "System"),
                        (Theme::Dark, l.text("Dark", "Dunkel")),
                        (Theme::Light, l.text("Light", "Hell")),
                    ],
                );
                ui.separator();
                choice(
                    ui,
                    l.text("Colour scheme", "Farbschema"),
                    &mut self.scheme,
                    &[
                        (Scheme::Scarlett, "Scarlett Red"),
                        (Scheme::Graphite, "Graphite"),
                    ],
                );
            },
        );
        if !cfg!(target_os = "linux") {
            design::caption(
                ui,
                l.text(
                    "Simulator only. Hardware access requires Linux.",
                    "Nur Simulator. Gerätesteuerung erfordert Linux.",
                ),
            );
            return;
        }
        design::panel(
            ui,
            Section::Usb,
            l.text("System tray", "Infobereich"),
            |ui| {
                choice(
                    ui,
                    l.text("Tray icon", "Tray-Symbol"),
                    &mut self.icon,
                    &[
                        (Icon::Red, l.text("Mixer · Red", "Mixer · Rot")),
                        (Icon::White, l.text("Mixer · White", "Mixer · Weiss")),
                        (Icon::Speaker, l.text("Speaker", "Lautsprecher")),
                    ],
                );
                ui.add_space(5.);
                design::caption(
                    ui,
                    l.text(
                        "Scroll ±1 dB · Middle-click toggles monitor mute",
                        "Mausrad ±1 dB · Mittelklick schaltet die Monitore stumm oder wieder ein",
                    ),
                );
            },
        );
        design::panel(ui, Section::Digital, "Autostart", |ui| {
            ui.add_enabled(
                !sim,
                egui::Checkbox::new(start, l.text("Start at login", "Bei Anmeldung starten")),
            );
            if sim {
                design::caption(
                    ui,
                    l.text(
                        "Autostart is available in hardware mode.",
                        "Autostart ist im Gerätemodus verfügbar.",
                    ),
                );
            }
        });
    }
}

fn choice<T: PartialEq + Copy>(
    ui: &mut egui::Ui,
    title: &str,
    value: &mut T,
    options: &[(T, &str)],
) {
    ui.horizontal_wrapped(|ui| {
        ui.allocate_ui(egui::vec2(140., 30.), |ui| {
            ui.strong(title);
        });
        for &(v, label) in options {
            if ui
                .add_sized([110., 30.], egui::Button::selectable(*value == v, label))
                .clicked()
            {
                *value = v;
            }
        }
    });
}
pub fn startup_option(
    ui: &mut egui::Ui,
    lang: Lang,
    control: Option<&mut StartupControl>,
    error: &mut String,
) {
    let Some(control) = control else {
        ui.weak(lang.text(
            "Connect an identifiable Scarlett to configure startup control.",
            "Für diese Option muss ein eindeutig erkennbares Scarlett angeschlossen sein.",
        ));
        return;
    };
    let mut enabled = control.enabled;
    if ui
        .checkbox(
            &mut enabled,
            lang.text(
                "Automatically enable controls for this device at startup",
                "Steuerung für dieses Gerät beim Start automatisch aktivieren",
            ),
        )
        .changed()
        && let Err(e) = control.save(enabled)
    {
        *error = format!("{} {e}", crate::i18n::tr("Settings could not be saved."));
    }
    ui.weak(lang.text("Takes effect at the next launch, including tray startup. Use only one controller at a time.",
        "Gilt ab dem nächsten Start, auch im Tray. Nur eine App gleichzeitig zur Steuerung verwenden."));
}

pub fn update_panel(
    ui: &mut egui::Ui,
    u: &mut scarlett_rs_desktop::updates::Updates,
    blocked: bool,
) {
    use crate::i18n::tr;
    use scarlett_rs_desktop::updates::Action::*;
    design::panel(ui, Section::Usb, "Updates", |ui| {
        ui.label(u.summary());
        let mut auto = u.automatic;
        if ui.checkbox(&mut auto, tr("Check automatically")).changed() {
            u.act(Automatic(auto), false);
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    !u.busy() && !u.ready,
                    egui::Button::new(tr("Check for updates")),
                )
                .clicked()
            {
                u.act(Check, false);
            }
            if !u.busy() {
                if u.available() && !u.external && ui.button(tr(u.install_label())).clicked() {
                    u.act(Install, false);
                }
                if (u.ready || u.external) && ui.button(tr("Restart now")).clicked() {
                    u.act(Restart, blocked);
                }
            }
        });
        #[cfg(target_os = "linux")]
        if u.can_restore() && ui.button(tr("Restore previous version")).clicked() {
            u.act(Restore, blocked);
        }
        if !u.notes().is_empty() {
            ui.collapsing(tr("Release notes"), |ui| {
                ui.label(u.notes());
            });
        }
    });
}
