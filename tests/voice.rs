use sc_edge::map::{self, Mapper};
use sc_edge::voice::{commands, sound, Ears, Mouth, Options, Voice};
use unsafe_libopus as opus;

/// Stereo 48 kHz samples made into frames like the pad's.
fn frames(stereo: &[i16]) -> Vec<u8> {
    let mut error = 0;
    let at = unsafe { opus::opus_encoder_create(48_000, 2, opus::OPUS_APPLICATION_RESTRICTED_LOWDELAY, &mut error) };
    assert_eq!(error, 0);
    unsafe {
        opus::opus_encoder_ctl!(at, opus::OPUS_SET_BITRATE_REQUEST, 71 * 800);
        opus::opus_encoder_ctl!(at, opus::OPUS_SET_VBR_REQUEST, 0);
        opus::opus_encoder_ctl!(at, opus::OPUS_SET_BANDWIDTH_REQUEST, opus::OPUS_BANDWIDTH_SUPERWIDEBAND);
        opus::opus_encoder_ctl!(at, opus::OPUS_SET_FORCE_CHANNELS_REQUEST, 2);
    }
    let mut all = Vec::new();
    for piece in stereo.chunks_exact(960) {
        let mut out = [0u8; 71];
        let n = unsafe { opus::opus_encode(at, piece.as_ptr(), 480, out.as_mut_ptr(), 71) };
        assert_eq!((n, out[0]), (71, 0xD4));
        all.extend_from_slice(&out);
    }
    unsafe { opus::opus_encoder_destroy(at) };
    all
}

fn tone() -> Vec<u8> {
    let pcm: Vec<i16> = (0..48_000).flat_map(|i| { let s = ((i as f32 * 0.0576).sin() * 9000.0) as i16; [s, s] }).collect();
    frames(&pcm)
}

#[derive(Default)]
struct Fake { phrases: Vec<String>, heard: usize, done: bool, answer: Option<(String, f32)> }
impl Ears for Fake {
    fn start(&mut self, p: Vec<String>) { self.phrases = p; }
    fn feed(&mut self, s: Vec<i16>) { self.heard += s.len(); }
    fn finish(&mut self) { self.done = true; }
    fn poll(&mut self) -> Option<(String, f32)> { self.done.then(|| self.answer.take()).flatten() }
}
#[derive(Default)]
struct Out(Vec<i16>);
impl Mouth for Out {
    fn play(&mut self, s: &[i16]) { self.0.extend_from_slice(s); }
    fn stop(&mut self) {}
}

fn table() -> Vec<commands::Command> {
    commands::read(commands::BUILT_IN).unwrap()
}

