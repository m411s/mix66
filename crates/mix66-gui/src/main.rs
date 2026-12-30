mod controls;
mod design;
mod recovery;
mod session;
use eframe::egui::{self, Color32, RichText};
use mix66_core::{Backend, Edit, Simulator, connect, dbfs, default_profile, profile, profiles};
use session::{Command, Shared};
use std::time::Duration;
mod desktop;
mod i18n;
mod pages;
mod settings;
mod tray;
use i18n::tr;
use pages::Draft;
const GREEN: Color32 = Color32::from_rgb(73, 220, 171);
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
            ui.visuals().faint_bg_color
        } else if n >= 38 {
            Color32::LIGHT_RED
        } else if n >= 32 {
            Color32::GOLD
        } else {
            GREEN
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
    egui::Frame::group(ui.style())
        .inner_margin(14.)
        .show(ui, |ui| {
            let held = raw.map(|_| peak_hold(ui, raw));
            ui.horizontal(|ui| {
                ui.strong(name);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.monospace(match held {
                        None => tr("No route").into(),
                        Some(0) => "−∞ dBFS".into(),
                        Some(v) => format!("{:.1} dBFS", dbfs(v)),
                    });
                });
            });
            ui.add_space(6.);
            meter(ui, raw);
            ui.add_space(4.);
            ui.weak(info);
        });
}
struct App {
    tray: tray::Tray,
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
                ui.heading("Mix 6i6");
                ui.label(tr(&session.message));
                ui.label(tr("Connecting…"));
                self.prefs.show(ui, &mut self.start, self.sim);
            });
            return;
        };
        let s = &m.state;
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
                        Color32::from_rgb(18, 23, 31)
                    } else {
                        Color32::from_rgb(240, 244, 249)
                    }),
            )
            .show(ctx, |ui| {
                design::apply(ui);
                ui.horizontal_wrapped(|ui| {
                    design::brand(ui);
                    ui.label(RichText::new("Mix 6i6").size(24.).strong());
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
                            .selectable_label(self.view == 7, tr("Settings"))
                            .clicked()
                        {
                            self.view = 7;
                        }
                        if self.sim {
                            ui.colored_label(design::tone(ui, 0xffcf71, 0x885400), "SIMULATOR");
                        } else if live {
                            ui.colored_label(design::teal(ui), "LIVE");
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
                    for i in [1, 5, 0, 6, 2, 4, 8, 3] {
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
                    .show(ui, |ui| match self.view {
                        0 => {
                            ui.columns(2, |cols| {
                                for (col, heading) in
                                    cols.iter_mut().zip(["Analogue inputs", "Monitor outputs"])
                                {
                                    col.heading(tr(heading));
                                    col.add_space(10.);
                                }
                                for i in 0..s.profile.analogue {
                                    let mut info =
                                        s.mode.get(i).cloned().unwrap_or_else(|| "Line".into());
                                    if let Some(&pad) = s.pad.get(i) {
                                        info.push_str(if pad {
                                            tr(" / Pad on")
                                        } else {
                                            tr(" / Pad off")
                                        });
                                    }
                                    channel(
                                        &mut cols[0],
                                        format!("IN {}", i + 1),
                                        info,
                                        s.level(&format!("Analogue {}", i + 1)),
                                    );
                                    cols[0].add_space(8.);
                                }
                                let effective = m.effective();
                                for i in 0..s.profile.outputs {
                                    channel(
                                        &mut cols[1],
                                        format!("OUT {}   {}", i + 1, ["L", "R"][i % 2]),
                                        format!(
                                            "{}    /    {} dB    {}",
                                            s.routes[i],
                                            s.gain[i],
                                            if effective.mute[i] { tr("MUTED") } else { "" }
                                        ),
                                        Some(s.meters[i]),
                                    );
                                    cols[1].add_space(8.);
                                }
                            });
                            ui.columns(2, |cols| {
                                for i in 0..s.profile.spdif {
                                    channel(
                                        &mut cols[0],
                                        format!("DIG IN {}", i + 1),
                                        "S/PDIF".into(),
                                        s.level(&format!("S/PDIF {}", i + 1)),
                                    );
                                    let dest = s.profile.outputs + i;
                                    channel(
                                        &mut cols[1],
                                        format!("DIG OUT {}", i + 1),
                                        s.routes[dest].clone(),
                                        Some(s.meters[dest]),
                                    );
                                }
                            });
                            ui.weak(tr("Peak hold 0.85 s"));
                            ui.weak(tr(
                                "Output meters show the routed signal before analogue attenuation.",
                            ));
                        }
                        1 => controls::mixer(
                            ui,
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
                            }
                        }
                        7 => {
                            self.prefs.show(ui, &mut self.start, self.sim);
                            if !self.sim {
                                settings::startup_option(
                                    ui,
                                    self.prefs.language,
                                    session.startup.as_mut(),
                                    &mut self.error,
                                );
                            }
                        }
                        _ => {
                            ui.weak(tr("Signal to computer · PipeWire stays unchanged"));
                            self.draft.routes(
                                ui,
                                &m,
                                live,
                                s.profile.mix_range().end..s.profile.meters(),
                            );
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
    let mut simulation = None;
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
                eprintln!("Usage: mix66 [--simulate [PROFILE]] [--probe] [--tray] | --profiles");
                std::process::exit(2)
            }
        }
    }
    let sim = simulation.is_some();
    if probe {
        let backend: Result<Box<dyn Backend>, String> = if let Some(p) = simulation {
            Ok(Box::new(Simulator::new(p)))
        } else {
            connect().map(|d| Box::new(d) as Box<dyn Backend>)
        };
        let result = backend.and_then(|mut device| {
            let state = device.state()?;
            let values = device.meters()?;
            println!(
                "{} | Sync: {} | {} meters",
                state.profile.name,
                state.sync,
                values.len()
            );
            for i in 0..state.profile.outputs {
                println!(
                    "OUT {}: {} / {} dB / mute {}",
                    i + 1,
                    state.routes[i],
                    state.gain[i],
                    state.mute[i]
                );
            }
            Ok(())
        });
        if let Err(e) = result {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return Ok(());
    }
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
        prefs,
        start,
        compact: false,
        exit: false,
        error: String::new(),
        last_message: String::new(),
        shared,
        bus: 0,
        view: 1,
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
    draft.sends.insert((17, 9), -3.);
    let mut confirm = true;
    sync_selection(1, &mut generation, &mut bus, &mut draft, &mut confirm);
    assert_eq!(draft.routes.len(), 1);
    sync_selection(2, &mut generation, &mut bus, &mut draft, &mut confirm);
    assert!(draft.is_empty());
    assert!(!confirm);
    assert_eq!(bus, 0);
}
