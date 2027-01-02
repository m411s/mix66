//! Native GTK frontend. All hardware operations run on the shared desktop worker.
use gtk::{
    Orientation::{Horizontal, Vertical},
    gdk, glib,
    prelude::*,
};
use scarlett_rs_core::{
    Edit, Listen, Mixer, Profile, bus_name, dbfs, default_profile, profile, profiles,
};
use scarlett_rs_desktop::{
    i18n::{self, tr},
    session::{self, Command, Shared},
    settings::{self, Icon, Lang, Scheme, Settings, Theme},
    tray::{Action, State, Tray},
    updates::{self, Updates},
};
use std::{
    cell::Cell,
    collections::BTreeMap,
    rc::Rc,
    sync::mpsc::{self, Receiver, Sender},
    time::{Duration, Instant},
};
mod mixer;
mod pages;
mod ui;
use ui::*;

const TABS: [&str; 8] = [
    "Mixer",
    "Monitors",
    "Levels",
    "Matrix",
    "Outputs",
    "Inputs",
    "USB recording",
    "Routing",
];
const SETTINGS: usize = 8;
const VOLUME: usize = 9;
type Routes = BTreeMap<usize, String>;
#[derive(Clone)]
enum Event {
    Page(usize),
    Bus(usize),
    Edit(Edit),
    Output(usize, i32),
    Route(usize, String),
    Apply,
    Confirm(Routes, u64),
    Discard,
    Lock,
    Arm(u64),
    Reload,
    Select(&'static Profile),
    Pref(Settings),
    Update(updates::Action),
    Auto(bool),
    Login(bool),
    Close,
    Quit,
    Exit,
}
type Tx = Sender<Event>;

struct Auxiliary {
    window: gtk::Window,
    widgets: Widgets,
    status: gtk::Label,
}
struct App {
    aux: [Option<Auxiliary>; 2],
    poll: Instant,
    win: gtk::ApplicationWindow,
    main: gtk::Box,
    status: gtk::Label,
    shared: Shared,
    tray: Tray,
    updates: Updates,
    sim: bool,
    tx: Tx,
    rx: Receiver<Event>,
    prefs: Settings,
    page: usize,
    bus: usize,
    routes: Routes,
    generation: u64,
    dirty: bool,
    widgets: Widgets,
    last: Option<Mixer>,
    live: bool,
    error: String,
    modal: Rc<Cell<bool>>,
}

impl App {
    fn ask(&mut self, title: &str, body: &str, ok: &str, event: Event) {
        self.win.present();
        self.modal.set(true);
        let busy = self.modal.clone();
        let tx = self.tx.clone();
        let d = gtk::AlertDialog::builder()
            .message(tr(title))
            .detail(body)
            .buttons([tr("Cancel"), tr(ok)])
            .default_button(0)
            .cancel_button(0)
            .modal(true)
            .build();
        d.choose(Some(&self.win), None::<&gtk::gio::Cancellable>, move |r| {
            busy.set(false);
            if matches!(r, Ok(1)) {
                let _ = tx.send(event);
            }
        });
    }
    fn arm(&mut self) {
        self.ask(
            "Enable Scarlett controls?",
            tr("Use one controller at a time. Lower your monitor volume first."),
            "Enable live controls",
            Event::Arm(self.generation),
        )
    }
    fn command(&mut self, cmd: Command) {
        let (lock, cv) = &*self.shared;
        let s = cv
            .wait_while(lock.lock().unwrap(), |s| s.pending.is_some())
            .unwrap();
        if s.generation != self.generation || s.mixer.is_none() {
            self.dirty = true;
            return;
        }
        let mut s = s;
        if let Command::Edit(ref e) = cmd {
            if !s.live {
                return;
            }
            self.dirty |= !matches!(
                e,
                Edit::Fader(..) | Edit::Monitors(..) | Edit::Output(..) | Edit::Matrix(..)
            );
        } else {
            self.dirty = true;
        }
        s.pending = Some(cmd);
        cv.notify_all();
        let s = cv.wait_while(s, |s| s.pending.is_some()).unwrap();
        if !s.message.is_empty() {
            self.dirty = true;
        }
        self.last = s.mixer.clone();
    }
    fn handle(&mut self, event: Event) {
        use Event::*;
        self.error.clear();
        match event {
            Page(p) => {
                if p >= SETTINGS {
                    let aux = self.aux[p - SETTINGS].get_or_insert_with(|| {
                        let window = gtk::Window::builder()
                            .transient_for(&self.win)
                            .hide_on_close(true)
                            .default_width(620)
                            .default_height(if p == VOLUME { 165 } else { 700 })
                            .build();
                        window.add_css_class("scarlett-rs");
                        Auxiliary {
                            window,
                            widgets: Widgets::default(),
                            status: label("", "warning"),
                        }
                    });
                    aux.window.present();
                    self.dirty = true;
                    return;
                }
                if p != self.page {
                    if !self.sim
                        && let Err(e) = settings::remember(p)
                    {
                        self.error = e.to_string();
                    }
                    self.widgets.scroll = None;
                    self.widgets.bank = None;
                }
                self.page = p;
                self.dirty = true;
                self.win.present();
            }
            Bus(b) => {
                self.bus = b;
                self.dirty = true;
            }
            Edit(e) => self.command(Command::Edit(e)),
            Output(i, v) => {
                if let Some(m) = &self.last {
                    self.command(Command::Edit(m.output_fader(
                        i,
                        v,
                        self.prefs.linked(i / 2 * 2),
                    )))
                }
            }
            Route(i, v) => {
                if let Some(m) = &self.last {
                    if m.state.routes[i] == v {
                        self.routes.remove(&i);
                    } else {
                        self.routes.insert(i, v);
                    }
                    self.dirty = true;
                }
            }
            Discard => {
                self.routes.clear();
                self.dirty = true;
            }
            Apply => {
                if let Some(m) = &self.last {
                    let mut body = tr("Lower monitor volume before applying routes.").to_owned();
                    for (&i, name) in &self.routes {
                        let (kind, n) = m.state.profile.destination(i);
                        body += &format!("\n{} {n}    {} → {name}", tr(kind), m.state.routes[i]);
                    }
                    self.ask(
                        "Apply changes?",
                        &body,
                        "Apply",
                        Confirm(self.routes.clone(), self.generation),
                    )
                }
            }
            Confirm(r, g) => {
                if self.generation == g && self.routes == r && self.live {
                    self.command(Command::Edit(scarlett_rs_core::Edit::Routes(
                        r.into_iter().collect(),
                    )));
                    if self
                        .last
                        .as_ref()
                        .is_some_and(|m| self.routes.iter().all(|(&i, v)| m.state.routes[i] == *v))
                    {
                        self.routes.clear();
                    }
                    self.dirty = true;
                }
            }
            Lock if !self.live => self.arm(),
            Lock | Reload => self.command(Command::Reload),
            Arm(g) => {
                if g == self.generation {
                    self.command(Command::Arm)
                }
            }
            Select(p) => self.command(Command::Select(p)),
            Update(a) => {
                let blocked = !self.routes.is_empty() || self.modal.get() || {
                    let s = self.shared.0.lock().unwrap();
                    s.pending.is_some()
                        || (!self.sim && s.mixer.as_ref().is_some_and(Mixer::isolated))
                };
                self.updates.act(a, blocked);
                self.dirty = true;
            }
            Pref(mut p) => {
                match p.update(self.prefs) {
                    Ok(()) => {
                        self.prefs = p;
                        theme(p.theme);
                        palette(&self.win, p);
                        i18n::set(p.language)
                    }
                    Err(e) => self.error = e.to_string(),
                }
                self.dirty = true;
            }
            Auto(on) => {
                let mut s = self.shared.0.lock().unwrap();
                if s.generation == self.generation
                    && let Some(a) = s.startup.as_mut()
                    && let Err(e) = a.save(on)
                {
                    self.error = e.to_string()
                }
                self.dirty = true;
            }
            Login(on) => {
                if !self.sim
                    && let Err(e) = settings::autostart(on)
                {
                    self.error = e.to_string()
                }
                self.dirty = true;
            }
            Close if self.tray.available() => self.win.set_visible(false),
            Close | Quit
                if !self.routes.is_empty()
                    || (!self.sim && self.last.as_ref().is_some_and(Mixer::isolated)) =>
            {
                let mut body =
                    tr("Closing now leaves hardware gains at their current values.").to_owned();
                if !self.routes.is_empty() {
                    body += "\n";
                    body += tr("Pending changes will be discarded.")
                }
                self.ask("Quit mixer?", &body, "Quit", Exit)
            }
            Exit | Close | Quit => self.win.application().unwrap().quit(),
        }
    }

