//! Plays your voice into the playback side of a virtual cable, whose other side the game takes as a microphone.

use super::Mouth;
use std::collections::VecDeque;
use windows_sys::Win32::Media::Audio::*;

/// Silence put first, so that late pieces do not leave gaps: 40 ms.
const CUSHION: usize = 1920;
/// More than this waiting and the newest piece is dropped, so that the delay cannot grow: 30 pieces.
const BACKLOG: usize = 30;

struct Piece {
    header: WAVEHDR,
    sound: Vec<i16>,
}

pub struct Speaker {
    at: HWAVEOUT,
    playing: VecDeque<Box<Piece>>,
    talking: bool,
}

/// The names of the playback devices, numbered as Windows numbers them.
pub fn devices() -> Vec<String> {
    (0..unsafe { waveOutGetNumDevs() })
        .map(|i| {
            let mut caps: WAVEOUTCAPSW = unsafe { std::mem::zeroed() };
            unsafe { waveOutGetDevCapsW(i as usize, &mut caps, std::mem::size_of::<WAVEOUTCAPSW>() as u32) };
            let name = caps.szPname;
            String::from_utf16_lossy(&name[..name.iter().position(|&c| c == 0).unwrap_or(name.len())])
        })
        .collect()
}

impl Speaker {
    /// Only a device whose name holds `part` is used, never the default: your voice must not come out of your speakers.
    pub fn open(part: &str) -> Option<Self> {
        let part = part.trim().to_lowercase();
        if part.is_empty() {
            return None;
        }
        Self::on(devices().iter().position(|n| n.to_lowercase().contains(&part))? as u32, 48_000)
    }

    /// Where Windows plays everything else at this moment.
    pub fn usual(rate: u32) -> Option<Self> {
        Self::on(WAVE_MAPPER, rate)
    }

    fn on(id: u32, rate: u32) -> Option<Self> {
        let format = WAVEFORMATEX { wFormatTag: WAVE_FORMAT_PCM as u16, nChannels: 1, nSamplesPerSec: rate, nAvgBytesPerSec: rate * 2, nBlockAlign: 2, wBitsPerSample: 16, cbSize: 0 };
        let mut at: HWAVEOUT = unsafe { std::mem::zeroed() };
        let ok = unsafe { waveOutOpen(&mut at, id, &format, 0, 0, CALLBACK_NULL) } == 0;
        ok.then_some(Speaker { at, playing: VecDeque::new(), talking: false })
    }

    fn tidy(&mut self) {
        while let Some(p) = self.playing.front_mut() {
            if p.header.dwFlags & WHDR_DONE == 0 {
                break;
            }
            unsafe { waveOutUnprepareHeader(self.at, &mut p.header, std::mem::size_of::<WAVEHDR>() as u32) };
            self.playing.pop_front();
        }
    }

    fn send(&mut self, sound: Vec<i16>) {
        let mut p = Box::new(Piece { header: unsafe { std::mem::zeroed() }, sound });
        p.header.lpData = p.sound.as_mut_ptr().cast();
        p.header.dwBufferLength = (p.sound.len() * 2) as u32;
        let size = std::mem::size_of::<WAVEHDR>() as u32;
        unsafe {
            if waveOutPrepareHeader(self.at, &mut p.header, size) != 0 {
                return;
            }
            if waveOutWrite(self.at, &mut p.header, size) != 0 {
                waveOutUnprepareHeader(self.at, &mut p.header, size);
                return;
            }
        }
        self.playing.push_back(p);
    }
}

/// The co-pilot's words on your usual speakers or headset, on a thread of its own: opening those can take a while.
pub struct Talker(std::sync::mpsc::Sender<Vec<i16>>);

impl Talker {
    pub fn start() -> Talker {
        let (to, words) = std::sync::mpsc::channel::<Vec<i16>>();
        std::thread::spawn(move || {
            let mut next = words.recv().ok();
            while let Some(line) = next.take() {
                // Opened for each line: the device may be another one by now. Dropped, it falls silent.
                if let Some(mut at) = Speaker::usual(48_000) {
                    at.send(line);
                    while !at.playing.is_empty() && next.is_none() {
                        next = words.recv_timeout(std::time::Duration::from_millis(20)).ok();
                        at.tidy();
                    }
                }
                next = next.or_else(|| words.recv().ok());
            }
        });
        Talker(to)
    }

    /// Says it now, in place of what was being said.
    pub fn say(&self, words: Vec<i16>) {
        let _ = self.0.send(words);
    }
}

/// Short sounds on your usual speakers, one after another in quick time and beside whatever is being said: its device
/// stays open while they come, for opening it takes longer than a beep.
pub struct Beeper(std::sync::mpsc::Sender<Vec<i16>>);

impl Beeper {
    const OPEN: std::time::Duration = std::time::Duration::from_secs(4);

    pub fn start() -> Beeper {
        let (to, sounds) = std::sync::mpsc::channel::<Vec<i16>>();
        std::thread::spawn(move || {
            while let Ok(first) = sounds.recv() {
                let Some(mut at) = Speaker::usual(48_000) else { continue };
                at.send(first);
                while let Ok(next) = sounds.recv_timeout(Self::OPEN) {
                    at.tidy();
                    // Behind already: rather leave one out than beep late.
                    if at.playing.len() < 2 {
                        at.send(next);
                    }
                }
            }
        });
        Beeper(to)
    }

    pub fn play(&self, sound: Vec<i16>) {
        let _ = self.0.send(sound);
    }
}

impl super::aloud::Out for Speaker {
    fn send(&mut self, sound: Vec<i16>) {
        Speaker::send(self, sound);
    }
    fn busy(&mut self) -> bool {
        self.tidy();
        !self.playing.is_empty()
    }
}

impl Mouth for Speaker {
    fn play(&mut self, sound: &[i16]) {
        self.tidy();
        if !std::mem::replace(&mut self.talking, true) || self.playing.is_empty() {
            self.send(vec![0; CUSHION]);
        }
        if self.playing.len() < BACKLOG {
            self.send(sound.to_vec());
        }
    }

    fn stop(&mut self) {
        // What is on the way plays out.
        self.talking = false;
        self.tidy();
    }
}

impl Drop for Speaker {
    fn drop(&mut self) {
        unsafe { waveOutReset(self.at) };
        self.tidy();
        unsafe { waveOutClose(self.at) };
    }
}
