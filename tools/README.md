# tools

| Tool | What it does |
|---|---|
| [lo12](lo12) | Makes the library with the game's code, in `data/code` (`cargo run --release -p lo12 -- build`) |
| [train.sh](train.sh) | Makes the profile of what the game runs, with which every library is compiled |
| [live.sh](live.sh) | Opens the game and gives it orders while it runs, one at a time or from a file: press, point, type, wait, take a picture. The game goes by its own fields and stands still between two orders (recomp-wii, `orders`) |
| [git/pre-commit](git/pre-commit) | Refuses anything of the game in a commit |
