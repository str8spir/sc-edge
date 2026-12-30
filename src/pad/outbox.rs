//! Reports on their way to the pad. When it takes none for a while, what goes is a feel that a later one replaces
//! anyway, so that the last word, such as motors off, always gets there.

use std::collections::VecDeque;
use std::sync::{Condvar, Mutex};

const ROOM: usize = 12;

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
            // The first byte is the report's kind, and one says all that its kind has to say.
            let kind = |i: usize| held.0[i].first();
            let old = (0..ROOM).find(|&i| (i + 1..=ROOM).any(|later| kind(i) == kind(later))).unwrap_or(0);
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
        o.put(&[0x31, 1]);
        o.put(&[0x31, 0]);
        (0..40).for_each(|i| o.put(&[0x36, i]));
        o.close();
        let all: Vec<_> = std::iter::from_fn(|| o.take()).collect();
        assert_eq!(all.len(), ROOM);
        assert_eq!(all[0], [0x31, 0]);
        assert_eq!(all[ROOM - 1], [0x36, 39]);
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
