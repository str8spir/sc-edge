//! The controller: its reports over Bluetooth and USB, and (on Windows) the way to it.
//! Other programs keep their own access to it.

use crate::engine::Output;

pub const SONY: u16 = 0x054C;
pub const PADS: [(u16, &str); 2] = [(0x0DF2, "DualSense Edge"), (0x0CE6, "DualSense")];

fn crc(seed: u8, data: &[u8]) -> u32 {
    let mut c = !0u32;
    for &b in std::iter::once(&seed).chain(data) {
        c ^= u32::from(b);
        for _ in 0..8 {
            c = (c >> 1) ^ (0xEDB8_8320 & (c & 1).wrapping_neg());
        }
    }
    !c
}

/// The part that is the same over both ways. `None` hands everything back to the pad.
fn common(out: Option<&Output>, first: bool) -> [u8; 47] {
    let mut c = [0; 47];
    // Motors, and both triggers.
    c[0] = 0x01 | 0x02 | 0x04 | 0x08;
    let o = out.copied().unwrap_or_default();
    // The way newer firmware makes a rumble.
    c[38] = 0x04;
    (c[3], c[2]) = (o.motors[0], o.motors[1]);
    c[10..21].copy_from_slice(&o.r2.bytes());
    c[21..32].copy_from_slice(&o.l2.bytes());
    match o.light {
        Some(rgb) => {
            c[1] |= 0x04;
            c[44..47].copy_from_slice(&rgb);
            if first {
                // Ends the pad's own light show of connecting.
                c[38] |= 0x02;
                c[41] = 0x02;
            }
        }
        // Let go of the lights.
        None if out.is_none() => c[1] |= 0x08,
        None => {}
    }
    if let Some(n) = o.lamps {
        // The five small lights, from the left; 0x20 changes them at once, without a fade.
        c[1] |= 0x10;
        c[43] = 0x20 | ((1u8 << n.min(5)) - 1);
    }
    c
}

/// A whole report. `turn` counts them, as the pad expects over Bluetooth.
pub fn report(out: Option<&Output>, bluetooth: bool, turn: u8, first: bool) -> Vec<u8> {
    let common = common(out, first);
    if !bluetooth {
        let mut r = vec![0; 63];
        r[0] = 0x02;
        r[1..48].copy_from_slice(&common);
        return r;
    }
    let mut r = vec![0; 78];
    r[0] = 0x31;
    r[1] = turn << 4;
    r[2] = 0x10;
    r[3..50].copy_from_slice(&common);
    let sum = crc(0xA2, &r[..74]);
    r[74..].copy_from_slice(&sum.to_le_bytes());
    r
}

/// How far L2 and R2 are pulled, from a report of the pad.
pub fn pulls(r: &[u8], bluetooth: bool) -> Option<[u8; 2]> {
    let at = match (r.first()?, bluetooth) {
        (0x31, true) => 6,
        // The short one, until the pad is asked for more.
        (0x01, true) => 8,
        (0x01, false) => 5,
        _ => return None,
    };
    Some([*r.get(at)?, *r.get(at + 1)?])
}

/// What the pad says of itself now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Input {
    pub pull: [u8; 2],
    pub buttons: crate::buttons::Buttons,
    /// Left x, y, right x, y as the pad gives them: 128 in the middle, y grows downward.
    pub sticks: [u8; 4],
    /// The first finger on the touchpad: its number and where it is, 1920 by 1080.
    pub touch: Option<(u8, u16, u16)>,
    /// How the pad turns and which way it is pulled; only in a full report.
    pub motion: Option<crate::gyro::Motion>,
    /// The pad's own clock, in thirds of a microsecond; only in a full report.
    pub clock: Option<u32>,
}

/// The finger on the touchpad, from a full report.
pub fn touch(r: &[u8], bluetooth: bool) -> Option<(u8, u16, u16)> {
    let at = match (r.first()?, bluetooth) {
        (0x31, true) => 2,
        (0x01, false) => 1,
        _ => return None,
    };
    let p = r.get(at + 32..at + 36)?;
    // The top bit says no finger.
    (p[0] & 0x80 == 0).then(|| (p[0], u16::from(p[1]) | u16::from(p[2] & 0x0F) << 8, u16::from(p[2] >> 4) | u16::from(p[3]) << 4))
}

