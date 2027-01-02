use super::*;
// Measure both groups against the viewport, independent of the current layout.
fn adaptive(left: &gtk::Box, right: &gtk::Box) -> gtk::Box {
    let group = row(8);
    group.append(left);
    group.append(right);
    group.connect_map(|g| {
        if let Some(sc) = g
            .ancestor(gtk::ScrolledWindow::static_type())
            .and_downcast::<gtk::ScrolledWindow>()
        {
            let a = sc.hadjustment();
            let weak = g.downgrade();
            let adapt = move |a: &gtk::Adjustment| {
                if let Some(g) = weak.upgrade() {
                    let min = g.first_child().unwrap().measure(Horizontal, -1).0
                        + g.last_child().unwrap().measure(Horizontal, -1).0
                        + 8;
                    g.set_orientation(if a.page_size() < f64::from(min) {
                        Vertical
                    } else {
                        Horizontal
                    });
                }
            };
            adapt(&a);
            let id = a.connect_changed(adapt);
            let id = std::cell::RefCell::new(Some(id));
            g.connect_unmap(move |_| {
                if let Some(id) = id.take() {
                    a.disconnect(id)
                }
            });
        }
    });
    group
}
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
    pub fn link(&self, first: usize) -> gtk::CheckButton {
        let mut prefs = self.prefs;
        prefs.toggle_link(first);
        check(
            &format!("OUT {} + {} · Stereo", first + 1, first + 2),
            self.prefs.linked(first),
            self.tx,
            Event::Pref(prefs),
        )
    }
    pub fn level(
        &mut self,
        m: &Mixer,
        i: usize,
        master: bool,
        vertical: bool,
    ) -> (gtk::Scale, gtk::Label) {
        let g = &m.state.gain;
        let value = if master { g[i].max(g[i + 1]) } else { g[i] };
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
                Event::Edit(Edit::Monitors(i, v))
            } else {
                Event::Output(i, v)
            });
        });
        level.set_sensitive(self.live);
        self.widgets
            .outputs
            .push((i, master, level.clone(), text.clone()));
        (level, text)
    }
    pub fn master(&mut self, m: &Mixer, first: usize) -> gtk::Box {
        let r = row(6);
        r.append(&label(&format!("OUT {} + {}", first + 1, first + 2), "tag"));
        let text = if self.page == 0 && self.prefs.linked(first) {
            // The linked channel strip already owns the master fader.
            let text = label("", "numeric");
            let levels = text.clone();
            self.widgets.readouts.push(Box::new(move |m| {
                let g = &m.state.gain;
                let value = format!("L {}   R {} dB", g[first], g[first + 1]);
                if levels.text() != value {
                    levels.set_label(&value);
                }
            }));
            text
        } else {
            let (s, t) = self.level(m, first, true, false);
            r.append(&s);
            r.append(&numeric(&s));
            t
        };
        let button = btn(
            "Mute monitors",
            self.tx,
            Event::Edit(Edit::MonitorMute(first)),
        );
        if m.effective().mute[first..first + 2] == [true, true] {
            button.add_css_class("muted")
        }
        button.set_sensitive(self.live);
        r.append(&button);
        r.append(&text);
        r
    }
    pub fn listen(&self, m: &Mixer, i: usize, out: bool) -> gtk::Box {
        if out {
            self.listen_row(
                m.state.mute[i],
                m.outputs[i] == Listen::Solo,
                m.effective().mute[i],
                |f| Edit::OutputListen(i, f),
            )
        } else {
            let flag = m.inputs[self.bus][i];
            self.listen_row(
                flag == Listen::Mute,
                flag == Listen::Solo,
                m.suppressed(self.bus, i),
                |f| Edit::InputListen(self.bus, i, f),
            )
        }
    }
    fn listen_row(
        &self,
        muted: bool,
        solo: bool,
        dimmed: bool,
        edit: impl Fn(Listen) -> Edit,
    ) -> gtk::Box {
        let r = row(4);
        r.set_homogeneous(true);
        for (name, f, active) in [("M", Listen::Mute, muted), ("S", Listen::Solo, solo)] {
            let e = edit(f);
            let b = btn(name, self.tx, Event::Edit(e));
            b.set_tooltip_text(Some(if name == "M" { "Mute" } else { "Solo" }));
            if active {
                b.add_css_class(if name == "M" { "muted" } else { "solo" })
            } else if name == "M" && dimmed {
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
    fn strip(&mut self, m: &Mixer, i: usize, out: bool, headers: &gtk::SizeGroup) -> gtk::Box {
        let s = &m.state;
        let b = self.bus;
        let right = if out {
            self.prefs.linked(i).then_some(i + 1)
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
        if !out
            && std::iter::once(i)
                .chain(right)
                .any(|slot| self.routes.contains_key(&s.slot(slot)))
        {
            card.set_sensitive(false);
            card.set_tooltip_text(Some(tr("Apply or discard source changes first.")));
        }
        card.add_css_class(accent);
        card.set_hexpand(!out);
        let title = if out && right.is_none() {
            tr(kind).to_owned()
        } else {
            format!(
                "{}  ·  {}",
                tr(kind),
                if right.is_some() { "STEREO" } else { "MONO" }
            )
        };
        card.append(&label(&title, "category"));
        card.append(&label(&name, "channel"));
        let hardware = column(4);
        hardware.set_halign(gtk::Align::Center);
        hardware.set_height_request(35);
        if prefix == "IN" {
            for line in number - 1..number + usize::from(right.is_some()) {
                if line < s.mode.len().max(s.pad.len()) {
                    let line_controls = self.preamp(m, line);
                    if right.is_some() {
                        line_controls.prepend(&label(&format!("{}", line + 1), "tag"));
                    }
                    hardware.append(&line_controls);
                }
            }
        }
        headers.add_widget(&hardware);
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
            let (level, _) = self.level(m, i, right.is_some(), true);
            readout.append(&numeric(&level));
            pan_box.set_valign(gtk::Align::Center);
            for side in std::iter::once(i).chain(right) {
                pan_box.append(&label(
                    &format!("{}   ·   {}", ["L", "R"][side % 2], s.routes[side]),
                    "tag",
                ));
            }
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
            let value = numeric(&level);
            let zero = gtk::Button::with_label("0 dB");
            zero.add_css_class("flat");
            let l = level.clone();
            zero.connect_clicked(move |_| l.set_value(0.));
            readout.append(&value);
            readout.append(&zero);
            let tx = self.tx.clone();
            let p = pan.clone();
            level.connect_value_changed(move |s| {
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
            for db in [-120, -100, -80, -60, -48, -36, -24, -18, -12, -6, 0, 6, 12] {
                if db > hi || db < lo {
                    continue;
                }
                let y = 17. + (h - 34) as f64 * (hi - db) as f64 / (hi - lo) as f64;
                let major = db % 12 == 0 || db <= -80;
                c.rectangle(0., y, if major { 7. } else { 4. }, 1.);
                let _ = c.fill();
                if major {
                    c.move_to(10., y + 3.);
                    let _ = c.show_text(&db.to_string());
                }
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
        if out && right.is_some() {
            let mute = &m.effective().mute[i..i + 2];
            card.append(&self.listen_row(
                mute == [true; 2],
                m.monitors_soloed(i),
                mute.contains(&true),
                |f| {
                    if f == Listen::Mute {
                        Edit::MonitorMute(i)
                    } else {
                        Edit::MonitorSolo(i)
                    }
                },
            ));
        } else {
            card.append(&self.listen(m, i, out));
        }
        card
    }
    pub fn mixer(&mut self, root: &gtk::Box, m: &Mixer) {
        let s = &m.state;
        let top = row(6);
        top.append(&spacer());
        let first = self.prefs.selected_output(s.profile.outputs);
        top.append(&label("OUT", "sub"));
        for i in (0..s.profile.outputs).step_by(2) {
            top.append(&choice(
                &format!("{} + {}", i + 1, i + 2),
                first == i,
                self.tx,
                Event::Pref(Settings {
                    output_pair: i,
                    ..self.prefs
                }),
            ));
        }
        top.append(&self.link(first));
        top.append(&self.channels(m));
        root.append(&adaptive(&self.buses(m), &top));
        let controls = self.pairs(m, self.bus);
        if s.profile.analogue > 4 {
            root.append(&controls);
            root.append(&self.master(m, first))
        } else {
            root.append(&adaptive(&controls, &self.master(m, first)))
        }
        let headers = gtk::SizeGroup::new(gtk::SizeGroupMode::Vertical);
        let inputs = row(9);
        inputs.set_homogeneous(true);
        let mut count = 0;
        for src in &s.profile.sources {
            if src == "Off" {
                continue;
            }
            for i in 0..s.profile.slots {
                if &s.routes[s.slot(i)] == src
                    && m.partner(self.bus, i).is_none_or(|(left, _)| left == i)
                {
                    count += 1;
                    inputs.append(&self.strip(m, i, false, &headers))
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
        console.append(&self.strip(m, first, true, &headers));
        if !self.prefs.linked(first) {
            console.append(&self.strip(m, first + 1, true, &headers));
        }
        let nav = row(4);
        let adj = scroll.hadjustment();
        self.widgets.bank = Some(adj.clone());
        let position = label("", "sub");
        let step = move |a: &gtk::Adjustment| ((a.upper() + 9.) / f64::from(count.max(1))).max(1.);
        let arrows = ["◀", "▶"].map(gtk::Button::with_label);
        for (arrow, d) in arrows.iter().zip([-1., 1.]) {
            let a = adj.clone();
            arrow.connect_clicked(move |_| a.set_value(a.value() + d * step(&a)));
            nav.append(arrow);
            if d < 0. {
                nav.append(&position)
            }
        }
        nav.append(&label(tr("Peak hold 0.85 s"), "sub"));
        nav.set_visible(false);
        let n = nav.downgrade();
        let arrows = arrows.map(|a| a.downgrade());
        let update = move |a: &gtk::Adjustment| {
            if let Some(n) = n.upgrade() {
                n.set_visible(a.upper() > a.page_size() + 1.);
                let first = 1 + (a.value() / step(a)).round() as i32;
                let last =
                    (first + ((a.page_size() / step(a)).round() as i32).max(1) - 1).min(count);
                position.set_label(&format!("{} {first}–{last} / {count}", tr("Channels")));
                if let Some(b) = arrows[0].upgrade() {
                    b.set_sensitive(a.value() > 0.);
                }
                if let Some(b) = arrows[1].upgrade() {
                    b.set_sensitive(a.value() + a.page_size() < a.upper() - 1.);
                }
            }
        };
        adj.connect_changed(update.clone());
        adj.connect_value_changed(update);
        root.append(&nav);
        root.append(&console);
    }
}
