use crate::{Color32, egui, meter};
use mix66_core::{Edit, Listen, Mixer, bus_name, dbfs};
use std::collections::BTreeMap;

fn listen(ui: &mut egui::Ui, muted: bool, solo: bool) -> Option<Listen> {
    let mut selected = None;
    ui.horizontal(|ui| {
        for (text, on, color, flag) in [
            ("M", muted, Color32::from_rgb(42, 122, 218), Listen::Mute),
            ("S", solo, Color32::GOLD, Listen::Solo),
        ] {
            let mut button = egui::Button::new(egui::RichText::new(text).strong().color(
                if on && flag == Listen::Solo {
                    Color32::BLACK
                } else if on {
                    Color32::WHITE
                } else {
                    ui.visuals().text_color()
                },
            ));
            if on {
                button = button.fill(color)
            }
            if ui
                .add_sized([48., 27.], button)
                .on_hover_text(format!("{flag:?}"))
                .clicked()
            {
                selected = Some(flag)
            }
        }
    });
    selected
}

pub fn outputs(ui: &mut egui::Ui, m: &Mixer, edit: &mut Option<Edit>) {
    let s = &m.state;
    let mut volume = s.gain[0].max(s.gain[1]);
    ui.horizontal(|ui| {
        ui.strong("Monitors  1 + 2");
        if ui
            .add(egui::Slider::new(&mut volume, -127..=0).suffix(" dB"))
            .changed()
        {
            *edit = Some(Edit::Monitors(volume));
        }
        if s.profile.shared_headphones {
            ui.weak("Includes headphones 1");
        }
    });
    ui.add_space(10.);
    for i in 0..s.profile.outputs {
        ui.push_id(i, |ui| {
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.strong(format!("OUT {}   {}", i + 1, s.routes[i]));
                    let mut gain = s.gain[i];
                    if ui
                        .add(egui::Slider::new(&mut gain, -127..=0).suffix(" dB"))
                        .changed()
                    {
                        *edit = Some(Edit::Output(i, gain));
                    }
                    if let Some(f) = listen(ui, s.mute[i], m.outputs[i] == Listen::Solo) {
                        *edit = Some(Edit::OutputListen(i, f));
                    }
                    if m.effective().mute[i] {
                        ui.weak("Muted");
                    }
                });
                meter(ui, Some(s.meters[i]));
            });
        });
    }
    ui.weak(
        "Monitor solo affects the other side of its output pair only. Meters are pre-attenuation.",
    );
}

fn preamp(ui: &mut egui::Ui, m: &Mixer, name: &str, edit: &mut Option<Edit>) {
    let Some(i) = name
        .strip_prefix("Analogue ")
        .and_then(|n| n.parse::<usize>().ok())
        .and_then(|n| n.checked_sub(1))
    else {
        return;
    };
    if i >= m.state.mode.len().max(m.state.pad.len()) {
        return;
    }
    ui.push_id(i, |ui| {
        ui.horizontal(|ui| {
            ui.label(format!("{}", i + 1));
            if let Some(mode) = m.state.mode.get(i) {
                let inst = mode == "Inst";
                if ui
                    .selectable_label(inst, if inst { "Inst" } else { "Line" })
                    .clicked()
                {
                    *edit = Some(Edit::Instrument(i, !inst));
                }
            }
            let Some(&pad) = m.state.pad.get(i) else {
                return;
            };
            if ui.selectable_label(pad, "Pad").clicked() {
                *edit = Some(Edit::Pad(i, !pad));
            }
        })
    });
}

