//! Reports on their way to the pad. When it takes none for a while, what goes is a feel that a later one replaces
//! anyway, so that the last word, such as motors off, always gets there.

use std::collections::VecDeque;
use std::sync::{Condvar, Mutex};

const ROOM: usize = 12;

/// Whether the later report says again all that the earlier one is about. The first byte is the kind; those for the
/// motors, triggers and lights also say in two bytes which of these they speak of: the microphone's speaks of few.
fn replaces(later: &[u8], earlier: &[u8]) -> bool {
    let about = match earlier.first() {
        Some(0x31) => 3..5,
        Some(0x02) => 1..3,
        _ => 0..0,
    };
    let all = |r: &[u8]| r.get(about.clone()).map_or(0, |b| b.iter().fold(0u16, |a, b| a << 8 | u16::from(*b)));
    later.first() == earlier.first() && all(later) & all(earlier) == all(earlier)
}

#[derive(Default)]
pub struct Outbox {
    /// The reports, and whether no more will come.
    held: Mutex<(VecDeque<Vec<u8>>, bool)>,
    news: Condvar,
}

impl Outbox {
    /// Never waits.
    pub fn put(&self, r: &[u8]) {
        let mut held = self.held.lock().unwrap_or_else(|e| e.into_inner());
        held.0.push_back(r.to_vec());
        if held.0.len() > ROOM {
            let old = (0..ROOM).find(|&i| (i + 1..=ROOM).any(|later| replaces(&held.0[later], &held.0[i]))).unwrap_or(0);
            held.0.remove(old);
        }
        self.news.notify_one();
    }

    /// Those in it still go out.
    pub fn close(&self) {
        self.held.lock().unwrap_or_else(|e| e.into_inner()).1 = true;
        self.news.notify_all();
    }

    /// Waits for the next one. `None` once it is closed and empty.
    pub fn take(&self) -> Option<Vec<u8>> {
        let held = self.held.lock().unwrap_or_else(|e| e.into_inner());
        self.news.wait_while(held, |h| h.0.is_empty() && !h.1).unwrap_or_else(|e| e.into_inner()).0.pop_front()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_word_of_each_kind_gets_there() {
        let o = Outbox::default();
        // Motors on, motors off, and then nothing but sound while the pad takes none of it.
        let motors = |on: u8| [0x31, 0, 0x10, 3, 0, on];
        o.put(&motors(200));
        o.put(&motors(0));
        (0..40).for_each(|i| o.put(&[0x36, i]));
        o.close();
        let all: Vec<_> = std::iter::from_fn(|| o.take()).collect();
        assert_eq!(all.len(), ROOM);
        assert_eq!(all[0], motors(0));
        assert_eq!(all[ROOM - 1], [0x36, 39]);
    }

    #[test]
    fn a_word_to_the_microphone_does_not_stand_for_motors_off() {
        for first in [false, true] {
            let o = Outbox::default();
            let off = crate::pad::report(None, true, 1, first);
            o.put(&off);
            (0..40).for_each(|i| o.put(&crate::pad::unmute(i & 15)));
            assert_eq!(o.take(), Some(off));
        }
    }

    #[test]
    fn one_who_waits_is_woken() {
        let o = std::sync::Arc::new(Outbox::default());
        let waiting = std::thread::spawn({
            let o = o.clone();
            move || (o.take(), o.take())
        });
        o.put(&[1]);
        o.close();
        assert_eq!(waiting.join().unwrap(), (Some(vec![1]), None));
    }
}
