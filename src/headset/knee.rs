//! The page OpenKneeboard shows: a small web server that answers this PC only, and only with the HUD.

use super::{stage::Frame, Headset};
use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::time::{Duration, Instant};

const PAGE: &str = include_str!("knee.html");
/// How long a question for the next picture is held before "nothing new".
const HELD: Duration = Duration::from_secs(10);

/// The canvas keeps one shape, so that OpenKneeboard's panel does not jump: as wide as a whole
/// strip, with room above for the keyboard and alerts, the rest see-through, standing on the bottom.
pub fn canvas(frame: &Frame) -> (usize, usize, Vec<u8>) {
    if let Some(p) = frame.picture.as_ref().filter(|_| frame.visor) {
        return (p.w, p.h, p.rgba.clone());
    }
    let w = (frame.full.round() as usize).clamp(16, 4096);
    let h = w * 2 / 5;
    let mut rgba = vec![0; w * h * 4];
    if let Some(p) = &frame.picture {
        let (cw, ch) = (p.w.min(w), p.h.min(h));
        for row in 0..ch {
            let from = ((p.h - ch + row) * p.w + (p.w - cw) / 2) * 4;
            let to = ((h - ch + row) * w + (w - cw) / 2) * 4;
            rgba[to..to + cw * 4].copy_from_slice(&p.rgba[from..from + cw * 4]);
        }
    }
    (w, h, rgba)
}

fn png_of(frame: &Frame) -> Result<Vec<u8>, String> {
    let (w, h, rgba) = canvas(frame);
    let mut out = Vec::new();
    let mut e = png::Encoder::new(&mut out, w as u32, h as u32);
    e.set_color(png::ColorType::Rgba);
    e.set_depth(png::BitDepth::Eight);
    e.set_compression(png::Compression::Fast);
    e.write_header().and_then(|mut x| x.write_image_data(&rgba)).map_err(|e| e.to_string())?;
    Ok(out)
}

fn reply(to: &mut TcpStream, status: &str, kind: &str, extra: &str, body: &[u8]) {
    let head = format!("HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n{extra}\r\n", body.len());
    let _ = to.write_all(head.as_bytes()).and_then(|()| to.write_all(body));
}

/// The path asked for, if the question is a GET meant for this PC by its own address.
/// (A web site elsewhere that points its name at this PC sends that name, and is turned away.)
pub fn asked(request: &str, port: u16) -> Option<&str> {
    let mut lines = request.lines();
    let mut first = lines.next()?.split_whitespace();
    let (method, path) = (first.next()?, first.next()?);
    let host = lines.find_map(|l| l.split_once(':').filter(|(n, _)| n.eq_ignore_ascii_case("host")).map(|(_, v)| v.trim()))?;
    let ours = [format!("127.0.0.1:{port}"), format!("localhost:{port}")];
    (method == "GET" && ours.iter().any(|o| o.eq_ignore_ascii_case(host))).then_some(path)
}

fn serve(mut stream: TcpStream, headset: &Headset, port: u16) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));
    let mut request = Vec::new();
    let mut b = [0; 1024];
    while !request.windows(4).any(|w| w == b"\r\n\r\n") && request.len() < 8192 {
        match stream.read(&mut b) {
            Ok(0) | Err(_) => return,
            Ok(n) => request.extend_from_slice(&b[..n]),
        }
    }
    let request = String::from_utf8_lossy(&request);
    let Some(path) = asked(&request, port) else {
        return reply(&mut stream, "403 Forbidden", "text/plain", "", b"no");
    };
    if path == "/" {
        return reply(&mut stream, "200 OK", "text/html; charset=utf-8", "", PAGE.as_bytes());
    }
    let Some(have) = path.strip_prefix("/frame?have=") else {
        return reply(&mut stream, "404 Not Found", "text/plain", "", b"no");
    };
    let have: Option<u64> = have.parse().ok();
    headset.lock().kneeboard_at = Some(Instant::now());
    let until = Instant::now() + HELD;
    loop {
        let found = {
            let mut s = headset.lock();
            if !s.options.kneeboard || s.options.port != port {
                return;
            }
            let n = s.stage.version(Instant::now());
            (Some(n) != have).then(|| (n, s.stage.frame()))
        };
        if let Some((n, frame)) = found {
            // A kneeboard is flat: the bend is in the picture.
            return match png_of(&frame.frame(|v| 0.05 + 0.2 * v.curve)) {
                Ok(body) => reply(&mut stream, "200 OK", "image/png", &format!("X-Frame: {n}\r\n"), &body),
                Err(_) => reply(&mut stream, "500 Internal Server Error", "text/plain", "", b"no picture"),
            };
        }
        if Instant::now() >= until {
            return reply(&mut stream, "204 No Content", "text/plain", "", b"");
        }
        std::thread::sleep(Duration::from_millis(25));
    }
}

