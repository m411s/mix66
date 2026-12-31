use crate::design::{self, Section::*};
use crate::{channel, controls::preamp, egui, i18n::tr};
use scarlett_rs_core::{Edit, Mixer, bus_name, dbfs};
use std::collections::BTreeMap;

#[derive(Default)]
pub struct Draft {
    pub routes: BTreeMap<usize, String>,
    confirm: bool,
}
impl Draft {
    pub fn confirming(&self) -> bool {
        self.confirm
    }
    pub fn is_empty(&self) -> bool {
        self.routes.is_empty()
    }
    pub fn clear(&mut self) {
        *self = Self::default();
    }
    pub fn toolbar(&mut self, ui: &mut egui::Ui, m: &Mixer, live: bool, edit: &mut Option<Edit>) {
        if self.is_empty() {
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.strong(format!("{} {}", self.routes.len(), tr("pending changes")));
            if ui.button(tr("Discard")).clicked() {
                self.clear();
            }
            if ui
                .add_enabled(live, egui::Button::new(tr("Apply")))
                .clicked()
            {
                self.confirm = true;
            }
        });
        if self.confirm {
            egui::Modal::new("apply".into()).show(ui.ctx(), |ui| {
                ui.heading(tr("Apply changes?"));
                ui.label(tr("Lower monitor volume before applying routes."));
                egui::ScrollArea::vertical()
                    .max_height(300.)
                    .show(ui, |ui| {
                        for (&i, name) in &self.routes {
                            let (dest, n) = m.state.profile.destination(i);
                            ui.label(format!(
                                "{} {n}    {} → {name}",
                                tr(dest),
                                m.state.routes[i]
                            ));
                        }
                    });
                if ui.button(tr("Cancel")).clicked() {
                    self.confirm = false;
                }
                if ui
                    .add_enabled(live, egui::Button::new(tr("Apply")))
                    .clicked()
                {
                    *edit = Some(Edit::Routes(
                        self.routes.iter().map(|(&i, n)| (i, n.clone())).collect(),
                    ));
                    self.clear();
                }
            });
        }
    }
    fn source(&mut self, ui: &mut egui::Ui, m: &Mixer, i: usize, live: bool) {
        let s = &m.state;
        let old = &s.routes[i];
        let mut value = self.routes.get(&i).unwrap_or(old).clone();
        ui.add_enabled_ui(
            live && !(m.isolated() && s.profile.mix_range().contains(&i)),
            |ui| {
                egui::ComboBox::from_id_salt(("source", i))
                    .width(134.)
                    .selected_text(&value)
                    .show_ui(ui, |ui| {
                        for src in s
                            .profile
                            .sources
                            .iter()
                            .filter(|src| s.profile.allowed(i, src))
                        {
                            ui.selectable_value(&mut value, src.clone(), src);
                        }
                    });
            },
        );
        if &value == old {
            self.routes.remove(&i);
        } else {
            self.routes.insert(i, value);
        }
    }
    pub fn routes(
        &mut self,
        ui: &mut egui::Ui,
        m: &Mixer,
        live: bool,
        range: std::ops::Range<usize>,
    ) {
        let p = m.state.profile;
        let slots = p.mix_range();
        for (block, accent, title) in [
            (0..p.outputs, Output, "Analogue outputs"),
            (p.outputs..slots.start, Digital, "S/PDIF"),
            (slots.clone(), Input, "Mixer inputs"),
            (slots.end..p.meters(), Usb, "USB recording"),
        ] {
            let rows = range.start.max(block.start)..range.end.min(block.end);
            if rows.is_empty() {
                continue;
            }
            ui.push_id(("route-bank", block.start), |ui| {
                design::panel(ui, accent, tr(title), |ui| {
                    if block.start == slots.end {
                        design::caption(ui, tr("Signal to computer · PipeWire stays unchanged"));
                        ui.add_space(5.);
                    }
                    let width = ui.available_width();
                    let compact = width < 700.;
                    let col = (width * 0.19).clamp(120., 190.);
                    egui::ScrollArea::horizontal().show(ui, |ui| {
                        egui::Grid::new("routes")
                            .striped(true)
                            .spacing([16., 9.])
                            .show(ui, |ui| {
                                for title in ["Destination", "Current", "New source", "Level"] {
                                    ui.weak(tr(title));
                                }
                                ui.end_row();
                                for i in rows {
                                    let (dest, n) = p.destination(i);
                                    ui.allocate_ui(egui::vec2(col, 24.), |ui| {
                                        ui.set_min_width(col);
                                        ui.strong(format!("{} {n}", tr(dest)));
                                    });
                                    ui.allocate_ui(egui::vec2(col, 24.), |ui| {
                                        ui.set_min_width(col);
                                        ui.label(&m.state.routes[i]);
                                    });
                                    self.source(ui, m, i, live);
                                    ui.horizontal(|ui| {
                                        if !compact {
                                            ui.allocate_ui(
                                                egui::vec2((width - 2. * col - 320.).max(70.), 14.),
                                                |ui| crate::meter(ui, Some(m.state.meters[i])),
                                            );
                                        }
                                        let raw = m.state.meters[i];
                                        ui.monospace(if raw == 0 {
                                            "−∞ dBFS".into()
                                        } else {
                                            format!("{:.1} dBFS", dbfs(raw))
                                        });
                                    });
                                    ui.end_row();
                                }
                            });
                    });
                });
            });
        }
    }
    fn send(&self, m: &Mixer, slot: usize, bus: usize, value: f32, live: bool) -> Option<Edit> {
        (live && !self.routes.contains_key(&m.state.slot(slot)))
            .then(|| Edit::Matrix(Vec::new(), vec![(slot, bus, value)]))
    }

    pub fn matrix(
        &mut self,
        ui: &mut egui::Ui,
        m: &Mixer,
        bus: &mut usize,
        live: bool,
        direct: bool,
        edit: &mut Option<Edit>,
    ) {
        let s = &m.state;
        let b = if direct {
            0
        } else {
            buses(ui, m, bus);
            *bus
        };
        if direct {
            ui.columns(2, |cols| {
                for (side, (accent, key)) in
                    [(Input, "Analogue inputs"), (Output, "Monitor outputs")]
                        .into_iter()
                        .enumerate()
                {
                    design::panel(&mut cols[side], accent, tr(key), |ui| {
                        for i in 0..2 {
                            let source = format!("Analogue {}", i + 3);
                            if side == 0 {
                                channel(
                                    ui,
                                    format!("IN {}", i + 3),
                                    "Line".into(),
                                    s.level(&source),
                                );
                            } else {
                                channel(
                                    ui,
                                    format!("OUT {}   {}", i + 1, ["L", "R"][i]),
                                    s.routes[i].clone(),
                                    Some(s.meters[i]),
                                );
                            }
                        }
                    });
                }
            });
        }
        let title = if direct {
            "Direct monitoring"
        } else {
            "Matrix"
        };
        design::panel(ui, Input, tr(title), |ui| {
            if direct {
                if s.routes[..2] != ["Mix A", "Mix B"] {
                    ui.colored_label(Output.color(ui), tr("OUT 1 + 2 routed differently"));
                }
                if let Some((l, r)) = m.pair(1) {
                    let [a, c] = [s.mix[l][0], s.mix[l][1]];
                    let [d, e] = [s.mix[r][0], s.mix[r][1]];
                    ui.strong(tr(if m.links[0][1] {
                        "Stereo · 3 left / 4 right"
                    } else if a == c && d == e {
                        "Dual mono · centred"
                    } else {
                        "Custom mix"
                    }));
                } else {
                    ui.label(tr("Assign inputs 3 and 4 once each in the matrix."));
                }
                ui.add_enabled_ui(live, |ui| pairs(ui, m, b, edit));
            }
            design::caption(
                ui,
                tr(
                    "Levels are live. Individual sends split stereo pairs. Apply source changes separately.",
                ),
            );
            ui.add_space(5.);
            ui.spacing_mut().slider_width = ((ui.available_width() - 420.) / 2.).clamp(90., 300.);
            egui::ScrollArea::horizontal().show(ui, |ui| {
                egui::Grid::new("matrix")
                    .striped(true)
                    .spacing([14., 7.])
                    .show(ui, |ui| {
                        ui.strong("Slot");
                        ui.strong(tr("Source for all mixes"));
                        for j in 2 * b..2 * b + 2 {
                            ui.strong(format!("Mix {}", bus_name(j)));
                        }
                        ui.end_row();
                        for i in 0..s.profile.slots {
                            let dest = s.slot(i);
                            if direct
                                && !matches!(s.routes[dest].as_str(), "Analogue 3" | "Analogue 4")
                            {
                                continue;
                            }
                            ui.monospace(format!("{:02}", i + 1));
                            if direct {
                                ui.label(&s.routes[dest]);
                            } else {
                                self.source(ui, m, dest, live);
                            }
                            for (j, mut v) in
                                s.mix[i].iter().copied().enumerate().skip(2 * b).take(2)
                            {
                                if ui
                                    .add_enabled(
                                        live && !self.routes.contains_key(&dest),
                                        egui::Slider::new(&mut v, -80.0..=12.)
                                            .step_by(0.5)
                                            .suffix(" dB"),
                                    )
                                    .changed()
                                {
                                    *edit = self.send(m, i, j, v, live);
                                }
                            }
                            ui.end_row();
                        }
                    });
            });
        });
    }
}
pub fn buses(ui: &mut egui::Ui, m: &Mixer, bus: &mut usize) {
    ui.horizontal_wrapped(|ui| {
        ui.strong("MIX");
        ui.spacing_mut().interact_size.y = 28.;
        for i in 0..m.state.profile.buses / 2 {
            ui.selectable_value(
                bus,
                i,
                format!("{} + {}", bus_name(2 * i), bus_name(2 * i + 1)),
            );
        }
    });
    ui.add_space(8.);
}
pub fn pairs(ui: &mut egui::Ui, m: &Mixer, b: usize, edit: &mut Option<Edit>) {
    let count = m.state.profile.analogue / 2;
    let per_row = ((ui.available_width() / 215.) as usize).max(1);
    for first in (0..count).step_by(per_row) {
        ui.horizontal(|ui| {
            for p in first..count.min(first + per_row) {
                ui.group(|ui| {
                    ui.horizontal(|ui| {
                        ui.strong(format!("IN {} + {}", 2 * p + 1, 2 * p + 2));
                        for (linked, name) in [(false, "2 × Mono"), (true, "Stereo")] {
                            let ready = m.pair(p).is_some();
                            if ui
                                .add_enabled(
                                    ready,
                                    egui::Button::selectable(
                                        ready && m.links[b][p] == linked,
                                        name,
                                    ),
                                )
                                .clicked()
                                && m.links[b][p] != linked
                            {
                                *edit = Some(Edit::Pair(b, p, linked))
                            }
                        }
                    });
                });
            }
        });
    }
}
pub fn inputs(ui: &mut egui::Ui, m: &Mixer, bus: &mut usize, live: bool, edit: &mut Option<Edit>) {
    buses(ui, m, bus);
    design::panel(ui, Input, tr("Stereo pairs"), |ui| {
        ui.add_enabled_ui(live, |ui| pairs(ui, m, *bus, edit));
        design::caption(ui, tr("Link at lower gain. Unlink to centre."));
    });
    ui.columns(2, |cols| {
        for i in 0..m.state.profile.analogue {
            let name = format!("Analogue {}", i + 1);
            design::panel(&mut cols[i % 2], Input, &format!("IN {}", i + 1), |ui| {
                if i >= m.state.mode.len().max(m.state.pad.len()) {
                    ui.label("Line");
                } else {
                    ui.add_enabled_ui(live, |ui| preamp(ui, m, &name, edit));
                }
                ui.add_space(5.);
                crate::meter(ui, m.state.level(&name));
            });
        }
    });
}

