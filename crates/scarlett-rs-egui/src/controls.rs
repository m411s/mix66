use crate::design;
use crate::i18n::tr;
use crate::settings::Settings;
use crate::{Color32, egui, meter};
use scarlett_rs_core::{Edit, Listen, Mixer, bus_name, dbfs};

fn listen(ui: &mut egui::Ui, muted: bool, solo: bool) -> Option<Listen> {
    let mut selected = None;
    ui.horizontal(|ui| {
        if ui.available_width() < 230. {
            ui.add_space(((ui.available_width() - 120.) / 2.).max(0.));
        }
        for (text, on, color, flag) in [
            ("M", muted, Color32::from_rgb(193, 50, 78), Listen::Mute),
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
                .add_sized([56., 29.], button)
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
    monitor_bar(ui, m, edit, true, 0)
}
fn monitor_bar(
    ui: &mut egui::Ui,
    m: &Mixer,
    edit: &mut Option<Edit>,
    show_fader: bool,
    first: usize,
) {
    let s = &m.state;
    let mut v = s.gain[first].max(s.gain[first + 1]);
    ui.horizontal_wrapped(|ui| {
        let label = ui.strong(format!("OUT {} + {}", first + 1, first + 2));
        if first == 0 && s.profile.shared_headphones {
            label.on_hover_text(tr("Includes headphones 1"));
        }
        if show_fader
            && ui
                .add(egui::Slider::new(&mut v, -127..=0).suffix(" dB"))
                .changed()
        {
            *edit = Some(Edit::Monitors(first, v));
        }
        let muted = m.effective().mute[first..first + 2] == [true, true];
        if ui.selectable_label(muted, tr("Mute monitors")).clicked() {
            *edit = Some(Edit::MonitorMute(first));
        }
        ui.monospace(format!("L {}   R {} dB", s.gain[first], s.gain[first + 1]));
    });
}
fn monitor_toggle(ui: &mut egui::Ui, prefs: &mut Settings, first: usize) {
    let mut linked = prefs.linked(first);
    if ui
        .checkbox(
            &mut linked,
            format!("OUT {} + {} · Stereo", first + 1, first + 2),
        )
        .on_hover_text(tr(
            "Use one fader for both outputs and preserve the level difference.",
        ))
        .changed()
    {
        prefs.toggle_link(first);
    }
}
pub fn outputs(
    ui: &mut egui::Ui,
    m: &Mixer,
    live: bool,
    prefs: &mut Settings,
    count: usize,
    edit: &mut Option<Edit>,
) {
    let s = &m.state;
    let effective = m.effective();
    for first in (0..count).step_by(2) {
        ui.push_id(("output-pair", first), |ui| {
            ui.horizontal_wrapped(|ui| {
                monitor_toggle(ui, prefs, first);
                if first == 0 || prefs.linked(first) {
                    ui.add_enabled_ui(live, |ui| monitor_bar(ui, m, edit, true, first));
                }
            });
        });
        ui.columns(2, |cols| {
            for (side, col) in cols.iter_mut().enumerate() {
                let i = first + side;
                col.push_id(i, |ui| {
                    design::panel(
                        ui,
                        design::Section::Output,
                        &format!(
                            "OUT {}   {}    ·    {}",
                            i + 1,
                            ["L", "R"][side],
                            s.routes[i]
                        ),
                        |ui| {
                            ui.add_enabled_ui(live, |ui| {
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().slider_width =
                                        (ui.available_width() - 218.).clamp(100., 360.);
                                    let mut gain = s.gain[i];
                                    if !prefs.linked(first)
                                        && ui
                                            .add(
                                                egui::Slider::new(&mut gain, -127..=0)
                                                    .suffix(" dB"),
                                            )
                                            .changed()
                                    {
                                        *edit = Some(m.output_fader(i, gain, false));
                                    }
                                    if let Some(f) =
                                        listen(ui, s.mute[i], m.outputs[i] == Listen::Solo)
                                    {
                                        *edit = Some(Edit::OutputListen(i, f));
                                    }
                                });
                            });
                            if count > 2 {
                                meter(ui, Some(s.meters[i]));
                            }
                            if effective.mute[i] {
                                ui.colored_label(design::Section::Output.color(ui), tr("Muted"));
                            }
                        },
                    );
                });
            }
        });
    }
    if count > 2 {
        design::caption(
            ui,
            tr(
                "Monitor solo affects the other side of its output pair only. Meters are pre-attenuation.",
            ),
        );
        ui.add_space(8.);
    }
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
    draft: &crate::pages::Draft,
    m: &Mixer,
    bus: &mut usize,
    live: bool,
    prefs: &mut Settings,
    edit: &mut Option<Edit>,
) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().interact_size.y = 28.;
        ui.strong("MIX");
        for i in 0..m.state.profile.buses / 2 {
            if ui
                .add_sized(
                    [55., 28.],
                    egui::Button::selectable(
                        *bus == i,
                        format!("{} + {}", bus_name(2 * i), bus_name(2 * i + 1)),
                    ),
                )
                .clicked()
            {
                *bus = i;
            }
        }
        ui.separator();
        ui.strong("OUT");
        for i in (0..m.state.profile.outputs).step_by(2) {
            if ui
                .selectable_label(
                    prefs.selected_output(m.state.profile.outputs) == i,
                    format!("{} + {}", i + 1, i + 2),
                )
                .clicked()
            {
                prefs.output_pair = i;
            }
        }
        let first = prefs.selected_output(m.state.profile.outputs);
        monitor_toggle(ui, prefs, first);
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
    let first = prefs.selected_output(m.state.profile.outputs);
    let linked = prefs.linked(first);
    ui.add_space(7.);
    ui.add_enabled_ui(live, |ui| {
        if ui.available_width() >= 1000. && m.state.profile.analogue == 4 {
            ui.horizontal(|ui| {
                ui.allocate_ui_with_layout(
                    egui::vec2(450., 36.),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| crate::pages::pairs(ui, m, *bus, edit),
                );
                ui.separator();
                ui.allocate_ui_with_layout(
                    egui::vec2(ui.available_width() - 2., 36.),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| monitor_bar(ui, m, edit, !linked, first),
                );
            });
        } else {
            crate::pages::pairs(ui, m, *bus, edit);
            monitor_bar(ui, m, edit, !linked, first);
        }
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
    order.retain(|&i| m.partner(b, i).is_none_or(|(left, _)| left == i));
    let monitor_width = if linked { 204. } else { 326. };
    let available = (ui.available_width() - monitor_width).max(180.);
    let capacity = (((available + 8.) / 178.).floor() as usize).max(1);
    let visible = order.len().clamp(1, capacity);
    let width = ((available + 8.) / visible as f32 - 30.).min(230.);
    let total = order.len();
    let position = ui.id().with(("input-bank", s.profile.id, b));
    let mut target = None;
    if total > visible {
        let max = (total - visible) as f32 * (width + 30.);
        let pos = ui
            .data(|d| d.get_temp::<f32>(position))
            .unwrap_or(0.)
            .min(max);
        let first = ((pos / (width + 30.)).round() as usize).min(total - visible);
        ui.horizontal(|ui| {
            let mut next = first;
            if ui.add_enabled(pos > 0.5, egui::Button::new("◀")).clicked() {
                next = first.saturating_sub(1);
            }
            ui.label(format!(
                "{}   {}–{} / {}",
                tr("Channels"),
                first + 1,
                first + visible,
                total
            ));
            if ui
                .add_enabled(pos < max - 0.5, egui::Button::new("▶"))
                .clicked()
            {
                next = first + 1;
            }
            if first != next {
                target = Some((next as f32 * (width + 30.)).min(max));
            }
        });
    }
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(
            egui::vec2(available, 0.),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.set_width(available);
                if order.is_empty() {
                    ui.label(tr("Assign mixer sources in Routing."));
                }
                let mut area = egui::ScrollArea::horizontal()
                    .auto_shrink([false, true])
                    .id_salt((s.profile.id, b));
                if let Some(x) = target {
                    area = area.horizontal_scroll_offset(x);
                }
                let bank = area.show(ui, |ui| {
                    ui.horizontal_top(|ui| {
                        for i in order {
                            let ready = std::iter::once(i)
                                .chain(m.partner(b, i).map(|(_, r)| r))
                                .all(|slot| !draft.routes.contains_key(&s.slot(slot)));
                            input_strip(ui, m, b, i, live && ready, width, edit);
                        }
                    });
                });
                ui.data_mut(|d| d.insert_temp(position, bank.state.offset.x));
            },
        );
        ui.add_space(2.);
        output_strip(ui, m, first, live, linked, edit);
        if !linked {
            output_strip(ui, m, first + 1, live, false, edit);
        }
    });
    if total <= visible {
        ui.add_space(3.);
        ui.weak(tr("Line / Inst and Pad affect every mix. Pairing and listening controls apply to the selected mix."));
    }
}

