use crate::i18n::tr;
use crate::{Color32, egui, meter};
use mix66_core::{Edit, Listen, Mixer, bus_name, dbfs};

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

pub fn volume(ui: &mut egui::Ui, m: &Mixer, edit: &mut Option<Edit>) {
    let s = &m.state;
    let mut v = s.gain[0].max(s.gain[1]);
    ui.horizontal_wrapped(|ui| {
        ui.strong("OUT 1 + 2");
        if ui
            .add(egui::Slider::new(&mut v, -127..=0).suffix(" dB"))
            .changed()
        {
            *edit = Some(Edit::Monitors(v));
        }
        let muted = m.effective().mute[..2] == [true, true];
        if ui.selectable_label(muted, tr("Mute monitors")).clicked() {
            *edit = Some(Edit::MonitorMute);
        }
        ui.monospace(format!("L {}   R {} dB", s.gain[0], s.gain[1]));
        if s.profile.shared_headphones {
            ui.weak(tr("Includes headphones 1"));
        }
    });
}
fn monitor_toggle(ui: &mut egui::Ui, linked: &mut bool) {
    ui.checkbox(linked, "OUT 1 + 2 · Stereo").on_hover_text(tr(
        "Move both faders together and preserve the level difference.",
    ));
}

pub fn outputs(
    ui: &mut egui::Ui,
    m: &Mixer,
    live: bool,
    linked: &mut bool,
    count: usize,
    edit: &mut Option<Edit>,
) {
    ui.horizontal_wrapped(|ui| {
        ui.heading(tr(if count == 2 {
            "Monitor outputs"
        } else {
            "Outputs"
        }));
        monitor_toggle(ui, linked);
    });
    ui.add_enabled_ui(live, |ui| {
        let s = &m.state;
        volume(ui, m, edit);
        ui.add_space(10.);
        for i in 0..count {
            ui.push_id(i, |ui| {
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.strong(format!("OUT {}   {}", i + 1, s.routes[i]));
                        let mut gain = s.gain[i];
                        if ui
                            .add(egui::Slider::new(&mut gain, -127..=0).suffix(" dB"))
                            .changed()
                        {
                            *edit = Some(m.output_fader(i, gain, *linked));
                        }
                        if let Some(f) = listen(ui, s.mute[i], m.outputs[i] == Listen::Solo) {
                            *edit = Some(Edit::OutputListen(i, f));
                        }
                        if m.effective().mute[i] {
                            ui.weak(tr("Muted"));
                        }
                    });
                    meter(ui, Some(s.meters[i]));
                });
            });
        }
    });
    ui.weak(tr(
        "Monitor solo affects the other side of its output pair only. Meters are pre-attenuation.",
    ));
}

pub fn preamp(ui: &mut egui::Ui, m: &Mixer, name: &str, edit: &mut Option<Edit>) {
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
            ui.spacing_mut().item_spacing.x = 5.;
            if let Some(mode) = m.state.mode.get(i) {
                egui::ComboBox::from_id_salt("input-mode")
                    .width(58.)
                    .selected_text(mode)
                    .show_ui(ui, |ui| {
                        for option in ["Line", "Inst"] {
                            if ui.selectable_label(mode == option, option).clicked()
                                && mode != option
                            {
                                *edit = Some(Edit::Instrument(i, option == "Inst"));
                            }
                        }
                    });
            }
            if let Some(&pad) = m.state.pad.get(i) {
                ui.label("Pad");
                let (rect, response) =
                    ui.allocate_exact_size(egui::vec2(34., 18.), egui::Sense::click());
                let visuals = ui.style().interact(&response);
                let fill = if pad {
                    ui.visuals().selection.bg_fill
                } else {
                    visuals.bg_fill
                };
                ui.painter().rect_filled(rect, 9., fill);
                let center = rect.center() + egui::vec2(if pad { 8. } else { -8. }, 0.);
                ui.painter()
                    .circle_filled(center, 7., visuals.fg_stroke.color);
                response.widget_info(|| {
                    egui::WidgetInfo::selected(
                        egui::WidgetType::Checkbox,
                        ui.is_enabled(),
                        pad,
                        "Pad",
                    )
                });
                if response.clicked() {
                    *edit = Some(Edit::Pad(i, !pad));
                }
            }
        })
    });
}