/// The turning and the pull, from a full report.
pub fn motion(r: &[u8], bluetooth: bool) -> Option<crate::gyro::Motion> {
    let at = match (r.first()?, bluetooth) {
        (0x31, true) => 2,
        (0x01, false) => 1,
        _ => return None,
    };
    let p = r.get(at + 15..at + 27)?;
    let three = |from: usize| std::array::from_fn(|i| i16::from_le_bytes([p[from + 2 * i], p[from + 2 * i + 1]]));
    Some((three(0), three(6)))
}

/// When the pad made the report, by its own clock.
pub fn clock(r: &[u8], bluetooth: bool) -> Option<u32> {
    let at = match (r.first()?, bluetooth) {
        (0x31, true) => 2,
        (0x01, false) => 1,
        _ => return None,
    };
    Some(u32::from_le_bytes(r.get(at + 27..at + 31)?.try_into().ok()?)).filter(|&c| c != 0)
}

/// The sticks from a full report.
pub fn sticks(r: &[u8], bluetooth: bool) -> Option<[u8; 4]> {
    let at = match (r.first()?, bluetooth) {
        (0x31, true) => 2,
        (0x01, false) => 1,
        _ => return None,
    };
    r.get(at..at + 4)?.try_into().ok()
}

impl Default for Input {
    fn default() -> Self {
        Input { pull: [0; 2], buttons: 0, sticks: [128; 4], touch: None, motion: None, clock: None }
    }
}

/// The report that switches the pad's microphone on or off over Bluetooth.
pub fn microphone(turn: u8, on: bool) -> [u8; 142] {
    let mut r = [0; 142];
    r[0] = 0x32;
    r[1] = (turn & 15) << 4;
    r[2] = 0x91;
    r[3] = 0x07;
    r[4] = if on { 0xFF } else { 0xFE };
    r[5..10].fill(64);
    let sum = crc(0xA2, &r[..138]);
    r[138..].copy_from_slice(&sum.to_le_bytes());
    r
}

/// The report that unmutes the microphone and puts its orange light out. A press of the Mute button
/// mutes it inside the pad, so this goes out for as long as a note is taken.
pub fn unmute(turn: u8) -> [u8; 78] {
    let mut r = [0; 78];
    r[0] = 0x31;
    r[1] = turn << 4;
    r[2] = 0x10;
    // Only the light (0x01) and the power saving (0x02, which holds the mute) are spoken of; both zero.
    r[3 + 1] = 0x01 | 0x02;
    // The mic's volume (0x40) and which mic (0x80): full, and the pad's own, in case another program set them.
    r[3] = 0x40 | 0x80;
    r[3 + 6] = 0x40;
    r[3 + 7] = 0x01;
    let sum = crc(0xA2, &r[..74]);
    r[74..].copy_from_slice(&sum.to_le_bytes());
    r
}

/// The sound in a report that carries it instead of the buttons: one Opus frame of 71 bytes.
pub fn sound(r: &[u8]) -> Option<&[u8]> {
    (r.len() >= 78 && r[0] == 0x31 && r[1] & 2 != 0).then(|| &r[3..74])
}

/// A pad, or what stands in for one in the tests.
pub trait Pad {
    fn name(&self) -> String;
    /// Waits a few milliseconds at most. The newest input, if there is one; an error if the pad is gone.
    fn read(&mut self) -> Result<Option<Input>, String>;
    fn write(&mut self, out: Option<&Output>) -> Result<(), String>;
    /// Switches the pad's microphone. Only over Bluetooth; elsewhere it does nothing.
    fn listen(&mut self, _on: bool) {}
    /// Finer haptics (Bluetooth only): call on every turn of the loop with the motors' strengths, or `None`
    /// to go back to plain rumble. While on, `write` leaves rumble out.
    fn fine(&mut self, _motors: Option<[u8; 2]>) {}
    /// A short sound on the pad's speaker, 0 to 1 loud. Only while `fine` is on.
    fn play(&mut self, _sound: crate::speaker::Sound, _volume: f32) {}
    /// A beep on the pad's speaker, one channel at 48 kHz. `false` when it cannot: then it belongs elsewhere.
    fn beep(&mut self, _sound: &[i16], _volume: f32) -> bool {
        false
    }
    /// The same for words.
    fn speak(&mut self, _words: &[i16], _volume: f32) -> bool {
        false
    }
    /// The sound that came since last asked.
    fn heard(&mut self) -> Vec<u8> {
        Vec::new()
    }
}

