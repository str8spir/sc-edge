//! The pad's sound: Opus frames of 71 bytes, 10 ms each, made into plain samples.

use unsafe_libopus as opus;

pub const FRAME: usize = 71;
/// The first byte of a good frame. Another program's driver can rewrite it (see the README).
const GOOD: u8 = 0xD4;

pub struct Decoder {
    at: *mut opus::OpusDecoder,
    /// Samples in 10 ms.
    size: usize,
}

impl Decoder {
    pub fn new(rate: i32) -> Option<Self> {
        let mut error = 0;
        // One channel: a stereo frame is mixed down by the decoder.
        let at = unsafe { opus::opus_decoder_create(rate, 1, &mut error) };
        (error == opus::OPUS_OK && !at.is_null()).then_some(Decoder { at, size: rate as usize / 100 })
    }

    /// The samples, and how many frames were good and how many not.
    pub fn decode(&mut self, frames: &[u8]) -> (Vec<i16>, u32, u32) {
        let (mut pcm, mut good, mut bad) = (Vec::new(), 0, 0);
        for frame in frames.chunks_exact(FRAME) {
            let from = pcm.len();
            pcm.resize(from + self.size, 0);
            let got = if frame[0] == GOOD {
                unsafe { opus::opus_decode(self.at, frame.as_ptr(), FRAME as i32, pcm[from..].as_mut_ptr(), self.size as i32, 0) }
            } else {
                -1
            };
            if got == self.size as i32 {
                good += 1;
            } else {
                // Silence, so that the timing holds.
                pcm[from..].fill(0);
                bad += 1;
            }
        }
        (pcm, good, bad)
    }
}

impl Drop for Decoder {
    fn drop(&mut self) {
        unsafe { opus::opus_decoder_destroy(self.at) }
    }
}

pub fn louder(pcm: &[i16], percent: u32) -> Vec<i16> {
    let g = percent.min(400) as i32;
    pcm.iter().map(|&s| (i32::from(s) * g / 100).clamp(-32768, 32767) as i16).collect()
}
