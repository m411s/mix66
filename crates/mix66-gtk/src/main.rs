//! Native GTK frontend. All hardware operations run on the shared desktop worker.
use gtk::{
    Orientation::{Horizontal, Vertical},
    gdk, glib,
    prelude::*,
};
use mix66_core::{
    Edit, Listen, Mixer, Profile, bus_name, dbfs, default_profile, profile, profiles,
};
use mix66_desktop::{
    i18n::{self, tr},
    session::{self, Command, Shared},
    settings::{self, Icon, Lang, Settings, Theme},
    tray::{Action, State, Tray},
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
    Auto(bool),
    Login(bool),
    Close,
    Quit,
    Exit,
}
type Tx = Sender<Event>;

struct App {
    win: gtk::ApplicationWindow,
    main: gtk::Box,
    status: gtk::Label,
    shared: Shared,
    tray: Tray,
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
                Edit::Fader(..) | Edit::Monitors(_) | Edit::Output(..) | Edit::Matrix(..)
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
                if (p == VOLUME) != (self.page == VOLUME) {
                    self.win.set_default_size(
                        if p == VOLUME { 480 } else { 1120 },
                        if p == VOLUME { 180 } else { 810 },
                    );
                }
                if p != self.page {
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
                    self.command(Command::Edit(m.output_fader(i, v, self.prefs.monitor_link)))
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
                    self.command(Command::Edit(mix66_core::Edit::Routes(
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
            Pref(p) => {
                match p.save() {
                    Ok(()) => {
                        self.prefs = p;
                        theme(p.theme);
                        palette(&self.win, p.theme);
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
            Action::Open => self.handle(Event::Page(0)),
            Action::Settings => self.handle(Event::Page(SETTINGS)),
            Action::Hide => self.handle(Event::Close),
            Action::Quit => self.handle(Event::Quit),
            Action::Start => self.handle(Event::Login(!settings::enabled())),
            _ if !self.live => self.arm(),
            Action::Volume => self.handle(Event::Page(VOLUME)),
            Action::Mute => self.handle(Event::Edit(Edit::MonitorMute)),
            Action::Wheel(d) => {
                if let Some(m) = &self.last {
                    let gain = &m.state.gain;
                    self.command(Command::Edit(Edit::Monitors(
                        (gain[0].max(gain[1]) + d).clamp(-127, 0),
                    )));
                }
            }
        }
    }
    fn tick(&mut self) {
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
        .title(if sim.is_some() {
            "Mix 6i6 · GTK · Simulator"
        } else {
            "Mix 6i6 · GTK"
        })
        .default_width(1120)
        .default_height(810)
        .build();
    win.add_css_class("mix66");
    palette(&win, prefs.theme);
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
        page: 0,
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
        glib::ControlFlow::Continue
    });
}
fn main() {
    mix66_desktop::init_gtk();
    let mut args = std::env::args().skip(1).peekable();
    let (mut sim, mut hidden) = (None, false);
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
            "--tray" => hidden = true,
            "--profiles" => {
                for p in profiles() {
                    println!("{}  {}", p.id, p.name)
                }
                return;
            }
            "--help" => {
                println!("mix66-gtk [--simulate [PROFILE]] [--tray] [--profiles]");
                return;
            }
            _ => {
                eprintln!("Unknown argument: {arg}");
                std::process::exit(2)
            }
        }
    }
    let app = gtk::Application::builder()
        .application_id(if sim.is_some() {
            "io.github.m411s.Mix66Gtk.Simulator"
        } else {
            "io.github.m411s.Mix66Gtk"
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
