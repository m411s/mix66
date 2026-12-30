use crate::{Backend, Change, PAIRS, Result, Snapshot};

/// Synthetic state only. Never discovers or opens a sound card.
pub struct Simulator {
    state: Snapshot,
    frame: u32,
}
impl Default for Simulator {
    fn default() -> Self {
        let mut s = Snapshot {
            sync: "Simulated".into(),
            mode: ["Line".into(), "Line".into()],
            gain: [-18; 4],
            routes: std::array::from_fn(|_| "Off".into()),
            mix: [[-80.; 10]; 18],
            ..Default::default()
        };
        for i in 0..6 {
            s.routes[i] = format!("Mix {}", (b'A' + i as u8) as char);
            let source = PAIRS[[0, 1, 5][i / 2]];
            s.routes[i + 24] = if i % 2 == 0 { source.0 } else { source.1 }.into();
        }
        for (i, source) in [
            "Analogue 1",
            "Analogue 2",
            "Analogue 3",
            "Analogue 4",
            "PCM 1",
            "PCM 2",
        ]
        .iter()
        .enumerate()
        {
            s.routes[i + 6] = source.to_string();
            for j in 0..10 {
                if i < 2 || j % 2 == i % 2 {
                    s.mix[i][j] = -6.;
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
    fn meters(&mut self) -> Result<[u16; 30]> {
        self.frame = self.frame.wrapping_add(1);
        let s = &self.state;
        let source = |name: &str| {
            let Some(i) = crate::SOURCES.iter().position(|&v| v == name) else {
                return 0.;
            };
            if i == 0 {
                return 0.;
            }
            let level = 500. + 460. * (self.frame as f32 * 0.09 + i as f32 * 1.7).sin();
            if i <= 2 && s.pad[i - 1] {
                level * 0.25
            } else {
                level
            }
        };
        Ok(std::array::from_fn(|i| {
            let name = &s.routes[i];
            let value =
                if let Some(bus) = name.strip_prefix("Mix ").and_then(|x| "ABCDEFGHIJ".find(x)) {
                    (0..18)
                        .map(|slot| {
                            let gain = s.mix[slot][bus];
                            if gain <= -80. {
                                0.
                            } else {
                                source(&s.routes[6 + slot]) * 10f32.powf(gain / 20.)
                            }
                        })
                        .sum()
                } else {
                    source(name)
                };
            value.clamp(0., 4095.) as u16
        }))
    }
}