#[cfg(any(windows, test))]
mod outbox;
#[cfg(windows)]
mod own;

/// How the pad is reached, the first choice of the settings first.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Reach {
    /// Read and written on threads of its own, and no other program can open the pad meanwhile.
    Alone,
    /// The same, but others may open it too.
    Beside,
    /// Through hidapi, on the app's main thread, as before 0.28.
    Before,
}

impl Reach {
    pub fn named(name: &str) -> Self {
        match name {
            "shared" => Reach::Beside,
            "as-before" => Reach::Before,
            _ => Reach::Alone,
        }
    }
}

#[cfg(windows)]
pub mod real {
    use super::*;
    use super::own::{No, Own};
    use hidapi::{BusType, HidApi, HidDevice};

    /// Every such pad Windows has at the moment, by the name of its device, for hiding it. Asks Windows' own
    /// list, opens nothing, and takes no longer than a glance.
    pub fn present() -> Vec<String> {
        use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{CM_Get_Device_Interface_ListW, CM_Get_Device_Interface_List_SizeW, CM_GET_DEVICE_INTERFACE_LIST_PRESENT, CR_SUCCESS};
        // Everything that speaks HID.
        let class = windows_sys::core::GUID { data1: 0x4D1E_55B2, data2: 0xF16F, data3: 0x11CF, data4: [0x88, 0xCB, 0x00, 0x11, 0x11, 0x00, 0x00, 0x30] };
        let mut need = 0;
        // SAFETY: the buffer is as long as told; the list may grow in between, and then it is asked for next time.
        let raw = unsafe {
            if CM_Get_Device_Interface_List_SizeW(&mut need, &class, std::ptr::null(), CM_GET_DEVICE_INTERFACE_LIST_PRESENT) != CR_SUCCESS {
                return Vec::new();
            }
            let mut raw = vec![0u16; need as usize + 256];
            if CM_Get_Device_Interface_ListW(&class, std::ptr::null(), raw.as_mut_ptr(), raw.len() as u32, CM_GET_DEVICE_INTERFACE_LIST_PRESENT) != CR_SUCCESS {
                return Vec::new();
            }
            raw
        };
        raw.split(|&c| c == 0).filter(|s| !s.is_empty()).map(String::from_utf16_lossy).filter(|p| ours(p)).filter_map(|p| instance_of(&p)).map(|i| i.to_ascii_uppercase()).collect()
    }

    /// The way to an opened pad.
    enum Line {
        Hidapi(HidDevice),
        Own(Own),
    }

    impl Line {
        /// The next report, waited for so many milliseconds at most; 0 long if there is none yet.
        fn read_timeout(&self, b: &mut [u8], wait: i32) -> Result<usize, String> {
            match self {
                Line::Hidapi(d) => d.read_timeout(b, wait).map_err(|e| e.to_string()),
                Line::Own(o) => Ok(o.read(std::time::Duration::from_millis(wait as u64))?.map_or(0, |r| {
                    let n = r.len().min(b.len());
                    b[..n].copy_from_slice(&r[..n]);
                    n
                })),
            }
        }

        fn write(&self, r: &[u8]) -> Result<(), String> {
            match self {
                Line::Hidapi(d) => d.write(r).map(drop).map_err(|e| e.to_string()),
                Line::Own(o) => {
                    o.write(r);
                    Ok(())
                }
            }
        }
    }

    /// The app's own way to a pad, once it has shown that reports come through it.
    fn own(path: &str, reach: Reach) -> Result<Own, String> {
        let words = |no| match no {
            No::Taken => "another program has it open".to_owned(),
            No::Other(e) => e,
        };
        let line = match Own::open(path, reach == Reach::Alone) {
            Err(No::Taken) => Own::open(path, false).map_err(words)?,
            other => other.map_err(words)?,
        };
        match line.read(std::time::Duration::from_millis(800))? {
            Some(_) => Ok(line),
            None => Err("nothing came through it".to_owned()),
        }
    }

