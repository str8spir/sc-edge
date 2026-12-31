//! A panel for the phone or tablet beside you: how your ship is, and large buttons for what the voice commands do.
//! Off until you switch it on. It answers only devices in the same home network that have the address with its key,
//! and only with what is on that page; a button there does what the same button on the pad would, once per press.

use crate::snapshot::{Ship, Snapshot};
use serde_json::{json, Value as Json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

const PAGE: &str = include_str!("phone.html");
const CODE: &str = include_str!("phone.js");
const SIGN: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32"><rect width="32" height="32" rx="7" fill="#070c12"/><path d="M16 5 27 16 16 27 5 16z" fill="none" stroke="#56d6ff" stroke-width="3"/></svg>"##;
const LOOK: &str = include_str!("phone.css");
/// How long a question for news is held.
const HELD: Duration = Duration::from_secs(8);
/// More open questions than any household has devices.
const MOST: usize = 24;

struct Inner {
    /// The port it should listen on, while it is switched on.
    port: Option<u16>,
    key: String,
    state: String,
    turn: u64,
    /// When a phone last asked.
    asked: Option<Instant>,
    pressed: Vec<String>,
    /// What the settings page says about it.
    word: String,
    open: bool,
}

#[derive(Clone)]
pub struct Phone {
    inner: Arc<(Mutex<Inner>, Condvar)>,
    file: PathBuf,
}

/// The key as the file has it, or a new one.
fn key_in(file: &std::path::Path) -> String {
    let kept = std::fs::read_to_string(file).unwrap_or_default().trim().to_owned();
    if kept.len() == 32 && kept.chars().all(|c| c.is_ascii_hexdigit()) { kept } else { new_key(file) }
}

fn new_key(file: &std::path::Path) -> String {
    let key = crate::panel::token();
    let _ = std::fs::write(file, &key);
    key
}

/// This PC's own address in the home network. Nothing is sent: Windows only says which way it would go.
fn own_address() -> Option<Ipv4Addr> {
    let s = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    s.connect((Ipv4Addr::new(192, 0, 2, 1), 9)).ok()?;
    match s.local_addr().ok()?.ip() {
        IpAddr::V4(a) if near(a) => Some(a),
        _ => None,
    }
}

/// Only the home network and this PC itself.
fn near(a: Ipv4Addr) -> bool {
    a.is_private() || a.is_loopback() || a.is_link_local()
}

impl Phone {
    pub fn start(file: PathBuf, say: impl Fn(&str) + Send + 'static) -> Phone {
        let inner = Inner { port: None, key: String::new(), state: "{}".into(), turn: 0, asked: None, pressed: Vec::new(), word: "Off.".into(), open: false };
        let me = Phone { inner: Arc::new((Mutex::new(inner), Condvar::new())), file };
        let it = me.clone();
        std::thread::spawn(move || it.run(&say));
        me
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Switched on with a port, or off.
    pub fn set(&self, port: Option<u16>) {
        let mut i = self.lock();
        if i.port != port {
            if port.is_some() && i.key.is_empty() {
                i.key = key_in(&self.file);
            }
            i.port = port;
            self.inner.1.notify_all();
        }
    }

    /// Another key: every phone needs the new address.
    pub fn renew(&self) {
        self.lock().key = new_key(&self.file);
    }

    /// Whether a phone looks at it now, so that nobody works for nothing.
    pub fn watched(&self) -> bool {
        let i = self.lock();
        i.port.is_some() && i.asked.is_some_and(|a| a.elapsed() < Duration::from_secs(15))
    }

    pub fn tell(&self, state: &Json) {
        let text = state.to_string();
        let mut i = self.lock();
        if i.state != text {
            i.state = text;
            i.turn += 1;
            self.inner.1.notify_all();
        }
    }

    pub fn take_pressed(&self) -> Vec<String> {
        std::mem::take(&mut self.lock().pressed)
    }

    /// For the settings page: whether it runs, its address, and that address as a picture to be scanned.
    pub fn status(&self) -> Json {
        self.status_at(own_address())
    }

    pub fn status_at(&self, own: Option<Ipv4Addr>) -> Json {
        let i = self.lock();
        let address = own.filter(|_| i.open).zip(i.port).map(|(a, p)| format!("http://{a}:{p}/#{}", i.key));
        let word = match (&address, i.open) {
            (None, true) => "It runs, but this PC has no address in a home network.",
            _ => &i.word,
        };
        json!({ "on": i.open, "word": word, "address": address, "code": address.as_deref().map(code), "seen": i.asked.is_some_and(|a| a.elapsed() < Duration::from_secs(15)) })
    }

    fn run(&self, say: &dyn Fn(&str)) {
        let mut open: Option<(u16, TcpListener)> = None;
        let mut failed = None;
        let busy = Arc::new(AtomicUsize::new(0));
        loop {
            let port = self.lock().port;
            if open.as_ref().is_some_and(|o| Some(o.0) != port) {
                open = None;
                let mut i = self.lock();
                (i.open, i.word) = (false, "Off.".into());
            }
            let Some(port) = port else {
                failed = None;
                let i = self.lock();
                if i.port.is_none() {
                    drop(self.inner.1.wait_timeout(i, Duration::from_secs(60)));
                }
                continue;
            };
            if open.is_none() && failed != Some(port) {
                match TcpListener::bind((Ipv4Addr::UNSPECIFIED, port)).and_then(|l| l.set_nonblocking(true).map(|()| l)) {
                    Ok(l) => {
                        let mut i = self.lock();
                        (i.open, i.word) = (true, "Scan this with the phone's camera, or type the address.".into());
                        drop(i);
                        // Never the address itself: a log may be passed on.
                        say(&format!("Phone panel: open on port {port} for your home network."));
                        open = Some((port, l));
                    }
                    Err(e) => {
                        self.lock().word = format!("Port {port} cannot be used ({e}). Pick another.");
                        say(&format!("Phone panel: port {port} cannot be used ({e})."));
                        failed = Some(port);
                    }
                }
            }
            match open.as_ref().map(|o| o.1.accept()) {
                Some(Ok((stream, from))) => {
                    if stream.set_nonblocking(false).is_ok() && home(from) && busy.load(SeqCst) < MOST {
                        let (me, busy) = (self.clone(), busy.clone());
                        busy.fetch_add(1, SeqCst);
                        std::thread::spawn(move || {
                            let _ = me.serve(stream);
                            busy.fetch_sub(1, SeqCst);
                        });
                    }
                }
                _ => std::thread::sleep(Duration::from_millis(30)),
            }
        }
    }

    fn serve(&self, mut stream: TcpStream) -> std::io::Result<()> {
        stream.set_write_timeout(Some(Duration::from_secs(5)))?;
        let Some(q) = read(&stream, Duration::from_secs(5)) else { return Ok(()) };
        let (status, kind, body) = self.answer(&q);
        write!(stream, "HTTP/1.1 {status}\r\nContent-Type: {kind}; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\nContent-Security-Policy: default-src 'self'; frame-ancestors 'none'\r\nConnection: close\r\n\r\n", body.len())?;
        stream.write_all(body.as_bytes())
    }

    fn answer(&self, q: &Question) -> (&'static str, &'static str, String) {
        const NO: (&str, &str) = ("403 Forbidden", "text/plain");
        // Asked for by its number, not by a name that some web site points here.
        if !q.host.parse::<SocketAddr>().is_ok_and(|h| home(h)) {
            return (NO.0, NO.1, "not this way".into());
        }
        match (q.method.as_str(), q.path.as_str()) {
            // The page itself holds nothing of yours.
            ("GET", "/") => ("200 OK", "text/html", PAGE.into()),
            ("GET", "/phone.js") => ("200 OK", "text/javascript", CODE.into()),
            ("GET", "/phone.css") => ("200 OK", "text/css", LOOK.into()),
            ("GET", "/sign.svg") => ("200 OK", "image/svg+xml", SIGN.into()),
            (_, "/state" | "/press") if !same(&q.key, &self.lock().key) => (NO.0, NO.1, "This address is an old one. Scan the code in the app again.".into()),
            ("GET", "/state") => {
                let seen: Option<u64> = q.query.strip_prefix("seen=").and_then(|n| n.parse().ok());
                let until = Instant::now() + HELD;
                let mut i = self.lock();
                loop {
                    i.asked = Some(Instant::now());
                    let left = until.saturating_duration_since(Instant::now());
                    if seen != Some(i.turn) || left.is_zero() || i.port.is_none() {
                        return ("200 OK", "application/json", format!("{{\"turn\":{},\"state\":{}}}", i.turn, i.state));
                    }
                    i = self.inner.1.wait_timeout(i, left).unwrap_or_else(|e| e.into_inner()).0;
                }
            }
            ("POST", "/press") => {
                let mut i = self.lock();
                if i.pressed.len() < 4 && q.body.len() < 40 {
                    i.pressed.push(q.body.clone());
                }
                ("200 OK", "application/json", "{}".into())
            }
            _ => ("404 Not Found", "text/plain", "nothing here".into()),
        }
    }
}

fn home(from: SocketAddr) -> bool {
    matches!(from.ip(), IpAddr::V4(a) if near(a))
}

/// Takes as long for a key that is nearly right as for any other.
fn same(a: &str, b: &str) -> bool {
    !b.is_empty() && a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, |d, (x, y)| d | (x ^ y)) == 0
}

struct Question {
    method: String,
    path: String,
    query: String,
    host: String,
    key: String,
    body: String,
}

/// Reads until a moment, however slowly it drips: nobody holds a place for long.
struct Until<'a>(&'a TcpStream, Instant);

