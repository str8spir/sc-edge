//! The settings window: a small web page served by the app to this PC only, shown in its own window.
//! The page's files are inside the program; a `ui` or `pages` folder of your own beside it goes first, so they can
//! change without a new build.

use crate::home::{self, Home};
use crate::journal::{self, Journal};
use crate::settings::Settings;
use crate::{buttons, demo, draw, edits, hud, logbook, look, looks, map};
use serde_json::{json, Value as Json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

const BODY: usize = 2 * 1024 * 1024;

pub struct Panel {
    pub settings: Settings,
    /// Where the program and your own things are.
    pub home: Home,
    pub journal: Journal,
    pub token: String,
}

/// What the pad is doing now, for the drawing on the Controls page: written by the main loop, only read here.
struct Live {
    /// One more with every change, so that the page can wait for the next.
    turn: u64,
    buttons: buttons::Buttons,
    context: map::Context,
    tags: Vec<&'static str>,
    at: Option<Instant>,
}

static LIVE: Mutex<Live> = Mutex::new(Live { turn: 0, buttons: 0, context: map::Context::Safe, tags: Vec::new(), at: None });

fn live() -> MutexGuard<'static, Live> {
    LIVE.lock().unwrap_or_else(|e| e.into_inner())
}

/// The main loop's word on the pad, each turn. Cheap: nothing is copied while nothing changes.
pub fn tell(buttons: buttons::Buttons, place: &map::Place) {
    let mut l = live();
    l.at = Some(Instant::now());
    if (l.buttons, l.context) != (buttons, place.context) || l.tags != place.tags {
        (l.buttons, l.context, l.tags) = (buttons, place.context, place.tags.clone());
        l.turn += 1;
    }
}

/// Waits a while for something other than the turn the page has seen, so that it need not ask all the time.
/// `on` is false while no main loop tells anything: the page then says nothing about live presses.
fn next_live(seen: Option<u64>) -> Json {
    let start = Instant::now();
    loop {
        {
            let l = live();
            let on = l.at.is_some_and(|at| at.elapsed() < Duration::from_secs(2));
            if !on || seen != Some(l.turn) || start.elapsed() > Duration::from_millis(1500) {
                let place: Vec<&str> = std::iter::once(l.context.tag()).chain(l.tags.iter().copied()).collect();
                let down: Vec<&str> = buttons::each(l.buttons).map(|i| buttons::NAMES[i].0).collect();
                return json!({ "on": on, "turn": l.turn, "down": down, "place": place });
            }
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// A word nobody can guess: the standard library seeds each hasher from the system's own randomness.
pub fn token() -> String {
    use std::hash::{BuildHasher, Hasher};
    let part = || std::collections::hash_map::RandomState::new().build_hasher().finish();
    format!("{:016x}{:016x}", part(), part())
}

/// Starts serving and gives the address to open.
pub fn start(panel: Panel) -> std::io::Result<String> {
    let listener = TcpListener::bind(("127.0.0.1", 0))?;
    let port = listener.local_addr()?.port();
    let url = format!("http://127.0.0.1:{port}/#{}", panel.token);
    let panel = Arc::new(panel);
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let panel = panel.clone();
            std::thread::spawn(move || drop(serve(&panel, stream, port)));
        }
    });
    Ok(url)
}

struct Request {
    method: String,
    path: String,
    query: String,
    host: String,
    token: String,
    body: Vec<u8>,
}

fn read_request(stream: &TcpStream) -> Option<Request> {
    let mut r = BufReader::new(stream.take((BODY + 16 * 1024) as u64));
    let mut line = String::new();
    r.read_line(&mut line).ok()?;
    let mut first = line.split_whitespace();
    let (method, target) = (first.next()?.to_owned(), first.next()?.to_owned());
    let (path, query) = target.split_once('?').unwrap_or((&target, ""));
    let mut q = Request { method, path: path.to_owned(), query: query.to_owned(), host: String::new(), token: String::new(), body: Vec::new() };
    let mut length = 0;
    loop {
        let mut h = String::new();
        if r.read_line(&mut h).ok()? == 0 {
            return None;
        }
        let Some((name, value)) = h.trim_end().split_once(':') else {
            break;
        };
        match name.to_ascii_lowercase().as_str() {
            "host" => q.host = value.trim().to_owned(),
            "x-token" => q.token = value.trim().to_owned(),
            "content-length" => length = value.trim().parse().ok()?,
            _ => {}
        }
    }
    if length > BODY {
        return None;
    }
    q.body = vec![0; length];
    r.read_exact(&mut q.body).ok()?;
    Some(q)
}

