# Changelog

For players: what changed in each release.

## Unreleased

The game's code is prepared again once, as in every update that changes how it is made.

### Changes

- The game's code is compiled knowing which parts of it run the most, from 29 of the events played: it takes from 4 to 18 % less of the
  processor, depending on the event.
- A page for the mods, to turn each one on or off and to order them.
- On Linux, the game's window has the program's icon and joins it in the taskbar.

## 1.1.0

**Your copy can now be from any region.** The game's code is prepared again once, as in every update that changes how it is made.

### Changes

- Copies from the USA (`SIIE8P`), Japan (`SIIJ01`) and Korea (`SIIK01`) work too, besides the European one.
- `System's`, the language's usual setting, works on Windows: there the game was always in English. And every copy, whatever its
  region, can be in any of the game's eight languages, Korean now among them.
- The left stick's click and the `` ` `` key no longer make the game run at four times its speed (#2).

## 1.0.0

**The first release: the game, native on Windows and Linux, from your own copy.** The 31 events of Single Match open and have been
tried for a while, alone; only the 100 m has been played to the end, and with two players. London Party and Bonus Mode have not been
tried: please report what you find.

### Changes

- Choose your copy in the window it opens with, and it gets the game ready: it takes out the files and compiles the game's code on
  your PC. It uses your Rust compiler if you have one, or downloads one just for that and removes it.
- Events that the Wii shows at 30 frames a second run at 60 (`Events at 60 frames a second`).
- Resolution up to 2160 lines, smooth edges, sharp textures at an angle and full screen, from the settings.
- The Wii Remote with the keyboard and mouse or a gamepad; a second gamepad is the second player.
- The left stick, or W A S D, tilts the remote and gives a shake its direction. The events that hold it sideways need no turning: A is
  the 2 button and B is 1.
- Names are typed on your keyboard.
- One language: the one in the settings and the one in the game's own Options are the same, with the saves you already have too.
- Riivolution mods that replace files, in the data folder's `mods`.
- It tells you when a new version is out, and updates itself if you accept.
