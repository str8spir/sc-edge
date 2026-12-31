//! The pad's own speaker over Bluetooth: short sounds made here, sent as Opus in output report 0x39
//! together with two haptics blocks. Report layout and pacing from dualsense-companion (MIT, vingt-2),
//! after dualwave, SAxense and Nielk1's PS5 captures. Never yet heard on a pad.

use crate::dbox::Cue;
use opus_pure::{Application, OpusEncoder, RateControl};

pub const SIZE: usize = 547;
/// Bytes of one 10 ms Opus frame.
pub const FRAME: usize = 200;
/// Samples at 48 kHz that one haptics period covers. The pad plays them as 480.
const IN: usize = 512;
const OUT: usize = 480;
const RATE: f32 = 48_000.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sound {
    Shot,
    ShipShot,
    Missile,
    Hit,
    Explosion,
    Jump,
}

/// Which news of the game makes which sound. Steps and the engine stay silent.
pub fn of(cue: &Cue) -> Option<Sound> {
    match cue {
        Cue::Shot(_) => Some(Sound::Shot),
        Cue::ShipShot(_) => Some(Sound::ShipShot),
        Cue::Missile(_) => Some(Sound::Missile),
        Cue::Hit { .. } => Some(Sound::Hit),
        Cue::Explosion(_) => Some(Sound::Explosion),
        Cue::Jump(_) => Some(Sound::Jump),
        _ => None,
    }
}

/// Length in seconds, pitch at the start and end, and how much of it is noise.
fn shape(s: Sound) -> (f32, f32, f32, f32) {
    match s {
        Sound::Shot => (0.09, 220.0, 90.0, 0.7),
        Sound::ShipShot => (0.14, 900.0, 180.0, 0.25),
        Sound::Missile => (0.45, 500.0, 1400.0, 0.4),
        Sound::Hit => (0.12, 160.0, 60.0, 0.6),
        Sound::Explosion => (0.6, 110.0, 40.0, 0.85),
        Sound::Jump => (0.8, 120.0, 1600.0, 0.15),
    }
}

/// The sounds playing now: what, how loud, how far in (samples).
#[derive(Default)]
pub struct Mixer {
    playing: Vec<(Sound, f32, usize)>,
    phase: Vec<f32>,
    noise: u32,
    /// Words being spoken, and how far they are.
    words: (Vec<i16>, usize),
    beeps: (Vec<i16>, usize),
}

impl Mixer {
    pub fn play(&mut self, sound: Sound, volume: f32) {
        // Auto fire starts its sound anew, and there are never more than a few at once.
        if let Some(i) = self.playing.iter().position(|p| p.0 == sound) {
            self.playing.remove(i);
            self.phase.remove(i);
        }
        if self.playing.len() < 4 && volume > 0.0 {
            self.playing.push((sound, volume.min(1.0), 0));
            self.phase.push(0.0);
        }
    }

    /// Speaks this, one channel at 48 kHz, in place of what was being said.
    pub fn speak(&mut self, words: Vec<i16>) {
        self.words = (words, 0);
    }

    /// A beep or an alarm, beside what is said and in place of the one before.
    pub fn beep(&mut self, sound: Vec<i16>) {
        self.beeps = (sound, 0);
    }

    pub fn silent(&self) -> bool {
        self.playing.is_empty() && self.words.1 >= self.words.0.len() && self.beeps.1 >= self.beeps.0.len()
    }

    fn sample(&mut self) -> f32 {
        let mut sum = 0.0;
        for (p, phase) in self.playing.iter_mut().zip(&mut self.phase) {
            let (secs, from, to, hiss) = shape(p.0);
            let k = p.2 as f32 / (secs * RATE);
            if k < 1.0 {
                *phase = (*phase + (from + (to - from) * k) / RATE).fract();
                self.noise = self.noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let n = (self.noise >> 16) as f32 / 32_768.0 - 1.0;
                let fade = (1.0 - k) * (1.0 - k) * (p.2 as f32 / 96.0).min(1.0);
                sum += ((*phase * std::f32::consts::TAU).sin() * (1.0 - hiss) + n * hiss) * fade * p.1;
                p.2 += 1;
            }
        }
        if let Some(word) = self.words.0.get(self.words.1) {
            self.words.1 += 1;
            // The rest steps back under it.
            sum = sum * 0.5 + f32::from(*word) / 32_768.0;
        }
        if let Some(beep) = self.beeps.0.get(self.beeps.1) {
            self.beeps.1 += 1;
            sum = sum * 0.7 + f32::from(*beep) / 32_768.0;
        }
        sum.clamp(-1.0, 1.0)
    }

