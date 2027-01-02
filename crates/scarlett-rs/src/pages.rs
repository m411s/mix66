use super::*;
fn columns() -> gtk::Box {
    let r = row(12);
    r.set_homogeneous(true);
    r
}
fn text(value: &str) -> gtk::Label {
    let l = label(tr(value), "sub");
    l.set_xalign(0.);
    l.set_wrap(true);
    l
}
fn tag(value: &str, width: i32) -> gtk::Label {
    let l = label(value, "tag");
    l.set_width_chars(width);
    l.set_xalign(0.);
    l
}
impl View<'_> {
    pub fn inputs(&mut self, body: &gtk::Box, m: &Mixer) {
        let s = &m.state;
        body.append(&self.buses(m));
        let pairs = panel("Stereo pairs", "input");
        pairs.append(&self.pairs(m, self.bus));
        pairs.append(&text("Link at lower gain. Unlink to centre."));
        body.append(&pairs);
        for first in (0..s.profile.analogue).step_by(2) {
            let r = columns();
            for i in first..first + 2 {
                let card = panel(&format!("IN {}", i + 1), "input");
                if i < s.pad.len().max(s.mode.len()) {
                    card.append(&self.preamp(m, i))
                } else {
                    card.append(&text("Line"))
                }
                card.append(&self.line(Signal::Source(format!("Analogue {}", i + 1))));
                r.append(&card)
            }
            body.append(&r)
        }
    }
    pub fn levels(&mut self, body: &gtk::Box, m: &Mixer, direct: bool) {
        let s = &m.state;
        let p = s.profile;
        let r = columns();
        let a = panel("Analogue inputs", "input");
        let b = panel(
            if direct {
                "Monitor outputs"
            } else {
                "Analogue outputs"
            },
            "out",
        );
        for i in if direct { 2..4 } else { 0..p.analogue } {
            let mode = s.mode.get(i).map_or("Line", String::as_str);
            let pad = s
                .pad
                .get(i)
                .map_or("", |on| tr(if *on { " / Pad on" } else { " / Pad off" }));
            a.append(&tag(&format!("IN {}    {mode}{pad}", i + 1), 0));
            a.append(&self.line(Signal::Source(format!("Analogue {}", i + 1))));
        }
        for i in 0..if direct { 2 } else { p.outputs } {
            let muted = if m.effective().mute[i] {
                tr("MUTED")
            } else {
                ""
            };
            let caption = tag("", 0);
            b.append(&caption);
            self.widgets.readouts.push(Box::new(move |m| {
                let s = &m.state;
                let title = format!(
                    "OUT {}    {}   ·   {} dB   {muted}",
                    i + 1,
                    s.routes[i],
                    s.gain[i]
                );
                if caption.text() != title {
                    caption.set_label(&title)
                }
            }));
            b.append(&self.line(Signal::Slot(i)));
        }
        r.append(&a);
        r.append(&b);
        body.append(&r);
        if direct {
            return;
        }
        let r = columns();
        let a = panel("S/PDIF IN", "digital");
        let b = panel("S/PDIF OUT", "digital");
        for i in 0..p.spdif {
            a.append(&tag(&format!("DIG IN {}", i + 1), 0));
            a.append(&self.line(Signal::Source(format!("S/PDIF {}", i + 1))));
            b.append(&tag(
                &format!("DIG OUT {}    {}", i + 1, s.routes[p.outputs + i]),
                0,
            ));
            b.append(&self.line(Signal::Slot(p.outputs + i)));
        }
        r.append(&a);
        r.append(&b);
        body.append(&r);
        body.append(&text("Peak hold 0.85 s"))
    }
    fn source(&self, m: &Mixer, i: usize) -> gtk::DropDown {
        let p = m.state.profile;
        let opts: Vec<_> = p
            .sources
            .iter()
            .filter(|v| p.allowed(i, v))
            .map(String::as_str)
            .collect();
        let value = self.routes.get(&i).unwrap_or(&m.state.routes[i]);
        let list = gtk::DropDown::from_strings(&opts);
        list.set_width_request(155);
        if let Some(index) = opts.iter().position(|v| v == value) {
            list.set_selected(index as u32)
        }
        list.set_sensitive(self.live && !(p.mix_range().contains(&i) && m.isolated()));
        let tx = self.tx.clone();
        list.connect_selected_notify(move |s| {
            if let Some(v) = opts.get(s.selected() as usize) {
                let _ = tx.send(Event::Route(i, v.to_string()));
            }
        });
        list
    }
    pub fn matrix(&mut self, body: &gtk::Box, m: &Mixer, direct: bool) {
        let s = &m.state;
        let b = if direct { 0 } else { self.bus };
        let card = panel(
            if direct {
                "Direct monitoring"
            } else {
                "Matrix"
            },
            "input",
        );
        if direct {
            let r = row(14);
            let summary = label("", "tag");
            r.append(&summary);
            self.widgets.readouts.push(Box::new(move |m| {
                let s = &m.state;
                let title = tr(if s.routes[..2] != ["Mix A", "Mix B"] {
                    "OUT 1 + 2 routed differently"
                } else if let Some((l, r)) = m.pair(1) {
                    if m.links[0][1] {
                        "Stereo · 3 left / 4 right"
                    } else if s.mix[l][0] == s.mix[l][1] && s.mix[r][0] == s.mix[r][1] {
                        "Dual mono · centred"
                    } else {
                        "Custom mix"
                    }
                } else {
                    "Assign inputs 3 and 4 once each in the matrix."
                });
                if summary.text() != title {
                    summary.set_label(title)
                }
            }));
            r.append(&self.pairs(m, b));
            card.append(&r);
        } else {
            body.append(&self.buses(m))
        }
        card.append(&text("Levels are live. Individual sends split stereo pairs. Apply source changes separately."));
        let grid = gtk::Grid::builder()
            .column_spacing(16)
            .row_spacing(6)
            .build();
        grid.attach(&text("Slot"), 0, 0, 1, 1);
        grid.attach(&text("Source for all mixes"), 1, 0, 1, 1);
        for j in 0..2 {
            grid.attach(
                &text(&format!("Mix {}", bus_name(b * 2 + j))),
                2 + j as i32,
                0,
                1,
                1,
            )
        }
        for i in 0..s.profile.slots {
            let dest = s.slot(i);
            let source = &s.routes[dest];
            if direct && !matches!(source.as_str(), "Analogue 3" | "Analogue 4") {
                continue;
            }
            let line = i as i32 + 1;
            grid.attach(&label(&format!("{line:02}"), "numeric"), 0, line, 1, 1);
            if direct {
                grid.attach(&tag(source, 14), 1, line, 1, 1)
            } else {
                grid.attach(&self.source(m, dest), 1, line, 1, 1)
            }
            for side in 0..2 {
                let j = 2 * b + side;
                let v = s.mix[i][j];
                let r = row(5);
                let scale = slider(false, -80., 12., 0.5, v.into());
                scale.set_sensitive(self.live && !self.routes.contains_key(&dest));
                let db = numeric(&scale);
                r.append(&scale);
                r.append(&db);
                let tx = self.tx.clone();
                scale.connect_value_changed(move |s| {
                    let v = gain(s.value());

                    let _ = tx.send(Event::Edit(Edit::Matrix(Vec::new(), vec![(i, j, v)])));
                });
                grid.attach(&r, 2 + side as i32, line, 1, 1);
            }
        }
        card.append(&grid);
        body.append(&card)
    }
    pub fn outputs(&mut self, body: &gtk::Box, m: &Mixer, direct: bool) {
        let card = panel("Monitor outputs", "out");
        let line = row(12);
        line.append(&self.link(0));
        line.append(&self.master(m, 0));
        card.append(&line);
        body.append(&card);
        let p = m.state.profile;
        if direct {
            for i in 0..2 {
                let r = row(10);
                r.append(&tag(&format!("OUT {}   {}", i + 1, ["L", "R"][i]), 10));
                r.append(&self.source(m, i));
                if !self.prefs.monitor_link {
                    let (level, _) = self.level(m, i, false, false);
                    r.append(&level);
                    r.append(&numeric(&level));
                }
                r.append(&self.listen(m, i, true));
                card.append(&r);
            }
            return;
        }
        for first in (0..p.outputs).step_by(2) {
            if first != 0 {
                let controls = row(12);
                controls.append(&self.link(first));
                if self.prefs.linked(first) {
                    controls.append(&self.master(m, first));
                }
                body.append(&controls);
            }
            let r = columns();
            for i in first..first + 2 {
                let card = panel(
                    &format!(
                        "OUT {}   {}    ·    {}",
                        i + 1,
                        ["L", "R"][i % 2],
                        m.state.routes[i]
                    ),
                    "out",
                );
                let top = row(6);
                top.append(&self.source(m, i));
                top.append(&spacer());
                top.append(&self.listen(m, i, true));
                card.append(&top);
                if !self.prefs.linked(first) {
                    let controls = row(6);
                    let (s, _) = self.level(m, i, false, false);
                    controls.append(&s);
                    controls.append(&numeric(&s));
                    card.append(&controls);
                }
                card.append(&self.line(Signal::Slot(i)));
                r.append(&card);
            }
            body.append(&r)
        }
        self.bank(body, m, "S/PDIF", "digital", p.outputs..p.mix_range().start);
    }
    fn bank(
        &mut self,
        body: &gtk::Box,
        m: &Mixer,
        name: &str,
        color: &str,
        range: std::ops::Range<usize>,
    ) {
        let card = panel(name, color);
        let top = row(14);
        for (s, w) in [
            ("Destination", 20),
            ("Current", 16),
            ("New source", 18),
            ("Level", 10),
        ] {
            top.append(&tag(tr(s), w))
        }
        card.append(&top);
        for i in range {
            let r = row(14);
            let (dest, n) = m.state.profile.destination(i);
            r.append(&tag(&format!("{} {n}", tr(dest)), 20));
            r.append(&tag(&m.state.routes[i], 16));
            r.append(&self.source(m, i));
            r.append(&self.line(Signal::Slot(i)));
            card.append(&r)
        }
        body.append(&card)
    }
    pub fn routing(&mut self, body: &gtk::Box, m: &Mixer) {
        let p = m.state.profile;
        if self.page == 7 {
            self.bank(body, m, "Analogue outputs", "out", 0..p.outputs);
            self.bank(body, m, "S/PDIF", "digital", p.outputs..p.mix_range().start);
            self.bank(body, m, "Mixer inputs", "input", p.mix_range());
        }
        self.bank(
            body,
            m,
            "USB recording",
            "usb",
            p.mix_range().end..p.meters(),
        );
        body.append(&text("Signal to computer · PipeWire stays unchanged"));
    }
    pub fn settings(&self, body: &gtk::Box) {
        let p = self.prefs;
        let l = p.language;
        let a = panel(l.text("Interface", "Oberfläche"), "input");
        let r = row(6);
        r.append(&tag(l.text("Language", "Sprache"), 18));
        for (lang, name) in [(Lang::De, "Deutsch"), (Lang::En, "English")] {
            r.append(&choice(
                name,
                lang == l,
                self.tx,
                Event::Pref(Settings {
                    language: lang,
                    ..p
                }),
            ))
        }
        a.append(&r);
        let r = row(6);
        r.append(&tag(l.text("Appearance", "Darstellung"), 18));
        for (t, name) in [
            (Theme::System, "System"),
            (Theme::Dark, l.text("Dark", "Dunkel")),
            (Theme::Light, l.text("Light", "Hell")),
        ] {
            r.append(&choice(
                name,
                t == p.theme,
                self.tx,
                Event::Pref(Settings { theme: t, ..p }),
            ))
        }
        a.append(&r);
        let r = row(6);
        r.append(&tag(l.text("Colour scheme", "Farbschema"), 18));
        for (scheme, name) in [
            (Scheme::Scarlett, "Scarlett Red"),
            (Scheme::Graphite, "Graphite"),
        ] {
            r.append(&choice(
                name,
                scheme == p.scheme,
                self.tx,
                Event::Pref(Settings { scheme, ..p }),
            ));
        }
        a.append(&r);
        a.append(&check(
            "Share language, theme, colour scheme and tray icon",
            p.sync_display,
            self.tx,
            Event::Pref(Settings {
                sync_display: !p.sync_display,
                ..p
            }),
        ));
        body.append(&a);
        let a = panel(l.text("System tray", "Infobereich"), "usb");
        let r = row(6);
        r.append(&tag(l.text("Tray icon", "Tray-Symbol"), 18));
        for (i, name) in [
            (Icon::Red, l.text("Mixer · Red", "Mixer · Rot")),
            (Icon::White, l.text("Mixer · White", "Mixer · Weiss")),
            (Icon::Speaker, l.text("Speaker", "Lautsprecher")),
        ] {
            r.append(&choice(
                name,
                i == p.icon,
                self.tx,
                Event::Pref(Settings { icon: i, ..p }),
            ))
        }
        a.append(&r);
        a.append(&text(l.text(
            "Scroll ±1 dB · Middle-click toggles mute",
            "Mausrad ±1 dB · Mittelklick schaltet Mute um",
        )));
        body.append(&a);
        let a = panel("Autostart", "digital");
        if self.sim {
            a.append(&text(l.text(
                "Available in hardware mode.",
                "Im Gerätemodus verfügbar.",
            )))
        } else {
            let on = settings::enabled();
            a.append(&check(
                l.text("Start at login", "Bei Anmeldung starten"),
                on,
                self.tx,
                Event::Login(!on),
            ));
        }
        body.append(&a);
        if let Some(auto) = self.auto {
            let a = panel("Device control", "out");
            a.append(&check(
                l.text(
                    "Automatically enable controls for this device at startup",
                    "Steuerung für dieses Gerät beim Start automatisch aktivieren",
                ),
                auto,
                self.tx,
                Event::Auto(!auto),
            ));
            a.append(&text(l.text(
                "Applies at next launch. Use one controller at a time.",
                "Gilt ab dem nächsten Start. Nur eine App gleichzeitig zur Steuerung verwenden.",
            )));
            body.append(&a)
        }
        body.append(&text(l.text(
            "Ctrl+1–8   Tabs     ·     Ctrl+,   Settings",
            "Ctrl+1–8   Tabs     ·     Ctrl+,   Einstellungen",
        )))
    }
}