impl Read for Until<'_> {
    fn read(&mut self, to: &mut [u8]) -> std::io::Result<usize> {
        let left = self.1.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(std::io::ErrorKind::TimedOut.into());
        }
        self.0.set_read_timeout(Some(left))?;
        self.0.read(to)
    }
}

fn read(stream: &TcpStream, wait: Duration) -> Option<Question> {
    let mut r = BufReader::new(Until(stream, Instant::now() + wait).take(8 * 1024));
    let mut line = String::new();
    r.read_line(&mut line).ok()?;
    let mut first = line.split_whitespace();
    let (method, target) = (first.next()?.to_owned(), first.next()?);
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let mut q = Question { method, path: path.to_owned(), query: query.to_owned(), host: String::new(), key: String::new(), body: String::new() };
    let mut length = 0;
    loop {
        let mut h = String::new();
        if r.read_line(&mut h).ok()? == 0 {
            return None;
        }
        let Some((name, value)) = h.trim_end().split_once(':') else { break };
        match name.to_ascii_lowercase().as_str() {
            "host" => value.trim().clone_into(&mut q.host),
            "x-key" => value.trim().clone_into(&mut q.key),
            "content-length" => length = value.trim().parse().ok()?,
            _ => {}
        }
    }
    if length > 100 {
        return None;
    }
    let mut body = vec![0; length];
    r.read_exact(&mut body).ok()?;
    q.body = String::from_utf8(body).ok()?;
    Some(q)
}