pub fn levels(ui: &mut egui::Ui, m: &Mixer) {
    let s = &m.state;
    let effective = m.effective();
    ui.columns(2, |cols| {
        design::panel(&mut cols[0], Input, tr("Analogue inputs"), |ui| {
            for i in 0..s.profile.analogue {
                let mut info = s.mode.get(i).cloned().unwrap_or_else(|| "Line".into());
                if let Some(&pad) = s.pad.get(i) {
                    info.push_str(tr(if pad { " / Pad on" } else { " / Pad off" }));
                }
                channel(
                    ui,
                    format!("IN {}", i + 1),
                    info,
                    s.level(&format!("Analogue {}", i + 1)),
                );
            }
        });
        design::panel(&mut cols[1], Output, tr("Analogue outputs"), |ui| {
            for i in 0..s.profile.outputs {
                let mute = if effective.mute[i] { tr("MUTED") } else { "" };
                channel(
                    ui,
                    format!("OUT {}  {}", i + 1, ["L", "R"][i % 2]),
                    format!("{} · {} dB {mute}", s.routes[i], s.gain[i]),
                    Some(s.meters[i]),
                );
            }
        });
    });
    ui.columns(2, |cols| {
        for (side, col) in cols.iter_mut().enumerate() {
            design::panel(
                col,
                Digital,
                if side == 0 { "S/PDIF IN" } else { "S/PDIF OUT" },
                |ui| {
                    for i in 0..s.profile.spdif {
                        let dest = s.profile.outputs + i;
                        if side == 0 {
                            channel(
                                ui,
                                format!("DIG IN {}", i + 1),
                                String::new(),
                                s.level(&format!("S/PDIF {}", i + 1)),
                            );
                        } else {
                            channel(
                                ui,
                                format!("DIG OUT {}", i + 1),
                                s.routes[dest].clone(),
                                Some(s.meters[dest]),
                            );
                        }
                    }
                },
            );
        }
    });
    design::caption(
        ui,
        &format!(
            "{}   ·   {}",
            tr("Peak hold 0.85 s"),
            tr("Output meters show the routed signal before analogue attenuation.")
        ),
    );
}

#[test]
fn live_send_leaves_preview_and_other_mix_untouched() {
    use scarlett_rs_core::{Backend, Simulator, commit};
    let mut sim = Simulator::default();
    let m = Mixer::new(sim.state().unwrap());
    let mut draft = Draft::default();
    let (a, b) = m.pair(1).unwrap();
    let linked = commit(&mut sim, &m, Edit::Pair(0, 1, true)).unwrap();
    draft.routes.insert(0, "Off".to_owned());
    let edit = draft.send(&linked, a, 0, -9.5, true).unwrap();
    let result = commit(&mut sim, &linked, edit).unwrap();
    let actual = sim.state().unwrap();
    assert_eq!(actual.mix[a][0], -9.5);
    assert_eq!(actual.mix[b], linked.state.mix[b]);
    assert_eq!(actual.routes, linked.state.routes);
    assert_eq!(draft.routes[&0], "Off");
    assert!(!result.links[0][1]);
    assert!(draft.send(&result, a, 0, -4., false).is_none());
    draft.routes.insert(result.state.slot(a), "Off".to_owned());
    assert!(draft.send(&result, a, 0, -4., true).is_none());
}
