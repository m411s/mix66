use super::*;
pub fn theme(t: Theme) {
    if let Some(s) = gtk::Settings::default() {
        s.reset_property("gtk-theme-name");
        let name = "gtk-interface-color-scheme";
        if let Some(prop) = s.find_property(name) {
            s.reset_property(name);
            if t != Theme::System
                && let Some(value) = glib::EnumClass::with_type(prop.value_type()).and_then(|c| {
                    c.to_value_by_nick(if t == Theme::Dark { "dark" } else { "light" })
                })
            {
                s.set_property("gtk-theme-name", "Adwaita");
                s.set_property_from_value(name, &value);
            }
        } else {
            s.reset_property("gtk-application-prefer-dark-theme");
            if t != Theme::System {
                s.set_property("gtk-theme-name", "Adwaita");
                s.set_property("gtk-application-prefer-dark-theme", t == Theme::Dark);
            }
        }
    }
}
pub fn palette(win: &impl IsA<gtk::Widget>, prefs: Settings) {
    let t = prefs.theme;
    win.remove_css_class("graphite");
    if prefs.scheme == Scheme::Graphite {
        win.add_css_class("graphite");
    }
    win.remove_css_class("dark");
    win.remove_css_class("light");
    match t {
        Theme::Dark => win.add_css_class("dark"),
        Theme::Light => win.add_css_class("light"),
        _ => {}
    }
}
pub fn row(gap: i32) -> gtk::Box {
    gtk::Box::new(Horizontal, gap)
}
pub fn column(gap: i32) -> gtk::Box {
    gtk::Box::new(Vertical, gap)
}
pub fn label(text: &str, class: &str) -> gtk::Label {
    let l = gtk::Label::new(Some(text));
    if !class.is_empty() {
        l.add_css_class(class)
    }
    l
}
pub fn spacer() -> gtk::Box {
    let b = row(0);
    b.set_hexpand(true);
    b
}
pub fn panel(name: &str, color: &str) -> gtk::Box {
    let b = column(10);
    b.add_css_class("panel");
    b.add_css_class(color);
    let l = label(tr(name), "heading");
    l.set_xalign(0.);
    b.append(&l);
    b
}
pub fn btn(title: &str, tx: &Tx, event: Event) -> gtk::Button {
    let b = gtk::Button::with_label(tr(title));
    let tx = tx.clone();
    b.connect_clicked(move |_| {
        let _ = tx.send(event.clone());
    });
    b
}
pub fn choice(title: &str, active: bool, tx: &Tx, e: Event) -> gtk::Button {
    let b = btn(title, tx, e);
    if active {
        b.add_css_class("chosen")
    }
    b
}
pub fn check(title: &str, on: bool, tx: &Tx, e: Event) -> gtk::CheckButton {
    let b = gtk::CheckButton::with_label(tr(title));
    b.set_active(on);
    let tx = tx.clone();
    b.connect_toggled(move |_| {
        let _ = tx.send(e.clone());
    });
    b
}
pub fn slider(vertical: bool, lo: f64, hi: f64, step: f64, value: f64) -> gtk::Scale {
    let s = gtk::Scale::with_range(if vertical { Vertical } else { Horizontal }, lo, hi, step);
    s.set_round_digits(if step == 1. { 0 } else { 1 });
    s.set_has_origin(!vertical);
    s.set_value(value);
    s.set_inverted(vertical);
    if vertical {
        s.set_vexpand(true);
        s.set_size_request(34, 172);
        s.add_css_class("fader")
    } else {
        s.set_hexpand(true);
        s.set_size_request(85, -1);
    }
    s
}

