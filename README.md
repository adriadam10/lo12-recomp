<p align="center"><img src="packaging/icon.svg" width="128" alt="lo12-recomp logo"></p>

<h1 align="center">lo12-recomp</h1>

<p align="center"><b><i>Mario & Sonic at the London 2012 Olympic Games</i> (Wii) recompiled to run natively.</b></p>

<p align="center">
  <b><a href="https://github.com/adriadam10/lo12-recomp/releases">Releases</a></b> ·
  <a href="CHANGELOG.md">Changelog</a> ·
  <a href="https://github.com/adriadam10/lo12-recomp/issues">Issues</a> ·
  <a href="docs/">Docs</a>
</p>

You need your own copy of the game, dumped from your own console: nothing of the game is in this repository or its
releases. Not affiliated with or endorsed by the game's publisher.

**It is a recompilation, not an emulator.** The game's PowerPC code is translated to Rust ahead of time and compiled for your
CPU; there is no interpreter or JIT.

## Status

Early: the first release was 1.0.0 (December 2026). The 31 events of Single Match open and have been tried for a while, at 60 pictures a
second, and their picture compared with Dolphin's; only a few have been played to the end. London Party has been seen from its tutorial
to its winner, though not in one whole game, and Bonus Mode has been seen whole.

- **Windows 10 or 11, or Linux** from 2022 or newer (glibc 2.35), with an x86-64 processor from 2013 or newer (AVX2) and a graphics
  card that has Vulkan 1.3.
- **Your copy of the game, from any region**: Europe (`SIIP8P`), USA (`SIIE8P`), Japan (`SIIJ01`) or Korea (`SIIK01`).
  Whichever it is, it plays in your system's language, or the one you choose: English, German, French, Spanish, Italian, Dutch, Japanese
  or Korean.

## Playing

Your copy can be an `.rvz`, `.wia`, `.wbfs`, `.iso` or `.ciso`. The last three are encrypted, and need the Wii's common key, which is
not here: put it in `common-key.bin`, in the data folder. An `.rvz` or a `.wia` needs none.

The first time, the program compiles the game's code on your PC. It uses the Rust compiler you have, if it is 1.100 or newer;
if you have none, it downloads one just for that (120 to 140 MB) and removes it afterwards. You install nothing. It takes some
minutes, and is done again only when an update changes how the code is made.

**Easy Setup**: install it from [RecompLauncher](https://recomplauncher.com/game/lo12-recomp), pick your copy and press Play.
The launcher brings the updates and keeps your saves.

**On its own**: download the file for your system from the [releases](https://github.com/adriadam10/lo12-recomp/releases) and open
it: the AppImage on Linux (allow it to run as a program first), or `lo12-game.exe` in the unpacked `.zip` on Windows. Choose your copy
or drop it on the window; when the game is ready, press Play. When a new version is out it tells you, and updates itself if you
accept. That is all it asks the internet, and the settings turn it off.

Everything it writes goes to `~/.local/share/lo12-recomp`, or `%LOCALAPPDATA%\lo12-recomp` on Windows: the game, your saves
(`nand/`) and the logs (`logs/`). `--data DIR` moves it all.

**Mods**: a folder for each one in `mods/`, there too, laid out as Riivolution has it on its SD card (`mods/NAME/riivolution/*.xml` and
the files it names). In the settings, "Mods" turns each one on or off and puts them in order: if two change the same file, the one
above wins. What a mod changes in the game's code is not applied.

| Wii Remote | Keyboard and mouse | Gamepad |
|---|---|---|
| Pointer | Mouse | |
| A | Space, Return | South, right shoulder |
| B | Left click, Backspace | Right trigger, east |
| Shake | Right click, E | West, north |
| Tilt, and the choice in the menus | W A S D, arrows | Left stick; a gamepad with motion sensors, tilted too |
| Z, C | Left Shift or left Ctrl, C or middle click | Left trigger, left shoulder |
| D-pad | R, F, Z, X | D-pad |
| 1, 2, −, + | 1, 2, Tab, Escape | +: Start; −: left stick's click |
| The program's menu | F2 | Both sticks, View |
| Pictures a second, on the screen | F3 | |

A shake goes up and down, or to the side the stick or W A S D are pushed to: discus and trampoline ask for swings to one side. Where the
game asks you to swing the Wii Remote around, as in the hammer, turn the stick round and round. The stick up raises it and down lowers it,
for the poses of synchronized swimming. With Z held, the stick to a side turns it right over: a twist, for the somersaults of the trampoline.

A gamepad with motion sensors is moved as the Wii Remote would be: swung, tilted or turned round, each to its side. It has them in its
Switch or PlayStation mode; as an Xbox one, Windows does not give them.

Where the game holds the Wii Remote sideways (London Party, most Dream Events, cycling, equestrian, football and beach volleyball) there is nothing to turn:
the stick, W A S D and the d-pad move where you push them, A is the 2 button, B is 1, Z is B and C is A.

The game's pictures show the buttons of what you play with, and change with it; "Buttons shown", in the settings, keeps one kind. One
that a gamepad does not have, as 1, is shown as the Wii Remote's.

When the game asks for your name, just type it: Backspace deletes, Return accepts and Escape leaves.

A second gamepad is the second player.

## Layout

| Folder | What is in it |
|---|---|
| [crates/](crates/) | What of the disc is translated |
| [game-build/](game-build/) | The recompiler's configuration, the program and, once translated, the source of the game's code |
| [tools/](tools/) | Translating, building and testing |
| [packaging/](packaging/) | The packages of a release |
| [tests/](tests/) | Tests that need no game |
| [docs/](docs/) | Research and sources |

The recompiler and what replaces the console are [recomp-wii](https://github.com/adriadam10/recomp-wii), which comes from
[FaceShip](https://github.com/tangerineturtle1/Faceship); cargo fetches it.

After cloning: `git config core.hooksPath tools/git`.

## Building from source

It needs Rust 1.100 or newer, a C++20 compiler, CMake and SDL 3. With your extracted copy in `game/` (the folder with `sys/` and
`files/`):

```sh
cargo run --release -p lo12 -- build           # the library with the game's code, in data/code
cargo run --release -p lo12-game -- --disc game
```

[packaging/build.sh](packaging/build.sh) makes the packages of a release.

Licence: [GPL-3.0](LICENSE).
