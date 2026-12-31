//! The AI helper: a question about what is on your screen, to an AI you choose, and the talk with it.
//!
//! Nothing leaves the PC unless you press for it. A question carries your words, a picture of the screen if
//! one was asked for, and the last few questions and answers. The game's telemetry goes only to an AI that
//! runs on this PC (the Developer Terms, section 5).

pub mod api;
pub mod keys;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};

use crate::settings::Settings;
use crate::voice::dictate::{Dictate, Now, Writer};
use api::{Ai, Ask, Reply, Who};

/// A picture of the screen, as red, green and blue.
pub struct Shot {
    pub w: u32,
    pub h: u32,
    pub rgb: Vec<u8>,
}

/// Wider pictures are made this wide: small text stays readable and it stays cheap to send.
const WIDEST: u32 = 1920;
/// Let go sooner than this, it was a tap.
const TAP: f64 = 0.45;
/// Earlier questions that go along.
const EARLIER: usize = 4;
/// About what the box in the game holds.
const IN_GAME: usize = 700;
const PATIENCE: Duration = Duration::from_secs(120);

/// Smaller by averaging, then as a JPEG.
pub fn jpeg(shot: &Shot) -> Option<Vec<u8>> {
    let (w, h) = (shot.w as usize, shot.h as usize);
    if w == 0 || h == 0 || shot.rgb.len() != w * h * 3 {
        return None;
    }
    let nw = w.min(WIDEST as usize);
    let nh = (h * nw / w).max(1);
    let mut small = Vec::with_capacity(nw * nh * 3);
    for y in 0..nh {
        let (y0, y1) = (y * h / nh, ((y + 1) * h / nh).max(y * h / nh + 1));
        for x in 0..nw {
            let (x0, x1) = (x * w / nw, ((x + 1) * w / nw).max(x * w / nw + 1));
            let (mut sum, n) = ([0u32; 3], ((x1 - x0) * (y1 - y0)) as u32);
            for row in y0..y1 {
                for p in shot.rgb[(row * w + x0) * 3..(row * w + x1) * 3].chunks_exact(3) {
                    for c in 0..3 {
                        sum[c] += u32::from(p[c]);
                    }
                }
            }
            small.extend(sum.map(|s| (s / n) as u8));
        }
    }
    let mut out = Vec::new();
    jpeg_encoder::Encoder::new(&mut out, 85).encode(&small, nw.try_into().ok()?, nh.try_into().ok()?, jpeg_encoder::ColorType::Rgb).ok()?;
    Some(out)
}

/// The strip's font has few signs, and markdown is noise there.
pub fn plain(text: &str) -> String {
    text.replace(['*', '#', '`'], "")
        .replace(['\u{2018}', '\u{2019}'], "'")
        .replace(['\u{201c}', '\u{201d}'], "\"")
        .replace(['\u{2013}', '\u{2014}'], "-")
        .replace('\u{2022}', "-")
        .replace('\u{2192}', ">")
}

#[derive(Default)]
struct Talk {
    /// What is shown: your own words (`true`), answers and complaints.
    shown: Vec<(bool, String)>,
    /// Questions that were answered, to go along with the next one.
    asked: Vec<(String, String)>,
    busy: bool,
    rev: u32,
    changed: Option<Instant>,
    /// An answer has come that the pad has not told yet.
    arrived: bool,
    /// Come in since it was last asked for, to be read aloud.
    aloud: Vec<String>,
    /// Bumped by "clear": an answer still on its way is for a talk that is gone.
    era: u32,
}

impl Talk {
    fn say(&mut self, mine: bool, text: String) {
        if !mine {
            self.aloud.push(text.split("\n\nSources:").next().unwrap_or_default().to_owned());
        }
        self.shown.push((mine, text));
        if self.shown.len() > 40 {
            self.shown.remove(0);
        }
        self.touch();
    }

    fn touch(&mut self) {
        self.rev += 1;
        self.changed = Some(Instant::now());
    }
}

/// A press of the pad's button that is still being dealt with.
struct Press {
    since: f64,
    up: bool,
    picture: Arc<Vec<u8>>,
}

#[derive(Default, Debug)]
pub struct Step {
    /// The pad's microphone should be on.
    pub listen: bool,
    /// An answer has just arrived.
    pub answered: bool,
}

