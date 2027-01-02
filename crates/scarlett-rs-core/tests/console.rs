use scarlett_rs_core::{Backend, Change, Edit, Listen::*, Mixer, Simulator, Snapshot, commit};
fn setup() -> (Simulator, Mixer) {
    let mut device = Simulator::default();
    let mixer = Mixer::new(device.state().unwrap());
    (device, mixer)
}
fn edit(d: &mut Simulator, m: &mut Mixer, e: Edit) {
    *m = commit(d, m, e).unwrap();
    assert!(m.effective().same_controls(&d.state().unwrap()));
}
#[test]
fn every_mix_and_pair_is_independent() {
    for bus in 0..5 {
        for first in [false, true] {
            for second in [false, true] {
                let (mut d, mut m) = setup();
                let before = m.state.clone();
                edit(&mut d, &mut m, Edit::Pair(bus, 0, first));
                edit(&mut d, &mut m, Edit::Pair(bus, 1, second));
                assert_eq!(&m.links[bus][..2], &[first, second]);
                for (i, row) in m.state.mix.iter().enumerate() {
                    for (j, &gain) in row.iter().enumerate() {
                        if j / 2 != bus || i >= 4 {
                            assert_eq!(gain, before.mix[i][j]);
                        } else {
                            assert_eq!(
                                gain,
                                if m.links[bus][i / 2] && i % 2 != j % 2 {
                                    -80.
                                } else {
                                    -6.
                                }
                            );
                        }
                    }
                }
            }
        }
    }
}
#[test]
fn mono_pan_link_and_balance() {
    let (mut d, mut m) = setup();
    for (pan, expected) in [
        (-184, [12., -80.]),
        (184, [-80., 12.]),
        (0, [12., 12.]),
        (33, [-4.5, 12.]),
    ] {
        edit(&mut d, &mut m, Edit::Fader(0, 0, 12., pan));
        assert_eq!(m.state.mix[0][..2], expected);
    }
    edit(&mut d, &mut m, Edit::Pair(0, 0, true));
    assert_eq!(m.state.mix[0][..2], [-6., -80.]);
    edit(&mut d, &mut m, Edit::Fader(0, 0, -10., 20));
    assert_eq!(m.state.mix[0][..2], [-20., -80.]);
    assert_eq!(m.state.mix[1][..2], [-80., -10.]);
    edit(&mut d, &mut m, Edit::Fader(0, 0, -80., 20));
    assert_eq!(m.partner(0, 1), Some((0, 1)));
}
#[test]
fn mute_solo_and_hidden_edits() {
    let (mut d, mut m) = setup();
    edit(&mut d, &mut m, Edit::InputListen(0, 0, Mute));
    edit(&mut d, &mut m, Edit::InputListen(0, 2, Solo));
    edit(&mut d, &mut m, Edit::InputListen(0, 4, Solo));
    assert_eq!(d.state().unwrap().mix[1][0], -80.);
    assert_eq!(d.state().unwrap().mix[3][1], -6.);
    assert_eq!(d.state().unwrap().mix[4][0], -6.);
    edit(&mut d, &mut m, Edit::Fader(0, 0, -14., 0));
    edit(&mut d, &mut m, Edit::InputListen(0, 2, Solo));
    edit(&mut d, &mut m, Edit::InputListen(0, 4, Solo));
    assert_eq!(d.state().unwrap().mix[0][0], -80.);
    assert_eq!(d.state().unwrap().mix[1][0], -6.);
    edit(&mut d, &mut m, Edit::InputListen(0, 0, Solo));
    assert_eq!(d.state().unwrap().mix[0][0], -14.);
    edit(&mut d, &mut m, Edit::Clear);
    assert!(!m.isolated());
}
#[test]
fn monitor_trim_keeps_stereo_offset_and_isolates_per_pair() {
    let (mut d, mut m) = setup();
    edit(&mut d, &mut m, Edit::Output(1, -22));
    edit(&mut d, &mut m, Edit::Monitors(0, -10));
    assert_eq!(m.state.gain, [-10, -14, -18, -18]);
    edit(&mut d, &mut m, Edit::Monitors(0, -127));
    assert_eq!(m.state.gain, [-123, -127, -18, -18]);
    edit(&mut d, &mut m, Edit::OutputListen(2, Mute));
    edit(&mut d, &mut m, Edit::OutputListen(0, Solo));
    assert_eq!(d.state().unwrap().mute, [false, true, true, false]);
    edit(&mut d, &mut m, Edit::Clear);
    assert_eq!(d.state().unwrap().mute, [false, false, true, false]);
}
#[test]
fn input_controls_and_meter_routes() {
    let (mut d, mut m) = setup();
    for i in 0..2 {
        edit(&mut d, &mut m, Edit::Instrument(i, true));
        edit(&mut d, &mut m, Edit::Pad(i, true));
    }
    assert_eq!(m.state.mode, ["Inst", "Inst"]);
    assert_eq!(m.state.pad, [true, true]);
    edit(
        &mut d,
        &mut m,
        Edit::Routes(vec![
            (0, "Off".into()),
            (4, "Mix J".into()),
            (23, "PCM 6".into()),
            (29, "Analogue 3".into()),
        ]),
    );
    let meters = d.meters().unwrap();
    assert_eq!(meters[0], 0);
    assert_eq!(meters[29], meters[8]);
    assert!(meters[23] > 0);
    assert_ne!(meters, d.meters().unwrap());
}
#[test]
fn invalid_requests_do_not_write() {
    let (mut d, m) = setup();
    for e in [
        Edit::Routes(vec![(1, "Off".into()), (6, "Mix A".into())]),
        Edit::Routes(vec![(30, "Off".into())]),
        Edit::Pair(5, 0, true),
        Edit::Pad(2, true),
        Edit::Instrument(9, false),
        Edit::Output(0, 1),
        Edit::Fader(0, 2, f32::NAN, 0),
        Edit::Fader(0, 1, 0.1, 0),
        Edit::Fader(0, 1, 1., 185),
    ] {
        assert!(commit(&mut d, &m, e).is_err());
        assert_eq!(m.state, d.state().unwrap());
    }
}
#[test]
fn concurrent_controller_cannot_be_overwritten() {
    let (mut d, m) = setup();
    d.set(&Change::Gain(0, -42)).unwrap();
    assert!(commit(&mut d, &m, Edit::Output(0, -20)).is_err());
    assert_eq!(d.state().unwrap().gain[0], -42);
}
#[derive(Default)]
struct Fault {
    inner: Simulator,
    log: Vec<Change>,
    fail_second: bool,
}
impl Backend for Fault {
    fn state(&mut self) -> Result<Snapshot, String> {
        self.inner.state()
    }
    fn meters(&mut self) -> Result<Vec<u16>, String> {
        self.inner.meters()
    }
    fn set(&mut self, c: &Change) -> Result<(), String> {
        self.log.push(c.clone());
        if self.fail_second {
            if self.log.len() == 2 {
                return Err("Disconnected".into());
            }
            self.inner.set(c)?;
        }
        Ok(())
    }
}
#[test]
fn readback_detects_ignored_write() {
    let mut d = Fault::default();
    let m = Mixer::new(d.state().unwrap());
    assert!(
        commit(&mut d, &m, Edit::Pad(0, true))
            .unwrap_err()
            .contains("Readback")
    );
}
#[test]
fn attenuate_before_boost_and_stop_on_failure() {
    let mut d = Fault {
        fail_second: true,
        ..Default::default()
    };
    let m = Mixer::new(d.state().unwrap());
    assert!(commit(&mut d, &m, Edit::Fader(0, 0, 0., -184)).is_err());
    assert_eq!(
        d.log,
        vec![Change::Send(0, 1, -80.), Change::Send(0, 0, 0.)]
    );
    assert!(commit(&mut d, &m, Edit::Clear).is_err());
    assert_eq!(d.log.len(), 2);
}

