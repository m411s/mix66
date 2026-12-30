mod controls;
mod session;
use eframe::egui::{self, Color32, RichText};
use mix66_core::{Backend, Edit, Simulator, connect, dbfs, default_profile, profile, profiles};
use session::{Command, Shared};
use std::{collections::BTreeMap, time::Duration};
const GREEN: Color32 = Color32::from_rgb(73, 220, 171);
fn meter(ui: &mut egui::Ui, raw: Option<u16>) {
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 14.), egui::Sense::hover());
    let db = raw.map(dbfs);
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
}
fn channel(ui: &mut egui::Ui, name: String, info: String, raw: Option<u16>) {
    egui::Frame::group(ui.style())
        .inner_margin(14.)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.strong(name);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.monospace(match raw {
                        None => "No route".into(),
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
    shared: Shared,
    sim: bool,
    generation: u64,
    draft: BTreeMap<usize, String>,
    confirm: bool,
    closing: bool,
    bus: usize,
    view: usize,
}
fn sync_selection(
    generation: u64,
    previous: &mut u64,
    bus: &mut usize,
    draft: &mut BTreeMap<usize, String>,
    confirm: &mut bool,
) {
    if generation != *previous {
        *previous = generation;
        draft.clear();
        *bus = 0;
        *confirm = false;
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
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
                ui.label(&session.message);
                ui.label("Connecting…");
            });
            return;
        };
        let s = &m.state;
        let live = session.live;
        let mut edit = None;
        if ctx.input(|i| i.viewport().close_requested()) && !self.sim && m.isolated() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.closing = true;
        }
        if self.closing {
            egui::Window::new("Active listening controls")
                .collapsible(false)
                .show(ctx, |ui| {
                    ui.label("Closing now leaves hardware gains at their current values.");
                    if ui.button("Keep open").clicked() {
                        self.closing = false;
                    }
                    if ui.button("Close and leave hardware as is").clicked() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });
        }
        if self.confirm {
            egui::Window::new("Enable Scarlett controls?")
                .collapsible(false)
                .show(ctx, |ui| {
                    ui.label("Use one controller at a time. Lower your monitor volume first.");
                    ui.label("Faders, switches and pairing change the interface immediately.");
                    if ui.button("Enable live controls").clicked() {
                        session.pending = Some(Command::Arm);
                        self.confirm = false;
                    }
                    if ui.button("Cancel").clicked() {
                        self.confirm = false;
                    }
                });
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::central_panel(&ctx.style()).inner_margin(22.))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Mix 6i6").size(28.).strong());
                    ui.add_space(10.);
                    if self.sim {
                        egui::ComboBox::from_id_salt("model")
                            .selected_text(s.profile.name)
                            .show_ui(ui, |ui| {
                                ui.weak("Switching resets the simulation");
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
                        if self.sim {
                            ui.colored_label(Color32::GOLD, "SIMULATOR");
                        } else if live {
                            ui.colored_label(GREEN, "LIVE");
                            if ui
                                .add_enabled(!m.isolated(), egui::Button::new("Lock"))
                                .on_hover_text("Clear isolation before returning to read-only mode")
                                .clicked()
                            {
                                session.pending = Some(Command::Reload);
                            }
                        } else if ui.button("Read only  /  Enable controls").clicked() {
                            self.confirm = true;
                        }
                        ui.label(format!("Sync   {}", s.sync));
                    });
                });
                ui.add_space(14.);
                ui.horizontal(|ui| {
                    for (i, name) in ["Levels", "Mixer", "Outputs", "Routing"].iter().enumerate() {
                        ui.selectable_value(&mut self.view, i, *name);
                    }
                });
                ui.add_space(12.);
                ui.separator();
                ui.add_space(12.);
                if !session.message.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        ui.colored_label(Color32::GOLD, &session.message);
                        if ui
                            .add_enabled(
                                !m.isolated() || !live,
                                egui::Button::new("Reload hardware"),
                            )
                            .clicked()
                        {
                            session.pending = Some(Command::Reload);
                        }
                    });
                }
                if m.isolated() {
                    ui.horizontal(|ui| {
                        ui.label("Mute / solo active");
                        if ui
                            .add_enabled(live, egui::Button::new("Clear mix isolation"))
                            .clicked()
                        {
                            edit = Some(Edit::Clear);
                        }
                    });
                }
                egui::ScrollArea::vertical().show(ui, |ui| match self.view {
                    0 => {
                        ui.columns(2, |cols| {
                            for (col, heading) in
                                cols.iter_mut().zip(["Analogue inputs", "Monitor outputs"])
                            {
                                col.heading(heading);
                                col.add_space(10.);
                            }
                            for i in 0..s.profile.analogue {
                                let mut info =
                                    s.mode.get(i).cloned().unwrap_or_else(|| "Line".into());
                                if let Some(&pad) = s.pad.get(i) {
                                    info.push_str(if pad { " / Pad on" } else { " / Pad off" });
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
                                        if effective.mute[i] { "MUTED" } else { "" }
                                    ),
                                    Some(s.meters[i]),
                                );
                                cols[1].add_space(8.);
                            }
                        });
                        ui.weak(
                            "Output meters show the routed signal before analogue attenuation.",
                        );
                    }
                    1 => controls::mixer(ui, &m, &mut self.bus, live, &mut edit),
                    2 => {
                        ui.add_enabled_ui(live, |ui| controls::outputs(ui, &m, &mut edit))
                            .inner
                    }
                    _ => controls::routing(ui, &m, &mut self.draft, live, &mut edit),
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
            "--probe" => probe = true,
            _ => {
                eprintln!("Usage: mix66 [--simulate [PROFILE]] [--probe] | --profiles");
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
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1090., 760.])
            .with_min_inner_size([620., 460.]),
        ..Default::default()
    };
    eframe::run_native(
        "Mix 6i6 • Rust",
        options,
        Box::new(move |_| {
            Ok(Box::new(App {
                shared,
                bus: 0,
                view: 1,
                sim,
                generation: 0,
                confirm: false,
                closing: false,
                draft: BTreeMap::new(),
            }))
        }),
    )
}

#[test]
fn switching_profile_discards_old_destinations_and_bus() {
    let mut generation = 1;
    let mut bus = 4;
    let mut draft = BTreeMap::from([(43, "ADAT 8".to_owned())]);
    let mut confirm = true;
    sync_selection(1, &mut generation, &mut bus, &mut draft, &mut confirm);
    assert_eq!(draft.len(), 1);
    sync_selection(2, &mut generation, &mut bus, &mut draft, &mut confirm);
    assert!(draft.is_empty());
    assert!(!confirm);
    assert_eq!(bus, 0);
}
