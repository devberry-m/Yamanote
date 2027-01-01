<p align="center">
  <img src="docs/images/banner.png" alt="Yamanote: a native 16:9 PC port of Shin Megami Tensei: Devil Survivor Overclocked (2011), showing a battle map, a story scene with Atsuro and the map of Tokyo"><br>
  <i>"Good morning. Here is today's NEWS.<br>Power outages will continue in all parts of Tokyo within the Yamanote loop through the day. All train service is cancelled across all lines. All exits from within the Yamanote loop will be closed.<br>HaVE a nICE daY."</i>
</p>

**Yamanote** runs the North American release of ***Shin Megami Tensei: Devil Survivor Overclocked*** (Nintendo 3DS, 2011) natively on **Windows and Linux**, with both 3DS screens combined into one 16:9 picture. It translates the game's ARM code into native code each time it starts, using [Mido](https://github.com/K1ngst0m/Mido), and adds **up to 4x resolution, fast-forward, bug fixes, difficulty and EXP options, and screenshot and video capture**.

**Play it as it was on the 3DS, or turn on only what you want.** Every fix and option has its own setting that you can change while you play. The four bug fixes start on. Everything that changes the balance starts off.

> [!IMPORTANT]
> **You need your own decrypted copy of the North American game.** Neither this repository nor any release download contains the game, its assets or code generated from it. The pictures on this page are screenshots.

<p align="center">
  <a href="https://recomplauncher.com"><picture><source media="(prefers-color-scheme: dark)" srcset="https://recomplauncher.com/assets/press/launcher/badge-light.svg"><img alt="Get it on RecompLauncher" src="https://recomplauncher.com/assets/press/launcher/badge-dark.svg" height="48"></picture></a>
</p>

<p align="center">
  <a href="#before-and-after"><b>Before and after</b></a> ·
  <a href="#quick-start"><b>Quick start</b></a> ·
  <a href="#what-yamanote-adds"><b>Features</b></a> ·
  <a href="#player-guide"><b>Player guide</b></a> ·
  <a href="#options"><b>Options</b></a> ·
  <a href="#controls"><b>Controls</b></a> ·
  <a href="#supported-game"><b>Supported game</b></a> ·
  <a href="#project-status"><b>Status</b></a> ·
  <a href="#build-from-source"><b>Build</b></a> ·
  <a href="#credits-and-license"><b>Credits</b></a>
</p>

---

## Before and after

![The same moment of the cemetery battle twice. Left: the two screens of the 3DS, with the team's stats above and the map below. Right: Yamanote's single 16:9 picture with the map and the stats side by side](docs/images/before-after.png)

The same moment of the same battle: the two 3DS screens on the left, Yamanote on the right. Press **`F1`** to switch between the single screen and both screens side by side.

---

## Quick start

There is nothing to install or build. The download is about 6 MB.

