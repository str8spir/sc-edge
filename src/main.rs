// One program with windows of its own: no black window beside it.
#![windows_subsystem = "windows"]

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use sc_edge::dbox::{self, server::Said};
use sc_edge::draw::{self, Fonts, Shown};
use sc_edge::headset::{from_settings::Link, Headset};
use sc_edge::engine::{Engine, Output, Strengths};
use sc_edge::gamelog::{self, Held, Tail};
use sc_edge::hud::Hud;
use sc_edge::pad::{Input, Pad, Reach};
use sc_edge::steady;
use sc_edge::map::{self, Mapper};
use sc_edge::look::{self, Look};
use sc_edge::home::Home;
use sc_edge::journal::Journal as Notes;
use sc_edge::settings::Settings;
use sc_edge::beep::{Do, Note};
use sc_edge::voice::commands::Want;
use sc_edge::{desk, extras, fetch, headset, home, live, panel, tray};
use sc_edge::{buttons, config, context, demo, hud, overlay, rebinds, snapshot, testing};
use sc_telemetry_client::{stream, ConnectionStatus, Passphrase};

static STOP: AtomicBool = AtomicBool::new(false);
static STOPPED: AtomicBool = AtomicBool::new(false);

/// What the log's thread knows.
struct Log {
    held: Held,
    found: bool,
    clear: bool,
    /// What the game told since the last look.
    told: Vec<sc_edge::news::Heard>,
}

/// The switch for a start asked for in the settings window, which then opens again.
const WINDOW: &str = "--window";