fn param<'a>(query: &'a str, name: &str) -> Option<&'a str> {
    query.split('&').filter_map(|p| p.split_once('=')).find(|p| p.0 == name).map(|p| p.1)
}

fn serve(panel: &Panel, mut stream: TcpStream, port: u16) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    let Some(q) = read_request(&stream) else { return Ok(()) };
    let (status, kind, body) = answer(panel, &q, port);
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nContent-Security-Policy: default-src 'self'; img-src 'self' blob:; frame-ancestors 'none'\r\nConnection: close\r\n\r\n",
        body.len()
    )?;
    stream.write_all(&body)
}

type Answer = (&'static str, &'static str, Vec<u8>);

fn text(status: &'static str, words: &str) -> Answer {
    (status, "text/plain; charset=utf-8", words.as_bytes().to_vec())
}

fn answer(panel: &Panel, q: &Request, port: u16) -> Answer {
    // Another site's name pointed at this PC must not get in.
    if q.host != format!("127.0.0.1:{port}") {
        return text("403 Forbidden", "not this way");
    }
    if let Some(api) = q.path.strip_prefix("/api/") {
        // Pictures cannot send a header, so they carry the word in the address.
        let given = if q.method == "GET" && q.token.is_empty() { param(&q.query, "t").unwrap_or("") } else { &q.token };
        if given != panel.token {
            return text("403 Forbidden", "the app was started again: open the settings from its tray icon");
        }
        return match call(panel, q, api) {
            Ok(a) => a,
            Err(e) => text("400 Bad Request", &e),
        };
    }
    let path = if q.path == "/" { "ui/index.html" } else { &q.path[1..] };
    file(&panel.home.program, path)
}

/// Only plain names, one folder deep, from `ui` and `pages`.
fn file(dir: &Path, path: &str) -> Answer {
    let ok = path.split_once('/').is_some_and(|(folder, name)| {
        matches!(folder, "ui" | "pages") && !name.starts_with('.') && name.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
    });
    let kind = match path.rsplit('.').next() {
        Some("html") => "text/html; charset=utf-8",
        Some("js") => "text/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("png") => "image/png",
        _ => return text("404 Not Found", "nothing here"),
    };
    match ok.then(|| home::file(dir, path)).flatten() {
        Some(body) => ("200 OK", kind, body.into_owned()),
        None => text("404 Not Found", "nothing here"),
    }
}

fn give(value: Json) -> Result<Answer, String> {
    Ok(("200 OK", "application/json", value.to_string().into_bytes()))
}

fn body(q: &Request) -> Result<Json, String> {
    serde_json::from_slice(&q.body).map_err(|e| e.to_string())
}

fn word<'a>(j: &'a Json, name: &str) -> Result<&'a str, String> {
    j[name].as_str().ok_or_else(|| format!("\"{name}\" is missing"))
}

/// The window's value as a settings file holds it.
pub fn to_toml(j: &Json) -> Option<toml::Value> {
    Some(match j {
        Json::Bool(b) => (*b).into(),
        Json::String(s) => s.clone().into(),
        Json::Number(n) => match n.as_i64() {
            Some(i) => i.into(),
            None => n.as_f64()?.into(),
        },
        Json::Array(a) => toml::Value::Array(a.iter().map(to_toml).collect::<Option<_>>()?),
        _ => return None,
    })
}

