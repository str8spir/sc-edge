//! The HUD as a SteamVR overlay: a picture SteamVR lays over whatever runs in it.
//! Nothing goes into the game. It needs the game to run through SteamVR, and openvr_api.dll beside the app.

use super::{gaze::{both, Eye}, mirror, stage::Next, texture::Textures, visor, Headset, Options};
use std::ffi::{c_char, c_void, CStr};
use std::time::{Duration, Instant};
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

type Init = unsafe extern "C" fn(*mut i32, i32, *const c_char) -> isize;
type Shutdown = unsafe extern "C" fn();
type Interface = unsafe extern "C" fn(*const c_char, *mut i32) -> *const usize;

struct Api {
    init: Init,
    shutdown: Shutdown,
    interface: Interface,
}

// Places in IVROverlay_029's table of functions, as openvr_capi.h lists them.
const CREATE: usize = 1;
const DESTROY: usize = 3;
const SORT_ORDER: usize = 20;
const WIDTH: usize = 22;
const CURVE: usize = 24;
const ON_DEVICE: usize = 35;
const SHOW: usize = 43;
const HIDE: usize = 44;
const POLL: usize = 49;
const TEXTURE: usize = 61;
const RAW: usize = 63;
// In IVRSystem_026's table: the graphics card the headset hangs on.
const CARD: usize = 8;
// There too: how far each eye sees, how its screen is turned, and where in its picture it looks.
const REACH: usize = 2;
const TURN: usize = 5;
const GAZE: usize = 35;

const APP_OVERLAY: i32 = 2;
const APP_BACKGROUND: i32 = 3;
const QUIT: u32 = 700;

unsafe fn load() -> Option<Api> {
    let here = crate::home::openvr(&crate::home::Home::find())?;
    let name: Vec<u16> = here.to_string_lossy().encode_utf16().chain(Some(0)).collect();
    let dll = LoadLibraryW(name.as_ptr());
    if dll.is_null() {
        return None;
    }
    Some(Api {
        init: std::mem::transmute::<_, Init>(GetProcAddress(dll, c"VR_InitInternal2".as_ptr().cast())?),
        shutdown: std::mem::transmute::<_, Shutdown>(GetProcAddress(dll, c"VR_ShutdownInternal".as_ptr().cast())?),
        interface: std::mem::transmute::<_, Interface>(GetProcAddress(dll, c"VR_GetGenericInterface".as_ptr().cast())?),
    })
}

macro_rules! call {
    ($table:expr, $at:expr, fn($($t:ty),*) -> $r:ty, $($a:expr),*) => {
        std::mem::transmute::<usize, unsafe extern "system" fn($($t),*) -> $r>(*$table.add($at))($($a),*)
    };
}

/// openvr_capi.h's Texture_t; the kind and the colours are left at 0, Direct3D and "as the format says".
#[repr(C)]
struct Texture {
    handle: *mut c_void,
    kind: i32,
    colours: i32,
}

/// The number of the graphics card the headset hangs on.
unsafe fn card(api: &Api) -> Option<u32> {
    let mut error = 0;
    let table = (api.interface)(c"FnTable:IVRSystem_026".as_ptr(), &mut error);
    if error != 0 || table.is_null() {
        return None;
    }
    let mut n = -1i32;
    call!(table, CARD, fn(*mut i32) -> (), &mut n);
    u32::try_from(n).ok()
}

/// openvr_capi.h's HmdMatrix34_t.
#[repr(C)]
struct Turn([f32; 12]);

/// Both eyes as the headset has them now. They change as you set the distance between its lenses.
unsafe fn eyes(system: *const usize) -> [Eye; 2] {
    [0, 1].map(|n| {
        let [mut left, mut right, mut top, mut bottom] = [0.0f32; 4];
        call!(system, REACH, fn(i32, *mut f32, *mut f32, *mut f32, *mut f32) -> (), n, &mut left, &mut right, &mut top, &mut bottom);
        Eye { reach: [left, right, top, bottom], turn: call!(system, TURN, fn(i32) -> Turn, n).0 }
    })
}

/// Where you look, in degrees to the right and up, if the headset tracks your eyes.
unsafe fn gaze(system: *const usize, eyes: &[Eye; 2]) -> Option<[f32; 2]> {
    let mut at = [[0.0f32; 2]; 2];
    let [left, right] = &mut at;
    let there = call!(system, GAZE, fn(*mut [f32; 2], *mut [f32; 2]) -> u8, left, right) != 0;
    there.then(|| both(eyes, at))
}

