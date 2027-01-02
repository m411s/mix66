use super::*;
use scarlett_rs_core::{Backend, Simulator, commit};

#[test]
fn gain_steps_match_device_resolution() {
    for n in -800..=120 {
        let db = gain(n as f64 / 10.);
        assert_eq!((db * 2.).fract(), 0.);
        assert!((-80.0..=12.).contains(&db));
    }
}

fn collect<T: IsA<gtk::Widget>>(root: &gtk::Widget, result: &mut Vec<T>) {
    if let Some(s) = root.downcast_ref::<T>() {
        result.push(s.clone())
    }
    let mut child = root.first_child();
    while let Some(w) = child {
        collect(&w, result);
        child = w.next_sibling()
    }
}

#[test]
#[ignore = "requires a GTK display, simulator only"]
fn native_views_and_live_edits() {
    gtk::init().unwrap();
    let s = slider(true, -80., 12., 0.5, -8.);
    let entry = numeric(&s);
    for (text, expected) in [
        ("-12,5", -12.5),
        ("nan", -12.5),
        ("50", -12.5),
        ("-13.2 dB", -13.),
    ] {
        entry.set_text(text);
        entry.emit_activate();
        assert_eq!(s.value(), expected);
    }
    s.set_sensitive(false);
    entry.set_text("0");
    entry.emit_activate();
    assert_eq!(s.value(), -13.);
    let provider = gtk::CssProvider::new();
    provider.load_from_string(include_str!("style.css"));
    gtk::style_context_add_provider_for_display(
        &gdk::Display::default().unwrap(),
        &provider,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
    let win = gtk::Window::builder()
        .default_width(1120)
        .default_height(810)
        .build();
    win.add_css_class("scarlett-rs");
    for profile in profiles() {
        for live in [false, true] {
            for monitor_link in [false, true] {
                for page in 0..=VOLUME {
                    let mut sim = Simulator::new(profile);
                    let mut model = Mixer::new(sim.state().unwrap());
                    model.state.meters = sim.meters().unwrap();
                    let (tx, rx) = mpsc::channel();
                    let mut widgets = Widgets::default();
                    let routes = Routes::new();
                    let first = if page == 0 { profile.outputs - 2 } else { 0 };
                    let mut view = View {
                        update: false,
                        tx: &tx,
                        sim: true,
                        prefs: Settings {
                            link_34: monitor_link,
                            link_56: monitor_link,
                            output_pair: first,
                            monitor_link,
                            ..Settings::default()
                        },
                        live,
                        page,
                        bus: 0,
                        routes: &routes,
                        widgets: &mut widgets,
                        auto: None,
                    };
                    let body = column(10);
                    view.build(&body, Some(&model));
                    if page == SETTINGS {
                        body.append(&update_panel(&Updates::default(), &tx));
                    }
                    widgets.refresh(&model);
                    assert!(rx.try_recv().is_err(), "Rendering must not submit edits");
                    if page == 0 || page == 3 {
                        let mut all: Vec<gtk::Scale> = vec![];
                        collect(body.upcast_ref(), &mut all);
                        let fader = all.iter().find(|s| s.adjustment().lower() == -80.).unwrap();
                        assert_eq!(fader.is_sensitive(), live);
                        if live {
                            fader.set_value(-14.3);
                            let Event::Edit(edit) = rx.try_recv().unwrap() else {
                                panic!("Expected live edit")
                            };
                            let after = commit(&mut sim, &model, edit).unwrap();
                            assert_eq!(after.state.mix[0][0], -14.5);
                            assert_eq!(after.state.routes, model.state.routes);
                        }
                    }
                    if page == 7 {
                        let mut all: Vec<gtk::DropDown> = vec![];
                        collect(body.upcast_ref(), &mut all);
                        let source = all.last().unwrap();
                        assert_eq!(source.is_sensitive(), live);
                        if live {
                            source.set_selected(if source.selected() == 0 { 1 } else { 0 });
                            let Event::Route(i, src) = rx.try_recv().unwrap() else {
                                panic!("Source changes must be staged")
                            };
                            assert_eq!(i, profile.meters() - 1);
                            assert_ne!(model.state.routes[i], src);
                            assert!(rx.try_recv().is_err());
                        }
                    }
                    if matches!(page, 0 | 1 | 4) {
                        let indices = widgets
                            .outputs
                            .iter()
                            .filter_map(|(i, master, _, _)| {
                                ((*i / 2 * 2) == first).then_some((*i, *master))
                            })
                            .collect::<Vec<_>>();
                        if monitor_link {
                            assert_eq!(indices, [(first, true)]);
                        } else {
                            assert_eq!(
                                indices,
                                [(first, true), (first, false), (first + 1, false)]
                            );
                        }
                    }
                    if page == 0 {
                        if monitor_link {
                            let mut buttons: Vec<gtk::Button> = vec![];
                            collect(body.upcast_ref(), &mut buttons);
                            let mut controls = buttons
                                .iter()
                                .filter(|b| matches!(b.label().as_deref(), Some("M" | "S")))
                                .rev();
                            for label in ["S", "M"] {
                                let button = controls.next().unwrap();
                                assert_eq!(button.label().as_deref(), Some(label));
                                assert_eq!(button.is_sensitive(), live);
                                if live {
                                    button.emit_clicked();
                                    match (label, rx.try_recv()) {
                                        ("M", Ok(Event::Edit(Edit::MonitorMute(idx))))
                                        | ("S", Ok(Event::Edit(Edit::MonitorSolo(idx))))
                                            if idx == first => {}
                                        _ => panic!("Expected one linked monitor action"),
                                    }
                                }
                            }
                        }
                        let master = &widgets.outputs[0].2;
                        assert_eq!(
                            master.orientation() == gtk::Orientation::Vertical,
                            monitor_link
                        );
                        assert_eq!(master.is_sensitive(), live);
                        if live {
                            master.set_value(-31.);
                            assert!(matches!(
                                rx.try_recv(),
                                Ok(Event::Edit(Edit::Monitors(idx, -31))) if idx==first
                            ));
                        }
                    }
                }
            }
        }
    }
    win.close();
}