pub struct Desk {
    settings: Settings,
    keys: PathBuf,
    say: Arc<dyn Fn(&str) + Send + Sync>,
    talk: Arc<Mutex<Talk>>,
    /// The last picture taken, for the next question typed into the window. It stays in memory only.
    last: Option<(Arc<Vec<u8>>, u64)>,
    press: Option<Press>,
    was: bool,
    dictate: Dictate,
    told: (u32, bool),
    /// The keys for typing were down; and the box that is open, with its picture.
    #[cfg(windows)]
    keys_were: bool,
    #[cfg(windows)]
    typing: Option<(Option<Arc<Vec<u8>>>, std::sync::mpsc::Receiver<Option<String>>)>,
}

fn unix() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

impl Desk {
    /// `user`: the sc-user folder.
    pub fn new(settings: Settings, user: &std::path::Path, say: impl Fn(&str) + Send + Sync + 'static) -> Self {
        let desk = Desk {
            settings, keys: user.join("helper-keys"), say: Arc::new(say), talk: Arc::default(), last: None, press: None, was: false,
            dictate: Dictate::default(), told: (u32::MAX, false),
            #[cfg(windows)]
            keys_were: false,
            #[cfg(windows)]
            typing: None,
        };
        desk.publish_keys();
        desk
    }

    fn publish_keys(&self) {
        let have: serde_json::Map<String, Value> = keys::NAMES.iter().map(|n| (n.to_string(), keys::has(&self.keys, n).into())).collect();
        self.settings.publish("helper", json!({ "keys": have }));
    }

    /// The AI as the settings have it now, or what is missing.
    fn ai(&self) -> Result<Ai, String> {
        let s = &self.settings;
        let name = s.text("helper.ai");
        let (who, id) = match name.as_str() {
            "claude" => (Who::Claude, "claude"),
            "chat-gpt" => (Who::ChatGpt, "chat-gpt"),
            "gemini" => (Who::Gemini, "gemini"),
            "ollama" => (Who::Ollama, "ollama"),
            "lm-studio" => (Who::Chat, "lm-studio"),
            "other" => (Who::Chat, "other"),
            _ => return Err("Pick an AI first: settings, page AI helper.".into()),
        };
        let (model, address) = match id {
            "claude" => ("helper.model_claude", ""),
            "chat-gpt" => ("helper.model_chat_gpt", ""),
            "gemini" => ("helper.model_gemini", ""),
            "ollama" => ("helper.model_ollama", "helper.url_ollama"),
            "lm-studio" => ("helper.model_lm_studio", "helper.url_lm_studio"),
            _ => ("helper.model_other", "helper.url_other"),
        };
        let model = s.text(model).trim().to_owned();
        if !model.chars().all(|c| c.is_ascii_alphanumeric() || "-_.:/@".contains(c)) {
            return Err("The model's name has a sign it cannot have.".into());
        }
        let url = if address.is_empty() { String::new() } else { s.text(address).trim().to_owned() };
        if matches!(who, Who::Ollama | Who::Chat) && !(url.starts_with("http://") || url.starts_with("https://")) {
            return Err("Give the AI's address in the settings, starting with http.".into());
        }
        let key = keys::read(&self.keys, id).unwrap_or_default();
        if key.is_empty() && matches!(who, Who::Claude | Who::ChatGpt | Who::Gemini) {
            return Err("This AI needs your own API key: settings, page AI helper.".into());
        }
        if model.is_empty() && matches!(who, Who::Claude | Who::ChatGpt | Who::Gemini) {
            return Err("Name a model in the settings, page AI helper.".into());
        }
        Ok(Ai { who, model, url, key, web: s.flag("helper.web") })
    }

    fn complain(&self, why: impl Into<String>) {
        let why = why.into();
        (self.say)(&format!("AI helper: {why}"));
        if let Ok(mut t) = self.talk.lock() {
            t.say(false, why);
        }
    }

    pub fn busy(&self) -> bool {
        self.talk.lock().is_ok_and(|t| t.busy)
    }