fn call(panel: &Panel, q: &Request, api: &str) -> Result<Answer, String> {
    let s = &panel.settings;
    match (q.method.as_str(), api) {
        ("GET", "state") => give(s.snapshot()),
        ("POST", "set") => {
            let j = body(q)?;
            let row = j["table"].as_str().zip(j["row"].as_str());
            let value = match &j["value"] {
                Json::Null => None,
                v => Some(to_toml(v).ok_or("that is not a value")?),
            };
            s.set(word(&j, "page")?, word(&j, "key")?, row, value)?;
            give(json!({}))
        }
        ("POST", "command") => {
            let j = body(q)?;
            let row = j["row"].as_str().map(str::to_owned);
            s.push(word(&j, "page")?, word(&j, "name")?, row);
            give(json!({}))
        }
        ("GET", "feels") => give(demo::SCENES.iter().map(|f| json!({ "group": f.group, "name": f.name })).collect()),
        ("GET", "binds") => give(edits::binds(&panel.home.program, &panel.home.user)?),
        ("POST", "bind") => {
            edits::set_bind(&panel.home.user, &body(q)?)?;
            give(json!({}))
        }
        ("POST", "tune") => {
            let j = body(q)?;
            edits::set_tune(&panel.home.user, word(&j, "section")?, word(&j, "key")?, j["value"].as_f64())?;
            give(json!({}))
        }
        ("GET", "hud") => give(edits::hud(&panel.home.user)?),
        ("POST", "hud") => {
            let j = body(q)?;
            edits::set_hud(&panel.home.user, word(&j, "key")?, j["name"].as_str(), &j["value"])?;
            give(json!({}))
        }
        ("GET", "looks") => give(json!(looks::all(&panel.home.user))),
        ("GET", "look") => give(looks::now(s, &panel.home.user)?),
        ("POST", "look") => {
            let (j, user) = (body(q)?, &panel.home.user);
            match word(&j, "do")? {
                "keep" => drop(looks::keep(s, user, word(&j, "name")?)?),
                "wear" => looks::put_on(s, user, word(&j, "name")?)?,
                "take" => looks::take(s, user, &j["look"])?,
                "forget" => looks::forget(user, word(&j, "name")?)?,
                _ => return Err("that cannot be done with a look".to_owned()),
            }
            give(json!(looks::all(user)))
        }
        ("GET", "logbook") => give(logbook::read(&panel.home.user.join("logbook"))),
        ("POST", "logbook") => {
            logbook::forget(&panel.home.user.join("logbook"), word(&body(q)?, "forget")?)?;
            give(json!({}))
        }
        ("GET", "changes") => give(edits::changes(&panel.home.user)),
        ("POST", "icon") => {
            edits::add_icon(&panel.home.user, param(&q.query, "name").ok_or("a name is missing")?, &q.body)?;
            give(json!({}))
        }
        ("GET", "icon") => {
            let name = param(&q.query, "name").filter(|n| edits::plain(n)).ok_or("no such picture")?;
            let own = std::fs::read(panel.home.user.join("icons").join(format!("{name}.png")));
            let data = match own {
                Ok(d) => d,
                Err(_) if draw::ART.contains(&name) => png(&draw::built_in(name, 64))?,
                Err(_) => return Err("no such picture".to_owned()),
            };
            Ok(("200 OK", "image/png", data))
        }
        ("GET", "preview") => Ok(("200 OK", "image/png", png(&preview(panel, &q.query)?)?)),
        ("GET", "log") => {
            let (next, lines) = panel.journal.since(param(&q.query, "from").and_then(|n| n.parse().ok()).unwrap_or(0));
            give(json!({ "next": next, "lines": lines, "file": panel.journal.path().file_name().map(|n| n.to_string_lossy()) }))
        }
        ("POST", "show") => {
            let folder = match word(&body(q)?, "what")? {
                "logs" => panel.home.logs(),
                "tests" => panel.home.tests(),
                "yours" => panel.home.user.clone(),
                _ => return Err("no such folder".to_owned()),
            };
            crate::desk::show(&folder);
            give(json!({}))
        }
        ("POST", "report") => {
            let path = journal::report(&panel.home).map_err(|e| e.to_string())?;
            crate::desk::show(&path);
            give(json!({ "file": path.file_name().map(|n| n.to_string_lossy()) }))
        }
        ("POST", "passphrase") => {
            let j = body(q)?;
            let words = word(&j, "words")?.trim();
            if words.is_empty() {
                return Err("Paste the passphrase first.".to_owned());
            }
            sc_telemetry_client::Passphrase::parse(words).map_err(|e| e.to_string())?;
            crate::config::keep_passphrase(&panel.home.config(), words)?;
            s.push("app", "restart", None);
            give(json!({}))
        }
        ("GET", "live") => give(next_live(param(&q.query, "seen").and_then(|n| n.parse().ok()))),
        _ => Ok(text("404 Not Found", "nothing here")),
    }
}

