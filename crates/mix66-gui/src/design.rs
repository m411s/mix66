//! Shared desktop palette, navigation and calibrated console controls.
use crate::egui::{self, Color32 as Color, RichText, Ui, pos2, vec2};

pub fn tone(ui: &Ui, dark: u32, light: u32) -> Color {
    let value = if ui.visuals().dark_mode { dark } else { light };
    Color::from_rgb((value >> 16) as u8, (value >> 8) as u8, value as u8)
}
pub fn teal(ui: &Ui) -> Color {
    tone(ui, 0x58e2c4, 0x006959)
}
pub fn surface(ui: &Ui) -> Color {
    tone(ui, 0x202631, 0xffffff)
}
pub fn quiet(ui: &Ui) -> Color {
    tone(ui, 0xaab6c7, 0x536278)
}
pub fn apply(ui: &mut Ui) {
    let text = tone(ui, 0xeaf0f9, 0x172133);
    let edge = tone(ui, 0x37404f, 0xd6dfea);
    let idle = tone(ui, 0x313a49, 0xe7edf5);
    let hover = tone(ui, 0x424e61, 0xd7e2ed);
    let selected = tone(ui, 0x185c55, 0xb9eee1);
    let accent = teal(ui);
    let weak = quiet(ui);
    let raised = surface(ui);
    let style = ui.style_mut();
    style.spacing.button_padding = vec2(9., 4.);
    style.spacing.item_spacing = vec2(8., 5.);
    style.spacing.interact_size.y = 24.;
    style.spacing.slider_rail_height = 5.;
    let v = &mut style.visuals;
    v.weak_text_color = Some(weak);
    v.selection.bg_fill = selected;
    v.selection.stroke = egui::Stroke::new(1.5_f32, accent);
    v.faint_bg_color = raised;
    v.widgets.noninteractive.bg_stroke.color = edge;
    v.widgets.noninteractive.fg_stroke.color = text;
    for (w, bg) in [
        (&mut v.widgets.inactive, idle),
        (&mut v.widgets.hovered, hover),
        (&mut v.widgets.active, selected),
        (&mut v.widgets.open, hover),
    ] {
        w.bg_fill = bg;
        w.weak_bg_fill = bg;
        w.fg_stroke.color = text;
        w.corner_radius = 6.into();
    }
}
pub fn brand(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(34., 34.), egui::Sense::hover());
    ui.painter()
        .rect_filled(r, 9., Color::from_rgb(69, 216, 181));
    for (n, y) in [12., 21., 15.].into_iter().enumerate() {
        let x = r.left() + 9. + 8. * n as f32;
        let ink = Color::from_rgb(13, 46, 43);
        ui.painter()
            .vline(x, r.top() + 7.0..=r.bottom() - 7., (1.6, ink));
        ui.painter().rect_filled(
            egui::Rect::from_center_size(pos2(x, r.top() + y), vec2(5., 7.)),
            1.,
            ink,
        );
    }
}
pub fn tab(ui: &mut Ui, name: &str, current: bool) -> bool {
    let color = if current { teal(ui) } else { quiet(ui) };
    let r = ui.add(
        egui::Button::new(RichText::new(name).size(14.).strong().color(color))
            .frame_when_inactive(false)
            .min_size(vec2(0., 34.)),
    );
    if current {
        ui.painter()
            .hline(r.rect.x_range(), r.rect.bottom(), (2.5, color));
    }
    r.clicked()
}
pub fn strip(ui: &mut Ui, accent: Color, category: &str, name: &str, width: f32) {
    ui.set_width(width);
    let (r, _) = ui.allocate_exact_size(vec2(width, 3.), egui::Sense::hover());
    ui.painter().rect_filled(r, 2., accent);
    ui.add_space(2.);
    ui.label(RichText::new(category).size(11.).strong().color(accent));
    ui.label(RichText::new(name).size(20.).strong());
}
pub const HEIGHT: f32 = 216.;
pub fn fader<T: egui::emath::Numeric>(
    ui: &mut Ui,
    gain: &mut T,
    range: std::ops::RangeInclusive<T>,
    step: f64,
) -> bool {
    let low = range.start().to_f64() as f32;
    let high = range.end().to_f64() as f32;
    let response = ui
        .scope(|ui| {
            ui.spacing_mut().slider_width = HEIGHT;
            ui.spacing_mut().interact_size.y = 35.;
            ui.spacing_mut().slider_rail_height = 6.;
            ui.add(
                egui::Slider::new(gain, range)
                    .step_by(step)
                    .vertical()
                    .show_value(false)
                    .handle_shape(egui::style::HandleShape::Rect { aspect_ratio: 1.1 }),
            )
        })
        .inner;
    let r = response.rect;
    let y = |v: f32| r.bottom() - 15.4 - (r.height() - 30.8) * (v - low) / (high - low);
    let p = ui.painter();
    let x = r.center().x;
    let marker = if response.hovered() || response.has_focus() {
        teal(ui)
    } else {
        tone(ui, 0xd8e1ee, 0x485973)
    };
    let thumb = egui::Rect::from_center_size(pos2(x, y(gain.to_f64() as f32)), vec2(28., 31.));
    p.rect_filled(thumb, 5., marker);
    p.hline(
        x - 12.0..=x + 12.,
        thumb.center().y,
        (2., tone(ui, 0x1a2637, 0xffffff)),
    );
    let (ticks, _) = ui.allocate_exact_size(vec2(34., HEIGHT), egui::Sense::hover());
    for db in [-120, -100, -80, -60, -48, -36, -24, -18, -12, -6, 0, 6, 12] {
        if db as f32 > high || (db as f32) < low {
            continue;
        }
        let at = y(db as f32);
        let major = db == 0 || db % 12 == 0 || db <= -80;
        let tint = if db == 0 { teal(ui) } else { quiet(ui) };
        tick(ui, ticks.left(), at, major, tint, db);
    }
    response.changed()
}
fn tick(ui: &Ui, x: f32, y: f32, major: bool, color: Color, db: i32) {
    let end = x + if major { 7. } else { 4. };
    ui.painter().hline(x..=end, y, (1., color));
    if major {
        ui.painter().text(
            pos2(x + 10., y),
            egui::Align2::LEFT_CENTER,
            if db > 0 {
                format!("+{db}")
            } else {
                db.to_string()
            },
            egui::FontId::monospace(10.),
            color,
        );
    }
}

#[derive(Clone, Copy)]
pub enum Section {
    Input,
    Output,
    Digital,
    Usb,
}
impl Section {
    pub fn color(self, ui: &Ui) -> Color {
        match self {
            Self::Input => teal(ui),
            Self::Output => tone(ui, 0xff8b98, 0xb6344b),
            Self::Digital => tone(ui, 0x8acbff, 0x245788),
            Self::Usb => tone(ui, 0xb7a5ff, 0x6444b0),
        }
    }
}

pub fn panel(ui: &mut Ui, section: Section, title: &str, body: impl FnOnce(&mut Ui)) {
    let accent = section.color(ui);
    let width = ui.available_width();
    let frame = egui::Frame::group(ui.style())
        .fill(surface(ui))
        .inner_margin(15.)
        .corner_radius(12.);
    frame.show(ui, |ui| {
        ui.set_width((width - 32.).max(0.));
        ui.horizontal_wrapped(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(4., 18.), egui::Sense::hover());
            ui.painter().rect_filled(r, 2., accent);
            ui.label(RichText::new(title).size(17.).strong().color(accent));
        });
        ui.add_space(6.);
        body(ui);
    });
    ui.add_space(7.);
}

pub fn caption(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).size(12.).color(quiet(ui)));
}