/// Holds the command button for a second with `sound` coming in, lets go, and waits.
fn say(voice: &mut Voice, ears: &mut dyn Ears, sound: &[u8], place: &str) -> Vec<sc_edge::voice::Step> {
    let o = Options::default();
    let fits = |c: &commands::Command| c.places.iter().any(|p| p == place);
    let mut steps = Vec::new();
    let mut chunks = sound.chunks(71);
    let held = (chunks.len() as f64 * 0.01).max(0.5);
    let mut t = 0.0;
    while t < held + 1.5 {
        let piece = chunks.next().unwrap_or_default();
        steps.push(voice.step(t, &o, false, t < held, piece, fits, Some(&mut *ears), None));
        if t > held + 0.3 {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        t += 0.01;
    }
    steps
}

#[test]
fn one_held_press_sends_one_command_that_fits() {
    let (mut voice, mut ears) = (Voice::new(table()), Fake { answer: Some(("landing gear".into(), 0.95)), ..Default::default() });
    let steps = say(&mut voice, &mut ears, &tone(), "ship");
    let sent: Vec<_> = steps.iter().filter_map(|s| s.command.as_ref()).collect();
    assert_eq!(sent.len(), 1);
    assert_eq!((sent[0].0.id.as_str(), sent[0].1), ("gear", commands::Want::Change));
    assert!(ears.phrases.contains(&"lights".to_string()));
    assert!(!ears.phrases.contains(&"helmet".to_string()), "not a ship command");
    assert!(ears.heard > 15_000, "a second of 16 kHz sound");
    assert!(steps[0].listen && !steps.last().unwrap().listen);
}

#[test]
fn a_switch_is_put_the_way_you_say_and_not_turned_round() {
    use commands::Want;
    use sc_edge::map::{self, Act, Mapper, Told};
    let (mut voice, mut ears) = (Voice::new(table()), Fake { answer: Some(("shields off".into(), 0.95)), ..Default::default() });
    let steps = say(&mut voice, &mut ears, &tone(), "ship");
    let (c, want) = steps.iter().find_map(|s| s.command.clone()).unwrap();
    assert_eq!((c.id.as_str(), want), ("shields", Want::Off));
    assert!(ears.phrases.contains(&"gear down".to_string()));
    let cmd = &c.way(want).unwrap().cmd;
    let mut m = Mapper::new(map::read(map::OWN).unwrap());
    let place = map::Place { context: map::Context::Ship, tags: vec!["flying"], ..Default::default() };
    let mut keys = |m: &mut Mapper, t: f64| m.step(t, &sc_edge::pad::Input::default(), place.clone()).keys.len();
    keys(&mut m, 0.0);
    // Off already: nothing at all.
    assert_eq!(m.say_way(0.1, (&c.act, &c.game), cmd, Some(false), false), Told::Already);
    assert_eq!((keys(&mut m, 0.11), m.orders.len()), (0, 0));
    // The game does not take it by name: its key, a switch, as it stands the other way.
    assert_eq!(m.say_way(0.2, (&c.act, &c.game), cmd, Some(true), false), Told::Sent);
    assert_eq!((keys(&mut m, 0.21), m.orders.len()), (1, 0));
    keys(&mut m, 2.0);
    // Nobody knows how it stands: its key could switch the shields on.
    assert_eq!(m.say_way(2.01, (&c.act, &c.game), cmd, None, false), Told::Unknown);
    assert_eq!((keys(&mut m, 2.02), m.orders.len()), (0, 0));
    // By name, with the key as a way out only while it is known how the switch stands.
    m.direct.insert(cmd.clone());
    assert_eq!([Some(true), None].map(|is| m.say_way(2.1, (&c.act, &c.game), cmd, is, false)), [Told::Sent; 2]);
    assert_eq!(keys(&mut m, 2.11), 0);
    assert!(m.orders[0].0 == "v_power_set_shields_off" && matches!(m.orders[0].1, Act::Keys(_)) && m.orders[1].1 == Act::Nothing);
}

#[test]
fn a_breath_at_the_end_is_no_word() {
    let heard = |words: &str| {
        let (mut voice, mut ears) = (Voice::new(table()), Fake { answer: Some((words.into(), 0.95)), ..Default::default() });
        say(&mut voice, &mut ears, &tone(), "ship").iter().find_map(|s| s.command.clone()).map(|c| c.0.id)
    };
    assert_eq!(heard("reject on").as_deref(), Some("decline"));
    assert_eq!(heard("shields two"), None, "on or off?");
    assert_eq!(heard("[unk] accept"), None);
}

#[test]
fn no_two_commands_of_a_place_share_a_phrase_and_every_name_is_asked_for() {
    let all = table();
    for place in ["foot", "eva", "ship", "car", "seated", "turret", "vr"] {
        let mut said: Vec<&String> = all.iter().filter(|c| c.places.iter().any(|p| p == place)).flat_map(|c| c.phrases()).collect();
        let n = said.len();
        said.sort();
        said.dedup();
        assert_eq!(said.len(), n, "{place}");
    }
    let known: Vec<&str> = sc_edge::direct::SPOKEN.iter().map(|c| c.0).collect();
    for c in &all {
        for cmd in [&c.on, &c.off].into_iter().flatten().map(|w| &w.cmd).chain(Some(&c.cmd).filter(|c| !c.is_empty())) {
            assert!(known.contains(&cmd.as_str()), "{cmd} is never looked for in the game");
        }
    }
    let base: Vec<&str> = sc_edge::direct::COMMANDS.iter().map(|c| c.0).collect();
    assert!(sc_edge::direct::SPOKEN.iter().all(|c| c.1.is_empty() || base.contains(&c.1)));
}

#[test]
fn an_unsure_or_unknown_answer_sends_nothing() {
    for answer in [("landing gear", 0.4), ("[unk]", 1.0), ("", 0.0)] {
        let (mut voice, mut ears) = (Voice::new(table()), Fake { answer: Some((answer.0.into(), answer.1)), ..Default::default() });
        assert!(say(&mut voice, &mut ears, &tone(), "ship").iter().all(|s| s.command.is_none()));
    }
}

#[test]
fn prox_sends_the_voice_on_only_while_held() {
    let (mut voice, mut out, o) = (Voice::new(table()), Out::default(), Options::default());
    let sound = tone();
    for (n, piece) in sound.chunks(71).enumerate() {
        let s = voice.step(n as f64 * 0.01, &o, true, false, piece, |_| true, None, Some(&mut out));
        assert!(s.listen);
    }
    assert!(out.0.len() >= 47_000);
    let loudest = out.0.iter().map(|s| s.unsigned_abs()).max().unwrap();
    assert!((5000..15000).contains(&loudest), "{loudest}");
    let played = out.0.len();
    let s = voice.step(2.0, &o, false, false, &sound[..71], |_| true, None, Some(&mut out));
    assert!(!s.listen);
    assert_eq!(out.0.len(), played);
}

#[test]
fn garbled_frames_are_silent_and_told() {
    let mut frames = tone();
    frames.chunks_mut(71).for_each(|f| f[0] = 0xD3);
    let (pcm, good, bad) = sound::Decoder::new(16_000).unwrap().decode(&frames);
    assert_eq!((good, bad), (0, 100));
    assert!(pcm.iter().all(|&s| s == 0));
    let (mut voice, mut out) = (Voice::new(table()), Out::default());
    let said: Vec<String> = frames.chunks(71).enumerate().flat_map(|(n, p)| voice.step(n as f64 * 0.01, &Options::default(), true, false, p, |_| true, None, Some(&mut out)).say).collect();
    assert_eq!(said.iter().filter(|s| s.contains("garbled")).count(), 1);
}

#[test]
fn every_command_is_a_key_the_app_knows() {
    let mut mapper = Mapper::new(Vec::new());
    for c in table().iter().filter(|c| !c.nameless()) {
        let (_, keys) = c.act.split_once(':').unwrap();
        assert!(keys.split('+').all(|k| map::key(k).is_some()), "{}", c.id);
        mapper.say(0.0, &c.act, &c.game);
    }
}

#[test]
fn the_buttons_for_voice_are_in_the_table() {
    let text = include_str!("../src/controls.toml");
    assert!(map::read(text).unwrap().iter().any(|b| b.act == map::Act::Voice));
    // As the settings window wrote it before the action had a name of its own.
    let own = "[[bind]]\nb = \"square\"\ndo = \"none\"\nt = \"voice\"\nlayer = \"comms\"\ngame = \"sc-edge/voice\"\n";
    assert_eq!(map::read(own).unwrap()[0].act, map::Act::Voice);
}

/// The real recogniser on spoken test phrases. Needs SC_VOICE (library and model) and SC_WAV (*.raw).
#[test]
fn the_real_recogniser() {
    let (Ok(folder), Ok(wav)) = (std::env::var("SC_VOICE"), std::env::var("SC_WAV")) else { return };
    let mut ears = sc_edge::voice::vosk::Vosk::start(folder.into(), |s| println!("{s}")).expect("library");
    std::thread::sleep(std::time::Duration::from_secs(3));
    let all = table();
    for (phrase, place) in [("landing gear", "ship"), ("request hangar", "ship"), ("flight ready", "ship"), ("shields", "ship"), ("star map", "ship"), ("mobi glass", "foot"), ("wipe visor", "foot"), ("flashlight", "foot"), ("what is for dinner tonight", "ship"), ("landing gear", "foot")] {
        let raw = std::fs::read(format!("{wav}/{}.raw", phrase.replace(' ', "_"))).unwrap();
        let mut pcm: Vec<i16> = vec![0; 9600];
        pcm.extend(raw.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])));
        pcm.extend([0; 9600]);
        let mut voice = Voice::new(all.clone());
        let steps = say(&mut voice, &mut ears, &frames(&pcm), place);
        let sent: Vec<&str> = steps.iter().filter_map(|s| s.command.as_ref().map(|c| c.0.t.as_str())).collect();
        let lines: Vec<&String> = steps.iter().flat_map(|s| &s.say).collect();
        println!("{place:5} said \"{phrase}\" -> sent {sent:?} {lines:?}");
    }
}