pub fn mixer(
    ui: &mut egui::Ui,
    m: &Mixer,
    bus: &mut usize,
    live: bool,
    linked: &mut bool,
    edit: &mut Option<Edit>,
) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().interact_size.y = 28.;
        ui.strong("MIX");
        for i in 0..m.state.profile.buses / 2 {
            ui.selectable_value(
                bus,
                i,
                format!("{} + {}", bus_name(2 * i), bus_name(2 * i + 1)),
            );
        }
        ui.separator();
        ui.weak(format!(
            "OUT 1 / 2   •   {} / {}",
            m.state.routes[0], m.state.routes[1]
        ));
        monitor_toggle(ui, linked);
        ui.add_enabled_ui(live, |ui| {
            ui.menu_button(tr("Channels"), |ui| {
                let mut grouped = m.links[*bus][m.state.profile.analogue / 2..]
                    .iter()
                    .any(|v| *v);
                if ui
                    .checkbox(&mut grouped, tr("Group USB / S/PDIF"))
                    .changed()
                {
                    *edit = Some(Edit::GroupDigital(grouped));
                }
                ui.separator();
                ui.strong(tr("Stereo pairs"));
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
                ui.weak(tr("Link at lower gain. Unlink to centre."));
            });
        });
    });
    ui.add_space(7.);
    ui.add_enabled_ui(live, |ui| {
        crate::pages::pairs(ui, m, *bus, edit);
        volume(ui, m, edit);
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
        ui.label(tr(
            "Scroll horizontally for more channels and monitor outputs →",
        ));
    }
    if order.is_empty() {
        ui.label(tr("Assign mixer sources in Routing."));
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
                    output_strip(ui, m, i, live, *linked, edit);
                }
            });
        });
    ui.add_space(7.);
    ui.weak(tr("Line / Inst and Pad affect every mix. Pairing and listening controls apply to the selected mix."));
}

