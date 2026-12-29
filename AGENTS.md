# Guide for coding agents

Read this before changing lo12-recomp with an AI agent.

## What this is

A static recompilation of *Mario & Sonic at the London 2012 Olympic Games* (Wii) to a native program. What is in each folder:
[README.md](README.md#layout). Sources and their licences: [docs/research.md](docs/research.md).

## Hard rules

- **No emulation.** No CPU or DSP interpreter or JIT, not even as a fallback; no interpreted shaders; no emulator as the
  runtime. If a fix seems to need one, it is the wrong fix. An emulator is only an external reference to compare against.
- **The one exception, graphics.** The runtime reads the GX command stream the game writes and draws it with Vulkan, as
  the base (FaceShip) does. It goes no further: no GPU timing and no other chip handled this way.
- **Nothing of the game in git.** No code, assets, keys, dumps, shaders or pictures of the game, nor anything generated
  from them. `game/` is read-only. `tools/git/pre-commit` checks it.
- **Licences first.** Before copying code, name the project, its licence and the commit in
  [docs/research.md](docs/research.md). From projects without a licence, ideas only.
- **A port of our own on an existing base.** The recompiler and the runtime come from an existing project; our work is
  what belongs to this game.
- **No internet.** The game connects to nothing outside; at most, the local play the original has. The one exception is
  the program's own update ([recomp-update](https://github.com/adriadam10/recomp-update)): it reads this repository's latest
  release and nothing else, and a setting turns it off. (Getting the
  game ready may download the Rust compiler, from Rust's site, if the player has none: that is before there is a game.)
- **Updates only if the player accepts them.** From the first release on; under RecompLauncher the program does not
  check, the launcher does.
- **One menu and launcher**: [recomp-menu](https://github.com/adriadam10/recomp-menu)'s, by way of recomp-wii's `menu`, with
  the app's own icon. Here are only its colours, words and languages (`game-build/app/src/menu.rs`).
- **A compile cache that hits.** sccache, here and in CI. The translated code depends only on recomp-wii's
  `runtime` (processor and memory).
- **Mods are a basic feature.** Riivolution mods (recomp-wii's `hw`, `riivolution.rs` and `mods.rs`) replace the disc's files as the
  game runs, and the copy is never changed. A mod's code is never interpreted: translated ahead of time, or reported as not
  applied.
- **Text is typed on the computer's keyboard.** While the game's own on-screen keyboard is up, letters, Backspace, Return
  and Escape act on it, and are not buttons; the pointer still works.
- **The running game takes orders.** `tools/live.sh` opens it, presses, points, types and takes a picture; a way through the
  game is found with it, not with presses written blind. A test run counts time in the game's own fields and never in seconds of
  the host: whatever answers the game with a time asks `wii_runtime::clock`, or two runs would differ.

- **The game's code is a library the player's machine makes** (`crates/code` and recomp-wii's `library`), with the player's Rust
  compiler or one it downloads. Changing what it is made from (`stamp` in `crates/code/src/lib.rs`, and in recomp-wii its translator and
  runtime) makes every player compile it again: about ten minutes, and a line in the changelog.
- **What is not of this game goes in [recomp-wii](https://github.com/adriadam10/recomp-wii)**, the base shared with other recomps, and
  comes here by its tag, the same for every crate (`Cargo.toml`). To try a change before it has one, `[patch]` it to a local copy.
- **What CI checks has no game.** `.github/workflows/ci.yml` runs the tests and compiles the program; recomp-wii's own tries the
  library with an executable made for it.

## Conventions

- Everything in English: code, comments, docs, commits (Conventional Commits) and pull requests.
- Every script starts with what it does, why and how to run it. A new tool gets its row in [tools/README.md](tools/README.md).
- Fix a feature that causes a bug where it breaks; do not switch it off.