    /// The next period of sound, 512 samples squeezed into 480, as interleaved stereo.
    pub fn frame(&mut self) -> Vec<f32> {
        let block: Vec<f32> = (0..IN).map(|_| self.sample()).collect();
        for i in (0..self.playing.len()).rev() {
            let (s, _, at) = self.playing[i];
            if at as f32 >= shape(s).0 * RATE {
                self.playing.remove(i);
                self.phase.remove(i);
            }
        }
        let step = (IN - 1) as f32 / (OUT - 1) as f32;
        (0..OUT)
            .flat_map(|i| {
                let pos = i as f32 * step;
                let j = pos as usize;
                let v = block[j] + (block[(j + 1).min(IN - 1)] - block[j]) * pos.fract();
                [v, v]
            })
            .collect()
    }
}

pub struct Encoder(OpusEncoder);

impl Encoder {
    pub fn new() -> Option<Self> {
        let mut e = OpusEncoder::new(48_000, 2, Application::RestrictedLowDelay).ok()?;
        e.bitrate_bps = (FRAME * 8 * 100) as i32;
        e.rate_control = RateControl::Cbr;
        e.complexity = 5;
        Some(Encoder(e))
    }

    pub fn encode(&mut self, pcm: &[f32]) -> [u8; FRAME] {
        let mut out = [0; FRAME];
        let _ = self.0.encode(pcm, OUT, &mut out);
        out
    }
}

/// Two periods in one report. `turn` and `count` as dualsense-companion sends them: the low four bits
/// of the report's number, and that number itself.
pub fn report(haptics: &[[u8; 64]; 2], frames: &[[u8; FRAME]; 2], count: u8, mic: bool) -> [u8; SIZE] {
    let mut r = [0; SIZE];
    r[..10].copy_from_slice(&[0x39, (count & 15) << 4, 0x91, 6, 0x7E | u8::from(mic), 0x51, 0x1F, 0x62, 0x3C, count]);
    r[10..12].copy_from_slice(&[0xD5, FRAME as u8]);
    r[12..212].copy_from_slice(&frames[0]);
    r[212..412].copy_from_slice(&frames[1]);
    r[412..414].copy_from_slice(&[0xD2, 64]);
    r[414..478].copy_from_slice(&haptics[0]);
    r[478..542].copy_from_slice(&haptics[1]);
    let sum = crate::fine::crc(&r[..SIZE - 4]);
    r[SIZE - 4..].copy_from_slice(&sum.to_le_bytes());
    r
}

/// Adds to the pad's usual report (0x31) that the speaker is on, at this volume (0 to 1).
pub fn route(r: &mut [u8], volume: f32) {
    if r.len() == 78 && r[0] == 0x31 {
        r[3] |= 0x20 | 0x80;
        r[3 + 1] |= 0x80;
        r[3 + 5] = (volume.clamp(0.0, 1.0) * 100.0) as u8;
        r[3 + 7] = 0x30;
        r[3 + 37] = 0x02;
        let sum = crate::fine::crc(&r[..74]);
        r[74..].copy_from_slice(&sum.to_le_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shot_is_heard_and_ends() {
        let mut m = Mixer::default();
        m.play(Sound::Shot, 1.0);
        let pcm = m.frame();
        assert_eq!(pcm.len(), OUT * 2);
        assert!(pcm.iter().any(|v| v.abs() > 0.1) && pcm.iter().all(|v| v.abs() <= 1.0));
        for _ in 0..12 {
            m.frame();
        }
        assert!(m.silent());
        m.speak(vec![8000; 2000]);
        let words: Vec<f32> = (0..3).flat_map(|_| m.frame()).collect();
        assert!(!m.silent() && words.iter().all(|v| (v - 0.244).abs() < 0.01));
        m.frame();
        assert!(m.silent());
        let mut e = Encoder::new().unwrap();
        let f = e.encode(&pcm);
        assert!(f.iter().any(|&b| b != 0));
        let r = report(&[[0; 64]; 2], &[f, f], 7, false);
        assert_eq!((r[0], r[1], r[10], r[11], r[412], r[413]), (0x39, 0x70, 0xD5, 200, 0xD2, 64));
    }
}