    fn tray_action(&mut self, a: Action) {
        match a {
            Action::Open => self.win.present(),
            Action::Updates => {
                self.handle(Event::Page(SETTINGS));
                self.handle(Event::Update(updates::Action::Check));
            }
            Action::Settings => self.handle(Event::Page(SETTINGS)),
            Action::Hide => self.handle(Event::Close),
            Action::Quit => self.handle(Event::Quit),
            Action::Start => self.handle(Event::Login(!settings::enabled())),
            _ if !self.live => self.arm(),
            Action::Volume => self.handle(Event::Page(VOLUME)),
            Action::Mute => self.handle(Event::Edit(Edit::MonitorMute(0))),
            Action::Wheel(d) => {
                if let Some(m) = &self.last {
                    let gain = &m.state.gain;
                    self.command(Command::Edit(Edit::Monitors(
                        0,
                        (gain[0].max(gain[1]) + d).clamp(-127, 0),
                    )));
                }
            }
        }
    }
    fn tick(&mut self) {
        self.dirty |= self.updates.poll();
        if self.poll.elapsed() >= Duration::from_millis(500) {
            self.poll = Instant::now();
            if self.prefs.pull() {
                theme(self.prefs.theme);
                palette(&self.win, self.prefs);
                i18n::set(self.prefs.language);
                self.dirty = true;
            }
        }
        let (m, g, live, message, auto) = {
            let s = self.shared.0.lock().unwrap();
            (
                s.mixer.clone(),
                s.generation,
                s.live,
                s.message.clone(),
                s.startup.as_ref().map(|a| a.enabled),
            )
        };
        if self.generation != g || self.last.is_some() != m.is_some() {
            self.routes.clear();
            self.bus = 0;
            self.dirty = true;
            self.generation = g;
            while self.rx.try_recv().is_ok() {}
        }
        if self.live != live {
            self.live = live;
            self.dirty = true
        }
        if let (Some(prev), Some(next)) = (&self.last, &m)
            && (!prev.state.same_controls(&next.state) || prev.state.sync != next.state.sync)
        {
            self.dirty = true
        }
        self.last = m;
        let mut state = State {
            update: self.updates.available(),
            prefs: self.prefs,
            sim: self.sim,
            start: settings::enabled(),
            live,
            ..State::default()
        };
        if let Some(m) = &self.last {
            state.gain.copy_from_slice(&m.state.gain[..2]);
            state.mute.copy_from_slice(&m.effective().mute[..2]);
            self.widgets.refresh(m);
            for aux in self.aux.iter_mut().flatten() {
                aux.widgets.refresh(m);
            }
        }
        self.tray.sync(state);
        if !self.tray.available() && !self.win.is_visible() {
            self.win.present()
        }
        if self.dirty {
            self.dirty = false;
            let offsets = [self.widgets.scroll.as_ref(), self.widgets.bank.as_ref()]
                .map(|a| a.map_or(0., |v| v.value()));
            self.widgets = Widgets::default();
            while let Some(w) = self.main.first_child() {
                self.main.remove(&w)
            }
            let mut view = View {
                update: self.updates.available(),
                tx: &self.tx,
                prefs: self.prefs,
                sim: self.sim,
                live,
                auto,
                bus: self.bus,
                page: self.page,
                routes: &self.routes,
                widgets: &mut self.widgets,
            };
            view.build(&self.main, self.last.as_ref());
            for (i, aux) in self.aux.iter_mut().enumerate() {
                let Some(aux) = aux else { continue };
                if !aux.window.is_visible() {
                    continue;
                }
                let prefs = i == 0;
                let title = tr(if prefs { "Settings" } else { "Monitor volume" });
                aux.window.set_title(Some(title));
                palette(&aux.window, self.prefs);
                aux.widgets = Widgets::default();
                let mut side = View {
                    page: SETTINGS + i,
                    widgets: &mut aux.widgets,
                    ..view
                };
                let content = column(12);
                let head = row(10);
                head.append(&brand());
                head.append(&label(title, "brand"));
                content.append(&head);
                if prefs {
                    content.append(&update_panel(&self.updates, &self.tx));
                    side.settings(&content);
                    if let Some(m) = &self.last {
                        let panel = panel("Diagnostics", "digital");
                        let info = label("", "sub");
                        panel.append(&info);
                        content.append(&panel);
                        side.widgets.readouts.push(Box::new(move |m| {
                            let t = scarlett_rs_core::diagnostics(&m.effective());
                            if t != info.text() {
                                info.set_label(&t)
                            }
                        }));
                        side.widgets.refresh(m);
                    }
                } else if let Some(m) = &self.last {
                    content.append(&side.master(m, 0));
                    side.widgets.refresh(m);
                } else {
                    content.append(&label(tr("Connecting…"), "sub"));
                }
                let container = column(6);
                container.append(
                    &gtk::ScrolledWindow::builder()
                        .child(&content)
                        .vexpand(true)
                        .build(),
                );
                aux.window.set_child(Some(&container));
                aux.status = label("", "warning");
                aux.status.set_wrap(true);
                container.append(&aux.status);
            }
            for (adjustment, value) in [&self.widgets.scroll, &self.widgets.bank]
                .into_iter()
                .zip(offsets)
            {
                if let Some(adj) = adjustment
                    && value > 0.
                {
                    let restore = Cell::new(true);
                    adj.connect_changed(move |a| {
                        if a.upper() > a.page_size() && restore.replace(false) {
                            a.set_value(value)
                        }
                    });
                }
            }
            if let Some(m) = &self.last {
                self.widgets.refresh(m)
            }
        }
        let msg = if self.error.is_empty() {
            tr(&message)
        } else {
            &self.error
        };
        for aux in self.aux.iter().flatten() {
            aux.status.set_label(msg);
            aux.status.set_visible(!msg.is_empty());
        }
        self.status.set_label(msg);
        self.status.set_visible(!msg.is_empty());
        while let Ok(a) = self.tray.rx.try_recv() {
            if !self.modal.get() {
                self.tray_action(a)
            }
        }
        while let Ok(e) = self.rx.try_recv() {
            if !self.modal.get() {
                self.handle(e)
            }
        }
    }
}
fn start(app: &gtk::Application, sim: Option<&'static Profile>, hidden: bool) {
    if let Some(win) = app.active_window() {
        win.present();
        return;
    }
    let prefs = Settings::load();
    i18n::set(prefs.language);
    theme(prefs.theme);
    let css = gtk::CssProvider::new();
    css.load_from_string(include_str!("style.css"));
    gtk::style_context_add_provider_for_display(
        &gdk::Display::default().unwrap(),
        &css,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
    let win = gtk::ApplicationWindow::builder()
        .application(app)
        .icon_name("scarlett-rs")
        .title(if sim.is_some() {
            "scarlett-rs · GTK · Simulator"
        } else {
            "scarlett-rs · GTK"
        })
        .default_width(1120)
        .default_height(810)
        .build();
    win.add_css_class("scarlett-rs");
    palette(&win, prefs);
    let root = column(6);
    let main = column(10);
    main.set_vexpand(true);
    let status = label("", "warning");
    status.set_wrap(true);
    root.append(&main);
    root.append(&status);
    win.set_child(Some(&root));
    let (tx, rx) = mpsc::channel();
    let close = tx.clone();
    win.connect_close_request(move |_| {
        let _ = close.send(Event::Close);
        glib::Propagation::Stop
    });
    let keys = gtk::EventControllerKey::new();
    let key_tx = tx.clone();
    keys.connect_key_pressed(move |_, key, _, mods| {
        if mods.contains(gdk::ModifierType::CONTROL_MASK)
            && let Some(c) = key.to_unicode()
            && let Some(i) = "12345678,".find(c)
        {
            let _ = key_tx.send(Event::Page(i));
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    });
    win.add_controller(keys);
    let shared = session::start(sim);
    let sim = sim.is_some();
    let tray = Tray::new(State {
        sim,
        prefs,
        ..State::default()
    });
    if !hidden || !tray.available() {
        win.present()
    }
    let mut controller = App {
        win,
        main,
        status,
        shared,
        tray,
        sim,
        tx,
        rx,
        prefs,
        page: if sim { 0 } else { settings::last_tab() },
        updates: Updates::default(),
        aux: [None, None],
        poll: Instant::now(),
        bus: 0,
        routes: Routes::new(),
        generation: 0,
        dirty: true,
        widgets: Widgets::default(),
        last: None,
        live: false,
        error: String::new(),
        modal: Rc::default(),
    };
    glib::timeout_add_local(Duration::from_millis(32), move || {
        controller.tick();
        #[cfg(target_os = "linux")]
        updates::rollback::healthy();
        glib::ControlFlow::Continue
    });
}
fn main() {
    scarlett_rs_desktop::init_gtk();
    let mut args = std::env::args().skip(1).peekable();
    let (mut sim, mut hidden) = (None, false);
    let mut probe = false;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--simulate" => {
                sim = Some(if args.peek().is_some_and(|s| !s.starts_with('-')) {
                    let id = args.next().unwrap();
                    profile(&id).unwrap_or_else(|| {
                        eprintln!("Unknown profile: {id}");
                        std::process::exit(2)
                    })
                } else {
                    default_profile()
                })
            }
            "--probe" => probe = true,
            "--tray" => hidden = true,
            "--version" => {
                println!("scarlett-rs {}", updates::VERSION);
                return;
            }
            "--profiles" => {
                for p in profiles() {
                    println!("{}  {}", p.id, p.name)
                }
                return;
            }
            "--help" => {
                println!("scarlett-rs [--simulate [PROFILE]] [--tray] [--profiles] [--probe]");
                return;
            }
            _ => {
                eprintln!("Unknown argument: {arg}");
                std::process::exit(2)
            }
        }
    }
    if probe {
        match scarlett_rs_core::probe(sim) {
            Ok(d) => println!("{d}"),
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1)
            }
        }
        return;
    }
    #[cfg(target_os = "linux")]
    updates::rollback::startup();
    let app = gtk::Application::builder()
        .application_id(if sim.is_some() {
            "io.github.m411s.ScarlettRs.Simulator"
        } else {
            "io.github.m411s.ScarlettRs"
        })
        .build();
    app.connect_activate(move |a| start(a, sim, hidden));
    app.run_with_args::<&str>(&[]);
}

#[cfg(test)]
mod tests;
fn gain(value: f64) -> f32 {
    ((value * 2.).round() / 2.) as f32
}
