use crate::{Backend, Change, Profile, Result, Snapshot, bus_name, default_profile};
/// Synthetic state only. Never discovers or opens a sound card.
pub struct Simulator {
    state: Snapshot,
    frame: u32,
}
impl Default for Simulator {
    fn default() -> Self {
        Self::new(default_profile())
    }
}
impl Simulator {
    pub fn new(p: &'static Profile) -> Self {
        let mut s = Snapshot::new(p);
        s.sync = "Simulated".into();
        s.gain.fill(-18);
        let range = p.mix_range();
        for (i, route) in s.routes[..range.start].iter_mut().enumerate() {
            *route = format!("Mix {}", bus_name(i % p.buses));
        }
        let physical = p.sources.iter().filter(|name| {
            *name != "Off" && !name.starts_with("PCM ") && !name.starts_with("Mix ")
        });
        for (dest, src) in s.routes[range.end..].iter_mut().zip(physical) {
            dest.clone_from(src);
        }
        for (i, source) in (1..=p.analogue)
            .map(|n| format!("Analogue {n}"))
            .chain((1..=2.min(p.playback)).map(|n| format!("PCM {n}")))
            .take(p.slots)
            .enumerate()
        {
            s.routes[range.start + i] = source;
            for (j, gain) in s.mix[i].iter_mut().enumerate() {
                if i < 2 || j % 2 == i % 2 {
                    *gain = -6.;
                }
            }
        }
        Self { state: s, frame: 0 }
    }
}
impl Backend for Simulator {
    fn enable(&mut self) -> Result<()> {
        Ok(())
    }
    fn state(&mut self) -> Result<Snapshot> {
        Ok(self.state.clone())
    }
    fn set(&mut self, c: &Change) -> Result<()> {
        c.apply(&mut self.state)
    }
    fn meters(&mut self) -> Result<Vec<u16>> {
        self.frame = self.frame.wrapping_add(1);
        let s = &self.state;
        let source = |name: &str| {
            let Some(i) = s.profile.sources.iter().position(|v| v == name) else {
                return 0.;
            };
            if i == 0 {
                return 0.;
            }
            let level = 500. + 460. * (self.frame as f32 * 0.09 + i as f32 * 1.7).sin();
            if i <= s.pad.len() && s.pad[i - 1] {
                level * 0.25
            } else {
                level
            }
        };
        Ok(s.routes
            .iter()
            .map(|name| {
                let value = if let Some(bus) = name
                    .strip_prefix("Mix ")
                    .and_then(|x| (0..s.profile.buses).find(|&b| bus_name(b).to_string() == x))
                {
                    s.mix
                        .iter()
                        .enumerate()
                        .map(|(slot, gains)| {
                            let gain = gains[bus];
                            if gain <= -80. {
                                0.
                            } else {
                                source(&s.routes[s.slot(slot)]) * 10f32.powf(gain / 20.)
                            }
                        })
                        .sum()
                } else {
                    source(name)
                };
                value.clamp(0., 4095.) as u16
            })
            .collect())
    }
}
