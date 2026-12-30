//! Device snapshots and read-only Linux access for Mix 6i6.
#[cfg(target_os = "linux")]
mod linux;

#[derive(Clone, Default)]
pub struct Snapshot {
    pub sync: String,
    pub mode: [String; 2],
    pub pad: [bool; 2],
    pub routes: [String; 30],
    pub gain: [i32; 4],
    pub mute: [bool; 4],
    pub mix: [[f32; 10]; 18],
    pub meters: [u16; 30],
}
pub trait Backend {
    fn state(&mut self) -> Result<Snapshot, String>;
    fn meters(&mut self) -> Result<[u16; 30], String>;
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
pub fn connect() -> Result<impl Backend, String> {
    linux::Scarlett::open()
}
pub fn dbfs(v: u16) -> f32 {
    20. * (f32::from(v) / 4095.).log10()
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
