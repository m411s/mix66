use crate::settings::SettingsUi;
use crate::{
    App, controls, egui,
    i18n::tr,
    session::Command,
    settings,
    tray::{Action, State},
};
use scarlett_rs_core::{Edit, Mixer};
use std::{cell::RefCell, rc::Rc, time::Duration};
pub struct Window(pub Rc<RefCell<App>>);
impl eframe::App for Window {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        let mut app = self.0.borrow_mut();
        app.pump(Some(ctx));
        if ctx.input(|i| i.viewport().close_requested()) && !app.exit {
            let quit = !app.tray.available();
            app.request_close(quit);
        }
        if app.exit || app.hidden {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        if ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        if app.closing {
            ctx.request_repaint_after(Duration::from_millis(50));
            egui::Modal::new("exit".into()).show(ctx, |ui| {
                ui.heading(tr("Quit mixer?"));
                if !app.draft.is_empty() {
                    ui.label(tr("Pending changes will be discarded."));
                }
                if !app.sim {
                    ui.label(tr(
                        "Closing now leaves hardware gains at their current values.",
                    ));
                }
                if ui.button(tr("Keep open")).clicked() {
                    eprintln!("egui: quit cancelled");
                    app.closing = false;
                }
                if ui.button(tr("Quit")).clicked() {
                    eprintln!("egui: quit confirmed");
                    app.exit = true;
                }
            });
        }
        let old = app.prefs;
        let start = app.start;
        let previous = app.view;
        app.render(ctx);
        if !app.sim
            && previous != app.view
            && let Some(i) = crate::TABS.iter().position(|v| *v == app.view)
            && let Err(e) = settings::remember(i)
        {
            app.error = e.to_string();
        }
        if app.preferences {
            ctx.show_viewport_immediate(
                egui::ViewportId::from_hash_of("preferences"),
                egui::ViewportBuilder::default()
                    .with_title(tr("Settings"))
                    .with_inner_size([620., 700.]),
                |ctx, _| {
                    if ctx.input(|i| i.viewport().close_requested()) {
                        app.preferences = false;
                        return;
                    }
                    egui::CentralPanel::default().show(ctx, |ui| {
                        crate::design::apply(ui);
                        egui::ScrollArea::both().show(ui, |ui| {
                            let app = &mut *app;
                            let blocked = !app.draft.is_empty() || {
                                let s = app.shared.0.lock().unwrap();
                                s.pending.is_some()
                                    || (!app.sim && s.mixer.as_ref().is_some_and(Mixer::isolated))
                            };
                            settings::update_panel(ui, &mut app.updates, blocked);
                            app.prefs.show(ui, &mut app.start, app.sim);
                            let mut s = app.shared.0.lock().unwrap();
                            if !app.sim {
                                crate::design::panel(
                                    ui,
                                    crate::design::Section::Output,
                                    tr("Device control"),
                                    |ui| {
                                        settings::startup_option(
                                            ui,
                                            app.prefs.language,
                                            s.startup.as_mut(),
                                            &mut app.error,
                                        )
                                    },
                                );
                            }
                            if let Some(m) = &s.mixer {
                                crate::design::panel(
                                    ui,
                                    crate::design::Section::Digital,
                                    tr("Diagnostics"),
                                    |ui| {
                                        ui.monospace(scarlett_rs_core::diagnostics(&m.effective()));
                                    },
                                );
                            }
                        });
                    });
                },
            );
        }
        if app.compact {
            ctx.show_viewport_immediate(
                egui::ViewportId::from_hash_of("volume"),
                egui::ViewportBuilder::default()
                    .with_title(tr("Monitor volume"))
                    .with_inner_size([560., 170.]),
                |ctx, _| {
                    if ctx.input(|i| i.viewport().close_requested()) {
                        app.compact = false;
                        return;
                    }
                    ctx.request_repaint_after(Duration::from_millis(50));
                    egui::CentralPanel::default().show(ctx, |ui| {
                        crate::design::apply(ui);
                        ui.colored_label(
                            crate::design::Section::Output.color(ui),
                            egui::RichText::new(tr("Monitor volume")).size(18.).strong(),
                        );
                        let s = app.shared.0.lock().unwrap();
                        let s = app.shared.1.wait_while(s, |s| s.pending.is_some()).unwrap();
                        let mut edit = None;
                        if let Some(m) = &s.mixer {
                            ui.add_enabled_ui(s.live, |ui| controls::volume(ui, m, &mut edit));
                        }
                        if !s.message.is_empty() {
                            ui.label(tr(&s.message));
                        }
                        drop(s);
                        if let Some(e) = edit {
                            app.submit(e);
                        }
                    });
                },
            );
        }
        if old != app.prefs {
            if let Err(e) = app.prefs.update(old) {
                app.error = e.to_string();
                app.prefs = old;
            }
            app.prefs.apply(ctx);
        }
        if start != app.start {
            app.save_start();
        }
        if !app.error.is_empty() {
            egui::Window::new(tr("Settings"))
                .id("desktop-error".into())
                .show(ctx, |ui| {
                    ui.label(&app.error);
                    if ui.button("OK").clicked() {
                        app.error.clear();
                    }
                });
        }
    }
}
fn wheel(m: &Mixer, d: i32) -> Edit {
    Edit::Monitors(0, (m.state.gain[0].max(m.state.gain[1]) + d).clamp(-127, 0))
}
impl App {
    fn save_start(&mut self) {
        if let Err(e) = settings::autostart(self.start) {
            self.start = settings::enabled();
            self.error = e.to_string();
            self.hidden = false;
        }
    }
    fn request_close(&mut self, quit: bool) {
        if !quit {
            eprintln!("egui: hiding window in tray");
            self.closing = false;
            self.confirm = false;
            self.compact = false;
            self.preferences = false;
            self.hidden = true;
            return;
        }
        eprintln!("egui: window closed without a tray host");
        let s = self.shared.0.lock().unwrap();
        if !self.draft.is_empty() || (!self.sim && s.mixer.as_ref().is_some_and(Mixer::isolated)) {
            self.closing = true;
            self.hidden = false;
        } else {
            self.exit = true;
        }
    }
    fn show(&mut self, ctx: Option<&egui::Context>, view: usize, compact: bool) {
        self.hidden = false;
        if view == 7 {
            self.preferences = true;
        }
        if compact {
            self.compact = true;
        }
        if let Some(ctx) = ctx {
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            let id = if compact {
                egui::ViewportId::from_hash_of("volume")
            } else if view == 7 {
                egui::ViewportId::from_hash_of("preferences")
            } else {
                egui::ViewportId::ROOT
            };
            ctx.send_viewport_cmd_to(id, egui::ViewportCommand::Focus);
        }
    }
    fn submit(&self, e: Edit) {
        let mut s = self.shared.0.lock().unwrap();
        if s.live && s.pending.is_none() {
            s.pending = Some(Command::Edit(e));
            self.shared.1.notify_all();
        }
    }
    fn pump(&mut self, ctx: Option<&egui::Context>) {
        self.updates.poll();
        #[cfg(target_os = "linux")]
        scarlett_rs_desktop::updates::rollback::healthy();
        if self.poll.elapsed() >= Duration::from_millis(500) {
            self.poll = std::time::Instant::now();
            if self.prefs.pull()
                && let Some(ctx) = ctx
            {
                self.prefs.apply(ctx);
            }
        }
        let mut s = self.shared.0.lock().unwrap();
        s = self
            .shared
            .1
            .wait_while(s, |s| s.pending.is_some())
            .unwrap();
        let mut state = State {
            update: self.updates.available(),
            prefs: self.prefs,
            sim: self.sim,
            start: self.start,
            live: s.live,
            ..Default::default()
        };
        if let Some(m) = &s.mixer {
            state.gain.copy_from_slice(&m.state.gain[..2]);
            state.mute.copy_from_slice(&m.effective().mute[..2]);
        }
        let failed = !s.message.is_empty()
            && !s.message.starts_with("External monitor")
            && s.message != self.last_message
            && (s.live || s.mixer.is_some());
        self.last_message.clone_from(&s.message);
        drop(s);
        self.tray.sync(state);
        if failed && self.hidden {
            self.show(ctx, 1, false);
        }
        let action = if ctx.is_some() {
            self.tray.rx.try_recv().ok()
        } else {
            self.tray.rx.recv_timeout(Duration::from_millis(150)).ok()
        };
        match action {
            Some(Action::Open) => self.show(ctx, 1, false),
            Some(Action::Updates) => {
                self.updates
                    .act(scarlett_rs_desktop::updates::Action::Check, false);
                self.show(ctx, 7, false);
            }
            Some(Action::Settings) => self.show(ctx, 7, false),
            Some(Action::Hide) if self.tray.available() => self.request_close(false),
            Some(Action::Quit) => {
                eprintln!("egui: quit requested from tray, awaiting confirmation");
                self.compact = false;
                self.preferences = false;
                self.confirm = false;
                self.closing = true;
                self.show(ctx, 1, false);
            }
            Some(Action::Start) if !self.sim => {
                self.start = !self.start;
                self.save_start();
            }
            Some(Action::Volume) if state.live => self.show(ctx, 1, true),
            Some(Action::Mute) if state.live => self.submit(Edit::MonitorMute(0)),
            Some(Action::Wheel(d)) if state.live => {
                let mut s = self.shared.0.lock().unwrap();
                if s.live
                    && let Some(m) = &s.mixer
                {
                    s.pending = Some(Command::Edit(wheel(m, d)));
                    self.shared.1.notify_all();
                }
            }
            Some(Action::Mute | Action::Volume | Action::Wheel(_)) => {
                self.show(ctx, 1, false);
                self.confirm = true;
            }
            _ => {}
        }
        if !self.tray.available() {
            self.hidden = false;
        }
    }
}
pub fn run(app: App) -> eframe::Result {
    let app = Rc::new(RefCell::new(app));
    loop {
        if app.borrow().exit {
            return Ok(());
        }
        if app.borrow().hidden {
            app.borrow_mut().pump(None);
            continue;
        }
        let (size, min) = ([1120., 810.], [620., 460.]);
        let options = eframe::NativeOptions {
            run_and_return: true,
            viewport: egui::ViewportBuilder::default()
                .with_app_id("io.github.m411s.ScarlettRsEgui")
                .with_icon(crate::design::app_icon())
                .with_inner_size(size)
                .with_min_inner_size(min),
            ..Default::default()
        };
        let instance = app.clone();
        eframe::run_native(
            "scarlett-rs · egui",
            options,
            Box::new(move |cc| {
                instance.borrow().prefs.apply(&cc.egui_ctx);
                Ok(Box::new(Window(instance)))
            }),
        )?;
        if !app.borrow().hidden {
            if !app.borrow().exit {
                eprintln!("egui: event loop returned without a close request");
                std::process::exit(1);
            }
            return Ok(());
        }
    }
}
#[test]
fn wheel_keeps_balance_at_both_limits() {
    use scarlett_rs_core::{Backend, Simulator};
    let mut m = Mixer::new(Simulator::default().state().unwrap());
    m.state.gain[..2].copy_from_slice(&[-127, -120]);
    for (delta, left, right) in [(-1, -127, -120), (1, -126, -119), (120, -7, 0), (1, -7, 0)] {
        m = m.edited(wheel(&m, delta)).unwrap();
        assert_eq!(m.state.gain[..2], [left, right]);
    }
}