/// A square code that a camera reads: a line for each row, 1 for dark.
fn code(address: &str) -> Vec<String> {
    let Ok(q) = qrcodegen::QrCode::encode_text(address, qrcodegen::QrCodeEcc::Medium) else { return Vec::new() };
    (0..q.size()).map(|y| (0..q.size()).map(|x| if q.get_module(x, y) { '1' } else { '0' }).collect()).collect()
}

/// What there is to show, as the main loop knows it.
#[derive(Default)]
pub struct View<'a> {
    pub place: &'a str,
    pub accent: [u8; 3],
    pub snap: Option<&'a Snapshot>,
    /// The craft you are at the controls of.
    pub ship: Option<&'a Ship>,
    pub on_foot: bool,
    /// Minutes left in each tank.
    pub minutes: [Option<u16>; 2],
    /// Lines worth reading, and whether each is bad news.
    pub notes: Vec<(bool, String)>,
    /// What can be pressed: its word, its name, and whether it is on.
    pub buttons: Vec<(&'a str, &'a str, Option<bool>)>,
}

impl View<'_> {
    pub fn json(&self) -> Json {
        let Some(s) = self.snap else { return json!({ "title": "SC Edge" }) };
        let percent = |v: f32| (v * 100.0).round() as i32;
        let mut gauges: Vec<Json> = Vec::new();
        let mut numbers: Vec<Json> = Vec::new();
        let mut gauge = |name: &str, v: Option<f32>, minutes: Option<u16>| {
            if let Some(v) = v {
                gauges.push(json!([name, percent(v), minutes.filter(|m| *m < 300).map(|m| format!("{m} min"))]));
            }
        };
        let metres = |v: f32| if v.abs() >= 1000.0 { format!("{:.1} km", v / 1000.0) } else { format!("{} m", v.round()) };
        match self.ship.filter(|_| !self.on_foot) {
            Some(v) => {
                if !crate::ship::unshielded(&v.class) {
                    let names: &[&str] = match v.faces.len() { 4.. => &["Front", "Back", "Left", "Right"], 2 | 3 => &["Front", "Back"], _ => &[] };
                    if names.is_empty() || v.shields_off {
                        gauge("Shields", v.shields.map(|f| if v.shields_off { 0.0 } else { f }), None);
                    }
                    for (name, f) in names.iter().zip(&v.faces).filter(|_| !v.shields_off) {
                        gauge(name, Some(*f), None);
                    }
                }
                gauge("Hull", v.health, None);
                gauge("Hydrogen", v.hydrogen, self.minutes[0]);
                gauge("Quantum", v.quantum_fuel, self.minutes[1]);
                numbers.push(json!(["Speed", format!("{} m/s", v.speed.round())]));
                if let Some(h) = v.height.filter(|h| *h < 100_000.0).or(v.above_sea) {
                    numbers.push(json!(["Height", metres(h)]));
                }
                for (name, n) in [("Decoys", v.decoys), ("Noise", v.noise)] {
                    if let Some(n) = n {
                        numbers.push(json!([name, n.to_string()]));
                    }
                }
            }
            None => {
                gauge("Health", s.health, None);
                gauge("Oxygen", s.oxygen.filter(|_| s.breathable == Some(false)), None);
                gauge("Water", s.thirst.filter(|v| *v > 0.0), None);
                gauge("Food", s.hunger.filter(|v| *v > 0.0), None);
                if s.heart > 20.0 {
                    numbers.push(json!(["Heart", format!("{}", s.heart.round())]));
                }
                if let Some(t) = s.outside {
                    numbers.push(json!(["Outside", format!("{} °C", t.round())]));
                }
            }
        }
        let title = self.ship.filter(|_| !self.on_foot).map_or_else(|| s.places.last().cloned().unwrap_or_else(|| "SC Edge".into()), |v| if v.name.is_empty() { "Your ship".into() } else { v.name.clone() });
        let [r, g, b] = self.accent;
        json!({
            "title": title,
            "place": self.place,
            "accent": format!("#{r:02x}{g:02x}{b:02x}"),
            "gauges": gauges,
            "numbers": numbers,
            "notes": self.notes,
            "buttons": self.buttons.iter().map(|(id, name, on)| json!({ "id": id, "name": name, "on": on })).collect::<Vec<_>>(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(port: u16, method: &str, path: &str, host: &str, key: &str, body: &str) -> String {
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(s, "{method} {path} HTTP/1.1\r\nHost: {host}\r\nX-Key: {key}\r\nContent-Length: {}\r\n\r\n{body}", body.len()).unwrap();
        let mut got = String::new();
        s.read_to_string(&mut got).unwrap();
        got
    }

    #[test]
    fn only_with_its_key_and_only_while_it_is_on() {
        let file = std::env::temp_dir().join(format!("sc-edge-phone-{}.txt", std::process::id()));
        let p = Phone::start(file.clone(), |_| {});
        assert!(!p.watched() && p.status()["on"] == false);
        let port = TcpListener::bind(("127.0.0.1", 0)).unwrap().local_addr().unwrap().port();
        p.set(Some(port));
        let until = Instant::now() + Duration::from_secs(5);
        while !p.lock().open && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(10));
        }
        let (host, key) = (format!("127.0.0.1:{port}"), p.lock().key.clone());
        p.tell(&json!({ "place": "SHIP" }));
        assert!(ask(port, "GET", "/", &host, "", "").contains("phone.js"));
        assert!(ask(port, "GET", "/state", &host, "", "").starts_with("HTTP/1.1 403"));
        assert!(ask(port, "GET", "/state", &host, &key.replace(|c: char| c.is_ascii_digit(), "a"), "").starts_with("HTTP/1.1 403"));
        assert!(ask(port, "GET", "/state", &format!("evil.example:{port}"), &key, "").starts_with("HTTP/1.1 403"));
        assert!(ask(port, "GET", "/state", &host, &key, "").contains(r#""place":"SHIP""#));
        assert!(p.watched());
        assert!(ask(port, "POST", "/press", &host, "", "lights").starts_with("HTTP/1.1 403"));
        ask(port, "POST", "/press", &host, &key, "lights");
        assert_eq!(p.take_pressed(), ["lights"]);
        assert!(ask(port, "GET", "/../sc-edge.toml", &host, &key, "").starts_with("HTTP/1.1 404"));
        p.renew();
        assert!(ask(port, "GET", "/state", &host, &key, "").starts_with("HTTP/1.1 403"), "an old key");
        assert_eq!(key_in(&file), p.lock().key, "kept for the next start");
        p.set(None);
        std::thread::sleep(Duration::from_millis(300));
        assert!(TcpStream::connect(("127.0.0.1", port)).is_err(), "off is off");
        let _ = std::fs::remove_file(file);
    }

    #[test]
    fn a_ship_and_a_walk_as_the_phone_gets_them() {
        let ship = Ship { class: "DRAK_Cutter".into(), name: "Cutter".into(), faces: vec![0.5, 1.0, 1.0, 1.0], shields: Some(0.9), health: Some(1.0), hydrogen: Some(0.4), speed: 120.4, decoys: Some(24), ..Ship::default() };
        let snap = Snapshot { health: Some(0.8), handle: "Somebody".into(), ship: Some(ship.clone()), ..Snapshot::default() };
        let j = View { place: "SHIP", snap: Some(&snap), ship: Some(&ship), minutes: [Some(12), None], buttons: vec![("lights", "Lights", Some(true))], ..View::default() }.json();
        assert_eq!((&j["title"], &j["gauges"][0], &j["numbers"][0]), (&json!("Cutter"), &json!(["Front", 50, null]), &json!(["Speed", "120 m/s"])));
        assert!(j["gauges"].as_array().unwrap().contains(&json!(["Hydrogen", 40, "12 min"])));
        assert_eq!(j["buttons"][0], json!({ "id": "lights", "name": "Lights", "on": true }));
        assert!(!j.to_string().contains("Somebody"), "nobody is named");
        let j = View { snap: Some(&snap), on_foot: true, ..View::default() }.json();
        assert_eq!(j["gauges"][0], json!(["Health", 80, null]));
    }

    #[test]
    fn nobody_holds_a_place_by_dripping() {
        let l = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let mut slow = TcpStream::connect(l.local_addr().unwrap()).unwrap();
        let (stream, _) = l.accept().unwrap();
        let drip = std::thread::spawn(move || {
            for _ in 0..40 {
                if slow.write_all(b"G").is_err() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
        });
        let began = Instant::now();
        assert!(read(&stream, Duration::from_millis(300)).is_none());
        assert!(began.elapsed() < Duration::from_millis(1500), "{:?}", began.elapsed());
        drop(stream);
        drip.join().unwrap();
    }

    #[test]
    fn strangers_are_not_near() {
        assert!(near(Ipv4Addr::new(192, 168, 1, 20)) && near(Ipv4Addr::new(10, 0, 0, 4)));
        assert!(!near(Ipv4Addr::new(8, 8, 8, 8)) && !near(Ipv4Addr::new(100, 64, 0, 1)));
        let c = code("http://192.168.178.20:51778/#0123456789abcdef0123456789abcdef");
        assert!(c.len() >= 29 && c.iter().all(|r| r.len() == c.len()) && c[0].starts_with("1111111"));
    }
}