/// How a run ended: for good, or to start again with these switches.
enum End {
    Quit,
    Again(Vec<&'static str>),
}

fn main() {
    #[cfg(windows)]
    if desk::has("--probe") {
        // A copy of this program that HidHide does not let through: can it still open a Sony pad?
        let seen = sc_edge::pad::real::Finder::new().map(|mut f| (f.sees(), f.find(Reach::Before, |_| {}).is_some()));
        std::process::exit(match seen { Ok((_, true)) => 10, Ok((true, false)) => 12, Ok(_) => 0, Err(_) => 11 });
    }
    let home = Home::find();
    if desk::has("--restore") {
        if let Err(e) = give_back(&home, |_| {}) {
            desk::tell(&e);
        }
        return;
    }
    if desk::has(sc_edge::clips::TRY) {
        sc_edge::clips::trial(&home);
        return;
    }
    // Two copies fight over the pad and the game's feed, and the older one wins without a word.
    #[cfg(windows)]
    if !alone() {
        return;
    }
    let mut woken = false;
    if desk::has(desk::WAIT) {
        match tray::wait() {
            tray::Woken::Game => woken = true,
            tray::Woken::Hand => {}
            tray::Woken::Quit => return,
        }
    }
    match run(&home, woken) {
        Ok(End::Quit) => {}
        Ok(End::Again(switches)) => desk::again(&switches),
        Err(e) => {
            // Nothing sends the buttons now, so the Edge must not stay hidden from a restart before.
            let _ = give_back(&home, |_| {});
            desk::tell(&e);
            std::process::exit(1);
        }
    }
}

/// Whether this is the only copy. A waiting one is told to go on instead; one that is just ending gets a moment for
/// it, and longer when it started this one.
#[cfg(windows)]
fn alone() -> bool {
    let after = desk::has(desk::AFTER);
    let until = Instant::now() + Duration::from_secs(if after { sc_edge::clips::FINISH + 15 } else { 3 });
    loop {
        if sc_edge::win::only_one() {
            return true;
        }
        if !after && tray::wake() {
            return false;
        }
        if Instant::now() >= until {
            desk::tell("SC Edge is already running. Its icon is by the clock.");
            return false;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// A run that was cut off may have left the pad hidden, also one of another version in a folder beside this one:
/// its note is there, and this program is not yet let through to see the pad.
fn give_back(home: &Home, say: impl Fn(&str)) -> Result<(), String> {
    #[cfg(windows)]
    for note in std::iter::once(home.hidden()).chain(beside(&home.program).into_iter().map(|f| f.join("hidden-pad.txt"))) {
        match sc_edge::win::Hider::restore(&note) {
            Ok(true) => say("The Edge was still hidden from an earlier run; it is shown again."),
            Ok(false) => {}
            Err(e) => return Err(format!("An earlier run left the Edge hidden and it could not be undone: {e}.")),
        }
    }
    let _ = (home, say);
    Ok(())
}

/// `woken`: started by the game's start, so it goes back to waiting when the game has ended.
fn run(home: &Home, woken: bool) -> Result<End, String> {
    let demo = desk::has("--demo");
    let (dir, user) = (home.program.clone(), home.user.clone());
    std::fs::create_dir_all(&user).map_err(|e| format!("{} cannot be made: {e}", user.display()))?;
    let taken = home.take_over();
    let mut c = config::load(&home.config())?;
    let notes = home.new_log().map_or_else(|_| Notes::default(), |(path, file)| Notes::to(path, file));
    notes.catch_faults();
    notes.say(&format!("SC Edge {} - unofficial, not endorsed or supported by RSI or Cloud Imperium Games.", env!("CARGO_PKG_VERSION")));
    notes.say(&format!("Your folder: {}", user.display()));
    if let Some(from) = taken {
        notes.say(&format!("Your passphrase and settings were taken over from {}", from.display()));
    }
    if woken {
        notes.say("Woken by the game's start.");
    }
    #[cfg(windows)]
    if !demo && c.dbox && std::net::TcpListener::bind(("127.0.0.1", c.dbox_port)).is_err() {
        return Err(format!("Another program holds port {}, where the game's D-BOX feed arrives. Close it, or an older SC Edge that still runs.", c.dbox_port));
    }

    let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build().map_err(|e| e.to_string())?;
    let (mut game, mut direct) = (None, None);
    if !demo {
        // Without it the buttons and the HUD run; the settings window's first page asks for it.
        let passphrase = Some(c.passphrase.trim()).filter(|p| !p.is_empty()).and_then(|p| Passphrase::parse(p).map_err(|e| notes.say(&format!("The passphrase is not usable: {e}"))).ok());
        if let Some(passphrase) = passphrase {
            let (senders, receivers) = stream::channels();
            let _inside = runtime.enter();
            let task = stream::spawn(stream::Dial { addr: c.address.clone(), passphrase, after_rejection: false, fast_until: None }, senders);
            direct = Some(sc_edge::direct::Service::new(receivers.channel.clone(), receivers.actions.clone(), runtime.handle().clone()));
            game = Some((receivers, task));
        }
    }

    if let Err(e) = look::set_up(&user) {
        notes.say(&format!("The sc-user folder could not be made: {e}"));
    }
    // What you set in the settings window: it wins over sc-edge.toml, and carries over into new versions.
    let settings = Settings::open(&home::pages(&dir), &user.join("settings"), |e| notes.say(&e));
    older(&settings, &c);
    take_up(&mut c, &settings);
    // The copy that started this one left the Edge hidden, for the game not to take it in between. One that sends no
    // buttons, or hides nothing, gives it back: the game would have no controller at all.
    if desk::has(desk::AFTER) && home.hidden().is_file() && (demo || c.controls && c.hide_pad) {
        notes.say("The Edge was kept hidden over the restart.");
    } else if let Err(e) = give_back(home, |s| notes.say(s)) {
        notes.say(&format!("WARNING: {e}"));
    }
    // The game's D-BOX feed. The game looks for it as it starts.
    let (feed_say, feed) = std::sync::mpsc::channel::<Said>();
    let mut feeding = None::<dbox::server::Recorder>;
    if !demo && c.dbox {
        let folders = [user.join("dbox"), dir.join("..").join("..").join("dbox").join("certs")];
        match dbox::server::certs(&folders) {
            None => notes.say("D-BOX: no certificate found (see README.md); shot and hit feels are guessed as before."),
            Some(pair) => {
                let _inside = runtime.enter();
                match dbox::server::start(c.dbox_port, pair, feed_say) {
                    Ok((at, feed)) => {
                        notes.say(&format!("D-BOX: listening on {at}. Start the game after this."));
                        feeding = Some(feed);
                    }
                    Err(e) => notes.say(&format!("D-BOX: {e}")),
                }
            }
        }
    }
    let mut reader = dbox::Reader::default();
    let (mut fed_at, mut seen_shots, mut seen_beams) = (None::<Instant>, 0u32, false);

    let log = Arc::new(Mutex::new(Log { held: Held::empty(), found: false, clear: false, told: Vec::new() }));
    if !demo && c.held_item {
        let (log, notes, set) = (log.clone(), notes.clone(), c.game_log.clone());
        std::thread::spawn(move || follow(&log, &notes, &set));
    }
    // Where you bound your own keys in the game.
    let yours = the_log(&c).and_then(|p| rebinds::file(&p));
    match &yours {
        Some(f) if f.is_file() => notes.say(&format!("Your key bindings are read from {}", f.display())),
        _ => notes.say("The game's actionmaps.xml was not found: the built-in keys are sent."),
    }
    let mut mapper = Mapper::new(Vec::new());
    let mut scan = settings.flag("ideas.scan");
    match load_controls(&dir, &user, scan) {
        Ok(found) => found.put(&mut mapper),
        // A broken file of yours must not stop the app: the built-in table then.
        Err(e) => {
            notes.say(&format!("WARNING: {e}. The built-in buttons are used until that is mended."));
            mapper.binds = map::read(map::OWN)?;
        }
    }
    follow_yours(&mut mapper, &yours, &notes);
    let mut changed = stamps(&dir, &user, &yours);
    let mut checked = Instant::now();
    mapper.touch_speed = c.touchpad.min(400) as f32 / 100.0;
    mapper.play = play_from(&settings);
    let (mut commands_at, mut told_direct) = (f64::MIN, usize::MAX);
    // The situation the design follows: screens over it keep the one they opened in.
    let mut design_at = None::<&str>;
    let (mut bag_left, mut circle_since): (u32, Option<f64>) = (0, None);
    let (mut bag_last, mut bag_taken, mut opener) = (0u32, 0u32, f64::MIN);
    let mut hud = Hud::default();
    let mut item_pill = sc_edge::hud::ItemPill::default();
    // The fire mode each weapon is taken to be in, by its number.
    let (mut modes, mut era) = (std::collections::HashMap::<u64, u8>::new(), 0);
    let mut seat = context::Seat::default();
    let (mut seated, mut hurt) = (sc_edge::moments::Seat::default(), sc_edge::moments::Hurt::default());
    let mut drive = sc_edge::drive::Drive::default();
    let mut told_drive = None;
    let mut pads = Pads::new()?;
    #[cfg_attr(not(windows), allow(unused_mut))]
    let mut refused = None::<String>;
    // The app's buttons start once there is an Edge to hide.
    #[cfg(windows)]
    let (mut out, mut wanted) = (None::<Controls>, c.controls && !demo);
    let mut fonts = Fonts::load()?;
    fonts.look = Look::load(&user, |e| notes.say(&e)).unwrap_or_else(|e| {
        notes.say(&format!("WARNING: {e}"));
        Look::default()
    });
    let base_scale = overlay::scale(draw::WIDTH);
    let mut window_scale = base_scale * fonts.look.scale();
    let (mut finger, mut peek_until) = (None::<f64>, f64::MIN);
    // The HUD in one piece, or in its parts.
    let windows: [Shown; 4] = Default::default();
    if c.display != "off" {
        // Where you put the boxes, beside the versions' folders like the rest of yours.
        let layout = user.join("layout.txt");
        if !layout.exists() {
            let _ = std::fs::copy(dir.join("sc-layout.txt"), &layout);
        }
        overlay::keep_in(layout);
        for (slot, shown) in overlay::HUD.into_iter().zip(&windows) {
            overlay::start(slot, &c.display, shown.clone());
        }
    }
    let popup_box: Shown = Arc::default();
    if c.display != "off" {
        overlay::start(overlay::POPUPS, "popups", popup_box.clone());
    }
    let popups = sc_edge::popups::Popups::start(popup_box);
    // What was last sent there, and since when the settings window's try is running.
    let (mut told_popups, mut try_popups, mut try_moments) = (None, None::<Instant>, None::<Instant>);
    let mut told_pull = 0;
    let talk: Shown = Arc::default();
    let (presses_box, alert_box, keys_box): (Shown, Shown, Shown) = Default::default();
    if c.display != "off" {
        overlay::start(overlay::CHAT, "chat", talk.clone());
        overlay::start(overlay::PRESSES, "presses", presses_box.clone());
        overlay::start(overlay::ALERT, "alerts", alert_box.clone());
        overlay::start(overlay::KEYBOARD, "keyboard", keys_box.clone());
    }
    // What your craft is doing: shields and tanks, the height, the call to pull up.
    let live_boxes: [Shown; 3] = Default::default();
    if c.display != "off" {
        for (slot, shown) in [overlay::CRAFT, overlay::HEIGHT, overlay::CALL].into_iter().zip(&live_boxes) {
            overlay::start(slot, overlay::NAMES[slot], shown.clone());
        }
        sc_edge::sway::start(base_scale, overlay::lean);
    }
    let chat_key = config::virtual_keys(&c.chat_key).unwrap_or_default();
    let (mut chat_hidden, mut chat_key_was, mut told_chat) = (false, false, None::<(u32, u64, bool, bool)>);
    let mut keyboard = sc_edge::osk::Keyboard::default();
    let (mut typing_chat, mut entered, mut leave_chat, mut kept) = (false, false, f64::MIN, 0u32);
    let mut told_card = None::<Card>;
    let mut told_vr = false;
    let layout_key = config::virtual_keys(&c.layout_key).unwrap_or_default();
    let mut told_words = None;
    let (mut bare, mut told_urgent) = (false, None::<String>);
    let (mut editing, mut layout_key_was, mut told_boxes) = (false, false, (None::<String>, None::<String>, false));
    // The HUD in the headset. Its options are the settings window's "VR" page.
    let headset = Headset::default();
    let screen = sc_edge::screen::Screen::start(fonts.clone(), windows, headset.clone());
    let mut told_how = None;
    let boxes_live = live::Live::start(live::How { look: draw::live::Look { fonts: fonts.clone(), accent: [255; 3], finish: Default::default(), scale: window_scale }, rest: None, moves: true, headset: None }, live_boxes, headset.clone());
    let (mut told_live_how, mut told_craft) = (None, live::Now::default());
    let mut watch = live::Watch::default();
    // The cards and instruments of the page "Ideas". Each gets its window with the first thing it has to show.
    let around = |fonts: &draw::Fonts, accent, finish, scale, headset, hidden, editing| extras::deck::Around {
        look: draw::live::Look { fonts: fonts.clone(), accent, finish, scale },
        headset,
        screen: overlay::size(),
        hidden,
        editing,
    };
    let windowed = c.display != "off";
    let mut deck = extras::deck::Deck::start(&around(&fonts, [255; 3], Default::default(), window_scale, None, false, false), headset.clone(), user.join("jumps.txt"), move |n| {
        let shown = Shown::default();
        if windowed {
            overlay::start(overlay::EXTRAS + n, overlay::NAMES[overlay::EXTRAS + n], shown.clone());
        }
        shown
    });
    let mut live_set = (u64::MAX, LiveSet::default());
    // Its settings, read again only when one was changed.
    let mut hud_set = (u64::MAX, [true; 4], draw::change::Change::default(), draw::change::Finish::default(), 0.0f32, None, true);
    let mut last_accent = [86, 214, 255];
    let mut tricks = sc_edge::tricks::Tricks::new(user.join("known.txt"));
    let mut trick = sc_edge::tricks::Out::default();
    let mut logbook = sc_edge::logbook::Logbook::new(user.join("logbook"));
    let phone = { let notes = notes.clone(); sc_edge::phone::Phone::start(user.join("phone-key.txt"), move |s| notes.say(s)) };
    let mut phone_at = f64::MIN;
    // Examples for the visor, to be made on whichever thread has the time.
    let visor_sample = |fonts: &draw::Fonts, settings: &Settings, accent: [u8; 3], size: f32| {
        let (fonts, finish) = (fonts.clone(), draw::change::Finish::named(&settings.text("hud.finish")));
        move || headset::sample::boxes(&fonts, finish, accent, 1.25 * fonts.look.scale() * size)
    };
    // The visor being set up with the pad, and when that last moved on.
    let mut visor_edit: Option<(headset::edit::Edit, f64, u64)> = None;
    let mut vr_link = {
        // Which build used these settings last. Before 0.31 nobody wrote it down.
        let last = user.join("version.txt");
        let older = !last.exists();
        let _ = std::fs::write(&last, env!("CARGO_PKG_VERSION"));
        Link::new(&settings, &c, older)
    };
    vr_link.step(&headset, &settings, c.vr == "off", || draw::boxed(&fonts, "SC Edge: the HUD sits here", false, 3.0), || visor_sample(&fonts, &settings, last_accent, headset.drawn_size())());
    {
        let notes = notes.clone();
        headset.start(move |s| notes.say(s));
    }
    {
        let window = panel::Panel { settings: settings.clone(), home: home.clone(), journal: notes.clone(), token: panel::token() };
        match panel::start(window) {
            Ok(url) => {
                // For a browser of your own, or should the icon by the clock be missing.
                let _ = std::fs::write(home.address(), &url);
                notes.say("Settings: click the diamond icon by the clock.");
                // Started by hand there must be something to see; woken by the game, it stays out of the way.
                #[cfg(windows)]
                if !woken && (settings.flag("general.open_window") || game.is_none() || desk::has(WINDOW)) {
                    let url = url.clone();
                    std::thread::spawn(move || tray::open(&url));
                }
                tray::start(url, settings.clone(), closing);
            }
            Err(e) => notes.say(&format!("The settings window could not start: {e}")),
        }
    }
    let mut seen_things = Seen::read(&user.join("seen.toml"));
    // A feel you asked to try: which one, and since when.
    // A weapon's or ship's feel tried from the window, the steps test, and what Learn last made.
    let mut tried_row = None::<(String, String, f64)>;
    let mut feet = None::<(f64, f64)>;
    let mut learned = String::new();
    let mut tuned = None::<(u64, usize, usize)>;
    let (mut trying, mut applied, mut told_live) = (None::<(usize, f64)>, 0u64, f64::MIN);
    // When the last note was, in a test that a note started.
    let mut by_note = None::<f64>;
    let mut test = if desk::has("--test") { Some(new_test(home, the_log(&c), &feeding, &notes)?) } else { None };
    let mut chord = testing::Chord::default();
    let commands = sc_edge::voice::commands::read(sc_edge::voice::commands::BUILT_IN)?;
    let said: Vec<String> = commands.iter().map(|c| c.id.clone()).collect();
    settings.publish("voice", serde_json::json!({ "commands": commands.iter().map(|c| serde_json::json!({ "id": c.id, "name": c.t })).collect::<Vec<_>>() }));
    publish_commands(&settings, Default::default());
    let mut voice_options = voice_from(&settings, &said);
    let mut voice = sc_edge::voice::Voice::new(commands);
    let hear = || {
        let notes = notes.clone();
        sc_edge::voice::vosk::Vosk::start(user.join("voice"), move |s| notes.say(&s))
    };
    let mut ears = hear();
    // Typing by voice, into the box the pad's keyboard is up for. Its files are looked for whenever it comes up.
    let writer = || {
        let notes = notes.clone();
        sc_edge::voice::parakeet::Parakeet::start(&user.join("voice"), move |s| notes.say(&s))
    };
    let mut better = writer();
    let mut dictate = sc_edge::voice::dictate::Dictate::default();
    let mut names = sc_edge::voice::dictate::names(&settings.text("voice.names"));
    if let Some(b) = &better {
        b.names(names.0.clone());
    }
    let mut mic_on = false;
    // How the switches stood a moment ago, for a command that is to put one on or off.
    let mut stood = None::<hud::Facts>;
    let mut clips = sc_edge::clips::Clips::new(sc_edge::clips::folder(&settings));
    let (mut clip_keys, mut clip_was) = ([Vec::new(), Vec::new()], (0, map::Out::default()));
    let mut helper = {
        let notes = notes.clone();
        sc_edge::helper::Desk::new(settings.clone(), &user, move |s| notes.say(s))
    };
    #[cfg(windows)]
    let mut mouth = sc_edge::voice::speaker::Speaker::open(&voice_options.device);
    #[cfg(windows)]
    if mouth.is_none() {
        notes.say(&format!("Proximity voice: no playback device named like \"{}\". Found: {}", voice_options.device, sc_edge::voice::speaker::devices().join(", ")));
    }
    #[cfg(windows)]
    let note_key = config::virtual_keys(&c.note_key).unwrap_or_default();
    #[cfg(windows)]
    let (mut note_key_was, mut typing) = (false, None::<(u32, String, std::sync::mpsc::Receiver<Option<String>>)>);
    if demo {
        notes.say("Demo: no game needed. D-pad right / left: next or previous feel. D-pad up / down: next or previous group.");
        notes.say("Pull and hold R2 (and L2) to feel a gun or tool. The Start page ends it.");
    }

    let mut engine = Engine::default();
    engine.strengths = strengths(&c, &settings);
    engine.gauge = settings.flag("haptics.lamps");
    engine.wall = settings.flag("play.wall");
    engine.hold = sc_edge::engine::Hold::named(&settings.text("haptics.tractor_hold"));
    engine.ping = c.ping.iter().fold(0, |a, n| a | buttons::bit(n));
    // Plays what the settings window tries out, so that your buttons and the HUD stay with the game.
    let (mut bench, mut benched) = (Engine::default(), false);
    let mut looked_at = 0u32;
    let mut notices = sc_edge::notices::Notices::default();
    let (mut told_step, mut told_ground) = (None, false);
    let mut told_moment = (None::<u32>, false, Vec::new());
    let (mut routine, mut contract, mut copilot) = (sc_edge::routine::Routine::default(), sc_edge::contract::Line::default(), sc_edge::copilot::Copilot::default());
    let mut try_voice = false;
    #[cfg(windows)]
    let (talker, beeper) = (sc_edge::voice::speaker::Talker::start(), sc_edge::voice::speaker::Beeper::start());
    // Reads answers aloud, once its files are there.
    #[cfg(windows)]
    let voice_of = || {
        let to = notes.clone();
        sc_edge::voice::aloud::Aloud::start(&user.join("voice"), sc_edge::voice::speaker::Speaker::usual, move |e| to.say(&e))
    };
    #[cfg(not(windows))]
    let voice_of = || None::<sc_edge::voice::aloud::Aloud>;
    let mut aloud = voice_of();
    let mut told_lamps = ([0; 10], None);
    let mut told_effects = None;
    let mut walk = demo::Walk::default();
    let mut pad: Option<Box<dyn Pad>> = None;
    let mut looked: Option<Instant> = None;
    // What the pad said last.
    let mut raw = Input::default();
    let (mut clock, mut bounce, mut pressed_at, mut told_gaps) = (steady::Clock::default(), steady::Bounce::default(), 0.0f64, 0.0);
    let (mut told_panel, mut told_place) = (None, String::new());
    let mut last_look = None::<hud::Panel>;
    #[cfg(windows)]
    let hud_key = config::virtual_keys(&c.hud_key).unwrap_or_default();
    #[cfg_attr(not(windows), allow(unused_mut, unused_variables))]
    let (mut hidden, mut hud_key_was) = (false, false);
    // The last report that did something, and when; `None` once the pad was let go.
    let mut sent: Option<(Output, Instant)> = None;
    let (mut sequence, mut moved) = (None, Instant::now());
    let mut real: Option<snapshot::Snapshot> = None;
    let (mut told_status, mut told_state) = (String::new(), String::new());
    let start = Instant::now();
    let mut end = End::Quit;
    // Downloads of voice files, running and ended; and those that were dealt with.
    let (mut fetching, mut fetched) = (Vec::<fetch::Fetch>::new(), Vec::<&'static str>::new());
    let mut told_startup = None::<bool>;
    // Woken by the game, the app goes back to waiting once that has ended.
    let over = Arc::new(AtomicBool::new(false));
    if woken {
        let over = over.clone();
        std::thread::spawn(move || {
            let mut gone = 0;
            while gone < 4 {
                std::thread::sleep(Duration::from_secs(5));
                gone = if desk::programs().iter().any(|p| p.starts_with(desk::GAME)) { 0 } else { gone + 1 };
            }
            over.store(true, SeqCst);
        });
    }
    while !STOP.load(SeqCst) {
        if over.load(SeqCst) {
            notes.say("The game has ended: back to waiting for it.");
            end = End::Again(vec![desk::WAIT]);
            break;
        }
        // What the settings window asked for.
        for command in settings.commands("app") {
            match command.name.as_str() {
                "quit" => STOP.store(true, SeqCst),
                "restart" => {
                    end = End::Again(if demo { vec!["--demo", WINDOW] } else { vec![WINDOW] });
                    STOP.store(true, SeqCst);
                }
                // The feel test plays the feels one after the other instead of following the game.
                "feels" => {
                    end = End::Again(if demo { vec![WINDOW] } else { vec!["--demo", WINDOW] });
                    STOP.store(true, SeqCst);
                }
                "test" => match test.take() {
                    Some(_) => {
                        if let Some(feed) = &feeding {
                            feed.record(None);
                        }
                        notes.say("Test mode ended.");
                    }
                    None => match new_test(home, the_log(&c), &feeding, &notes) {
                        Ok(session) => test = Some(session),
                        Err(e) => notes.say(&format!("WARNING: no test: {e}")),
                    },
                },
                "commands" | "dictation" | "aloud" if !fetching.iter().any(|f| f.way().id == command.name && f.way().end.is_none()) => {
                    if let Some(set) = fetch::set(&command.name) {
                        notes.say(&format!("Voice files ({}): the download starts.", set.id));
                        fetching.retain(|f| f.way().id != set.id);
                        fetched.retain(|id| *id != set.id);
                        fetching.push(fetch::Fetch::start(set, user.join("voice")));
                    }
                }
                "hud" => hidden = !hidden,
                "layout" => {
                    editing = !editing;
                    overlay::edit(editing);
                }
                _ => {}
            }
        }
        for command in settings.commands("hud") {
            match command.name.as_str() {
                "layout" => {
                    editing = !editing;
                    overlay::edit(editing);
                }
                "layout-reset" => overlay::reset(),
                "popups-try" => try_popups = Some(Instant::now()),
                "moments-try" => try_moments = Some(Instant::now()),
                "live-try" => watch.try_it(start.elapsed().as_secs_f64()),
                _ => {}
            }
        }
        try_voice |= !settings.take("voice", |n| n == "pilot-try").is_empty();
        let asked_vr = vr_link.step(&headset, &settings, c.vr == "off", || draw::boxed(&fonts, "SC Edge: the HUD sits here", false, 3.0), || visor_sample(&fonts, &settings, last_accent, headset.drawn_size())());
        let (mut ask_visor, mut ask_eyes) = (asked_vr.edit, asked_vr.eye_check);
        const HAPTICS: [&str; 8] = ["stop", "weapon", "gun", "ship", "maker", "feet", "learn_start", "learn_stop"];
        for command in settings.take("haptics", |n| HAPTICS.contains(&n) || demo::SCENES.iter().any(|s| s.name == n)) {
            let now = start.elapsed().as_secs_f64();
            match command.name.as_str() {
                "learn_start" => {
                    engine.learn.start();
                    learned = "Learning: use one weapon, then press stop.".into();
                    notes.say(&learned);
                }
                "learn_stop" => {
                    learned = match engine.learn.stop() {
                        Some(made) => {
                            let table = format!("haptics.{}", made.table);
                            let failed = made.values.iter().find_map(|(key, v)| settings.set_row(&table, &made.row, key, *v as i64).err());
                            failed.map_or(made.summary, |e| format!("Learn: not saved ({e})"))
                        }
                        None => "Learn: the game told no shot.".into(),
                    };
                    notes.say(&learned);
                }
                name => {
                    (trying, tried_row, feet) = (None, None, None);
                    if name == "feet" {
                        feet = Some((now, 0.0));
                        tried_row = Some(("weapon".into(), String::new(), now));
                    } else if let Some(row) = command.row.filter(|_| HAPTICS.contains(&name)) {
                        tried_row = Some((name.into(), row, now));
                    } else {
                        trying = demo::SCENES.iter().position(|s| s.name == name).map(|i| (i, now));
                    }
                }
            }
        }
        // The tuning, read again when a value changes or a new ship or gun turns up.
        let now_tuned = (settings.revision(), seen_things.guns.len(), seen_things.ships.len());
        if tuned != Some(now_tuned) {
            tuned = Some(now_tuned);
            let weapons: Vec<String> = sc_edge::tune::WEAPON_ROWS.iter().map(|w| w.0.to_owned()).collect();
            let guns: Vec<String> = seen_things.guns.iter().cloned().collect();
            let ships: Vec<String> = seen_things.ships.iter().map(|s| s.to_ascii_lowercase()).collect();
            engine.tune = sc_edge::tune::Tune::read(&settings, &weapons, &guns, &ships);
        }
        if settings.revision() != applied {
            applied = settings.revision();
            take_up(&mut c, &settings);
            engine.strengths = strengths(&c, &settings);
            engine.gauge = settings.flag("haptics.lamps");
            engine.wall = settings.flag("play.wall");
            engine.hold = sc_edge::engine::Hold::named(&settings.text("haptics.tractor_hold"));
            clip_keys = ["clips.key_record", "clips.key_save"].map(|k| config::virtual_keys(&settings.text(k)).unwrap_or_default());
            mapper.play = play_from(&settings);
            commands_at = f64::MIN;
            mapper.touch_speed = c.touchpad.min(400) as f32 / 100.0;
            voice_options = voice_from(&settings, &said);
            names = sc_edge::voice::dictate::names(&settings.text("voice.names"));
            if let Some(b) = &better {
                b.names(names.0.clone());
            }
        }
        // Saved changes to the buttons or the look apply at once. A file with a mistake is left aside.
        if checked.elapsed() > Duration::from_secs(1) {
            checked = Instant::now();
            settings.refresh(|e| notes.say(&e));
            let startup = settings.flag("general.startup");
            if told_startup.replace(startup) != Some(startup) {
                if let Err(e) = desk::start_with_windows(startup) {
                    notes.say(&format!("WARNING: {e}"));
                }
            }
            // Voice files that have just arrived work from now on.
            for way in fetching.iter().map(|f| f.way()).filter(|w| w.end.is_some()) {
                if fetched.contains(&way.id) {
                    continue;
                }
                fetched.push(way.id);
                match way.end {
                    Some(Err(e)) => notes.say(&format!("Voice files ({}): {e}", way.id)),
                    _ if way.id == "commands" => ears = hear(),
                    _ if way.id == "aloud" => aloud = voice_of(),
                    _ => {
                        better = writer();
                        if let Some(b) = &better {
                            b.names(names.0.clone());
                        }
                    }
                }
            }
            let now = stamps(&dir, &user, &yours);
            if now != changed || scan != settings.flag("ideas.scan") {
                changed = now;
                scan = settings.flag("ideas.scan");
                match load_controls(&dir, &user, scan) {
                    Ok(found) => {
                        mapper.release();
                        found.put(&mut mapper);
                        follow_yours(&mut mapper, &yours, &notes);
                        notes.say("Buttons read again.");
                    }
                    Err(e) => notes.say(&format!("Not taken up: {e}")),
                }
                match Look::load(&user, |e| notes.say(&e)) {
                    Ok(l) => {
                        fonts.look = l;
                        screen.fonts(fonts.clone());
                    }
                    Err(e) => notes.say(&format!("Not taken up: {e}")),
                }
                window_scale = base_scale * fonts.look.scale();
                looked_at += 1;
                (told_panel, told_chat, told_card, told_popups) = (None, None, None, None);
                told_boxes = (None, None, !editing);
            }
        }
        // The pad.
        let mut stamp = None;
        match &mut pad {
            Some(p) => match p.read() {
                Ok(new) => {
                    stamp = new.and_then(|n| n.clock);
                    raw = new.unwrap_or(raw);
                }
                Err(e) => {
                    notes.say(&format!("The controller is gone ({e}). Looking for it again."));
                    (pad, sent, raw) = (None, None, Input::default());
                    mapper.release();
                }
            },
            None => {
                std::thread::sleep(Duration::from_millis(4));
                if looked.is_none_or(|t| t.elapsed() > Duration::from_secs(2)) {
                    if looked.is_none() {
                        notes.say("Looking for the controller.");
                    }
                    looked = Some(Instant::now());
                    pad = pads.find(reach_now(&settings), |s| notes.say(s));
                    if let Some(p) = &pad {
                        notes.say(&format!("Controller: {}", p.name()));
                    }
                }
            }
        }

        #[cfg(windows)]
        if wanted && pad.is_some() {
            wanted = false;
            match Controls::start(&c, home, &notes) {
                Ok(controls) => out = Some(controls),
                // No buttons of the app's: the game then has the Edge alone, not everything twice.
                Err(e) => {
                    notes.say(&format!("WARNING: THE APP'S BUTTONS ARE OFF, because {e}."));
                    // Also what the copy before this one handed over.
                    if let Err(e) = give_back(home, |_| {}) {
                        notes.say(&format!("WARNING: {e}"));
                    }
                    notes.say("The game gets your Edge as it is. Haptics and the HUD still run.");
                    refused = Some(e);
                }
            }
        }

        // The Edge may come back another way, by cable or by air: that one is hidden as well.
        #[cfg(windows)]
        if let Some(out) = &mut out {
            out.watch(&notes);
        }

        // The game.
        let t = start.elapsed().as_secs_f64();
        // When the presses were made, by the pad's own clock: the layers' timing goes by that.
        pressed_at = if raw.clock.is_some() { clock.step(t, stamp) } else { t }.max(pressed_at);
        let mut input = Input { buttons: bounce.step(pressed_at, raw.buttons, settings.number("general.bounce") / 1000.0), ..raw };
        if t - told_gaps > 60.0 {
            told_gaps = t;
            if let (n @ 1.., longest) = std::mem::take(&mut clock.gaps) {
                notes.say(&format!("Bluetooth: {n} gaps in the last minute, the longest {:.0} ms. Your presses kept their own timing.", longest * 1000.0));
            }
            if let n @ 1.. = std::mem::take(&mut bounce.count) {
                notes.say(&format!("{n} second presses came faster than a thumb and were taken as one."));
            }
        }
        let (status, held);
        let mut news_told = Vec::new();
        if !demo && game.is_none() {
            (status, held) = ("Buttons only: no passphrase, so no game data".to_owned(), Held::empty());
        } else if demo {
            let (scene, into) = walk.step(t, input.buttons);
            let (s, h) = demo::at(scene, into);
            (status, held) = (format!("{}: {}", walk.place(), scene.name), h);
            real = Some(s);
        } else {
            let (r, _) = game.as_mut().expect("made above");
            if r.frames.has_changed().unwrap_or(false) {
                match r.frames.borrow_and_update().as_ref() {
                    Some(f) => {
                        let n = f.header.as_ref().map(|h| h.sequence);
                        if n != sequence || n.is_none() {
                            (sequence, moved) = (n, Instant::now());
                        }
                        let mut read = snapshot::read(f);
                        seat.fix(&mut read);
                        // For a test: the drive's own words, as they change, and what is made of them.
                        let raw = read.ship.as_ref().map(|s| (s.quantum, (s.spool * 10.0) as i32, (s.calibration * 10.0) as i32, s.distance.is_some(), s.master));
                        drive.fix(t, read.ship.as_mut());
                        let now = raw.map(|r| (r, read.ship.as_ref().is_some_and(|s| s.quantum_ready())));
                        if now != told_drive {
                            if let (Some(test), Some(s)) = (&mut test, &read.ship) {
                                test.event("drive", &format!("(state, spool, calibration, distance known, mode), ready: {now:?}; speed {:.0}, {:?} m, eta {:?}", s.speed, s.distance, s.eta));
                            }
                            told_drive = now;
                        }
                        real = Some(read);
                    }
                    None => (real, sequence) = (None, None),
                }
            }
            let stands = moved.elapsed() > Duration::from_millis(700);
            if stands {
                real = None;
            }
            status = match &*r.status.borrow() {
                ConnectionStatus::Connected if stands => "Connected; the game sends nothing now".into(),
                ConnectionStatus::Connected => "Connected to the game".into(),
                ConnectionStatus::Unauthenticated => "The game refused the passphrase: put it in again on the Start page".into(),
                _ => "Waiting for the game".to_owned(),
            };
            let mut l = log.lock().unwrap_or_else(|e| e.into_inner());
            held = l.held.clone();
            news_told = std::mem::take(&mut l.told);
        }

        let mut held = held;
        let snap = real.clone();
        let mut tried: Option<(snapshot::Snapshot, Held)> = None;
        if !demo {
            seen_things.note(&held, real.as_ref());
        }
        if trying.is_some_and(|(_, since)| t - since > 10.0) {
            trying = None;
        }
        if let Some((i, since)) = trying {
            tried = Some(demo::at(&demo::SCENES[i], t - since));
        }
        if tried_row.as_ref().is_some_and(|r| t - r.2 > 10.0) {
            (tried_row, feet) = (None, None);
        }
        if let Some((what, row, since)) = &tried_row {
            tried = Some(if what == "maker" { demo::engine(row, t - since) } else { sc_edge::tune::preview(what, row) });
        }
        if let Some((since, last)) = &mut feet {
            let at = t - *since;
            if at < 6.0 {
                bench.cues.extend(sc_edge::tune::feet_test(*last, at));
                *last = at;
            }
        }
        if t - told_live >= 1.0 {
            told_live = t;
            let pad_name = pad.as_ref().map_or("No controller", |_| "Edge OK");
            settings.publish("general", serde_json::json!({ "line": format!("{pad_name} \u{b7} {status}") }));
            #[cfg(windows)]
            let buttons = (out.is_some(), wanted);
            #[cfg(not(windows))]
            let buttons = (false, false);
            let voice = |id: &str, there: bool| {
                let way = fetching.iter().map(|f| f.way()).find(|w| w.id == id);
                let failed = way.as_ref().and_then(|w| w.end.clone()).and_then(|e| e.err());
                serde_json::json!({ "there": there, "way": way.filter(|w| w.end.is_none()).map(|w| (w.done, w.all)), "failed": failed })
            };
            settings.publish("start", serde_json::json!({
                "version": env!("CARGO_PKG_VERSION"),
                "demo": demo,
                "pad": pad.as_ref().map(|p| p.name()),
                "buttons": { "on": buttons.0, "waits": buttons.1, "wanted": c.controls, "why": refused },
                "game": { "key": game.is_some(), "fits": real.is_some(), "says": status },
                "log": log.lock().unwrap_or_else(|e| e.into_inner()).found,
                "dbox": { "wanted": c.dbox, "listens": feeding.is_some(), "fed": fed_at.is_some() },
                "voice": { "commands": voice("commands", ears.is_some()), "dictation": voice("dictation", better.as_ref().is_some_and(|b| !b.broken())), "aloud": voice("aloud", aloud.as_ref().is_some_and(|a| !a.broken())) },
                "test": test.as_ref().and_then(|t| t.dir.file_name()).map(|n| n.to_string_lossy()),
            }));
            phone.set(settings.flag("phone.on").then(|| settings.text("phone.port").parse().ok()).flatten());
            if !settings.take("phone", |n| n == "renew").is_empty() {
                phone.renew();
                notes.say("Phone panel: a new address. The old one no longer works.");
            }
            settings.publish("phone", phone.status());
            settings.publish("clips", clips.status(t));
            settings.publish("haptics", seen_things.status(trying.map(|(i, _)| demo::SCENES[i].name), &learned));
        }
        if held.era != era {
            modes.clear();
            era = held.era;
        }
        let gun = sc_edge::arms::modes(&held.class);
        if let Some(gun) = gun {
            held.mode = modes.get(&held.id).copied().unwrap_or(0) % gun.len() as u8;
        }

        // What the pad's microphone heard since last time, for a test note and for voice.
        let frames = pad.as_mut().map(|p| p.heard()).unwrap_or_default();
        if let Some(test) = &mut test {
            if test.recording() && !frames.is_empty() {
                test.heard(frames.clone());
            }
        }
        // The test's note buttons come first: the game and the strip do not see them.
        let mut seen = input;
        let chorded = chord.step(pressed_at, &mut seen.buttons);
        // The button is on the HUD at all times, so a message must never be lost for test mode being off.
        if matches!(chorded, testing::Act::Start) && test.is_none() && !demo {
            match new_test(home, the_log(&c), &feeding, &notes) {
                Ok(session) => {
                    notes.say("Test mode started by your note. It ends by itself twenty minutes after the last one.");
                    test = Some(session);
                    by_note = Some(t);
                }
                Err(e) => notes.say(&format!("WARNING: your note could not be kept: {e}")),
            }
        }
        if by_note.is_some() && matches!(chorded, testing::Act::Start) {
            by_note = Some(t);
        }
        if test.is_none() || by_note.is_some_and(|last| t - last > 1200.0 && test.as_ref().is_some_and(|s| !s.recording())) {
            if by_note.take().is_some() && test.take().is_some() {
                if let Some(feed) = &feeding {
                    feed.record(None);
                }
                notes.say("Test mode ended: no note for twenty minutes.");
            }
        }
        if let Some(test) = &mut test {
            match chorded {
                testing::Act::Start => {
                    let n = test.note(&format!("situation: {told_place}\nhand: {} {}\ngame: {status}\n\n{snap:?}", held.kind.name(), held.class));
                    #[cfg(windows)]
                    sc_edge::win::screenshot(test.dir.join(format!("note-{n:02}.png")));
                    let _ = n;
                }
                testing::Act::End(spoken) => test.done(spoken),
                testing::Act::None => {}
            }
        }
        // The typed note: the key freezes the picture and opens the box, on a thread of its own.
        #[cfg(windows)]
        if let Some(test) = &mut test {
            let down = sc_edge::win::keys_down(&note_key);
            if down && !note_key_was && typing.is_none() {
                let still = sc_edge::win::Still::take();
                let n = test.number();
                still.save(test.dir.join(format!("note-{n:02}.png")));
                let state = format!("situation: {told_place}\nhand: {} {}\ngame: {status}\n\n{snap:?}", held.kind.name(), held.class);
                let (send, receive) = std::sync::mpsc::channel();
                std::thread::spawn(move || {
                    let title = format!("Note {n}: type, then Enter. Esc throws it away. Shift+Enter: new line.");
                    let _ = send.send(sc_edge::textbox::ask(still, &title));
                });
                typing = Some((n, state, receive));
            }
            note_key_was = down;
            if let Some((n, state, receive)) = &typing {
                match receive.try_recv() {
                    Err(std::sync::mpsc::TryRecvError::Empty) => {}
                    answer => {
                        test.typed(*n, state, answer.ok().flatten());
                        typing = None;
                    }
                }
            }
        }
        for said in feed.try_iter() {
            match said {
                Said::Line(line) => notes.say(&line),
                Said::Event(event) => {
                    if fed_at.is_none() {
                        notes.say("D-BOX: the feed is live.");
                    }
                    fed_at = Some(Instant::now());
                    let had = engine.cues.len();
                    reader.read(&event, t, &mut engine.cues);
                    // So that a test can tell what the game reports for this gun.
                    for cue in &engine.cues[had..] {
                        match cue {
                            dbox::Cue::Shot(_) => {
                                seen_shots += 1;
                                notes.say(&format!("D-BOX shot {seen_shots} ({})", held.class));
                            }
                            dbox::Cue::Beam(b) if b.is_some() != seen_beams => {
                                seen_beams = b.is_some();
                                notes.say(if seen_beams { "D-BOX beam on" } else { "D-BOX beam off" });
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
        engine.buttons = seen.buttons;
        engine.driving = mapper.place().context == map::Context::Car;
        engine.brake = mapper.holding("spaceship_movement/v_space_brake");
        #[cfg(windows)]
        {
            engine.game_rumble = sc_edge::win::GAME_RUMBLE.load(SeqCst).to_be_bytes();
        }
        engine.live = fed_at.is_some_and(|at| at.elapsed() < Duration::from_secs(2));
        let doubted = engine.disbelieves();
        let mut step = engine.step(t, snap.as_ref(), &held, mapper.pulls(input.pull));
        if engine.disbelieves() && !doubted {
            let ship = snap.as_ref().and_then(|s| s.ship.as_ref());
            notes.say(&format!("Your guns fire, though the game says otherwise (menu {:?}, armistice {:?}, mode {:?}, powered {:?}, none ready {:?}): R2 stays a gun's.",
                snap.as_ref().map(|s| s.menu), snap.as_ref().map(|s| s.armistice), snap.as_ref().map(|s| s.mode), ship.map(|s| s.guns), ship.map(|s| s.dry)));
        }
        // A tried feel makes up its own shots, on an engine of its own; only what the pad does comes from it.
        if let Some((s, h)) = &tried {
            std::mem::swap(&mut bench.tune, &mut engine.tune);
            (bench.strengths, bench.ping, bench.hold, bench.buttons, bench.live) = (engine.strengths, engine.ping, engine.hold, seen.buttons, false);
            step.out = bench.step(t, Some(s), h, input.pull).out;
            std::mem::swap(&mut bench.tune, &mut engine.tune);
            engine.sounds = std::mem::take(&mut bench.sounds);
            benched = true;
        } else if std::mem::take(&mut benched) {
            bench = Engine::default();
        }
        // For a trigger that goes dead: what the pad was told, and what the game had said by then.
        if test.is_some() {
            let gun = snap.as_ref().and_then(|s| s.ship.as_ref()).filter(|_| !step.layer.on_foot()).map(|s| (sc_edge::gun::chosen(&s.weapons).map(|w| w.name.clone()), s.guns, s.dry, s.weapons_off));
            let now = (step.layer, step.out.l2 == Default::default(), step.out.r2 == Default::default(), snap.as_ref().map(|s| (s.menu, s.armistice, s.mode)), gun);
            if told_effects.as_ref() != Some(&now) {
                if let Some(test) = &mut test {
                    let word = |loose: bool| if loose { "loose" } else { "felt" };
                    let gun = now.4.as_ref().map_or_else(|| format!("hand {}", held.class), |g| format!("gun {:?} powered {} none ready {} weapons off {}", g.0, g.1, g.2, g.3));
                    test.event("triggers", &format!("{}, L2 {}, R2 {}, {gun}, menu/armistice/mode {:?}, feed {}", now.0.name(), word(now.1), word(now.2), now.3, engine.live));
                }
                told_effects = Some(now);
            }
        }
        trick.on_pad(t, &mut step.out);
        // In a layer or panel the light bar has its colour, so that you know without looking down.
        if let Some(colour) = layer_colour(&mapper, &fonts.look) {
            // A locked mode flashes, so that you know it will not leave by itself.
            let dark = mapper.latched && (t * 2.5).fract() > 0.5;
            step.out.light = (c.light > 0).then_some(if dark { [0, 0, 0] } else { colour });
        }
        if mapper.frozen() && tried.is_none() {
            (step.out.l2, step.out.r2) = (Default::default(), Default::default());
        }
        if step.hands_emptied && !demo {
            log.lock().unwrap_or_else(|e| e.into_inner()).clear = true;
        }

        // Finer haptics and the pad's speaker, both off unless switched on.
        if let Some(p) = pad.as_mut().filter(|_| c.pad_effects) {
            p.fine((settings.flag("haptics.fine") && (snap.is_some() || tried.is_some())).then_some(step.out.motors));
            let speaker = settings.flag("haptics.speaker");
            let volume = settings.number("haptics.speaker_volume") as f32 / 100.0;
            for sound in engine.sounds.drain(..) {
                if speaker {
                    p.play(sound, volume);
                }
            }
        }
        engine.sounds.clear();

        // To the pad: at once when something changes, and now and then, should a report be lost.
        if let Some(p) = pad.as_mut().filter(|_| c.pad_effects) {
            let result = if snap.is_none() && tried.is_none() {
                if sent.take().is_some() { p.write(None) } else { Ok(()) }
            } else {
                let due = sent.as_ref().is_none_or(|(o, at)| (*o != step.out && at.elapsed() >= Duration::from_millis(8)) || at.elapsed() > Duration::from_secs(1));
                if due {
                    sent = Some((step.out, Instant::now()));
                    p.write(Some(&step.out))
                } else {
                    Ok(())
                }
            };
            if let Err(e) = result {
                notes.say(&format!("The controller took no report ({e}). Looking for it again."));
                (pad, sent, raw, input) = (None, None, Input::default(), Input::default());
                mapper.release();
            }
        }

        // What it says.
        if status != told_status {
            notes.say(&status);
            told_status = status.clone();
        }
        let hand = match (demo || c.held_item, demo || log.lock().unwrap_or_else(|e| e.into_inner()).found) {
            (false, _) => "Hand: not read (held_item is off)".to_owned(),
            (true, false) => "Hand: no Game.log found".to_owned(),
            _ => format!("Hand: {}", held.kind.name()),
        };
        let state = format!("{} | {hand}", step.layer.name());
        if state != told_state {
            notes.say(&format!("Layer: {state}"));
            told_state = state;
        }
        // The HUD strip: the same picture for the window and the headset.
        let warning = !step.layer.on_foot() && snap.as_ref().and_then(|s| s.ship.as_ref()).is_some_and(|s| s.missile);
        // Circle held for a second gets the strip out of the inventory, should the log have missed the closing.
        if seen.buttons & sc_edge::buttons::bit("circle") == 0 {
            circle_since = None;
        } else if t - *circle_since.get_or_insert(t) >= 1.0 {
            bag_left = held.bag;
        }
        // The game also fetches the inventory by itself: a request counts only just after I or Use.
        #[cfg(windows)]
        if sc_edge::win::game_in_front() && [0x49u16, 0x46].iter().any(|&k| (k != 0x46 || !mapper.latched) && sc_edge::win::keys_down(&[k])) {
            opener = t;
        }
        if held.bag != bag_last {
            if held.bag != 0 && (t - opener < 4.0 || (bag_last != 0 && bag_last == bag_taken)) {
                bag_taken = held.bag;
            }
            bag_last = held.bag;
        }
        let inventory = held.bag != 0 && held.bag == bag_taken && held.bag != bag_left;
        let now = context::place(step.layer, snap.as_ref(), held.kind, inventory, mapper.place().context);
        if mapper.place().context == map::Context::Bag && now.context != map::Context::Bag {
            mapper.screen_closed();
        }
        let now = map::Place { r2_point: step.r2_point, vr: held.vr, ..now };
        let told = format!("{} {}{}", now.context.tag(), now.tags.join(" "), if now.vr { " vr" } else { "" });
        if told != told_place {
            notes.say(&format!("Buttons for: {told}"));
            if let Some(test) = &mut test {
                test.event("situation", &told);
            }
            told_place = told;
        }
        // The pad's keyboard, which then has the pad to itself: L1 held in the inventory, or after Enter for chat.
        if std::mem::take(&mut mapper.chat_enter) {
            typing_chat = true;
        }
        if typing_chat && keyboard.open && seen.buttons & !kept & sc_edge::buttons::bit("circle") != 0 {
            (typing_chat, leave_chat) = (false, t + 0.08);
        }
        // In the inventory, mobiGlas and the map: there while L1 is held. Circle closes it and sends nothing.
        let panel = |c| matches!(c, map::Context::Bag | map::Context::Mobi | map::Context::Menu);
        let held_l1 = (panel(now.context) || panel(mapper.place().context)) && seen.buttons & sc_edge::buttons::bit("l1") != 0;
        if held_l1 && keyboard.open && seen.buttons & !kept & sc_edge::buttons::bit("circle") != 0 {
            keyboard.dismiss();
        }
        // It comes up once the keys that opened chat are let go.
        let wanted_keyboard = !mapper.off && visor_edit.is_none() && (held_l1 || (typing_chat && (keyboard.open || seen.buttons == 0)));
        let was_open = keyboard.open;
        let typed_keys = keyboard.step(t, &seen, wanted_keyboard);
        if keyboard.open && !was_open && better.is_none() {
            better = writer();
            if let Some(b) = &better {
                b.names(names.0.clone());
            }
        }
        // R1 held on the keyboard: what you say is typed. Without the better recogniser's files the one for the
        // commands does it, roughly.
        let heard = {
            use sc_edge::voice::dictate::{tidy, Writer};
            let by: Option<&mut dyn Writer> = match (better.as_mut().filter(|b| !b.broken()), ears.as_mut()) {
                (Some(b), _) => Some(b),
                (None, Some(e)) => Some(e),
                _ => None,
            };
            let held = settings.flag("voice.dictate") && seen.buttons & !kept & sc_edge::buttons::bit("r1") != 0;
            let heard = dictate.step(t, keyboard.open, held, &frames, by);
            if let Some(text) = &heard.text {
                let text = tidy(text, &names.1, !typing_chat);
                notes.say(&format!("Typed by voice: {} letters.", text.chars().count()));
                keyboard.write(&text);
            }
            heard
        };
        // Closed by its own key while typing in chat: only the keyboard goes.
        if was_open && !keyboard.open && wanted_keyboard {
            typing_chat = false;
        }
        if typed_keys == [(sc_edge::osk::ENTER, false)] && typing_chat {
            entered = true;
        }
        if entered && typed_keys.is_empty() {
            (typing_chat, entered) = (false, false);
        }
        // A trigger still held as the keyboard goes is not for the game.
        if was_open && !keyboard.open {
            mapper.let_go_first();
        }
        // The visor being set up has the pad to itself too, for as long as it takes.
        if let Some((edit, at, read)) = &mut visor_edit {
            if *read != settings.revision() {
                edit.follow(headset::from_settings::visor(&settings));
                *read = settings.revision();
            }
            let turn = edit.step((t - std::mem::replace(at, t)).clamp(0.0, 0.1) as f32, &seen);
            if turn.tick {
                engine.tick(t);
            }
            if turn.save {
                edit.save(|old, new| {
                    if let Err(e) = headset::from_settings::save(&settings, old, new) {
                        notes.say(&format!("The visor could not be saved: {e}"));
                    }
                    headset::from_settings::visor(&settings)
                });
            }
            // Set up and found good, it is there from now on.
            if turn.kept && !settings.flag("vr.visor") {
                let _ = settings.set("vr", "visor", None, Some(true.into()));
            }
            if turn.done || !headset.seen() {
                headset.edit(None);
                visor_edit = None;
                kept = seen.buttons;
                mapper.let_go_first();
                notes.say("The visor is set up.");
            } else {
                let (title, which, how, keys) = edit.words();
                let words = (title, which, how, last_accent);
                if told_words.as_ref().is_none_or(|w: &(_, Arc<draw::Picture>)| w.0 != words) {
                    let look = draw::live::Look { fonts: fonts.clone(), accent: last_accent, finish: Default::default(), scale: 1.0 };
                    told_words = Some((words.clone(), draw::visor::words(&look, words.0, &words.1, &words.2, &keys).into()));
                }
                let words = told_words.as_ref().expect("just drawn").1.clone();
                headset.edit(Some((edit.now, headset::visor::Moving { spot: edit.spot(), words, accent: last_accent })));
            }
        }
        // What was held when the keyboard went does nothing until let go.
        if keyboard.open || visor_edit.is_some() {
            kept = seen.buttons;
        } else {
            kept &= seen.buttons;
        }
        let mut given = seen;
        given.buttons &= !kept;
        let idle = Input::default();
        // What the game takes by name now, once in a while: it changes only with the session and your switches.
        if let Some(d) = direct.as_mut().filter(|_| t - commands_at >= 0.5) {
            commands_at = t;
            mapper.direct = d.ready(|name| settings.flag("play.direct") && settings.row_flag("play.command", name, "on"));
            if told_direct != mapper.direct.len() {
                told_direct = mapper.direct.len();
                notes.say(&format!("Direct commands the game takes now: {told_direct} of {}.", sc_edge::direct::COMMANDS.len()));
            }
        }
        let taken = keyboard.open || visor_edit.is_some();
        if taken {
            // It took the pad: a trigger still held as it goes is not for the game.
            mapper.let_go_first();
        }
        let mut sent_out = mapper.step(pressed_at, if taken { &idle } else { &given }, now);
        if std::mem::take(&mut mapper.ticked) {
            engine.tick(t);
        }
        if let Some(d) = &mut direct {
            #[cfg(windows)]
            let front = !c.only_in_game || sc_edge::win::game_in_front();
            #[cfg(not(windows))]
            let front = true;
            for (name, act) in mapper.orders.drain(..).filter(|_| front) {
                d.send(name, Some(act));
            }
            // A try from the settings window, which is then the one in front.
            for command in settings.take("play", |n| n == "try") {
                if let Some(name) = command.row.filter(|r| sc_edge::direct::COMMANDS.iter().any(|c| c.0 == r)) {
                    d.send(name, None);
                }
            }
            for news in d.news() {
                notes.say(&format!("Direct: {}", news.line));
                if let Some(test) = &mut test {
                    test.event("direct", &news.line);
                }
                if let Some(act) = news.instead {
                    mapper.fall_back(pressed_at, act);
                }
                let answers: serde_json::Map<String, serde_json::Value> = d.last.iter().map(|(k, v)| (sc_edge::direct::title(k).to_owned(), v.as_str().into())).collect();
                publish_commands(&settings, answers);
            }
        }
        let spoken = {
            #[cfg(windows)]
            let mouth = mouth.as_mut().map(|m| m as &mut dyn sc_edge::voice::Mouth);
            #[cfg(not(windows))]
            let mouth: Option<&mut dyn sc_edge::voice::Mouth> = None;
            let (place, by_name) = (mapper.place(), &mapper.direct);
            voice.step(
                t,
                &voice_options,
                mapper.holding("player_input_optical_tracking/foip_pushtotalk_proximity"),
                mapper.listening(),
                &frames,
                |c| place.is(&c.places) && (!c.nameless() || by_name.contains(&c.cmd)),
                ears.as_mut().map(|e| e as &mut dyn sc_edge::voice::Ears),
                mouth,
            )
        };
        if spoken.listen != mic_on {
            mic_on = spoken.listen;
            if let Some(test) = &mut test {
                test.event("voice", if mic_on { "microphone on" } else { "microphone off" });
            }
        }
        for line in &spoken.say {
            notes.say(line);
            if let Some(test) = &mut test {
                test.event("voice", line);
            }
        }
        // What the options menu on the pad asked for.
        for ask in std::mem::take(&mut mapper.asked) {
            let step = |key: &str, by: i64| {
                let now = settings.number(&format!("haptics.{key}")) as i64;
                if let Err(e) = settings.set("haptics", key, None, Some((now + by).clamp(0, 200).into())) {
                    notes.say(&e);
                }
            };
            match ask {
                "hud" => hidden = !hidden,
                "clear" => deck.clear(),
                "visor-edit" => {
                    ask_visor = true;
                    mapper.menu = None;
                }
                "eye-check" => {
                    ask_eyes = true;
                    mapper.menu = None;
                }
                "hud-design" | "hud-detail" => {
                    let designs: Vec<&str> = draw::DESIGNS.iter().map(|d| d.0).collect();
                    // A situation with a design of its own: that one is changed.
                    let own = design_at.filter(|k| settings.text(k) != "same").and_then(|k| k.strip_prefix("hud."));
                    let (key, all): (&str, &[&str]) = if ask == "hud-design" { (own.unwrap_or("design"), &designs) } else { ("detail", &["quiet", "compact", "full"]) };
                    let now = settings.text(&format!("hud.{key}"));
                    let next = all[(all.iter().position(|v| *v == now).unwrap_or(0) + 1) % all.len()];
                    if let Err(e) = settings.set("hud", key, None, Some(next.to_owned().into())) {
                        notes.say(&e);
                    }
                }
                "hud-bigger" => overlay::nudge(0, 0, 0.1),
                "hud-smaller" => overlay::nudge(0, 0, -0.1),
                "hud-up" => overlay::nudge(0, -40, 0.0),
                "hud-down" => overlay::nudge(0, 40, 0.0),
                "hud-left" => overlay::nudge(-80, 0, 0.0),
                "hud-right" => overlay::nudge(80, 0, 0.0),
                "gyro" => {
                    if let Err(e) = settings.set("play", "gyro", None, Some((!settings.flag("play.gyro")).into())) {
                        notes.say(&e);
                    }
                }
                "triggers-up" => step("triggers", 10),
                "triggers-down" => step("triggers", -10),
                "rumble-up" => step("rumble", 10),
                "rumble-down" => step("rumble", -10),
                _ => {}
            }
        }
        let note = |title: &str, lines: &[String]| draw::visor::note(&draw::live::Look { fonts: fonts.clone(), accent: last_accent, finish: Default::default(), scale: 1.0 }, title, lines);
        if ask_eyes && visor_edit.is_none() {
            if headset.in_steamvr() {
                notes.say("The eye check begins.");
                headset.check(note("Eye check", &["Look at each dot until it has gone, and keep your head still.".to_owned(), "It takes 11 seconds.".to_owned()]), last_accent);
            } else {
                notes.say("The eye check needs the headset on and running in SteamVR.");
            }
        }
        if let Some(found) = headset.found() {
            match headset::from_settings::checked(&settings, &found) {
                Ok((good, lines)) => {
                    notes.say(&format!("Eye check: {}", lines.join(" ")));
                    headset.told(note(if good { "Eye check done" } else { "Eye check: not this time" }, &lines));
                }
                Err(e) => notes.say(&format!("What the eye check found could not be saved: {e}")),
            }
        }
        if ask_visor && visor_edit.is_none() {
            if headset.seen() {
                notes.say("The visor is being set up with the controller.");
                visor_edit = Some((headset::edit::Edit::new(headset::from_settings::visor(&settings)), t, settings.revision()));
                let (h, make) = (headset.clone(), visor_sample(&fonts, &settings, last_accent, headset.drawn_size()));
                std::thread::spawn(move || h.fill(make()));
            } else {
                notes.say("The visor can be set up once SteamVR or OpenKneeboard shows the HUD.");
            }
        }
        // Its key goes out from the next turn on.
        let by_phone: Vec<_> = phone.take_pressed().into_iter().filter(|_| settings.flag("phone.press") && refused.is_none()).filter_map(|id| {
            let (place, by_name) = (mapper.place(), &mapper.direct);
            let all = voice.offered(&voice_options, |c| place.is(&c.places) && (!c.nameless() || by_name.contains(&c.cmd)));
            all.into_iter().find(|c| c.id == id).map(|c| (c, Want::Change))
        }).collect();
        for (c, want) in spoken.command.iter().chain(&by_phone) {
            let is = stood.as_ref().and_then(|f| hud::switched(&c.id, f));
            match c.way(*want) {
                Some(way) => {
                    match mapper.say_way(pressed_at, (&c.act, &c.game), &way.cmd, is, *want == Want::On) {
                        map::Told::Sent => {}
                        map::Told::Already => notes.say(&format!("Voice: {} is that way already.", c.t)),
                        map::Told::Unknown => notes.say(&format!("Voice: {}: the game does not tell how it stands, and its key only switches over. Nothing was pressed.", c.t)),
                    }
                }
                None if c.nameless() => mapper.orders.push((c.cmd.clone(), map::Act::Nothing)),
                None => mapper.say(pressed_at, &c.act, &c.game),
            }
        }
        // The AI helper: its pad button, its keys for typing, and what the settings window asks of it.
        let helped = {
            use sc_edge::voice::dictate::Writer;
            let by: Option<&mut dyn Writer> = match (better.as_mut().filter(|b| !b.broken()), ears.as_mut()) {
                (Some(b), _) => Some(b),
                (None, Some(e)) => Some(e),
                _ => None,
            };
            // Told only to an AI on this PC.
            let tracked = game.as_ref().filter(|_| snap.is_some()).and_then(|(r, _)| r.contract.borrow().current().and_then(|c| c.details.clone()));
            let tracked = tracked.map(|d| format!("contract \"{}\", next: {}", d.title, d.current_objective.as_ref().map_or("-", |o| o.text.as_str())));
            helper.turn(t, mapper.asking(), &frames, by, tracked.as_deref())
        };
        if helped.answered {
            engine.tick(t);
        }
        // You are speaking: to the app, the AI helper, a text box or in a note.
        let talking = helped.listen || spoken.listen || heard.listen || test.as_ref().is_some_and(|test| test.recording());
        if let Some(p) = &mut pad {
            p.listen(talking);
        }
        sent_out.keys.extend(typed_keys);
        if t < leave_chat {
            sent_out.keys.push(map::key("esc").expect("known"));
        }
        // While Use is locked down, a click is what opens things.
        let used = map::key(if mapper.latched { "i" } else { "f" }).expect("known");
        if sent_out.keys.iter().any(|k| *k == map::key("i").expect("known") || *k == used) || (mapper.latched && sent_out.mouse & 1 != 0) {
            opener = t;
        }
        if let Some(test) = &mut test {
            #[cfg(windows)]
            {
                test.pressed(input.buttons, &sent_out, sc_edge::win::key_name);
                // Only while the game is in front: what you type elsewhere is none of the test's business.
                let down = if sc_edge::win::game_in_front() { sc_edge::win::all_down() } else { Vec::new() };
                test.keyboard(down, sc_edge::win::virtual_name);
            }
            #[cfg(not(windows))]
            test.pressed(input.buttons, &sent_out, |k| k.0.to_string());
        }
        // For the list beside a clip.
        if clips.filming() {
            #[cfg(windows)]
            let word = sc_edge::win::key_name;
            #[cfg(not(windows))]
            let word = |k: (u16, bool)| k.0.to_string();
            let new = if input.buttons == clip_was.0 { 0 } else { input.buttons };
            clips.pressed(buttons::label(new), testing::sent(&clip_was.1, &sent_out, word));
            clip_was = (input.buttons, sent_out.clone());
        }
        #[cfg(windows)]
        if let Some(out) = &mut out {
            // Back in the game, a trigger held meanwhile waits until it is let go.
            if out.send(sent_out, c.only_in_game, settings.flag("general.pad_still"), &notes) {
                mapper.let_go_first();
            }
        }
        #[cfg(not(windows))]
        let _ = sent_out;
        hud.hide = fonts.look.hidden();
        // A finger resting on the touchpad brings the words back to a quiet HUD, and a moment longer.
        if input.touch.is_none() {
            finger = None;
        } else if t - *finger.get_or_insert(t) >= 0.15 {
            peek_until = t + 1.5;
        }
        let mut detail = draw::Detail::named(&settings.text("hud.detail"));
        if detail == draw::Detail::Quiet && t < peek_until && settings.flag("hud.peek") {
            detail = draw::Detail::Compact;
        }
        design_at = draw::design_key(mapper.place().context).or(design_at);
        let own = design_at.map(|k| settings.text(k)).filter(|d| d != "same").unwrap_or_else(|| settings.text("hud.design"));
        let design = (
            draw::Design::named(&own),
            detail,
            snap.as_ref().and_then(|s| s.ship.as_ref()).filter(|_| !step.layer.on_foot()).and_then(|s| draw::maker(&s.class)),
        );
        let split = settings.flag("hud.split");
        let own_place = if settings.flag("hud.per_ship") { snap.as_ref().and_then(|s| s.ship.as_ref()).filter(|_| !step.layer.on_foot()).map_or("", |s| s.class.as_str()) } else { "" };
        overlay::show(design.0.name(), sc_edge::screen::stand(design.0, split), own_place);
        overlay::snaps(settings.flag("hud.snap"));
        // The rails stand at the screen's edges, whatever size the HUD has.
        let across = overlay::across().filter(|_| design.0 == draw::Design::Rails).map_or(draw::WIDTH, |px| px / window_scale);
        if design != (fonts.design, fonts.detail, fonts.maker) {
            (fonts.design, fonts.detail, fonts.maker) = design;
            screen.fonts(fonts.clone());
        }
        let mut panel = hud.step(t, seen.buttons, &mapper, snap.is_some(), warning);
        let gauged = fonts.design.gauged() && settings.flag("hud.status");
        notices.brief = gauged;
        sc_edge::panel::tell(seen.buttons, mapper.place());
        let pad_word = if pad.is_some() { "EDGE OK" } else { "NO CONTROLLER" };
        let game_word = if demo { "DEMO" } else if snap.is_some() { if fed_at.is_some_and(|at| at.elapsed() < Duration::from_secs(5)) { "GAME DATA + DBOX" } else { "GAME DATA OK" } } else { "NO GAME DATA" };
        // Presses on a gun with one mode, or none known, change nothing.
        let steps = std::mem::take(&mut mapper.mode_steps);
        if let Some(gun) = gun.filter(|g| g.len() > 1) {
            let mode = (u32::from(held.mode) + steps) % gun.len() as u32;
            if steps > 0 {
                modes.insert(held.id, mode as u8);
                notes.say(&format!("Fire mode taken to be: {}", gun[mode as usize].0));
            }
            if mapper.place().tags.contains(&"weapon") && (panel.sub == "WEAPON" || panel.badge == "AIMING") {
                panel.sub = format!("{}, {}", weapon_name(&held.class), gun[mode as usize].0);
            }
        }
        if mapper.place().tags.contains(&"weapon") && panel.sub == "WEAPON" {
            panel.sub = weapon_name(&held.class);
        }
        let ship = snap.as_ref().and_then(|s| s.ship.as_ref());
        // The game is silent about a throw, a drop or a meal, so the held item does not stay up for ever.
        if panel.sub == "ITEM" {
            let used = input.pull[0].max(input.pull[1]) > 30;
            let away = seen.buttons & sc_edge::buttons::bit("square") != 0 && mapper.place().tags.contains(&"item");
            if !item_pill.step(t, u64::from(held.id), used, away) && !demo {
                panel.sub = String::new();
            }
        }
        // For later warnings of our own: what the game's lamps and gauges really do.
        if test.is_some() {
            let body = snap.as_ref().map(|s| ([s.oxygen, s.hunger, s.thirst].map(|v| v.map(|v| (v * 10.0) as i32)), s.drugs, s.breathable, s.crime));
            let now = (ship.map_or([0; 10], |s| s.lamps), body);
            if now != told_lamps {
                if let Some(test) = &mut test {
                    test.event("lamps", &format!("power, weapons, thrusters, shields, cooling, quantum, radar, near, hit, missile {:?}; tenths of oxygen, food, water, then drugs, air, crime {:?}", now.0, now.1));
                }
                told_lamps = now;
            }
        }
        let key = |id: &str| mapper.binds.iter().find(|b| b.id == id).map_or(0, |b| b.buttons);
        let helmet_key = key("helmet");
        // What you do with a ship every time, what you came for, and the ground.
        let approach = engine.approach.filter(|_| settings.flag("hud.landing"));
        let list = routine.step(t, ship.filter(|_| mapper.place().context == map::Context::Ship), engine.approach.is_some()).filter(|_| settings.flag("hud.lists"));
        let tracked = game.as_ref().and_then(|(r, _)| r.contract.borrow().current().and_then(|c| c.details.clone())).map(|d| sc_edge::contract::Contract {
            title: d.title.clone(),
            objective: d.current_objective.as_ref().map(|o| o.text.clone()).unwrap_or_default(),
            done: d.objectives_completed,
            of: d.objectives_total,
            ends: d.ends_at_unix_ms,
        });
        let l1 = sc_edge::buttons::bit("l1");
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
        let (contract_line, news) = contract.step(t, tracked.as_ref().filter(|_| snap.is_some()), panel.held & l1 != 0, now);
        // The inventory or the map opened from the seat is no getting up.
        let at_controls = match mapper.place().context {
            map::Context::Ship => true,
            map::Context::Bag | map::Context::Mobi => seated.sitting() && !step.layer.on_foot(),
            _ => false,
        };
        #[cfg(windows)]
        let clip_down = clip_keys.each_ref().map(|k| !k.is_empty() && sc_edge::win::keys_down(k));
        #[cfg(not(windows))]
        let clip_down = clip_keys.each_ref().map(|_| false);
        for m in logbook.step(now as f64 / 1000.0, settings.flag("ideas.logbook"), real.as_ref().filter(|_| !demo).and(snap.as_ref()), ship.filter(|_| at_controls || mapper.place().context == map::Context::Car), &news_told) {
            use sc_edge::logbook::Moment;
            let (key, what, after) = match m {
                Moment::Arrived => ("clips.auto_jump", "the jump", 6.0),
                Moment::Landed => ("clips.auto_landing", "the landing", 4.0),
                Moment::Lost => ("clips.auto_lost", "your ship is lost", 5.0),
                Moment::Died => ("clips.auto_lost", "how it ended", 4.0),
            };
            if settings.flag(key) {
                clips.moment(t, what, after);
            }
        }
        if trick.fought && settings.flag("clips.auto_fight") {
            clips.moment(t, "the fight", 0.0);
        }
        if clips.step(t, &settings, mapper.clipping(), clip_down, real.is_some() && !demo, held.vr && headset.filmable(), &mut |s| notes.say(s)).tick {
            engine.tick(t);
        }
        if overlay::unseen(clips.filming() && !settings.flag("clips.hud")) {
            notes.say("Clips: Windows does not let the HUD be left out of the picture.");
        }
        if live_set.0 != settings.revision() {
            live_set = (settings.revision(), LiveSet::read(&settings));
            sc_edge::sway::weight(live_set.1.weight);
        }
        let set = &live_set.1;
        let holds = set.liquid && draw::liquid::holds(fonts.design);
        // The craft you steer, seen while neither mobiGlas nor the map is in front of it.
        let steers = matches!(mapper.place().context, map::Context::Ship | map::Context::Car);
        let (mut craft_now, sounds) = watch.step(t, live::Seen {
            ship: ship.filter(|_| steers || at_controls),
            in_view: steers,
            sticks: input.sticks,
            approach: engine.approach,
            pull: engine.pull_up.filter(|_| at_controls),
            tick: engine.landing_tick,
            tanks: holds && fonts.detail != draw::Detail::Quiet,
        }, &set.wishes);
        if hidden && !watch.tries() {
            craft_now = live::Now::default();
        }
        if editing {
            craft_now = live::sample(&set.wishes, false);
        }
        // The middle of the compact design would say in words what stands above it in a picture.
        let twice = craft_now.craft.is_some() && !craft_now.hurt_only && !editing && fonts.design == draw::Design::Compact;
        let facts = hud::Facts {
            torch: mapper.torch,
            laser: mapper.laser,
            theater: held.theater,
            helmet: held.helmet,
            lights: ship.map(|s| s.lights),
            engines: ship.map(|s| !s.engines_off),
            guns: ship.map(|s| !s.weapons_off),
            shields: ship.map(|s| !s.shields_off),
            power: ship.and_then(|s| s.power),
            decoys: ship.and_then(|s| s.decoys),
            noise: ship.and_then(|s| s.noise),
            // 2 and 3 are on the way out and out.
            gear: ship.and_then(|s| s.gear).filter(|&g| g != 0).map(|g| g == 2 || g == 3),
            vtol: ship.and_then(|s| s.vtol).filter(|&v| v != 0).map(|v| v == 2 || v == 3),
            decoupled: ship.map(|s| s.decoupled),
            nav: ship.filter(|s| !s.ground).and_then(|s| s.nav()),
            ready: ship.is_some_and(|s| s.quantum_ready()),
            missile: warning,
            lit: t.fract() < 0.5,
            low: engine.low,
            medgun: held.medgun,
            travel: ship.filter(|s| s.quantum == snapshot::Quantum::Traveling as i32 && !step.layer.on_foot()).map(|s| hud::travel_line(s.eta, s.distance, &s.destination)),
            unshielded: ship.is_some_and(|s| sc_edge::ship::unshielded(&s.class)),
            // 1 is NAV, 2 SCM, 3 stealth.
            stealth: ship.is_some_and(|s| s.master == 3),
            wings: ship.and_then(|s| s.wings).filter(|&w| w != 0).map(|w| w == 2 || w == 3),
            doors: ship.and_then(|s| s.doors),
            // Not when your own shots say otherwise.
            armistice: snap.as_ref().is_some_and(|s| s.armistice) && !engine.disbelieves(),
            group: ship.map(|s| s.group.to_lowercase()).filter(|g| !g.is_empty() && fonts.design != draw::Design::Strip),
            spool: ship.filter(|_| !step.layer.on_foot()).and_then(snapshot::Ship::on_the_way),
            notice: notices.step(t, snap.as_ref().filter(|_| settings.flag("hud.notices")), held.helmet).map(|n| (if n.helmet { helmet_key } else { 0 }, n.text)).filter(|_| clips.said(t).is_none()).or_else(|| clips.said(t).map(|s| (0, s.to_owned()))),
            drugged: snap.as_ref().is_some_and(|s| s.drugs >= 2),
            lamp: ship.and_then(|s| s.lamp),
            wall: engine.wall,
            tanks: snap.as_ref().filter(|_| holds).map_or([None; 2], |s| hud::tanks(s, step.layer.on_foot())),
            gauges: snap.as_ref().filter(|_| gauged && !twice).map_or_else(Vec::new, |s| hud::gauges(s, step.layer.on_foot())),
            faces: ship.filter(|_| gauged && !twice && !step.layer.on_foot()).map_or_else(Vec::new, hud::faces),
            options: if mapper.menu.is_some() {
                let much = |key: &str| format!("{}%", settings.number(&format!("haptics.{key}")));
                let on = |v: bool| if v { "on" } else { "off" }.to_owned();
                let mut all = vec![("HUD design", own.clone()), ("HUD amount", settings.text("hud.detail")), ("triggers +", much("triggers")), ("rumble +", much("rumble")), ("gyro aim", on(settings.flag("play.gyro")))];
                all.extend(ship.iter().flat_map(|s| &s.set).map(|(name, v)| (*name, on(*v))));
                all
            } else {
                Vec::new()
            },
            // The box with the height says the same, and better.
            ground: approach.filter(|_| set.wishes.height.is_none()).map(|a| a.line()),
            gear_up: if approach.is_some_and(|a| a.gear_up && a.height < 100.0) { key("gear") } else { 0 },
            contract: contract_line.filter(|_| settings.flag("hud.contract")),
            steps: list.as_ref().map(|l| hud::Steps::of(l, &mapper)),
            boot: seated.step(t, snap.is_some() && at_controls, ship).filter(|_| settings.flag("hud.boot")),
            hurt: Some(hurt.step(t, snap.as_ref(), step.layer.on_foot())).filter(|_| settings.flag("hud.hits")).unwrap_or_default(),
            clears: settings.flag("hud.alarm"),
        };
        if let Some(test) = &mut test {
            let step = list.as_ref().map(|l| format!("{}: {}", l.title, l.next().map_or("done", |i| i.word)));
            if step != told_step {
                test.event("list", step.as_deref().unwrap_or("-"));
                told_step = step;
            }
            if approach.is_some() != told_ground {
                test.event("ground", &approach.map_or_else(|| "-".into(), |a| a.line()));
                told_ground = approach.is_some();
            }
            // What came up by itself: a seat's check, a missile, and what hits cost.
            let moment = (facts.boot.as_ref().map(|b| b.number), warning, facts.hurt.clone());
            if moment != told_moment {
                if moment.0.is_some() && moment.0 != told_moment.0 {
                    test.event("seat", &facts.boot.iter().flat_map(|b| &b.lines).map(|l| format!("{} {}", l.what, l.how)).collect::<Vec<_>>().join(", "));
                }
                if moment.1 != told_moment.1 {
                    test.event("missile", &format!("{} decoys {:?} noise {:?}", if warning { "coming" } else { "gone" }, facts.decoys, facts.noise));
                }
                if moment.2 != told_moment.2 && !moment.2.is_empty() {
                    test.event("hit", &moment.2.iter().map(|(n, v, was)| format!("{n} {was} to {v}")).collect::<Vec<_>>().join(", "));
                }
                told_moment = moment;
            }
        }
        hud::mark(&mut panel, &facts);
        trick = tricks.step(t, &settings, &mut panel, &sc_edge::tricks::Round {
            now: now as f64 / 1000.0,
            ship: ship.filter(|_| steers || at_controls),
            steers,
            on_foot: step.layer.on_foot(),
            armistice: facts.armistice,
            missile: warning,
            shots: seen_shots,
            fires: input.pull[1] > 140 && (step.layer.on_foot() && mapper.place().tags.contains(&"weapon") || steers && ship.is_some_and(|s| s.guns && !s.weapons_off)),
            hurt: !facts.hurt.is_empty(),
            finger: finger.is_some(),
            heard: &news_told,
            gear: key("gear"),
            minutes: watch.left,
        });
        (engine.shift, engine.wind) = (trick.shift, trick.wind);
        // The co-pilot and the ground's sounds, but not into an open microphone.
        let output = settings.text("voice.pilot");
        let mut urgent = None;
        match sounds.filter(|_| !mic_on && !talking) {
            Some(Do::Say(say)) => urgent = Some(say),
            // Of a low tank the co-pilot speaks.
            Some(Do::Play(note)) if note != Note::Low || output == "off" => {
                let words = |loud| sc_edge::beep::sound(note, loud);
                let on_pad = set.beeps.1 && pad.as_mut().is_some_and(|p| p.beep(&words(1.0), set.loud));
                #[cfg(windows)]
                if set.beeps.0 || set.beeps.1 && !on_pad {
                    beeper.play(words(set.loud));
                }
                let _ = on_pad;
            }
            _ => {}
        }
        if !mic_on && !talking && (output != "off" || try_voice) {
            use sc_edge::copilot::{self, Known, Say};
            use sc_edge::contract::News;
            let voice = settings.text("voice.pilot_voice");
            let known = Known {
                approach: engine.approach,
                helmet: held.helmet,
                flying: mapper.place().context == map::Context::Ship,
                objective: news == Some(News::Objective),
                minutes: news == Some(News::Minutes(10)),
                all_set: list.as_ref().is_some_and(|l| l.title == "Take-off" && l.next().is_none()),
            };
            let line = copilot.step(t, snap.as_ref(), known, settings.flag("voice.pilot_heights"), |say| copilot::long(&voice, say));
            if let Some(say) = if std::mem::take(&mut try_voice) { Some(Say::Hello) } else { urgent.filter(|_| output != "off").or(line) } {
                let loud = settings.number("voice.pilot_volume") as f32 / 100.0;
                let words = copilot::sound(&voice, say, if output == "controller" { 1.0 } else { loud });
                let on_pad = output == "controller" && pad.as_mut().is_some_and(|p| p.speak(&words, loud));
                #[cfg(windows)]
                if !on_pad {
                    talker.say(words);
                }
                if let Some(test) = &mut test {
                    test.event("co-pilot", &format!("{say:?}{}", if on_pad { " on the pad" } else { "" }));
                }
            }
        }
        // What came in as an answer, read aloud; your own voice comes first.
        let hear_it = !settings.take("voice", |n| n == "aloud-try").is_empty();
        let mut answers = test.as_mut().map(|t| t.take_aloud()).unwrap_or_default();
        answers.extend(helper.take_aloud());
        let wanted = match settings.text("voice.aloud").as_str() {
            "always" => true,
            "in-headset" => held.vr,
            _ => false,
        };
        if !wanted {
            answers.clear();
        }
        if hear_it {
            answers = vec!["Answers sound like this. Hold any talk button and I am quiet.".to_owned()];
        }
        if let Some(a) = &aloud {
            use sc_edge::voice::aloud::{How, VOICES};
            if talking || hear_it {
                a.stop();
            }
            for text in &answers {
                let voice = settings.text("voice.aloud_voice");
                a.say(text, How {
                    voice: VOICES.iter().position(|v| *v == voice).unwrap_or(0),
                    speed: settings.number("voice.aloud_speed") as f32 / 100.0,
                    loud: settings.number("voice.aloud_volume") as f32 / 100.0,
                });
                if let Some(test) = &mut test {
                    test.event("aloud", text);
                }
            }
        }
        let mode = panel.badge.clone();
        let accent = fonts.maker.map_or_else(|| fonts.look.accent(panel.accent), |m| m.colour());
        panel.status = format!("{}{}   {pad_word}   {game_word}", clips.mark(t).map_or_else(String::new, |m| format!("{m}   ")), mapper.touchpad_word());
        if refused.is_some() {
            panel.status = "EDGE NOT HIDDEN: APP BUTTONS OFF".to_owned();
        }
        if demo {
            panel.status = format!("{}   {pad_word}", demo::SCENES[walk.at].name.to_uppercase());
        }
        #[cfg(windows)]
        {
            let down = sc_edge::win::keys_down(&hud_key);
            if down && !hud_key_was {
                hidden = !hidden;
                notes.say(if hidden { "HUD hidden." } else { "HUD shown." });
            }
            hud_key_was = down;
        }
        // Only you hide the strip: a guess that the game's menu is up once made it vanish in play.
        if try_moments.is_some_and(|since| !sc_edge::moments::show(since.elapsed().as_secs_f64(), &mut panel)) {
            try_moments = None;
        }
        let panel = (!hidden).then_some(panel);
        let (alert, pressed) = test.as_mut().map(|t| t.boxes()).unwrap_or_default();
        #[cfg(windows)]
        {
            let down = sc_edge::win::keys_down(&chat_key);
            if down && !chat_key_was {
                chat_hidden = !chat_hidden;
            }
            chat_key_was = down;
            let down = sc_edge::win::keys_down(&layout_key);
            if down && !layout_key_was {
                editing = !editing;
                overlay::edit(editing);
                notes.say(if editing { "Layout: drag the boxes, wheel to resize; the same keys lock them." } else { "Layout locked." });
            }
            layout_key_was = down;
        }
        #[cfg(not(windows))]
        let _ = (&chat_key, &layout_key, &mut chat_key_was, &mut layout_key_was, &mut chat_hidden, &mut editing);
        // While the layout is edited every box is up, so that each can be placed.
        let sample = |name: &str| format!("{name}: drag to move, wheel to resize");
        let rev = test.as_ref().map_or(0, |t| t.chat_rev);
        let (helper_rev, answers) = helper.hud();
        if told_chat != Some((rev, helper_rev, hidden || chat_hidden, editing)) {
            let news = told_chat.is_none_or(|told| (told.0, told.1) != (rev, helper_rev));
            told_chat = Some((rev, helper_rev, hidden || chat_hidden, editing));
            let said: &[(bool, String)] = test.as_ref().map_or(&[], |t| &t.chat);
            let picture = |scale: f32, editing: bool| if !answers.is_empty() && !(hidden || chat_hidden) {
                // The helper's talk is the newer one while it has something fresh.
                Some(draw::chat_with(&fonts, &answers, "AI", scale))
            } else if editing && said.is_empty() {
                Some(draw::chat(&fonts, &[(false, sample("chat"))], scale))
            } else {
                (!said.is_empty() && !(hidden || chat_hidden) || editing).then(|| draw::chat(&fonts, said, scale))
            };
            publish(&talk, picture(window_scale, editing));
            // In the headset only for as long as it takes to read.
            if (news || hidden || chat_hidden) && headset.wanted() {
                let secs = if answers.is_empty() { 30 } else { settings.number("helper.stays") as u64 };
                headset.talk(picture(1.25 * fonts.look.scale() * headset.drawn_size(), false), secs);
            }
        }
        // Boxes in the headset are drawn at its own scale, whatever the screen is.
        let on_visor = { let v = headset.visor(); if v.on { v.size } else { 1.0 } };
        // While the sticks change its size, the parts stay as they are drawn and are only stretched.
        if visor_edit.is_none() {
            headset.drawn(on_visor * headset.sharper());
        }
        let vr_scale = 1.25 * fonts.look.scale() * headset.drawn_size();
        let boxes = (alert, pressed, editing);
        // Without helmet the visor is gone and the strip with it: what is urgent stands alone then.
        let urgent = bare.then(|| if warning { Some("A missile is coming".to_owned()) } else { facts.notice.as_ref().map(|n| n.1.clone()) }).flatten();
        if boxes != told_boxes || urgent != told_urgent {
            let small = |text: &Option<String>, name: &str| {
                let red = text.as_ref().is_some_and(|l| l.starts_with("REC") || l.contains("DAMAGED") || l.contains("NO SOUND"));
                let text = if editing { Some(sample(name)) } else { text.clone().filter(|_| !hidden) };
                text.map(|l| draw::boxed(&fonts, &l, red, window_scale))
            };
            publish(&alert_box, small(&boxes.0, "alerts"));
            let red = boxes.0.as_ref().is_some_and(|l| l.starts_with("REC") || l.contains("DAMAGED") || l.contains("NO SOUND"));
            headset.alert(urgent.as_ref().map(|l| (l, true)).or(boxes.0.as_ref().map(|l| (l, red))).filter(|_| !hidden).map(|(l, red)| draw::boxed(&fonts, l, red, vr_scale)));
            publish(&presses_box, small(&boxes.1, "presses"));
            told_boxes = boxes;
            told_urgent = urgent;
        }
        let marked = keyboard.open.then(|| keyboard.marked());
        let marked_now = marked.or(editing.then_some((4, 1)));
        // One box for both, as the keyboard and the voice button never go together.
        let card = marked_now.map(|at| Card::Keys(at, draw::Spoken { now: dictate.now(), line: dictate.line().to_owned(), back: keyboard.spoken().0 })).or_else(|| {
            let when = settings.text("voice.list");
            if hidden || when == "off" {
                return None;
            }
            let (place, by_name) = (mapper.place(), &mapper.direct);
            let (list, ready, verdict) = match voice.list(t) {
                Some((list, verdict)) => (list.to_vec(), true, verdict),
                None if when == "mute-held" && voice_options.commands && mapper.sheet == map::Sheet::Comms => (voice.offered(&voice_options, |c| place.is(&c.places) && (!c.nameless() || by_name.contains(&c.cmd))), false, None),
                None => return None,
            };
            let on = list.iter().map(|c| hud::switched(&c.id, &facts)).collect();
            (!list.is_empty()).then_some(Card::Say(list, on, ready, verdict))
        });
        if card != told_card {
            let picture = |scale: f32| card.as_ref().map(|c| match c {
                Card::Keys(at, spoken) => draw::keyboard(&fonts, *at, spoken, scale),
                Card::Say(list, on, ready, verdict) => draw::spoken::commands(&fonts, list, *ready, *verdict, |id| list.iter().position(|c| c.id == id).and_then(|i| on[i]), accent, scale),
            });
            publish(&keys_box, picture(window_scale));
            headset.keys(if marked.is_none() && editing { None } else { picture(vr_scale) });
            told_card = card;
        }
        // The tiles above the strip are a picture of their own, which moves by itself.
        let style = draw::motion::Style::named(&settings.text("hud.popups"));
        let trying = try_popups.and_then(|since| draw::motion::scene(since.elapsed().as_secs_f64()));
        if trying.is_none() {
            try_popups = None;
        }
        let pulled = trying.as_ref().map_or(mapper.pulls(input.pull)[1], |s| (s.2 * 255.0) as u8);
        if pulled.abs_diff(told_pull) > 4 || (pulled == 0) != (told_pull == 0) {
            told_pull = pulled;
            popups.pull(f32::from(pulled) / 255.0);
        }
        // Hidden, the HUD has only what is being tried, in the last look it had.
        let look = panel.as_ref().or(last_look.as_ref().filter(|_| trying.is_some() || editing));
        let up = look.map(|p| {
            let only = |pops, glow| hud::Panel { pops, glow, steps: None, bars: Vec::new(), alarm: false, ..p.clone() };
            match &trying {
                Some((pops, glow, _)) => only(pops.clone(), *glow),
                None if editing => only(vec![hud::Chip::new(0, "", &sample("popups"))], None),
                None => p.clone(),
            }
        });
        let now_up = Some((up.as_ref().map(|p| (p.pops.clone(), p.glow, p.steps.clone(), p.bars.clone(), p.alarm, p.accent, p.tone)), style, design));
        if now_up != told_popups {
            told_popups = now_up;
            popups.set(up.map_or_else(Vec::new, |p| draw::motion::tiles(&fonts, &p, window_scale)), style, window_scale);
        }
        // Switched on just now: it has seen nothing yet.
        if headset.wanted() != told_vr {
            told_vr = !told_vr;
            (told_panel, told_card) = (None, None);
        }
        if hud_set.0 != settings.revision() {
            hud_set = (settings.revision(), ["hud.part_middle", "hud.part_left", "hud.part_right", "hud.part_more"].map(|n| settings.flag(n)), draw::change::Change::named(&settings.text("hud.change")), draw::change::Finish::named(&settings.text("hud.finish")), settings.number("hud.curve") as f32 / 100.0, Some((settings.number("hud.rest") as f32, settings.number("hud.rest_left") as f32 / 100.0)).filter(|r| r.0 > 0.0), settings.flag("hud.boot"));
        }
        let (_, parts, change, finish, curve, rest, boot) = hud_set;
        // The boxes that move with the craft. What is drawn there is told anew only when it looks otherwise.
        let how_now = (fonts.design, fonts.maker, accent, finish, window_scale.to_bits(), rest, set.sloshes, headset.wanted().then_some(vr_scale.to_bits()), looked_at);
        if told_live_how != Some(how_now) {
            told_live_how = Some(how_now);
            boxes_live.how(live::How { look: draw::live::Look { fonts: fonts.clone(), accent, finish, scale: window_scale }, rest, moves: set.sloshes, headset: headset.wanted().then_some(vr_scale) });
        }
        if craft_now != told_craft {
            boxes_live.show(craft_now.clone());
            told_craft = craft_now;
        }
        last_accent = accent;
        // The phone beside you, a few times a second and only while it looks.
        if t - phone_at > 0.3 && phone.watched() {
            phone_at = t;
            let (place, by_name) = (mapper.place(), &mapper.direct);
            let offered = if settings.flag("phone.press") && snap.is_some() { voice.offered(&voice_options, |c| place.is(&c.places) && (!c.nameless() || by_name.contains(&c.cmd))) } else { Vec::new() };
            let mut words: Vec<(bool, String)> = Vec::new();
            if warning {
                words.push((true, "A missile is coming".into()));
            }
            words.extend(facts.notice.iter().map(|n| (n.0 != 0, n.1.clone())));
            words.extend([&facts.travel, &facts.spool, &facts.ground, &facts.contract].into_iter().flatten().map(|l| (false, l.clone())));
            if facts.armistice {
                words.push((false, "Weapons do not work here".into()));
            }
            phone.tell(&sc_edge::phone::View {
                place: &mode,
                accent,
                snap: snap.as_ref(),
                ship: ship.filter(|_| steers || at_controls),
                on_foot: step.layer.on_foot(),
                minutes: watch.left,
                notes: words,
                buttons: offered.iter().map(|c| (c.id.as_str(), c.t.as_str(), hud::switched(&c.id, &facts))).collect(),
            }.json());
        }
        // The visor belongs to the helmet, and goes with a hidden HUD too.
        let wrapped = headset.helmet(held.helmet != Some(false) && !hidden);
        bare = wrapped && held.helmet == Some(false) && headset.wanted();
        let gun_pull = f32::from(input.pull[1]) / 255.0;
        let stick = (f32::from(input.sticks[0]) - 128.0).hypot(f32::from(input.sticks[1]) - 128.0) / 128.0;
        deck.step(t, &settings, &around(&fonts, accent, finish, window_scale, headset.wanted().then_some(vr_scale), hidden, editing), &headset, extras::Sight {
            now: now as f64 / 1000.0,
            snap: snap.as_ref(),
            heard: &news_told,
            ship: ship.filter(|_| steers || at_controls),
            in_view: steers || step.layer.on_foot() && !matches!(mapper.place().context, map::Context::Bag | map::Context::Mobi),
            on_foot: step.layer.on_foot(),
            helmet: held.helmet,
            gun: mapper.place().tags.contains(&"weapon"),
            pull: gun_pull,
            wall: step.r2_point.map(|v| f32::from(v) / 255.0),
            shots: seen_shots,
            walk: if stick < 0.12 { 0.0 } else { stick.min(1.0) },
            sprint: seen.buttons & sc_edge::buttons::bit("l3") != 0,
            wiped: false,
        }, input.touch);
        let how = sc_edge::screen::How {
            scale: window_scale,
            span: across,
            split,
            parts,
            change,
            finish,
            curve,
            editing,
            headset: headset.wanted().then_some(vr_scale),
            visor: wrapped,
            rest,
            boot,
            slosh: set.sloshes,
            rim: set.rim,
            broken: trick.broken,
        };
        if told_how.as_ref() != Some(&how) {
            screen.how(how.clone());
            told_how = Some(how);
        }
        if panel != told_panel {
            screen.show(panel.clone());
            last_look = panel.clone().or(last_look);
            told_panel = panel;
        }
        stood = Some(facts);
    }
    if let Some(p) = &mut pad {
        let _ = p.write(None);
    }
    seen_things.write();
    tricks.write();
    logbook.write();
    clips.end();
    if fetching.iter().any(|f| f.way().end.is_none()) {
        fetch::stop();
    }
    let _ = std::fs::remove_file(home.address());
    #[cfg(windows)]
    tray::remove();
    // Keys let go and the virtual pad gone before Windows may end the program.
    #[cfg(windows)]
    {
        let goes_on = matches!(&end, End::Again(switches) if !switches.contains(&desk::WAIT));
        if let Some(h) = out.as_mut().and_then(|o| o.hidden.as_mut()).filter(|_| goes_on) {
            if let Err(e) = h.by.hand_over(&h.pads) {
                notes.say(&format!("WARNING: the Edge is seen by other programs until the app is back: {e}"));
            }
        }
        drop(out);
        // Also what a copy before this one handed over, where this one had no use for it.
        if !goes_on {
            if let Err(e) = sc_edge::win::Hider::restore(&home.hidden()) {
                notes.say(&format!("WARNING: the Edge is still hidden from other programs: {e}. Start the app and quit it again."));
            }
        }
    }
    clips.finish(&settings, &mut |s| notes.say(s));
    STOPPED.store(true, SeqCst);
    Ok(end)
}

fn the_log(c: &config::Config) -> Option<PathBuf> {
    if c.game_log == "auto" { gamelog::find() } else { Some(PathBuf::from(&c.game_log)) }
}

/// A test's folder, with the game's D-BOX feed written into it as well: about 6 MB a minute.
fn new_test(home: &Home, game_log: Option<PathBuf>, feed: &Option<dbox::server::Recorder>, notes: &Notes) -> Result<testing::Session, String> {
    home.thin_feeds();
    let session = testing::Session::new(&home.tests(), game_log)?;
    if let Some(feed) = feed {
        feed.record(Some(&session.dir.join("dbox.jsonl")));
    }
    notes.say(&format!("Test mode: everything is written to {}", session.dir.display()));
    Ok(session)
}

fn publish(to: &Shown, picture: Option<draw::Picture>) {
    let mut s = to.lock().unwrap_or_else(|e| e.into_inner());
    *s = (s.0 + 1, picture);
}

/// sc-edge.toml's values, which a setting you have not touched keeps to.
fn older(s: &Settings, c: &config::Config) {
    for (name, n) in [("touchpad", c.touchpad), ("triggers", c.triggers), ("rumble", c.rumble), ("light", c.light), ("master", c.master), ("weapons", c.weapons), ("hits", c.hits), ("vehicle", c.vehicle), ("alerts", c.alerts), ("steps", c.steps), ("tractor", c.tractor), ("engine_hum", c.engine_hum)] {
        s.set_base(name, i64::from(n));
    }
    for (name, on) in [("only_in_game", c.only_in_game), ("controls", c.controls), ("hide_pad", c.hide_pad), ("held_item", c.held_item), ("dbox", c.dbox)] {
        s.set_base(name, on);
    }
    s.set_base("display", c.display.clone());
}

/// The settings window's values into the app's own. A missing page leaves sc-edge.toml's value alone.
fn take_up(c: &mut config::Config, s: &Settings) {
    let number = |id: &str, was: u32| s.value(id).and_then(|v| v.as_float().or_else(|| v.as_integer().map(|i| i as f64))).map_or(was, |n| n.max(0.0).round() as u32);
    let flag = |id: &str, was: bool| s.value(id).and_then(|v| v.as_bool()).unwrap_or(was);
    c.touchpad = number("general.touchpad", c.touchpad);
    c.only_in_game = flag("general.only_in_game", c.only_in_game);
    c.controls = flag("general.controls", c.controls);
    c.hide_pad = flag("general.hide_pad", c.hide_pad);
    c.held_item = flag("general.held_item", c.held_item);
    c.dbox = flag("general.dbox", c.dbox);
    if let Some(d) = s.value("hud.display").and_then(|v| v.as_str().map(str::to_owned)) {
        c.display = d;
    }
    for (id, to) in [("master", &mut c.master), ("triggers", &mut c.triggers), ("rumble", &mut c.rumble), ("light", &mut c.light), ("weapons", &mut c.weapons), ("hits", &mut c.hits), ("vehicle", &mut c.vehicle), ("alerts", &mut c.alerts), ("steps", &mut c.steps), ("tractor", &mut c.tractor), ("engine_hum", &mut c.engine_hum)] {
        *to = number(&format!("haptics.{id}"), *to);
    }
}

fn strengths(c: &config::Config, s: &Settings) -> Strengths {
    let percent = |p: u32| p.min(400) as f32 / 100.0;
    let m = percent(c.master);
    Strengths { triggers: percent(c.triggers) * m, rumble: percent(c.rumble) * m, light: percent(c.light), engine: percent(c.engine_hum), weapons: percent(c.weapons), hits: percent(c.hits), vehicle: percent(c.vehicle), alerts: percent(c.alerts), steps: percent(c.steps) * m, tractor: percent(c.tractor), landing: s.number("haptics.landing") as f32 / 100.0, body: s.number("haptics.body") as f32 / 100.0, cruise: s.number("haptics.cruise") as f32 / 100.0, pullup: s.number("haptics.pullup") as f32 / 100.0 }
}

/// The weapons and ships you have had, so that the window can offer each its own profile.
struct Seen {
    file: PathBuf,
    weapons: std::collections::BTreeSet<String>,
    guns: std::collections::BTreeSet<String>,
    ships: std::collections::BTreeSet<String>,
}

impl Seen {
    fn read(file: &std::path::Path) -> Self {
        let t: toml::Table = std::fs::read_to_string(file).ok().and_then(|t| t.parse().ok()).unwrap_or_default();
        let list = |k: &str| t.get(k).and_then(|v| v.as_array()).into_iter().flatten().filter_map(|v| v.as_str().map(str::to_owned)).collect();
        Seen { file: file.to_owned(), weapons: list("weapons"), guns: list("guns"), ships: list("ships") }
    }

    fn note(&mut self, held: &Held, game: Option<&snapshot::Snapshot>) {
        let mut new = false;
        if sc_edge::arms::modes(&held.class).is_some() && !self.weapons.contains(&held.class) {
            new = self.weapons.insert(held.class.clone());
        }
        if let Some(ship) = game.and_then(|s| s.ship.as_ref()).filter(|s| !s.class.is_empty() && !self.ships.contains(&s.class)) {
            new = self.ships.insert(ship.class.clone()) || new;
        }
        for weapon in game.and_then(|s| s.ship.as_ref()).into_iter().flat_map(|s| &s.weapons) {
            let key = sc_edge::tune::gun_key(&weapon.name);
            if !key.is_empty() && !self.guns.contains(&key) {
                new = self.guns.insert(key) || new;
            }
        }
        if new {
            self.write();
        }
    }

    fn write(&self) {
        let list = |s: &std::collections::BTreeSet<String>| toml::Value::Array(s.iter().cloned().map(Into::into).collect());
        let mut t = toml::Table::new();
        t.insert("weapons".into(), list(&self.weapons));
        t.insert("guns".into(), list(&self.guns));
        t.insert("ships".into(), list(&self.ships));
        let _ = std::fs::write(&self.file, t.to_string());
    }

    fn status(&self, trying: Option<&str>, learned: &str) -> serde_json::Value {
        let row = |id: String, name: String| serde_json::json!({ "id": id, "name": name });
        let weapons: Vec<_> = sc_edge::tune::WEAPON_ROWS.iter().map(|w| row(w.0.into(), w.1.into())).collect();
        let guns: Vec<_> = self.guns.iter().map(|g| row(g.clone(), g.replace('_', " "))).collect();
        let ships: Vec<_> = self.ships.iter().map(|c| row(c.to_ascii_lowercase(), weapon_name(c))).collect();
        let makers: Vec<_> = sc_edge::hum::MAKERS.iter().map(|(id, name)| row((*id).into(), (*name).into())).collect();
        serde_json::json!({ "trying": trying, "learned": learned, "weapons": weapons, "guns": guns, "ships": ships, "makers": makers })
    }
}

/// What the controls files say.
struct Controls0 {
    binds: Vec<map::Bind>,
    waits: map::Timing,
    feel: map::Tuning,
}

impl Controls0 {
    fn put(self, mapper: &mut Mapper) {
        mapper.binds = self.binds;
        mapper.set_timing(self.waits);
        mapper.set_tuning(self.feel);
    }
}

/// What is in the box above the strip: the pad's keyboard, or what can be said and what became of it.
#[derive(Clone, PartialEq)]
enum Card {
    Keys((usize, usize), draw::Spoken),
    Say(Vec<sc_edge::voice::commands::Command>, Vec<Option<bool>>, bool, Option<sc_edge::voice::Verdict>),
}

/// The voice page's values. The microphone cable takes a restart, the rest is taken up at once.
fn voice_from(s: &Settings, commands: &[String]) -> sc_edge::voice::Options {
    let mut o = sc_edge::voice::Options::default();
    if s.number("voice.gain") > 0.0 {
        o.prox = s.flag("voice.prox");
        o.commands = s.flag("voice.commands");
        o.device = s.text("voice.mic");
        o.gain = s.number("voice.gain") as u32;
        o.sure = s.number("voice.sure") as u32;
        for id in commands {
            if !s.row_flag("voice.command", id, "on") {
                o.off.push(id.clone());
            }
            let phrase = s.row_text("voice.command", id, "phrase");
            if !phrase.is_empty() {
                o.phrases.insert(id.clone(), phrase);
            }
        }
    }
    o
}

fn reach_now(s: &Settings) -> Reach {
    Reach::named(&s.text("general.reach"))
}

/// The "Aim and fly" page's values.
fn play_from(s: &Settings) -> map::Play {
    map::Play {
        gyro: if s.flag("play.gyro") { map::Play::default().gyro * s.number("play.gyro_speed") as f32 / 100.0 } else { 0.0 },
        gyro_turret: s.flag("play.gyro_turret"),
        gyro_waits: s.flag("play.gyro_waits"),
        invert: [s.flag("play.gyro_flip_x"), s.flag("play.gyro_flip_y")],
        limiter: s.number("play.limiter") as f32 / 100.0,
    }
}

/// The direct commands for the settings window, and what the game last said to each.
fn publish_commands(s: &Settings, answers: serde_json::Map<String, serde_json::Value>) {
    let all: Vec<_> = sc_edge::direct::COMMANDS.iter().map(|c| serde_json::json!({ "id": c.0, "name": c.1 })).collect();
    s.publish("play", serde_json::json!({ "commands": all, "answers": answers }));
}

/// The colour of the layer or panel you are in.
fn layer_colour(m: &Mapper, look: &Look) -> Option<[u8; 3]> {
    use map::Sheet;
    if m.off {
        return None;
    }
    Some(match m.sheet {
        Sheet::Comms => look.colour("comms", [0, 255, 90]),
        Sheet::Rotate => look.colour("tractor", [150, 60, 255]),
        Sheet::Camera | Sheet::AdvCam | Sheet::Ps => look.colour("normal", [0, 160, 255]),
        Sheet::Main if m.interacting() => [255, 255, 255],
        Sheet::Main if matches!(m.place().context, map::Context::Bag | map::Context::Mobi) => look.colour("normal", [0, 160, 255]),
        Sheet::Main => return None,
    })
}

/// The buttons' table: the one inside, or one of your own beside the program; your changes in sc-user go before it.
fn load_controls(dir: &std::path::Path, user: &std::path::Path, scan: bool) -> Result<Controls0, String> {
    let table = dir.join("sc-controls.toml");
    let mut binds = Vec::new();
    let (mut waits, mut feel) = (map::Timing::default(), map::Tuning::default());
    for (file, needed) in [(user.join("my-controls.toml"), false), (table, true)] {
        let text = match std::fs::read_to_string(&file) {
            Ok(t) => t,
            Err(_) if !needed => continue,
            Err(_) => map::OWN.to_owned(),
        };
        let bad = |e| format!("{}: {e}", file.display());
        binds.extend(map::read(&text).map_err(bad)?);
        let w = map::timing(&text).map_err(bad)?;
        waits = map::Timing { hold: waits.hold.or(w.hold), double: waits.double.or(w.double), latch: waits.latch.or(w.latch), guard: waits.guard.or(w.guard) };
        let f = map::tuning(&text).map_err(bad)?;
        feel = map::Tuning { stick_speed: feel.stick_speed.or(f.stick_speed), pad_speed: feel.pad_speed.or(f.pad_speed), trigger_curve: feel.trigger_curve.or(f.trigger_curve), stick_curve: feel.stick_curve.or(f.stick_curve), look_speed: feel.look_speed.or(f.look_speed), look_curve: feel.look_curve.or(f.look_curve) };
    }
    if scan {
        // After yours, which may have another use for the two.
        binds.extend(map::read(map::SCAN).map_err(|e| format!("R1 + R3: {e}"))?);
    }
    Ok(Controls0 { binds, waits, feel })
}

/// Sends your own keys where you bound an action to another one in the game.
fn follow_yours(mapper: &mut Mapper, file: &Option<PathBuf>, notes: &Notes) {
    if let Some(xml) = file.as_ref().and_then(|f| std::fs::read_to_string(f).ok()) {
        rebinds::apply(&mut mapper.binds, &rebinds::read(&xml), |s| notes.say(&s));
    }
}

/// When each file that can be changed was last written.
fn stamps(dir: &std::path::Path, user: &std::path::Path, yours: &Option<PathBuf>) -> Vec<(std::path::PathBuf, Option<std::time::SystemTime>)> {
    let mut all = vec![dir.join("sc-controls.toml"), user.join("my-controls.toml"), user.join("hud.toml")];
    all.extend(yours.clone());
    all.extend(std::fs::read_dir(user.join("icons")).into_iter().flatten().flatten().map(|e| e.path()));
    all.into_iter().map(|p| { let t = std::fs::metadata(&p).and_then(|m| m.modified()).ok(); (p, t) }).collect()
}

/// A weapon's name from the game's class name: "behr_rifle_ballistic_01" is "Behr rifle ballistic".
fn weapon_name(class: &str) -> String {
    let words: Vec<&str> = class.split('_').filter(|w| !w.is_empty() && !w.chars().any(|c| c.is_ascii_digit())).collect();
    let mut name = words.join(" ").to_lowercase();
    if let Some(first) = name.get(..1) {
        name = first.to_uppercase() + &name[1..];
    }
    name
}

/// This program's folder and the folders next to it.
#[cfg(windows)]
fn beside(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let others = dir.parent().and_then(|p| std::fs::read_dir(p).ok()).into_iter().flatten();
    std::iter::once(dir.to_owned()).chain(others.flatten().map(|e| e.path()).filter(|p| p != dir)).collect()
}

/// What the game gets: the virtual pad and the keys; the real pad hidden meanwhile.
#[cfg(windows)]
struct Controls {
    /// L2 as the game last got it, for the log.
    aiming: bool,
    pad: sc_edge::win::Virtual,
    keys: sc_edge::win::Keyboard,
    hidden: Option<Hidden>,
    front: (bool, Instant),
    told: bool,
}

/// The real pads kept from the game, and the ones known by now.
#[cfg(windows)]
struct Hidden {
    by: sc_edge::win::Hider,
    pads: Vec<String>,
    file: PathBuf,
    looked: Instant,
}

#[cfg(windows)]
impl Controls {
    fn start(c: &config::Config, home: &Home, notes: &Notes) -> Result<Self, String> {
        let mut hidden = None;
        if c.hide_pad {
            // Before the virtual pad appears, so that the only Sony pad seen is the real one.
            let here = sc_edge::pad::real::present();
            if here.is_empty() {
                return Err("no DualSense found: connect the Edge first, then start the app".into());
            }
            // Those from before too, so that the same Edge is hidden already when it comes back over cable or by air.
            let file = home.user.join("known-pads.txt");
            let pads = sc_edge::pad::known(&format!("{}\n{}", here.join("\n"), std::fs::read_to_string(&file).unwrap_or_default()));
            let by = sc_edge::win::Hider::hide(&pads, &home.hidden()).map_err(|e| format!("the Edge could not be hidden: {e}"))?;
            let checked = check_hidden(&home.user).map_err(|e| format!("{e} (devices: {})", here.join(", ")))?;
            let _ = std::fs::write(&file, pads.join("\n"));
            notes.say(&format!("Checked: {checked}."));
            let kept = by.kept;
            hidden = Some(Hidden { by, pads, file, looked: Instant::now() });
            let running = desk::programs();
            if !kept && running.iter().any(|p| p == "starcitizen.exe") {
                notes.say("WARNING: Star Citizen was already running, so it may still hold the real Edge. Close the game and start it again.");
            }
            if running.iter().any(|p| p == "steam.exe") {
                notes.say("Note: Steam is running. If presses still count twice, close it (Steam Input may hold the Edge).");
            }
        }
        let pad = sc_edge::win::Virtual::new()?;
        notes.say("Virtual Xbox pad ready. Start the game now if it is not running yet.");
        Ok(Controls { aiming: false, pad, keys: Default::default(), hidden, front: (false, Instant::now() - Duration::from_secs(1)), told: false })
    }

    /// Hides a pad that was not there when the app started.
    fn watch(&mut self, notes: &Notes) {
        let Some(h) = self.hidden.as_mut().filter(|h| h.looked.elapsed() > Duration::from_secs(1)) else { return };
        h.looked = Instant::now();
        let new: Vec<String> = sc_edge::pad::real::present().into_iter().filter(|p| !h.pads.iter().any(|k| k.eq_ignore_ascii_case(p))).collect();
        if new.is_empty() {
            return;
        }
        match h.by.also(&new) {
            Ok(_) => notes.say("The Edge came back another way and is hidden there too. Should presses count twice now, restart the game once; from the next start on it is hidden beforehand."),
            Err(e) => notes.say(&format!("WARNING: the Edge came back another way and could not be hidden there: {e}. Presses may count twice.")),
        }
        h.pads.extend(new);
        let _ = std::fs::write(&h.file, h.pads.join("\n"));
    }

    /// Whether another window had the inputs held back.
    fn send(&mut self, out: map::Out, only_in_game: bool, pad_still: bool, notes: &Notes) -> bool {
        // Looked up afresh before anything new goes down: a click meant for the game is not for what took its place.
        if self.front.1.elapsed() > Duration::from_millis(100) || self.keys.adds(&out) {
            self.front = (sc_edge::win::game_in_front(), Instant::now());
        }
        let away = !self.front.0;
        // Another window is in front: nothing is typed or clicked there, and the game's pad lies still.
        let out = if away { out.held_back(only_in_game, pad_still) } else { out };
        if (out.pad.l2 > 48) != self.aiming {
            self.aiming = !self.aiming;
            notes.say(if self.aiming { "L2 to the game: down" } else { "L2 to the game: up" });
        }
        let ok = self.keys.send(&out) & self.pad.send(out.pad).is_ok();
        if !ok && !self.told {
            self.told = true;
            notes.say("WARNING: Windows did not take an input. If the game runs as administrator, start this app as administrator too.");
        }
        away && pad_still
    }
}

#[cfg(windows)]
impl Drop for Controls {
    fn drop(&mut self) {
        self.keys.release();
    }
}

/// Proof that hiding works: a copy of this program, which is not on HidHide's list, tries to open the pad.
#[cfg(windows)]
fn check_hidden(user: &std::path::Path) -> Result<&'static str, String> {
    let copy = user.join("parts").join("sc-edge-probe.exe");
    let _ = std::fs::create_dir_all(user.join("parts"));
    let own = std::env::current_exe().map_err(|e| e.to_string())?;
    std::fs::copy(own, &copy).map_err(|e| format!("it could not be checked that the Edge is hidden: {e}"))?;
    // A moment for HidHide to take the change.
    std::thread::sleep(Duration::from_millis(300));
    let status = std::process::Command::new(&copy).arg("--probe").status();
    let _ = std::fs::remove_file(&copy);
    match status.map_err(|e| format!("it could not be checked that the Edge is hidden: {e}"))?.code() {
        Some(0) => Ok("other programs do not see the real Edge while this runs"),
        Some(12) => Ok("other programs cannot open the real Edge while this runs, though they see its name"),
        Some(10) => Err("the Edge is NOT hidden: another program can still open it".into()),
        _ => Err("it could not be checked that the Edge is hidden".into()),
    }
}

/// Follows Game.log for the item in hand.
fn follow(log: &Mutex<Log>, notes: &Notes, set: &str) {
    let mut tail: Option<Tail> = None;
    let mut looked: Option<Instant> = None;
    loop {
        if looked.is_none_or(|t| t.elapsed() > Duration::from_secs(15)) {
            looked = Some(Instant::now());
            let path = if set == "auto" { gamelog::find() } else { Some(PathBuf::from(set)).filter(|p| p.is_file()) };
            if let Some(path) = path.filter(|p| tail.as_ref().is_none_or(|t| t.path() != p)) {
                notes.say(&format!("Game.log: {}", path.display()));
                tail = Some(Tail::new(path));
            }
        }
        if let Some(tail) = &mut tail {
            if std::mem::take(&mut log.lock().unwrap_or_else(|e| e.into_inner()).clear) {
                tail.hand.clear();
            }
            tail.poll();
            let held = tail.hand.held();
            let mut l = log.lock().unwrap_or_else(|e| e.into_inner());
            // Nobody takes them while the app starts: the newest are enough then.
            l.told.append(&mut tail.told);
            let many = l.told.len().saturating_sub(400);
            l.told.drain(..many);
            if (l.held.vr, l.held.theater) != (held.vr, held.theater) {
                notes.say(&format!("Headset: the game's VR is {}{}.", if held.vr { "on" } else { "off" }, if held.theater { ", on its flat screen" } else { "" }));
                (l.held.vr, l.held.theater) = (held.vr, held.theater);
            }
            if l.held != held {
                let late = tail.lag.map_or(String::new(), |s| format!(", read {:.0} ms after the game's time stamp", s * 1000.0));
                notes.say(&format!("In hand: {} ({}){late}", held.kind.name(), if held.class.is_empty() { "-" } else { &held.class }));
                l.held = held;
            }
            l.found = true;
        }
        std::thread::sleep(Duration::from_millis(30));
    }
}

#[cfg(windows)]
struct Pads(sc_edge::pad::real::Finder);
#[cfg(windows)]
impl Pads {
    fn new() -> Result<Self, String> {
        sc_edge::pad::real::Finder::new().map(Pads)
    }
    fn find(&mut self, reach: Reach, say: impl Fn(&str)) -> Option<Box<dyn Pad>> {
        self.0.find(reach, say).map(|p| Box::new(p) as Box<dyn Pad>)
    }
}

/// Elsewhere there is no pad; the rest still runs, for the tests.
#[cfg(not(windows))]
struct Pads;
#[cfg(not(windows))]
impl Pads {
    fn new() -> Result<Self, String> {
        Ok(Pads)
    }
    fn find(&mut self, _: Reach, _: impl Fn(&str)) -> Option<Box<dyn Pad>> {
        None
    }
}

/// Windows signs you out or shuts down: first the pad is let go.
fn closing() {
    STOP.store(true, SeqCst);
    for _ in 0..200 {
        if STOPPED.load(SeqCst) {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// What the settings say about the boxes that move with your craft and their sounds.
#[derive(Default)]
struct LiveSet {
    wishes: live::Wishes,
    /// From the computer, from the controller.
    beeps: (bool, bool),
    loud: f32,
    liquid: bool,
    sloshes: bool,
    /// Only the rim of the dials holds it.
    rim: bool,
    weight: u32,
}

impl LiveSet {
    fn read(settings: &Settings) -> Self {
        let (beep, liquid) = (settings.text("hud.beep"), settings.text("hud.liquid"));
        LiveSet {
            wishes: live::Wishes {
                craft: match settings.text("hud.ship").as_str() {
                    "always" => Some(true),
                    "when-hit" => Some(false),
                    _ => None,
                },
                height: settings.flag("hud.height").then(|| settings.number("hud.height_from") as f32),
                pull_up: settings.flag("hud.pull_up"),
                soon: settings.flag("ideas.soon"),
            },
            beeps: (matches!(beep.as_str(), "computer" | "both"), matches!(beep.as_str(), "controller" | "both")),
            loud: settings.number("hud.beep_volume") as f32 / 100.0,
            // The tanks are part of how your ship is.
            liquid: liquid != "off" && settings.flag("hud.status"),
            sloshes: liquid == "sloshing",
            rim: settings.text("hud.liquid_in") == "rim",
            weight: settings.number("hud.weight") as u32,
        }
    }
}
