//! Shared desktop palette, navigation and calibrated console controls.
use crate::egui::{self, Color32 as Color, RichText, Ui, pos2, vec2};
use crate::settings::Scheme;

pub fn tone(ui: &Ui, dark: u32, light: u32) -> Color {
    let value = if ui.visuals().dark_mode { dark } else { light };
    Color::from_rgb((value >> 16) as u8, (value >> 8) as u8, value as u8)
}

pub fn set_scheme(ctx: &egui::Context, scheme: Scheme) {
    ctx.data_mut(|data| data.insert_temp(egui::Id::new("colour_scheme"), scheme));
}
fn graphite(ui: &Ui) -> bool {
    ui.ctx()
        .data(|data| data.get_temp::<Scheme>(egui::Id::new("colour_scheme")))
        == Some(Scheme::Graphite)
}
pub fn accent(ui: &Ui) -> Color {
    if graphite(ui) {
        quiet(ui)
    } else {
        tone(ui, 0xff6578, 0xaf1730)
    }
}
pub fn surface(ui: &Ui) -> Color {
    tone(ui, 0x262628, 0xffffff)
}
pub fn quiet(ui: &Ui) -> Color {
    tone(ui, 0xbdbdc2, 0x535358)
}
pub fn apply(ui: &mut Ui) {
    let text = tone(ui, 0xf3f3f4, 0x1a1a1d);
    let edge = tone(ui, 0x414144, 0xd6d6da);
    let idle = tone(ui, 0x3a3a3e, 0xe7e7ea);
    let hover = tone(ui, 0x48484d, 0xd7d7db);
    let selected = if graphite(ui) {
        tone(ui, 0x56565b, 0xd0d0d4)
    } else {
        tone(ui, 0xaf1730, 0xffccd3)
    };
    let accent = accent(ui);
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
pub fn app_icon() -> egui::IconData {
    eframe::icon_data::from_png_bytes(include_bytes!("../../../packaging/scarlett-rs.png"))
        .expect("embedded app icon")
}
pub fn brand(ui: &mut Ui) {
    let texture = ui
        .ctx()
        .data_mut(|data| data.get_temp::<egui::TextureHandle>(egui::Id::new("app-icon")));
    let texture = texture.unwrap_or_else(|| {
        let icon = app_icon();
        let image = egui::ColorImage::from_rgba_unmultiplied(
            [icon.width as usize, icon.height as usize],
            &icon.rgba,
        );
        let handle = ui
            .ctx()
            .load_texture("app-icon", image, egui::TextureOptions::LINEAR);
        ui.ctx()
            .data_mut(|data| data.insert_temp(egui::Id::new("app-icon"), handle.clone()));
        handle
    });
    ui.image((texture.id(), vec2(34., 34.)));
}
pub fn tab(ui: &mut Ui, name: &str, current: bool) -> bool {
    let color = if current { accent(ui) } else { quiet(ui) };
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
pub const HEIGHT: f32 = 194.;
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
        accent(ui)
    } else {
        tone(ui, 0xe5e5e7, 0x515156)
    };
    let thumb = egui::Rect::from_center_size(pos2(x, y(gain.to_f64() as f32)), vec2(28., 31.));
    p.rect_filled(thumb, 5., marker);
    p.hline(
        x - 12.0..=x + 12.,
        thumb.center().y,
        (2., tone(ui, 0x1a1a1d, 0xffffff)),
    );
    let (ticks, _) = ui.allocate_exact_size(vec2(34., HEIGHT), egui::Sense::hover());
    for db in [-120, -100, -80, -60, -48, -36, -24, -18, -12, -6, 0, 6, 12] {
        if db as f32 > high || (db as f32) < low {
            continue;
        }
        let at = y(db as f32);
        let major = db == 0 || db % 12 == 0 || db <= -80;
        let tint = if db == 0 { accent(ui) } else { quiet(ui) };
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
            Self::Output => tone(ui, 0xd6d6d9, 0x353538),
            _ => quiet(ui),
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
