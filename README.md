<p align="center">
  <img src="docs/images/banner.png" alt="Yamanote: a native 16:9 PC port of Shin Megami Tensei: Devil Survivor Overclocked (2011), showing a tactical battle grid, first-person skirmish, and the Tokyo lockdown map"><br>
  <i>"Good morning. Here is today's NEWS.<br>Power outages will continue in all parts of Tokyo within the Yamanote loop through the day. All train service is cancelled across all lines. All exits from within the Yamanote loop will be closed.<br>HaVE a nICE daY."</i>
</p>

**Yamanote** is a native PC port of *Shin Megami Tensei: Devil Survivor Overclocked* (Nintendo 3DS, North America) redesigned for a single 16:9 screen.
It recompiles the game's ARM code to native PC instructions at launch using [Mido](https://github.com/K1ngst0m).

> [!IMPORTANT]
> **You need your own decrypted North American copy of the game.** Neither this repository nor any release download contains proprietary assets, ROM data, or code generated from the cartridge.

<p align="center">
  <a href="https://recomplauncher.com"><picture><source media="(prefers-color-scheme: dark)" srcset="https://recomplauncher.com/assets/press/launcher/badge-light.svg"><img alt="Get it on RecompLauncher" src="https://recomplauncher.com/assets/press/launcher/badge-dark.svg" height="48"></picture></a>
</p>

<table>
  <tr>
    <td width="50%"><img src="docs/images/battle.png" alt="Early Tokyo railway overpass tactical battle in 16:9 with Yuzu and Pixie unit cards at the right"><br><b>Tactical Battles</b>: Full 16:9 battlefield with unit status cards beside the map.</td>
    <td width="50%"><img src="docs/images/story.png" alt="Voiced story scene on Shibuya streets with Atsuro portrait"><br><b>Story Scenes</b>: Full-bleed widescreen scenes with portrait and dialogue overlay.</td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/images/city.png" alt="Day 1 Tokyo Yamanote lockdown map at Ebisu showing Look at Yamanote line and radar minimap"><br><b>Tokyo Lockdown Map</b>: Locations, timed events, and radar minimap unified on one screen.</td>
    <td width="50%"><img src="docs/images/skirmish.png" alt="First-person demon skirmish against Kobold with stats card"><br><b>Demon Skirmishes</b>: Widescreen first-person combat at up to 4x internal resolution.</td>
  </tr>
</table>

## Play

    ./play.sh

The first launch builds the release binary (requires Rust, CMake, and a C compiler) and expects a decrypted North American
cartridge image at `dump/dso-usa.decrypted.3ds` (`CTR-P-AMTE`, title ID `0004000000038800`, `code.bin` SHA-256
`7c926b42774f3469a0f06a55f337bda680a8f6df9582af6eabcf2f906eae98a2`). Save data and settings live in `user/`; copy that folder to back them up.