#[test]
fn first_linked_drag_preserves_both_sides() {
    let (mut d, mut m) = setup();
    for b in 0..5 {
        for i in [2, 4] {
            assert_eq!(m.partner(b, i), Some((i, i + 1)));
            let pan = m.pan[b][i];
            assert_eq!(pan, 0);
            edit(&mut d, &mut m, Edit::Fader(b, i, -14., pan));
            assert_eq!(m.state.mix[i][b * 2..b * 2 + 2], [-14., -80.]);
            assert_eq!(m.state.mix[i + 1][b * 2..b * 2 + 2], [-80., -14.]);
        }
    }
}

#[test]
fn all_slots_and_routes_accept_valid_sources() {
    let (mut d, mut m) = setup();
    for i in 0..30 {
        let src = if (6..24).contains(&i) {
            "PCM 6"
        } else {
            "Mix J"
        };
        edit(&mut d, &mut m, Edit::Routes(vec![(i, src.into())]));
        assert_eq!(m.state.routes[i], src);
    }
    for i in 0..18 {
        edit(&mut d, &mut m, Edit::Fader(4, i, -10.5, 0));
        assert_eq!(m.state.mix[i][8..10], [-10.5, -10.5]);
    }
    assert_eq!(m.pair(4), None);
}

#[test]
fn no_source_remap_during_isolation() {
    let (mut d, mut m) = setup();
    edit(&mut d, &mut m, Edit::InputListen(2, 0, Solo));
    let before = d.state().unwrap();
    assert!(commit(&mut d, &m, Edit::Routes(vec![(7, "Off".into())])).is_err());
    assert_eq!(before, d.state().unwrap());
}