fn vertical_meter(ui: &mut egui::Ui, raw: u16) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(13., design::HEIGHT), egui::Sense::hover());
    let peak = crate::peak_hold(ui, Some(raw));
    let p = ui.painter();
    let level = dbfs(raw);
    let step = rect.height() / 60.;
    for i in 0..60 {
        let y = rect.bottom() - step * (i + 1) as f32;
        let color = if level <= (i - 60) as f32 {
            design::tone(ui, 0x3c3d40, 0xdcdcdf)
        } else if i >= 57 {
            Color32::from_rgb(255, 92, 110)
        } else if i >= 48 {
            Color32::from_rgb(255, 194, 85)
        } else {
            design::tone(ui, 0x73c291, 0x288553)
        };
        p.rect_filled(
            egui::Rect::from_min_size(
                egui::pos2(rect.left(), y),
                egui::vec2(rect.width(), step - 0.8),
            ),
            0.5_f32,
            color,
        );
    }
    if peak > 0 {
        let y = rect.bottom() - rect.height() * ((dbfs(peak) + 60.) / 60.).clamp(0., 1.);
        p.hline(rect.x_range(), y, (2., ui.visuals().text_color()));
    }
}
fn input_strip(
    ui: &mut egui::Ui,
    m: &Mixer,
    b: usize,
    i: usize,
    live: bool,
    width: f32,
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
                .fill(design::surface(ui))
                .corner_radius(11.)
                .inner_margin(10.)
                .show(ui, |ui| {
                    let (color, kind) = if name.starts_with("PCM ") {
                        (design::quiet(ui), tr("PLAYBACK"))
                    } else if name.starts_with("Analogue ") {
                        (design::quiet(ui), "ANALOG")
                    } else {
                        (design::quiet(ui), "DIGITAL")
                    };
                    let title = if pair.is_some() {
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
                    };
                    design::strip(
                        ui,
                        color,
                        &format!(
                            "{kind}  ·  {}",
                            if pair.is_some() { "STEREO" } else { "MONO" }
                        ),
                        &title,
                        width,
                    );
                    ui.allocate_ui(egui::vec2(width, 54.), |ui| {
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
                        ui.spacing_mut().slider_width = width - 2.;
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
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 5.;
                            ui.add_space((width - if pair.is_some() { 122. } else { 104. }) / 2.);
                            changed |= design::fader(ui, &mut gain, -80.0..=12., 0.5);
                            for slot in [i, right].into_iter().take(if i == right { 1 } else { 2 })
                            {
                                let raw = s.meters[s.slot(slot)];
                                vertical_meter(ui, raw);
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.add_space((width - 119.) / 2.);
                            if ui
                                .add(
                                    egui::DragValue::new(&mut gain)
                                        .speed(0.5)
                                        .range(-80.0..=12.0)
                                        .fixed_decimals(1)
                                        .suffix(" dB"),
                                )
                                .changed()
                            {
                                gain = (gain * 2.).round() / 2.;
                                changed = true;
                            }
                            if ui.small_button("0 dB").clicked() {
                                gain = 0.;
                                changed = true;
                            }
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
                        ui.colored_label(design::tone(ui, 0xff8b98, 0xb6344b), tr("Muted in mix"));
                    } else if i == right {
                        ui.vertical_centered(|ui| {
                            ui.monospace(format!("{} dBFS", peak(i)));
                        });
                    } else {
                        ui.vertical_centered(|ui| {
                            ui.monospace(format!("{} / {} dBFS", peak(i), peak(right)));
                        });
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
                .fill(design::surface(ui))
                .corner_radius(11.)
                .inner_margin(10.)
                .show(ui, |ui| {
                    let sides = if linked { i..i + 2 } else { i..i + 1 };
                    let title = if linked {
                        format!("OUT {} + {}", i + 1, i + 2)
                    } else {
                        format!("OUT {}   {}", i + 1, ["L", "R"][i % 2])
                    };
                    design::strip(
                        ui,
                        design::Section::Output.color(ui),
                        if linked {
                            "MONITOR  ·  STEREO"
                        } else {
                            "MONITOR"
                        },
                        &title,
                        if linked { 174. } else { 128. },
                    );
                    ui.allocate_ui(egui::vec2(123., 54.), |ui| {
                        ui.set_min_height(54.);
                        for side in sides.clone() {
                            ui.label(format!(
                                "{} · {}",
                                ["L", "R"][side % 2],
                                m.state.routes[side]
                            ));
                        }
                    });
                    let effective = m.effective();
                    ui.add_enabled_ui(live, |ui| {
                        let mut label = m.state.profile.output_label(i);
                        if linked {
                            label.push_str(" + R");
                        }
                        ui.weak(if crate::i18n::german() {
                            label.replace("Headphones", "Kopfhörer")
                        } else {
                            label
                        });
                        ui.add_space(ui.spacing().interact_size.y + ui.spacing().item_spacing.y);
                        let mut gain = if linked {
                            m.state.gain[i].max(m.state.gain[i + 1])
                        } else {
                            m.state.gain[i]
                        };
                        let moved = ui
                            .horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 5.;
                                ui.add_space(if linked { 26. } else { 12. });
                                let changed = design::fader(ui, &mut gain, -127..=0, 1.);
                                for side in sides.clone() {
                                    vertical_meter(ui, m.state.meters[side]);
                                }
                                changed
                            })
                            .inner;
                        let entered = ui
                            .horizontal(|ui| {
                                ui.add_space(if linked { 46. } else { 25. });
                                ui.add(
                                    egui::DragValue::new(&mut gain)
                                        .range(-127..=0)
                                        .suffix(" dB"),
                                )
                                .changed()
                            })
                            .inner;
                        if moved || entered {
                            *edit = Some(if linked {
                                Edit::Monitors(i, gain)
                            } else {
                                m.output_fader(i, gain, false)
                            });
                        }
                        if linked {
                            if let Some(flag) = listen(
                                ui,
                                effective.mute[i..i + 2] == [true; 2],
                                m.monitors_soloed(i),
                            ) {
                                *edit = Some(if flag == Listen::Mute {
                                    Edit::MonitorMute(i)
                                } else {
                                    Edit::MonitorSolo(i)
                                });
                            }
                        } else if let Some(flag) =
                            listen(ui, m.state.mute[i], m.outputs[i] == Listen::Solo)
                        {
                            *edit = Some(Edit::OutputListen(i, flag));
                        }
                    });
                    ui.horizontal(|ui| {
                        for side in sides {
                            if effective.mute[side] {
                                ui.colored_label(design::tone(ui, 0xff8b98, 0xb6344b), tr("Muted"));
                            } else {
                                ui.monospace(format!("{:.1} dBFS", dbfs(m.state.meters[side])));
                            }
                        }
                    });
                });
        })
    });
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::SettingsUi;
    use scarlett_rs_core::{Backend, Simulator};
    #[test]
    fn rendering_all_views_never_submits_an_edit() {
        for profile in scarlett_rs_core::profiles() {
            let mut sim = Simulator::new(profile);
            let model = Mixer::new(sim.state().unwrap());
            let mut draft = crate::pages::Draft::default();
            let ctx = egui::Context::default();
            for live in [false, true] {
                for view in 0..8 {
                    let mut prefs = Settings {
                        output_pair: profile.outputs - 2,
                        monitor_link: live,
                        link_34: live,
                        link_56: live,
                        ..Default::default()
                    };
                    let mut edit = None;
                    let screen = egui::vec2(if live { 840. } else { 1110. }, 810.);
                    let input = egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, screen)),
                        ..Default::default()
                    };
                    let _ = ctx.run(input, |ctx| {
                        egui::CentralPanel::default().show(ctx, |ui| {
                            design::apply(ui);
                            match view {
                                0 => mixer(
                                    ui,
                                    &draft,
                                    &model,
                                    &mut (profile.buses / 2 - 1),
                                    live,
                                    &mut prefs,
                                    &mut edit,
                                ),
                                1 => outputs(
                                    ui,
                                    &model,
                                    live,
                                    &mut prefs,
                                    profile.outputs,
                                    &mut edit,
                                ),
                                2 => crate::pages::inputs(ui, &model, &mut 0, live, &mut edit),
                                3 | 4 => {
                                    draft.matrix(ui, &model, &mut 0, live, view == 3, &mut edit);
                                    if view == 3 {
                                        outputs(ui, &model, live, &mut prefs, 2, &mut edit);
                                    }
                                }
                                5 => {
                                    crate::settings::Settings::default().show(ui, &mut false, true)
                                }
                                6 => crate::pages::levels(ui, &model),
                                _ => draft.routes(ui, &model, live, 0..profile.meters()),
                            }
                        });
                    });
                    assert_eq!(prefs.linked(profile.outputs - 2), live);
                    assert!(edit.is_none());
                    assert!(draft.is_empty());
                }
            }
        }
    }
}
