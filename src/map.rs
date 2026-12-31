//! From the pad's buttons to what the game gets: a virtual gamepad, keys and the mouse.
//! Every action starts with a press of yours. The game's data only changes what the next press means.

use crate::buttons::{self, Buttons};
use crate::pad::Input;
use serde::Deserialize;

/// As long as a button is down before it counts as held.
pub const LONG: f64 = 0.5;
/// The wait for a second press.
pub const DOUBLE: f64 = 0.35;
/// How long a "max power" key stays down.
const LONG_KEY: f64 = 1.2;
/// How long a tap stays down, long enough for the game to see it.
pub const PULSE: f64 = 0.08;
/// The least time a key or click stays down that is cut short: about one frame of the game.
const GLIMPSE: f64 = 0.02;
/// This long without the game, and what was open in it is forgotten.
const GONE: f64 = 5.0;
/// Use held this long stays held, until it is pressed again.
pub const LATCH: f64 = 2.0;
/// With a panel open, a paddle waits this long for the other one.
const TOGETHER: f64 = 0.06;
/// A stick click waits this long for the other stick.
const STICKS: f64 = 0.12;
/// R is down this long before a swipe with the tractor beam moves anything, and stays this long after.
/// How long the put-away button is held for the game to take it.
const HOLSTER: f64 = 0.7;
const ROTATE_LEAD: f64 = 0.08;
/// After a layer opens or closes, presses count again this much later.
pub const GUARD: f64 = 0.2;
/// In a layer, the same button again this soon does nothing, unless a double press has a job there.
const REPEAT: f64 = 0.2;
/// Shift is down this long before the click of a quick transfer, and the whole of it takes this long.
const SHIFT_LEAD: f64 = 0.15;
const SHIFT_UP: f64 = 0.25;
const SHIFT_ALL: f64 = 0.4;
/// Create and Options held this long: the app's own actions off, or on again.
pub const OFF_HOLD: f64 = 1.0;
/// A swipe this long across the touchpad (1080 from top to bottom) is one step of the wheel.
const SWIPE: f32 = 130.0;
/// In a ground vehicle R2 is at full throttle from here, and from `KICKDOWN` on it boosts as well.
const FULL: u8 = 135;
const KICKDOWN: u8 = 200;
/// Left Alt is down this long before the wheel turns the speed limiter, and stays this long after.
const ALT_LEAD: f64 = 0.04;
const ALT_AFTER: f64 = 0.12;
/// Steps of the limiter go out one by one: the game takes a big turn of the wheel for a single step.
const ALT_STEP: f64 = 0.02;
/// A trigger let go is one no deeper than this.
const LOOSE: u8 = 30;
/// L2 this deep is aiming.
const SIGHTS: u8 = 48;
/// Tilting has the aim again this long after the right stick is let go.
const STICK_FIRST: f64 = 0.15;

/// XInput's button bits.
pub mod x {
    pub const UP: u16 = 0x0001;
    pub const DOWN: u16 = 0x0002;
    pub const LEFT: u16 = 0x0004;
    pub const RIGHT: u16 = 0x0008;
    pub const START: u16 = 0x0010;
    pub const BACK: u16 = 0x0020;
    pub const LS: u16 = 0x0040;
    pub const RS: u16 = 0x0080;
    pub const LB: u16 = 0x0100;
    pub const RB: u16 = 0x0200;
    pub const GUIDE: u16 = 0x0400;
    pub const A: u16 = 0x1000;
    pub const B: u16 = 0x2000;
    pub const X: u16 = 0x4000;
    pub const Y: u16 = 0x8000;
}

/// A key: its scan code, and whether it is one of the "extended" ones.
pub type Key = (u16, bool);

pub fn key(name: &str) -> Option<Key> {
    let plain = |c| Some((c, false));
    let ext = |c| Some((c, true));
    match name {
        "esc" => plain(0x01), "1" => plain(0x02), "2" => plain(0x03), "3" => plain(0x04), "4" => plain(0x05),
        "backspace" => plain(0x0E), "5" => plain(0x06), "6" => plain(0x07), "7" => plain(0x08), "slash" => plain(0x35), "tab" => plain(0x0F), "q" => plain(0x10), "w" => plain(0x11), "e" => plain(0x12),
        "r" => plain(0x13), "y" => plain(0x15), "u" => plain(0x16), "i" => plain(0x17), "o" => plain(0x18),
        "p" => plain(0x19), "lbracket" => plain(0x1A), "rbracket" => plain(0x1B), "lctrl" => plain(0x1D),
        "s" => plain(0x1F), "t" => plain(0x14), "c" => plain(0x2E), "f" => plain(0x21), "g" => plain(0x22), "h" => plain(0x23), "j" => plain(0x24),
        "k" => plain(0x25), "l" => plain(0x26), "lshift" => plain(0x2A), "z" => plain(0x2C), "x" => plain(0x2D),
        "v" => plain(0x2F), "b" => plain(0x30), "n" => plain(0x31), "m" => plain(0x32), "nummul" => plain(0x37),
        "lalt" => plain(0x38), "space" => plain(0x39), "f1" => plain(0x3B), "f2" => plain(0x3C), "f4" => plain(0x3E),
        "f5" => plain(0x3F), "f6" => plain(0x40), "f7" => plain(0x41), "f8" => plain(0x42), "f11" => plain(0x57),
        "f12" => plain(0x58), "num1" => plain(0x4F), "num2" => plain(0x50), "num3" => plain(0x51), "num4" => plain(0x4B),
        "leftarrow" => ext(0x4B), "rightarrow" => ext(0x4D), "pgup" => ext(0x49), "pgdn" => ext(0x51),
        "home" => ext(0x47), "end" => ext(0x4F), "numminus" => plain(0x4A), "num0" => plain(0x52),
        "8" => plain(0x09), "9" => plain(0x0A), "0" => plain(0x0B), "rctrl" => ext(0x1D), "rshift" => plain(0x36),
        "f3" => plain(0x3D), "f9" => plain(0x43), "f10" => plain(0x44), "num5" => plain(0x4C), "num6" => plain(0x4D),
        "num7" => plain(0x47), "num8" => plain(0x48), "num9" => plain(0x49), "a" => plain(0x1E), "d" => plain(0x20),
        "minus" => plain(0x0C), "equals" => plain(0x0D), "comma" => plain(0x33), "period" => plain(0x34),
        "ralt" => ext(0x38), "enter" => plain(0x1C), "numplus" => plain(0x4E), "uparrow" => ext(0x48), "downarrow" => ext(0x50), "printscreen" => ext(0x37),
        _ => None,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Pad(u16),
    /// The trigger itself: passed on by its pull, not as a button.
    Trigger,
    Keys(Vec<Key>),
    Mouse(u8),
    Wheel(i32),
    Layer(Sheet),
    /// Keys that open a screen with a cursor, and close it again.
    Screen(Vec<Key>),
    /// Only the app: takes the touchpad to be the mouse, or no longer.
    Flip,
    /// Closes whatever panel is open.
    Back,
    /// Only the app: turns its mark for the torch over, should it be out of step with the game.
    Mark,
    MarkLaser,
    /// Only the app: back to "on foot", with nothing open. Sends nothing.
    Reset,
    /// Put away what is in the hand: the pad button that does it, held long enough by the app.
    Holster,
    /// Shift first, then the left button: moves a stack over in the inventory.
    ShiftClick,
    /// Use held down for as long as the button is: the finger moves the cursor, Cross or R2 clicks.
    Interact,
    /// Esc, and the app takes the game's menu to be up until Esc goes out again.
    EscMenu,
    /// Enter for the game's chat, and the pad's keyboard comes up.
    ChatEnter,
    /// The gun's fire mode: the pad's up to the game, and the app steps along.
    FireMode,
    /// The same by the game's key, and the app steps along.
    FireKey,
    /// Only the app steps along, to catch up with the game.
    AppMode,
    /// Keys kept down for a moment after one press: what the game takes as "held".
    LongKey(Vec<Key>),
    /// One short tap however long the button stays down: what the game takes only on a quick release.
    TapKey(Vec<Key>),
    /// One step of the wheel, however long the button stays down.
    Step(i32),
    /// The game's own action by its name, over its action service; the act is for when it is refused.
    Direct(String, Box<Act>),
    /// Only the app: it listens for a voice command as long as this is down.
    Voice,
    /// Only the app: the AI helper is asked about the screen.
    Helper,
    /// Only the app: a clip is saved, or a recording started or ended.
    Clip,
    Nothing,
}

fn act(text: &str) -> Option<Act> {
    let (kind, what) = text.split_once(':').unwrap_or((text, ""));
    Some(match kind {
        "none" => Act::Nothing,
        "voice" => Act::Voice,
        "helper" => Act::Helper,
        "clip" => Act::Clip,
        "mark" if what == "torch" => Act::Mark,
        "mark" if what == "laser" => Act::MarkLaser,
        "holster" if what.is_empty() => Act::Holster,
        "screen" => match what {
            "flip" => Act::Flip,
            "back" => Act::Back,
            "reset" => Act::Reset,
            k => Act::Screen(k.split('+').map(key).collect::<Option<_>>()?),
        },
        "shiftclick" => Act::ShiftClick,
        "interact" => Act::Interact,
        "escmenu" => Act::EscMenu,
        "chat" => match what { "enter" => Act::ChatEnter, _ => return None },
        "firemode" => match what { "next" => Act::FireMode, "key" => Act::FireKey, "app" => Act::AppMode, _ => return None },
        "key" => Act::Keys(what.split('+').map(key).collect::<Option<_>>()?),
        "longkey" => Act::LongKey(what.split('+').map(key).collect::<Option<_>>()?),
        "tapkey" => Act::TapKey(what.split('+').map(key).collect::<Option<_>>()?),
        "mouse" => Act::Mouse(match what { "left" => 1, "right" => 2, "middle" => 4, _ => return None }),
        "wheel" => Act::Wheel(match what { "up" => 1, "down" => -1, _ => return None }),
        "step" => Act::Step(match what { "up" => 1, "down" => -1, _ => return None }),
        "layer" => Act::Layer(match what { "comms" => Sheet::Comms, "camera" => Sheet::Camera, "ps" => Sheet::Ps, "advcam" => Sheet::AdvCam, "rotate" => Sheet::Rotate, _ => return None }),
        "pad" => match what {
            "l2" | "r2" => Act::Trigger,
            w => Act::Pad(match w {
                "a" => x::A, "b" => x::B, "x" => x::X, "y" => x::Y, "lb" => x::LB, "rb" => x::RB, "ls" => x::LS,
                "rs" => x::RS, "up" => x::UP, "down" => x::DOWN, "left" => x::LEFT, "right" => x::RIGHT,
                "start" => x::START, "back" => x::BACK, "guide" => x::GUIDE, _ => return None,
            }),
        },
        _ => return None,
    })
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sheet {
    #[default]
    Main,
    Comms,
    Camera,
    Ps,
    /// The camera's own panel, which stays until left.
    AdvCam,
    /// Turning the tractor beam's load, as long as its button is held.
    Rotate,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum How {
    #[default]
    Press,
    Tap,
    Hold,
    Double,
    /// On top of the single press, which is not delayed.
    DoubleAlso,
}

#[derive(Clone, Debug)]
pub struct Bind {
    /// What it is, whatever you call it: the label of the same thing in the app's own table.
    pub id: String,
    pub buttons: Buttons,
    /// The button that completes the combination.
    pub last: usize,
    pub how: How,
    pub act: Act,
    pub label: String,
    pub places: Vec<String>,
    pub sheet: Sheet,
    pub idle: bool,
    /// Shown only while L2 is held.
    pub aim: bool,
    /// "actionmap/action" of the game, or empty.
    pub game: String,
    /// The same thing's name in the game's action service, or empty.
    pub cmd: String,
    /// A hold's own wait in seconds.
    pub after: Option<f64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Row {
    b: String,
    #[serde(default)]
    how: String,
    #[serde(rename = "do")]
    act: String,
    #[serde(default)]
    t: String,
    #[serde(default, rename = "in")]
    places: Vec<String>,
    #[serde(default)]
    layer: String,
    #[serde(default)]
    idle: Option<bool>,
    #[serde(default)]
    aim: bool,
    /// The game's action this row's key is for, so that your own binding of it is followed.
    #[serde(default)]
    game: String,
    #[serde(default)]
    cmd: String,
    #[serde(default)]
    after: Option<f64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    #[serde(default)]
    bind: Vec<Row>,
    #[serde(default)]
    timing: Timing,
    #[serde(default)]
    tuning: Tuning,
}

/// How things feel under the thumb, in the controls file.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Tuning {
    /// Turning a load with the right stick, in mouse steps a second at full push.
    pub stick_speed: Option<f32>,
    /// Turning it with the finger, beside the ordinary pointer.
    pub pad_speed: Option<f32>,
    /// 1 is even; higher keeps a light trigger pull slow for longer.
    pub trigger_curve: Option<f32>,
    /// How the right stick rises when it turns a load: 1 is even, higher is finer near the middle.
    pub stick_curve: Option<f32>,
    /// Looking round with the right stick in a vehicle and in menus, in mouse steps a second at full push.
    pub look_speed: Option<f32>,
    pub look_curve: Option<f32>,
}

pub fn tuning(text: &str) -> Result<Tuning, String> {
    toml::from_str::<File>(text.trim_start_matches('\u{feff}')).map(|f| f.tuning).map_err(|e| e.to_string())
}

/// The waits that can be tuned in the controls file, in seconds.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Timing {
    pub hold: Option<f64>,
    pub double: Option<f64>,
    pub latch: Option<f64>,
    pub guard: Option<f64>,
}

pub fn timing(text: &str) -> Result<Timing, String> {
    toml::from_str::<File>(text.trim_start_matches('\u{feff}')).map(|f| f.timing).map_err(|e| e.to_string())
}

pub const OWN: &str = include_str!("controls.toml");
/// A row that is only there when you switch it on. The key is the game's own unless you gave it another.
pub const SCAN: &str = r#"
[[bind]]
b = "r1+r3"
do = "key:v"
t = "scanning"
in = ["ship"]
game = "seat_general/v_toggle_scan_mode"
"#;
const PLACES: [&str; 28] = ["vr", "contacts", "mobiglas", "starmap", "aiming", "inventory", "melee", "grenade", "pen", "item", "hands", "foot", "ship", "turret", "car", "eva", "menu", "seated", "safe", "weapon", "medical", "tool", "tractor", "mining", "salvage", "scanning", "missiles", "quantum"];

pub fn read(text: &str) -> Result<Vec<Bind>, String> {
    static OURS: std::sync::OnceLock<Vec<Bind>> = std::sync::OnceLock::new();
    let ours = OURS.get_or_init(|| rows(OWN).unwrap_or_default());
    let mut all = rows(text)?;
    for b in all.iter_mut().filter(|b| !ours.iter().any(|o| o.label == b.label)) {
        // Renamed, or moved to another button and renamed: the same action in the same situation.
        let meets = |o: &&Bind| o.act == b.act && o.game == b.game && o.sheet == b.sheet && !o.label.is_empty() && (o.places.is_empty() || b.places.is_empty() || o.places.iter().any(|p| b.places.contains(p)));
        let same = ours.iter().filter(meets).max_by_key(|o| (o.buttons == b.buttons, o.how == b.how));
        if let Some(o) = same.filter(|o| !matches!(&o.act, Act::Keys(k) if k.is_empty())) {
            b.id.clone_from(&o.label);
        }
    }
    Ok(all)
}

fn rows(text: &str) -> Result<Vec<Bind>, String> {
    let file: File = toml::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())?;
    file.bind
        .into_iter()
        .map(|r| {
            let bad = |what: &str| format!("button \"{}\": {what}", r.b);
            let ids: Vec<usize> = r.b.split('+').map(buttons::named).collect::<Option<_>>().ok_or_else(|| bad("there is no such button"))?;
            let how = match r.how.as_str() {
                "" => How::Press,
                "tap" => How::Tap,
                "hold" => How::Hold,
                "x2" => How::Double,
                "x2+" => How::DoubleAlso,
                _ => return Err(bad("unknown how")),
            };
            if let Some(p) = r.places.iter().find(|p| !PLACES.contains(&p.as_str()) && *p != "landed" && *p != "flying") {
                return Err(bad(&format!("unknown situation \"{p}\"")));
            }
            Ok(Bind {
                buttons: ids.iter().fold(0, |a, i| a | 1 << i),
                last: *ids.last().expect("split gives one at least"),
                how,
                // A voice row of your own from before 0.27.1 says "none", as any button that does nothing.
                act: act(if r.game == "sc-edge/voice" && r.act == "none" { "voice" } else { &r.act }).ok_or_else(|| bad(&format!("unknown action \"{}\"", r.act)))?,
                id: r.t.clone(),
                label: r.t,
                places: r.places,
                sheet: match r.layer.as_str() {
                    "" | "main" => Sheet::Main,
                    "comms" => Sheet::Comms,
                    "ps" => Sheet::Ps,
                    "camera" => Sheet::Camera,
                    "advcam" => Sheet::AdvCam,
                    "rotate" => Sheet::Rotate,
                    _ => return Err(bad("unknown layer")),
                },
                idle: r.idle.unwrap_or(true),
                after: r.after.map(|s| s.clamp(0.1, 3.0)),
                aim: r.aim,
                game: r.game,
                cmd: r.cmd,
            })
        })
        .collect()
}

/// The situation, which decides what the sticks and triggers do.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Context {
    #[default]
    Safe,
    Foot,
    Eva,
    Menu,
    /// The inventory is on screen.
    Bag,
    /// mobiGlas or the star map, opened from here.
    Mobi,
    Seated,
    Ship,
    Turret,
    Car,
}

