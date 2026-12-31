use super::*;
impl View<'_> {
    pub fn buses(&self, m: &Mixer) -> gtk::Box {
        let r = row(4);
        r.append(&label("MIX", "sub"));
        for b in 0..m.state.profile.buses / 2 {
            r.append(&choice(
                &format!("{} + {}", bus_name(2 * b), bus_name(2 * b + 1)),
                b == self.bus,
                self.tx,
                Event::Bus(b),
            ))
        }
        r
    }
    pub fn pairs(&mut self, m: &Mixer, b: usize) -> gtk::Box {
        let r = row(6);
        for p in 0..m.state.profile.analogue / 2 {
            r.append(&label(&format!("IN {} + {}", 2 * p + 1, 2 * p + 2), "tag"));
            let group = row(0);
            group.add_css_class("linked");
            for (name, on) in [("2 × Mono", false), ("Stereo", true)] {
                let active = m.links[b][p] == on;
                let btn = choice(
                    name,
                    active && m.pair(p).is_some(),
                    self.tx,
                    Event::Edit(Edit::Pair(b, p, on)),
                );
                btn.set_sensitive(self.live && !active && m.pair(p).is_some());
                btn.set_tooltip_text(Some(tr("Link at lower gain. Unlink to centre.")));
                group.append(&btn);
                if self.live && m.pair(p).is_some() {
                    self.widgets.readouts.push(Box::new(move |m| {
                        let linked = m.links[b][p] == on;
                        if linked != btn.has_css_class("chosen") {
                            if linked {
                                btn.add_css_class("chosen")
                            } else {
                                btn.remove_css_class("chosen")
                            }
                            btn.set_sensitive(!linked);
                        }
                    }));
                }
            }
            r.append(&group);
        }
        r
    }
    fn channels(&self, m: &Mixer) -> gtk::MenuButton {
        let button = gtk::MenuButton::builder().label(tr("Channels")).build();
        let menu = gtk::Popover::new();
        let list = column(6);
        list.append(&label(tr("Stereo pairs"), "tag"));
        let b = self.bus;
        let n = m.state.profile.analogue / 2;
        let grouped = m.links[b][n..].iter().any(|v| *v);
        list.append(&check(
            "Group USB / S/PDIF",
            grouped,
            self.tx,
            Event::Edit(Edit::GroupDigital(!grouped)),
        ));
        for (p, (a, c)) in m.state.profile.pairs.iter().enumerate() {
            let on = m.links[b][p];
            let chk = check(
                &format!("{a} + {c}"),
                on,
                self.tx,
                Event::Edit(Edit::Pair(b, p, !on)),
            );
            chk.set_sensitive(m.pair(p).is_some());
            list.append(&chk)
        }
        menu.set_child(Some(&list));
        button.set_popover(Some(&menu));
        button.set_sensitive(self.live);
        button
    }
    pub fn link(&self) -> gtk::CheckButton {
        check(
            "OUT 1 + 2 · Stereo",
            self.prefs.monitor_link,
            self.tx,
            Event::Pref(Settings {
                monitor_link: !self.prefs.monitor_link,
                ..self.prefs
            }),
        )
    }
    pub fn level(&mut self, m: &Mixer, i: usize, vertical: bool) -> (gtk::Scale, gtk::Label) {
        let master = i == usize::MAX;
        let g = &m.state.gain;
        let value = if master { g[0].max(g[1]) } else { g[i] };
        let level = slider(vertical, -127., 0., 1., value as f64);
        let text = label("", "numeric");
        let guard = self.widgets.updating.clone();
        let tx = self.tx.clone();
        level.connect_value_changed(move |s| {
            if guard.get() {
                return;
            }
            let v = s.value().round() as i32;
            let _ = tx.send(if master {
                Event::Edit(Edit::Monitors(v))
            } else {
                Event::Output(i, v)
            });
        });
        level.set_sensitive(self.live);
        self.widgets.outputs.push((i, level.clone(), text.clone()));
        (level, text)
    }
    pub fn master(&mut self, m: &Mixer) -> gtk::Box {
        let r = row(6);
        r.append(&label("OUT 1 + 2", "tag"));
        let (s, t) = self.level(m, usize::MAX, false);
        r.append(&s);
        let button = btn("Mute monitors", self.tx, Event::Edit(Edit::MonitorMute));
        if m.effective().mute[..2] == [true, true] {
            button.add_css_class("muted")
        }
        button.set_sensitive(self.live);
        r.append(&button);
        r.append(&t);
        r
    }
    pub fn listen(&self, m: &Mixer, i: usize, out: bool) -> gtk::Box {
        let r = row(4);
        r.set_homogeneous(true);
        for (name, f) in [("M", Listen::Mute), ("S", Listen::Solo)] {
            let (active, e) = if out {
                (
                    if f == Listen::Mute {
                        m.state.mute[i]
                    } else {
                        m.outputs[i] == f
                    },
                    Edit::OutputListen(i, f),
                )
            } else {
                (
                    m.inputs[self.bus][i] == f,
                    Edit::InputListen(self.bus, i, f),
                )
            };
            let b = btn(name, self.tx, Event::Edit(e));
            b.set_tooltip_text(Some(if name == "M" { "Mute" } else { "Solo" }));
            if active {
                b.add_css_class(if name == "M" { "muted" } else { "solo" })
            } else if name == "M"
                && if out {
                    m.effective().mute[i]
                } else {
                    m.suppressed(self.bus, i)
                }
            {
                b.add_css_class("dimmed")
            }
            b.set_sensitive(self.live);
            r.append(&b)
        }
        r
    }
    pub fn preamp(&self, m: &Mixer, i: usize) -> gtk::Box {
        let r = row(4);
        if let Some(mode) = m.state.mode.get(i) {
            let list = gtk::DropDown::from_strings(&["Line", "Inst"]);
            list.set_selected(u32::from(mode == "Inst"));
            let tx = self.tx.clone();
            list.connect_selected_notify(move |s| {
                let _ = tx.send(Event::Edit(Edit::Instrument(i, s.selected() == 1)));
            });
            r.append(&list)
        }
        if let Some(&on) = m.state.pad.get(i) {
            let switch = gtk::Switch::builder()
                .active(on)
                .valign(gtk::Align::Center)
                .build();
            let tx = self.tx.clone();
            switch.connect_active_notify(move |s| {
                let _ = tx.send(Event::Edit(Edit::Pad(i, s.is_active())));
            });
            r.append(&label("Pad", "sub"));
            r.append(&switch);
        }
        r.set_sensitive(self.live);
        r
    }
    fn strip(&mut self, m: &Mixer, i: usize, out: bool) -> gtk::Box {
        let s = &m.state;
        let b = self.bus;
        let right = if out {
            None
        } else {
            m.partner(b, i).map(|(_, c)| c)
        };
        let source = if out { "OUT" } else { &s.routes[s.slot(i)] };
        let (kind, prefix, accent) = if out {
            ("MONITOR", "OUT", "out")
        } else if source.starts_with("Analogue") {
            ("ANALOG", "IN", "input")
        } else if source.starts_with("PCM") {
            ("PLAYBACK", "USB", "usb")
        } else {
            (
                "DIGITAL",
                if source.starts_with("ADAT") {
                    "ADAT"
                } else {
                    "DIG"
                },
                "digital",
            )
        };
        let number = if out {
            i + 1
        } else {
            source
                .split_whitespace()
                .last()
                .and_then(|v| v.parse().ok())
                .unwrap_or(i + 1)
        };
        let name = if right.is_some() {
            format!("{prefix} {number} + {}", number + 1)
        } else {
            format!("{prefix} {number}")
        };
        let card = column(5);
        card.add_css_class("strip");
        card.add_css_class(accent);
        card.set_hexpand(!out);
        card.append(&label(tr(kind), "category"));
        card.append(&label(&name, "channel"));
        let hardware = row(4);
        hardware.set_halign(gtk::Align::Center);
        hardware.set_height_request(35);
        if prefix == "IN" {
            for line in number - 1..number + usize::from(right.is_some()) {
                if line < s.mode.len().max(s.pad.len()) {
                    if right.is_some() {
                        let pop = gtk::Popover::new();
                        pop.set_child(Some(&self.preamp(m, line)));
                        let menu = gtk::MenuButton::builder()
                            .label(format!("IN {}", line + 1))
                            .popover(&pop)
                            .build();
                        hardware.append(&menu)
                    } else {
                        hardware.append(&self.preamp(m, line))
                    }
                }
            }
        }
        card.append(&hardware);
        let pan_box = column(0);
        pan_box.set_height_request(62);
        let middle = row(4);
        middle.set_halign(gtk::Align::Center);
        middle.set_vexpand(true);
        let peaks = row(4);
        peaks.set_halign(gtk::Align::Center);
        let readout = row(4);
        readout.set_height_request(32);
        readout.set_halign(gtk::Align::Center);
        let level = if out {
            let (level, text) = self.level(m, i, true);
            readout.append(&text);
            pan_box.set_valign(gtk::Align::Center);
            pan_box.append(&label(
                &format!("{}   ·   {}", if i == 0 { "L" } else { "R" }, s.routes[i]),
                "tag",
            ));
            level
        } else {
            let initial_gain = s.mix[i][2 * b].max(s.mix[right.unwrap_or(i)][2 * b + 1]);
            let level = slider(true, -80., 12., 0.5, initial_gain.into());
            let pan = slider(false, -184., 184., 1., m.pan[b][i] as f64);
            pan.set_has_origin(false);
            let info = row(4);
            info.append(&label(
                if right.is_some() { "Balance" } else { "Pan" },
                "sub",
            ));
            let title = |p: i32| {
                if p == 0 {
                    "C".into()
                } else {
                    format!(
                        "{} {:.1}",
                        if p < 0 { "L" } else { "R" },
                        p.abs() as f32 / 2.
                    )
                }
            };
            let centre = gtk::Button::with_label(&title(m.pan[b][i]));
            centre.add_css_class("flat");
            centre.set_tooltip_text(Some(tr("Centre")));
            let weak = pan.downgrade();
            centre.connect_clicked(move |_| {
                if let Some(p) = weak.upgrade() {
                    p.set_value(0.)
                }
            });
            let gesture = gtk::GestureClick::new();
            gesture.set_button(1);
            gesture.set_propagation_phase(gtk::PropagationPhase::Capture);
            let weak = pan.downgrade();
            gesture.connect_pressed(move |g, n, _, _| {
                if n == 2
                    && let Some(p) = weak.upgrade()
                {
                    g.set_state(gtk::EventSequenceState::Claimed);
                    p.set_value(0.)
                }
            });
            pan.add_controller(gesture);
            info.append(&centre);
            pan_box.append(&info);
            pan_box.append(&pan);
            let value = label(&format!("{initial_gain:.1} dB"), "numeric");
            let zero = gtk::Button::with_label("0 dB");
            zero.add_css_class("flat");
            let l = level.clone();
            zero.connect_clicked(move |_| l.set_value(0.));
            readout.append(&value);
            readout.append(&zero);
            let tx = self.tx.clone();
            let p = pan.clone();
            level.connect_value_changed(move |s| {
                value.set_label(&format!("{:.1} dB", gain(s.value())));
                let _ = tx.send(Event::Edit(Edit::Fader(
                    b,
                    i,
                    gain(s.value()),
                    p.value() as i32,
                )));
            });
            let tx = self.tx.clone();
            let l = level.downgrade();
            pan.connect_value_changed(move |s| {
                if let Some(l) = l.upgrade() {
                    let v = s.value() as i32;
                    centre.set_label(&title(v));
                    let _ = tx.send(Event::Edit(Edit::Fader(b, i, gain(l.value()), v)));
                }
            });
            level.set_sensitive(self.live);
            zero.set_sensitive(self.live);
            pan_box.set_sensitive(self.live);
            level
        };
        middle.append(&level);
        let ruler = gtk::DrawingArea::new();
        ruler.set_width_request(33);
        ruler.set_draw_func(move |w, c, _, h| {
            let color = w.color();
            c.set_source_rgba(
                color.red().into(),
                color.green().into(),
                color.blue().into(),
                0.75,
            );
            c.set_font_size(10.);
            let (lo, hi) = if out { (-127, 0) } else { (-80, 12) };
            for db in [-120, -100, -80, -60, -48, -36, -24, -12, 0, 12] {
                if db > hi {
                    continue;
                }
                let y = 17. + (h - 34) as f64 * (hi - db) as f64 / (hi - lo) as f64;
                c.move_to(0., y + 3.);
                let _ = c.show_text(&format!("– {db}"));
            }
        });
        middle.append(&ruler);
        for slot in std::iter::once(i).chain(right) {
            let (a, t) = self.meter(Signal::Slot(if out { slot } else { s.slot(slot) }), true);
            middle.append(&a);
            peaks.append(&t)
        }
        card.append(&pan_box);
        card.append(&middle);
        card.append(&peaks);
        card.append(&readout);
        card.append(&self.listen(m, i, out));
        card
    }
    pub fn mixer(&mut self, root: &gtk::Box, m: &Mixer) {
        let s = &m.state;
        let top = self.buses(m);
        top.append(&spacer());
        top.append(&label(
            &format!("OUT 1 / 2    ·    {} / {}", s.routes[0], s.routes[1]),
            "sub",
        ));
        top.append(&self.link());
        top.append(&self.channels(m));
        root.append(&top);
        let controls = row(15);
        controls.append(&self.pairs(m, self.bus));
        if s.profile.analogue > 4 {
            root.append(&controls);
            root.append(&self.master(m))
        } else {
            controls.append(&self.master(m));
            root.append(&controls)
        }
        let inputs = row(9);
        for src in &s.profile.sources {
            if src == "Off" {
                continue;
            }
            for i in 0..s.profile.slots {
                if &s.routes[s.slot(i)] == src
                    && m.partner(self.bus, i).is_none_or(|(left, _)| left == i)
                {
                    inputs.append(&self.strip(m, i, false))
                }
            }
        }
        if inputs.first_child().is_none() {
            inputs.append(&label(tr("Assign mixer sources in Routing."), "sub"))
        }
        let scroll = gtk::ScrolledWindow::builder()
            .child(&inputs)
            .hexpand(true)
            .min_content_width(180)
            .vscrollbar_policy(gtk::PolicyType::Never)
            .build();
        let console = row(10);
        console.append(&scroll);
        for i in 0..2 {
            console.append(&self.strip(m, i, true))
        }
        let nav = row(4);
        let adj = scroll.hadjustment();
        self.widgets.bank = Some(adj.clone());
        for (text, d) in [("◀", -1.), ("▶", 1.)] {
            let arrow = gtk::Button::with_label(text);
            let a = adj.clone();
            arrow.connect_clicked(move |_| a.set_value(a.value() + d * 170.));
            nav.append(&arrow)
        }
        nav.append(&label(tr("Peak hold 0.85 s"), "sub"));
        nav.set_visible(false);
        let n = nav.downgrade();
        adj.connect_changed(move |a| {
            if let Some(n) = n.upgrade() {
                n.set_visible(a.upper() > a.page_size() + 1.)
            }
        });
        root.append(&nav);
        root.append(&console);
    }
}