/// Where the overlay goes, as SteamVR takes it: three rows of a turn and a shift, seen from the head.
/// It leans back to face the eyes, and grows upwards, so the strip stays put when a box comes up over it.
fn pose(o: Options, above: f32) -> [f32; 12] {
    let lean = (o.below / o.distance).atan();
    let (s, c) = lean.sin_cos();
    [1.0, 0.0, 0.0, 0.0, 0.0, c, s, -o.below + c * above, 0.0, -s, c, -o.distance - s * above]
}

/// One stay in SteamVR, until it closes, fails or is switched off.
unsafe fn session(api: &Api, headset: &Headset, say: &dyn Fn(&str)) -> Result<(), String> {
    let mut error = 0;
    (api.init)(&mut error, APP_OVERLAY, c"".as_ptr());
    if error != 0 {
        return Err(format!("SteamVR refused the overlay (error {error})"));
    }
    let table = (api.interface)(c"FnTable:IVROverlay_029".as_ptr(), &mut error);
    if error != 0 || table.is_null() {
        (api.shutdown)();
        return Err("this SteamVR is too old or too new for the overlay".into());
    }
    let mut handle = 0u64;
    let key: &CStr = c"sc-edge.hud";
    let e = call!(table, CREATE, fn(*const c_char, *const c_char, *mut u64) -> i32, key.as_ptr(), c"Star Citizen Edge HUD".as_ptr(), &mut handle);
    if e != 0 {
        (api.shutdown)();
        return Err(format!("the overlay could not be made (error {e})"));
    }
    call!(table, SORT_ORDER, fn(u64, u32) -> i32, handle, 100);
    headset.lock().steamvr_state = super::steam_shows().into();
    say("Headset: the HUD is ready in SteamVR.");
    let (mut seen, mut placed) = (u64::MAX, None);
    let mut size = (1.0f32, 0usize, 0usize, 1usize, false);
    let mut sent = Instant::now();
    let mut told = false;
    let system = (api.interface)(c"FnTable:IVRSystem_026".as_ptr(), &mut error);
    let system = if error == 0 { system } else { std::ptr::null() };
    // For the clips: the headset's finished picture. A SteamVR without it has the HUD all the same.
    let compositor = (api.interface)(c"FnTable:IVRCompositor_029".as_ptr(), &mut error);
    if error == 0 && !compositor.is_null() {
        mirror::open(compositor, card(api));
    }
    let mut lenses: Option<([Eye; 2], Instant)> = None;
    let mut told_eyes: Vec<&str> = Vec::new();
    let mut textures = match Textures::new(card(api)) {
        Ok(t) => Some(t),
        Err(e) => {
            say(&format!("Headset: no texture for the HUD ({e}), so it may flicker."));
            None
        }
    };
    loop {
        let mut event = [0u32; 16];
        while call!(table, POLL, fn(u64, *mut u32, u32) -> bool, handle, event.as_mut_ptr(), std::mem::size_of_val(&event) as u32) {
            if event[0] == QUIT {
                call!(table, DESTROY, fn(u64) -> i32, handle);
                mirror::close();
                (api.shutdown)();
                return Ok(());
            }
        }
        let wants_eyes = headset.lock().stage.wants_eyes();
        if !system.is_null() && lenses.is_none_or(|l| l.1.elapsed() >= Duration::from_secs(2)) {
            let now = eyes(system);
            lenses = Some((now, Instant::now()));
            let set = headset.lock().stage.now();
            mirror::told(Some(now), if set.on { [set.side, set.up] } else { [0.0; 2] });
        }
        let at = lenses.filter(|_| wants_eyes).and_then(|l| gaze(system, &l.0));
        let (options, new): (Options, Option<Next>) = {
            let mut s = headset.lock();
            if wants_eyes {
                s.stage.eyes(at);
                let word = s.stage.seen().word();
                // Each once: it comes and goes with the headset on your head.
                if !told_eyes.contains(&word) {
                    told_eyes.push(word);
                    say(&format!("Headset: eye tracking: {word}."));
                }
            }
            let options = Options { visor: s.stage.now(), ..s.options };
            let n = s.stage.version(Instant::now());
            // Not more than thirty pictures a second.
            let new = (n != seen && sent.elapsed() >= Duration::from_millis(33)).then(|| {
                seen = n;
                s.stage.steady()
            });
            (options, new)
        };
        if !options.steamvr {
            call!(table, DESTROY, fn(u64) -> i32, handle);
            mirror::close();
            (api.shutdown)();
            return Ok(());
        }
        let mut picture = None;
        // The headset itself bends the visor; the picture is only a little taller at its sides.
        if let Some(f) = new.map(|n| n.frame(|v| 0.05 + 0.12 * (1.0 - v.curve))) {
            headset.lock().stage.placed(f.places);
            match f.picture {
                Some(p) => {
                    size = (f.full, p.w, p.h, f.base, f.visor);
                    picture = Some(p);
                }
                None => {
                    call!(table, HIDE, fn(u64) -> i32, handle);
                }
            }
        }
        // Set before the picture is shown, so that it never appears in the old place.
        let (full, w, h, base, wraps) = size;
        let metre = options.width / full.max(1.0);
        let above = (h as f32 - if base == 0 { h } else { base } as f32) * metre / 2.0;
        let now = if wraps {
            let (wide, curve) = visor::size(&options.visor);
            (visor::around(&options.visor), wide, curve)
        } else {
            (pose(options, above), w.max(1) as f32 * metre, 0.0)
        };
        // Not before the first picture: there is nothing to place yet.
        if h > 0 && placed != Some(now) {
            call!(table, ON_DEVICE, fn(u64, u32, *const [f32; 12]) -> i32, handle, 0, &now.0);
            call!(table, WIDTH, fn(u64, f32) -> i32, handle, now.1);
            call!(table, CURVE, fn(u64, f32) -> i32, handle, now.2);
            placed = Some(now);
        }
        if let Some(mut p) = picture {
            let mut done = false;
            if let Some(t) = &mut textures {
                let e = match t.take(&p) {
                    Ok(handle_of) => {
                        let texture = Texture { handle: handle_of, kind: 0, colours: 0 };
                        call!(table, TEXTURE, fn(u64, *const Texture) -> i32, handle, &texture)
                    }
                    Err(e) => e.code().0,
                };
                done = e == 0;
                if !done {
                    say(&format!("Headset: SteamVR did not take the HUD as a texture (error {e}), so it may flicker."));
                    textures = None;
                }
            }
            let e = if done { 0 } else { call!(table, RAW, fn(u64, *mut c_void, u32, u32, u32) -> i32, handle, p.rgba.as_mut_ptr().cast(), p.w as u32, p.h as u32, 4) };
            if e != 0 && !told {
                say(&format!("Headset: SteamVR did not take the picture (error {e})."));
                headset.lock().steamvr_state = format!("SteamVR did not take the picture (error {e})");
                told = true;
            }
            call!(table, SHOW, fn(u64) -> i32, handle);
            sent = Instant::now();
        }
        std::thread::sleep(Duration::from_millis(11));
    }
}