    /// Sends a question off, on a thread of its own. `game`: something the game's telemetry says, which only
    /// an AI on this PC is told.
    pub fn ask(&mut self, question: &str, picture: Option<Arc<Vec<u8>>>, game: Option<&str>) {
        let question = question.trim().to_owned();
        if question.is_empty() {
            return;
        }
        let ai = match self.ai() {
            Ok(ai) => ai,
            Err(why) => return self.complain(why),
        };
        let Ok(mut t) = self.talk.lock() else { return };
        if t.busy {
            return;
        }
        t.busy = true;
        let mark = if picture.is_some() { "(picture) " } else { "" };
        t.say(true, format!("{mark}{question}"));
        let earlier = t.asked[t.asked.len().saturating_sub(EARLIER)..].to_vec();
        let era = t.era;
        drop(t);
        let here = matches!(ai.who, Who::Ollama | Who::Chat) && api::local(&ai.url);
        let sent = match game.filter(|_| here) {
            Some(g) => format!("{question}\n\nThe game says: {g}"),
            None => question.clone(),
        };
        (self.say)(&format!("AI helper: asked {}{}.", self.settings.text("helper.ai"), if picture.is_some() { " with a picture of the screen" } else { "" }));
        let (talk, say) = (self.talk.clone(), self.say.clone());
        std::thread::spawn(move || {
            let picture = picture.map(|p| base64(&p));
            let got = send(ai, &earlier, &sent, picture.as_deref());
            let Ok(mut t) = talk.lock() else { return };
            t.busy = false;
            if t.era != era {
                return t.touch();
            }
            match got {
                Ok(a) => {
                    let text = plain(&a.text);
                    t.asked.push((question, a.text));
                    if t.asked.len() > EARLIER {
                        t.asked.remove(0);
                    }
                    let sources = if a.sources.is_empty() { String::new() } else { format!("\n\nSources:\n{}", a.sources.join("\n")) };
                    t.arrived = true;
                    t.say(false, text + &sources);
                }
                Err(why) => {
                    say(&format!("AI helper: {why}"));
                    t.say(false, why);
                }
            }
        });
    }

    /// The picture for a question that is about to be typed.
    pub fn picture(&mut self, shot: Option<Shot>) -> Option<Arc<Vec<u8>>> {
        let p = Arc::new(jpeg(&shot?)?);
        self.last = Some((p.clone(), unix()));
        self.publish();
        Some(p)
    }

    /// What the app calls every turn: `step` with the screen's own picture, and the keys for typing.
    pub fn turn(&mut self, t: f64, held: bool, frames: &[u8], writer: Option<&mut dyn Writer>, game: Option<&str>) -> Step {
        #[cfg(windows)]
        let grab = || crate::win::game_in_front().then(|| crate::win::Still::take().shot());
        #[cfg(not(windows))]
        let grab = || None;
        #[cfg(windows)]
        self.type_box();
        self.step(t, held, frames, writer, grab, game)
    }

