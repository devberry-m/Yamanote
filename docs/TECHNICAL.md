# Technical notes

[Overview](FEATURES.md) · [Getting started](GETTING-STARTED.md) · [Single screen and display](DISPLAY.md) · [Options and bug fixes](OPTIONS.md) · **Technical notes**

How Yamanote works, for people who want to build it, change it or look into the game. File formats,
script commands and memory addresses are in [How the game works inside](game-internals.md).

## From cartridge to window

1. **Check.** `src/game.rs` reads the cartridge image and compares the title ID, the product code and
   the SHA-256 of the game's code. Only revision 0 of the North American version passes, because
   everything below depends on its addresses.
2. **Translate.** [Mido](https://github.com/K1ngst0m/Mido) translates the game's ARM code, about 80,000
   functions, into native code. On a desktop computer this takes about a quarter of a second, so it
   happens at every start and nothing derived from the game is stored.
3. **Run.** Mido also stands in for the 3DS: its system calls, files, sound and graphics chip. The
   graphics are drawn with Vulkan, or in software without it.
4. **Change.** Yamanote hooks some of the game's functions for the bug fixes and options.
5. **Show.** For every frame, Yamanote works out which part of the game is on screen and builds the
   single picture with SDL 3.

## The single screen

The game draws its menus, portraits and dialogue as flat rectangles. Yamanote reads that list for the
lower screen and can move each rectangle on its own.

| File | Job |
|---|---|
| `src/pieces.rs` | Collects the rectangles of a frame with their position, color and texture |
| `src/screens.rs` | Recognizes the screen (battle, city, menu, title and so on) from the textures in use |
| `src/layout.rs` | Decides where everything goes, and where a mouse click lands on the touch screen |
| `src/stage.rs` | Draws the result |

Many backgrounds are larger than the 3DS shows, which is why they can fill 16:9 without stretching. The
map of Tokyo is 500×380 pixels and the streets in fights are 480×400, while the lower screen has
320×240. Where there is no larger picture, the **Side Borders** option decides what fills the sides.

## Fixes and options

- `src/settings.rs` has one table with every option. The menu, `settings.txt` and the command line all
  read it.
- `src/hooks.rs` runs our code before or after a function of the game.
- `src/fixes.rs`, `src/rules.rs` and `src/sound.rs` hold the bug fixes, the gameplay options and the
  sound options.

Most gameplay options change a value only while the game's function that reads it runs, then put the
original back. This keeps them out of your saves. The price options are fixed while their screen is open,
because the game reads a price more than once during a purchase.

## Command line

| Option | What it does |
|---|---|
| `--game FILE` | The cartridge image |
| `--data DIR` | The folder for saves, settings and captures |
| `--verify` | Checks the cartridge and stops |
| `--option "KEY=VALUE,..."` | Sets [options](FEATURES.md#all-settings), such as `fights=Harder,voices=On` |
| `--fixes all`, `none` or `KEY,...` | Chooses the bug fixes |
| `--resolution 1` to `4` | The internal resolution for this start |
| `--size 1920x1080` | The size of the window |
| `--help` | Lists everything, with the options for testing |

Without `--game`, Yamanote looks for `dump/dso-usa.decrypted.3ds` next to the program and uses the folder
`user` beside it.

RecompLauncher uses `--prepare` to check the cartridge and `--play` to start the game, and sets the folder
with the variable `RECOMPLAUNCHER_DATA`. `recomplauncher.json` describes this.

## Testing

`tools/run.py` plays without a window from a script of button presses and saves pictures of chosen
frames. It needs Python with Pillow, a built program and your cartridge image in `dump/`. The same script
always gives the same result, and a run can go on from the end of another:

```sh
python3 tools/run.py first "w300 A w60 down*2 A w200" --every 100
python3 tools/run.py second "A w120" --after first --layout right
```

Each run is written to `work/runs/NAME`. Here `w300` waits 300 frames, `A` taps a button and `down*2` taps it
twice. Runs start with every fix and option off, unless you pass `--fixes` or `--option`.

What has been tested so far:

- 175 scripted sessions with 895,989 frames, with random input, resets while saving, and the strongest
  options. See the [test notes](stress-2026-12-28.md).
- All 176 battles, each started directly.
- Each bug fix, on and off, in the running game. See
  [Known problems of the 3DS version](remake-issues.md).

Still open are a full playthrough, Windows outside of Wine and physical controllers.

## Building

See [Build from source](../README.md#build-from-source). Every push to the public repository builds the
Linux and Windows packages on GitHub and runs the tests that don't need the cartridge.

`scripts/sync_wiki.py` makes the [wiki](https://github.com/devberry-m/Yamanote/wiki) from the pages in
`docs/`. To change a page, edit it there.
