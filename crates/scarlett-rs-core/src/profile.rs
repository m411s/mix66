//! Runtime Scarlett layouts, using ALSA destination order. Model counts follow
//! sound/usb/mixer_scarlett2.c in the Linux kernel at the base sample rate.
use std::{ops::Range, sync::LazyLock};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Layout {
    pub id: &'static str,
    pub name: &'static str,
    pub usb: &'static str,
    pub analogue: usize,
    pub outputs: usize,
    pub spdif: usize,
    pub adat: usize,
    pub instruments: usize,
    pub pads: usize,
    pub slots: usize,
    pub buses: usize,
    pub playback: usize,
    pub capture: usize,
    pub shared_headphones: bool,
}

const MODELS: &[Layout] = &[
    Layout {
        id: "6i6-gen2",
        name: "Scarlett 6i6 Gen 2",
        usb: "1235:8203",
        analogue: 4,
        outputs: 4,
        spdif: 2,
        adat: 0,
        instruments: 2,
        pads: 2,
        slots: 18,
        buses: 10,
        playback: 6,
        capture: 6,
        shared_headphones: true,
    },
    Layout {
        id: "8i6-gen3",
        name: "Scarlett 8i6 Gen 3",
        usb: "1235:8213",
        analogue: 6,
        outputs: 4,
        spdif: 2,
        adat: 0,
        instruments: 2,
        pads: 2,
        slots: 8,
        buses: 8,
        playback: 6,
        capture: 10,
        shared_headphones: true,
    },
    Layout {
        id: "18i8-gen2",
        name: "Scarlett 18i8 Gen 2",
        usb: "1235:8204",
        analogue: 8,
        outputs: 6,
        spdif: 2,
        adat: 8,
        instruments: 2,
        pads: 4,
        slots: 18,
        buses: 10,
        playback: 8,
        capture: 18,
        shared_headphones: false,
    },
];
#[derive(Debug, PartialEq, Eq)]
pub struct Profile {
    pub layout: Layout,
    pub sources: Vec<String>,
    pub pairs: Vec<(String, String)>,
}
impl std::ops::Deref for Profile {
    type Target = Layout;
    fn deref(&self) -> &Layout {
        &self.layout
    }
}
pub fn bus_name(i: usize) -> char {
    (b'A' + i as u8) as char
}
impl Profile {
    fn build(l: Layout) -> Self {
        assert!(
            l.outputs >= 2
                && l.outputs.is_multiple_of(2)
                && l.buses > 0
                && l.buses <= 26
                && l.buses.is_multiple_of(2)
        );
        assert!(l.pads <= l.analogue && l.instruments <= l.analogue);
        let mut sources = vec!["Off".into()];
        let mut pairs = vec![];
        for (prefix, count) in [
            ("Analogue", l.analogue),
            ("S/PDIF", l.spdif),
            ("ADAT", l.adat),
            ("PCM", l.playback),
        ] {
            for i in 1..=count {
                let src = format!("{prefix} {i}");
                if i % 2 == 0 {
                    pairs.push((format!("{prefix} {}", i - 1), src.clone()));
                }
                sources.push(src);
            }
        }
        sources.extend((0..l.buses).map(|j| format!("Mix {}", bus_name(j))));
        Self {
            layout: l,
            sources,
            pairs,
        }
    }
    pub fn mix_range(&self) -> Range<usize> {
        let first = self.outputs + self.spdif;
        first..first + self.slots
    }
    pub fn meters(&self) -> usize {
        self.mix_range().end + self.capture
    }
    pub fn allowed(&self, dest: usize, src: &str) -> bool {
        dest < self.meters()
            && self.sources.iter().any(|s| s == src)
            && !(self.mix_range().contains(&dest) && src.starts_with("Mix "))
    }
    pub fn destination(&self, i: usize) -> (&'static str, usize) {
        let mix = self.mix_range();
        if i < self.outputs {
            ("Analogue out", i + 1)
        } else if i < mix.start {
            ("S/PDIF out", i + 1 - self.outputs)
        } else if i < mix.end {
            ("Mixer input", i + 1 - mix.start)
        } else {
            ("USB capture", i + 1 - mix.end)
        }
    }
    pub fn output_label(&self, i: usize) -> String {
        let side = ["L", "R"][i % 2];
        if !self.shared_headphones && i < 2 {
            return format!("Monitor {side}");
        }
        format!(
            "Headphones {} {side}",
            i / 2 + usize::from(self.shared_headphones)
        )
    }
    // Only verified layouts may touch hardware, regardless of simulator selection.
    pub fn hardware(&self) -> bool {
        self.usb == "1235:8203"
    }
}
pub fn profiles() -> &'static [Profile] {
    static ALL: LazyLock<Vec<Profile>> =
        LazyLock::new(|| MODELS.iter().copied().map(Profile::build).collect());
    &ALL
}
pub fn profile(id: &str) -> Option<&'static Profile> {
    profiles().iter().find(|p| p.id == id)
}
pub fn hardware_profile(usb: &str) -> Option<&'static Profile> {
    profiles().iter().find(|p| p.hardware() && p.usb == usb)
}
pub fn default_profile() -> &'static Profile {
    profile("6i6-gen2").unwrap()
}