#[test]
fn monitor_mute_replaces_only_the_first_output_pair_solo() {
    let mut sim = Simulator::default();
    let m = Mixer::new(sim.state().unwrap())
        .edited(Edit::OutputListen(0, Solo))
        .unwrap()
        .edited(Edit::OutputListen(2, Solo))
        .unwrap();
    let m = m.edited(Edit::MonitorMute(0)).unwrap();
    assert_eq!(m.effective().mute, [true, true, false, true]);
    let m = m.edited(Edit::MonitorMute(0)).unwrap();
    assert_eq!(m.effective().mute, [false, false, false, true]);
}

#[test]
fn matrix_validates_all_sends_before_commit_and_splits_edited_pair() {
    let mut sim = Simulator::default();
    let m = Mixer::new(sim.state().unwrap());
    assert!(m.links[0][1]);
    assert!(
        commit(
            &mut sim,
            &m,
            Edit::Matrix(vec![], vec![(2, 1, -4.), (3, 0, 22.)])
        )
        .is_err()
    );
    assert!(sim.state().unwrap().same_controls(&m.state));
    let next = commit(&mut sim, &m, Edit::Matrix(vec![], vec![(2, 1, -4.)])).unwrap();
    assert!(!next.links[0][1]);
    assert!(next.links[1][1]);
    assert_eq!(next.pan[0][2], 4);
    assert_eq!(next.pan[0][3], 184);
}
#[test]
fn grouping_digital_strips_never_changes_the_device() {
    let (_, m) = setup();
    let pcm = m
        .state
        .profile
        .pairs
        .iter()
        .position(|(l, _)| l == "PCM 1")
        .unwrap();
    let split = m.edited(Edit::GroupDigital(false)).unwrap();
    assert!(!split.links[0][pcm]);
    assert!(split.links[0][1]);
    let grouped = split.edited(Edit::GroupDigital(true)).unwrap();
    assert!(grouped.links[0][pcm]);
    assert!(grouped.effective().same_controls(&m.state));
}

#[test]
fn linked_monitor_drags_match_python_on_all_profiles() {
    for profile in scarlett_rs_core::profiles() {
        for first in (0..profile.outputs).step_by(2) {
            let mut device = Simulator::new(profile);
            let mut m = Mixer::new(device.state().unwrap());
            edit(&mut device, &mut m, Edit::Output(first, -23));
            edit(&mut device, &mut m, Edit::Output(first + 1, -27));
            edit(&mut device, &mut m, Edit::OutputListen(first + 1, Solo));
            let mut expected = m.effective();
            for (i, target, pair) in [
                (0, -33, [-33, -37]),
                (1, -7, [-3, -7]),
                (1, 0, [0, -4]),
                (0, -127, [-123, -127]),
                (1, -27, [-23, -27]),
            ] {
                let change = m.output_fader(first + i, target, true);
                edit(&mut device, &mut m, change);
                expected.gain[first..first + 2].copy_from_slice(&pair);
                assert!(expected.same_controls(&device.state().unwrap()));
            }
            for i in 0..2 {
                let change = m.output_fader(first + i, -14, false);
                edit(&mut device, &mut m, change);
                expected.gain[first + i] = -14;
                assert!(expected.same_controls(&device.state().unwrap()));
            }
            edit(&mut device, &mut m, Edit::MonitorSolo(first));
            expected.mute[first..first + 2].fill(false);
            assert!(m.monitors_soloed(first));
            assert!(expected.same_controls(&device.state().unwrap()));
            edit(&mut device, &mut m, Edit::MonitorMute(first));
            expected.mute[first..first + 2].fill(true);
            assert!(!m.monitors_soloed(first));
            assert!(expected.same_controls(&device.state().unwrap()));
        }
    }
}

#[test]
fn stereo_monitor_buttons_apply_to_both_sides_in_one_edit() {
    let (mut d, mut m) = setup();
    edit(&mut d, &mut m, Edit::OutputListen(2, Solo));
    let other = m.effective().mute[2..].to_vec();
    let gains = m.state.gain.clone();
    edit(&mut d, &mut m, Edit::OutputListen(0, Solo));
    edit(&mut d, &mut m, Edit::MonitorSolo(0));
    assert!(m.monitors_soloed(0));
    assert_eq!(m.effective().mute[..2], [false; 2]);
    edit(&mut d, &mut m, Edit::MonitorSolo(0));
    assert_eq!(m.outputs[..2], [Normal; 2]);
    edit(&mut d, &mut m, Edit::MonitorSolo(0));
    edit(&mut d, &mut m, Edit::MonitorMute(0));
    assert_eq!(m.outputs[..2], [Normal; 2]);
    assert_eq!(m.effective().mute[..2], [true; 2]);
    edit(&mut d, &mut m, Edit::MonitorMute(0));
    assert_eq!(m.effective().mute[..2], [false; 2]);
    assert_eq!(m.effective().mute[2..], other);
    assert_eq!(m.state.gain, gains);
}