    pub struct Finder(HidApi);

    impl Finder {
        pub fn new() -> Result<Self, String> {
            HidApi::new().map(Finder).map_err(|e| e.to_string())
        }

        /// Whether this program is shown such a pad at all.
        pub fn sees(&self) -> bool {
            self.0.device_list().any(|d| d.vendor_id() == SONY && PADS.iter().any(|p| p.0 == d.product_id()))
        }

        /// The first pad found, an Edge before others.
        pub fn find(&mut self, reach: Reach, say: impl Fn(&str)) -> Option<Hid> {
            self.0.refresh_devices().ok()?;
            PADS.iter().find_map(|&(pid, name)| {
                self.0.device_list().filter(|d| d.vendor_id() == SONY && d.product_id() == pid && d.usage_page() == 1 && d.usage() == 5).find_map(|d| {
                    let own = (reach != Reach::Before).then(|| d.path().to_str().map_err(|e| e.to_string()).and_then(|path| own(path, reach)));
                    let line = match own {
                        Some(Ok(own)) => Line::Own(own),
                        other => {
                            if let Some(Err(e)) = other {
                                say(&format!("The controller could not be read the new way ({e}); it is read as before."));
                            }
                            Line::Hidapi(d.open_device(&self.0).ok()?)
                        }
                    };
                    let bluetooth = matches!(d.bus_type(), BusType::Bluetooth);
                    if let (true, Line::Hidapi(device)) = (bluetooth, &line) {
                        // Asking for this makes the pad send its full reports.
                        let mut b = [0; 64];
                        b[0] = 0x05;
                        let _ = device.get_feature_report(&mut b);
                    }
                    Some(Hid { device: line, name, bluetooth, turn: 0, first: true, mic: None, mic_turn: 0, sound: Vec::new(), fine: None, synth: Default::default(), mixer: Default::default(), encoder: None, half: None, count: 0, volume: 0.0, queue: Queue::default() })
                })
            })
        }
    }

    pub struct Hid {
        device: Line,
        name: &'static str,
        bluetooth: bool,
        turn: u8,
        first: bool,
        /// When the microphone was last told to stay on; `None` while it is off.
        mic: Option<std::time::Instant>,
        mic_turn: u8,
        sound: Vec<u8>,
        /// When the next haptics report is due; `None` while off.
        fine: Option<std::time::Instant>,
        synth: crate::fine::Synth,
        mixer: crate::speaker::Mixer,
        encoder: Option<crate::speaker::Encoder>,
        /// The first half of a speaker report, waiting for the second.
        half: Option<([u8; 64], [u8; crate::speaker::FRAME])>,
        count: u8,
        /// The speaker's volume, told to the pad with each usual report while above zero.
        volume: f32,
        queue: Queue,
    }

    impl Hid {
        fn tell_mic(&mut self, on: bool) {
            if on {
                let _ = self.device.write(&unmute(self.turn));
                self.turn = (self.turn + 1) & 15;
            }
            let _ = self.device.write(&microphone(self.mic_turn, on));
            self.mic_turn = (self.mic_turn + 1) & 15;
        }
    }

    impl Drop for Hid {
        fn drop(&mut self) {
            if self.mic.is_some() {
                self.tell_mic(false);
            }
        }
    }

    impl Pad for Hid {
        fn name(&self) -> String {
            let way = match &self.device {
                Line::Own(o) if o.alone => ", for this app alone",
                Line::Own(_) => ", shared with other programs",
                Line::Hidapi(_) => ", read as before 0.28",
            };
            format!("{} over {}{way}", self.name, if self.bluetooth { "Bluetooth" } else { "USB" })
        }