pub fn mixer(ui: &mut egui::Ui, m: &Mixer, bus: &mut usize, live: bool, edit: &mut Option<Edit>) {
    ui.horizontal_wrapped(|ui| {
        for i in 0..m.state.profile.buses / 2 {
            ui.selectable_value(
                bus,
                i,
                format!("{} / {}", bus_name(2 * i), bus_name(2 * i + 1)),
            );
        }
        ui.separator();
        ui.add_enabled_ui(live, |ui| {
            ui.menu_button("Channels", |ui| {
                ui.strong("Stereo pairs");
                for (p, (a, b)) in m.state.profile.pairs.iter().enumerate() {
                    let mut linked = m.links[*bus][p];
                    if ui
                        .add_enabled(
                            m.pair(p).is_some(),
                            egui::Checkbox::new(&mut linked, format!("{a} + {b}")),
                        )
                        .changed()
                    {
                        *edit = Some(Edit::Pair(*bus, p, linked));
                    }
                }
                ui.weak("Link at lower gain. Unlink to centre.");
            });
        });
    });
    ui.add_space(7.);
    ui.add_enabled_ui(live, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label("OUT 1 + 2");
            let mut volume = m.state.gain[0].max(m.state.gain[1]);
            if ui
                .add(egui::Slider::new(&mut volume, -127..=0).suffix(" dB"))
                .changed()
            {
                *edit = Some(Edit::Monitors(volume));
            }
            if m.state.profile.shared_headphones {
                ui.weak("Monitors + headphones 1");
            }
        })
    });
    ui.add_space(8.);
    let b = *bus;
    let s = &m.state;
    let mut order = (0..s.profile.slots)
        .filter(|&i| s.routes[s.slot(i)] != "Off")
        .collect::<Vec<_>>();
    order.sort_by_key(|&i| {
        s.profile
            .sources
            .iter()
            .position(|x| x == &s.routes[s.slot(i)])
    });
    let strips = order
        .iter()
        .filter(|&&i| m.partner(b, i).is_none_or(|(left, _)| left == i))
        .count();
    if strips as f32 * 180. + 300. > ui.available_width() {
        ui.label("Scroll horizontally for more channels and monitor outputs →");
    }
    if order.is_empty() {
        ui.label("Assign mixer sources in Routing.");
    }
    egui::ScrollArea::horizontal()
        .id_salt((s.profile.id, b))
        .show(ui, |ui| {
            ui.horizontal_top(|ui| {
                for i in order {
                    let pair = m.partner(b, i);
                    if pair.is_some_and(|(a, _)| a != i) {
                        continue;
                    }
                    input_strip(ui, m, b, i, live, edit);
                }
                for i in 0..2 {
                    output_strip(ui, m, i, live, edit);
                }
            });
        });
    ui.add_space(7.);
    ui.weak("Line / Inst and Pad affect every mix. Pairing and listening controls apply to the selected mix.");
}

