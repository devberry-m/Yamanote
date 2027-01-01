# Options and bug fixes

[Overview](FEATURES.md) · [Getting started](GETTING-STARTED.md) · [Single screen and display](DISPLAY.md) · **Options and bug fixes** · [Technical notes](TECHNICAL.md)

Press **`F3`**, or press the left stick, to open the options. Every option can be changed on its own,
in the middle of a game. They don't change your saves, so you can switch them back at any time.
What you have already earned with them stays.

`Q` and `E` switch tabs, `X` resets the open tab and `C` resets everything. On a controller these are
LB, RB, North and West.

The display options are on [their own page](DISPLAY.md).

## Fixes

These correct mistakes of the 3DS version. All four are on by default.

### Fusion Stat Fix

When a demon's stats were lowered and you use it for a fusion, the game can calculate a stat below
zero. It stores that as a very high number instead, which can give the new demon broken stats and
999 HP. With the fix, such a stat becomes 1.

### Cursed Dance Text Fix

The description says the damage depends on the caster's HP. It depends on the target's current HP.
The fix corrects the text. The skill itself works as before.

### 8th Day Rescue Fix

<details>
<summary>Spoilers for the 8th Day</summary>

On Yuzu's route, you have to rescue Midori in Shinjuku and Kaido in Shinagawa. In the English version
neither of them appears on the map, although both missions are about them. They are on the cartridge,
but the battle looks for them under the wrong number.

With the fix, both appear, fight and play their scenes. This also makes the battles harder: as the
mission text says, you lose if Midori or Kaido falls.

</details>

### Belberith Line Fix

<details>
<summary>Spoilers for the 8th Day</summary>

One of Belberith's lines during the battle on Yuzu's route was left in Japanese. The fix shows it in
English, in our own translation.

</details>

More about these and other reported problems: [Known problems of the 3DS version](remake-issues.md)
(with spoilers).

## Gameplay

All of these start at the game's own values.

### Difficulty

**Default** uses the difficulty of your save. **Easy** and **Normal** override it for as long as they
are set. On the 3DS you can't change it after starting, and New Game+ is always Normal.

Easy gives 1.2x EXP and Macca and makes enemy teams 20% slower. It doesn't change damage. Use
**Combat Damage** for that.

### Combat Damage

| | Your side deals | Your side takes |
|---|---|---|
| **Default** | 100% | 100% |
| **Easier** | 130% | 65% |
| **Harder** | 85% | 125% |
| **Very Hard** | 70% | 160% |

Allied teams count as your side.

### EXP Multiplier and Macca Multiplier

**1x**, **1.5x**, **2x** or **3x** of what defeated enemies give.

### Full EXP From Weak Demons

Normally you get less EXP from enemies below your level. With this on, you always get all of it. New
Game+ sells the same as a reward.

### Fuse Above Your Level

Normally you can't fuse a demon with a higher level than the protagonist. This lifts the limit, as
another New Game+ reward does.

### Compendium Cost

**Default**, **Half Price** or **Free** for summoning demons from the Compendium.

### 7th Day Victory Cry

On the DS you could crack Victory Cry from Shiva in a Free Battle on the 7th Day. In *Overclocked*
Shiva leads that team only one time in ten, and with Life Aid instead. With this on, Shiva always
appears in the hard Free Battle of the 7th Day and has Victory Cry.

### New Game+ Reward Cost

**Free** makes every reward at the start of a New Game+ cost 0 points.

> [!NOTE]
> The prices of the Compendium and the New Game+ rewards stay fixed while their screen is open. Leave
> the screen and open it again to apply a change.

## Audio

### Lower Music During Dialogue

Whenever a character speaks, the game lowers the music to a quarter of its volume. **Slightly** lowers
it to 60%, and **Off** keeps it at full volume.

### Balance Voice Volume

Some characters were recorded louder than others. This lowers the loud clips so that they match the
rest. The game already plays voices at full volume, so quiet ones can't be raised.

## Controls

- **Confirm Button:** **East (3DS)** confirms with the right button, **South** with the bottom one. This
  only affects controllers.
- **Fast-Forward Speed:** 1x, 1.25x, 1.5x, 1.75x, 2x, 3x or 4x. Hold `Shift` or the right trigger, or
  press `T` to keep it on.

## Debug

- **Debug Overlay** (`F4`) shows the frame rate, the current screen and details of the sound. It helps
  in bug reports.
- **Screenshot Size** and **Video Size** use the size of the window or a fixed one.
- **Overlay in Captures** decides whether the overlay appears in screenshots and videos.
- **Save Screenshot** and **Video Recording** do the same as their [keys](GETTING-STARTED.md#screenshots-and-video).
