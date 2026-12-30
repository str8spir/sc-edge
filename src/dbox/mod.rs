//! The game's own D-BOX motion feed. Star Citizen loads D-BOX's connector from
//! `C:\ProgramData\D-BOX\Gaming\LiveMotion\StarCitizen`, which then talks to whoever listens on this PC: that is us.
//! It only tells what happens (a shot, a hit, a blast); nothing is ever sent into the game.
//!
//! The protocol and what the events mean were worked out by others:
//! Required Notice: Copyright m1ndgames (https://github.com/m1ndgames/sc-api), PolyForm Noncommercial 1.0.0;
//! the reading of shots and hits follows poxin13/sc-shaker, under the same licence.
pub mod reader;
pub mod server;

pub use reader::{Beam, Cue, Reader, Side};
