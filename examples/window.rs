//! The settings window without the app: `window <folder with pages and ui, or none> <your folder>`.
use sc_edge::{home::{self, Home}, journal::Journal, look, panel, settings::Settings};
fn main() {
    let mut a = std::env::args().skip(1).map(std::path::PathBuf::from);
    let (dir, user) = (a.next().expect("a folder"), a.next().expect("your folder"));
    look::set_up(&user).unwrap();
    let s = Settings::open(&home::pages(&dir), &user.join("settings"), |e| println!("{e}"));
    s.publish("general", serde_json::json!({ "line": "Preview without the game" }));
    let home = Home { program: dir, user };
    let (path, file) = home.new_log().unwrap();
    let journal = Journal::to(path, file);
    journal.say("SC Edge preview: no game, no controller.");
    journal.say("WARNING: this line shows how a warning looks.");
    println!("{}", panel::start(panel::Panel { settings: s, home, journal, token: panel::token() }).unwrap());
    loop {
        std::thread::sleep(std::time::Duration::from_secs(60));
    }
}