pub fn run(headset: Headset, say: &dyn Fn(&str)) {
    // SAFETY: the library's own functions, called on this one thread as openvr_capi.h declares them.
    unsafe {
        let Some(api) = load() else {
            headset.lock().steamvr_state = "openvr_api.dll could not be put into your SC Edge folder".into();
            say("Headset: openvr_api.dll could not be loaded, so no HUD through SteamVR.");
            return;
        };
        let mut last = String::new();
        let mut waited = Duration::from_secs(5);
        loop {
            if !headset.lock().options.steamvr {
                headset.lock().steamvr_state = "off".into();
                waited = Duration::from_secs(5);
            } else if waited >= Duration::from_secs(5) {
                waited = Duration::ZERO;
                // Asks whether SteamVR runs without starting it.
                let mut error = 0;
                (api.init)(&mut error, APP_BACKGROUND, c"".as_ptr());
                if error == 0 {
                    (api.shutdown)();
                    if let Err(e) = session(&api, &headset, say) {
                        headset.lock().steamvr_state = e.clone();
                        if e != last {
                            say(&format!("Headset: {e}."));
                            last = e;
                        }
                    }
                } else {
                    headset.lock().steamvr_state = "waiting for SteamVR".into();
                }
            }
            std::thread::sleep(Duration::from_millis(200));
            waited += Duration::from_millis(200);
        }
    }
}