/// Listens while the option is on, and follows a changed port.
pub fn run(headset: Headset, say: &dyn Fn(&str)) {
    let mut open: Option<(u16, TcpListener)> = None;
    let mut failed = None;
    loop {
        let (on, port) = {
            let s = headset.lock();
            (s.options.kneeboard, s.options.port)
        };
        if open.as_ref().is_some_and(|(p, _)| !on || *p != port) {
            open = None;
        }
        if !on {
            headset.lock().kneeboard_state = "off".into();
            failed = None;
        } else if open.is_none() && failed != Some(port) {
            match TcpListener::bind((Ipv4Addr::LOCALHOST, port)).and_then(|l| l.set_nonblocking(true).map(|()| l)) {
                Ok(l) => {
                    let text = format!("add a Web Dashboard tab with http://127.0.0.1:{port}");
                    say(&format!("OpenKneeboard: {text}"));
                    headset.lock().kneeboard_state = text;
                    open = Some((port, l));
                }
                Err(e) => {
                    let text = format!("port {port} cannot be used ({e}); pick another");
                    say(&format!("OpenKneeboard: {text}."));
                    headset.lock().kneeboard_state = text;
                    failed = Some(port);
                }
            }
        }
        match open.as_ref().map(|(p, l)| (*p, l.accept())) {
            Some((port, Ok((stream, _)))) => {
                // Windows hands the listener's "do not wait" on to what it accepts.
                if stream.set_nonblocking(false).is_ok() {
                    let h = headset.clone();
                    std::thread::spawn(move || serve(stream, &h, port));
                }
            }
            _ => std::thread::sleep(Duration::from_millis(50)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::Picture;
    use crate::headset::Options;

    fn get(port: u16, path: &str, host: &str) -> (String, Vec<u8>) {
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(s, "GET {path} HTTP/1.1\r\nHost: {host}\r\n\r\n").unwrap();
        let mut all = Vec::new();
        s.read_to_end(&mut all).unwrap();
        let cut = all.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
        (String::from_utf8_lossy(&all[..cut]).into_owned(), all[cut + 4..].to_vec())
    }

    #[test]
    fn the_page_and_its_pictures_over_the_wire() {
        let port = 51901 + (std::process::id() % 500) as u16;
        let h = Headset::new(Options { port, ..Options::default() });
        let other = h.clone();
        std::thread::spawn(move || run(other, &|_| {}));
        // Wait until it listens.
        for _ in 0..250 {
            if h.lock().kneeboard_state.starts_with("add") {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        h.strip(Some(Picture { w: 100, h: 10, rgba: vec![200; 4000] }), 100.0);
        let here = format!("127.0.0.1:{port}");

        let (head, body) = get(port, "/", &here);
        assert!(head.starts_with("HTTP/1.1 200") && String::from_utf8_lossy(&body).contains("/frame?have="));

        let (head, body) = get(port, "/frame?have=", &here);
        let n = head.lines().find_map(|l| l.strip_prefix("X-Frame: ")).unwrap().to_owned();
        let mut picture = png::Decoder::new(&body[..]).read_info().unwrap();
        let mut pixels = vec![0; picture.output_buffer_size()];
        picture.next_frame(&mut pixels).unwrap();
        assert_eq!((picture.info().width, picture.info().height), (100, 40));
        assert_eq!((pixels[0], pixels[39 * 400]), (0, 200), "see-through above, the strip at the bottom");

        // Nothing new: the question is held until something is.
        let other = h.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(200));
            other.strip(None, 100.0);
        });
        let asked_at = Instant::now();
        let (head, _) = get(port, &format!("/frame?have={n}"), &here);
        assert!(head.starts_with("HTTP/1.1 200") && asked_at.elapsed() >= Duration::from_millis(150));

        assert!(get(port, "/", "evil.example:80").0.starts_with("HTTP/1.1 403"));
        assert!(get(port, "/secret", &here).0.starts_with("HTTP/1.1 404"));
    }
}