fn vertical_meter(ui: &mut egui::Ui, raw: u16) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(14., 210.), egui::Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 2., Color32::from_gray(40));
    let mut bar = rect;
    bar.min.y = bar.max.y - rect.height() * ((dbfs(raw) + 60.) / 60.).clamp(0., 1.);
    p.rect_filled(
        bar,
        2.,
        if raw >= 2900 {
            Color32::LIGHT_RED
        } else if raw > 1000 {
            Color32::GOLD
        } else {
            crate::GREEN
        },
    );
}
fn input_strip(
    ui: &mut egui::Ui,
    m: &Mixer,
    b: usize,
    i: usize,
    live: bool,
    edit: &mut Option<Edit>,
) {
    let pair = m.partner(b, i);
    let s = &m.state;
    let j = b * 2;
    let right = pair.map_or(i, |(_, r)| r);
    let name = &s.routes[s.slot(i)];
    ui.push_id((b, i), |ui| {
        ui.vertical(|ui| {
            egui::Frame::group(ui.style())
                .inner_margin(10.)
                .show(ui, |ui| {
                    ui.set_width(150.);
                    let accent = if pair.is_some() {
                        crate::GREEN
                    } else {
                        ui.visuals().selection.bg_fill
                    };
                    let (line, _) =
                        ui.allocate_exact_size(egui::vec2(148., 3.), egui::Sense::hover());
                    ui.painter().rect_filled(line, 2., accent);
                    ui.add_space(3.);
                    ui.weak(format!(
                        "SLOT {:02}   /   {}",
                        i + 1,
                        if pair.is_some() { "STEREO" } else { "MONO" }
                    ));
                    ui.label(
                        egui::RichText::new(if pair.is_some() {
                            format!(
                                "{} + {}",
                                name,
                                s.routes[s.slot(right)]
                                    .split_whitespace()
                                    .last()
                                    .unwrap_or("")
                            )
                        } else {
                            name.clone()
                        })
                        .size(17.)
                        .strong(),
                    );
                    ui.allocate_ui(egui::vec2(148., 54.), |ui| {
                        ui.set_min_height(54.);
                        ui.add_enabled_ui(live, |ui| {
                            preamp(ui, m, name, edit);
                            if i != right {
                                preamp(ui, m, &s.routes[s.slot(right)], edit);
                            }
                        });
                    });
                    let mut gain = s.mix[i][j].max(s.mix[right][j + 1]);
                    let mut pan = m.pan[b][i];
                    let mut changed = false;
                    ui.add_enabled_ui(live, |ui| {
                        ui.spacing_mut().slider_width = 142.;
                        ui.horizontal(|ui| {
                            ui.weak(if pair.is_some() { "Balance" } else { "Pan" });
                            let label = match pan {
                                0 => "C".into(),
                                -184 => "L".into(),
                                184 => "R".into(),
                                v => format!(
                                    "{} {:.1}",
                                    if v < 0 { "L" } else { "R" },
                                    v.abs() as f32 / 2.
                                ),
                            };
                            if ui.small_button(label).on_hover_text("Centre").clicked() {
                                pan = 0;
                                changed = true;
                            }
                        });
                        let response =
                            ui.add(egui::Slider::new(&mut pan, -184..=184).show_value(false));
                        if response.double_clicked() {
                            pan = 0;
                            changed = true;
                        }
                        changed |= response.changed();
                        ui.spacing_mut().slider_width = 210.;
                        ui.horizontal(|ui| {
                            changed |= ui
                                .add(
                                    egui::Slider::new(&mut gain, -80.0..=12.)
                                        .step_by(0.5)
                                        .vertical()
                                        .show_value(false),
                                )
                                .changed();
                            for slot in [i, right].into_iter().take(if i == right { 1 } else { 2 })
                            {
                                let raw = s.meters[s.slot(slot)];
                                vertical_meter(ui, raw);
                            }
                            ui.vertical(|ui| {
                                ui.monospace(format!("{gain:.1}"));
                                ui.weak("dB");
                                if ui.small_button("0 dB").clicked() {
                                    gain = 0.;
                                    changed = true;
                                }
                            });
                        });
                        if changed {
                            *edit = Some(Edit::Fader(b, i, gain, pan));
                        }
                        let f = m.inputs[b][i];
                        if let Some(flag) = listen(ui, f == Listen::Mute, f == Listen::Solo) {
                            *edit = Some(Edit::InputListen(b, i, flag));
                        }
                    });
                    let peak = |idx: usize| match s.meters[s.slot(idx)] {
                        0 => "−∞".to_owned(),
                        v => format!("{:.1}", dbfs(v)),
                    };
                    if m.suppressed(b, i) {
                        ui.colored_label(Color32::LIGHT_BLUE, "Muted in mix");
                    } else if i == right {
                        ui.monospace(format!("{} dBFS", peak(i)));
                    } else {
                        ui.monospace(format!("{} / {} dBFS", peak(i), peak(right)));
                    }
                })
        });
    });
}
fn output_strip(ui: &mut egui::Ui, m: &Mixer, i: usize, live: bool, edit: &mut Option<Edit>) {
    ui.push_id(("monitor", i), |ui| {
        ui.vertical(|ui| {
            egui::Frame::group(ui.style())
                .inner_margin(10.)
                .show(ui, |ui| {
                    ui.set_width(123.);
                    let (line, _) =
                        ui.allocate_exact_size(egui::vec2(123., 3.), egui::Sense::hover());
                    ui.painter()
                        .rect_filled(line, 2., Color32::from_rgb(227, 84, 106));
                    ui.add_space(3.);
                    ui.weak("MONITOR");
                    ui.label(
                        egui::RichText::new(format!("OUT {}   {}", i + 1, ["L", "R"][i]))
                            .size(17.)
                            .strong(),
                    );
                    ui.allocate_ui(egui::vec2(123., 54.), |ui| {
                        ui.set_min_height(54.);
                        ui.label(&m.state.routes[i]);
                    });
                    ui.add_enabled_ui(live, |ui| {
                        ui.horizontal(|ui| {
                            ui.weak(m.state.profile.output_label(i));
                        });
                        ui.add_space(ui.spacing().interact_size.y + ui.spacing().item_spacing.y);
                        ui.spacing_mut().slider_width = 210.;
                        ui.horizontal(|ui| {
                            let mut gain = m.state.gain[i];
                            if ui
                                .add(
                                    egui::Slider::new(&mut gain, -127..=0)
                                        .vertical()
                                        .show_value(false),
                                )
                                .changed()
                            {
                                *edit = Some(Edit::Output(i, gain));
                            }
                            vertical_meter(ui, m.state.meters[i]);
                            ui.vertical(|ui| {
                                ui.monospace(format!("{gain}"));
                                ui.weak("dB");
                            });
                        });
                        if let Some(flag) =
                            listen(ui, m.state.mute[i], m.outputs[i] == Listen::Solo)
                        {
                            *edit = Some(Edit::OutputListen(i, flag));
                        }
                    });
                    if m.effective().mute[i] {
                        ui.colored_label(Color32::LIGHT_BLUE, "Muted");
                    } else {
                        ui.monospace(format!("{:.1} dBFS", dbfs(m.state.meters[i])));
                    }
                });
        })
    });
}
pub fn routing(
    ui: &mut egui::Ui,
    m: &Mixer,
    draft: &mut BTreeMap<usize, String>,
    live: bool,
    edit: &mut Option<Edit>,
) {
    ui.horizontal_wrapped(|ui| {
        ui.strong(format!("{} pending", draft.len()));
        if ui.button("Discard").clicked() {
            draft.clear();
        }
        if ui
            .add_enabled(
                live && !draft.is_empty(),
                egui::Button::new("Apply routing"),
            )
            .clicked()
        {
            *edit = Some(Edit::Routes(
                draft.iter().map(|(i, s)| (*i, s.clone())).collect(),
            ));
            draft.clear();
        }
        ui.weak("Lower monitor volume before applying routes.");
    });
    egui::Grid::new("routes")
        .striped(true)
        .spacing([24., 8.])
        .show(ui, |ui| {
            for heading in ["Destination", "Current", "New source", "Level"] {
                ui.strong(heading);
            }
            ui.end_row();
            for (i, source) in m.state.routes.iter().enumerate() {
                let (name, number) = m.state.profile.destination(i);
                ui.label(format!("{name} {number}"));
                ui.label(source);
                let mut value = draft.get(&i).unwrap_or(source).clone();
                ui.add_enabled_ui(live, |ui| {
                    egui::ComboBox::from_id_salt(i)
                        .selected_text(&value)
                        .show_ui(ui, |ui| {
                            for choice in m
                                .state
                                .profile
                                .sources
                                .iter()
                                .filter(|c| m.state.profile.allowed(i, c))
                            {
                                ui.selectable_value(&mut value, choice.to_owned(), choice.as_str());
                            }
                        });
                });
                if &value == source {
                    draft.remove(&i);
                } else {
                    draft.insert(i, value);
                }
                ui.monospace(format!("{:.1} dBFS", dbfs(m.state.meters[i])));
                ui.end_row();
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use mix66_core::{Backend, Simulator};
    #[test]
    fn rendering_all_views_never_submits_an_edit() {
        for profile in mix66_core::profiles() {
            let mut sim = Simulator::new(profile);
            let model = Mixer::new(sim.state().unwrap());
            let mut draft = BTreeMap::new();
            let ctx = egui::Context::default();
            for live in [false, true] {
                for view in 0..3 {
                    let mut edit = None;
                    let _ = ctx.run(egui::RawInput::default(), |ctx| {
                        egui::CentralPanel::default().show(ctx, |ui| match view {
                            0 => mixer(ui, &model, &mut (profile.buses / 2 - 1), live, &mut edit),
                            1 => outputs(ui, &model, &mut edit),
                            _ => routing(ui, &model, &mut draft, live, &mut edit),
                        });
                    });
                    assert!(edit.is_none());
                    assert!(draft.is_empty());
                }
            }
        }
    }
}