impl Context {
    pub fn tag(self) -> &'static str {
        match self {
            Context::Safe => "safe",
            Context::Foot => "foot",
            Context::Eva => "eva",
            Context::Menu => "menu",
            Context::Bag => "inventory",
            Context::Mobi => "mobiglas",
            Context::Seated => "seated",
            Context::Ship => "ship",
            Context::Turret => "turret",
            Context::Car => "car",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Place {
    pub context: Context,
    /// Finer points: what is in the hand, the ship's mode.
    pub tags: Vec<&'static str>,
    /// How deep R2 must be for the game to get the shot; `None` passes the pull on as it is.
    pub r2_point: Option<u8>,
    /// The game runs in a headset.
    pub vr: bool,
}

/// What the settings window decides about aiming and flying.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Play {
    /// Mouse steps for each degree the pad is turned while L2 is held; 0 is off.
    pub gyro: f32,
    pub gyro_turret: bool,
    /// Tilting waits while the right stick moves. If not, both count at once, the stick as the mouse too.
    pub gyro_waits: bool,
    /// The other way round: sideways, up and down.
    pub invert: [bool; 2],
    /// How far a swipe turns the ship's speed limiter, beside the usual step; 0 is off.
    pub limiter: f32,
}

impl Default for Play {
    fn default() -> Self {
        Play { gyro: 10.0, gyro_turret: true, gyro_waits: true, invert: [false; 2], limiter: 1.0 }
    }
}

/// Rows that name no situation.
fn anywhere(places: &[String]) -> bool {
    places.iter().all(|p| p == "vr")
}

impl Place {
    /// With the tractor beam in hand L1 is a beam, so it has no extras.
    pub fn no_extras(&self, buttons: Buttons) -> bool {
        self.tags.contains(&"tractor") && buttons & buttons::bit("l1") != 0 && buttons.count_ones() > 1
    }

