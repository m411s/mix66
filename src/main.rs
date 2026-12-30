use eframe::egui::{self, Color32, RichText};
use std::{
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};
#[cfg(target_os = "linux")]
mod linux;

#[derive(Clone, Default)]
struct Snapshot {
    sync: String,
    mode: [String; 2],
    pad: [bool; 2],
    routes: [String; 30],
    gain: [i32; 4],
    mute: [bool; 4],
    mix: [[f32; 10]; 18],
    meters: [u16; 30],
}
trait Backend {
    fn state(&mut self) -> Result<Snapshot, String>;
    fn meters(&mut self) -> Result<[u16; 30], String>;
}
impl Snapshot {
    fn level(&self, name: &str) -> Option<u16> {
        self.routes
            .iter()
            .position(|s| s == name)
            .map(|i| self.meters[i])
    }
}
type Shared = Arc<Mutex<Result<Snapshot, String>>>;
#[cfg(target_os = "linux")]
fn connect() -> Result<impl Backend, String> {
    linux::Scarlett::open()
}
fn run(shared: &Shared) -> Result<(), String> {
    let mut device = connect()?;
    let mut state = device.state()?;
    let mut last = Instant::now();
    loop {
        if last.elapsed() >= Duration::from_millis(500) {
            state = device.state()?;
            last = Instant::now();
        }
        state.meters = device.meters()?;
        *shared.lock().unwrap() = Ok(state.clone());
        thread::sleep(Duration::from_millis(40));
    }
}
const GREEN: Color32 = Color32::from_rgb(73, 220, 171);
fn meter(ui: &mut egui::Ui, raw: Option<u16>) {
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 14.), egui::Sense::hover());
    let db = raw.map(dbfs);
    let fill = ((db.unwrap_or(-60.) + 60.) / 60.).clamp(0., 1.);
    for n in 0..40 {
        let step = rect.width() / 40.;
        let bar = egui::Rect::from_min_size(
            rect.min + egui::vec2(n as f32 * step, 0.),
            egui::vec2((step - 2.).max(1.), 14.),
        );
        let color = if n as f32 >= fill * 40. {
            ui.visuals().faint_bg_color
        } else if n >= 38 {
            Color32::LIGHT_RED
        } else if n >= 32 {
            Color32::GOLD
        } else {
            GREEN
        };
        ui.painter().rect_filled(bar, 1., color);
    }
}
fn dbfs(v: u16) -> f32 {
    20. * (f32::from(v) / 4095.).log10()
}
fn channel(ui: &mut egui::Ui, name: String, info: String, raw: Option<u16>) {
    egui::Frame::group(ui.style())
        .inner_margin(14.)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.strong(name);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.monospace(match raw {
                        None => "No route".into(),
                        Some(0) => "−∞ dBFS".into(),
                        Some(v) => format!("{:.1} dBFS", dbfs(v)),
                    });
                });
            });
            ui.add_space(6.);
            meter(ui, raw);
            ui.add_space(4.);
            ui.weak(info);
        });
}
struct App {
    shared: Shared,
    bus: usize,
    view: usize,
}
impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        ctx.request_repaint_after(Duration::from_millis(40));
        let current = self.shared.lock().unwrap().clone();
        egui::CentralPanel::default()
            .frame(egui::Frame::central_panel(&ctx.style()).inner_margin(22.))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Mix 6i6").size(28.).strong());
                    ui.add_space(10.);
                    ui.weak("Scarlett 6i6  /  2nd Gen");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.strong("READ ONLY");
                        if let Ok(s) = &current {
                            ui.separator();
                            ui.label(format!("Sync   {}", s.sync));
                        }
                    });
                });
                ui.add_space(14.);
                ui.horizontal(|ui| {
                    for (i, name) in ["Levels", "Mixer", "Routing"].iter().enumerate() {
                        ui.selectable_value(&mut self.view, i, *name);
                    }
                });
                ui.add_space(12.);
                ui.separator();
                ui.add_space(12.);
                let s = match current {
                    Ok(s) => s,
                    Err(e) => {
                        ui.heading(e);
                        ui.label("Retrying automatically…");
                        return;
                    }
                };
                egui::ScrollArea::vertical().show(ui, |ui| match self.view {
                    0 => {
                        ui.columns(2, |cols| {
                            for (col, heading) in
                                cols.iter_mut().zip(["Analogue inputs", "Monitor outputs"])
                            {
                                col.heading(heading);
                                col.add_space(10.);
                            }
                            for i in 0..4 {
                                let info = if i < 2 {
                                    format!(
                                        "{}    /    Pad {}",
                                        s.mode[i],
                                        if s.pad[i] { "on" } else { "off" }
                                    )
                                } else {
                                    "Line".into()
                                };
                                channel(
                                    &mut cols[0],
                                    format!("IN {}", i + 1),
                                    info,
                                    s.level(&format!("Analogue {}", i + 1)),
                                );
                                channel(
                                    &mut cols[1],
                                    format!("OUT {}   {}", i + 1, ["L", "R"][i % 2]),
                                    format!(
                                        "{}    /    {} dB    {}",
                                        s.routes[i],
                                        s.gain[i],
                                        if s.mute[i] { "MUTED" } else { "" }
                                    ),
                                    Some(s.meters[i]),
                                );
                                for col in cols.iter_mut() {
                                    col.add_space(8.);
                                }
                            }
                        });
                        ui.weak(
                            "Output meters show the routed signal before analogue attenuation.",
                        );
                    }
                    1 => {
                        ui.horizontal(|ui| {
                            for (i, b) in ["A / B", "C / D", "E / F", "G / H", "I / J"]
                                .iter()
                                .enumerate()
                            {
                                ui.selectable_value(&mut self.bus, i, *b);
                            }
                        });
                        ui.add_space(12.);
                        for (i, source) in s.routes[6..24].iter().enumerate() {
                            if source == "Off" {
                                continue;
                            }
                            let j = 2 * self.bus;
                            channel(
                                ui,
                                format!("{:02}    {source}", i + 1),
                                format!(
                                    "L   {:.1} dB       R   {:.1} dB",
                                    s.mix[i][j],
                                    s.mix[i][j + 1]
                                ),
                                Some(s.meters[6 + i]),
                            );
                            ui.add_space(6.);
                        }
                    }
                    _ => {
                        egui::Grid::new("routes")
                            .striped(true)
                            .spacing([48., 10.])
                            .show(ui, |ui| {
                                ui.strong("Destination");
                                ui.strong("Source");
                                ui.strong("Level");
                                ui.end_row();
                                for (i, source) in s.routes.iter().enumerate() {
                                    let (name, start) = match i {
                                        0..=3 => ("Analogue out", 0),
                                        4..=5 => ("S/PDIF out", 4),
                                        6..=23 => ("Mixer input", 6),
                                        _ => ("USB capture", 24),
                                    };
                                    ui.label(format!("{name} {}", i + 1 - start));
                                    ui.label(source);
                                    ui.monospace(format!("{:.1} dBFS", dbfs(s.meters[i])));
                                    ui.end_row();
                                }
                            });
                    }
                });
            });
    }
}
fn main() -> eframe::Result {
    if std::env::args().any(|a| a == "--probe") {
        let result = connect().and_then(|mut device| {
            let state = device.state()?;
            let values = device.meters()?;
            println!(
                "Scarlett 6i6 Gen 2 | Sync: {} | {} meters",
                state.sync,
                values.len()
            );
            for i in 0..4 {
                println!(
                    "OUT {}: {} / {} dB / mute {}",
                    i + 1,
                    state.routes[i],
                    state.gain[i],
                    state.mute[i]
                );
            }
            Ok(())
        });
        if let Err(e) = result {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return Ok(());
    }
    let shared = Arc::new(Mutex::new(Err("Connecting…".into())));
    let worker = shared.clone();
    thread::spawn(move || {
        loop {
            if let Err(e) = run(&worker) {
                *worker.lock().unwrap() = Err(e);
            }
            thread::sleep(Duration::from_secs(2));
        }
    });
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([860., 660.])
            .with_min_inner_size([620., 460.]),
        ..Default::default()
    };
    eframe::run_native(
        "Mix 6i6 • Rust",
        options,
        Box::new(move |_| {
            Ok(Box::new(App {
                shared,
                bus: 0,
                view: 0,
            }))
        }),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scale() {
        assert_eq!(dbfs(4095), 0.);
        assert_eq!(dbfs(0), f32::NEG_INFINITY);
        assert!((dbfs(2048) + 6.02).abs() < 0.01);
    }
    #[test]
    fn routing() {
        let mut s = Snapshot::default();
        assert_eq!(s.level("Analogue 3"), None);
        s.routes[26] = "Analogue 3".into();
        s.meters[26] = 23;
        assert_eq!(s.level("Analogue 3"), Some(23));
    }
}
