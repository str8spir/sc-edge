//! Finer haptics over Bluetooth: the two voice coils are played as sound (3000 samples a second, stereo,
//! 8 bits) in output report 0x32, instead of asking the pad for plain rumble.
//! Report layout as documented by dualsense-companion (MIT, vingt-2) and SAxense (egormanga).
//! Never yet felt on a pad.

/// Samples of each side in one report.
pub const FRAMES: usize = 32;
/// Seconds of one report.
pub const PERIOD: f64 = FRAMES as f64 / 3000.0;
pub const SIZE: usize = 142;

/// Turns the app's two motor strengths into sound: a low thrum left, a higher one right, and a sharp
/// edge where a push begins.
#[derive(Default)]
pub struct Synth {
    phase: [f32; 2],
    was: [f32; 2],
    edge: [f32; 2],
}

/// Heavy (left) and light (right), cycles a second.
const PITCH: [f32; 2] = [65.0, 180.0];
/// How much of the other side's part a coil plays too: with one coil each, half the feel would be missing.
const SHARED: f32 = 0.5;

/// A coil at a tenth of its reach is not felt, a motor at a tenth is: weak parts are raised, full stays full.
fn raised(level: f32) -> f32 {
    level.clamp(0.0, 1.0).powf(0.55)
}

impl Synth {
    /// Interleaved left, right.
    pub fn block(&mut self, motors: [u8; 2]) -> [u8; FRAMES * 2] {
        let mut parts = [[0.0f32; FRAMES]; 2];
        for side in 0..2 {
            let level = raised(f32::from(motors[side]) / 255.0);
            if level > self.was[side] + 0.08 {
                self.edge[side] = (level - self.was[side]) * 0.6;
            }
            for (i, part) in parts[side].iter_mut().enumerate() {
                // Ramped across the block, so that steps are not heard as clicks.
                let a = self.was[side] + (level - self.was[side]) * (i as f32 / FRAMES as f32);
                let wave = (self.phase[side] * std::f32::consts::TAU).sin();
                *part = wave * (a + self.edge[side]);
                self.phase[side] = (self.phase[side] + PITCH[side] / 3000.0).fract();
                self.edge[side] *= 0.93;
            }
            self.was[side] = level;
        }
        let mut out = [0; FRAMES * 2];
        for i in 0..FRAMES {
            for side in 0..2 {
                let v = (parts[side][i] + SHARED * parts[1 - side][i]).clamp(-1.0, 1.0);
                out[i * 2 + side] = (v * 127.0) as i8 as u8;
            }
        }
        out
    }

    /// Nothing left to play.
    pub fn silent(&self) -> bool {
        self.was == [0.0; 2] && self.edge.iter().all(|e| *e < 0.01)
    }
}

pub(crate) fn crc(data: &[u8]) -> u32 {
    let mut c = !0u32;
    for &b in [0xA2u8].iter().chain(data) {
        c ^= u32::from(b);
        for _ in 0..8 {
            c = (c >> 1) ^ (0xEDB8_8320 & (c & 1).wrapping_neg());
        }
    }
    !c
}

/// `mic` keeps the pad's microphone streaming.
pub fn report(block: &[u8; FRAMES * 2], count: u8, mic: bool) -> [u8; SIZE] {
    let mut r = [0; SIZE];
    r[..13].copy_from_slice(&[0x32, (count & 15) << 4, 0x91, 7, 0xFE | u8::from(mic), 0, 0, 0, 0, 0x20, count, 0x92, 64]);
    r[13..77].copy_from_slice(block);
    let sum = crc(&r[..SIZE - 4]);
    r[SIZE - 4..].copy_from_slice(&sum.to_le_bytes());
    r
}

/// Takes plain rumble out of the pad's usual report (0x31), which would otherwise shut the sound off.
pub fn without_rumble(r: &mut [u8]) {
    if r.len() == 78 && r[0] == 0x31 {
        r[3] &= !0x03;
        r[3 + 2] = 0;
        r[3 + 3] = 0;
        r[3 + 38] &= !0x04;
        let sum = crc(&r[..74]);
        r[74..].copy_from_slice(&sum.to_le_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sound_follows_the_motors() {
        let mut s = Synth::default();
        assert!(s.block([0, 0]).iter().all(|&b| b == 0) && s.silent());
        let left = s.block([255, 0]);
        let most = |b: &[u8], side: usize| b.chunks(2).map(|f| (f[side] as i8).unsigned_abs()).max().unwrap();
        assert!(most(&left, 0) > most(&left, 1) && most(&left, 1) > 20, "both hands, the left more");
        for _ in 0..20 {
            s.block([0, 0]);
        }
        assert!(s.silent());
        let r = report(&left, 3, false);
        assert_eq!((r[0], r[1], r[11], r[12]), (0x32, 0x30, 0x92, 64));
        assert_eq!(r[138..], crc(&r[..138]).to_le_bytes());
    }

    #[test]
    fn a_low_hum_is_strong_enough_for_the_coils() {
        let top = |motors| {
            let mut s = Synth::default();
            (0..40).flat_map(|_| s.block(motors)).map(|b| (b as i8).unsigned_abs()).max().unwrap()
        };
        // The tractor beam's hum at its lowest and highest, and a full push.
        assert!(top([21, 0]) > 28 && top([60, 9]) > 50 && top([255, 255]) == 127, "{} {}", top([21, 0]), top([60, 9]));
    }
}
