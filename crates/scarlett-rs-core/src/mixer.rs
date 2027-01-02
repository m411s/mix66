use crate::{Backend, Profile, Snapshot};
pub type Result<T> = std::result::Result<T, String>;
#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    Gain(usize, i32),
    Mute(usize, bool),
    Instrument(usize, bool),
    Pad(usize, bool),
    Send(usize, usize, f32),
    Route(usize, String),
}
impl Change {
    pub fn validate(&self, profile: &Profile) -> Result<()> {
        let ok = match self {
            Self::Gain(i, g) => *i < profile.outputs && (-127..=0).contains(g),
            Self::Mute(i, _) => *i < profile.outputs,
            Self::Instrument(i, _) => *i < profile.instruments,
            Self::Pad(i, _) => *i < profile.pads,
            Self::Send(i, b, g) => {
                *i < profile.slots
                    && *b < profile.buses
                    && (-80.0..=12.0).contains(g)
                    && (g * 2.).fract() == 0.
            }
            Self::Route(i, s) => profile.allowed(*i, s),
        };
        if ok {
            Ok(())
        } else {
            Err(format!("Invalid control: {self:?}"))
        }
    }
    pub(crate) fn apply(&self, s: &mut Snapshot) -> Result<()> {
        self.validate(s.profile)?;
        match *self {
            Self::Gain(i, v) => s.gain[i] = v,
            Self::Mute(i, v) => s.mute[i] = v,
            Self::Instrument(i, v) => s.mode[i] = if v { "Inst" } else { "Line" }.into(),
            Self::Pad(i, v) => s.pad[i] = v,
            Self::Send(i, b, v) => s.mix[i][b] = v,
            Self::Route(i, ref v) => s.routes[i] = v.clone(),
        }
        Ok(())
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Listen {
    #[default]
    Normal,
    Mute,
    Solo,
}
#[derive(Clone, Debug)]
pub enum Edit {
    Instrument(usize, bool),
    Pad(usize, bool),
    Output(usize, i32),
    // First analogue output (zero-based, even) of a physical pair.
    Monitors(usize, i32),
    MonitorMute(usize),
    MonitorSolo(usize),
    GroupDigital(bool),
    Matrix(Vec<(usize, String)>, Vec<(usize, usize, f32)>),
    OutputListen(usize, Listen),
    Pair(usize, usize, bool),
    // Gain in dB, signed attenuation of the quieter side in half-dB steps.
    Fader(usize, usize, f32, i32),
    InputListen(usize, usize, Listen),
    Routes(Vec<(usize, String)>),
    Clear,
}

#[derive(Clone, Debug)]
pub struct Mixer {
    pub state: Snapshot,
    pub inputs: Vec<Vec<Listen>>,
    pub outputs: Vec<Listen>,
    pub links: Vec<Vec<bool>>,
    pub pan: Vec<Vec<i32>>,
}
fn slots(s: &Snapshot, pair: usize) -> Option<(usize, usize)> {
    let (a, b) = s.profile.pairs.get(pair)?;
    let find = |name: &str| {
        let mut matches = s.routes[s.profile.mix_range()]
            .iter()
            .enumerate()
            .filter(|(_, v)| *v == name);
        let first = matches.next()?.0;
        matches.next().is_none().then_some(first)
    };
    Some((find(a)?, find(b)?))
}
fn atten(left: f32, right: f32) -> i32 {
    if left == right {
        0
    } else if left == -80. {
        184
    } else if right == -80. {
        -184
    } else {
        ((right - left) * 2.) as i32
    }
}
impl Mixer {
    pub fn new(state: Snapshot) -> Self {
        let profile = state.profile;
        let mut m = Self {
            state,
            inputs: vec![vec![Listen::Normal; profile.slots]; profile.buses / 2],
            outputs: vec![Listen::Normal; profile.outputs],
            links: vec![vec![false; profile.pairs.len()]; profile.buses / 2],
            pan: vec![vec![0; profile.slots]; profile.buses / 2],
        };
        for bus in 0..profile.buses / 2 {
            let j = 2 * bus;
            for (i, row) in m.state.mix.iter().enumerate() {
                m.pan[bus][i] = atten(row[j], row[j + 1]);
            }
            for p in 0..profile.pairs.len() {
                if let Some((a, b)) = slots(&m.state, p) {
                    let (x, y) = (&m.state.mix[a], &m.state.mix[b]);
                    m.links[bus][p] =
                        x[j] > -80. && x[j] == y[j + 1] && x[j + 1] == -80. && y[j] == -80.;
                    if m.links[bus][p] {
                        m.pan[bus][a] = 0;
                    }
                }
            }
        }
        m
    }
    pub fn pair(&self, p: usize) -> Option<(usize, usize)> {
        slots(&self.state, p)
    }
    pub fn partner(&self, bus: usize, i: usize) -> Option<(usize, usize)> {
        self.links
            .get(bus)?
            .iter()
            .enumerate()
            .find_map(|(p, &on)| {
                if !on {
                    return None;
                }
                let (a, b) = self.pair(p)?;
                (a == i || b == i).then_some((a, b))
            })
    }
    pub fn monitors_soloed(&self, first: usize) -> bool {
        self.outputs[first..first + 2] == [Listen::Solo; 2]
    }
    pub fn isolated(&self) -> bool {
        self.inputs
            .iter()
            .flatten()
            .chain(self.outputs.iter())
            .any(|s| *s != Listen::Normal)
    }
    pub fn suppressed(&self, b: usize, i: usize) -> bool {
        let f = self.inputs[b][i];
        f == Listen::Mute || (f != Listen::Solo && self.inputs[b].contains(&Listen::Solo))
    }
    pub fn effective(&self) -> Snapshot {
        let mut s = self.state.clone();
        let profile = s.profile;
        for b in 0..profile.buses / 2 {
            for i in 0..profile.slots {
                if s.routes[s.slot(i)] != "Off" && self.suppressed(b, i) {
                    s.mix[i][2 * b..2 * b + 2].fill(-80.);
                }
            }
        }
        for i in 0..profile.outputs {
            let first = i / 2 * 2;
            s.mute[i] |= self.outputs[i] != Listen::Solo
                && self.outputs[first..first + 2].contains(&Listen::Solo);
        }
        s
    }
    /// Translate a drag on either monitor into the existing master trim.
    /// The master references the louder side. Preserve the offset even when
    /// the quieter fader requests more headroom than the pair has left.
    pub fn output_fader(&self, index: usize, target: i32, linked: bool) -> Edit {
        if linked && index < self.state.profile.outputs && (-127..=0).contains(&target) {
            let gains = &self.state.gain;
            let delta = target - gains[index];
            let first = index / 2 * 2;
            Edit::Monitors(first, (gains[first].max(gains[first + 1]) + delta).min(0))
        } else {
            Edit::Output(index, target)
        }
    }
    pub fn edited(&self, edit: Edit) -> Result<Self> {
        let mut next = self.clone();
        let s = &mut next.state;
        let profile = s.profile;
        match edit {
            Edit::Instrument(i, v) => Change::Instrument(i, v).apply(s)?,
            Edit::Pad(i, v) => Change::Pad(i, v).apply(s)?,
            Edit::Output(i, v) => Change::Gain(i, v).apply(s)?,
            Edit::GroupDigital(group) => {
                // Group compatible digital pairs without changing any send levels.
                for b in 0..profile.buses / 2 {
                    let j = 2 * b;
                    for p in profile.analogue / 2..profile.pairs.len() {
                        let Some((l, r)) = self.pair(p) else { continue };
                        if self.links[b][p] == group {
                            continue;
                        }
                        let left = &s.mix[l];
                        let right = &s.mix[r];
                        if group
                            && (left[j + 1] != -80.
                                || right[j] != -80.
                                || left[j] != right[j + 1]
                                || self.inputs[b][l] != self.inputs[b][r])
                        {
                            continue;
                        }
                        next.links[b][p] = group;
                        next.pan[b][l] = if group {
                            0
                        } else {
                            atten(left[j], left[j + 1])
                        };
                        next.pan[b][r] = atten(right[j], right[j + 1]);
                    }
                }
            }
            Edit::MonitorSolo(first) if first.is_multiple_of(2) && first < profile.outputs => {
                let flag = if self.monitors_soloed(first) {
                    Listen::Normal
                } else {
                    Listen::Solo
                };
                next.outputs[first..first + 2].fill(flag);
                s.mute[first..first + 2].fill(false);
            }
            Edit::MonitorMute(first) if first.is_multiple_of(2) && first < profile.outputs => {
                let mute = !self.effective().mute[first..first + 2].iter().all(|v| *v);
                next.outputs[first..first + 2].fill(Listen::Normal);
                s.mute[first..first + 2].fill(mute);
            }
            Edit::Matrix(routes, sends) => {
                let mut result = self.edited(Edit::Routes(routes))?;
                for (slot, bus, value) in sends {
                    Change::Send(slot, bus, value).apply(&mut result.state)?;
                    let b = bus / 2;
                    if let Some((left, right)) = result.partner(b, slot) {
                        for (p, linked) in result.links[b].iter_mut().enumerate() {
                            if *linked && slots(&result.state, p) == Some((left, right)) {
                                *linked = false;
                            }
                        }
                        for i in [left, right] {
                            let row = &result.state.mix[i];
                            result.pan[b][i] = atten(row[b * 2], row[b * 2 + 1]);
                        }
                    } else {
                        let row = &result.state.mix[slot];
                        result.pan[b][slot] = atten(row[b * 2], row[b * 2 + 1]);
                    }
                }
                return Ok(result);
            }
            Edit::Monitors(first, v) if first.is_multiple_of(2) && first < profile.outputs => {
                Change::Gain(first, v).validate(s.profile)?;
                let delta = (v - s.gain[first].max(s.gain[first + 1]))
                    .max(-127 - s.gain[first].min(s.gain[first + 1]));
                s.gain[first] += delta;
                s.gain[first + 1] += delta;
            }
            Edit::OutputListen(i, f) if i < profile.outputs => {
                if f == Listen::Mute {
                    s.mute[i] = !s.mute[i];
                    next.outputs[i] = Listen::Normal;
                } else if f == Listen::Solo {
                    next.outputs[i] = toggle(next.outputs[i], f);
                    s.mute[i] = false;
                }
            }
            Edit::Pair(b, p, on) if b < profile.buses / 2 => {
                let (l, r) = self.pair(p).ok_or("Pair requires two unique sources")?;
                let j = 2 * b;
                let peak = |i: usize| s.mix[i][j].max(s.mix[i][j + 1]);
                let (a, c) = (peak(l), peak(r));
                if on {
                    if self.inputs[b][l] != self.inputs[b][r] {
                        return Err("Match mute/solo before linking".into());
                    }
                    let gain = a.min(c);
                    s.mix[l][j..j + 2].copy_from_slice(&[gain, -80.]);
                    s.mix[r][j..j + 2].copy_from_slice(&[-80., gain]);
                } else {
                    s.mix[l][j..j + 2].fill(a);
                    s.mix[r][j..j + 2].fill(c);
                }
                next.links[b][p] = on;
                next.pan[b][l] = 0;
                next.pan[b][r] = 0;
            }
            Edit::Fader(b, i, g, pan)
                if b < profile.buses / 2
                    && i < profile.slots
                    && s.routes[s.slot(i)] != "Off"
                    && (-184..=184).contains(&pan) =>
            {
                let j = b * 2;
                Change::Send(i, j, g).validate(s.profile)?;
                let l = (g - pan.max(0) as f32 / 2.).max(-80.);
                let r = (g + pan.min(0) as f32 / 2.).max(-80.);
                if let Some((a, c)) = self.partner(b, i) {
                    s.mix[a][j] = l;
                    s.mix[c][j + 1] = r;
                    next.pan[b][a] = pan;
                } else {
                    s.mix[i][j..j + 2].copy_from_slice(&[l, r]);
                    next.pan[b][i] = pan;
                }
            }
            Edit::InputListen(b, i, f)
                if b < profile.buses / 2 && i < profile.slots && s.routes[s.slot(i)] != "Off" =>
            {
                let (a, c) = self.partner(b, i).unwrap_or((i, i));
                let flag = toggle(self.inputs[b][i], f);
                next.inputs[b][a] = flag;
                next.inputs[b][c] = flag;
            }
            Edit::Routes(changes) => {
                for (i, source) in changes {
                    if profile.mix_range().contains(&i) && self.isolated() {
                        return Err("Clear mute and solo before changing mixer sources".into());
                    }
                    Change::Route(i, source).apply(s)?;
                }
                for p in 0..profile.pairs.len() {
                    if self.pair(p) != slots(s, p) {
                        for b in 0..profile.buses / 2 {
                            next.links[b][p] = false;
                            if let Some((left, right)) = self.pair(p) {
                                for i in [left, right] {
                                    next.pan[b][i] = atten(s.mix[i][b * 2], s.mix[i][b * 2 + 1]);
                                }
                            }
                        }
                    }
                }
            }
            Edit::Clear => {
                next.inputs = vec![vec![Listen::Normal; profile.slots]; profile.buses / 2];
                next.outputs = vec![Listen::Normal; profile.outputs];
            }
            _ => return Err("Invalid mixer edit".into()),
        }
        Ok(next)
    }
}
fn toggle(old: Listen, want: Listen) -> Listen {
    if old == want { Listen::Normal } else { want }
}
fn diff(a: &Snapshot, b: &Snapshot) -> Vec<Change> {
    let profile = a.profile;
    let mut out = vec![];
    for i in 0..profile.outputs {
        if a.gain[i] != b.gain[i] {
            out.push(Change::Gain(i, b.gain[i]))
        }
        if a.mute[i] != b.mute[i] {
            out.push(Change::Mute(i, b.mute[i]))
        }
    }
    for i in 0..profile.instruments {
        if a.mode[i] != b.mode[i] {
            out.push(Change::Instrument(i, b.mode[i] == "Inst"))
        }
    }
    for i in 0..profile.pads {
        if a.pad[i] != b.pad[i] {
            out.push(Change::Pad(i, b.pad[i]))
        }
    }
    for i in 0..profile.slots {
        for j in 0..profile.buses {
            if a.mix[i][j] != b.mix[i][j] {
                out.push(Change::Send(i, j, b.mix[i][j]))
            }
        }
    }
    for i in 0..profile.meters() {
        if a.routes[i] != b.routes[i] {
            out.push(Change::Route(i, b.routes[i].clone()))
        }
    }
    out.sort_by_key(|change| match *change {
        Change::Gain(i, v) => u8::from(v > a.gain[i]) * 2,
        Change::Send(i, j, v) => u8::from(v > a.mix[i][j]) * 2,
        Change::Mute(_, true) => 0,
        Change::Pad(_, true) => 0,
        Change::Mute(_, false) | Change::Pad(_, false) => 2,
        _ => 1,
    });
    out
}
impl Snapshot {
    pub fn same_controls(&self, other: &Self) -> bool {
        self.profile == other.profile
            && self.mode == other.mode
            && self.pad == other.pad
            && self.gain == other.gain
            && self.mute == other.mute
            && self.routes == other.routes
            && self.mix == other.mix
    }
}
/// Validate the complete plan, attenuate first, and verify the observed result.
/// ALSA writes are not atomic. Never replay a partial plan automatically.
pub fn commit(device: &mut dyn Backend, current: &Mixer, edit: Edit) -> Result<Mixer> {
    let next = current.edited(edit)?;
    let before = current.effective();
    let after = next.effective();
    let delta = diff(&before, &after);
    for change in &delta {
        change.validate(before.profile)?;
    }
    if !device.state()?.same_controls(&before) {
        return Err("Device changed externally. Reload before editing.".into());
    }
    for change in &delta {
        device.set(change)?;
    }
    if !device.state()?.same_controls(&after) {
        return Err("Readback mismatch. Check hardware levels.".into());
    }
    Ok(next)
}
