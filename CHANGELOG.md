# Changelog

For players: what changed in each release.

## 1.3.0

**The game's pictures show the buttons of what you play with**: your gamepad's or your keyboard's, instead of the Wii Remote's. The game
got ready by 1.2.0 is still good: there is nothing to prepare again.

### Changes

- The buttons in the game's pictures are those of what you play with: an Xbox, PlayStation, Nintendo Switch or Steam controller, or the
  keyboard and mouse, and they change as you pick up another. Where the Wii Remote is held sideways, they are the ones that do it
  there. "Buttons shown", in the settings and in the menu while playing, keeps one kind, or the Wii Remote's.
- A gamepad opens "View Controls" in the events, with the left stick's click: no button of it did what − does.

## 1.2.0

**London Party can be played, and a gamepad with motion sensors moves the Wii Remote as you move it.** The swimming pool shows its water,
surfaces seen at a slant are sharp, and the game keeps its own speed on slow screens. The game's code is prepared again once, as in every
update that changes how it is made.

### Changes

- The game's code is compiled knowing which parts of it run the most, from 29 of the events played: it takes from 4 to 18 % less of the
  processor, depending on the event.
- A page for the mods, to turn each one on or off and to order them.
- The setting for events at 60 frames a second is said in Spanish, French, German and Italian too.
- On Linux, the game's window has the program's icon and joins it in the taskbar.
- London Party: the stick, W A S D and the d-pad move where you push them. They were a quarter turn off, and the buttons were not
  the ones it asks for (#3).
- A gamepad with motion sensors is moved as the Wii Remote would be: the game is told which way it is swung, and not only that it is
  shaken. Its left stick tilts too, which it did not do with sensors (#2).
- The stick up raises the Wii Remote where it points at the screen, and down lowers it, as the poses of synchronized swimming ask: it was
  the other way round (#2).
- A second gamepad has the stick, the d-pad and every button: it only had A, B and the shake, and its player could not move in London
  Party nor in the events that hold the Wii Remote sideways.
- Turning the stick round and round swings the Wii Remote around, as the hammer asks (#2).
- A shake, with X, Y or its key, is as hard as a real one: the landing in the uneven bars takes it, as you touch the ground, and until
  now it could not be nailed (#2).
- The water of the swimming pool shows the pool under it: it showed the scene in rays of colour. Other things drawn with a matrix of
  their own look right too.
- Surfaces seen at a slant are as sharp as on the console, and with their own picture: the windows and lane ropes of the pool, the beams
  of the spotlights in the gymnastics, the floors of the trampoline and the velodrome.
- London Party no longer closes on its own as a minigame ends and the city comes back.
- On a screen that refreshes less than 60 times a second (a handheld at 40 Hz, a television at 50 or 30), the game goes at its own speed.
  It went up to a quarter slower, at the pace of the screen.
- Trampoline: with Z held (left trigger, left Shift), the stick to a side turns the Wii Remote right over, which is what a somersault
  with a twist asks for. The stick alone leans it too little for that (#2).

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