#[test]
fn the_list_shows_what_can_be_said_and_what_became_of_it() {
    use sc_edge::voice::Verdict;
    let o = Options { phrases: [("gear".to_owned(), "Wheels down".to_owned())].into(), off: vec!["lights".into()], ..Options::default() };
    let fits = |c: &commands::Command| c.places.iter().any(|p| p == "ship");
    let sound = tone();
    for (answer, verdict) in [(("wheels down", 0.9), Verdict::Sent(0)), (("wheels down", 0.2), Verdict::Unsure(0)), (("", 0.0), Verdict::Nothing)] {
        let mut voice = Voice::new(table());
        let mut ears = Fake { answer: Some((answer.0.into(), answer.1)), ..Default::default() };
        assert!(voice.list(0.0).is_none());
        let mut last = None;
        for (n, piece) in sound.chunks(71).chain(std::iter::repeat_n(&[][..], 100)).enumerate() {
            let t = n as f64 * 0.01;
            voice.step(t, &o, false, n < 90, piece, fits, Some(&mut ears), None);
            let Some((list, v)) = voice.list(t) else { continue };
            assert_eq!(list[0].say, ["wheels down"], "your own words");
            assert!(list.iter().all(|c| c.id != "lights" && c.id != "helmet"));
            assert!(v.is_none() || n > 90);
            last = v.or(last);
        }
        assert_eq!(last, Some(verdict));
        assert!(voice.list(5.0).is_none(), "gone after a moment");
    }
}