pub fn numeric(scale: &gtk::Scale) -> gtk::Entry {
    let entry = gtk::Entry::builder()
        .width_chars(7)
        .max_width_chars(8)
        .tooltip_text("dB · Enter")
        .build();
    entry.add_css_class("numeric");
    let refresh = |s: &gtk::Scale, e: &gtk::Entry| e.set_text(&format!("{} dB", gain(s.value())));
    refresh(scale, &entry);
    let weak = entry.downgrade();
    scale.connect_value_changed(move |s| {
        if let Some(e) = weak.upgrade() {
            refresh(s, &e)
        }
    });
    let s = scale.clone();
    entry.connect_has_focus_notify(move |e| {
        if !e.has_focus() {
            refresh(&s, e)
        }
    });
    let s = scale.clone();
    entry.connect_activate(move |e| {
        let a = s.adjustment();
        if let Ok(v) = e
            .text()
            .trim_end_matches("dB")
            .trim()
            .replace(',', ".")
            .parse::<f64>()
            && s.is_sensitive()
            && (a.lower()..=a.upper()).contains(&v)
        {
            s.set_value((v / a.step_increment()).round() * a.step_increment());
        }
        refresh(&s, e);
        e.select_region(0, -1);
    });
    scale
        .bind_property("sensitive", &entry, "sensitive")
        .sync_create()
        .build();
    entry
}
fn ribbon(row: &gtk::Box) -> gtk::ScrolledWindow {
    gtk::ScrolledWindow::builder()
        .child(row)
        .vscrollbar_policy(gtk::PolicyType::Never)
        .propagate_natural_height(true)
        .build()
}
pub fn brand(scheme: Scheme) -> gtk::DrawingArea {
    let icon = gtk::DrawingArea::builder()
        .content_width(34)
        .content_height(34)
        .valign(gtk::Align::Center)
        .build();
    icon.set_draw_func(move |_, c, _, _| {
        use std::f64::consts::FRAC_PI_2 as q;
        if scheme == Scheme::Scarlett {
            c.set_source_rgb(0.84, 0.09, 0.19);
        } else {
            c.set_source_rgb(0.77, 0.79, 0.81);
        }
        for (x, y, a) in [
            (25., 9., -q),
            (25., 25., 0.),
            (9., 25., q),
            (9., 9., 2. * q),
        ] {
            c.arc(x, y, 9., a, a + q);
        }
        let _ = c.fill();
        if scheme == Scheme::Scarlett {
            c.set_source_rgb(1., 1., 1.);
        } else {
            c.set_source_rgb(0.12, 0.13, 0.14);
        }
        for (x, y) in [(9., 12.), (17., 21.), (25., 15.)] {
            c.rectangle(x - 1., 7., 2., 20.);
            c.rectangle(x - 3., y - 3., 6., 7.);
        }
        let _ = c.fill();
    });
    icon
}
pub enum Signal {
    Slot(usize),
    Source(String),
}
struct Meter {
    source: Signal,
    area: gtk::DrawingArea,
    text: gtk::Label,
    values: Rc<Cell<(f32, f32)>>,
    until: Instant,
}
impl Meter {
    fn update(&mut self, m: &Mixer) {
        let raw = match &self.source {
            Signal::Slot(i) => Some(m.state.meters[*i]),
            Signal::Source(name) => m.state.level(name),
        };
        let level = raw.map(dbfs).unwrap_or(f32::NEG_INFINITY);
        let mut peak = self.values.get().1;
        if level >= peak || Instant::now() >= self.until || raw.is_none() {
            peak = level;
            self.until = Instant::now() + Duration::from_millis(850);
        }
        if self.values.replace((level, peak)) != (level, peak) {
            self.area.queue_draw();
        }
        let text = if raw.is_none() {
            "—".to_owned()
        } else if peak.is_finite() {
            format!("{peak:.1}")
        } else {
            "−∞".to_owned()
        };
        if self.text.text() != text {
            self.text.set_label(&text)
        }
    }
}
type Readout = Box<dyn Fn(&Mixer)>;
#[derive(Default)]
pub struct Widgets {
    meters: Vec<Meter>,
    pub readouts: Vec<Readout>,
    pub scroll: Option<gtk::Adjustment>,
    pub bank: Option<gtk::Adjustment>,
    pub outputs: Vec<(usize, bool, gtk::Scale, gtk::Label)>,
    pub updating: Rc<Cell<bool>>,
}
impl Widgets {
    pub fn refresh(&mut self, m: &Mixer) {
        self.updating.set(true);
        for update in &self.readouts {
            update(m)
        }
        for meter in &mut self.meters {
            meter.update(m)
        }
        let g = &m.state.gain;
        for &(i, master, ref s, ref l) in &self.outputs {
            let (v, text) = if master {
                (
                    g[i].max(g[i + 1]),
                    format!("L {}   R {} dB", g[i], g[i + 1]),
                )
            } else {
                (g[i], format!("{} dB", g[i]))
            };
            if s.value() != v as f64 {
                s.set_value(v as f64)
            }
            if l.text() != text {
                l.set_label(&text)
            }
        }
        self.updating.set(false);
    }
}
pub struct View<'a> {
    pub tx: &'a Tx,
    pub prefs: Settings,
    pub update: bool,
    pub sim: bool,
    pub live: bool,
    pub auto: Option<bool>,
    pub bus: usize,
    pub page: usize,
    pub routes: &'a Routes,
    pub widgets: &'a mut Widgets,
}
impl View<'_> {
    pub fn meter(&mut self, source: Signal, vertical: bool) -> (gtk::DrawingArea, gtk::Label) {
        let area = gtk::DrawingArea::new();
        area.set_hexpand(!vertical);
        area.set_vexpand(vertical);
        area.set_size_request(
            if vertical { 12 } else { 98 },
            if vertical { 160 } else { 15 },
        );
        let values = Rc::new(Cell::new((f32::NEG_INFINITY, f32::NEG_INFINITY)));
        let read = values.clone();
        area.set_draw_func(move |_, cr, w, h| {
            let (w, h) = (w as f64, h as f64);
            let (level, peak) = read.get();
            let n = if vertical { 60 } else { 48 };
            for i in 0..n {
                let t = i as f64 / n as f64;
                let (r, g, b) = if level as f64 <= 60. * (t - 1.) {
                    (0.235, 0.24, 0.25)
                } else if t >= 0.95 {
                    (1., 0.27, 0.36)
                } else if t >= 0.8 {
                    (1., 0.75, 0.24)
                } else {
                    (0.45, 0.76, 0.57)
                };
                cr.set_source_rgb(r, g, b);
                if vertical {
                    let step = h / n as f64;
                    cr.rectangle(0., h * (1. - t) - step, w, step - 0.6)
                } else {
                    cr.rectangle(w * t, 0., w / n as f64 - 1., h)
                }
                let _ = cr.fill();
            }
            if peak > -60. {
                let t = 1. + peak as f64 / 60.;
                cr.set_source_rgb(1., 1., 1.);
                if vertical {
                    cr.rectangle(0., (h - 2.) * (1. - t), w, 2.)
                } else {
                    cr.rectangle((w - 2.) * t, 0., 2., h)
                }
                let _ = cr.fill();
            }
        });
        let text = label("—", "numeric");
        text.set_width_chars(5);
        self.widgets.meters.push(Meter {
            source,
            area: area.clone(),
            text: text.clone(),
            values,
            until: Instant::now(),
        });
        (area, text)
    }
    pub fn line(&mut self, signal: Signal) -> gtk::Box {
        let r = row(6);
        let (a, t) = self.meter(signal, false);
        r.append(&a);
        r.append(&t);
        r.append(&label("dBFS", "sub"));
        r
    }
    pub fn build(&mut self, root: &gtk::Box, model: Option<&Mixer>) {
        let head = row(10);
        head.append(&brand(self.prefs.scheme));
        head.append(&label("scarlett-rs", "brand"));
        if self.page == VOLUME
            && self.live
            && let Some(m) = model
        {
            let b = panel("Monitor volume", "out");
            b.append(&self.master(m, 0));
            b.append(&btn("Open mixer", self.tx, Event::Page(0)));
            root.append(&b);
            return;
        }
        if let Some(m) = model {
            if self.sim {
                let names: Vec<_> = profiles().iter().map(|p| p.name).collect();
                let select = gtk::DropDown::from_strings(&names);
                select.set_selected(
                    profiles()
                        .iter()
                        .position(|p| p == m.state.profile)
                        .unwrap() as u32,
                );
                let tx = self.tx.clone();
                select.connect_selected_notify(move |s| {
                    if let Some(p) = profiles().get(s.selected() as usize) {
                        let _ = tx.send(Event::Select(p));
                    }
                });
                head.append(&select);
            } else {
                head.append(&label(m.state.profile.name, "sub"))
            }
            head.append(&spacer());
            head.append(&label(&format!("Sync   /   {}", tr(&m.state.sync)), "tag"));
            if self.sim {
                head.append(&label("SIMULATOR", "warning"))
            } else {
                if self.live {
                    head.append(&label("LIVE", "accent"))
                }
                let lock = btn(
                    if self.live {
                        "Lock"
                    } else {
                        "Read only  /  Enable controls"
                    },
                    self.tx,
                    Event::Lock,
                );
                lock.set_sensitive(!self.live || !m.isolated());
                head.append(&lock)
            }
        } else {
            head.append(&label(tr("Connecting…"), "tag"));
            head.append(&spacer());
        }
        let prefs = choice(
            if self.update {
                "Update available"
            } else {
                "Settings"
            },
            self.page == SETTINGS,
            self.tx,
            Event::Page(SETTINGS),
        );
        prefs.set_tooltip_text(Some("Ctrl+,"));
        head.append(&prefs);
        root.append(&ribbon(&head));
        let nav = row(3);
        nav.add_css_class("nav");
        for (i, t) in TABS.iter().enumerate() {
            let b = choice(t, self.page == i, self.tx, Event::Page(i));
            b.set_sensitive(model.is_some());
            b.set_tooltip_text(Some(&format!("Ctrl+{}", i + 1)));
            nav.append(&b)
        }
        root.append(&ribbon(&nav));
        let body = column(10);
        let sc = gtk::ScrolledWindow::builder()
            .child(&body)
            .vexpand(true)
            .hexpand(true)
            .build();
        self.widgets.scroll = Some(sc.vadjustment());
        root.append(&sc);
        if self.page == SETTINGS || model.is_none() {
            self.settings(&body);
            return;
        }
        let m = model.unwrap();
        match self.page {
            0 => self.mixer(&body, m),
            1 => {
                self.levels(&body, m, true);
                self.matrix(&body, m, true);
                self.outputs(&body, m, true);
            }
            2 => self.levels(&body, m, false),
            3 => self.matrix(&body, m, false),
            4 => self.outputs(&body, m, false),
            5 => self.inputs(&body, m),
            6 | 7 => self.routing(&body, m),
            _ => {}
        }
        let foot = row(8);
        if m.isolated() {
            let clear = btn("Clear mix isolation", self.tx, Event::Edit(Edit::Clear));
            clear.set_sensitive(self.live);
            foot.append(&label(tr("Mute / solo active"), "warning"));
            foot.append(&clear);
        }
        if !self.routes.is_empty() {
            foot.append(&label(
                &format!("{} {}", self.routes.len(), tr("pending changes")),
                "tag",
            ));
            foot.append(&spacer());
            foot.append(&btn("Discard", self.tx, Event::Discard));
            let b = btn("Apply", self.tx, Event::Apply);
            b.set_sensitive(self.live);
            b.add_css_class("chosen");
            foot.append(&b)
        } else {
            if !m.isolated() {
                let hint = label(
                    tr(if self.page == 0 {
                        "Line / Inst and Pad affect every mix. Pairing and listening controls apply to the selected mix."
                    } else {
                        "Output meters show the routed signal before analogue attenuation."
                    }),
                    "sub",
                );
                hint.set_wrap(true);
                hint.set_hexpand(true);
                hint.set_xalign(0.);
                foot.append(&hint);
            }
            foot.append(&spacer());
            let reload = btn("Reload", self.tx, Event::Reload);
            reload.set_sensitive(!self.live || !m.isolated());
            foot.append(&reload)
        }
        root.append(&ribbon(&foot));
    }
}