fn png(p: &draw::Picture) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let mut e = png::Encoder::new(&mut out, p.w as u32, p.h as u32);
    e.set_color(png::ColorType::Rgba);
    e.write_header().and_then(|mut w| w.write_image_data(&p.rgba)).map_err(|e| e.to_string())?;
    Ok(out)
}

/// The strip as it would look with your buttons and your look. `design` and `detail` show another choice
/// than the saved one, `ship` a ship of another maker, by its class name, and `scale` another size.
fn preview(panel: &Panel, query: &str) -> Result<draw::Picture, String> {
    let case = param(query, "case").unwrap_or("weapon");
    let mut fonts = draw::Fonts::load()?;
    fonts.look = look::Look::load(&panel.home.user, |_| {})?;
    let (context, tags, held): (map::Context, &[&str], &str) = match case {
        "hands" => (map::Context::Foot, &["hands"], ""),
        "ship" => (map::Context::Ship, &["flying"], ""),
        "car" => (map::Context::Car, &[], ""),
        "extras" => (map::Context::Foot, &["weapon"], "l1"),
        _ => (map::Context::Foot, &["weapon"], ""),
    };
    let mut m = map::Mapper::new(edits::effective(&panel.home.program, &panel.home.user)?);
    let mut h = hud::Hud::default();
    h.hide = fonts.look.hidden();
    let input = crate::pad::Input { buttons: buttons::bit(held), sticks: [128; 4], ..Default::default() };
    let place = map::Place { context, tags: tags.to_vec(), ..map::Place::default() };
    let mut shown = None;
    for n in 0..60 {
        let t = 1.0 + f64::from(n) * 0.02;
        m.step(t, &input, place.clone());
        shown = Some(h.step(t, input.buttons, &m, true, false));
    }
    let mut p = shown.expect("stepped");
    p.status = "PREVIEW".to_owned();
    let or_saved = |name: &str| param(query, name).map_or_else(|| panel.settings.text(&format!("hud.{name}")), str::to_owned);
    fonts.design = draw::Design::named(&or_saved("design"));
    fonts.detail = draw::Detail::named(&or_saved("detail"));
    if fonts.design.gauged() && panel.settings.flag("hud.status") {
        if context == map::Context::Ship {
            p.faces = vec![90, 65, 100, 80];
        }
        p.gauges = match context {
            map::Context::Ship => vec![("Shields", 80), ("Hull", 100), ("Fuel", 45)],
            map::Context::Car => vec![("Hull", 100), ("Fuel", 65)],
            _ => vec![("Health", 100), ("Water", 60), ("Food", 25)],
        };
    }
    fonts.maker = (case == "ship").then(|| draw::maker(param(query, "ship").unwrap_or("DRAK_Cutter"))).flatten();
    let scale = param(query, "scale").and_then(|n| n.parse::<f32>().ok()).filter(|n| n.is_finite());
    let scale = scale.map_or(fonts.look.scale().min(1.0), |n| n.clamp(0.4, 2.0));
    let pic = draw::change::Finish::named(&or_saved("finish")).put(draw::strip(&fonts, &p, scale), scale);
    let curve = param(query, "curve").and_then(|n| n.parse().ok()).unwrap_or_else(|| panel.settings.number("hud.curve")) as f32 / 100.0;
    Ok(if fonts.design == draw::Design::Rails { pic } else { draw::change::bend(&pic, curve.clamp(0.0, 1.0) * 60.0 * scale) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn ask(port: u16, head: &str) -> String {
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        s.write_all(head.as_bytes()).unwrap();
        let mut got = Vec::new();
        s.read_to_end(&mut got).unwrap();
        String::from_utf8_lossy(&got).into_owned()
    }

    #[test]
    fn only_this_window_gets_in() {
        let dir = std::env::temp_dir().join(format!("sc-panel-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("user")).unwrap();
        std::fs::write(dir.join("secret.html"), "secret").unwrap();
        let url = start(Panel { settings: Settings::default(), home: Home { program: dir.clone(), user: dir.join("user") }, journal: Journal::default(), token: "word".into() }).unwrap();
        let port: u16 = url.split([':', '/']).nth(4).unwrap().parse().unwrap();
        let get = |path: &str, host: &str, token: &str| ask(port, &format!("GET {path} HTTP/1.1\r\nHost: {host}\r\nX-Token: {token}\r\n\r\n"));
        let host = format!("127.0.0.1:{port}");
        assert!(get("/api/state", &host, "word").starts_with("HTTP/1.1 200"));
        assert!(get("/api/state", &host, "").starts_with("HTTP/1.1 403"));
        assert!(get("/api/state", &format!("evil.example:{port}"), "word").starts_with("HTTP/1.1 403"));
        for path in ["/ui/../secret.html", "/secret.html", "/ui/..%2fsecret.html", "/pages/.hidden.js"] {
            assert!(get(path, &host, "word").starts_with("HTTP/1.1 404"), "{path}");
        }
        assert!(get("/", &host, "").contains("app.js"));
        assert!(get("/api/preview?t=word&case=ship", &host, "").contains("image/png"));
        assert!(get("/api/icon?t=word&name=med", &host, "").contains("image/png"));
        assert!(get("/api/live", &host, "").starts_with("HTTP/1.1 403"));
        assert!(get("/api/live", &format!("evil.example:{port}"), "word").starts_with("HTTP/1.1 403"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn another_design_can_be_looked_at_without_choosing_it() {
        let panel = Panel { settings: Settings::default(), home: Home { program: PathBuf::new(), user: PathBuf::from("no-such-folder") }, journal: Journal::default(), token: String::new() };
        let picture = |query: &str| preview(&panel, query).unwrap();
        let same = |a: &draw::Picture, b: &draw::Picture| (a.w, a.h) == (b.w, b.h) && a.rgba == b.rgba;
        let saved = picture("case=ship");
        assert!(same(&saved, &picture("case=ship&design=compact&detail=compact&ship=DRAK_Cutter")));
        assert!(!same(&saved, &picture("case=ship&design=strip")));
        assert!(!same(&saved, &picture("case=ship&ship=ORIG_300i")));
        assert!(picture("case=ship&scale=1.5").w > saved.w);
        assert_eq!(picture("case=ship&scale=900").w, picture("case=ship&scale=2").w, "never larger than the HUD can be");
        assert!(same(&saved, &picture("case=ship")), "a look at another changes nothing");
    }

    #[test]
    fn the_page_hears_of_a_press_once_and_then_waits() {
        // The only test that tells, as what it tells is shared by the whole program.
        assert_eq!(next_live(None)["on"], false, "nobody has told anything yet");
        let place = map::Place { context: map::Context::Ship, tags: vec!["flying"], ..map::Place::default() };
        tell(buttons::bit("l1") | buttons::bit("fn-left"), &place);
        let first = next_live(None);
        assert_eq!((&first["on"], &first["down"], &first["place"]), (&json!(true), &json!(["l1", "fn-left"]), &json!(["ship", "flying"])));
        let turn = first["turn"].as_u64();
        std::thread::scope(|s| {
            let waiting = s.spawn(|| next_live(turn));
            for _ in 0..5 {
                tell(buttons::bit("l1") | buttons::bit("fn-left"), &place);
                std::thread::sleep(Duration::from_millis(20));
                assert!(!waiting.is_finished(), "the same again is no news");
            }
            tell(0, &place);
            assert_eq!(waiting.join().unwrap()["down"], json!([]));
        });
    }
}
