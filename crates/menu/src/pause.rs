//! The pause menu's screens, over the held game: each frame gives the triangles to draw (`cpp/pause.cpp`).

use std::ffi::{CString, c_char, c_void};
use std::path::Path;

/// What is held, as a set of bits.
pub mod held {
    pub const UP: u32 = 1 << 0;
    pub const DOWN: u32 = 1 << 1;
    pub const LEFT: u32 = 1 << 2;
    pub const RIGHT: u32 = 1 << 3;
    pub const ACCEPT: u32 = 1 << 4;
    pub const BACK: u32 = 1 << 5;
}

/// A frame's input; places are in pixels of the frame.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Input {
    pub now_ms: u64,
    pub held: u32,
    /// Those that went down since the last frame.
    pub pressed: u32,
    pub x: f32,
    pub y: f32,
    /// Notches, away from the player positive.
    pub wheel: f32,
    /// A gamepad is connected.
    pub pad: bool,
    /// The mouse is somewhere over the frame.
    pub pointer: bool,
    pub down: bool,
    pub went_down: bool,
    pub went_up: bool,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Vertex {
    pub position: [f32; 2],
    pub uv: [f32; 2],
    /// Red, green, blue and alpha, not premultiplied.
    pub color: [u8; 4],
}

/// Triangles that share a clip rectangle (left, top, right, bottom).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Command {
    pub clip: [f32; 4],
    pub first: u32,
    pub count: u32,
}

#[repr(C)]
struct RawDrawing {
    vertices: *const Vertex,
    indices: *const u32,
    commands: *const Command,
    font: *const u8,
    vertex_count: u32,
    index_count: u32,
    command_count: u32,
    font_width: u32,
    font_height: u32,
    open: bool,
    changed: bool,
    quit: bool,
}

/// A frame of the menu. All its triangles are painted with one picture, the letters'.
pub struct Drawing<'a> {
    pub vertices: &'a [Vertex],
    pub indices: &'a [u32],
    pub commands: &'a [Command],
    /// The letters' picture when it is new: its coverage, a byte a pixel, and its width and height.
    pub font: Option<(&'a [u8], [usize; 2])>,
    /// Whether the menu is still open, a setting was changed in its file, or the player chose to end the game.
    pub open: bool,
    pub changed: bool,
    pub quit: bool,
}

unsafe extern "C" {
    fn lo12_pause_new(manifest: *const c_char, settings: *const c_char) -> *mut c_void;
    fn lo12_pause_free(pause: *mut c_void);
    fn lo12_pause_open(pause: *mut c_void, open: bool);
    fn lo12_pause_frame(pause: *mut c_void, input: *const Input, width: f32, height: f32, out: *mut RawDrawing) -> bool;
}

pub struct Pause(*mut c_void);

// SAFETY: what it points at belongs to it alone and is used by one thread at a time (`&mut self`).
unsafe impl Send for Pause {}

/// The slice at `data`, which an empty vector may give as null.
unsafe fn slice<'a, T>(data: *const T, count: u32) -> &'a [T] {
    // SAFETY: the caller's.
    if count == 0 { &[] } else { unsafe { std::slice::from_raw_parts(data, count as usize) } }
}

impl Pause {
    pub fn new(manifest: &Path, settings: &Path) -> Result<Self, String> {
        let text = |path: &Path| CString::new(path.as_os_str().as_encoded_bytes()).map_err(|_| format!("{} has a zero byte", path.display()));
        let (manifest, settings) = (text(manifest)?, text(settings)?);
        // SAFETY: it copies both strings.
        Ok(Self(unsafe { lo12_pause_new(manifest.as_ptr(), settings.as_ptr()) }))
    }

    /// Opens it, on its first list, or closes it.
    pub fn open(&mut self, open: bool) {
        // SAFETY: `self.0` lives until the drop.
        unsafe { lo12_pause_open(self.0, open) }
    }

    /// Draws a frame `size` pixels big; `None` where its letters cannot be made.
    pub fn frame(&mut self, input: &Input, size: [f32; 2]) -> Option<Drawing<'_>> {
        let mut raw = std::mem::MaybeUninit::<RawDrawing>::uninit();
        // SAFETY: it fills `raw` where it returns true, with places that stay until the next call, which needs `self`.
        unsafe {
            if !lo12_pause_frame(self.0, input, size[0], size[1], raw.as_mut_ptr()) {
                return None;
            }
            let raw = raw.assume_init();
            let font = (!raw.font.is_null()).then(|| (slice(raw.font, raw.font_width * raw.font_height), [raw.font_width as usize, raw.font_height as usize]));
            Some(Drawing {
                vertices: slice(raw.vertices, raw.vertex_count),
                indices: slice(raw.indices, raw.index_count),
                commands: slice(raw.commands, raw.command_count),
                font,
                open: raw.open,
                changed: raw.changed,
                quit: raw.quit,
            })
        }
    }
}

impl Drop for Pause {
    fn drop(&mut self) {
        // SAFETY: made by `lo12_pause_new`, and dropped once.
        unsafe { lo12_pause_free(self.0) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: [f32; 2] = [1280.0, 720.0];

    fn paused(name: &str) -> (Pause, std::path::PathBuf) {
        let file = std::env::temp_dir().join(format!("lo12-pause-{}-{name}.ini", std::process::id()));
        let _ = std::fs::remove_file(&file);
        let manifest = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../recomplauncher.json"));
        let mut pause = Pause::new(manifest, &file).unwrap();
        pause.open(true);
        (pause, file)
    }

    /// Presses `button` and lets go, with some frames after it, and says whether the menu is open, a setting was
    /// changed and the player quits.
    fn press(pause: &mut Pause, at: &mut u64, button: u32) -> [bool; 3] {
        let mut said = [true, false, false];
        for frame in 0..30 {
            *at += 16;
            let input = Input { now_ms: *at, held: if frame < 3 { button } else { 0 }, pressed: if frame == 0 { button } else { 0 }, ..Input::default() };
            let drawn = pause.frame(&input, SIZE).unwrap();
            said = [drawn.open, said[1] || drawn.changed, said[2] || drawn.quit];
        }
        said
    }

    // One test: Dear ImGui keeps its context in a global, and tests run at the same time.
    #[test]
    fn it_draws_and_does_what_is_pressed() {
        let (mut pause, file) = paused("menu");
        let mut at = 1000;
        {
            let first = pause.frame(&Input { now_ms: at, ..Input::default() }, SIZE).unwrap();
            let (coverage, [w, h]) = first.font.expect("the letters come with the first frame");
            assert_eq!(coverage.len(), w * h);
            assert!(first.open && !first.commands.is_empty());
            let most = first.vertices.len() as u32;
            assert!(first.indices.iter().all(|&i| i < most));
            assert!(first.commands.iter().all(|c| (c.first + c.count) as usize <= first.indices.len()));
        }
        assert!(pause.frame(&Input { now_ms: at + 16, ..Input::default() }, SIZE).unwrap().font.is_none());
        // Settings, and the second of them, after the language: full screen.
        press(&mut pause, &mut at, held::DOWN);
        press(&mut pause, &mut at, held::ACCEPT);
        press(&mut pause, &mut at, held::DOWN);
        assert_eq!(press(&mut pause, &mut at, held::ACCEPT), [true, true, false]);
        assert!(crate::Settings::read(&file).unwrap().fullscreen);
        // Back to the list, and back to the game.
        assert_eq!(press(&mut pause, &mut at, held::BACK), [true, false, false]);
        assert_eq!(press(&mut pause, &mut at, held::BACK), [false, false, false]);
        std::fs::remove_file(file).unwrap();
    }
}