        fn read(&mut self) -> Result<Option<Input>, String> {
            // It goes quiet unless reminded.
            if self.mic.is_some_and(|t| t.elapsed().as_millis() >= 500) {
                self.tell_mic(true);
                self.mic = Some(std::time::Instant::now());
            }
            let mut b = [0; 1024];
            let left = self.queue.begin();
            // The first may be waited for; what else is there by now is newer.
            for wait in std::iter::once(if left { 0 } else { 4 }).chain(std::iter::repeat_n(0, 31)) {
                match self.device.read_timeout(&mut b, wait)? {
                    0 => break,
                    n => {
                        if let Some(frame) = sound(&b[..n]).filter(|_| self.bluetooth) {
                            if self.mic.is_some() {
                                self.sound.extend_from_slice(frame);
                            }
                        } else if let Some(pull) = pulls(&b[..n], self.bluetooth) {
                            let buttons = crate::buttons::read(&b[..n], self.bluetooth).unwrap_or_default();
                            let sticks = sticks(&b[..n], self.bluetooth).unwrap_or([128; 4]);
                            let new = Input { pull, buttons, sticks, touch: touch(&b[..n], self.bluetooth), motion: motion(&b[..n], self.bluetooth), clock: clock(&b[..n], self.bluetooth) };
                            if !self.queue.add(new) {
                                break;
                            }
                        }
                    }
                }
            }
            Ok(self.queue.end())
        }

        fn listen(&mut self, on: bool) {
            if self.bluetooth && on != self.mic.is_some() {
                self.tell_mic(on);
                self.mic = on.then(std::time::Instant::now);
            }
        }

        fn fine(&mut self, motors: Option<[u8; 2]>) {
            let Some(motors) = motors.filter(|_| self.bluetooth) else {
                self.fine = None;
                // A new stream counts from zero.
                (self.half, self.volume, self.count) = (None, 0.0, 0);
                return;
            };
            let now = std::time::Instant::now();
            let mut due = self.fine.unwrap_or(now);
            let period = std::time::Duration::from_secs_f64(crate::fine::PERIOD);
            // After a stall it does not catch up.
            if now > due + period * 4 {
                due = now;
            }
            // Up to two at a time: the loop may come round later than one report lasts.
            for _ in 0..2 {
                if now + period / 2 < due {
                    break;
                }
                due += period;
                // Silence is sent too. The pad needs a while to take up a stream, and a kick is over by then:
                // stopped between the feels, as this once did, it plays none of them.
                let block = self.synth.block(motors);
                let mic = self.mic.is_some();
                if !self.mixer.silent() || self.half.is_some() {
                    if self.encoder.is_none() {
                        self.encoder = crate::speaker::Encoder::new();
                    }
                    if let Some(e) = &mut self.encoder {
                        let frame = e.encode(&self.mixer.frame());
                        match self.half.take() {
                            None => self.half = Some((block, frame)),
                            Some((h, f)) => {
                                let _ = self.device.write(&crate::speaker::report(&[h, block], &[f, frame], self.count, mic));
                                self.count = self.count.wrapping_add(1);
                            }
                        }
                        continue;
                    }
                }
                let _ = self.device.write(&crate::fine::report(&block, self.count, mic));
                self.count = self.count.wrapping_add(1);
            }
            self.fine = Some(due);
        }

        fn play(&mut self, sound: crate::speaker::Sound, volume: f32) {
            if self.fine.is_some() {
                self.volume = volume;
                self.mixer.play(sound, 1.0);
            }
        }

        fn speak(&mut self, words: &[i16], volume: f32) -> bool {
            if self.fine.is_some() {
                self.volume = volume;
                self.mixer.speak(words.to_vec());
            }
            self.fine.is_some()
        }

        fn beep(&mut self, sound: &[i16], volume: f32) -> bool {
            if self.fine.is_some() {
                self.volume = volume;
                self.mixer.beep(sound.to_vec());
            }
            self.fine.is_some()
        }

        fn heard(&mut self) -> Vec<u8> {
            std::mem::take(&mut self.sound)
        }

        fn write(&mut self, out: Option<&Output>) -> Result<(), String> {
            let mut r = report(out, self.bluetooth, self.turn, self.first);
            if self.fine.is_some() && out.is_some() {
                crate::fine::without_rumble(&mut r);
                if self.volume > 0.0 {
                    crate::speaker::route(&mut r, self.volume);
                }
            }
            self.turn = (self.turn + 1) & 15;
            self.device.write(&r)?;
            self.first &= out.is_none_or(|o| o.light.is_none());
            Ok(())
        }
    }
}