    /// The keys freeze the picture and open a box to type the question into, on a thread of its own.
    #[cfg(windows)]
    fn type_box(&mut self) {
        let keys = crate::config::virtual_keys(&self.settings.text("helper.keys")).unwrap_or_default();
        let down = crate::win::keys_down(&keys);
        if down && !self.keys_were && self.typing.is_none() && crate::win::game_in_front() {
            let still = crate::win::Still::take();
            let picture = self.picture(Some(still.shot()));
            let (send, receive) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let title = "Ask the AI about this screen, then Enter. Esc sends nothing. Shift+Enter: new line.";
                let _ = send.send(crate::textbox::ask(still, title));
            });
            self.typing = Some((picture, receive));
        }
        self.keys_were = down;
        let answer = match &self.typing {
            Some((_, receive)) => receive.try_recv(),
            None => return,
        };
        if matches!(answer, Err(std::sync::mpsc::TryRecvError::Empty)) {
            return;
        }
        if let (Some((picture, _)), Some(question)) = (self.typing.take(), answer.ok().flatten()) {
            self.ask(&question, picture, None);
        }
    }

    /// Call every turn. `held`: the pad's button for the helper is down. `frames` and `writer`: the pad's
    /// microphone and what makes words of it. `grab` takes the picture, and gives none when the game is not
    /// in front.
    #[allow(clippy::too_many_arguments)]
    pub fn step(&mut self, t: f64, held: bool, frames: &[u8], writer: Option<&mut dyn Writer>, grab: impl FnOnce() -> Option<Shot>, game: Option<&str>) -> Step {
        let mut out = Step::default();
        self.commands(game);
        let pressed = held && !self.was;
        self.was = held;
        if pressed && self.press.is_none() {
            if self.busy() {
                self.complain("Still waiting for the last answer.");
            } else if let Err(why) = self.ai() {
                self.complain(why);
            } else {
                match self.picture(grab()) {
                    Some(picture) => self.press = Some(Press { since: t, up: false, picture }),
                    None => self.complain("The game is not in front, so no picture was taken and nothing was sent."),
                }
            }
        }
        if let Some(press) = &mut self.press {
            let tap = !held && !press.up && t - press.since < TAP;
            press.up |= !held;
            let waiting = self.dictate.now() != Now::Idle;
            let heard = self.dictate.step(t, !tap, held, frames, writer);
            out.listen = heard.listen;
            // A tap, or a hold with nothing to make words of it, asks the usual question.
            let usual = tap || (press.up && heard.text.is_none() && !waiting && self.dictate.now() == Now::Idle && self.dictate.line().is_empty());
            let failed = press.up && !usual && heard.text.is_none() && self.dictate.now() == Now::Idle;
            let question = heard.text.clone().or_else(|| usual.then(|| self.settings.text("helper.question")));
            if question.is_some() || failed {
                let picture = press.picture.clone();
                let why = self.dictate.line().to_owned();
                self.press = None;
                self.dictate.step(t, false, false, &[], None);
                match question {
                    Some(q) => self.ask(&q, Some(picture), game),
                    None => self.complain(format!("Your question was not heard ({why}). Tap to ask the usual one.")),
                }
            }
        }
        if let Ok(mut talk) = self.talk.lock() {
            out.answered = std::mem::take(&mut talk.arrived);
        }
        self.publish();
        out
    }

    /// What the settings window asked for.
    fn commands(&mut self, game: Option<&str>) {
        for c in self.settings.commands("helper") {
            let row = c.row.unwrap_or_default();
            match c.name.as_str() {
                "send" => self.ask(&row, None, game),
                "send-picture" => match self.last.clone() {
                    Some((p, _)) => self.ask(&row, Some(p), game),
                    None => self.complain("There is no picture yet: take one with the button or the key while in the game."),
                },
                "clear" => {
                    if let Ok(mut t) = self.talk.lock() {
                        t.shown.clear();
                        t.asked.clear();
                        t.era += 1;
                        t.touch();
                    }
                    self.last = None;
                    self.told.0 = u32::MAX;
                }
                // "who key", and "who" alone forgets it.
                "key" => {
                    let (who, key) = row.split_once(' ').unwrap_or((&row, ""));
                    match keys::keep(&self.keys, who, key) {
                        Ok(()) => (self.say)(&format!("AI helper: the key for {who} was {}.", if key.trim().is_empty() { "forgotten" } else { "saved, encrypted" })),
                        Err(e) => self.complain(format!("The key was not saved: {e}.")),
                    }
                    self.publish_keys();
                }
                _ => {}
            }
        }
    }

    fn publish(&mut self) {
        let Ok(t) = self.talk.lock() else { return };
        let now = (t.rev, self.last.is_some());
        if now == self.told {
            return;
        }
        self.told = now;
        let turns: Vec<Value> = t.shown.iter().map(|(mine, text)| json!({ "mine": mine, "text": text })).collect();
        self.settings.publish("helper", json!({ "turns": turns, "busy": t.busy, "picture": self.last.as_ref().map(|l| l.1) }));
    }

    /// Answers and complaints since the last time this was asked, to be read aloud.
    pub fn take_aloud(&self) -> Vec<String> {
        self.talk.lock().map(|mut t| std::mem::take(&mut t.aloud)).unwrap_or_default()
    }

    /// For the box in the game: a number that changes with what it shows, and the latest question and answer
    /// while they are fresh.
    pub fn hud(&self) -> (u64, Vec<(bool, String)>) {
        let stays = self.settings.number("helper.stays").max(5.0);
        let listening = self.press.as_ref().map(|_| match self.dictate.now() {
            Now::Thinking => "Working out what you said...".to_owned(),
            _ => "Listening. Let go when done, or just tap for the usual question.".to_owned(),
        });
        let Ok(t) = self.talk.lock() else { return (0, Vec::new()) };
        let fresh = t.busy || t.changed.is_some_and(|c| c.elapsed().as_secs_f64() < stays);
        let mut said = Vec::new();
        if let Some(l) = &listening {
            said.push((false, l.clone()));
        } else if fresh {
            let from = t.shown.iter().rposition(|s| s.0).unwrap_or(t.shown.len().saturating_sub(1));
            for (mine, text) in &t.shown[from.min(t.shown.len())..] {
                let text = text.split("\n\nSources:").next().unwrap_or(text);
                let most = if *mine { 110 } else { IN_GAME };
                let mut short: String = text.chars().take(most).collect();
                if short.len() < text.len() {
                    short += if *mine { "..." } else { "... (all of it is in the settings window)" };
                }
                said.push((*mine, short));
            }
            if t.busy {
                said.push((false, "Thinking...".into()));
            }
        }
        let number = u64::from(t.rev) << 8 | u64::from(said.len() as u8) << 2 | u64::from(listening.is_some()) << 1 | u64::from(self.dictate.now() == Now::Thinking);
        (number, said)
    }
}