With **[RecompLauncher](https://recomplauncher.com)**, pick your decrypted `.3ds` or `.cci` file — `recomplauncher.json` handles verification (`--prepare`), launch (`--play`), save backups, and settings automatically.

| 3DS | Keyboard | Controller (3DS positional layout) |
|---|---|---|
| A / B | Enter / Esc | East / South (swappable in Controls) |
| X / Y | X / C | North / West |
| L / R | Q / E | LB / RB |
| Start / Select | Space / Backspace | Start / Back |
| D-Pad | Arrow keys | D-Pad |
| Circle Pad | W A S D | Left Stick |
| Touch | Mouse left-click | |

| Shortcut | Action |
|---|---|
| `F3` or `L3` (Left Stick click) | Open/close Options (pauses gameplay) |
| `F4` or `Select + Y` (West) | Toggle on-screen Debug Overlay |
| `F9`, `F12`, `I`, or `Select + LB` | Save PNG screenshot to `user/captures/` |
| `F10`, `O`, or `Select + RB` | Start/stop 60 fps H.264 MP4 + audio recording (`ffmpeg`) in `user/captures/` |
| `Shift` or `RT` (Right Trigger, held) | Fast-forward while held |
| `T` or `Select + R3` | Toggle fast-forward on/off |
| `[` / `]` | Step fast-forward speed down/up (`1x`–`4x`) |
| `Tab` or `R3` (Right Stick click) | Toggle raw 3DS top-screen overlay |
| `F1` | Toggle Single Screen / Side by Side |
| `F2` | Move HUD side panel between Right and Left |
| `F11` | Toggle Fullscreen |

## Options

Press `F3` (or `L3` on a controller) at any time to open the in-game Options overlay with keyboard, controller, or mouse.
All settings are saved automatically to `user/settings.txt`. Press `X` (North) to reset the current tab or `C` (West) for
**Restore Defaults** across all tabs. Compendium prices and New Game+ reward discounts lock while those screens are open so
quoted prices stay consistent; re-enter the screen to apply changes.

From the command line, pass `--option "fights=Harder,voices=On"` or `--fixes all`; `--help` lists every option key and value.

**Fixes** (all `On` by default):

| Option | Description |
|---|---|
| 8th Day Rescue Fix | Restore Midori and Kaido to their 8th Day rescue battles. |
| Cursed Dance Text Fix | Fix Cursed Dance's description to say damage uses the target's HP. |
| Belberith Line Fix | Translate a battle line from Belberith left in Japanese. |
| Fusion Stat Fix | Stop fused demons from getting broken stats when a parent was weakened. |

**Gameplay** (all `Default`, `1x`, or `Off` by default):

| Option | Values |
|---|---|
| Difficulty | `Default`, `Easy`, `Normal` — use your save's difficulty, or override it (`Easy` gives 1.2x EXP and Macca and slows enemies by 20%). |
| Combat Damage | `Default`, `Easier` (+30% dealt, -35% taken), `Harder` (-15% dealt, +25% taken), `Very Hard` (-30% dealt, +60% taken). |
| EXP Multiplier / Macca Multiplier | `1x`, `1.5x`, `2x`, `3x`. |
| Full EXP From Weak Demons | `Off`, `On` — get full EXP no matter how low the enemy's level is. |
| Fuse Above Your Level | `Off`, `On` — fuse demons whose level is higher than the protagonist's. |
| Compendium Cost | `Default`, `Half Price`, `Free`. |
| 7th Day Victory Cry | `Off`, `On` — guarantee Shiva with Victory Cry in the hard 7th Day Free Battle. |
| New Game+ Reward Cost | `Default`, `Free` — make all Survivor Award bonuses cost 0 points. |

**Audio**: `Lower Music During Dialogue` (`Default`, `Slightly`, `Off`) and `Balance Voice Volume` (`Off`, `On`).
**Display**: `Screen Layout` (`Single Screen`, `Side by Side`), `Side Panel` (`Right`, `Left`), `Side Borders` (`Ambient`, `Black`, `Dark Red`), `Dual-Screen Scenes` (`Combined`, `Split Panel`), `Scaling Filter` (`Smooth`, `Sharp`), `Internal Resolution` (`1x`–`4x`, default `3x`, takes effect after a restart), and `Fullscreen` (`Off`, `On`).
**Controls**: `Confirm Button` (`East (3DS)`, `South`) and `Fast-Forward Speed` (`1x`, `1.25x`, `1.5x`, `1.75x`, `2x`, `3x`, `4x`, default `2x`).
**Debug**: `Debug Overlay` (`Off`, `On`), `Screenshot Size` (`Window Size`, `1080p`), `Video Size` (`Window Size`, `720p`, `1080p`), `Overlay in Captures` (`Off`, `On`, default `On`), plus direct `Save Screenshot` and `Video Recording` triggers.

Additional notes on remake bugs and verification: `docs/remake-issues.md`.

## Known Limits

- Supports the North American release, revision 0 (verified by SHA-256 at startup).
- Played through the cemetery fight from a battle checkpoint and reached Day 1 at 10:00, including the Devil Auction.
  Tests of later battles (Beldr, Shiba Park, Shinjuku, Shinagawa, Metatron) used direct starts or prepared checkpoints.
  Nobody has played a complete route yet. See [stress test results](docs/stress-2026-12-28.md).
- Endings, credits, fusion, and compendium were opened directly for verification.
- Not yet tested on physical controller hardware.

## For Developers

- `src/pieces.rs` extracts 2D quads from PICA200 bottom-screen draws, `src/screens.rs` classifies screens and VRAM backdrops, `src/layout.rs` arranges the single-screen 16:9 presentation, and `src/stage.rs` renders it via SDL3.
- `src/settings.rs` defines all options; `src/menu.rs`, `settings.txt`, and `--option` all read from that table (with backward-compatible aliases for legacy `settings.txt` values).
- `src/hooks.rs`, `src/fixes.rs`, `src/rules.rs`, and `src/sound.rs` implement binary patches, gameplay rules, and voice/music hooks.
- `tools/run.py` runs scripted headless replays (defaulting to unmodified 3DS rules unless `--fixes` / `--option` are passed), `tools/shots.py` renders scene sheets, and `tools/live.sh` tests the windowed build.
- `scripts/build.sh` checks `engine/` against `engine_pin.txt`. Run `cargo test --release --features bundled-sdl` and `python3 -B -m unittest discover -s tools` to run the full test suite.
- Older development checkpoints saved while already inside the Compendium lack the price-mode byte (`0x3eacf0`); resume from a checkpoint prior to opening the Compendium.
- `--battle 0812` overrides the next battle in a scripted run; `tools/smoke.py 0 1` runs all 176 battle starts (developer test map `9008` dereferences address zero even unmodified).
- File formats, script opcodes, and memory addresses: `docs/game-internals.md`.

## Credits and License

- **Original game:** *Shin Megami Tensei: Devil Survivor Overclocked* (C) 2009–2011 Index Corporation / ATLUS. All rights to the game, characters, story, music, and artwork belong to their respective owners.
- **Engine & libraries:** [Mido](https://github.com/K1ngst0m) (MIT), Zakuro / UprisingNX (MIT), SDL 3 (zlib), Barlow Condensed (SIL OFL 1.1).
- **License:** Yamanote's original code is licensed under the [PolyForm Noncommercial License 1.0.0](LICENSE). Third-party components retain their own licenses (see `LICENSE` and `engine/LICENSE`). Unofficial, non-commercial fan project; not affiliated with ATLUS, SEGA, or Nintendo.