/// The words Vosk's small model was tried with; it can only listen for words it knows.
#[test]
fn no_two_commands_sound_the_same_in_one_place() {
    let all = table();
    for a in &all {
        for b in all.iter().filter(|b| b.id != a.id && b.places.iter().any(|p| a.places.contains(p))) {
            assert!(a.say.iter().all(|s| !b.say.contains(s)), "{} and {}", a.id, b.id);
        }
    }
}

mod typing {
    use super::{frames, tone};
    use sc_edge::voice::dictate::{names, tidy, Dictate, Heard, Now, Words, Writer};

    #[derive(Default)]
    struct Fake { begun: u32, heard: usize, ended: u32, answers: Vec<Words> }
    impl Writer for Fake {
        fn begin(&mut self) { self.begun += 1; self.heard = 0; }
        fn hear(&mut self, s: Vec<i16>) { self.heard += s.len(); }
        fn end(&mut self) { self.ended += 1; }
        fn read(&mut self) -> Option<Words> { (!self.answers.is_empty()).then(|| self.answers.remove(0)) }
    }

    /// From `from` to `to` seconds, the button as said, with sound coming in.
    fn go(d: &mut Dictate, w: &mut Fake, from: f64, to: f64, held: bool, sound: &[u8]) -> Vec<Heard> {
        let mut pieces = sound.chunks(71);
        (0..((to - from) * 100.0) as usize).map(|n| d.step(from + n as f64 * 0.01, true, held, pieces.next().unwrap_or_default(), Some(&mut *w))).collect()
    }

    #[test]
    fn what_is_said_while_r1_is_held_is_typed_once() {
        let (mut d, mut w) = (Dictate::default(), Fake::default());
        assert!(go(&mut d, &mut w, 0.0, 0.5, false, &tone()).iter().all(|h| !h.listen), "the microphone is off until then");
        assert!(go(&mut d, &mut w, 0.5, 1.4, true, &tone()).iter().all(|h| h.listen));
        assert!(w.heard > 12_000);
        w.answers.push(Words::SoFar("meet me".into()));
        go(&mut d, &mut w, 1.4, 1.5, true, &[]);
        assert_eq!((d.now(), d.line()), (Now::Listening, "meet me"));
        let after = go(&mut d, &mut w, 1.5, 2.0, false, &[]);
        assert!(after[10].listen && !after.last().unwrap().listen, "a moment longer, then off");
        assert_eq!((d.now(), w.ended), (Now::Thinking, 1));
        w.answers.push(Words::All("Meet me there.".into()));
        let typed: Vec<_> = go(&mut d, &mut w, 2.0, 2.5, false, &[]).into_iter().filter_map(|h| h.text).collect();
        assert_eq!((typed, d.now(), d.line()), (vec!["Meet me there.".to_owned()], Now::Idle, ""));
    }

    #[test]
    fn a_slip_no_words_and_a_closed_keyboard_type_nothing() {
        let (mut d, mut w) = (Dictate::default(), Fake::default());
        go(&mut d, &mut w, 0.0, 0.2, true, &tone());
        go(&mut d, &mut w, 0.2, 1.0, false, &[]);
        assert_eq!((d.now(), w.ended), (Now::Idle, 0), "too short");
        go(&mut d, &mut w, 1.0, 2.0, true, &tone());
        go(&mut d, &mut w, 2.0, 2.5, false, &[]);
        w.answers.push(Words::All(String::new()));
        assert!(go(&mut d, &mut w, 2.5, 2.6, false, &[]).iter().all(|h| h.text.is_none()));
        assert_eq!(d.line(), "nothing understood");
        // The keyboard goes while it is still being worked out.
        go(&mut d, &mut w, 3.0, 4.0, true, &tone());
        go(&mut d, &mut w, 4.0, 4.5, false, &[]);
        assert_eq!(d.step(4.6, false, false, &[], Some(&mut w)), Heard::default());
        w.answers.push(Words::All("too late".into()));
        assert!(go(&mut d, &mut w, 5.0, 6.0, false, &[]).iter().all(|h| h.text.is_none()));
        // Talking on and on ends by itself, and a missing recogniser is said.
        let long = go(&mut d, &mut w, 10.0, 45.0, true, &[]);
        assert!(long.iter().filter(|h| h.listen).count() < 3_100);
        let mut d = Dictate::default();
        d.step(0.0, true, true, &[], None);
        assert!(d.line().contains("Start page"));
    }

