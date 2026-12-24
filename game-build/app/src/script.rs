//! A player for test runs, `--press "20:AB,31:0.5/0.7,32:A,40:=Ann,41:return"`: at each second, buttons (A, B, 1, 2, +, -,
//! and u, d, l, r for the pad) go down for a moment, the remote points at a place of the picture (0 to 1 across, and
//! down), or something is typed into the game's keyboard: the text after `=`, `erase`, `return` or `escape`. The real
//! controls are then ignored. `shake` shakes the remote; `lean1/0` leans it all the way to the right and `lean0/-1` back
//! towards the player, until `lean0/0`.
//!
//! A second can count from something the game does (see [`reached`]), once: `TITLE+5:AB` is five seconds after the module
//! TITLE was first loaded, `name+2:=Ann` two after the name's keyboard first opened. Loading takes what it takes.

use sb4_input::{button, typing};
use sb4_settings::Key;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// The second the run is in, and the one in which each thing was first reached.
static NOW: AtomicU64 = AtomicU64::new(0);
static REACHED: Mutex<Vec<(String, u64)>> = Mutex::new(Vec::new());

/// The game got to `what`: a module's name, or `name`, the name's keyboard.
pub fn reached(what: &str) {
    let mut reached = REACHED.lock().unwrap_or_else(|e| e.into_inner());
    if !reached.iter().any(|(name, _)| name == what) {
        reached.push((what.into(), NOW.load(Ordering::Relaxed)));
    }
}

/// Whether the game got there.
pub fn has_reached(what: &str) -> bool {
    REACHED.lock().unwrap_or_else(|e| e.into_inner()).iter().any(|(name, _)| name == what)
}

/// From now on the game is played by steps alone, with the remote at the middle of the picture to begin with.
pub fn take_over() {
    sb4_input::scripted_only();
    sb4_input::point(Some([0.0, 0.0]));
}

#[derive(Debug, PartialEq)]
struct When {
    after: Option<String>,
    seconds: u64,
}

impl When {
    fn parse(text: &str) -> Option<When> {
        let (after, seconds) = text.split_once('+').map_or((None, text), |(after, seconds)| (Some(after.to_string()), seconds));
        let seconds = seconds.parse().ok()?;
        // (In the very second something is reached, its steps have had their turn already.)
        (after.is_none() || seconds > 0).then_some(When { after, seconds })
    }

    fn is(&self, now: u64, reached: &[(String, u64)]) -> bool {
        let from = match &self.after {
            None => Some(0),
            Some(what) => reached.iter().find(|(name, _)| name == what).map(|(_, at)| *at),
        };
        from.is_some_and(|from| from + self.seconds == now)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    Press(u32),
    Point([f32; 2]),
    Lean([f32; 2]),
    Text(String),
    Key(Key),
    Shake,
}

impl Step {
    /// Does it; buttons are held for `held` meanwhile.
    pub fn play(&self, held: Duration) {
        match self {
            Step::Point(place) => sb4_input::point(Some(*place)),
            Step::Lean(stick) => sb4_input::stick(*stick),
            Step::Text(text) => typing::text(text),
            Step::Key(key) => _ = typing::key(*key, true, false),
            Step::Shake => {
                let start = Instant::now();
                while start.elapsed() < held {
                    sb4_input::tap_shake();
                    std::thread::sleep(Duration::from_millis(20));
                }
            }
            Step::Press(buttons) => {
                sb4_input::hold(*buttons);
                std::thread::sleep(held);
                sb4_input::hold(0);
            }
        }
    }

    pub fn parse(what: &str) -> Option<Step> {
        Some(match what {
            "erase" => Step::Key(Key::Backspace),
            "return" => Step::Key(Key::Enter),
            "escape" => Step::Key(Key::Escape),
            "shake" => Step::Shake,
            _ if what.starts_with("lean") => {
                let (right, forwards) = what[4..].split_once('/')?;
                Step::Lean([right.parse().ok()?, forwards.parse().ok()?])
            }
            _ => match (what.strip_prefix('='), what.split_once('/')) {
                (Some(text), _) => Step::Text(text.into()),
                // (The input's places go from -1 to 1.)
                (None, Some((x, y))) => Step::Point([x.parse::<f32>().ok()? * 2.0 - 1.0, y.parse::<f32>().ok()? * 2.0 - 1.0]),
                (None, None) => Step::Press(what.chars().map(named).try_fold(0, |all, one| Some(all | one?))?),
            },
        })
    }
}

#[derive(Debug)]
pub struct Script(Vec<(When, Step)>);

fn named(name: char) -> Option<u32> {
    Some(match name {
        'u' => button::UP,
        'd' => button::DOWN,
        'l' => button::LEFT,
        'r' => button::RIGHT,
        'A' => button::A,
        'B' => button::B,
        '1' => button::ONE,
        '2' => button::TWO,
        '+' => button::PLUS,
        '-' => button::MINUS,
        _ => return None,
    })
}

impl std::str::FromStr for Script {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, String> {
        let step = |part: &str| part.split_once(':').and_then(|(when, what)| Some((When::parse(when)?, Step::parse(what)?)));
        text.split(',').map(|part| step(part).ok_or_else(|| format!("--press: {part:?} is not SECOND:WHAT"))).collect::<Result<_, _>>().map(Self)
    }
}

impl Script {
    pub fn second(&self, now: u64) {
        NOW.store(now, Ordering::Relaxed);
        let reached = REACHED.lock().unwrap_or_else(|e| e.into_inner()).clone();
        for (_, step) in self.0.iter().filter(|(when, _)| when.is(now, &reached)) {
            let step = step.clone();
            std::thread::spawn(move || step.play(Duration::from_millis(150)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_count_from_the_start_or_from_what_the_game_reached() {
        let script: Script = "3:AB,TITLE+5:0.5/1,name+2:=Ann,name+3:return".parse().unwrap();
        let steps: Vec<_> = script.0.iter().map(|(_, step)| step).collect();
        assert_eq!(steps, [&Step::Press(button::A | button::B), &Step::Point([0.0, 1.0]), &Step::Text("Ann".into()), &Step::Key(Key::Enter)]);
        let reached = [("TITLE".to_string(), 10)];
        let due = |now| script.0.iter().filter(|(when, _)| when.is(now, &reached)).count();
        assert_eq!((due(3), due(5), due(15), due(2)), (1, 0, 1, 0));
        assert_eq!((Step::parse("lean1/-0.5"), Step::parse("lean")), (Some(Step::Lean([1.0, -0.5])), None));
        assert!("TITLE+0:A".parse::<Script>().is_err() && "4:C".parse::<Script>().is_err());
    }
}
