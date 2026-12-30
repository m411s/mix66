//! ALSA controls only. Start read-only and never open PCM streams.
use crate::{Backend, Change, Snapshot};
use std::{
    ffi::{CStr, CString, c_char, c_int, c_long, c_uint, c_void},
    fs, ptr,
};

type Ptr = *mut c_void;
#[link(name = "libasound.so.2", kind = "dylib", modifiers = "+verbatim")]
unsafe extern "C" {
    fn snd_ctl_open(h: *mut Ptr, name: *const c_char, mode: c_int) -> c_int;
    fn snd_ctl_elem_write(h: Ptr, v: Ptr) -> c_int;
    fn snd_ctl_elem_value_set_integer(v: Ptr, i: c_uint, n: c_long);
    fn snd_ctl_elem_value_set_boolean(v: Ptr, i: c_uint, n: c_long);
    fn snd_ctl_elem_value_set_enumerated(v: Ptr, i: c_uint, n: c_uint);
    fn snd_ctl_elem_info_get_items(v: Ptr) -> c_uint;
    fn snd_ctl_elem_info_get_min(v: Ptr) -> c_long;
    fn snd_ctl_elem_info_is_writable(v: Ptr) -> c_int;
    fn snd_ctl_close(h: Ptr) -> c_int;
    fn snd_ctl_elem_value_malloc(v: *mut Ptr) -> c_int;
    fn snd_ctl_elem_value_free(v: Ptr);
    fn snd_ctl_elem_value_clear(v: Ptr);
    fn snd_ctl_elem_value_set_interface(v: Ptr, i: c_int);
    fn snd_ctl_elem_value_set_name(v: Ptr, n: *const c_char);
    fn snd_ctl_elem_read(h: Ptr, v: Ptr) -> c_int;
    fn snd_ctl_elem_value_get_integer(v: Ptr, i: c_uint) -> c_long;
    fn snd_ctl_elem_value_get_boolean(v: Ptr, i: c_uint) -> c_int;
    fn snd_ctl_elem_value_get_enumerated(v: Ptr, i: c_uint) -> c_uint;
    fn snd_ctl_elem_info_malloc(v: *mut Ptr) -> c_int;
    fn snd_ctl_elem_info_free(v: Ptr);
    fn snd_ctl_elem_info_clear(v: Ptr);
    fn snd_ctl_elem_info_set_interface(v: Ptr, i: c_int);
    fn snd_ctl_elem_info_set_name(v: Ptr, n: *const c_char);
    fn snd_ctl_elem_info_set_item(v: Ptr, i: c_uint);
    fn snd_ctl_elem_info(h: Ptr, v: Ptr) -> c_int;
    fn snd_ctl_elem_info_get_item_name(v: Ptr) -> *const c_char;
    fn snd_ctl_elem_info_get_count(v: Ptr) -> c_uint;
    fn snd_ctl_elem_info_get_max(v: Ptr) -> c_long;
    fn snd_ctl_elem_info_get_type(v: Ptr) -> c_int;
}
const MIXER: i32 = 2;
const PCM: i32 = 3;
const READ_ONLY: i32 = 4;
type Result<T> = std::result::Result<T, String>;
fn check(code: i32) -> Result<()> {
    if code < 0 {
        Err(std::io::Error::from_raw_os_error(-code).to_string())
    } else {
        Ok(())
    }
}
fn detect() -> Result<u32> {
    let mut found = None;
    for path in fs::read_dir("/proc/asound")
        .map_err(|e| e.to_string())?
        .flatten()
    {
        let name = path.file_name();
        let Some(id) = name
            .to_str()
            .and_then(|s| s.strip_prefix("card"))
            .and_then(|s| s.parse::<u32>().ok())
        else {
            continue;
        };
        if fs::read_to_string(path.path().join("usbid"))
            .unwrap_or_default()
            .trim()
            == "1235:8203"
            && found.replace(id).is_some()
        {
            return Err("Connect only one Scarlett 6i6 Gen 2".into());
        }
    }
    found.ok_or_else(|| "Waiting for Scarlett 6i6 Gen 2".into())
}