/// Whether a device's path is that of a pad this app knows, over cable or wireless.
pub fn ours(path: &str) -> bool {
    let path = path.to_ascii_lowercase();
    let word = |v: u16| path.contains(&format!("{v:04x}"));
    word(SONY) && PADS.iter().any(|p| word(p.0))
}

/// The pads seen before, one a line, so that the same Edge is hidden before it comes back another way.
pub fn known(text: &str) -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    for line in text.lines().map(str::trim).filter(|l| l.to_ascii_uppercase().starts_with("HID\\") && l.len() < 300 && ours(l)) {
        if !all.iter().any(|a| a.eq_ignore_ascii_case(line)) {
            all.push(line.to_owned());
        }
    }
    all.truncate(12);
    all
}

/// Lets no press slip by: of several reports that came at once the newest counts, but never so that a button
/// went down and up again unseen.
#[derive(Default)]
pub struct Queue {
    told: crate::buttons::Buttons,
    newest: Option<Input>,
    next: Option<Input>,
}

impl Queue {
    /// A new turn. True if something was left over from the last one, so that there is no need to wait.
    pub fn begin(&mut self) -> bool {
        self.newest = self.next.take();
        self.newest.is_some()
    }

    /// False once the rest has to wait for the next turn.
    pub fn add(&mut self, new: Input) -> bool {
        if self.newest.as_ref().is_some_and(|n| n.buttons != self.told && n.buttons != new.buttons) {
            self.next = Some(new);
            return false;
        }
        self.newest = Some(new);
        true
    }

    pub fn end(&mut self) -> Option<Input> {
        let newest = self.newest.take()?;
        self.told = newest.buttons;
        Some(newest)
    }
}