fn vertical_meter(ui: &mut egui::Ui, raw: u16) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(14., 210.), egui::Sense::hover());
    let peak = crate::peak_hold(ui, Some(raw));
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
    if peak > 0 {
        let y = rect.bottom() - rect.height() * ((dbfs(peak) + 60.) / 60.).clamp(0., 1.);
        p.hline(
            rect.x_range(),
            y,
            egui::Stroke::new(2.0_f32, Color32::WHITE),
        );
    }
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
    let display = name
        .replace("Analogue ", "IN ")
        .replace("PCM ", "USB ")
        .replace("S/PDIF ", "DIG ");
    ui.push_id((b, i), |ui| {
        ui.vertical(|ui| {
            egui::Frame::group(ui.style())
                .fill(ui.visuals().faint_bg_color)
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
                                display,
                                s.routes[s.slot(right)]
                                    .split_whitespace()
                                    .last()
                                    .unwrap_or("")
                            )
                        } else {
                            display
                        })
                        .size(17.)
                        .strong(),
                    );
                    ui.allocate_ui(egui::vec2(148., 54.), |ui| {
                        ui.set_min_height(54.);
                        ui.add_enabled_ui(live, |ui| {
                            if i == right {
                                preamp(ui, m, name, edit);
                            } else if name.starts_with("Analogue ") {
                                for slot in [i, right] {
                                    let src = &s.routes[s.slot(slot)];
                                    let n = src.trim_start_matches("Analogue ");
                                    if n.parse::<usize>()
                                        .is_ok_and(|n| n <= s.mode.len().max(s.pad.len()))
                                    {
                                        ui.horizontal(|ui| {
                                            ui.label(n);
                                            preamp(ui, m, src, edit);
                                        });
                                    }
                                }
                            }
                        });
                    });
                    let mut gain = s.mix[i][j].max(s.mix[right][j + 1]);
                    let mut pan = m.pan[b][i];
                    let mut changed = false;
                    ui.add_enabled_ui(live, |ui| {
                        ui.spacing_mut().slider_width = 142.;
                        ui.horizontal(|ui| {
                            ui.label(if pair.is_some() { "Balance" } else { "Pan" });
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
                            if ui.small_button(label).on_hover_text(tr("Centre")).clicked() {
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
                        ui.spacing_mut().interact_size.y = 25.;
                        ui.visuals_mut().handle_shape =
                            egui::style::HandleShape::Rect { aspect_ratio: 1.2 };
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
                        ui.colored_label(Color32::LIGHT_BLUE, tr("Muted in mix"));
                    } else if i == right {
                        ui.monospace(format!("{} dBFS", peak(i)));
                    } else {
                        ui.monospace(format!("{} / {} dBFS", peak(i), peak(right)));
                    }
                })
        });
    });
}
fn output_strip(
    ui: &mut egui::Ui,
    m: &Mixer,
    i: usize,
    live: bool,
    linked: bool,
    edit: &mut Option<Edit>,
) {
    ui.push_id(("monitor", i), |ui| {
        ui.vertical(|ui| {
            egui::Frame::group(ui.style())
                .fill(ui.visuals().faint_bg_color)
                .inner_margin(10.)
                .show(ui, |ui| {
                    ui.set_width(123.);
                    let (line, _) =
                        ui.allocate_exact_size(egui::vec2(123., 3.), egui::Sense::hover());
                    ui.painter()
                        .rect_filled(line, 2., Color32::from_rgb(227, 84, 106));
                    ui.add_space(3.);
                    ui.weak(if linked {
                        "MONITOR · STEREO"
                    } else {
                        "MONITOR"
                    });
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
                            let label = m.state.profile.output_label(i);
                            ui.weak(if crate::i18n::german() {
                                label.replace("Headphones", "Kopfhörer")
                            } else {
                                label
                            });
                        });
                        ui.add_space(ui.spacing().interact_size.y + ui.spacing().item_spacing.y);
                        ui.spacing_mut().slider_width = 210.;
                        ui.spacing_mut().interact_size.y = 25.;
                        ui.visuals_mut().handle_shape =
                            egui::style::HandleShape::Rect { aspect_ratio: 1.2 };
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
                                *edit = Some(m.output_fader(i, gain, linked));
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
                        ui.colored_label(Color32::LIGHT_BLUE, tr("Muted"));
                    } else {
                        ui.monospace(format!("{:.1} dBFS", dbfs(m.state.meters[i])));
                    }
                });
        })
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
            let mut draft = crate::pages::Draft::default();
            let ctx = egui::Context::default();
            for live in [false, true] {
                for view in 0..7 {
                    let mut linked = live;
                    let mut edit = None;
                    let _ = ctx.run(egui::RawInput::default(), |ctx| {
                        egui::CentralPanel::default().show(ctx, |ui| match view {
                            0 => mixer(
                                ui,
                                &model,
                                &mut (profile.buses / 2 - 1),
                                live,
                                &mut linked,
                                &mut edit,
                            ),
                            1 => outputs(ui, &model, live, &mut linked, profile.outputs, &mut edit),
                            2 => crate::pages::inputs(ui, &model, &mut 0, live, &mut edit),
                            3 | 4 => {
                                draft.matrix(ui, &model, &mut 0, live, view == 3, &mut edit);
                                if view == 3 {
                                    outputs(ui, &model, live, &mut linked, 2, &mut edit);
                                }
                            }
                            5 => crate::settings::Settings::default().show(ui, &mut false, true),
                            _ => draft.routes(ui, &model, live, 0..profile.meters()),
                        });
                    });
                    assert_eq!(linked, live);
                    assert!(edit.is_none());
                    assert!(draft.is_empty());
                }
            }
        }
    }
}
