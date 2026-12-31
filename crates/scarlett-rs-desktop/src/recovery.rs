//! Reconstruct logical faders only when their masked values still match ALSA.
//! Loading a record never enables writes or restores levels on the device.
use crate::settings;
use scarlett_rs_core::{Change, Listen, Mixer, Snapshot};
use serde::{Deserialize, Serialize};
use std::{fs, io, path::Path};

#[derive(Serialize, Deserialize)]
enum Flag {
    Normal,
    Mute,
    Solo,
}
impl From<&Listen> for Flag {
    fn from(v: &Listen) -> Self {
        match v {
            Listen::Normal => Self::Normal,
            Listen::Solo => Self::Solo,
            Listen::Mute => Self::Mute,
        }
    }
}
impl From<Flag> for Listen {
    fn from(v: Flag) -> Self {
        match v {
            Flag::Normal => Self::Normal,
            Flag::Mute => Self::Mute,
            Flag::Solo => Self::Solo,
        }
    }
}
#[derive(Serialize, Deserialize)]
struct Saved {
    routes: Vec<String>,
    mix: Vec<Vec<f32>>,
    mute: Vec<bool>,
    inputs: Vec<Vec<Flag>>,
    outputs: Vec<Flag>,
    links: Vec<Vec<bool>>,
    pan: Vec<Vec<i32>>,
}
impl Saved {
    fn capture(m: &Mixer) -> Self {
        Self {
            routes: m.state.routes.clone(),
            mix: m.state.mix.clone(),
            mute: m.state.mute.clone(),
            inputs: m
                .inputs
                .iter()
                .map(|row| row.iter().map(Flag::from).collect())
                .collect(),
            outputs: m.outputs.iter().map(Flag::from).collect(),
            links: m.links.clone(),
            pan: m.pan.clone(),
        }
    }
    fn restore(self, s: &Snapshot) -> Option<Mixer> {
        let p = s.profile;
        let buses = p.buses / 2;
        if self.routes != s.routes
            || self.mute.len() != p.outputs
            || self.outputs.len() != p.outputs
            || self.inputs.len() != buses
            || self.inputs.iter().any(|v| v.len() != p.slots)
            || self.links.len() != buses
            || self.links.iter().any(|v| v.len() != p.pairs.len())
            || self.pan.len() != buses
            || self
                .pan
                .iter()
                .any(|v| v.len() != p.slots || v.iter().any(|x| !(-184..=184).contains(x)))
            || self.mix.len() != p.slots
        {
            return None;
        }
        for (i, row) in self.mix.iter().enumerate() {
            if row.len() != p.buses {
                return None;
            }
            for (b, &db) in row.iter().enumerate() {
                Change::Send(i, b, db).validate(p).ok()?;
            }
        }
        let mut state = s.clone();
        state.mix = self.mix;
        state.mute = self.mute;
        let m = Mixer {
            state,
            inputs: self
                .inputs
                .into_iter()
                .map(|v| v.into_iter().map(Listen::from).collect())
                .collect(),
            outputs: self.outputs.into_iter().map(Listen::from).collect(),
            links: self.links,
            pan: self.pan,
        };
        for (b, row) in m.links.iter().enumerate() {
            for (i, &linked) in row.iter().enumerate() {
                if linked {
                    let (l, r) = m.pair(i)?;
                    if m.inputs[b][l] != m.inputs[b][r]
                        || m.state.mix[l][2 * b + 1] != -80.
                        || m.state.mix[r][2 * b] != -80.
                    {
                        return None;
                    }
                }
            }
        }
        (m.isolated() && m.effective().same_controls(s)).then_some(m)
    }
}
pub fn load(path: Option<&Path>, s: Snapshot) -> Mixer {
    path.and_then(|path| fs::read(path).ok())
        .and_then(|bytes| serde_json::from_slice::<Saved>(&bytes).ok())
        .and_then(|saved| saved.restore(&s))
        .unwrap_or_else(|| Mixer::new(s))
}
pub fn save(path: Option<&Path>, m: &Mixer) -> io::Result<()> {
    let path = path.ok_or(io::ErrorKind::NotFound)?;
    if m.isolated() {
        settings::write(path, &serde_json::to_vec(&Saved::capture(m))?)
    } else if path.exists() {
        fs::remove_file(path)
    } else {
        Ok(())
    }
}

#[test]
fn restore_only_matching_isolation() {
    use scarlett_rs_core::{Backend, Edit, Simulator};
    let mut sim = Simulator::default();
    let m = Mixer::new(sim.state().unwrap())
        .edited(Edit::InputListen(0, 2, Listen::Mute))
        .unwrap()
        .edited(Edit::OutputListen(0, Listen::Solo))
        .unwrap();
    let mut observed = m.effective();
    let restored = Saved::capture(&m).restore(&observed).unwrap();
    assert_eq!(restored.inputs, m.inputs);
    assert_eq!(restored.outputs, m.outputs);
    assert!(
        restored
            .edited(Edit::Clear)
            .unwrap()
            .effective()
            .same_controls(&sim.state().unwrap())
    );
    let mut bad = Saved::capture(&m);
    bad.mix[2][0] = 200.;
    assert!(bad.restore(&observed).is_none());
    observed.mix[2][0] = -10.;
    assert!(Saved::capture(&m).restore(&observed).is_none());
}
