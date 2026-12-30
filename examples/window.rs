//! The settings window without the app: `window <folder with pages and ui> <your folder>`.
use sc_edge::{look, panel, settings::Settings};
fn main() {
    let mut a = std::env::args().skip(1).map(std::path::PathBuf::from);
    let (dir, user) = (a.next().expect("a folder"), a.next().expect("your folder"));
    look::set_up(&user).unwrap();
    let s = Settings::open(&dir.join("pages"), &user.join("settings"), |e| println!("{e}"));
    s.publish("general", serde_json::json!({ "line": "Preview without the game" }));
    println!("{}", panel::start(panel::Panel { settings: s, dir, user, token: panel::token() }).unwrap());
    loop {
        std::thread::sleep(std::time::Duration::from_secs(60));
    }
}
