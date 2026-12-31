# How the game works inside

What we learned about the USA version, revision 0 (code SHA-256 `7c926b42…ae98a2`). All of it was found by reading memory and
code while the game ran. Addresses are memory addresses; the program starts at `0x100000`. Heap addresses are those seen in our
scripted runs and held in all of them, but nothing promises that they always do.

## Files

Nearly everything is in `Target.bin` (names in `.ndx`, 7 bytes a file in `.idx`). `.cmp` is Nintendo's LZ10. Texts are
full-width Shift-JIS with `<br>` for a new line, `<p>` for a new page and `<vd=…><vp=…>` for the voice clip.

There are 10,123 files. The six leaves without extensions in the name tree are empty directories.
`python3 tools/target.py GAME get NAME` unpacks `.cmp` files. Use `raw` for the stored bytes. The first byte of a raw
`.dat` length can also be `0x10`, as in battles 0705 and 7832.

| File in `Data/Event` | What it is |
|---|---|
| `s_NNNN.dat` | Who is in battle NNNN. The number at 4 is where the teams start: their count, then 0x94 bytes each with three members. The first member's first 16 bits are the character number that scripts use. |
| `b_NNNN.cmp` | The battle's script and its texts |
| `ds_event.cmp`, `ds_event2.cmp` | The story scripts |
| `ds_eventmXX.cmp`, `ds_event2mXX.cmp` | Their texts. First the count, then an offset for each. The numbers run on through all files in order. |

`tools/battle.py` lists exactly the declared teams. The last four bytes of each record follow three 0x30-byte members.
Eight offsets from 0x0c point to optional pools of random teams, with 0xffffffff for an unused slot. Each pool starts
with a 32-bit count and eight bytes of cumulative percentages, followed by the team records. In 8711 the six main
teams use a pool with a 90% chance of Yaksa and a 10% chance of Shiva.

## Scripts

The table at `0x3316d0` has one entry per command, 241 in all; the first byte of a command is its number. `--trace script`
logs each command that runs.

| Command | What it does |
|---|---|
| `3b` | Somebody speaks. The text's number is at 10. |
| `3c` | A question with answers |
| `4f`, `64`, `60`, `5a` | Place a team, turn it, move it, wait for it. Teams go by character number. |
| `54`, `51` | Load a team, remove one |
| `65` | Place an object, such as the phone in Shiba Park |
| `0b` | A random number |
| `86` | Go on if a flag is set, otherwise jump. Flag `0xfffe` is always set. |
| `88`, `8b` | Compare and jump |
| `04` | Hand over to a story event |
| `00` | Jump. Widths count from the start of the command. |

Numbers of the form `0x2000 + n` stand for entry n of a list; its offset is at `0x50` in the header. Places are `0x8000 + n`,
two entries of the list at `0x54`. The texts of a battle script start with the list at the offset in `0x68`, plus 4. The numbers in
commands are two lower than the entry in that list.

## Battles in memory

| Where | What |
|---|---|
| pointer at `0x357d20`, then `+0x508` | Number of the battle in the game's list (names at `0x3311b4`) |
| `0x85061d0 + 0x268 × team` | First member of a team; the next two are `0xa0` apart. Teams 0 to 3 are the player's, the line-up from the file starts at 4. |
| member `+4`, `+6`, `+0xa` | Character number, kind, level |
| `+0xd` to `+0x10` | Strength, magic, vitality, agility |
| `+0x12`, `+0x14`, `+0x16`, `+0x18` | HP, most HP, MP, most MP |
| `+0x28`, `+0x35`, `+0x36` | Command skills, automatic skill, experience |
| team `+0x1e2` to `+0x1e6` | Side (1 player, 3 ally, 8 and 16 enemies), x, y, move, speed |
| eight bytes before the team | `07000010` when it is on the map, `05000000` when it is not |

`0x23037c` copies the line-up from the file into the teams, `0x204630` loads the files of a battle.

## Tables in the program

| Where | What |
|---|---|
| `0x352ec8`, 0x3c each, 233 entries | Kinds of characters and demons |
| `0x35cfb0`, 0x48 each | Skills. Number 1 is Attack. |
| `0x3582f6` with `0x357d24`; `0x361a1c` with `0x360400` | Offsets and texts of the skills' names; of their descriptions |

| `0x352ec8 + 8`, `+10` | Experience and Macca a kind brings. An enemy has a correction of its own to each, at member `+0x38` and `+0x3a`. |
| `0x352d24`, 0x10 each, 13 entries | Rewards of New Game Plus: cost, then the reward needed before it (at `+0xc`) |
| `0x2f435c`, 0x20 each, 57 entries | The game's screens: functions to start, run and end each |

The cartridge leaves the end of the last data page free from `0x3eaca0` up to `0x3eb000`. Yamanote stores the
compendium price mode at `0x3eacf0` (1 Default, 2 Half Price, 3 Free) and the translated Belberith line at `0x3ead00`.
The mode stays fixed on screen 47 and the reward table stays fixed on screen 48 so a checkpoint preserves prices
through confirmation or refund. A zero mode on screen 47 identifies an older checkpoint with unknown prices.

## Jumping to a screen

`0x3b5efc` holds the number of the current screen, and two bytes later the next one, 0xff for none. Writing a number there jumps:
`tools/run.py NAME "w400" --after RUN --poke 5:3b5efe:30` opens the rewards of New Game Plus (0x30 = 48). Others: 0 title, 5 fusion,
7 teams, 9 COMP, 10 auction, 11 mail, 12 names, 16 credits, 17 settings, 19 profiles, 47 compendium. 20 to 46 and 50 to 56 are
day titles and pieces of the endings; 28 is a leftover test menu.

## Functions behind the options

| Where | What |
|---|---|
| `0x23f994` | Damage of one attack before resistances. Returns the kind (1 and 2 are damage), the amount goes where the sixth argument points. |
| `0x104580`, `0x105958` | Hand out experience and Macca after a fight, and from a script |
| `0x1d0a28`, `0x213b08` | Speed of a team. On Easy, enemies have 0.8 of it. |
| `0x357d20` → `+0x500` | Flags: `+0xf` bit 4 auction, `+0x10` bit 0 fusion, `+0x14` bit 0 Easy and bit 4 compendium; `+0x2f5` highest level that can be fused |
| `0x1f2d20` | Whether a reward was taken, by number |
| `0x273f80` | What a new demon inherits, into the state of the fusion screen (pointer at `0x3527d0`) |
| `0x1db528` | Price of a demon in the compendium |
| `0x202628` | Starts a sound: channel (4 speaks), 2, volume of 255, repeat. Description, data and decoder table of channel n: pointers at `0x3dbcb0`, `0x3dbd10`, `0x3dbd70` plus 4n. |
| `0x2c800c`, `0x1e5420` | Dip of the music during a line, from 0.55 to a quarter of that; sets the volume of the music |

A hook with a step after the game's function (`around!` in `src/hooks.rs`) does not get that step when the function was
interrupted by the end of its time. What it borrowed is then given back before the next frame (`rules::restore_all`).

## Things to know about the engine

- Reading the clock costs a fixed 150 ticks without cache misses. The opening waits until two readings lie further apart, so it
  hung for half a minute. `src/hooks.rs` answers that wait (`OPENING`).
- Its texture copy goes wrong when the lines read and written differ in length, which showed as noise in the portraits on
  the city map. Worked around in `src/hooks.rs` (`COPY`); worth reporting to Mido.
