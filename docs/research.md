# Research

## Sources

| Project | Licence | Commit | What is taken |
|---|---|---|---|
| [recomp-wii](https://github.com/adriadam10/recomp-wii) | GPL-3.0 | `v0.3.4` | The recompiler and what replaces the console, as a dependency. It comes from FaceShip, with code of wiikit and Dolphin: its `docs/research.md` |
| [FaceShip](https://github.com/tangerineturtle1/Faceship) | GPL-3.0 | `3aef365` (21/12/2026) | The base, by way of recomp-wii, and here the hooks for threads and the Wii Remote (`game/app/src/hooks.rs`, `remote.rs`); the idea of the orders to a running game (`ctl.rs`) |
| [recomp-menu](https://github.com/adriadam10/recomp-menu) | MIT | recomp-wii's submodule | The launcher's screens, by way of recomp-wii's `menu`, with Dear ImGui and Nunito: their notices go in the package |

## Looked at, not used

| Project | Licence | Why not |
|---|---|---|
| [mario-and-sonic-london-2012-native](https://github.com/SirWinstonChurchillTheFirst/mario-and-sonic-london-2012-native) | GPL-3.0 | The same game and version, in beta: scripts over a fork of wii-recomp. A reference to compare against |
| [wii-recomp](https://github.com/Zontex/wii-recomp) | GPL-3.0 | Falls back on a CPU interpreter, and a DSP one for sound programs it does not know |
| [wiikit](https://github.com/vs-sr-dev/wiikit) | MIT | Not the base (OpenGL, less far along), but the source to port for RSO modules and AX sound |
| [Wiicompiled](https://github.com/patchzyy/Wiicompiled) | GPL-3.0 | Ruled out as a base |

## The versions of the game

Europe `SIIP8P`, USA `SIIE8P`, Japan `SIIJ01` and Korea `SIIK01`, all of revision 0, compared on 27/12/2026:

- Europe and the USA have the same `main.dol` and the same 38 modules, byte for byte: their translated code is one.
- Japan and Korea have the same `William.cpk`, and a `main.dol` with one byte of data apart from Europe's (0x805958fb: 0, not 2).
- Between the two pairs five modules differ: `ACTION_PARK`, `GAME_BICYCLE`, `GAME_FOOTBALL`, `STAFF_ROLL` and `TITLE`. Those after
  `STAFF_ROLL`, 98 KB longer in Japan and Korea, are linked further on, and so is the hook in `TITLE` (`crates/code/src/versions.rs`).
- All four carry the texts of the eight languages, Korean too.

## The game's executable

- One `main.dol` of 6,351,392 bytes (5.4 MB of code), plus 38 RSO modules and their export list (`William.sel`) inside
  `William.cpk`, under `rso/`: about one per event, 12.4 MB of code in all. RSO modules keep their symbol names.
- The base handles neither RSO modules nor the SDK's AX sound program (its own is the one of Nintendo's Zelda family).
  wiikit has both (`rso.py`, `runtime/rso.cpp`, `runtime/ax.cpp`, MIT) and translates the modules ahead of time.
- RVL SDK of 23/08/2010. Middleware seen in its strings: NW4R and CRI.
- The base's analysis finds 21,700 functions; 546 indirect jumps are left as indirect tail calls.