    /// "vr" asks for the headset on top of the rest: alone it is anywhere, with "ship" in a ship only.
    pub fn is(&self, places: &[String]) -> bool {
        if !self.vr && places.iter().any(|p| p == "vr") {
            return false;
        }
        // In the inventory and in mobiGlas only their own rows work, not those that work everywhere else.
        // Contacts is a screen of its own inside mobiGlas: nothing of mobiGlas works there.
        if self.tags.contains(&"contacts") {
            return places.iter().any(|p| p == "contacts");
        }
        (anywhere(places) && !matches!(self.context, Context::Bag | Context::Mobi)) || places.iter().any(|p| p == self.context.tag() || self.tags.iter().any(|t| p == t))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct XPad {
    pub buttons: u16,
    pub l2: u8,
    pub r2: u8,
    /// Left x, y, right x, y; up is positive.
    pub sticks: [i16; 4],
}

impl Default for XPad {
    fn default() -> Self {
        XPad { buttons: 0, l2: 0, r2: 0, sticks: [0; 4] }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Out {
    pub pad: XPad,
    pub keys: Vec<Key>,
    /// Bits: 1 left, 2 right, 4 middle.
    pub mouse: u8,
    pub moved: (i32, i32),
    pub wheel: i32,
}

impl Out {
    /// What still goes out while another window is in front.
    pub fn held_back(self, keys: bool, pad: bool) -> Out {
        let kept = if keys { Out { pad: self.pad, ..Out::default() } } else { self };
        if keys && pad { Out { pad: XPad::default(), ..kept } } else { kept }
    }
}

/// One thing for Windows to do.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stroke {
    Key(Key, bool),
    /// One of the bits of `Out::mouse`.
    Mouse(u8, bool),
    Move(i32, i32),
    Wheel(i32),
}

/// Keys and mouse buttons now down by this app's doing, as far as Windows took them.
#[derive(Default)]
pub struct Down {
    keys: Vec<Key>,
    mouse: u8,
}

impl Down {
    /// Whether `out` presses, clicks or scrolls anything that is not down already.
    pub fn adds(&self, out: &Out) -> bool {
        out.wheel != 0 || out.mouse & !self.mouse != 0 || out.keys.iter().any(|k| !self.keys.contains(k))
    }

    /// Presses and lets go until what is down is that of `out`. False if Windows refused something: what it
    /// did not let go of is still down, and is let go of the next time.
    pub fn follow(&mut self, out: &Out, mut send: impl FnMut(Stroke) -> bool) -> bool {
        let mut ok = true;
        for k in self.keys.clone().into_iter().rev().filter(|k| !out.keys.contains(k)) {
            if send(Stroke::Key(k, false)) {
                self.keys.retain(|d| *d != k);
            } else {
                ok = false;
            }
        }
        // Modifiers go down first, as the table writes them.
        for &k in &out.keys {
            if !self.keys.contains(&k) {
                if send(Stroke::Key(k, true)) {
                    self.keys.push(k);
                } else {
                    ok = false;
                }
            }
        }
        for bit in [1, 2, 4] {
            if (out.mouse ^ self.mouse) & bit != 0 {
                if send(Stroke::Mouse(bit, out.mouse & bit != 0)) {
                    self.mouse ^= bit;
                } else {
                    ok = false;
                }
            }
        }
        if out.moved != (0, 0) {
            ok &= send(Stroke::Move(out.moved.0, out.moved.1));
        }
        if out.wheel != 0 {
            ok &= send(Stroke::Wheel(out.wheel));
        }
        ok
    }
}

#[derive(Clone, Debug)]
enum State {
    Idle,
    /// Down, and it is not yet clear whether a tap, a hold or the first of two.
    Waiting { since: f64 },
    /// Let go once; waiting for the second press.
    Tapped { at: f64 },
    /// Down for the second time, where only letting go tells a double press from a hold.
    Again { since: f64 },
    /// Its action is down as long as the button is.
    On(Act),
    /// Down, but it does nothing more until let go.
    Spent,
}

/// What the table says for one button now.
struct Slots {
    single: Option<Act>,
    hold: Option<Act>,
    double: Option<Act>,
    /// The hold's own wait, if it has one.
    after: Option<f64>,
    /// The second press comes on top of the first, which is not delayed.
    also: bool,
    /// Every button the rows found make use of.
    used: Buttons,
}

pub struct Mapper {
    pub binds: Vec<Bind>,
    pub sheet: Sheet,
    pub off: bool,
    /// Presses of the fire mode buttons not yet taken up.
    pub mode_steps: u32,
    state: [State; 31],
    /// What each pending button was resolved in, so a change drops it.
    chord: [Buttons; 31],
    /// When L1 last went down.
    l1_at: f64,
    /// When each was last pressed, for a second press on top of the first.
    taps: [Option<f64>; 31],
    pulses: Vec<(f64, Act)>,
    /// The keys and mouse buttons that went down just now, and until when they stay down whatever happens.
    fresh: (Vec<(f64, Key)>, Vec<(f64, u8)>),
    /// What was down at the end of the last step.
    sent: (Vec<Key>, u8),
    was: Buttons,
    off_since: Option<f64>,
    off_done: bool,
    place: Place,
    triggers: [bool; 2],
    kickdown: bool,
    /// A screen is up over a vehicle: nothing of the vehicle works until it closes.
    frozen: bool,
    mouse_rest: (f32, f32),
    /// Where the finger on the touchpad was, and until when it holds still for a click.
    finger: Option<(u8, u16, u16)>,
    still_until: f64,
    /// Mouse steps for a finger step across the touchpad.
    pub touch_speed: f32,
    /// How far the finger has swiped towards the next wheel step.
    swipe: f32,
    /// With the tractor beam, how long R stays down after the finger last moved, and whether it was down.
    rotate_since: Option<f64>,
    pub guard: f64,
    guard_until: f64,
    stick_speed: f32,
    stick_curve: f32,
    look_speed: f32,
    look_curve: f32,
    pad_speed: f32,
    curve: f32,
    /// The app's own guess at whether the torch is on: the game does not say.
    pub torch: bool,
    pub laser: bool,
    torch_was: (bool, bool),
    /// The waits, from the controls file.
    pub long: f64,
    options_was: bool,
    /// The setup or options menu, while open; what it asked of the app; and the buttons it swallows.
    pub menu: Option<crate::menu::Menu>,
    pub asked: Vec<&'static str>,
    eaten: Buttons,
    menu_was: Buttons,
    pub double: f64,
    pub latch: f64,
    /// Use stays held: interaction mode until Triangle again.
    pub latched: bool,
    /// Since when each button's action has been down.
    on_since: [f64; 31],
    /// The two paddles: since when down, how long a quick tap is kept, and whether they were "back" just now.
    paddle_since: [Option<f64>; 2],
    paddle_until: [f64; 2],
    /// L3 and R3: since when each is down, and until when a short click is still to be passed on.
    stick_since: [Option<f64>; 2],
    safe_since: Option<f64>,
    stick_until: [f64; 2],
    backed: bool,
    /// One of the game's own wheels is up: the right stick and the finger are the mouse.
    pub wheel_open: bool,
    /// What the game itself last reported in hand, also while a screen covers it.
    game_tags: Vec<&'static str>,
    zoom_next: f64,
    /// A screen this app opened and has not closed: the game does not say which are open.
    screen: Option<Vec<Key>>,
    screen_down: bool,
    last_t: f64,
    shift_since: Option<f64>,
    /// The game's menu was opened from here; and whether chat was.
    pub esc_menu: bool,
    pub chat_enter: bool,
    esc_was: bool,
    fine: (f32, f32),
    /// F4 held for the camera's wheel: since when, and until when.
    zoom: Option<(f64, f64)>,
    scroll_next: f64,
    wheel: i32,
    wheel_next: f64,
    pub play: Play,
    gyro: crate::gyro::Gyro,
    tilt: (f32, f32),
    /// Until when the right stick has the aim to itself.
    thumb_until: f64,
    /// Steps of the speed limiter still to go out; since when Left Alt is down for them, and until when.
    limit_left: i32,
    limit_alt: Option<(f64, f64)>,
    limit_next: f64,
    /// What this swipe did to the limiter, and when last, for the HUD.
    pub limited: Option<(i32, f64)>,
    /// A step of the limiter went out: for a tick in the hand.
    pub ticked: bool,
    /// L2 and R2 do nothing until let go: they were held for something that has closed.
    let_go: [bool; 2],
    /// Pulled since before a layer or the interaction mode: what they did then goes on after it.
    early: [bool; 2],
    was_using: bool,
    /// What the game's action service takes now, and what it is to be asked for.
    pub direct: std::collections::HashSet<String>,
    pub orders: Vec<(String, Act)>,
}

/// The gamepad button that stands for a button of the pad, when the table says nothing.
fn same(i: usize) -> Act {
    let bit = match buttons::NAMES[i].0 {
        "cross" => x::A, "circle" => x::B, "square" => x::X, "triangle" => x::Y, "l1" => x::LB, "r1" => x::RB,
        "l3" => x::LS, "r3" => x::RS, "up" => x::UP, "down" => x::DOWN, "left" => x::LEFT, "right" => x::RIGHT,
        _ => return Act::Nothing,
    };
    Act::Pad(bit)
}

fn stick(v: u8) -> i16 {
    ((i32::from(v) - 128) * 258).clamp(-32767, 32767) as i16
}

/// A stick as a push in any direction: one round dead zone, the same answer at every angle.
fn round_stick(x: u8, y: u8, curve: f32) -> (f32, f32) {
    let axis = |v: u8| (f32::from(v) - 128.0) / 127.0;
    let (x, y) = (axis(x), axis(y));
    let far = x.hypot(y);
    if far < 0.12 {
        return (0.0, 0.0);
    }
    let speed = ((far - 0.12) / 0.88).min(1.0).powf(curve);
    (x / far * speed, y / far * speed)
}

/// What became of a command for one of a switch's two ways.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Told {
    Sent,
    /// It is that way already.
    Already,
    /// Its key only switches over, and nobody knows how it stands: nothing was pressed.
    Unknown,
}

impl Mapper {
    pub fn new(binds: Vec<Bind>) -> Self {
        Mapper {
            binds,
            sheet: Sheet::Main,
            off: false,
            mode_steps: 0,
            state: std::array::from_fn(|_| State::Idle),
            chord: [0; 31],
            l1_at: f64::NEG_INFINITY,
            taps: [None; 31],
            pulses: Vec::new(),
            fresh: (Vec::new(), Vec::new()),
            sent: (Vec::new(), 0),
            frozen: false,
            was: 0,
            off_since: None,
            off_done: false,
            place: Place::default(),
            triggers: [false; 2],
            kickdown: false,
            mouse_rest: (0.0, 0.0),
            finger: None,
            still_until: 0.0,
            touch_speed: 1.0,
            swipe: 0.0,
            rotate_since: None,
            guard: GUARD,
            guard_until: 0.0,
            stick_speed: 2200.0,
            stick_curve: 2.0,
            look_speed: 2200.0,
            look_curve: 1.2,
            pad_speed: 1.4,
            curve: 1.0,
            torch: false,
            laser: false,
            torch_was: (false, false),
            long: LONG,
            double: DOUBLE,
            latch: LATCH,
            latched: false,
            options_was: false,
            menu: None,
            asked: Vec::new(),
            eaten: 0,
            menu_was: 0,
            on_since: [0.0; 31],
            paddle_since: [None; 2],
            paddle_until: [0.0; 2],
            stick_since: [None; 2],
            safe_since: None,
            stick_until: [0.0; 2],
            backed: false,
            wheel_open: false,
            game_tags: Vec::new(),
            zoom_next: 0.0,
            screen: None,
            screen_down: false,
            last_t: 0.0,
            shift_since: None,
            esc_menu: false,
            chat_enter: false,
            esc_was: false,
            fine: (0.0, 0.0),
            zoom: None,
            scroll_next: 0.0,
            wheel: 0,
            wheel_next: 0.0,
            play: Play::default(),
            gyro: Default::default(),
            tilt: (0.0, 0.0),
            thumb_until: f64::NEG_INFINITY,
            limit_left: 0,
            limit_alt: None,
            limit_next: 0.0,
            limited: None,
            ticked: false,
            let_go: [false; 2],
            early: [false; 2],
            was_using: false,
            direct: Default::default(),
            orders: Vec::new(),
        }
    }

    pub fn place(&self) -> &Place {
        &self.place
    }

    /// The key of the row that stands for a game action, or the built-in one.
    fn key_of(&self, action: &str, otherwise: &str) -> Key {
        let bound = self.binds.iter().filter(|b| b.game == action).find_map(|b| match &b.act {
            Act::Keys(k) | Act::Screen(k) if k.len() == 1 => Some(k[0]),
            _ => None,
        });
        bound.unwrap_or_else(|| key(otherwise).expect("known"))
    }

    fn use_key(&self) -> Key {
        self.key_of("player_choice/pc_interaction_mode", "f")
    }

    pub fn set_timing(&mut self, w: Timing) {
        self.long = w.hold.unwrap_or(LONG).clamp(0.15, 3.0);
        self.double = w.double.unwrap_or(DOUBLE).clamp(0.1, 1.0);
        self.latch = w.latch.unwrap_or(LATCH).clamp(0.5, 10.0);
        self.guard = w.guard.unwrap_or(GUARD).clamp(0.0, 1.0);
    }

    pub fn set_tuning(&mut self, w: Tuning) {
        self.stick_speed = w.stick_speed.unwrap_or(2200.0).clamp(50.0, 6000.0);
        self.pad_speed = w.pad_speed.unwrap_or(1.4).clamp(0.05, 4.0);
        self.stick_curve = w.stick_curve.unwrap_or(2.0).clamp(0.5, 4.0);
        self.look_speed = w.look_speed.unwrap_or(2200.0).clamp(50.0, 6000.0);
        self.look_curve = w.look_curve.unwrap_or(1.2).clamp(0.5, 4.0);
        self.curve = w.trigger_curve.unwrap_or(1.0).clamp(0.3, 4.0);
    }

    /// Whether something is open that both paddles would close.
    pub fn panel_open(&self) -> bool {
        self.latched
            || matches!(self.sheet, Sheet::Ps | Sheet::AdvCam)
            // In zero-g both paddles brake while a load is turned; letting go of its button ends that layer.
            || self.sheet == Sheet::Rotate && self.place.context != Context::Eva
            || self.screen.is_some()
            || self.esc_menu
            || matches!(self.place.context, Context::Bag | Context::Menu | Context::Mobi)
    }

    /// One step back: out of the lock, the panel or the game's screen.
    fn back(&mut self, t: f64) {
        let esc = vec![key("esc").expect("known")];
        if self.latched {
            self.latched = false;
        } else if self.sheet != Sheet::Main {
            self.sheet = Sheet::Main;
        } else if self.place.context == Context::Bag {
            self.screen = None;
            self.pulses.push((t + PULSE, Act::Keys(esc)));
        } else if let Some(k) = self.screen.take() {
            // mobiGlas and the map close with Esc, which cannot open them should the app be out of step.
            // What else opened with a key closes with it; a cursor taken by hand only goes.
            let mobi = [self.key_of("player/mobiglas", "f1"), self.key_of("player/v_starmap", "f2"), key("f11").expect("known")];
            if k.len() == 1 && mobi.contains(&k[0]) {
                self.pulses.push((t + PULSE, Act::Keys(esc)));
            } else if !k.is_empty() {
                self.pulses.push((t + PULSE, Act::Keys(k)));
            }
        } else if self.esc_menu || self.place.context == Context::Menu {
            self.esc_menu = false;
            self.pulses.push((t + PULSE, Act::Keys(esc)));
        }
    }

    fn pull_wheel(&mut self, t: f64, down: u8, up: u8) -> i32 {
        let pull = up.max(down);
        if pull <= 30 {
            self.zoom_next = t;
        } else if t >= self.zoom_next {
            let deep = (f32::from(pull - 30) / 225.0).powf(self.curve);
            self.zoom_next = t + 0.35 - 0.31 * f64::from(deep);
            return if up >= down { 1 } else { -1 };
        }
        0
    }

    /// Whether a row is for where you are. The comms layer is for everywhere, the panels included.
    pub fn applies(&self, b: &Bind) -> bool {
        let comms = b.sheet == Sheet::Comms || matches!(b.act, Act::Layer(Sheet::Comms));
        (self.place.is(&b.places) || (comms && anywhere(&b.places) && (b.places.is_empty() || self.place.vr))) && !self.place.no_extras(b.buttons)
    }

    /// The table's rows for a button, given what else is held. Combinations go before single buttons.
    fn slots(&self, i: usize, held: Buttons) -> Slots {
        let mut best = 0;
        // L1 and R1 are held first; other combinations work in either order.
        let layers = buttons::bit("l1") | buttons::bit("r1");
        let fits = |b: &&Bind| {
            let completes = if b.buttons.count_ones() > 1 && b.buttons & layers != 0 { b.last == i } else { b.buttons & (1 << i) != 0 };
            b.sheet == self.sheet && completes && held & b.buttons == b.buttons && self.applies(b)
        };
        for b in self.binds.iter().filter(fits) {
            best = best.max(b.buttons.count_ones());
        }
        let find = |hows: &[How]| self.binds.iter().filter(fits).find(|b| b.buttons.count_ones() == best && hows.contains(&b.how));
        let (single, hold, double) = (find(&[How::Press, How::Tap]), find(&[How::Hold]), find(&[How::Double, How::DoubleAlso]));
        // Locked in a vehicle: clicking and scrolling, while the triggers go on driving.
        if self.latched && self.sheet == Sheet::Main && self.place.context == Context::Car {
            let own = |a| Slots { single: Some(a), hold: None, double: None, after: None, also: false, used: 1 << i };
            match buttons::NAMES[i].0 {
                "cross" => return own(Act::Mouse(1)),
                "square" => return own(Act::Mouse(2)),
                "circle" => return own(Act::Back),
                "up" => return own(Act::Wheel(1)),
                "down" => return own(Act::Wheel(-1)),
                "left" | "right" => return own(Act::Nothing),
                _ => {}
            }
        }
        // In interaction mode only its own buttons act: the three mouse buttons, the triggers' zoom, and moving.
        if self.sheet == Sheet::Main && self.using() && self.place.context != Context::Car {
            let own = |a| Slots { single: Some(a), hold: None, double: None, after: None, also: false, used: 1 << i };
            match buttons::NAMES[i].0 {
                "cross" => return own(Act::Mouse(1)),
                "square" => return own(Act::Mouse(2)),
                "circle" => return own(Act::Back),
                "r3" => return own(Act::Mouse(4)),
                "triangle" | "touchpad" | "l3" | "fn-left" | "fn-right" | "back-left" | "back-right" => {}
                "l1" if held & buttons::bit("triangle") != 0 => {}
                _ => return own(Act::Nothing),
            }
        }
        // Where the pad is the mouse, a press of it is a click, whatever the situation's own rows say.
        if i == buttons::named("touchpad").expect("known") && self.sheet == Sheet::Main && held & buttons::bit("l1") == 0 && self.cursor_given(held) {
            return Slots { single: Some(Act::Mouse(1)), hold: None, double: None, after: None, also: false, used: 1 << i };
        }
        let used = [single, hold, double].iter().flatten().fold(0, |a, b| a | b.buttons);
        let act = |b: Option<&Bind>| b.map(|b| self.told(&b.act, &b.cmd));
        Slots { single: act(single), hold: act(hold), double: act(double), after: hold.and_then(|b| b.after), also: double.is_some_and(|b| b.how == How::DoubleAlso), used }
    }

    /// An action as it goes out: by the game's own name for it where the game takes that, else as it is.
    fn told(&self, act: &Act, cmd: &str) -> Act {
        if !cmd.is_empty() && self.direct.contains(cmd) { Act::Direct(cmd.to_owned(), Box::new(act.clone())) } else { act.clone() }
    }

    /// The game refused a direct command: its key then, unless a screen has opened meanwhile that would get it.
    pub fn fall_back(&mut self, t: f64, act: Act) {
        if !self.off && !self.panel_open() {
            self.pulse(t, act);
        }
    }

    fn single(&self, i: usize, s: &Slots) -> Act {
        match &s.single {
            Some(a) => a.clone(),
            None if self.place.context == Context::Car && ["up", "down", "left", "right"].contains(&buttons::NAMES[i].0) => Act::Nothing,
            None if self.sheet == Sheet::Main && s.hold.is_none() && !matches!(self.place.context, Context::Bag | Context::Mobi) => same(i),
            None => Act::Nothing,
        }
    }

    fn pulse(&mut self, t: f64, a: Act) {
        match a {
            Act::Layer(s) => self.sheet = if self.sheet == s { Sheet::Main } else { s },
            Act::Wheel(w) | Act::Step(w) => self.wheel += w,
            Act::Direct(name, act) => self.orders.push((name, *act)),
            Act::Back => self.back(t),
            Act::Mark => self.torch = !self.torch,
            Act::MarkLaser => self.laser = !self.laser,
            Act::Reset => self.reset(),
            Act::Holster => self.pulses.push((t + HOLSTER, Act::Pad(x::X))),
            Act::LongKey(k) => self.pulses.push((t + LONG_KEY, Act::Keys(k))),
            Act::TapKey(k) => self.pulses.push((t + PULSE, Act::Keys(k))),
            Act::Flip => self.screen = if self.cursor_given(0) { None } else { Some(Vec::new()) },
            a => {
                if matches!(a, Act::FireMode | Act::FireKey | Act::AppMode) {
                    self.mode_steps += 1;
                }
                self.pulses.push((t + PULSE, a));
            }
        }
    }

    fn start(&mut self, i: usize, a: Act) {
        self.on_since[i] = self.last_t;
        match a {
            Act::Reset => {
                self.reset();
                self.state[i] = State::Spent;
            }
            Act::Holster => {
                self.pulses.push((self.last_t + HOLSTER, Act::Pad(x::X)));
                self.state[i] = State::Spent;
            }
            Act::LongKey(k) => {
                self.pulses.push((self.last_t + LONG_KEY, Act::Keys(k)));
                self.state[i] = State::Spent;
            }
            Act::TapKey(k) => {
                self.pulses.push((self.last_t + PULSE, Act::Keys(k)));
                self.state[i] = State::Spent;
            }
            Act::MarkLaser => {
                self.laser = !self.laser;
                self.state[i] = State::Spent;
            }
            Act::Step(_) | Act::Direct(..) => {
                self.pulse(self.last_t, a);
                self.state[i] = State::Spent;
            }
            Act::Mark => {
                self.torch = !self.torch;
                self.state[i] = State::Spent;
            }
            Act::Back => {
                self.back(self.last_t);
                self.state[i] = State::Spent;
            }
            Act::Layer(s) => {
                // Keys is a switch; the camera lasts as long as its button.
                self.sheet = if self.sheet == s { Sheet::Main } else { s };
                self.state[i] = if matches!(s, Sheet::Camera | Sheet::Comms | Sheet::Rotate | Sheet::Ps) { State::On(Act::Layer(s)) } else { State::Spent };
            }
            Act::Wheel(w) => {
                self.wheel += w;
                self.state[i] = State::On(Act::Wheel(w));
                self.wheel_next = self.last_t + 0.35;
            }
            Act::ChatEnter => {
                self.chat_enter = true;
                self.state[i] = State::On(Act::ChatEnter);
            }
            Act::Flip => {
                self.screen = if self.cursor_given(0) { None } else { Some(Vec::new()) };
                self.state[i] = State::Spent;
            }
            a => {
                if matches!(a, Act::FireMode | Act::FireKey | Act::AppMode) {
                    self.mode_steps += 1;
                }
                self.state[i] = State::On(a);
            }
        }
    }

    /// The app forgets every panel and layer it thinks is open.
    fn reset(&mut self) {
        (self.screen, self.esc_menu, self.latched, self.wheel_open) = (None, false, false, false);
        self.sheet = Sheet::Main;
    }

    /// Opens, works and closes the two pad menus. What they use never reaches the game.
    fn menus(&mut self, t: f64, input: Buttons) {
        use crate::menu::{Kind, Menu};
        let bit = buttons::bit;
        let new = input & !self.menu_was;
        self.menu_was = input;
        self.eaten &= input;
        if new & bit("touchpad") != 0 {
            let kind = if input & bit("mute") != 0 {
                Some(Kind::Options)
            } else if input & bit("r1") != 0 && self.place.context == Context::Ship {
                Some(Kind::Ship)
            } else {
                None
            };
            if let Some(kind) = kind {
                self.menu = if self.menu.is_some_and(|m| m.kind == kind) { None } else { Some(Menu { kind, at: 0, vr: self.place.vr }) };
                self.eaten |= bit("touchpad");
                return;
            }
        }
        let Some(mut menu) = self.menu else { return };
        let both = bit("back-left") | bit("back-right");
        if (menu.kind == Kind::Ship && self.place.context != Context::Ship) || (new & both != 0 && input & both == both) {
            self.menu = None;
            return;
        }
        for (name, by) in [("left", -1), ("right", 1), ("up", -4), ("down", 4)] {
            if new & bit(name) != 0 {
                menu.go(by, menu.rows(&self.direct).len());
            }
        }
        if new & bit("cross") != 0 {
            let row = menu.rows(&self.direct).get(menu.at).copied();
            match row.map(|r| (r, act(r.act))) {
                Some((r, Some(a))) if menu.kind == Kind::Ship => {
                    let a = self.told(&a, r.cmd);
                    self.pulse(t, a);
                }
                Some((r, _)) if r.act == "reset" => {
                    self.release();
                    self.reset();
                    return;
                }
                Some((r, _)) => self.asked.push(r.act),
                None => {}
            }
        }
        let own = ["left", "right", "up", "down", "cross", "circle"].iter().fold(0, |a, n| a | bit(n));
        self.eaten |= input & own;
        self.menu = (new & bit("circle") == 0).then_some(menu);
    }

    /// Lets go of everything. Buttons still down do nothing until pressed anew.
    pub fn release(&mut self) {
        self.menu = None;
        self.latched = false;
        // A held layer ends with its button, which no longer counts.
        self.sheet = Sheet::Main;
        for s in &mut self.state {
            if !matches!(s, State::Idle) {
                *s = State::Spent;
            }
        }
        self.pulses.clear();
        self.fresh = (Vec::new(), Vec::new());
    }

    /// Another situation or layer: what would mean something else now is let go.
    fn regroup(&mut self) {
        for i in 0..31 {
            match &self.state[i] {
                State::Idle | State::Spent | State::On(Act::Layer(_)) => {}
                State::On(a) => {
                    let s = self.slots(i, self.chord[i]);
                    let still = [Some(self.single(i, &s)), s.hold, s.double];
                    if !still.iter().flatten().any(|n| n == a) {
                        self.state[i] = State::Spent;
                    }
                }
                State::Waiting { .. } | State::Again { .. } => self.state[i] = State::Spent,
                State::Tapped { .. } => self.state[i] = State::Idle,
            }
        }
    }

    /// The button for a voice command is down.
    pub fn listening(&self) -> bool {
        self.state.iter().any(|s| matches!(s, State::On(Act::Voice)))
    }

    /// The clip button is down.
    pub fn clipping(&self) -> bool {
        self.state.iter().any(|s| matches!(s, State::On(Act::Clip)))
    }

    /// The AI helper's button is down.
    pub fn asking(&self) -> bool {
        self.state.iter().any(|s| matches!(s, State::On(Act::Helper)))
    }

    /// Whether a button whose row is for this game action is being held now.
    pub fn holding(&self, game: &str) -> bool {
        self.state.iter().filter_map(|s| if let State::On(a) = s { Some(a) } else { None }).any(|a| self.binds.iter().any(|b| b.game == game && b.act == *a && b.act != Act::Nothing))
    }

    /// One key from outside the buttons (a voice command). Your own binding of the game's action is followed.
    pub fn say(&mut self, t: f64, text: &str, game: &str) {
        let Some(built_in) = act(text) else { return };
        let yours = self.binds.iter().find(|b| !game.is_empty() && b.game == game && matches!(b.act, Act::Keys(_) | Act::Screen(_) | Act::LongKey(_) | Act::TapKey(_)));
        let keys = yours.and_then(|b| match &b.act {
            Act::Keys(k) | Act::Screen(k) | Act::LongKey(k) | Act::TapKey(k) => Some(k.clone()),
            _ => None,
        });
        let a = match (built_in, keys) {
            (Act::Keys(_), Some(k)) => Act::Keys(k),
            (Act::Screen(_), Some(k)) => Act::Screen(k),
            (Act::LongKey(_), Some(k)) => Act::LongKey(k),
            (Act::TapKey(_), Some(k)) => Act::TapKey(k),
            (a, _) => a,
        };
        if !self.off {
            // The rows know the service's name for what these keys do.
            let cmd = self.binds.iter().find(|b| !b.cmd.is_empty() && self.applies(b) && (b.act == a || !game.is_empty() && b.game == game)).map_or(String::new(), |b| b.cmd.clone());
            let a = self.told(&a, &cmd);
            self.pulse(t, a);
        }
    }

    /// A command said for one of a switch's two ways: `cmd` is the game's name for just that, `is` how the switch
    /// stands as far as known, `to` how it is to be.
    pub fn say_way(&mut self, t: f64, (text, game): (&str, &str), cmd: &str, is: Option<bool>, to: bool) -> Told {
        if is == Some(to) {
            return Told::Already;
        }
        if self.off {
            return Told::Sent;
        }
        if self.direct.contains(cmd) {
            // Its key is a switch: pressed in its place only where that surely ends up the right way.
            let instead = act(text).filter(|_| is.is_some()).unwrap_or(Act::Nothing);
            self.orders.push((cmd.to_owned(), instead));
        } else if is.is_none() {
            // The key would switch it on as readily as off.
            return Told::Unknown;
        } else {
            self.say(t, text, game);
        }
        Told::Sent
    }

    /// How far the triggers are pulled, as far as it counts.
    pub fn pulls(&self, pull: [u8; 2]) -> [u8; 2] {
        std::array::from_fn(|n| if self.let_go[n] { 0 } else { pull[n] })
    }

    /// Triggers held now do nothing until they are let go.
    pub fn let_go_first(&mut self) {
        self.let_go = [true; 2];
    }

    /// The same for those pulled while what now closes was open: sights held since before stay up.
    fn let_go_of_new(&mut self) {
        for n in 0..2 {
            self.let_go[n] |= !self.early[n];
        }
    }

    /// Whether Use is held on foot: the game is in its interaction mode.
    pub fn using(&self) -> bool {
        self.interacting() || (self.sheet == Sheet::Main && self.was & buttons::bit("triangle") != 0 && matches!(self.place.context, Context::Foot | Context::Eva | Context::Seated | Context::Ship | Context::Turret))
    }

    pub fn step(&mut self, t: f64, input: &Input, mut place: Place) -> Out {
        let vr = place.vr;
        // Down the sights: a gun in hand and L2 held.
        if place.tags.contains(&"weapon") && !self.let_go[0] && (input.pull[0] > SIGHTS || input.buttons & buttons::bit("l2") != 0) {
            place.tags.push("aiming");
        }
        // Something newly drawn: no screen with a cursor is open any more. In a vehicle the tags are the
        // ship's own news (scanning, missiles, quantum), which closes nothing.
        let vehicle = matches!(place.context, Context::Ship | Context::Car | Context::Turret | Context::Seated);
        if place.tags != self.game_tags {
            self.game_tags = place.tags.clone();
            if !vehicle && !place.tags.is_empty() && !place.tags.contains(&"hands") {
                self.screen = None;
            }
        }
        if self.esc_menu && place.context != Context::Safe {
            place = Place { context: Context::Menu, ..Place::default() };
        } else if vehicle || matches!(place.context, Context::Foot | Context::Eva | Context::Menu) {
            // The game calls some mobiGlas tabs a menu: the screen opened from here still stands.
            let opened = |k: Key| self.screen.as_ref().is_some_and(|s| *s == [k]);
            if opened(self.key_of("player/mobiglas", "f1")) {
                place = Place { context: Context::Mobi, ..Place::default() };
            } else if opened(self.key_of("player/v_starmap", "f2")) {
                place = Place { context: Context::Mobi, tags: vec!["starmap"], ..Place::default() };
            } else if opened(key("f11").expect("known")) {
                place = Place { context: Context::Mobi, tags: vec!["contacts"], ..Place::default() };
            }
        }
        place.vr = vr;
        self.frozen = vehicle && place.context == Context::Mobi;
        let dt = (t - self.last_t).clamp(0.0, 0.05) as f32;
        self.last_t = t;
        let panel = |c: Context| matches!(c, Context::Bag | Context::Mobi | Context::Menu);
        if place.context != self.place.context && self.place.context != Context::Safe && (panel(place.context) || panel(self.place.context)) {
            self.guard_until = t + self.guard;
        }
        // A trigger scrolled there: here it would fire, so it has to be let go first.
        if panel(self.place.context) && !panel(place.context) && place.context != Context::Safe {
            self.let_go_first();
        }
        if place.context != self.place.context {
            // A layer you forgot is not carried into another situation.
            self.sheet = Sheet::Main;
            self.place = place;
            self.regroup();
        } else {
            let changed = self.place.tags != place.tags || self.place.vr != place.vr;
            self.place = place;
            if changed {
                self.regroup();
            }
        }
        if !matches!(self.place.context, Context::Foot | Context::Eva | Context::Seated | Context::Car | Context::Ship | Context::Turret) {
            self.latched = false;
        }
        // Both paddles close what is open. Meanwhile a single paddle waits a moment for the other.
        self.menus(t, input.buttons);
        let mut held = input.buttons & !self.eaten;
        let paddles = [buttons::bit("back-left"), buttons::bit("back-right")];
        let both = paddles[0] | paddles[1];
        let open = self.panel_open() && !self.off;
        // In zero-g both brake, and one alone thrusts: no thrust and none of its keys just before the brake's.
        let floats = self.place.context == Context::Eva && !self.off;
        let together = floats && input.buttons & both == both;
        for (n, bit) in paddles.into_iter().enumerate() {
            if input.buttons & bit != 0 {
                let since = *self.paddle_since[n].get_or_insert(t);
                if (open || floats && !together) && t - since < TOGETHER {
                    held &= !bit;
                }
            } else if let Some(since) = self.paddle_since[n].take() {
                if (open || floats) && t - since < TOGETHER {
                    self.paddle_until[n] = t + PULSE;
                }
            }
            if t < self.paddle_until[n] {
                held |= bit;
            }
        }
        // Both stick clicks together hide the HUD, or bring it back, and the game gets neither. So
        // that neither acts first, a stick click waits a moment for the other one.
        let sticks = [buttons::bit("l3"), buttons::bit("r3")];
        let chord = sticks[0] | sticks[1];
        for (n, bit) in sticks.into_iter().enumerate() {
            if self.off {
                self.stick_since[n] = None;
            } else if input.buttons & bit != 0 {
                let since = *self.stick_since[n].get_or_insert(t);
                if t - since < STICKS {
                    held &= !bit;
                }
            } else if let Some(since) = self.stick_since[n].take() {
                if t - since < STICKS {
                    self.stick_until[n] = t + PULSE;
                }
            }
            if t < self.stick_until[n] {
                held |= bit;
            }
        }
        let fresh = |s: Option<f64>| s.is_some_and(|since| t - since <= STICKS);
        if input.buttons & chord == chord && self.eaten & chord == 0 && self.stick_since.iter().all(|s| fresh(*s)) {
            self.eaten |= chord;
            held &= !chord;
            // Clicks that belonged to the HUD are over with it, however quickly they are let go.
            self.stick_until = [0.0; 2];
            self.stick_since = [Some(f64::NEG_INFINITY); 2];
            self.asked.push("hud");
        }
        // Both paddles with a layer button held start afresh, wherever you are: everything is let go and every
        // panel the app thought open is forgotten. Nothing is sent. The tractor's beams are no layers, and in a
        // vehicle L1 is the zoom, with a brake and a trigger on the paddles: only R1 does it there.
        let layer = buttons::bit("r1") | if self.place.context == Context::Car { 0 } else { buttons::bit("l1") };
        if !self.backed && input.buttons & both == both && input.buttons & layer != 0 && !self.place.tags.contains(&"tractor") {
            self.backed = true;
            self.paddle_until = [0.0; 2];
            self.release();
            self.reset();
        }
        if open && !self.backed && input.buttons & both == both {
            self.backed = true;
            self.paddle_until = [0.0; 2];
            self.back(t);
            self.regroup();
        }
        if input.buttons & both == 0 {
            self.backed = false;
        }
        if self.backed {
            held &= !both;
        }
        let (new, gone) = (held & !self.was, self.was & !held);
        // Pressing the touchpad down shifts the finger; the pointer waits out that moment.
        if new & buttons::bit("touchpad") != 0 {
            self.still_until = t + 0.12;
        }
        let finger = std::mem::replace(&mut self.finger, input.touch);
        self.was = held;

        // The off switch: Create and Options together.
        let pair = buttons::bit("create") | buttons::bit("options");
        if held & pair == pair {
            let since = *self.off_since.get_or_insert(t);
            if since == t {
                self.sheet = Sheet::Main;
                for i in buttons::each(pair) {
                    self.state[i] = State::Spent;
                }
            }
            if !self.off_done && t - since >= OFF_HOLD {
                self.off = !self.off;
                self.off_done = true;
                self.release();
                self.sheet = Sheet::Main;
            }
        } else if held & pair == 0 {
            (self.off_since, self.off_done) = (None, false);
        }

        if self.off {
            for i in buttons::each(gone) {
                self.state[i] = State::Idle;
            }
            self.sent = (Vec::new(), 0);
            self.let_go = [false; 2];
            return self.plain(input);
        }

        let sheet = self.sheet;
        for i in 0..31 {
            let down = held & (1 << i) != 0;
            if new & (1 << i) != 0 && !matches!(self.state[i], State::Spent) {
                self.press(t, i, held);
                continue;
            }
            match self.state[i].clone() {
                State::Waiting { since } => {
                    let chord = self.chord[i];
                    let s = self.slots(i, chord);
                    if !down {
                        if s.double.is_some() {
                            self.state[i] = State::Tapped { at: t };
                        } else {
                            let a = self.single(i, &s);
                            self.pulse(t, a);
                            self.state[i] = State::Idle;
                        }
                    } else if t - since >= s.after.unwrap_or(self.long) {
                        // Held: the hold, or else the plain action for as long as it is held.
                        let a = s.hold.clone().unwrap_or_else(|| self.single(i, &s));
                        self.start(i, a);
                    }
                }
                State::Again { since } => {
                    let s = self.slots(i, self.chord[i]);
                    if !down {
                        self.state[i] = State::Idle;
                        if let Some(a) = s.double {
                            self.pulse(t, a);
                        }
                    } else if let Some(a) = s.hold.filter(|_| t - since >= s.after.unwrap_or(self.long)) {
                        self.start(i, a);
                    }
                }
                State::Tapped { at } if t - at >= self.double => {
                    let s = self.slots(i, self.chord[i]);
                    let a = self.single(i, &s);
                    self.pulse(t, a);
                    self.state[i] = State::Idle;
                }
                State::Tapped { .. } => {}
                State::On(a) if !down => {
                    // A held layer ends with its button.
                    if a == Act::Layer(self.sheet) {
                        self.sheet = Sheet::Main;
                    }
                    self.state[i] = State::Idle;
                }
                State::Spent if !down => self.state[i] = State::Idle,
                _ => {}
            }
        }
        // Whatever happened, a held layer does not outlast the button that holds it.
        if matches!(self.sheet, Sheet::Comms | Sheet::Camera | Sheet::Rotate | Sheet::Ps) && !self.state.iter().any(|s| matches!(s, State::On(Act::Layer(l)) if *l == self.sheet)) {
            self.sheet = Sheet::Main;
        }
        if sheet != self.sheet {
            self.guard_until = t + self.guard;
            self.regroup();
            // Turning a load goes on with the same triggers; out of the other layers they mean something else.
            if self.sheet == Sheet::Main && sheet != Sheet::Rotate {
                self.let_go_of_new();
            }
        }
        let using = self.using();
        if self.was_using && !using && self.place.context != Context::Car {
            self.let_go_of_new();
        }
        self.was_using = using;
        for (n, early) in self.early.iter_mut().enumerate() {
            *early = input.pull[n] > LOOSE && (*early || self.sheet == Sheet::Main && !using);
        }
        for (n, held) in self.let_go.iter_mut().enumerate() {
            *held &= input.pull[n] > LOOSE;
        }
        let tri = buttons::named("triangle").expect("known");
        let f = self.use_key();
        if !self.latched
            && self.sheet == Sheet::Main
            && matches!(self.place.context, Context::Foot | Context::Eva | Context::Seated | Context::Car | Context::Ship | Context::Turret)
            && matches!(&self.state[tri], State::On(Act::Keys(k)) if *k == [f])
            && t - self.on_since[tri] >= self.latch
        {
            self.latched = true;
        }
        let wheels = [
            self.key_of("player_choice/pc_qs_weapons_pit_primary", "1"),
            key("2").expect("known"),
            self.key_of("player_choice/pc_qs_consumables", "4"),
            self.key_of("player_choice/pc_qs_grenades", "g"),
        ];
        self.wheel_open = ["up", "down", "left", "right"].iter().filter_map(|n| buttons::named(n)).any(|i| {
            matches!(&self.state[i], State::On(Act::Keys(k)) if k.len() == 1 && wheels.contains(&k[0])) && t - self.on_since[i] >= 0.2
        });
        let kept = Input { pull: self.pulls(input.pull), ..*input };
        let mut out = self.out(t, dt, &kept);
        if matches!(self.place.context, Context::Foot | Context::Eva) {
            let torch = out.keys.contains(&self.key_of("player/toggle_flashlight", "t"));
            let laser = out.keys.contains(&self.key_of("player/weapon_auxiliary_action", "u"));
            self.torch ^= torch && !self.torch_was.0;
            self.laser ^= laser && !self.torch_was.1;
            self.torch_was = (torch, laser);
        }
        // Options opens and closes the game's menu too: take up its controls, or give them back.
        let back = out.pad.buttons & x::BACK != 0;
        if back && !self.options_was && input.buttons & (buttons::bit("create") | buttons::bit("l1")) == 0 && self.sheet == Sheet::Main {
            self.esc_menu = !self.esc_menu;
        }
        self.options_was = back;
        // Any other Esc that goes out closes the menu this app opened.
        let esc = out.keys.contains(&key("esc").expect("known"));
        if esc && !self.esc_was && !self.state.iter().any(|s| matches!(s, State::On(Act::EscMenu))) {
            self.esc_menu = false;
        }
        self.esc_was = esc;
        // A screen's key going down opens it, or closes the one it opened.
        let pressed = self.state.iter().filter_map(|s| if let State::On(a) = s { Some(a) } else { None });
        let opening = pressed.chain(self.pulses.iter().map(|(_, a)| a)).find_map(|a| if let Act::Screen(k) = a { Some(k.clone()) } else { None });
        if let Some(k) = opening.as_ref().filter(|_| !self.screen_down) {
            self.screen = (self.screen.as_ref() != Some(k)).then(|| k.clone());
            self.regroup();
        }
        self.screen_down = opening.is_some();
        // No game for a while, back to the title screen say: its menu is gone too.
        if self.place.context == Context::Safe {
            self.screen = None;
            if t - *self.safe_since.get_or_insert(t) >= GONE {
                self.esc_menu = false;
            }
        } else {
            self.safe_since = None;
        }
        // Turning a load: R goes down as the layer opens, and nothing moves until the game has had it a moment.
        let turning = self.sheet == Sheet::Rotate && !self.off;
        if !turning {
            self.rotate_since = None;
        } else {
            self.rotate_since.get_or_insert(t);
        }
        let may_turn = self.rotate_since.is_some_and(|s| t - s >= ROTATE_LEAD);
        if turning && may_turn {
            let (dx, dy) = round_stick(input.sticks[2], input.sticks[3], self.stick_curve);
            let (x, y) = (self.mouse_rest.0 + dx * self.stick_speed * dt, self.mouse_rest.1 + dy * self.stick_speed * dt);
            self.mouse_rest = (x.fract(), y.fract());
            out.moved = (out.moved.0 + x.trunc() as i32, out.moved.1 + y.trunc() as i32);
        }
        match (finger, input.touch) {
            (Some((was, x0, y0)), Some((id, x, y))) if was == id && t >= self.still_until => {
                let (dx, dy) = (f32::from(x) - f32::from(x0), f32::from(y) - f32::from(y0));
                let pressed = held & buttons::bit("touchpad") != 0;
                // With a gun drawn the finger aims finely.
                if turning {
                    if may_turn {
                        let speed = self.touch_speed * self.pad_speed;
                        let (x, y) = (self.fine.0 + dx * speed, self.fine.1 + dy * speed);
                        self.fine = (x.fract(), y.fract());
                        out.moved = (out.moved.0 + x.trunc() as i32, out.moved.1 + y.trunc() as i32);
                    }
                } else if self.cursor() || self.place.tags.contains(&"weapon") || (self.place.tags.contains(&"tractor") && self.sheet == Sheet::Main) {
                    // In the inventory slow swipes move less, for the small things; fast ones as ever.
                    let fine = if self.place.context != Context::Bag { 1.0 } else if dx.hypot(dy) < 6.0 { 0.4 } else if dx.hypot(dy) < 18.0 { 0.7 } else { 1.0 };
                    let (x, y) = (self.fine.0 + dx * self.touch_speed * fine, self.fine.1 + dy * self.touch_speed * fine);
                    self.fine = (x.fract(), y.fract());
                    out.moved = (out.moved.0 + x.trunc() as i32, out.moved.1 + y.trunc() as i32);
                } else if !pressed && matches!(self.place.context, Context::Foot | Context::Eva) && !self.place.tags.contains(&"tractor") {
                    // A swipe up or down turns the wheel.
                    self.swipe += dy;
                    let steps = (self.swipe / SWIPE).trunc();
                    self.swipe -= steps * SWIPE;
                    out.wheel -= steps as i32;
                } else if self.limits(held) && dy.abs() > dx.abs() {
                    // In a ship it sets the speed limiter.
                    self.swipe += dy * self.play.limiter;
                    let steps = (self.swipe / SWIPE).trunc();
                    self.swipe -= steps * SWIPE;
                    self.limit_left -= steps as i32;
                }
            }
            (_, None) => self.swipe = 0.0,
            _ => {}
        }
        self.limit(t, &mut out);
        // Tilting the pad aims finely while L2 is held.
        let aims = !self.off && self.sheet == Sheet::Main && !self.cursor() && input.pull[0] > SIGHTS && !self.let_go[0]
            && (self.place.tags.contains(&"aiming") || self.play.gyro_turret && self.place.context == Context::Turret);
        let tilts = self.play.gyro > 0.0 && input.motion.is_some();
        let (right, down) = self.gyro.step(t, dt, input.motion.filter(|_| tilts), aims);
        // The game takes the stick from a gamepad and the tilt from a mouse, and the two at once make the aim
        // jump. Pushing the stick also shakes the pad. So one of them has the aim at a time.
        let mut waits = false;
        if aims && tilts {
            let pushed = round_stick(input.sticks[2], input.sticks[3], 1.0) != (0.0, 0.0);
            if !self.play.gyro_waits {
                let (dx, dy) = round_stick(input.sticks[2], input.sticks[3], self.look_curve);
                let (x, y) = (self.mouse_rest.0 + dx * self.look_speed * dt, self.mouse_rest.1 + dy * self.look_speed * dt);
                self.mouse_rest = (x.fract(), y.fract());
                out.moved = (out.moved.0 + x.trunc() as i32, out.moved.1 + y.trunc() as i32);
            } else if pushed {
                self.thumb_until = t + STICK_FIRST;
            }
            waits = t < self.thumb_until;
            if !waits {
                (out.pad.sticks[2], out.pad.sticks[3]) = (0, 0);
            }
        }
        if aims && !waits {
            let way = |n: usize| if self.play.invert[n] { -self.play.gyro } else { self.play.gyro };
            let (x, y) = (self.tilt.0 + right * way(0), self.tilt.1 + down * way(1));
            self.tilt = (x.fract(), y.fract());
            out.moved = (out.moved.0 + x.trunc() as i32, out.moved.1 + y.trunc() as i32);
        }
        let r = key("r").expect("known");
        if turning && !out.keys.contains(&r) {
            out.keys.insert(0, r);
        }
        self.see_out(t, &mut out, opening.as_deref().unwrap_or(&[]));
        out
    }

    /// Whether a swipe on the touchpad sets the ship's speed limiter now.
    fn limits(&self, held: Buttons) -> bool {
        let busy = buttons::bit("touchpad") | buttons::bit("l1") | buttons::bit("r1") | buttons::bit("mute");
        self.play.limiter > 0.0 && self.place.context == Context::Ship && self.sheet == Sheet::Main && held & busy == 0
    }

    /// The speed limiter's steps: Left Alt and the wheel. The wheel alone would change the gun group, and a key
    /// pressed meanwhile would be another one with Alt, so Alt goes up before that key goes down.
    fn limit(&mut self, t: f64, out: &mut Out) {
        let alt = key("lalt").expect("known");
        if self.place.context != Context::Ship || self.off {
            (self.limit_left, self.limit_alt) = (0, None);
            return;
        }
        if out.wheel != 0 {
            // Somebody else's step of the wheel: Alt goes up first, and the step goes out after it.
            if self.limit_alt.take().is_some() && !out.keys.contains(&alt) {
                self.fresh.0.retain(|(_, k)| *k != alt);
                self.wheel += std::mem::take(&mut out.wheel);
            }
            self.limit_left = 0;
            return;
        }
        let other = out.keys.iter().any(|k| *k != alt && !self.sent.0.contains(k)) || out.mouse & !self.sent.1 != 0;
        if other {
            if self.limit_alt.take().is_some() && !out.keys.contains(&alt) {
                self.fresh.0.retain(|(_, k)| *k != alt);
            }
            self.limit_left = 0;
            return;
        }
        if self.limit_left != 0 && self.limit_alt.is_none() {
            self.limit_alt = Some((t, t + ALT_LEAD + ALT_AFTER));
        }
        let Some((since, until)) = self.limit_alt else { return };
        if t >= until {
            self.limit_alt = None;
            return;
        }
        if !out.keys.contains(&alt) {
            out.keys.insert(0, alt);
        }
        if self.limit_left != 0 && t - since >= ALT_LEAD && t >= self.limit_next {
            let steps = self.limit_left.signum();
            self.limit_left -= steps;
            out.wheel += steps;
            self.limit_next = t + ALT_STEP;
            self.limit_alt = Some((since, t + ALT_AFTER));
            let before = self.limited.filter(|l| t - l.1 < 1.0).map_or(0, |l| l.0);
            self.limited = Some((before + steps, t));
            self.ticked = true;
        }
    }

    /// Nothing goes down for less than the game can see. The key that opens or closes a screen changes the
    /// situation itself, and would be up again after one turn of the loop: it lasts a whole tap.
    fn see_out(&mut self, t: f64, out: &mut Out, opening: &[Key]) {
        let esc = key("esc").expect("known");
        for k in out.keys.iter().filter(|k| !self.sent.0.contains(k)) {
            let least = if *k == esc || opening.contains(k) { PULSE } else { GLIMPSE };
            self.fresh.0.push((t + least, *k));
        }
        for m in [1, 2, 4].into_iter().filter(|m| out.mouse & !self.sent.1 & m != 0) {
            self.fresh.1.push((t + GLIMPSE, m));
        }
        self.fresh.0.retain(|(until, _)| t < *until);
        self.fresh.1.retain(|(until, _)| t < *until);
        for (_, k) in &self.fresh.0 {
            if !out.keys.contains(k) {
                out.keys.push(*k);
            }
        }
        out.mouse |= self.fresh.1.iter().fold(0, |a, (_, m)| a | m);
        self.sent = (out.keys.clone(), out.mouse);
    }

    /// Whether the finger on the touchpad is the mouse now: in the interaction menu (Use held), on a
    /// screen with a cursor, in the game's menu and in the keys layer.
    pub fn cursor(&self) -> bool {
        self.cursor_given(self.was)
    }

    fn cursor_given(&self, held: Buttons) -> bool {
        matches!(self.place.context, Context::Menu | Context::Bag | Context::Mobi | Context::Safe)
            || self.wheel_open
            || self.sheet == Sheet::Camera
            || self.screen.is_some()
            || held & buttons::bit("triangle") != 0
            || self.interacting()
    }

    /// Whether the touchpad is held for the interaction mode.
    pub fn interacting(&self) -> bool {
        self.latched || self.state.iter().any(|s| matches!(s, State::On(Act::Interact)))
    }

    pub fn frozen(&self) -> bool {
        self.frozen
    }

    /// Forgets a screen this app opened: the game has said it is closed.
    pub fn screen_closed(&mut self) {
        self.screen = None;
    }

    /// Whether L2 is held.
    pub fn aiming(&self) -> bool {
        self.was & buttons::bit("l2") != 0
    }

    pub fn touchpad_word(&self) -> &'static str {
        if self.off {
            "PAD OFF"
        } else if self.cursor() {
            "PAD: MOUSE"
        } else if self.limits(self.was) {
            "PAD: SPEED LIMIT"
        } else if !matches!(self.place.context, Context::Foot | Context::Eva) {
            "PAD: IDLE"
        } else if self.place.tags.contains(&"weapon") {
            "PAD: FINE AIM"
        } else if self.sheet == Sheet::Rotate {
            "PAD: ROTATE"
        } else if self.place.tags.contains(&"tractor") {
            "PAD: AIM"
        } else {
            "PAD: SCROLL"
        }
    }

    fn press(&mut self, t: f64, i: usize, held: Buttons) {
        // Triangle again lets go of the lock.
        if self.latched && buttons::named("triangle") == Some(i) {
            self.latched = false;
            self.state[i] = State::Spent;
            return;
        }
        // L1 and R1 meant together never go down at quite the same moment. If L1 was a touch earlier, it still
        // counts as the pair, and R1's own presses do not. L1 held for longer is a layer (or the zoom) with R1 in it.
        let (l1, r1) = (buttons::named("l1").expect("known"), buttons::named("r1").expect("known"));
        if i == l1 {
            self.l1_at = t;
        }
        if i == r1 && held & (1 << l1) != 0 && t - self.l1_at < TOGETHER && self.slots(l1, held).used & (1 << r1) != 0 {
            self.state[r1] = State::Spent;
            if self.chord[l1] & (1 << r1) == 0 {
                self.state[l1] = State::Idle;
                self.press(t, l1, held);
            }
            return;
        }
        if let State::Tapped { at } = self.state[i] {
            if t - at < self.double {
                let s = self.slots(i, self.chord[i]);
                if let Some(a) = s.double {
                    self.spend_others(i, s.used);
                    // A hold that comes quickly is wanted just as quickly the second time: braking in bursts.
                    if s.after.is_some() && s.hold.is_some() {
                        self.state[i] = State::Again { since: t };
                        return;
                    }
                    return self.start(i, a);
                }
            }
        }
        self.chord[i] = held;
        let s = self.slots(i, held);
        // Just after a layer opened or closed, a press is taken for a slip; reaching for a layer is not one, and
        // Mute with R1 in one go is how a voice command is asked for.
        if t < self.guard_until && ![&s.single, &s.hold].iter().any(|a| matches!(a, Some(Act::Layer(_) | Act::Voice | Act::Helper | Act::Clip))) {
            self.state[i] = State::Spent;
            return;
        }
        let double = s.double.is_some() && !s.also;
        let a = self.single(i, &s);
        // In a layer the same button twice in a hurry counts once; clicking and scrolling excepted.
        let layered = self.sheet != Sheet::Main || matches!(self.place.context, Context::Bag | Context::Mobi | Context::Menu);
        if layered && !double && !s.also && matches!(a, Act::Keys(_) | Act::Pad(_) | Act::Screen(_) | Act::ShiftClick | Act::Direct(..)) && self.taps[i].is_some_and(|at| t - at < REPEAT) {
            self.state[i] = State::Spent;
            return;
        }
        self.spend_others(i, s.used);
        if s.also && self.taps[i].is_some_and(|at| t - at < self.double + PULSE) {
            if let Some(extra) = s.double.clone() {
                self.pulse(t, extra);
            }
        }
        self.taps[i] = Some(t);
        if s.hold.is_some() || double {
            self.state[i] = State::Waiting { since: t };
        } else {
            self.start(i, a);
        }
    }

    /// A combination takes its other buttons' actions back, but for L1, which the game may use with it.
    fn spend_others(&mut self, i: usize, used: Buttons) {
        for j in buttons::each(used & !(1 << i) & !buttons::bit("l1")) {
            if !matches!(self.state[j], State::Idle) {
                self.state[j] = State::Spent;
            }
        }
    }

    /// The pad as it is, when the app is off.
    fn plain(&self, input: &Input) -> Out {
        let mut pad = XPad { buttons: 0, l2: input.pull[0], r2: input.pull[1], sticks: [0; 4] };
        for i in buttons::each(input.buttons) {
            if let Act::Pad(b) = same(i) {
                pad.buttons |= b;
            }
            match buttons::NAMES[i].0 {
                "create" => pad.buttons |= x::BACK,
                "options" => pad.buttons |= x::START,
                "ps" => pad.buttons |= x::GUIDE,
                _ => {}
            }
        }
        let [lx, ly, rx, ry] = input.sticks;
        pad.sticks = [stick(lx), stick(255 - ly), stick(rx), stick(255 - ry)];
        Out { pad, ..Out::default() }
    }

    fn out(&mut self, t: f64, dt: f32, input: &Input) -> Out {
        let mut out = Out::default();
        self.pulses.retain(|(until, _)| t < *until);
        let held_on = self.state.iter().filter_map(|s| if let State::On(a) = s { Some(a) } else { None });
        for a in held_on.chain(self.pulses.iter().map(|(_, a)| a)) {
            match a {
                Act::Pad(b) => out.pad.buttons |= b,
                Act::Interact => out.keys.push(self.use_key()),
                Act::EscMenu => {
                    self.esc_menu = true;
                    out.keys.push(key("esc").expect("known"));
                }
                Act::ChatEnter => out.keys.push(key("enter").expect("known")),
                Act::Keys(k) | Act::Screen(k) => out.keys.extend(k.iter().copied().filter(|k| !out.keys.contains(k)).collect::<Vec<_>>()),
                Act::Mouse(m) => out.mouse |= m,
                Act::FireMode => out.pad.buttons |= x::UP,
                Act::FireKey => out.keys.push(key("b").expect("known")),
                _ => {}
            }
        }
        if self.latched {
            let f = self.use_key();
            if !out.keys.contains(&f) {
                out.keys.push(f);
            }
        }
        // A held scroll button keeps scrolling.
        if let Some(w) = self.state.iter().find_map(|s| if let State::On(Act::Wheel(w)) = s { Some(*w) } else { None }) {
            if t >= self.wheel_next {
                self.wheel += w;
                self.wheel_next = t + 0.12;
            }
        }
        // The camera's zoom goes by how deep the trigger is.
        if self.sheet == Sheet::Camera {
            let steps = self.pull_wheel(t, input.pull[0], input.pull[1]);
            self.wheel += steps;
        }
        let zooming = self.sheet == Sheet::Camera && (self.wheel != 0 || input.pull[0].max(input.pull[1]) > 30 || self.state.iter().any(|s| matches!(s, State::On(Act::Wheel(_)))));
        if zooming {
            let since = self.zoom.map_or(t, |z| z.0);
            self.zoom = Some((since, t + 0.2));
        } else if self.sheet != Sheet::Camera || self.zoom.is_some_and(|z| t >= z.1) {
            self.zoom = None;
        }
        if let Some((since, _)) = self.zoom {
            out.keys.push(key("f4").expect("known"));
            if t - since >= 0.04 {
                out.wheel = std::mem::take(&mut self.wheel);
            }
        } else {
            out.wheel = std::mem::take(&mut self.wheel);
        }
        // Shift and click in their own time, however short the press.
        let shift = self.state.iter().any(|s| matches!(s, State::On(Act::ShiftClick))) || self.pulses.iter().any(|(_, a)| *a == Act::ShiftClick);
        if shift && self.shift_since.is_none() {
            self.shift_since = Some(t);
        }
        if let Some(since) = self.shift_since {
            if shift || t - since < SHIFT_ALL {
                out.keys.push(key("lshift").expect("known"));
                if t - since >= SHIFT_LEAD && t - since < SHIFT_UP {
                    out.mouse |= 1;
                }
            } else {
                self.shift_since = None;
            }
        }

        let [lx, ly, rx, ry] = input.sticks;
        out.pad.sticks = [stick(lx), stick(255 - ly), stick(rx), stick(255 - ry)];
        out.pad.l2 = input.pull[0];
        out.pad.r2 = input.pull[1];
        // Driving: all the throttle by the wall at about half way; past the click, boost too.
        let driving = self.place.context == Context::Car;
        self.kickdown = driving && if self.kickdown { input.pull[1] > 175 } else { input.pull[1] >= KICKDOWN };
        for (k, pull) in input.pull.into_iter().enumerate() {
            let point = if k == 1 { self.place.r2_point } else { None };
            let (on, off) = point.map_or((48, 32), |p| (p, p.saturating_sub(25)));
            self.triggers[k] = if self.triggers[k] { pull > off } else { pull > on };
        }
        if self.place.r2_point.is_some() {
            out.pad.r2 = if self.triggers[1] { 255 } else { 0 };
        }
        // With these in hand the triggers are clicks (the table's rows), so the game gets no trigger on top.
        if ["item", "grenade", "pen"].iter().any(|t| self.place.tags.contains(t)) {
            (out.pad.l2, out.pad.r2) = (0, 0);
        }
        // The medical gun's R2 is the left click; L2 stays the game's.
        if self.place.tags.contains(&"medical") {
            out.pad.r2 = 0;
        }
        // The tractor's triggers are the wheel, faster the deeper they are pulled: distance, or roll while turning.
        if self.place.tags.contains(&"tractor") && matches!(self.sheet, Sheet::Main | Sheet::Rotate) && !self.using() {
            out.wheel += self.pull_wheel(t, input.pull[0], input.pull[1]);
            (out.pad.l2, out.pad.r2) = (0, 0);
        }
        if self.sheet == Sheet::Rotate {
            (out.pad.sticks[2], out.pad.sticks[3]) = (0, 0);
        }
        let mut mouse_stick = self.wheel_open;
        if self.using() && self.place.context != Context::Car {
            // Sights held since before stay up; only a trigger pulled in here scrolls.
            let [down, up] = std::array::from_fn(|n| if self.early[n] { 0 } else { input.pull[n] });
            (out.pad.l2, out.pad.r2) = (if self.early[0] { out.pad.l2 } else { 0 }, 0);
            out.wheel += self.pull_wheel(t, down, up);
            let v = (f32::from(input.sticks[3]) - 128.0) / 127.0;
            (out.pad.sticks[2], out.pad.sticks[3]) = (0, 0);
            if v.abs() < 0.3 {
                self.scroll_next = t;
            } else if t >= self.scroll_next {
                out.wheel += if v < 0.0 { 1 } else { -1 };
                self.scroll_next = t + 0.3 - 0.2 * f64::from((v.abs() - 0.3) / 0.7);
            }
        }
        if self.sheet == Sheet::Camera {
            let off = |v: u8| (i32::from(v) - 128).abs() > 30;
            if self.zoom.is_some() {
                (out.pad.sticks[2], out.pad.sticks[3]) = (0, 0);
            } else if off(input.sticks[2]) || off(input.sticks[3]) {
                out.keys.push(key("z").expect("known"));
            }
        }
        if self.sheet == Sheet::AdvCam {
            // F4 stays down for the whole panel, and the sticks are the panel's.
            out.keys.insert(0, key("f4").expect("known"));
            out.pad.sticks = [0; 4];
        }
        match (self.sheet, self.place.context) {
            (Sheet::Comms | Sheet::Camera | Sheet::Ps | Sheet::AdvCam | Sheet::Rotate, _) => {
                // The triggers scroll (from the table's rows), so the game does not get them.
                (out.pad.l2, out.pad.r2) = (0, 0);
                            }
            (_, Context::Car) => {
                // The game drives by the left stick up and down: the triggers push it, by how far they are pulled.
                // Its own triggers and keys stay out of it.
                let throttle = (i32::from(input.pull[1]) * 255 / i32::from(FULL)).min(255);
                out.pad.sticks[1] = ((throttle - i32::from(input.pull[0])) * 32767 / 255) as i16;
                if self.kickdown && !self.using() {
                    out.keys.push(key("lshift").expect("known"));
                }
                (out.pad.l2, out.pad.r2) = (0, 0);
                mouse_stick = true;
            }
            (_, Context::Menu | Context::Mobi) => {
                out.wheel += self.pull_wheel(t, out.pad.l2, out.pad.r2);
                (out.pad.l2, out.pad.r2) = (0, 0);
                mouse_stick = true;
            }
            (_, Context::Bag) => {
                // The triggers scroll, faster the deeper they are pulled.
                let (down, up) = (out.pad.l2, out.pad.r2);
                let pull = up.max(down);
                if pull <= 30 {
                    self.scroll_next = t;
                } else if t >= self.scroll_next {
                    out.wheel += if up >= down { 1 } else { -1 };
                    self.scroll_next = t + 0.3 - 0.25 * f64::from(pull - 30) / 225.0;
                }
                (out.pad.l2, out.pad.r2) = (0, 0);
                mouse_stick = true;
            }
            _ => {}
        }
        if self.frozen {
            out.pad.sticks = [0; 4];
        }
        // In a ship the game has next and previous weapon group on the pad's right trigger too, so
        // firing there is the left click alone.
        let flying = matches!(self.place.context, Context::Ship | Context::Turret) && !["mining", "salvage", "scanning"].iter().any(|t| self.place.tags.contains(t));
        if flying && out.pad.r2 > 0 {
            out.pad.r2 = 0;
            if self.triggers[1] {
                out.mouse |= 1;
            }
        }
        if mouse_stick {
            // As the mouse alone: the game's own stick steps about, the mouse looks freely.
            (out.pad.sticks[2], out.pad.sticks[3]) = (0, 0);
            let (dx, dy) = round_stick(input.sticks[2], input.sticks[3], self.look_curve);
            let (x, y) = (self.mouse_rest.0 + dx * self.look_speed * dt, self.mouse_rest.1 + dy * self.look_speed * dt);
            out.moved = (out.moved.0 + x.trunc() as i32, out.moved.1 + y.trunc() as i32);
            self.mouse_rest = (x.fract(), y.fract());
        }
        out
    }
}