// All three allocations belong to one worker. They never cross thread boundaries.
pub struct Scarlett {
    writable: bool,
    identity: (u32, String),
    h: Ptr,
    v: Ptr,
    info: Ptr,
}
impl Drop for Scarlett {
    fn drop(&mut self) {
        // SAFETY: Each non-null pointer comes from its corresponding ALSA constructor.
        unsafe {
            if !self.info.is_null() {
                snd_ctl_elem_info_free(self.info)
            }
            if !self.v.is_null() {
                snd_ctl_elem_value_free(self.v)
            }
            if !self.h.is_null() {
                snd_ctl_close(self.h);
            }
        }
    }
}
fn identity() -> Result<(u32, String)> {
    let n = detect()?;
    let bus =
        fs::read_to_string(format!("/proc/asound/card{n}/usbbus")).map_err(|e| e.to_string())?;
    Ok((n, bus))
}
impl Scarlett {
    pub fn open() -> Result<Self> {
        Self::open_card(identity()?, false)
    }
    fn open_card(id: (u32, String), writable: bool) -> Result<Self> {
        let name = CString::new(format!("hw:{}", id.0)).unwrap();
        let mut card = Self {
            writable,
            identity: id,
            h: ptr::null_mut(),
            v: ptr::null_mut(),
            info: ptr::null_mut(),
        };
        // SAFETY: ALSA receives valid output pointers and a terminated device name.
        unsafe {
            check(snd_ctl_open(
                &mut card.h,
                name.as_ptr(),
                if writable { 0 } else { READ_ONLY },
            ))?;
            check(snd_ctl_elem_value_malloc(&mut card.v))?;
            check(snd_ctl_elem_info_malloc(&mut card.info))?;
            card.info(PCM, c"Level Meter", 0)?;
            if snd_ctl_elem_info_get_type(card.info) != 2
                || snd_ctl_elem_info_get_count(card.info) != 30
                || snd_ctl_elem_info_get_max(card.info) != 4095
            {
                return Err("Unsupported meter layout".into());
            }
        }
        if card.identity != identity()? {
            return Err("Device changed".into());
        }
        Ok(card)
    }
    fn info(&mut self, iface: i32, n: &CStr, item: u32) -> Result<()> {
        // SAFETY: The owned info record is cleared before each query. ALSA copies the name.
        unsafe {
            snd_ctl_elem_info_clear(self.info);
            snd_ctl_elem_info_set_interface(self.info, iface);
            snd_ctl_elem_info_set_name(self.info, n.as_ptr());
            snd_ctl_elem_info_set_item(self.info, item);
            check(snd_ctl_elem_info(self.h, self.info))
        }
    }
    fn fetch(&mut self, iface: i32, n: &CStr) -> Result<()> {
        // SAFETY: The handle and value remain valid throughout the synchronous read.
        unsafe {
            snd_ctl_elem_value_clear(self.v);
            snd_ctl_elem_value_set_interface(self.v, iface);
            snd_ctl_elem_value_set_name(self.v, n.as_ptr());
            check(snd_ctl_elem_read(self.h, self.v))
                .map_err(|e| format!("{}: {e}", n.to_string_lossy()))
        }
    }
    fn choice(&mut self, key: &str) -> Result<String> {
        let name = CString::new(key).unwrap();
        self.fetch(MIXER, &name)?;
        // SAFETY: Only scalar enumeration controls are queried. Copy the borrowed name
        // before the next call reuses the info record.
        unsafe {
            let index = snd_ctl_elem_value_get_enumerated(self.v, 0);
            self.info(MIXER, &name, index)?;
            let p = snd_ctl_elem_info_get_item_name(self.info);
            if p.is_null() {
                return Err("Missing enum item".into());
            }
            Ok(CStr::from_ptr(p).to_string_lossy().into_owned())
        }
    }
    fn switch(&mut self, key: &str) -> Result<bool> {
        self.fetch(MIXER, &CString::new(key).unwrap())?;
        // SAFETY: A successful switch read supplies element zero.
        Ok(unsafe { snd_ctl_elem_value_get_boolean(self.v, 0) != 0 })
    }
    fn gain(&mut self, key: &str) -> Result<i32> {
        self.fetch(MIXER, &CString::new(key).unwrap())?;
        // SAFETY: A successful gain read supplies element zero.
        Ok(unsafe { snd_ctl_elem_value_get_integer(self.v, 0) } as i32)
    }
}
impl Scarlett {
    // Fill the local ALSA value buffer without submitting it to the hardware.
    fn prepare(&mut self, change: &Change) -> Result<()> {
        change.validate()?;
        let (name, value) = control(change);
        let name = CString::new(name).unwrap();
        self.info(MIXER, &name, 0)?;
        self.fetch(MIXER, &name)?;
        // SAFETY: Use only a validated scalar, matching the kernel type and range.
        // Both records are owned by this instance and element zero is present.
        unsafe {
            if snd_ctl_elem_info_get_count(self.info) != 1
                || snd_ctl_elem_info_is_writable(self.info) == 0
            {
                return Err("Control is not writable".into());
            }
            match (value, snd_ctl_elem_info_get_type(self.info)) {
                (Value::Flag(b), 1) => snd_ctl_elem_value_set_boolean(self.v, 0, b.into()),
                (Value::Number(n), 2)
                    if (snd_ctl_elem_info_get_min(self.info)
                        ..=snd_ctl_elem_info_get_max(self.info))
                        .contains(&n) =>
                {
                    snd_ctl_elem_value_set_integer(self.v, 0, n)
                }
                (Value::Choice(want), 3) => {
                    let mut index = None;
                    for item in 0..snd_ctl_elem_info_get_items(self.info) {
                        self.info(MIXER, &name, item)?;
                        let p = snd_ctl_elem_info_get_item_name(self.info);
                        if !p.is_null() && CStr::from_ptr(p).to_bytes() == want.as_bytes() {
                            index = Some(item);
                            break;
                        }
                    }
                    snd_ctl_elem_value_set_enumerated(
                        self.v,
                        0,
                        index.ok_or("Unsupported source")?,
                    );
                }
                _ => return Err("Unexpected ALSA control layout".into()),
            }
        }
        Ok(())
    }
}
impl Backend for Scarlett {
    fn enable(&mut self) -> Result<()> {
        if self.identity != identity()? {
            return Err("Device changed".into());
        }
        *self = Self::open_card(self.identity.clone(), true)?;
        Ok(())
    }
    fn set(&mut self, change: &Change) -> Result<()> {
        if !self.writable || self.identity != identity()? {
            return Err("Device not armed".into());
        }
        self.prepare(change)?;
        // SAFETY: prepare populated the scalar on this same verified device.
        unsafe { check(snd_ctl_elem_write(self.h, self.v)).map_err(|e| format!("{change:?}: {e}")) }
    }
    fn state(&mut self) -> Result<Snapshot> {
        let mut s = Snapshot {
            sync: self.choice("Sync Status")?,
            ..Default::default()
        };
        for i in 1..=2 {
            s.mode[i - 1] = self.choice(&format!("Line In {i} Level Capture Enum"))?;
            s.pad[i - 1] = self.switch(&format!("Line In {i} Pad Capture Switch"))?;
        }
        for i in 1..=4 {
            s.routes[i - 1] = self.choice(&format!("Analogue Output {i:02} Playback Enum"))?;
            let side = if i % 2 == 1 { "L" } else { "R" };
            s.gain[i - 1] = self.gain(&format!(
                "Line {i:02} (Headphones {} {side}) Playback Volume",
                i.div_ceil(2)
            ))? - 127;
            s.mute[i - 1] = self.switch(&format!("Line {i:02} Mute Playback Switch"))?;
        }
        for i in 1..=2 {
            s.routes[3 + i] = self.choice(&format!("S/PDIF Output {i} Playback Enum"))?;
        }
        for i in 1..=18 {
            s.routes[5 + i] = self.choice(&format!("Mixer Input {i:02} Capture Enum"))?;
            {
                for (j, bus) in "ABCDEFGHIJ".chars().enumerate() {
                    s.mix[i - 1][j] = (self
                        .gain(&format!("Mix {bus} Input {i:02} Playback Volume"))?
                        - 160) as f32
                        / 2.;
                }
            }
        }
        for i in 1..=6 {
            s.routes[23 + i] = self.choice(&format!("PCM {i:02} Capture Enum"))?;
        }
        Ok(s)
    }
    fn meters(&mut self) -> Result<[u16; 30]> {
        self.fetch(PCM, c"Level Meter")?;
        // SAFETY: The kernel's integer count and maximum were checked on open.
        Ok(std::array::from_fn(|i| unsafe {
            snd_ctl_elem_value_get_integer(self.v, i as u32) as u16
        }))
    }
}
#[derive(Debug, PartialEq)]
enum Value<'a> {
    Flag(bool),
    Number(c_long),
    Choice(&'a str),
}
fn control(c: &Change) -> (String, Value<'_>) {
    use Value::*;
    match *c {
        Change::Gain(i, g) => (
            format!(
                "Line {:02} (Headphones {} {}) Playback Volume",
                i + 1,
                i / 2 + 1,
                ["L", "R"][i % 2]
            ),
            Number((g + 127).into()),
        ),
        Change::Mute(i, b) => (format!("Line {:02} Mute Playback Switch", i + 1), Flag(b)),
        Change::Pad(i, b) => (format!("Line In {} Pad Capture Switch", i + 1), Flag(b)),
        Change::Instrument(i, b) => (
            format!("Line In {} Level Capture Enum", i + 1),
            Choice(if b { "Inst" } else { "Line" }),
        ),
        Change::Send(i, j, v) => (
            format!(
                "Mix {} Input {:02} Playback Volume",
                (b'A' + j as u8) as char,
                i + 1
            ),
            Number((v * 2. + 160.) as c_long),
        ),
        Change::Route(i, ref src) => (
            match i {
                0..=3 => format!("Analogue Output {:02} Playback Enum", i + 1),
                4..=5 => format!("S/PDIF Output {} Playback Enum", i - 3),
                6..=23 => format!("Mixer Input {:02} Capture Enum", i - 5),
                _ => format!("PCM {:02} Capture Enum", i - 23),
            },
            Choice(src),
        ),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_and_steps() {
        assert_eq!(
            control(&Change::Send(17, 9, -0.5)),
            ("Mix J Input 18 Playback Volume".into(), Value::Number(159))
        );
        assert_eq!(
            control(&Change::Gain(3, -1)),
            (
                "Line 04 (Headphones 2 R) Playback Volume".into(),
                Value::Number(126)
            )
        );
        for (i, key) in [
            (3, "Analogue Output 04 Playback Enum"),
            (4, "S/PDIF Output 1 Playback Enum"),
            (23, "Mixer Input 18 Capture Enum"),
            (24, "PCM 01 Capture Enum"),
        ] {
            assert_eq!(control(&Change::Route(i, "Off".into())).0, key);
        }
    }
}

#[cfg(test)]
mod hardware {
    use super::*;
    #[test]
    #[ignore = "Requires a Scarlett 6i6 Gen 2 with the Linux ALSA mixer driver"]
    fn validate_read_only_control_layout() {
        let mut device = Scarlett::open().unwrap();
        assert!(!device.writable);
        let before = device.state().unwrap();
        let mut controls = Vec::new();
        for i in 0..4 {
            controls.push(Change::Gain(i, -127));
            controls.push(Change::Gain(i, 0));
            controls.push(Change::Mute(i, true));
        }
        for i in 0..2 {
            controls.push(Change::Pad(i, true));
            controls.push(Change::Instrument(i, true));
            controls.push(Change::Instrument(i, false));
        }
        for i in 0..18 {
            for b in 0..10 {
                controls.push(Change::Send(i, b, -80.));
                controls.push(Change::Send(i, b, 12.));
            }
        }
        for i in 0..30 {
            for src in crate::SOURCES {
                if crate::allowed(i, src) {
                    controls.push(Change::Route(i, src.into()));
                }
            }
        }
        for c in &controls {
            device.prepare(c).unwrap_or_else(|e| panic!("{c:?}: {e}"))
        }
        assert!(before.same_controls(&device.state().unwrap()));
        println!("Verified {} control values without writes", controls.len());
    }
}
