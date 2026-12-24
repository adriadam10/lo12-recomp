//! Development aid, `LO12_CTL=<named pipe>`: orders to the running game, one a line, done one after another, so that a run
//! is looked at and steered where it is, instead of a new run with another script. `tools/live.sh` makes the pipe.
//!
//! - What `--press` takes (script.rs): `AB` (with how many seconds to hold them, if not a moment: `A 2`), `0.5/0.7`,
//!   `=Ann`, `erase`, `return`, `escape`, `shake` (`shake 5`: over and over). From the first of them on the real controls are ignored.
//! - `shaking on`, `shaking off`: the remote is shaken over and over meanwhile, and the orders that follow are done.
//! - `second` and buttons or a place (`second A 2`, `second 0.5/0.7`): the same with a second player's remote, connected
//!   from the first of them until `second gone`. `speakers`: what each remote's speaker has been sent, in the log.
//! - `wait SECONDS`; `until WHAT`, until the game has reached it (`TITLE`, `name`), a minute at most.
//! - `shot PATH`: the next picture of the game, as a PNG. `draws FOLDER`: what it is drawn with (draws.rs).
//! - `memory PATH`: the console's memory as it is, 24 MiB from 0x80000000 and then 64 MiB from 0x90000000.
//! - `free`: the real controls play again. `exit`: the game ends.
//!
//! Each is answered in the log by `ctl: done ORDER` or what is wrong with it. The idea is FaceShip's `game/app/src/ctl.rs`
//! (GPL-3.0), which has it from mkw-recomp (MIT).

use crate::script::{self, Step};
use sb4_runtime::Mem;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// How long buttons are held, if the order does not say, and how long is left between two orders.
const MOMENT: Duration = Duration::from_millis(150);
/// `until` gives up after this long.
const MOST_WAIT: Duration = Duration::from_secs(60);

#[derive(Debug, PartialEq)]
enum Order {
    Play(Step, Duration),
    Second(Step, Duration),
    SecondGone,
    Shaking(bool),
    Speakers,
    Wait(Duration),
    Until(String),
    Shot(PathBuf),
    Draws(PathBuf),
    Memory(PathBuf),
    Free,
    Exit,
}

fn seconds(text: &str) -> Option<Duration> {
    Duration::try_from_secs_f32(text.trim().parse().ok()?).ok()
}

fn parse(line: &str) -> Option<Order> {
    // (A name may have spaces, and so may a path.)
    if line.starts_with('=') {
        return Some(Order::Play(Step::parse(line)?, MOMENT));
    }
    let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
    Some(match (word, rest.trim()) {
        ("", _) => return None,
        ("second", "gone") => Order::SecondGone,
        ("second", what) => match parse(what)? {
            Order::Play(step @ (Step::Press(_) | Step::Point(_)), held) => Order::Second(step, held),
            _ => return None,
        },
        ("shaking", "on") => Order::Shaking(true),
        ("shaking", "off") => Order::Shaking(false),
        ("speakers", "") => Order::Speakers,
        ("wait", time) => Order::Wait(seconds(time)?),
        ("until", what) if !what.is_empty() => Order::Until(what.into()),
        ("shot", path) if !path.is_empty() => Order::Shot(path.into()),
        ("draws", folder) if !folder.is_empty() => Order::Draws(folder.into()),
        ("memory", path) if !path.is_empty() => Order::Memory(path.into()),
        ("free", "") => Order::Free,
        ("exit", "") => Order::Exit,
        (step, "") => Order::Play(Step::parse(step)?, MOMENT),
        (step, held) => Order::Play(Step::parse(step)?, seconds(held)?),
    })
}

static SHAKING: AtomicBool = AtomicBool::new(false);

fn obey(order: Order, playing: &mut bool, mem: Mem) -> Result<(), String> {
    match order {
        Order::Play(step, held) => {
            if !std::mem::replace(playing, true) {
                script::take_over();
            }
            step.play(held);
            std::thread::sleep(MOMENT);
        }
        Order::Second(step, held) => {
            match step {
                Step::Press(buttons) => {
                    sb4_input::hold_second(buttons);
                    std::thread::sleep(held);
                    sb4_input::hold_second(0);
                }
                Step::Point(place) => sb4_input::point_second(Some(place)),
                _ => {}
            }
            std::thread::sleep(MOMENT);
        }
        Order::SecondGone => sb4_input::leave_second(),
        Order::Shaking(on) => {
            if !std::mem::replace(playing, true) {
                script::take_over();
            }
            if !SHAKING.swap(on, Ordering::Relaxed) && on {
                std::thread::spawn(|| {
                    while SHAKING.load(Ordering::Relaxed) {
                        Step::Shake.play(MOMENT);
                    }
                });
            }
        }
        Order::Speakers => crate::speaker::report(),
        Order::Wait(time) => std::thread::sleep(time),
        Order::Until(what) => {
            let start = Instant::now();
            while !script::has_reached(&what) {
                if start.elapsed() > MOST_WAIT {
                    return Err(format!("the game has not reached {what} in {MOST_WAIT:?}"));
                }
                std::thread::sleep(MOMENT);
            }
        }
        Order::Shot(path) => sb4_render::shoot(path),
        Order::Draws(folder) => crate::draws::ask(folder),
        Order::Memory(path) => {
            let all = [mem.read_bytes(0x8000_0000, 24 << 20), mem.read_bytes(0x9000_0000, 64 << 20)].concat();
            std::fs::write(path, all).map_err(|e| e.to_string())?;
        }
        Order::Free => {
            *playing = false;
            sb4_input::free();
        }
        Order::Exit => {
            sb4_hw::finish_saving();
            sb4_render::exit(0);
        }
    }
    Ok(())
}

/// Reads orders from the named pipe at `path` for as long as the game runs.
pub fn start(path: &Path, mem: Mem) -> std::io::Result<()> {
    // (Open for writing too, it does not end when whoever wrote to it leaves.)
    let pipe = std::fs::OpenOptions::new().read(true).write(true).open(path)?;
    eprintln!("ctl: reading orders from {}", path.display());
    std::thread::Builder::new().name("ctl".into()).spawn(move || {
        let mut playing = false;
        for line in BufReader::new(pipe).lines().map_while(Result::ok) {
            let line = line.trim();
            let done = parse(line).ok_or_else(|| "not an order (see ctl.rs)".to_string()).and_then(|order| obey(order, &mut playing, mem));
            match done {
                Ok(()) => eprintln!("ctl: done {line}"),
                Err(e) => eprintln!("ctl: failed {line}: {e}"),
            }
        }
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use sb4_input::button;

    #[test]
    fn orders_are_read_as_written() {
        let second = Duration::from_secs(1);
        assert_eq!(parse("A"), Some(Order::Play(Step::Press(button::A), MOMENT)));
        assert_eq!(parse("AB 1"), Some(Order::Play(Step::Press(button::A | button::B), second)));
        assert_eq!(parse("=Ann Lee"), Some(Order::Play(Step::Text("Ann Lee".into()), MOMENT)));
        assert_eq!(parse("second A 1"), Some(Order::Second(Step::Press(button::A), second)));
        assert_eq!((parse("second gone"), parse("second =Ann"), parse("second")), (Some(Order::SecondGone), None, None));
        assert_eq!(parse("until TITLE"), Some(Order::Until("TITLE".into())));
        assert_eq!(parse("shot /tmp/a b.png"), Some(Order::Shot("/tmp/a b.png".into())));
        assert_eq!((parse("wait"), parse("wait -1"), parse("C"), parse("")), (None, None, None, None));
    }
}
