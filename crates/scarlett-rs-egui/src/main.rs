mod controls;
mod design;
mod lifecycle;
use eframe::egui::{self, Color32, RichText};
use scarlett_rs_core::{Edit, dbfs, default_profile, profile, profiles};
use session::{Command, Shared};
use std::time::Duration;
mod desktop;
use scarlett_rs_desktop::{i18n, session, tray};
use settings::SettingsUi;
mod pages;
mod settings;
use i18n::tr;
use pages::Draft;

fn peak_hold(ui: &egui::Ui, raw: Option<u16>) -> u16 {
    let id = ui.next_auto_id().with("peak");
    let now = ui.input(|i| i.time);
    ui.data_mut(|d| {
        let prev = d.get_temp::<(u16, f64)>(id).unwrap_or_default();
        let v = raw.unwrap_or_default();
        if v >= prev.0 || now >= prev.1 || raw.is_none() {
            d.insert_temp(id, (v, now + 0.85));
            v
        } else {
            prev.0
        }
    })
}
fn meter(ui: &mut egui::Ui, raw: Option<u16>) {
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 14.), egui::Sense::hover());
    let db = raw.map(dbfs);
    let peak = peak_hold(ui, raw);
    let fill = ((db.unwrap_or(-60.) + 60.) / 60.).clamp(0., 1.);
    for n in 0..40 {
        let step = rect.width() / 40.;
        let bar = egui::Rect::from_min_size(
            rect.min + egui::vec2(n as f32 * step, 0.),
            egui::vec2((step - 2.).max(1.), 14.),
        );
        let color = if n as f32 >= fill * 40. {
            design::tone(ui, 0x3c3d40, 0xdcdcdf)
        } else if n >= 38 {
            Color32::LIGHT_RED
        } else if n >= 32 {
            Color32::GOLD
        } else {
            design::tone(ui, 0x73c291, 0x288553)
        };
        ui.painter().rect_filled(bar, 1., color);
    }
    if peak > 0 {
        let x = rect.left() + rect.width() * ((dbfs(peak) + 60.) / 60.).clamp(0., 1.);
        ui.painter().vline(
            x,
            rect.y_range(),
            egui::Stroke::new(2.0_f32, ui.visuals().text_color()),
        );
    }
}
fn channel(ui: &mut egui::Ui, name: String, info: String, raw: Option<u16>) {
    let held = raw.map(|_| peak_hold(ui, raw));
    ui.horizontal(|ui| {
        ui.strong(name);
        ui.weak(info);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.monospace(match held {
                None => tr("No route").into(),
                Some(0) => "−∞ dBFS".into(),
                Some(v) => format!("{:.1} dBFS", dbfs(v)),
            });
        });
    });
    meter(ui, raw);
    ui.add_space(8.);
}
const TABS: [usize; 8] = [1, 5, 0, 6, 2, 4, 8, 3];
struct App {
    preferences: bool,
    poll: std::time::Instant,
    tray: tray::Tray,
    updates: scarlett_rs_desktop::updates::Updates,
    prefs: settings::Settings,
    start: bool,
    compact: bool,
    hidden: bool,
    exit: bool,
    error: String,
    last_message: String,
    shared: Shared,
    sim: bool,
    generation: u64,
    draft: Draft,
    confirm: bool,
    closing: bool,
    bus: usize,
    view: usize,
}
fn sync_selection(
    generation: u64,
    previous: &mut u64,
    bus: &mut usize,
    draft: &mut Draft,
    confirm: &mut bool,
) {
    if generation != *previous {
        *previous = generation;
        draft.clear();
        *bus = 0;
        *confirm = false;
    }
}
impl App {
    fn render(&mut self, ctx: &egui::Context) {
        ctx.request_repaint_after(Duration::from_millis(40));
        let session = self.shared.0.lock().unwrap();
        let mut session = self
            .shared
            .1
            .wait_while(session, |s| s.pending.is_some())
            .unwrap();
        sync_selection(
            session.generation,
            &mut self.generation,
            &mut self.bus,
            &mut self.draft,
            &mut self.confirm,
        );
        let Some(m) = session.mixer.clone() else {
            egui::CentralPanel::default().show(ctx, |ui| {
                design::apply(ui);
                ui.heading("scarlett-rs");
                ui.label(tr(&session.message));
                ui.label(tr("Connecting…"));
                egui::ScrollArea::vertical().show(ui, |ui| {
                    settings::update_panel(ui, &mut self.updates, !self.draft.is_empty());
                    self.prefs.show(ui, &mut self.start, self.sim);
                });
            });
            return;
        };
        let s = &m.state;

        if !self.confirm && !self.closing && !self.draft.confirming() {
            ctx.input_mut(|input| {
                use egui::Key::*;
                for (key, view) in [Num1, Num2, Num3, Num4, Num5, Num6, Num7, Num8, Comma]
                    .into_iter()
                    .zip(TABS.into_iter().chain([7]))
                {
                    if input.consume_key(egui::Modifiers::CTRL, key) {
                        if view == 7 {
                            self.preferences = true;
                        } else {
                            self.view = view;
                        }
                    }
                }
            });
        }
        let live = session.live;
        let mut edit = None;
        if self.confirm && !self.closing {
            egui::Modal::new("arm".into()).show(ctx, |ui| {
                ui.heading(tr("Enable Scarlett controls?"));
                ui.label(tr(
                    "Use one controller at a time. Lower your monitor volume first.",
                ));
                ui.label(tr(
                    "Faders, switches and pairing change the interface immediately.",
                ));
                if ui.button(tr("Enable live controls")).clicked() {
                    session.pending = Some(Command::Arm);
                    self.confirm = false;
                }
                if ui.button(tr("Cancel")).clicked() {
                    self.confirm = false;
                }
            });
        }
        egui::CentralPanel::default()
            .frame(
                egui::Frame::central_panel(&ctx.style())
                    .inner_margin(20.)
                    .fill(if ctx.style().visuals.dark_mode {
                        Color32::from_rgb(23, 23, 25)
                    } else {
                        Color32::from_rgb(244, 244, 246)
                    }),
            )
            .show(ctx, |ui| {
                design::apply(ui);
                ui.horizontal_wrapped(|ui| {
                    design::brand(ui);
                    ui.label(RichText::new("scarlett-rs").size(24.).strong());
                    ui.add_space(10.);
                    if self.sim {
                        egui::ComboBox::from_id_salt("model")
                            .selected_text(s.profile.name)
                            .show_ui(ui, |ui| {
                                ui.weak(tr("Switching resets the simulation"));
                                for p in profiles() {
                                    if ui.selectable_label(p == s.profile, p.name).clicked()
                                        && p != s.profile
                                    {
                                        session.pending = Some(Command::Select(p));
                                    }
                                }
                            });
                    } else {
                        ui.weak(s.profile.name);
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .selectable_label(
                                self.preferences,
                                tr(if self.updates.available() {
                                    "Update available"
                                } else {
                                    "Settings"
                                }),
                            )
                            .clicked()
                        {
                            self.preferences = true;
                        }
                        if self.sim {
                            ui.colored_label(design::tone(ui, 0xffcf71, 0x885400), "SIMULATOR");
                        } else if live {
                            ui.colored_label(design::accent(ui), "LIVE");
                            if ui
                                .add_enabled(!m.isolated(), egui::Button::new(tr("Lock")))
                                .on_hover_text(tr(
                                    "Clear isolation before returning to read-only mode",
                                ))
                                .clicked()
                            {
                                session.pending = Some(Command::Reload);
                            }
                        } else if ui.button(tr("Read only  /  Enable controls")).clicked() {
                            self.confirm = true;
                        }
                        ui.label(format!("Sync   {}", tr(&s.sync)));
                    });
                });
                ui.add_space(14.);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().interact_size.y = 28.;
                    let tabs = [
                        "Levels",
                        "Mixer",
                        "Outputs",
                        "Routing",
                        "Inputs",
                        "Monitors",
                        "Matrix",
                        "Settings",
                        "USB recording",
                    ];
                    for i in TABS {
                        if design::tab(ui, tr(tabs[i]), self.view == i) {
                            self.view = i;
                        }
                    }
                    if ui
                        .add_enabled(!m.isolated(), egui::Button::new(tr("Reload")))
                        .clicked()
                    {
                        session.pending = Some(Command::Reload);
                    }
                });
                ui.separator();
                ui.add_space(5.);
                if !session.message.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        ui.colored_label(Color32::GOLD, tr(&session.message));
                        if ui
                            .add_enabled(
                                !m.isolated() || !live,
                                egui::Button::new(tr("Reload hardware")),
                            )
                            .clicked()
                        {
                            session.pending = Some(Command::Reload);
                        }
                    });
                }
                if m.isolated() {
                    ui.horizontal(|ui| {
                        ui.label(tr("Mute / solo active"));
                        if ui
                            .add_enabled(live, egui::Button::new(tr("Clear mix isolation")))
                            .clicked()
                        {
                            edit = Some(Edit::Clear);
                        }
                    });
                }
                self.draft.toolbar(ui, &m, live, &mut edit);
                egui::ScrollArea::vertical()
                    .id_salt((self.view, self.generation))
                    .show(ui, |ui| {
                        if self.view != 1 {
                            ui.set_width((ui.available_width() - 12.).max(0.));
                        }
                        match self.view {
                            0 => pages::levels(ui, &m),
                            1 => controls::mixer(
                                ui,
                                &self.draft,
                                &m,
                                &mut self.bus,
                                live,
                                &mut self.prefs.monitor_link,
                                &mut edit,
                            ),
                            2 => {
                                controls::outputs(
                                    ui,
                                    &m,
                                    live,
                                    &mut self.prefs.monitor_link,
                                    s.profile.outputs,
                                    &mut edit,
                                );
                                self.draft
                                    .routes(ui, &m, live, 0..s.profile.mix_range().start);
                            }
                            3 => self.draft.routes(ui, &m, live, 0..s.profile.meters()),
                            4 => pages::inputs(ui, &m, &mut self.bus, live, &mut edit),
                            5 | 6 => {
                                self.draft.matrix(
                                    ui,
                                    &m,
                                    &mut self.bus,
                                    live,
                                    self.view == 5,
                                    &mut edit,
                                );
                                if self.view == 5 {
                                    ui.add_space(14.);
                                    controls::outputs(
                                        ui,
                                        &m,
                                        live,
                                        &mut self.prefs.monitor_link,
                                        2,
                                        &mut edit,
                                    );
                                    self.draft.routes(ui, &m, live, 0..2);
                                }
                            }
                            _ => {
                                self.draft.routes(
                                    ui,
                                    &m,
                                    live,
                                    s.profile.mix_range().end..s.profile.meters(),
                                );
                            }
                        }
                    });
            });
        if let Some(e) = edit
            && session.pending.is_none()
        {
            session.pending = Some(Command::Edit(e));
        }
        if session.pending.is_some() {
            self.shared.1.notify_all();
        }
    }
}
fn main() -> eframe::Result {
    let mut args = std::env::args().skip(1).peekable();
    let mut simulation = if cfg!(target_os = "linux") {
        None
    } else {
        Some(default_profile())
    };
    let mut probe = false;
    let mut hidden = false;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--simulate" => {
                simulation = Some(if args.peek().is_some_and(|v| !v.starts_with('-')) {
                    let id = args.next().unwrap();
                    profile(&id).unwrap_or_else(|| {
                        eprintln!("Unknown simulator profile: {id}. Use --profiles.");
                        std::process::exit(2)
                    })
                } else {
                    default_profile()
                });
            }
            "--version" => {
                println!("scarlett-rs-egui {}", scarlett_rs_desktop::updates::VERSION);
                return Ok(());
            }
            "--profiles" => {
                for p in profiles() {
                    println!(
                        "{}  {}  {} inputs / {} outputs / {} mix pairs / {} meters  [{}]",
                        p.id,
                        p.name,
                        p.analogue,
                        p.outputs,
                        p.buses / 2,
                        p.meters(),
                        if p.hardware() {
                            "Linux + simulation"
                        } else {
                            "simulation only"
                        }
                    );
                }
                return Ok(());
            }
            "--tray" => hidden = true,
            "--probe" => probe = true,
            _ => {
                eprintln!(
                    "Usage: scarlett-rs-egui [--simulate [PROFILE]] [--probe] [--tray] | --profiles"
                );
                std::process::exit(2)
            }
        }
    }
    let sim = simulation.is_some();
    if probe {
        match scarlett_rs_core::probe(simulation) {
            Ok(d) => println!("{d}"),
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1)
            }
        }
        return Ok(());
    }
    lifecycle::supervise();
    #[cfg(target_os = "linux")]
    scarlett_rs_desktop::updates::rollback::startup();
    let shared = session::start(simulation);
    let prefs = settings::Settings::load();
    let start = settings::enabled();
    let tray = tray::Tray::new(tray::State {
        prefs,
        sim,
        start,
        ..Default::default()
    });
    desktop::run(App {
        hidden: hidden && tray.available(),
        tray,
        updates: Default::default(),
        prefs,
        start,
        compact: false,
        preferences: false,
        poll: std::time::Instant::now(),
        exit: false,
        error: String::new(),
        last_message: String::new(),
        shared,
        bus: 0,
        view: if sim { 1 } else { TABS[settings::last_tab()] },
        sim,
        generation: 0,
        confirm: false,
        closing: false,
        draft: Draft::default(),
    })
}
#[test]
fn switching_profile_discards_old_destinations_and_bus() {
    let mut generation = 1;
    let mut bus = 4;
    let mut draft = Draft::default();
    draft.routes.insert(43, "ADAT 8".into());
    let mut confirm = true;
    sync_selection(1, &mut generation, &mut bus, &mut draft, &mut confirm);
    assert_eq!(draft.routes.len(), 1);
    sync_selection(2, &mut generation, &mut bus, &mut draft, &mut confirm);
    assert!(draft.is_empty());
    assert!(!confirm);
    assert_eq!(bus, 0);
}