pub fn update_panel(u: &Updates, tx: &Tx) -> gtk::Box {
    use updates::Action::*;
    let pane = panel("Updates", "usb");
    let info = label(&u.summary(), "sub");
    info.set_wrap(true);
    info.set_xalign(0.);
    pane.append(&info);
    pane.append(&check(
        "Check automatically",
        u.automatic,
        tx,
        Event::Update(Automatic(!u.automatic)),
    ));
    let actions = row(6);
    let button = btn("Check for updates", tx, Event::Update(Check));
    button.set_sensitive(!u.busy() && !u.ready);
    actions.append(&button);
    if !u.busy() {
        if u.available() && !u.external {
            actions.append(&btn(u.install_label(), tx, Event::Update(Install)));
        }
        if u.ready || u.external {
            actions.append(&btn("Restart now", tx, Event::Update(Restart)));
        }
    }
    pane.append(&actions);
    #[cfg(target_os = "linux")]
    if u.can_restore() {
        pane.append(&btn("Restore previous version", tx, Event::Update(Restore)));
    }
    if !u.notes().is_empty() {
        let expander = gtk::Expander::new(Some(tr("Release notes")));
        let body = label(u.notes(), "sub");
        body.set_wrap(true);
        body.set_wrap_mode(gtk::pango::WrapMode::WordChar);
        body.set_max_width_chars(62);
        body.set_selectable(true);
        expander.set_child(Some(&body));
        pane.append(&expander);
    }
    pane
}
