//! A pause menu of the program's own in place of the settings menu: the window opens it as it does that one (F2, both
//! sticks, a gamepad's View), holds the game still while it is open and shows what it draws.

use crate::painter::{MenuFrame, Page};
use egui::epaint::{Mesh, Primitive, Vertex};
use sb4_settings::Settings;
use std::sync::{Arc, Mutex};

pub use crate::settings_menu::Pointer;
pub use egui::PointerButton;

/// What the menu is worked with, each time it is due.
#[derive(Clone, Copy, Debug)]
pub struct Input {
    pub nav: sb4_input::Nav,
    /// A gamepad is connected.
    pub pad: bool,
    /// The size to draw at, in pixels, and how many of them a point is (the mouse's places are in points).
    pub size: [f32; 2],
    pub pixels_per_point: f32,
}

/// Triangles with one picture, `clip` (left, top, right, bottom) in pixels. Colours are not premultiplied.
pub struct Triangles {
    pub clip: [f32; 4],
    pub vertices: Vec<([f32; 2], [f32; 2], [u8; 4])>,
    pub indices: Vec<u32>,
}

#[derive(Default)]
pub struct Update {
    /// The menu's picture, while it is open.
    pub triangles: Vec<Triangles>,
    /// The picture they are painted with, when it is new: its coverage, a byte a pixel, and its size.
    pub picture: Option<(Vec<u8>, [usize; 2])>,
    /// The settings were changed, from the first to the second.
    pub changed: Option<Box<(Settings, Settings)>>,
    pub quit: bool,
}

pub trait PauseMenu: Send {
    fn is_open(&self) -> bool;
    fn open(&mut self, open: bool);
    fn pointer(&mut self, pointer: Pointer);
    /// Called while it is open.
    fn update(&mut self, input: Input) -> Update;
}

static MENU: Mutex<Option<Box<dyn PauseMenu>>> = Mutex::new(None);

/// Makes `menu` the one the window opens. Before the window is made.
pub fn set_pause_menu(menu: Box<dyn PauseMenu>) {
    *MENU.lock().unwrap_or_else(|e| e.into_inner()) = Some(menu);
}

pub(crate) fn take() -> Option<Box<dyn PauseMenu>> {
    MENU.lock().unwrap_or_else(|e| e.into_inner()).take()
}

/// The letters' picture among the renderer's.
const PICTURE: egui::TextureId = egui::TextureId::User(0x7061_7573);

/// What the renderer shows of `update`, drawn `size` pixels big.
pub(crate) fn frame(update: &mut Update, size: [f32; 2]) -> MenuFrame {
    let mut textures = egui::TexturesDelta::default();
    if let Some((coverage, picture)) = update.picture.take() {
        let pixels = coverage.iter().map(|&a| egui::Color32::from_rgba_premultiplied(a, a, a, a)).collect();
        let image = egui::ColorImage { size: picture, pixels };
        textures.set.push((PICTURE, egui::epaint::ImageDelta::full(image, egui::TextureOptions::LINEAR)));
    }
    let point = |p: [f32; 2]| egui::pos2(p[0], p[1]);
    let primitives = update
        .triangles
        .drain(..)
        .map(|t| egui::ClippedPrimitive {
            clip_rect: egui::Rect::from_min_max(egui::pos2(t.clip[0], t.clip[1]), egui::pos2(t.clip[2], t.clip[3])),
            primitive: Primitive::Mesh(Mesh {
                indices: t.indices,
                vertices: t.vertices.into_iter().map(|(at, uv, c)| Vertex { pos: point(at), uv: point(uv), color: premultiplied(c) }).collect(),
                texture_id: PICTURE,
            }),
        })
        .collect();
    MenuFrame { page: Some(Page { primitives: Arc::new(primitives), size, whole: false, patches: Vec::new() }), textures }
}

/// The bytes times their alpha, as the shader blends them (egui's own conversion does it in linear light).
fn premultiplied([r, g, b, a]: [u8; 4]) -> egui::Color32 {
    let by = |c: u8| ((u32::from(c) * u32::from(a) + 127) / 255) as u8;
    egui::Color32::from_rgba_premultiplied(by(r), by(g), by(b), a)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_are_multiplied_by_their_alpha_as_bytes() {
        assert_eq!(premultiplied([255, 128, 0, 255]), egui::Color32::from_rgba_premultiplied(255, 128, 0, 255));
        assert_eq!(premultiplied([255, 128, 0, 51]), egui::Color32::from_rgba_premultiplied(51, 26, 0, 51));
    }

    #[test]
    fn the_letters_go_to_the_renderer_once() {
        let mut update = Update { picture: Some((vec![0, 255], [2, 1])), ..Update::default() };
        assert_eq!(frame(&mut update, [640.0, 480.0]).textures.set.len(), 1);
        assert!(frame(&mut update, [640.0, 480.0]).textures.set.is_empty());
    }
}
