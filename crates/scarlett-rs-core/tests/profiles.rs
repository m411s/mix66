use scarlett_rs_core::{
    Backend, Change, Edit, Listen, Mixer, Simulator, commit, hardware_profile, profile, profiles,
};
#[test]
fn only_verified_usb_ids_can_open() {
    assert_eq!(hardware_profile("1235:8203"), profile("6i6-gen2"));
    for id in ["1235:8204", "1235:8213", "1235:ffff", ""] {
        assert!(hardware_profile(id).is_none());
    }
    assert!(profile("unknown").is_none());
}
#[test]
fn layouts_follow_model_specific_destinations() {
    for (name, analogue, outputs, slots, buses, capture, count) in [
        ("6i6-gen2", 4, 4, 18, 10, 6, 30),
        ("8i6-gen3", 6, 4, 8, 8, 10, 24),
        ("18i8-gen2", 8, 6, 18, 10, 18, 44),
    ] {
        let p = profile(name).unwrap();
        let mut sim = Simulator::new(p);
        let s = sim.state().unwrap();
        assert_eq!(s.routes.len(), count);
        assert_eq!(s.gain.len(), outputs);
        assert_eq!(s.mix.len(), slots);
        assert!(s.mix.iter().all(|row| row.len() == buses));
        assert_eq!(s.profile.analogue, analogue);
        assert_eq!(p.destination(count - 1), ("USB capture", capture));
        assert_eq!(p.destination(outputs + 2), ("Mixer input", 1));
        assert_eq!(p.destination(outputs + 1), ("S/PDIF out", 2));
        assert_eq!(sim.meters().unwrap().len(), count);
        assert_eq!(s.routes[s.slot(0)], "Analogue 1");
        assert_eq!(
            s.routes[s.slot(analogue - 1)],
            format!("Analogue {analogue}")
        );
        assert_eq!(p.mix_range().end, count - capture);
    }
}
#[test]
fn dynamic_limits_apply_to_edits_and_raw_controls() {
    for p in profiles() {
        let mut sim = Simulator::new(p);
        let mut m = Mixer::new(sim.state().unwrap());
        let last = p.slots - 1;
        let bus = p.buses / 2 - 1;
        for change in [
            Change::Pad(p.pads, true),
            Change::Instrument(p.instruments, true),
            Change::Gain(p.outputs, 0),
            Change::Send(p.slots, 0, 0.),
            Change::Send(0, p.buses, 0.),
            Change::Route(p.meters(), "Off".into()),
            Change::Route(p.mix_range().start, "Mix A".into()),
        ] {
            assert!(sim.set(&change).is_err());
        }
        assert!(m.edited(Edit::Fader(bus + 1, 0, -12., 0)).is_err());
        assert!(m.edited(Edit::Pair(0, p.pairs.len(), true)).is_err());
        assert!(m.state.same_controls(&sim.state().unwrap()));
        for e in [
            Edit::Routes(vec![(p.mix_range().end - 1, "PCM 1".into())]),
            Edit::Fader(bus, last, -15., 0),
            Edit::InputListen(bus, last, Listen::Mute),
            Edit::Clear,
            Edit::Output(p.outputs - 1, -22),
            Edit::Pad(p.pads - 1, true),
        ] {
            m = commit(&mut sim, &m, e).unwrap();
        }
        assert_eq!(m.state.mix[last][p.buses - 1], -15.);
        assert_eq!(m.state.gain[p.outputs - 1], -22);
        assert!(m.state.pad[p.pads - 1]);
    }
}
#[test]
fn different_profiles_never_share_control_plans() {
    let mut small = Simulator::new(profile("8i6-gen3").unwrap());
    let mut large = Simulator::new(profile("18i8-gen2").unwrap());
    let initial = small.state().unwrap();
    let mixer = Mixer::new(large.state().unwrap());
    assert!(commit(&mut small, &mixer, Edit::Pad(0, true)).is_err());
    assert_eq!(initial, small.state().unwrap());
    assert!(large.set(&Change::Route(0, "ADAT 8".into())).is_ok());
    assert!(small.set(&Change::Route(0, "ADAT 8".into())).is_err());
    assert!(small.set(&Change::Route(0, "Mix I".into())).is_err());
    assert!(large.set(&Change::Instrument(3, true)).is_err());
}
