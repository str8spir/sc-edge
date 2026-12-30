use std::io::{BufRead, BufReader, Read, Write};

use super::*;

#[test]
fn base64_as_everyone_has_it() {
    assert_eq!([base64(b""), base64(b"f"), base64(b"fo"), base64(b"foo"), base64(b"foob")], ["", "Zg==", "Zm8=", "Zm9v", "Zm9vYg=="]);
}

#[test]
fn a_wide_screen_is_made_smaller() {
    let shot = Shot { w: 3840, h: 2160, rgb: vec![90; 3840 * 2160 * 3] };
    let j = jpeg(&shot).unwrap();
    assert_eq!(&j[..2], [0xFF, 0xD8]);
    // The frame header holds the size: height, then width.
    let at = j.windows(2).position(|w| w == [0xFF, 0xC0]).unwrap();
    assert_eq!((u16::from_be_bytes([j[at + 5], j[at + 6]]), u16::from_be_bytes([j[at + 7], j[at + 8]])), (1080, 1920));
    assert!(jpeg(&Shot { w: 2, h: 2, rgb: vec![0; 3] }).is_none());
}

/// Stands in for a local AI: answers one request and hands back what it was sent.
fn once(status: &str, body: &str) -> (String, std::thread::JoinHandle<(String, String)>) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let reply = format!("HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
    let got = std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut r = BufReader::new(stream);
        let (mut head, mut length) = (String::new(), 0);
        loop {
            let mut line = String::new();
            r.read_line(&mut line).unwrap();
            if let Some(n) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                length = n.trim().parse().unwrap();
            }
            if line == "\r\n" {
                break;
            }
            head += &line;
        }
        let mut sent = vec![0; length];
        r.read_exact(&mut sent).unwrap();
        r.get_mut().write_all(reply.as_bytes()).unwrap();
        (head, String::from_utf8(sent).unwrap())
    });
    (url, got)
}

fn desk(url: &str) -> (Desk, Settings, PathBuf) {
    use std::sync::atomic::{AtomicU32, Ordering};
    static N: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!("sc-helper-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    let settings = Settings::open(&crate::home::pages(std::path::Path::new("")), &dir.join("settings"), |e| panic!("{e}"));
    settings.set("helper", "ai", None, Some("ollama".into())).unwrap();
    settings.set("helper", "url_ollama", None, Some(url.into())).unwrap();
    settings.set("helper", "model_ollama", None, Some("eyes".into())).unwrap();
    (Desk::new(settings.clone(), &dir, |_| {}), settings, dir)
}

fn shot() -> Option<Shot> {
    Some(Shot { w: 64, h: 36, rgb: vec![40; 64 * 36 * 3] })
}

fn wait(desk: &mut Desk) -> bool {
    for _ in 0..500 {
        let step = desk.step(9.0, false, &[], None, || None, None);
        if step.answered || !desk.busy() {
            return step.answered;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    false
}

#[test]
fn a_tap_sends_the_picture_with_the_usual_question() {
    let (url, got) = once("200 OK", r#"{"message":{"content":"**Fly** to the beacon."}}"#);
    let (mut d, settings, dir) = desk(&url);
    d.step(1.0, true, &[], None, shot, Some("Contract: secret telemetry"));
    d.step(1.1, false, &[], None, || None, Some("Contract: secret telemetry"));
    assert!(wait(&mut d));
    let (_, sent) = got.join().unwrap();
    let sent: Value = serde_json::from_str(&sent).unwrap();
    assert_eq!(sent["model"], "eyes");
    let last = &sent["messages"][1];
    // This address is on this PC, so it may know what the game says.
    assert!(last["content"].as_str().unwrap().starts_with("Look at my screen"));
    assert!(last["content"].as_str().unwrap().contains("secret telemetry"));
    assert!(last["images"][0].as_str().unwrap().starts_with("/9j/"));
    assert_eq!(d.hud().1.last().unwrap().1, "Fly to the beacon.");
    assert_eq!(settings.snapshot()["status"]["helper"]["turns"][1]["text"], "Fly to the beacon.");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn no_picture_means_nothing_is_sent() {
    let (mut d, _, dir) = desk("http://127.0.0.1:9");
    d.step(1.0, true, &[], None, || None, None);
    d.step(1.1, false, &[], None, || None, None);
    assert!(!d.busy() && d.hud().1[0].1.contains("nothing was sent"));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_bad_status_is_said_and_the_window_can_ask_again() {
    let (url, got) = once("404 Not Found", r#"{"error":"model not found"}"#);
    let (mut d, settings, dir) = desk(&url);
    settings.push("helper", "send", Some("hello?".into()));
    d.step(1.0, false, &[], None, || None, None);
    assert!(!wait(&mut d));
    got.join().unwrap();
    for _ in 0..200 {
        if !d.busy() {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(d.hud().1.last().unwrap().1.contains("model not found"), "{:?}", d.hud().1);
    let _ = std::fs::remove_dir_all(dir);
}
