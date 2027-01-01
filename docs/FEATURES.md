# Player guide

**Overview** · [Getting started](GETTING-STARTED.md) · [Single screen and display](DISPLAY.md) · [Options and bug fixes](OPTIONS.md) · [Technical notes](TECHNICAL.md)

Yamanote runs the North American release of *Shin Megami Tensei: Devil Survivor Overclocked*
(Nintendo 3DS, 2011) on Windows and Linux, with both 3DS screens combined into one 16:9 picture.

- **[Getting started](GETTING-STARTED.md)**: setup, RecompLauncher, saves, updating and help when
  something doesn't work
- **[Single screen and display](DISPLAY.md)**: how each part of the game looks on one screen, and
  the settings for it
- **[Options and bug fixes](OPTIONS.md)**: what every fix, gameplay and sound option changes
- **[Technical notes](TECHNICAL.md)**: how the port works, the command line and testing

The [readme](../README.md) has the list of [controls](../README.md#controls) and the
[supported game version](../README.md#supported-game).

## Known gaps

- **No full playthrough yet.** The story has been played in sections up to the 1st Day at 10:00.
  Later battles and screens were opened directly. Keep more than one save.
- **Windows and controllers.** The Windows build has been tested in Wine, and no physical
  controller has been tried yet.
- **Freezes known from the 3DS.** Players report freezes after the Beldr and Metatron battles and
  when analyzing some items on the map. None of them appeared in our tests, but those started the
  battles directly. If the game freezes, please open an
  [issue](https://github.com/devberry-m/Yamanote/issues) and keep the save.
- **Mono music.** All music on the cartridge is mono, so there is no stereo option.

## All settings

Yamanote saves your options in `user/settings.txt`, one `key = value` per line. You can change them
in the game with `F3`, or edit the file while the game is closed. The same keys work on the
[command line](TECHNICAL.md#command-line).

| Option | Key | Values (default in bold) |
|---|---|---|
| **Fixes** | | |
| 8th Day Rescue Fix | `rescue` | Off, **On** |
| Cursed Dance Text Fix | `cursed-dance` | Off, **On** |
| Belberith Line Fix | `belberith` | Off, **On** |
| Fusion Stat Fix | `fusion-stats` | Off, **On** |
| **Gameplay** | | |
| Difficulty | `difficulty` | **Default**, Easy, Normal |
| Combat Damage | `fights` | **Default**, Easier, Harder, Very Hard |
| EXP Multiplier | `experience` | **1x**, 1.5x, 2x, 3x |
| Macca Multiplier | `macca` | **1x**, 1.5x, 2x, 3x |
| Full EXP From Weak Demons | `weak-demons` | **Off**, On |
| Fuse Above Your Level | `fusion-limit` | **Off**, On |
| Compendium Cost | `compendium` | **Default**, Half Price, Free |
| 7th Day Victory Cry | `victory-cry` | **Off**, On |
| New Game+ Reward Cost | `new-game-plus` | **Default**, Free |
| **Audio** | | |
| Lower Music During Dialogue | `music-dip` | **Default**, Slightly, Off |
| Balance Voice Volume | `voices` | **Off**, On |
| **Display** | | |
| Screen Layout | `screens` | **Single Screen**, Side by Side |
| Side Panel | `column` | **Right**, Left |
| Side Borders | `beside` | **Ambient**, Black, Dark Red |
| Dual-Screen Scenes | `tall-scenes` | **Combined**, Split Panel |
| Scaling Filter | `pixels` | **Smooth**, Sharp |
| Internal Resolution | `sharpness` | 1x, 2x, **3x**, 4x |
| Fullscreen | `full-screen` | **Off**, On |
| **Controls** | | |
| Confirm Button | `confirm` | **East (3DS)**, South |
| Fast-Forward Speed | `fast-forward` | 1x, 1.25x, 1.5x, 1.75x, **2x**, 3x, 4x |
| **Debug** | | |
| Debug Overlay | `debug-overlay` | **Off**, On |
| Screenshot Size | `screenshot-size` | **Window Size**, 1080p |
| Video Size | `video-size` | **Window Size**, 720p, 1080p |
| Overlay in Captures | `capture-overlay` | Off, **On** |