1. **Unpack** the zip for your system from **[Releases](https://github.com/devberry-m/Yamanote/releases)** into its own folder:

   | System | Package | Needs |
   |---|---|---|
   | **Windows** (64-bit) | `yamanote-<version>-windows-x64.zip` | Graphics driver with Vulkan |
   | **Linux** (x86_64) | `yamanote-<version>-linux-x64.zip` | Graphics driver with Vulkan, glibc 2.35 or later (Ubuntu 22.04, SteamOS 3), X11 or Wayland |

2. **Create a folder named `dump`** next to the program and put your [decrypted cartridge image](#supported-game) in it as `dso-usa.decrypted.3ds`.
3. **Start `yamanote`** (`yamanote.exe` on Windows).

Saves, settings and captures go into a `user` folder next to the program. Copy that folder to back them up. Your cartridge image is never changed.

To keep the image somewhere else, start Yamanote from a terminal:

```sh
./yamanote --game /path/to/game.3ds --data user
```

**With [RecompLauncher](https://recomplauncher.com)** you only pick your `.3ds`, `.cci` or `.cxi` file. It checks the file, starts the game, backs up your saves and shows Yamanote's settings on the game's page.

---

## What Yamanote adds

<table>
  <tr>
    <td width="50%">
      <img src="docs/images/battle.png" alt="Choosing where to move on the battle map, with Yuzu's and Pixie's stats at the right"><br>
      <b>Battle map</b>: Turn order at the top, the selected team's stats beside the map.
    </td>
    <td width="50%">
      <img src="docs/images/skirmish.png" alt="Fighting a Kobold in first person, with its HP, weaknesses and skills at the right"><br>
      <b>Fights</b>: The enemy's HP, resistances and skills stay in view while you choose a move.
    </td>
  </tr>
  <tr>
    <td width="50%">
      <img src="docs/images/story.png" alt="Atsuro talking in Shibuya, with the street filling the whole 16:9 picture"><br>
      <b>Story scenes</b>: Backgrounds fill the whole width, with portraits and dialogue on top.
    </td>
    <td width="50%">
      <img src="docs/images/city.png" alt="The map of Tokyo on the 1st Day at 10:00, with places, actions and the small map"><br>
      <b>Tokyo</b>: Places, actions, timed events and the small map on one screen.
    </td>
  </tr>
</table>

| | |
|---|---|
| **Bug fixes** | Midori and Kaido appear in their own 8th Day rescue battles, fused demons no longer get broken stats, Cursed Dance has the right description and Belberith's Japanese line is translated |
| **Difficulty** | Easier and harder combat damage, and Easy or Normal at any point in a save |
| **Less grinding** | EXP and Macca up to 3x, full EXP from weak demons, cheaper Compendium and free New Game+ rewards |
| **Sound** | Keep the music louder while characters speak, and even out voices that are too loud |
| **Picture** | 1x to 4x resolution, smooth or sharp scaling, side panel on the left or right, fullscreen |
| **Speed** | Fast-forward from 1.25x to 4x, hold or toggle |
| **Capture** | PNG screenshots and 60 fps MP4 video with sound (video needs [FFmpeg](https://ffmpeg.org/)) |

---

## Player guide

- **[Overview and all settings](docs/FEATURES.md)**
- **[Getting started](docs/GETTING-STARTED.md)**: setup, RecompLauncher, saves, updating and troubleshooting
- **[Single screen and display](docs/DISPLAY.md)**: what goes where, and the display settings
- **[Options and bug fixes](docs/OPTIONS.md)**: what each one changes
- **[Technical notes](docs/TECHNICAL.md)**: how it works, the command line and testing

---

## Options

Press **`F3`**, or press the left stick, to pause the game and open the options. They work with the keyboard, a controller or the mouse and are saved right away. `X` resets the open tab and `C` resets everything (North and West on a controller).

### Fixes

All four are on by default.

| Option | What it does |
|---|---|
| **8th Day Rescue Fix** | Puts Midori and Kaido back into their 8th Day rescue battles, where the English version leaves them out. As the mission text says, you now lose if they fall. |
| **Cursed Dance Text Fix** | Corrects the description: the damage depends on the target's HP. |
| **Belberith Line Fix** | Translates a battle line that was left in Japanese. |
| **Fusion Stat Fix** | Stops fused demons from getting broken stats when a parent was weakened. |

Where each bug comes from and how it was checked is in [Known problems of the 3DS version](docs/remake-issues.md) (spoilers for the 8th Day).

### Gameplay

| Option | Choices (default first) | What it does |
|---|---|---|
| **Difficulty** | `Default`, `Easy`, `Normal` | Uses your save's difficulty or overrides it. Easy gives 1.2x EXP and Macca and makes enemies 20% slower. |
| **Combat Damage** | `Default`, `Easier`, `Harder`, `Very Hard` | Easier: you deal 30% more and take 35% less. Harder: 15% less and 25% more. Very Hard: 30% less and 60% more. |
| **EXP Multiplier**, **Macca Multiplier** | `1x`, `1.5x`, `2x`, `3x` | Multiplies what battles give. |
| **Full EXP From Weak Demons** | `Off`, `On` | Gives full EXP however low the enemy's level is. |
| **Fuse Above Your Level** | `Off`, `On` | Lets you fuse demons with a higher level than the protagonist. |
| **Compendium Cost** | `Default`, `Half Price`, `Free` | Applies the next time you open the Compendium. |
| **7th Day Victory Cry** | `Off`, `On` | Shiva always appears with Victory Cry in the hard 7th Day Free Battle. |
| **New Game+ Reward Cost** | `Default`, `Free` | Makes every reward cost 0 points. Applies the next time you open that screen. |

### Audio, display and controls

| Option | Choices (default first) | What it does |
|---|---|---|
| **Lower Music During Dialogue** | `Default`, `Slightly`, `Off` | How far the music drops while someone speaks. |
| **Balance Voice Volume** | `Off`, `On` | Lowers voice clips that are too loud. |
| **Screen Layout** | `Single Screen`, `Side by Side` | One picture, or both 3DS screens. |
| **Side Panel** | `Right`, `Left` | Where stats and the small map go. |
| **Side Borders** | `Ambient`, `Black`, `Dark Red` | What fills the sides of 4:3 scenes. |
| **Dual-Screen Scenes** | `Combined`, `Split Panel` | Shows scenes drawn across both 3DS screens as one tall picture, or with the upper half beside the lower one. |
| **Scaling Filter** | `Smooth`, `Sharp` | Smooth edges or sharp pixels. |
| **Internal Resolution** | `3x`, `1x`, `2x`, `4x` | Applies after a restart. |
| **Fullscreen** | `Off`, `On` | |
| **Confirm Button** | `East (3DS)`, `South` | Which controller button confirms. |
| **Fast-Forward Speed** | `2x`, `1x` to `4x` | |

The **Debug** tab has the capture buttons, the size of screenshots and videos, and an overlay with the frame rate and other details.

To set options from a terminal, use `--option "fights=Harder,voices=On"`. `--help` lists every name and value.

---

## Controls

| 3DS | Keyboard | Controller |
|---|---|---|
| **A**, **B** | `Enter`, `Esc` | East, South (can be swapped in the options) |
| **X**, **Y** | `X`, `C` | North, West |
| **L**, **R** | `Q`, `E` | LB, RB |
| **Start**, **Select** | `Space`, `Backspace` | Start, Back |
| **D-pad** | Arrow keys | D-pad |
| **Circle Pad** | `W` `A` `S` `D` | Left stick |
| **Touch screen** | Left mouse button | |

| Action | Keyboard | Controller |
|---|---|---|
| **Options** | `F3` | Press the left stick |
| **Fast-forward**: hold, toggle | `Shift`, `T` | Right trigger, Select + right stick |
| **Fast-forward slower, faster** | `[`, `]` | |
| **Single screen or side by side** | `F1` | |
| **Side panel right or left** | `F2` | |
| **Show the whole upper 3DS screen** | `Tab` | Press the right stick |
| **Screenshot** | `I`, `F9` or `F12` | Select + LB |
| **Start or stop a video** | `O` or `F10` | Select + RB |
| **Debug overlay** | `F4` | Select + West |
| **Fullscreen** | `F11` | |

---

## Supported game

The North American cartridge of *Devil Survivor Overclocked*, revision 0, decrypted. Other regions and revisions do not work, because the fixes and the single screen depend on where things are in this version's code.

| | |
|---|---|
| **Product code** | `CTR-P-AMTE` |
| **Title ID** | `0004000000038800` |
| **SHA-256 of `code.bin`** | `7c926b42774f3469a0f06a55f337bda680a8f6df9582af6eabcf2f906eae98a2` |

Decryption tools can produce slightly different files from the same cartridge, so Yamanote checks the game's code instead of the whole file. To check yours without starting the game:

```sh
./yamanote --game /path/to/game.3ds --verify
```

It prints `code=ok` when the version is right.

---

## Project status

Yamanote is playable on Linux and Windows. It has been through 175 scripted play sessions, more than four hours of game time, without a repeatable crash, freeze or damaged save.

- **Story:** played in sections from the opening to the 1st Day at 10:00, including battles, saving and loading, the COMP and the Devil Auction.
- **Battles:** all 176 load without a crash. Beldr, Metatron, Shiba Park and both 8th Day rescues were also tested one by one, started directly. The freezes that players report after Beldr and Metatron on the 3DS did not appear in 21 attempts.
- **Menus and endings:** fusion, the Compendium, New Game+ rewards, the endings and the credits have been opened and checked on the single screen.
- **Still ahead:** a full playthrough from start to finish. Keep more than one save as you go.

**Reports are welcome**, above all from Windows PCs (the Windows build has been tested in Wine so far), with real controllers (none tried yet) and from later days of the story. Please open an [issue](https://github.com/devberry-m/Yamanote/issues).

[Test notes](docs/stress-2026-12-28.md) · [Known problems of the 3DS version](docs/remake-issues.md)

### Made with AI

The code, the app icon and this documentation were made with AI assistance (**Claude**, **Codex** and **Gemini**), directed and reviewed by **devberry-m**.

---

## Build from source

You need Git, Rust 1.95 or later, CMake, Ninja and a C compiler. On Ubuntu and Debian also:

```sh
sudo apt-get install -y cmake ninja-build clang \
  libgl-dev libegl-dev libx11-dev libxext-dev libxrandr-dev libxcursor-dev \
  libxi-dev libxfixes-dev libxss-dev libxtst-dev libxkbcommon-dev \
  libwayland-dev wayland-protocols libasound2-dev libpulse-dev libdbus-1-dev
```

Then:

```sh
git clone https://github.com/devberry-m/Yamanote.git
cd Yamanote
mkdir dump
cp /path/to/your-game.3ds dump/dso-usa.decrypted.3ds
./play.sh
```

The first start fetches Mido at the commit in `engine_pin.txt` and builds the program. After you change the code, run `scripts/build.sh`. To make a release zip, run `scripts/pack.sh linux` or `scripts/pack.sh windows`. The Windows one needs [llvm-mingw](https://github.com/mstorsjo/llvm-mingw) on your `PATH`.

Run the tests before you commit. The ones that need the cartridge are skipped without it:

```sh
export CMAKE="$PWD/engine/scripts/cmake-sdl"
cargo test --release --features bundled-sdl
python3 -B -m unittest discover -s tools
```

| Where | What |
|---|---|
| `src/pieces.rs`, `src/screens.rs` | Read what the game draws and recognize which screen it is on |
| `src/layout.rs`, `src/stage.rs` | Arrange the single screen and draw it |
| `src/settings.rs`, `src/menu.rs` | The options and their menu |
| `src/hooks.rs`, `src/fixes.rs`, `src/rules.rs`, `src/sound.rs` | Changes to the game: bug fixes, gameplay and sound |
| `tools/run.py`, `tools/live.sh` | Scripted play without a window, and with one |
| [`docs/game-internals.md`](docs/game-internals.md) | File formats, script commands and memory addresses |

---

## Credits and license

**The game.** Atlus and everyone who made *Devil Survivor* and *Devil Survivor Overclocked*. © 2009–2011 Index Corporation / ATLUS.

**The engine.** [Mido](https://github.com/K1ngst0m/Mido) by K1ngst0m and contributors (MIT), which includes Zakuro by fearkov (MIT) and code from UprisingNX (MIT). K1ngst0m's [Masakado](https://github.com/K1ngst0m/Masakado) and [Dagda](https://github.com/K1ngst0m/Dagda), ports of *Shin Megami Tensei IV* and *IV: Apocalypse*, were the model for playing on one screen.

**Libraries and fonts.** [SDL 3](https://libsdl.org/) (zlib) and [Barlow Condensed](assets/fonts/OFL.txt) (SIL Open Font License 1.1). Videos use [FFmpeg](https://ffmpeg.org/). Every release zip has the full notices in `licenses/`.

**License.** Copyright 2026 devberry-m. Yamanote's source is under the [PolyForm Noncommercial License 1.0.0](LICENSE). Mido and the libraries keep their own licenses. None of this covers the game: all rights to it, its characters, story, music and artwork belong to their owners. Yamanote is an unofficial, non-commercial fan project, not connected with Atlus, SEGA or Nintendo.
