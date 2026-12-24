//! The pause menu inside the game: recomp-menu's screens (`lo12-menu`), shown by the renderer's window.

use crate::{rate, sound};
use lo12_menu::Settings;
use lo12_menu::pause::{self, Pause, held};
use sb4_render::pause::{Input, PauseMenu, Pointer, PointerButton, Triangles, Update};
use sb4_settings::{InternalResolution, Vsync};
use std::path::{Path, PathBuf};
use std::time::Instant;

struct Menu {
    screens: Pause,
    open: bool,
    /// The settings file and what it last said.
    file: PathBuf,
    settings: Settings,
    started: Instant,
    /// The directions and buttons held when last drawn.
    held: u32,
    /// What the mouse did since then, its place in the window's points.
    mouse: Option<[f32; 2]>,
    down: bool,
    went_down: bool,
    went_up: bool,
    wheel: f32,
}

/// Makes it the menu the game's window opens.
pub fn install(manifest: &Path, file: PathBuf, settings: Settings) -> Result<(), String> {
    let screens = Pause::new(manifest, &file)?;
    sb4_render::pause::set_pause_menu(Box::new(Menu {
        screens,
        open: false,
        file,
        settings,
        started: Instant::now(),
        held: 0,
        mouse: None,
        down: false,
        went_down: false,
        went_up: false,
        wheel: 0.0,
    }));
    Ok(())
}

/// The part of the renderer's settings that changes while the game runs. (The rest waits for its next start.)
fn renderers(settings: &Settings) -> sb4_settings::Settings {
    let mut all = sb4_settings::Settings::default();
    let graphics = &mut all.graphics;
    graphics.internal_resolution = match settings.lines {
        720 => InternalResolution::P720,
        1080 => InternalResolution::P1080,
        1440 => InternalResolution::P1440,
        2160 => InternalResolution::P2160,
        _ => InternalResolution::P480,
    };
    graphics.anisotropy = settings.anisotropy as u8;
    graphics.vsync = if settings.vsync { Vsync::On } else { Vsync::Off };
    graphics.frame_interpolation = settings.smooth;
    graphics.texture_filter = sb4_settings::TextureFilter::Game;
    all
}

impl PauseMenu for Menu {
    fn is_open(&self) -> bool {
        self.open
    }

    fn open(&mut self, open: bool) {
        self.open = open;
        self.screens.open(open);
        // What is held as it opens is not a press.
        self.held = u32::MAX;
        (self.down, self.went_down, self.went_up, self.wheel) = (false, false, false, 0.0);
    }

    fn pointer(&mut self, pointer: Pointer) {
        match pointer {
            Pointer::Moved(at) => self.mouse = Some(at),
            Pointer::Button { at, button: PointerButton::Primary, down } => {
                self.mouse = Some(at);
                (self.went_down, self.went_up) = (self.went_down || down, self.went_up || !down);
                self.down = down;
            }
            Pointer::Button { .. } => {}
            Pointer::Wheel(lines) => self.wheel -= lines,
            Pointer::Gone => self.mouse = None,
            Pointer::Lost => {
                self.went_up |= self.down;
                self.down = false;
            }
        }
    }

    fn update(&mut self, input: Input) -> Update {
        let nav = input.nav;
        let now = [(nav.up, held::UP), (nav.down, held::DOWN), (nav.left, held::LEFT), (nav.right, held::RIGHT), (nav.accept, held::ACCEPT), (nav.back, held::BACK)]
            .iter()
            .filter(|(on, _)| *on)
            .fold(0, |all, (_, bit)| all | bit);
        let pressed = now & !std::mem::replace(&mut self.held, now);
        let [x, y] = self.mouse.unwrap_or_default().map(|points| points * input.pixels_per_point);
        let frame = pause::Input {
            now_ms: self.started.elapsed().as_millis() as u64,
            held: now,
            pressed,
            x,
            y,
            wheel: std::mem::take(&mut self.wheel),
            pad: input.pad,
            pointer: self.mouse.is_some(),
            down: self.down,
            went_down: std::mem::take(&mut self.went_down),
            went_up: std::mem::take(&mut self.went_up),
        };
        let Some(drawing) = self.screens.frame(&frame, input.size) else {
            eprintln!("[menu] the pause menu's letters cannot be made");
            self.open = false;
            return Update::default();
        };
        let triangles = drawing.commands.iter().map(|command| triangles(command, &drawing)).collect();
        let mut update = Update { triangles, picture: drawing.font.map(|(coverage, size)| (coverage.to_vec(), size)), changed: None, quit: drawing.quit };
        self.open = drawing.open;
        if drawing.changed {
            match Settings::read(&self.file) {
                Ok(settings) => {
                    sound::set_volume(settings.volume as f32 / 100.0);
                    rate::set_full(settings.full_rate);
                    update.changed = Some(Box::new((renderers(&self.settings), renderers(&settings))));
                    self.settings = settings;
                }
                Err(e) => eprintln!("[menu] {}: {e}", self.file.display()),
            }
        }
        update
    }
}

/// One command's triangles, with only the vertices they use.
fn triangles(command: &pause::Command, drawing: &pause::Drawing) -> Triangles {
    let indices = &drawing.indices[command.first as usize..(command.first + command.count) as usize];
    let (first, last) = indices.iter().fold((u32::MAX, 0), |(low, high), &i| (low.min(i), high.max(i)));
    Triangles {
        clip: command.clip,
        vertices: drawing.vertices[first as usize..=last as usize].iter().map(|v| (v.position, v.uv, v.color)).collect(),
        indices: indices.iter().map(|i| i - first).collect(),
    }
}
