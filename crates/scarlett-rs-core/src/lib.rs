//! Mixer model and device access for scarlett-rs.
mod profile;
pub use profile::*;
mod mixer;
mod simulator;
pub use mixer::*;
pub use simulator::Simulator;
#[cfg(target_os = "linux")]
mod linux;

#[derive(Debug, Clone, PartialEq)]
pub struct Snapshot {
    pub profile: &'static Profile,
    pub sync: String,
    pub mode: Vec<String>,
    pub pad: Vec<bool>,
    pub routes: Vec<String>,
    pub gain: Vec<i32>,
    pub mute: Vec<bool>,
    pub mix: Vec<Vec<f32>>,
    pub meters: Vec<u16>,
}
impl Default for Snapshot {
    fn default() -> Self {
        Self::new(default_profile())
    }
}
impl Snapshot {
    pub fn new(p: &'static Profile) -> Self {
        Self {
            profile: p,
            sync: String::new(),
            mode: vec!["Line".into(); p.instruments],
            pad: vec![false; p.pads],
            routes: vec!["Off".into(); p.meters()],
            gain: vec![0; p.outputs],
            mute: vec![false; p.outputs],
            mix: vec![vec![-80.; p.buses]; p.slots],
            meters: vec![0; p.meters()],
        }
    }
    pub fn slot(&self, i: usize) -> usize {
        self.profile.mix_range().start + i
    }
}
pub trait Backend {
    /// Local key for matching a saved listening state. Never used by the simulator.
    fn recovery_key(&self) -> Option<String> {
        None
    }
    fn enable(&mut self) -> Result<()> {
        Err("Read only".into())
    }
    fn set(&mut self, _change: &Change) -> Result<()> {
        Err("Read only".into())
    }
    fn state(&mut self) -> Result<Snapshot>;
    fn meters(&mut self) -> Result<Vec<u16>>;
}
impl Snapshot {
    pub fn level(&self, name: &str) -> Option<u16> {
        self.routes
            .iter()
            .position(|s| s == name)
            .map(|i| self.meters[i])
    }
}
#[cfg(target_os = "linux")]
pub fn connect() -> Result<impl Backend> {
    linux::Scarlett::open()
}
#[cfg(not(target_os = "linux"))]
pub fn connect() -> Result<Simulator> {
    Err("Hardware access requires Linux".into())
}
pub fn dbfs(v: u16) -> f32 {
    20. * (f32::from(v) / 4095.).log10()
}
/// Read-only summary, without serial numbers or USB addresses.
pub fn diagnostics(state: &Snapshot) -> String {
    use std::fmt::Write;
    let mut out = format!(
        "{} | Sync: {} | {} meters",
        state.profile.name,
        state.sync,
        state.meters.len()
    );
    for i in 0..state.profile.outputs {
        let _ = write!(
            out,
            "\nOUT {}: {} / {} dB / mute {}",
            i + 1,
            state.routes[i],
            state.gain[i],
            state.mute[i]
        );
    }
    out
}
pub fn probe(sim: Option<&'static Profile>) -> Result<String> {
    let mut device: Box<dyn Backend> = if let Some(p) = sim {
        Box::new(Simulator::new(p))
    } else {
        Box::new(connect()?)
    };
    let mut state = device.state()?;
    state.meters = device.meters()?;
    Ok(diagnostics(&state))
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
