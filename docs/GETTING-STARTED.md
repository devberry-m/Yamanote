# Getting started

[Overview](FEATURES.md) · **Getting started** · [Single screen and display](DISPLAY.md) · [Options and bug fixes](OPTIONS.md) · [Technical notes](TECHNICAL.md)

## First launch

Yamanote comes without the game. You need your own decrypted copy of the North American cartridge,
see [Supported game](../README.md#supported-game).

1. Unpack the zip from the [releases page](https://github.com/devberry-m/Yamanote/releases) into
   its own folder.
2. Create a folder named `dump` next to the program.
3. Put your cartridge image into it and name it `dso-usa.decrypted.3ds`.
4. Start `yamanote` (`yamanote.exe` on Windows).

There is nothing to install or build. Yamanote translates the game's code each time it starts, which
takes less than a second on a desktop computer.

To keep the image somewhere else, or under another name, start Yamanote from a terminal and say
where it is. `--data` is the folder for saves and settings:

```sh
./yamanote --game /path/to/game.3ds --data user
```

On Windows:

```bat
yamanote.exe --game "D:\Games\game.3ds" --data user
```

## With RecompLauncher

With [RecompLauncher](https://recomplauncher.com) you pick your `.3ds`, `.cci` or `.cxi` file once.
It checks that the file is the right version, then starts the game directly. Yamanote's settings
are on the game's page, and they are the same ones as in the game.

Saves, settings and captures go into RecompLauncher's own folder for the game, `recompdata`. To
bring your saves along from a separate Yamanote folder, close the game and copy these two:

| From your Yamanote folder | To |
|---|---|
| `user/user/savedata` | `recompdata/user/savedata` |
| `user/settings.txt` | `recompdata/settings.txt` |

## Playing

The [controls](../README.md#controls) are in the readme. A few things that help at the start:

- **Options:** `F3`, or press the left stick. The game pauses while they are open.
- **Confirm button:** as on the 3DS, the right button (A on a Nintendo pad, B on an Xbox pad)
  confirms. **Options › Controls › Confirm Button** moves it to the bottom button.
- **Fast-forward:** hold `Shift` or the right trigger, or press `T` to keep it on. `[` and `]`
  change the speed from 1x to 4x.
- **Mouse:** a left click works like the 3DS's touch screen.
- **Back to the title screen:** L, R and Start together (`Q`, `E` and `Space`), as on the 3DS. This
  doesn't save.

## Saves

The game saves as on the 3DS, in three slots plus a suspend save. Everything is in the `user` folder
next to the program:

| Where | What |
|---|---|
| `user/user/savedata` | Your saves |
| `user/settings.txt` | Your options |
| `user/captures` | Screenshots and videos |

Copy the whole `user` folder to back it up.

## Updating

Unpack the new version into a new folder, then move `dump` and `user` from the old one into it.
With RecompLauncher, your saves are in `recompdata`, apart from the program.

## Screenshots and video

| | Keyboard | Controller |
|---|---|---|
| **Screenshot** (PNG) | `I`, `F9`, `F12` or `Print Screen` | Select + LB, or the Share button |
| **Start or stop a video** (MP4, 60 fps, with sound) | `O` or `F10` | Select + RB |

Videos need [FFmpeg](https://ffmpeg.org/) on your `PATH`. **Options › Debug** sets the size of both.

## When something doesn't work

Yamanote writes its messages to the terminal. If the window closes right away, start it from a
terminal to read them.

| Message | What to do |
|---|---|
| A list of options starting with `yamanote --game FILE` | It didn't find the game. Check the folder `dump` and the name `dso-usa.decrypted.3ds`. On Windows, make sure the name doesn't end in `.3ds.3ds`. |
| `this NCCH is encrypted` or `the dump is still partly encrypted or damaged` | Your image has to be decrypted first. |
| `unrecognized ROM format` | The file is not a 3DS cartridge image, or it is damaged or still zipped. |
| `Expected the decrypted USA cartridge` | It is another game or another region. |
| `Unknown code revision` | It is the right game, but another revision or a patched copy. Only the unmodified revision 0 works. |
| `drawing in software` | Yamanote found no Vulkan. The game runs slowly and in 1x. Update your graphics driver. |
| `Recording requires ffmpeg installed on PATH` | Install [FFmpeg](https://ffmpeg.org/) to record videos. Screenshots work without it. |

If none of this helps, open an [issue](https://github.com/devberry-m/Yamanote/issues) with the
messages from the terminal. Please never attach the game itself.