/// From a device's path, "\\?\HID#...#...#{class}", the name of the device itself.
pub fn instance_of(path: &str) -> Option<String> {
    let rest = path.strip_prefix(r"\\?\")?;
    let end = rest.rfind("#{")?;
    Some(rest[..end].replace('#', "\\"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::feel::Effect;

    #[test]
    fn a_short_tap_in_a_stall_is_still_seen() {
        let with = |buttons, pull| Input { buttons, pull: [pull, 0], ..Input::default() };
        // What came at once, and what each turn makes of it.
        let turns = |all: &[Input]| {
            let (mut q, mut told, mut from) = (Queue::default(), Vec::new(), 0);
            loop {
                let left = q.begin();
                while from < all.len() {
                    from += 1;
                    if !q.add(all[from - 1].clone()) {
                        break;
                    }
                }
                match q.end() {
                    Some(i) => told.push((i.buttons, i.pull[0])),
                    None if !left => return told,
                    None => unreachable!(),
                }
            }
        };
        assert_eq!(turns(&[with(0, 1), with(0, 2), with(0, 3)]), [(0, 3)], "nothing pressed: only the newest counts");
        assert_eq!(turns(&[with(0, 0), with(1, 0), with(1, 5), with(0, 9)]), [(1, 5), (0, 9)]);
        assert_eq!(turns(&[with(1, 0), with(0, 0), with(1, 0), with(0, 0)]), [(1, 0), (0, 0), (1, 0), (0, 0)], "a double press too");
        assert_eq!(turns(&[with(1, 0), with(3, 0), with(3, 4)]), [(1, 0), (3, 4)]);
    }

    #[test]
    fn the_same_edge_is_known_both_ways() {
        let cable = r"HID\VID_054C&PID_0DF2&MI_03\7&1a2b3c&0&0000";
        let air = r"HID\{00001124-0000-1000-8000-00805F9B34FB}_VID&0002054C_PID&0DF2\8&1f&0&0000";
        assert!(ours(cable) && ours(air) && ours(&format!(r"\\?\{}#{{4d1e55b2}}", cable.replace('\\', "#"))));
        assert!(!ours(r"HID\VID_045E&PID_028E&IG_00\7&1"), "the virtual pad is nobody's to hide");
        let text = format!("{cable}\r\n{}\n{air}\nHID\\VID_045E&PID_028E\\1\nnonsense\n", cable.to_lowercase());
        assert_eq!(known(&text), [cable, air]);
        assert!(known("").is_empty());
    }

    #[test]
    fn the_checksum_is_the_usual_crc32() {
        // The standard check value of "123456789".
        assert_eq!(crc(b'1', b"23456789"), 0xCBF4_3926);
    }

    #[test]
    fn a_bluetooth_report() {
        let out = Output { r2: Effect::Break { from: 2, to: 5, force: 5 }, l2: Effect::Off, motors: [200, 90], light: Some([1, 2, 3]), lamps: Some(3) };
        let r = report(Some(&out), true, 15, false);
        assert_eq!((r.len(), r[0], r[1], r[2]), (78, 0x31, 0xF0, 0x10));
        assert_eq!((r[3 + 2], r[3 + 3]), (90, 200), "light motor, then heavy");
        assert_eq!(&r[13..17], &[0x25, 0b10_0100, 0, 4]);
        assert_eq!(r[24], 0x05);
        assert_eq!(&r[47..50], &[1, 2, 3]);
        assert_eq!((r[4], r[46]), (0x14, 0b10_0111), "light bar and small lights, three of them");
        assert_eq!(r[74..], crc(0xA2, &r[..74]).to_le_bytes());
    }

    #[test]
    fn unmuting_touches_only_the_mute() {
        let r = unmute(2);
        assert_eq!((r[0], r[1], r[2], r[3], r[4]), (0x31, 0x20, 0x10, 0xC0, 0x03));
        assert_eq!((r[9], r[10]), (0x40, 0x01), "full volume, the pad's own mic");
        assert!(r.iter().enumerate().take(74).skip(5).all(|(i, &b)| b == 0 || i == 9 || i == 10));
        assert_eq!(r[74..], crc(0xA2, &r[..74]).to_le_bytes());
    }

    #[test]
    fn a_usb_report_and_letting_go() {
        let r = report(None, false, 0, false);
        assert_eq!((r.len(), r[0]), (63, 2));
        assert_eq!((r[1 + 10], r[1 + 21], r[3], r[4]), (0x05, 0x05, 0, 0));
        assert_eq!(r[2], 0x08, "lights let go");
    }

    #[test]
    fn effects_as_the_pad_takes_them() {
        assert_eq!(Effect::Resist { from: 8, force: 8 }.bytes()[..7], [0x21, 0, 3, 0, 0, 0, 0x3F]);
        assert_eq!(Effect::Shake { from: 9, force: 1, hz: 40 }.bytes(), [0x26, 0, 2, 0, 0, 0, 0, 0, 0, 40, 0]);
    }

    #[test]
    fn a_device_path_names_its_device() {
        let path = r"\\?\HID#{00001124-0000-1000-8000-00805f9b34fb}_VID&0002054c_PID&0df2#8&1a2b&0&0000#{4d1e55b2-f16f-11cf-88cb-001111000030}";
        assert_eq!(instance_of(path).unwrap(), r"HID\{00001124-0000-1000-8000-00805f9b34fb}_VID&0002054c_PID&0df2\8&1a2b&0&0000");
    }

    #[test]
    fn reads_the_finger() {
        let mut r = [0u8; 78];
        r[0] = 0x31;
        r[34..38].copy_from_slice(&[0x05, 0x34, 0x72, 0x25]);
        assert_eq!(touch(&r, true), Some((5, 0x234, 0x257)));
        r[34] = 0x85;
        assert_eq!(touch(&r, true), None);
        // The turning and the pull stand before it: x, y, z each, low byte first.
        r[17..29].copy_from_slice(&[1, 0, 0xFE, 0xFF, 3, 0, 0, 1, 0, 0x20, 0xFF, 0xFF]);
        assert_eq!(motion(&r, true), Some(([1, -2, 3], [256, 8192, -1])));
        assert_eq!(motion(&r[..20], true), None);
        r[0] = 0x01;
        assert_eq!(motion(&r, true), None, "the short report has none");
    }

    #[test]
    fn reads_pulls() {
        let mut r = [0u8; 78];
        (r[0], r[6], r[7]) = (0x31, 10, 250);
        assert_eq!(pulls(&r, true), Some([10, 250]));
        (r[0], r[8], r[9]) = (0x01, 3, 4);
        assert_eq!(pulls(&r, true), Some([3, 4]));
        assert_eq!(pulls(&[0x01, 0, 0, 0, 0, 7, 8], false), Some([7, 8]));
        assert_eq!(pulls(&[0x31, 0], true), None);
    }
}