    #[test]
    fn names_are_put_right() {
        let (listen, fix) = names("Rosin, seraphin = Seraphim ; ,= nothing");
        assert!(listen.iter().any(|n| n == "Lorville") && listen.iter().any(|n| n == "Rosin"));
        assert_eq!(tidy("Beginning Point, then Everest Harbor.", &fix, false), "Baijini Point, then Everus Harbor.");
        assert_eq!(tidy(" On  Microtech, at area eighteen. ", &fix, true), "On microTech, at Area 18");
        assert_eq!(tidy("seraphin seraphins", &fix, false), "Seraphim seraphins", "whole words only");
        assert_eq!(tidy("\u{201c}It\u{2019}s fine\u{201d} \u{2014} caf\u{e9}\n", &fix, false), "\"It's fine\" - caf");
        assert!(tidy(&"word ".repeat(200), &fix, false).len() <= 250);
        let (_, odd) = names("word = m\u{e2}ine");
        assert_eq!(tidy(&"word ".repeat(60), &odd, false).chars().count(), 250);
        // Every name can be typed, or it would come out short.
        assert!(listen.iter().chain(fix.iter().map(|f| &f.1)).all(|n| n.chars().all(|c| sc_edge::osk::code(c).is_some())));
    }

    #[test]
    fn files_that_do_not_work_are_told_of_once() {
        let at = std::env::temp_dir().join(format!("sc-dictation-{}", std::process::id()));
        let folder = at.join("dictation");
        std::fs::create_dir_all(&folder).unwrap();
        let start = || {
            let (to, said) = std::sync::mpsc::channel();
            sc_edge::voice::parakeet::Parakeet::start(&at, move |s| to.send(s).unwrap()).map(|p| (p, said))
        };
        assert!(start().is_none(), "never fetched");
        for f in ["libsherpa-onnx-c-api.so", "sherpa-onnx-c-api.dll", "encoder.int8.onnx", "decoder.int8.onnx", "joiner.int8.onnx", "tokens.txt", "bpe.vocab"] {
            std::fs::write(folder.join(f), "no such thing").unwrap();
        }
        let (p, said) = start().unwrap();
        assert!(said.recv_timeout(std::time::Duration::from_secs(5)).unwrap().contains("off"));
        assert!(p.broken());
        std::fs::remove_dir_all(at).unwrap();
    }

    /// The real recogniser on spoken lines. Needs SC_VOICE (with its "dictation" folder) and SC_NAMES (*.raw and lines.txt).
    #[test]
    fn the_real_writer() {
        let (Ok(folder), Ok(at)) = (std::env::var("SC_VOICE"), std::env::var("SC_NAMES")) else { return };
        let mut w = sc_edge::voice::parakeet::Parakeet::start(folder.as_ref(), |s| println!("{s}")).expect("its files");
        let (listen, fix) = names("");
        w.names(listen);
        for (i, line) in std::fs::read_to_string(format!("{at}/lines.txt")).unwrap().lines().enumerate() {
            let raw = std::fs::read(format!("{at}/{i:02}.raw")).unwrap();
            let pcm: Vec<i16> = raw.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect();
            let sound = frames(&pcm);
            let (mut d, mut t, mut live, mut text) = (Dictate::default(), 0.0, 0, None);
            let started = std::time::Instant::now();
            for piece in sound.chunks(71) {
                d.step(t, true, true, piece, Some(&mut w));
                live += usize::from(!d.line().is_empty());
                t += 0.01;
                std::thread::sleep(std::time::Duration::from_millis(3));
            }
            let up = std::time::Instant::now();
            while text.is_none() && up.elapsed().as_secs() < 15 {
                text = d.step(t, true, false, &[], Some(&mut w)).text;
                t += 0.005;
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            println!("{:4.1} s, words {:4.0} ms after letting go, live {live:3} | {line} | {}", started.elapsed().as_secs_f32(), up.elapsed().as_secs_f32() * 1000.0, tidy(&text.unwrap_or_default(), &fix, false));
        }
    }
}
