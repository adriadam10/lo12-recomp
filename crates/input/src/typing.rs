//! Typing on the computer's keyboard into the game's own on-screen keyboard.
//!
//! While the game has it up ([`keep_open`], each frame), the keys are not the remote's buttons: what the desktop makes
//! of them (its layout, accents and all) comes as text ([`text`]), and Backspace, Return and Escape as themselves. The
//! game's side takes it all in order ([`take`]). The mouse, as the remote's pointer, works on as ever.

use sb4_settings::Key;
use std::collections::VecDeque;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Typed {
    Letter(char),
    /// Backspace: the letter before the cursor goes.
    Erase,
    /// Return: the text is as wanted.
    Accept,
    /// Escape: out of the keyboard.
    Leave,
}

/// The on-screen keyboard counts as gone this long after the game last said it was up: it says so each frame, and
/// a screen that is dropped whole says nothing.
const GONE_AFTER: Duration = Duration::from_secs(1);
/// Letters kept for the game at most, should it take none.
const MOST_WAITING: usize = 64;

struct State {
    seen: Option<Instant>,
    waiting: VecDeque<Typed>,
}

static STATE: Mutex<State> = Mutex::new(State { seen: None, waiting: VecDeque::new() });

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

impl State {
    fn open(&self, now: Instant) -> bool {
        self.seen.is_some_and(|seen| now.saturating_duration_since(seen) < GONE_AFTER)
    }

    fn keep_open(&mut self, now: Instant) -> bool {
        let opened = !self.open(now);
        if opened {
            self.waiting.clear();
        }
        self.seen = Some(now);
        opened
    }

    fn add(&mut self, typed: Typed) {
        if self.waiting.len() < MOST_WAITING {
            self.waiting.push_back(typed);
        }
    }

    fn key(&mut self, key: Key, repeat: bool) {
        match key {
            Key::Backspace => self.add(Typed::Erase),
            Key::Enter | Key::NumpadEnter if !repeat => self.add(Typed::Accept),
            Key::Escape if !repeat => self.add(Typed::Leave),
            _ => {}
        }
    }

    fn text(&mut self, text: &str) {
        text.chars().filter(|c| !c.is_control()).for_each(|c| self.add(Typed::Letter(c)));
    }
}

/// The game's on-screen keyboard is up, this frame. Whether it was not until now.
pub fn keep_open() -> bool {
    let opened = state().keep_open(Instant::now());
    if opened {
        // The key that opened it is no button any more.
        crate::release_keys();
    }
    opened
}

/// The game's on-screen keyboard is not up.
pub fn close() {
    state().seen = None;
}

/// Whether what is typed goes to the game's on-screen keyboard: it is up, and the program's own menu is not over it.
pub fn active() -> bool {
    state().open(Instant::now()) && !crate::is_menu_open()
}

/// A key went down (or repeats) or up: whether it was typing, and so not a button.
pub fn key(key: Key, down: bool, repeat: bool) -> bool {
    if !down || !active() {
        return false;
    }
    state().key(key, repeat);
    true
}

/// Text the desktop made of the keys.
pub fn text(text: &str) {
    if active() {
        state().text(text);
    }
}

/// The next thing typed, for the game.
pub fn take() -> Option<Typed> {
    state().waiting.pop_front()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_typed_comes_in_order_and_only_while_the_keyboard_is_up() {
        let mut state = State { seen: None, waiting: VecDeque::new() };
        let start = Instant::now();
        assert!(!state.open(start));
        state.add(Typed::Letter('x'));
        assert!(state.keep_open(start), "it opens, and what was left from before goes");
        assert!(state.waiting.is_empty() && state.open(start));
        assert!(!state.keep_open(start + GONE_AFTER / 2), "still the same one");
        state.text("ñÁ\t");
        state.key(Key::KeyA, false);
        state.key(Key::Backspace, true);
        state.key(Key::Enter, true);
        state.key(Key::Enter, false);
        state.key(Key::Escape, false);
        assert_eq!(Vec::from(state.waiting.clone()), [Typed::Letter('ñ'), Typed::Letter('Á'), Typed::Erase, Typed::Accept, Typed::Leave]);
        assert!(!state.open(start + GONE_AFTER * 2));
    }
}