pub(crate) fn base64(data: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = c.iter().enumerate().fold(0u32, |n, (i, &b)| n | u32::from(b) << (16 - 8 * i));
        for i in 0..4 {
            out.push(if i <= c.len() { A[(n >> (18 - 6 * i)) as usize & 63] as char } else { '=' });
        }
    }
    out
}

/// Asks and waits. An empty model name on a local AI takes the first one it has.
fn send(mut ai: Ai, earlier: &[(String, String)], question: &str, picture: Option<&str>) -> Result<api::Answer, String> {
    // No redirects: a key must not follow one elsewhere.
    // The same engine as the game connection; rustls marks it old for lacking post-quantum exchange.
    #[allow(deprecated)]
    let tls = ureq::tls::TlsConfig::builder().unversioned_rustls_crypto_provider(Arc::new(rustls::crypto::ring::default_provider())).build();
    let agent: ureq::Agent = ureq::Agent::config_builder().tls_config(tls).timeout_global(Some(PATIENCE)).http_status_as_error(false).max_redirects(0).build().into();
    let unreachable = |e: ureq::Error| match e {
        ureq::Error::Timeout(_) => "No answer in two minutes.".to_owned(),
        e => format!("The AI could not be reached ({e}). Is it running, and is the PC online?"),
    };
    if ai.model.is_empty() {
        let base = ai.url.trim_end_matches('/');
        let (path, list, name) = if ai.who == Who::Ollama { ("/api/tags", "models", "name") } else { ("/models", "data", "id") };
        let mut get = agent.get(format!("{base}{path}"));
        if !ai.key.is_empty() {
            get = get.header("authorization", format!("Bearer {}", ai.key));
        }
        let text = get.call().map_err(unreachable)?.body_mut().read_to_string().map_err(|e| e.to_string())?;
        let found: Value = serde_json::from_str(&text).unwrap_or_default();
        ai.model = found[list][0][name].as_str().ok_or("It lists no models. Load one, or name it in the settings.")?.to_owned();
    }
    let mut request = api::request(&ai, &Ask { earlier, question, picture });
    // Claude may stop half way through a long search and be sent on.
    for _ in 0..4 {
        let mut post = agent.post(&request.url).header("content-type", "application/json");
        for (name, value) in &request.headers {
            post = post.header(*name, value);
        }
        let mut response = post.send(request.body.to_string()).map_err(unreachable)?;
        let status = response.status().as_u16();
        let text = response.body_mut().read_to_string().map_err(|e| format!("The answer broke off: {e}"))?;
        // A free Gemini key answers, but does not search: then it answers from what it knows.
        if api::may_not_search(ai.who, status, &mut request.body) {
            continue;
        }
        if !(200..300).contains(&status) {
            return Err(api::refused(status, &text, &ai.key));
        }
        let reply: Value = serde_json::from_str(&text).map_err(|_| "The answer could not be read. Is the address right?".to_owned())?;
        match api::read(ai.who, &request.body, &reply)? {
            Reply::Done(a) => return Ok(a),
            Reply::More(next) => request.body = next,
        }
    }
    Err("It searched too long without an answer.".into())
}

#[cfg(test)]
mod tests;
