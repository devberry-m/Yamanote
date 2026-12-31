# Devil Survivor Overclocked (3DS, USA): known problems, and what is worse than on the DS

Web research, 28 December 2026. Section 0 says what we checked in the running game ourselves; the rest is what other people report.

**How to read this**

- "OC" is Overclocked (3DS), "DS" is the 2009 original.
- Numbers in brackets, like [3], point to the source list at the end. Sources marked **(extract)** refuse automated reading. I saw only what a search engine quoted from them, not the page itself.
- **How sure**: *High* = several independent sources. *Medium* = one good source, or several weak ones. *Low* = a single claim.
- Contains story spoilers for the 8th Day.

## 0. What we found in our own copy (USA, revision 0)

Checked in the port, 28 December 2026. "Loaded directly" means: a test switch started that battle from a save of the first
evening, with a strengthened party. So story flags of a real playthrough were missing.

| Report | Result | Fix |
|---|---|---|
| Midori and Kaido missing (battles 0812, 0816) | **Confirmed, cause found.** Both are in the data, but the line-up gives them another character number (6 and 4) than the script asks for (0x13 and 0x315), so the script places nobody. | `rescue`. With it both appear, fight and play their scenes, and both battles can be won (tested with weakened enemies; at Kaido's, two enemy teams were removed by hand). They can now also be lost: the mission fails if Midori or Kaido falls, as its rules say. |
| Cursed Dance text | **Confirmed.** Damage follows the target's HP and not the caster's. | `cursed-dance`, one word in the text |
| Other wrong skill texts (Zan, EXP, Battle Aura) | Not in this version. All 81 command and 74 passive texts, the automatic and the race skills were read. | none needed |
| Japanese text left in | **One line**, Belberith in battle 0815. Other Japanese texts in the files are test menus or never shown. Twelve lines in a block that looks like a voice test were not proven unreachable. | `belberith`, our own translation. Seen on screen by calling the line early, not at its natural place in the fight. |
| Freeze after Beldr | **Not reproduced**: 14 of 14 runs, killed on his own turn by a counterattack. Loaded directly, three teams (one report names four). | none |
| Freeze when analyzing | **Not reproduced**: phone in Shiba Park (8305) from all four sides, and as the first action after suspend, restart and Continue. Hero's team only. | none |
| Freeze after Metatron | **Not reproduced**: 7 of 7 runs in battle 0824, killed on his own turn by a counterattack. Loaded directly, so neither the "voice of Bel" event before it nor the story event after it took place. | none |
| Mono music | **Confirmed**: all 39 music files are mono, 22050 Hz. | not possible without music from elsewhere |
| Fusion underflow | **Confirmed, cause found.** What the parents give is added to the new demon's own stats as a signed number, and a sum below zero is kept as a byte. Forced with parents at 0: the new demon showed `???` for two stats and 999 HP. | `fusion-stats`: the sum stops at 1. Seen up to the finished demon. |
| Uneven voices | **True, but moderate.** All 19,860 clips were measured where somebody speaks: 90 % lie within 4.7 dB, the softest and loudest hundredth are 7.6 dB apart. | option `voices`: about 2.5 dB between the same ends, by lowering the loud ones, since the game already speaks at full volume |
| Music too low under voices | **Confirmed**: it falls to a quarter of its volume during every line. | option `music-dip` |
| Victory Cry on Day 7 | **Confirmed**: in the hard Free Battle 8711 Shiva has Life Aid in its place, and leads the team only one time in ten. | option `victory-cry` |
| Easy only gives more EXP and Macca | **Not quite.** It gives 1.2 times both, and enemy teams also have a fifth less speed. | options `difficulty`, `fights` |
| Label routine that reads too far | No sign of it in the English game, not proven absent. | none |
| Enemies with skills they lack | Not checked. | none |

A freeze that we cannot reproduce may still exist on the console and in the port. If one appears, the run's log and save are
what we need.

## 1. Crashes and freezes

| What is wrong | On the DS | How to see it | How sure |
|---|---|---|---|
| **Freeze after the Beldr fight.** The game hangs in the scene right after he dies, around the text about gaining his power. | Not reported in this form. A different freeze exists in a DS battle where Beldr appears. [7] | Day 3, Beldr. Kill him during **his** turn, with a counterattack. Killing him on your own turn avoids it. A USA-board poster adds "do not send all four teams" as a second condition. Some players blamed Wi-Fi or holding L+R; another player tested both and ruled them out. | **High** that it exists: Japanese wiki, with the workaround confirmed again by a player in 2016 [1][2], and separate GameFAQs threads [5][6]. The exact trigger is *Medium*. |
| **Freeze when analyzing a data disc or phone lying on the map.** Some players had the console restart. One lost a 24-hour save after a hard reset. | Not found. | Hard Free Battles: Day 2 (one specific disc), Day 3 in Shiba Park (phone in the lower left corner). Coming from another side, or with another demon in the team, often avoids it. One player links it to a demon with two or more skills not learned yet. | **High** that it exists [8][9][10][11]. The cause is only a theory. |
| **Freeze after suspend, resume, Analyze.** | Suspending before Analyze to retry was a common, working trick. [12] | Suspend in battle, reload, choose Analyze as the very first action. Doing anything else first avoids it. | *Medium*: one detailed report [12]. May be the same bug as above. |
| **Freeze after the Metatron fight.** | The scene does not exist. | Naoya route, Day 8. Trigger the "voice of Bel" event at Kudanshita at 17:30, then fight at 18:00: one player got a freeze every time. If the event was seen earlier, it froze when Metatron died during his own turn. Entering any Free Battle first avoids it. | *Medium*: careful tests by one player, Japanese version [1][2]. |
| **Text label routine reads past the end of a text and damages memory.** This gave random "Arm11 data abort" crashes in battle. | Unknown. | Random. No fixed steps. | *Medium*: the Spanish translator says it is a defect of the original game and fixed it with a 24-byte code change [3][4]. The only crash report came from the *translated* game. The unpatched game may hit it rarely or never. |

The Analyze and Beldr reports on the GameFAQs board were mostly posted before the European release (judging by thread numbers), so they are most likely about the USA version. That is my inference.

The well-known freezes when **summoning in battle** and in **Auction House "accidents"** belong to the European release. Several players say the USA version never had them [13][14].

## 2. Broken or unfinished content

| What is wrong | On the DS | How to see it | How sure |
|---|---|---|---|
| **Midori and Kaido are missing from their own rescue battles.** The mission says to keep Midori alive, or to bring Kaido a charger, but they are not on the map. They still join afterwards. | No 8th Day. | Yuzu route, Day 8: Shinjuku 11:00 (Midori), Shinagawa 12:00 (Kaido). | **High** for the English version: two walkthroughs [15], a board thread where a player says it also happens on a real 3DS [16], and a finished let's play [17]. |
| ↳ The Japanese version seems complete. | | The Japanese wiki lists Midori as unit 12 at the far end of the map, dying after 2 or 3 hits. Kaido is units 10 and 11. The charger takes 3 turns, then his demons appear. [18] | *Medium*: one detailed page. So this looks like a fault of the localized version (my inference). |
| **Japanese text left in.** Some of Belberith's last lines during the battle. His defeat quote is translated. | No 8th Day. | Yuzu route, Day 8, Belberith fight. | **High** [17][19][20] |
| Japanese text left in: last line of a Haru talk on Day 4, and a line when Gin flees on Naoya's route. | The wiki says "US version" without naming DS or 3DS. | Day 4 Haru talk; Naoya route. | *Low* for OC: one wiki [19]. |
| **Cursed Dance has the wrong description.** It says damage is the *caster's* HP / 4. It really is the *target's current* HP / 4. | The skill is new in OC. | Read the text, then use it on a hurt and an unhurt enemy. It can be cracked in the Hard Free Battle at Akasaka (around Day 5 in the let's play). | **High** [19][21][22] |
| Zan-type skills say "Effect: STONE" but only kill targets that are already stone. The EXP skill says "75% exp" but means a bonus. | Same wording. The wrong "Battle Aura" text (> 50 instead of < 50) was fixed in OC. | Skill descriptions. | *Medium* that OC still has them: the wiki lists them for the DS and says only Battle Aura was fixed [19]. |
| **Enemies use automatic skills they do not have**, mainly Double Up, when attacking a team that has them. | Listed without naming a version. | Give a leader Double Up and let enemies without it attack. Watch for a repeated action. | *Medium* to *Low*: one wiki [19] and one OC review that may repeat it [23]. |
| Stat underflow in fusion: a demon with lowered (red) stats can come out with wrapped, very high stats. | Unknown. | Fuse with a demon whose VI or AG is below normal. | **High** that it exists [1][17]. The rumour that it causes freezes is *Low* [1]. |
| Spoken line differs from the text, for example "to benefit mankind" on screen, "for the good of all mankind" spoken. | No voices. | Day 6 talks. | *Medium*: one let's play with examples [22] |
| Small typos, for example "No wonder **your** Naoya's broth-" | Unknown. | Evening before the last day. | *Low*: one transcript [22] |

Single claims, too thin to act on: demons losing skills and stats after dying and being swapped out, digital version only [24]; the Honda battle on Amane's Day 8 showing up two hours late [2]; choosing "nothing in particular" with B when talking to Mari in Kanda on Day 5, before searching for her bag, plays an old Kaido talk (one player could repeat it every time) [2].

## 3. Sound

| What is wrong | On the DS | How to see it | How sure |
|---|---|---|---|
| **Music plays in mono.** The game copies one channel to both speakers. | Not confirmed either way. | Any music, on headphones. | **High**: one modder tried and failed to change it [25][26], and another released a code patch for stereo in July 2026 [27]. |
| **Low music sample rate.** | DS music was 16364 Hz [26]. | File names in `romfs/bgm` end in `_16k` and `_22k` [27]. | *Medium*. That these names give the rate is my inference. |
| **Voices are recorded at uneven levels.** If you set the volume for quiet characters, loud ones are too loud. Keisuke and Midori are named. | No voices. | Compare characters in any talk scene. | **High**: three independent sources [22][28][29]. |
| **Music is turned down under voices**, too far for many. | No voices. | Any voiced scene. | *Medium*: several players [30]. Some like it. |
| Voice *quality* (compression). | No voices. | | *Low*: one Japanese review says "a bit poor" [28]. A search summary mentioned "poor audio compression" without a source I could open. Reviews mostly complain about acting (Midori above all), not sound quality [31]. |

**Voices can be turned off**, under Options/Config [2b][22][30]. So "forced dub" is not an issue. The USA version has English voices only.

## 4. Changes from the DS that players dislike

| What | On the DS | In OC | How sure |
|---|---|---|---|
| **New Game Plus must be bought with points.** | Every ending carried over demons, cracked skills, macca and auction rank, and removed the EXP penalty and fusion level limit [19]. | Only the compendium, fusion unlocks and the hero's movement/speed are free. The rest costs award points: skills 10, auction list 40, EXP limit 60, fusion limit 70, macca 110, Lucifer fight 100, compendium at half price 360 in total, all demons 550 in total. That is 1300 for everything (my sum). The first ending gives 70. [32] | **High**. RPGamer calls it a change for the worse [33]. Others like the replay value [19]. |
| Only 3 of 5 routes got an 8th Day. | None. | Yuzu, Amane, Naoya/Kaido. Not Atsuro or Gin. | **High** [17][19][28] |
| Yuzu's 8th Day ignores how her Day 7 ends. | | Called "tacked on". | *Medium*, opinion [17] |
| Easy mode only gives more EXP and macca. Fights are not easier. | Normal only. | Cannot be changed later. New Game Plus is always Normal. | *Medium* [2b][2c] |
| No Hard mode. | None. | None. | **High** [17]. A fan mod exists. |
| Victory Cry can no longer be cracked on Day 7. | From Shiva in a Day 7 Free Battle. | Only on Day 8, so not on the Gin and Atsuro routes (my inference). | *Medium* [34] |
| Slowdown in places where the DS had none. | | No places named. | *Low*: one wiki [19] |
| Graphics barely improved; battle sprites still look like DS or GBA art. | | Portraits and backgrounds have more detail [54]. | **High** [13b][31]. I found **no** source saying sprites are stretched or blurred compared with the DS. |
| Text and map on the lower screen, upper screen often empty; units too small. | Same layout. | | **High** [29][35]. The port already solves this. |

Things OC did **better**, so nothing to restore: Demon Compendium, three save slots instead of one, more demons and skills, slightly lower stat requirements for skills [2].

## 5. What a fix could be

This whole section is my judgement, not something read on a page.

**Looks doable, and clearly a fix (safe to switch on together)**

| Fix | How | Difficulty |
|---|---|---|
| Cursed Dance text, other wrong descriptions, typos | Change strings in memory or data | Easy |
| Untranslated lines | Find the lines in the event script, write a translation. Needs a translation from us or the user. | Easy |
| Label overflow | Bounds check in the routine. The address can be found by comparing `code.ips` of the Spanish patch v1.0 and v1.1. I did not download them, because the zip also holds a file derived from the game. | Easy once found |
| Beldr freeze | Reproduce by killing him with a counter; the recompiled game can then show where it hangs. | Medium |
| Metatron freeze | Probably the same cause as Beldr. | Medium |
| Analyze freezes | Reproduce on Day 2 Hard. Test suspend, resume, Analyze too. | Medium |
| Midori and Kaido missing | First compare the map and script data of the two battles with the Japanese version, if the user owns it. If the units are present but never placed, it may be a small fix. If the data was cut, they must be rebuilt. | Medium to hard |
| Stereo output | Code change is proven possible [27]. Needs stereo music files, which the USA game may not contain. | Medium |
| Enemy AI using your skills | Only after we see it happen. | Unknown |

**Matters of taste**

Decided on 28 December 2026: all of them become options, each with its own switch, and start as sold. Built: free New Game Plus,
music under voices, even voices, Victory Cry on Day 7, damage in fights, difficulty, experience and Macca, fusion level limit,
compendium prices. Not built: better music files (they could not be shipped), an 8th Day for the other routes, stereo.

## 6. Versions, patches and tools

**Versions**

- **USA** (23 August 2011): the Spanish project works from "Rev 1", product code CTR-P-AMTE, title ID `0004000000038800`, MD5 of the decrypted `.3ds` `e3dc207dfbbeb8476baec8a4e85225d5`. It says there is no update and no DLC [3]. I could not find what differs between Rev 0 and Rev 1, or proof that Rev 0 was sold.
- **Japan** (1 September 2011): has the Beldr and Metatron freezes. Its Day 8 rescue battles seem complete.
- **Europe** (29 March 2013, Ghostlight): came out with *new* bugs: the summon freeze, the auction hang, first and last name swapped. Update 1.1 (May 2013) lists three fixes: summon freeze, auction hang, text display errors [36].
- **Did Europe fix USA bugs? No sign of it.** One player says Analyze still crashes the patched European game [37]. A GBAtemp poster says 1.1 fixes nothing beyond the European bugs [38]. I found nothing about Midori and Kaido in the European version.

**Patches and mods**

| Name | What it does | Notes |
|---|---|---|
| Spanish translation v1.1 (Dec 2026) [3] | Full translation, plus the label overflow fix | xdelta and `code.ips`. No license. |
| HQ Audio, Stereo Edition (July 2026) [27] | Stereo code patch and stereo music, USA only | "Not thoroughly tested"; one user reports crashes when leaving Free Battles. CC BY-NC-ND, and it contains a full `code.bin`: do not bundle. |
| High-Quality BGM Mod (June 2021) [39] | Better music, optional DS opening song "Reset" | Replaces files only. |
| Hard Mode (Oct 2026) [40] | Enemy levels x1.25, some bosses edited | Changes `Target.bin` and `code.ips`. |
| Undub (GBAtemp) [41] | Japanese voices in the USA game | Link removed. Videos stay English, and at least one Mari line. |
| HD texture pack and add-on (Citra) [42][43] | Upscaled art, partly done | Add-on covers some dialogue only if the hero is called "Akira Masaru". |
| Cheats: Sharkive [44], Cheat Engine table [45] | Macca, stats, skills, move, speed | The table is useful as a map of the party data in memory. |

I found no patch for the freezes, the missing allies, the untranslated lines or Cursed Dance.

**File formats and tools**

| Format | What it is | Tool |
|---|---|---|
| `Target.bin` / `.idx` / `.ndx` | Main archive, its index, its file list. Same in Record Breaker. [46] | NDS_Atlus_Packer, modified ("CUE"): 7-byte index entries instead of the DS's 6 [38b] |
| `.cmp` | Nintendo LZ compression (type 0x10) [47] | DSDecmp, BatchLZ77 [38b] |
| DMPBM | Textures and font pages, both games [47] | Scarlet reads some, cannot write; unmaintained |
| DBAM | 2D sprite animation | caimantilla/DBAM, C#, 0BSD license, reads only [48] |
| Event scripts | Story text and logic | DSSE, C#, no license [49] |
| `romfs/bgm/*.dspadpcm.bcwav` | Music [27] | Standard 3DS audio tools |
| `.moflex` | Videos | No editing tool found |

**Emulator notes.** The game is rated "Perfect" in Azahar [50]. Two hints for our renderer: Azahar 2125.1.1 crashed in both Devil Survivor games because of a texture handling mistake [51], and turning off right-eye rendering made the lower screen black [52].

A recompilation kit for the **DS original** exists (NJH-1001/SMTDSDSRecomp, MIT). It could be handy for side-by-side comparison. I did not test it.

## 7. canopus-protocol (Record Breaker port)

Read directly from the repository [53].

- **What it is:** a static recompilation of the USA version of Devil Survivor 2 Record Breaker for Windows and Linux.
- **What it builds on:** its own recompiler (written in Odin, before that in Go) and its own C++ runtime, with raylib for window, sound and input. I found no mention of Dagda, Masakado or Citra.
- **State:** started October 2026, last commit 27 November 2026, 20 commits, no releases on GitHub. It boots, plays the opening and prologue, loads saves, runs 1.0, 1.1 and the DLC. It does not claim a full playthrough. Known gaps: 3D is drawn on the CPU, no fragment lighting, garbled lower-screen text on the load and difficulty screens.
- **Two screens:** simply stacked, upper (400x240) above lower (320x240), with a backdrop around them. No one-screen layout and no higher resolution. The mouse or right stick works as touch. So nothing to reuse for our screen work.
- **License:** "Prism Information License". Use and changes are allowed, but anything derived must publish its full source, include this license and credit the author. Copying code would put those terms on our port. Reading it to learn is the safer route.

**Useful for Overclocked**

- `recomp/functions.csv` lists about 9,000 functions of Record Breaker. Around 1,200 have real names, many of them standard system calls. Helpful engine names: `Archive_Init`, `Archive_LoadFile`, `Archive_Lookup` (with the path hash), `EventVM_Run`, `Script_FindEvent`, `Script_GetMessage`, `Config_Get`/`Config_Set`, `Sound_PlayBgm`, `Sound_PlayVoice`, `Render_DrawImage`, `Render_UploadTexture`, `Text_Draw`.
- Every task has separate "draw upper" and "draw lower" functions, and there are two separate batches for the screens. If OC works the same way, that is a good place to hook a one-screen layout.
- The script system uses hand-written stack switching (coroutines) that plain recompiled C cannot express. The movie decoder is hand-written ARM too. `runtime/patches.cpp` shows one solution. Expect the same problem in OC.

**Same engine?** Confirmed: the same archive files, the same texture format, the same Azahar crash. That the code is closely related is my inference. Addresses will differ, so functions must be matched by their content.

## 8. Looked for, not found

- A list of broken race abilities or automatic skills in OC. Beyond Cursed Dance and the enemy AI claim, I found nothing solid. **The memory of "race-ability bugs" is not confirmed.**
- Players calling the voices muffled or badly compressed in any number. The real complaints are mono music, uneven levels and the acting.
- Save corruption without a freeze and hard reset before it.
- Complaints about load times, fonts or text speed compared with the DS.
- Skill crack or fusion features removed since the DS. "Joint cracking" belongs to Devil Survivor 2.
- Other patches on romhacking.net.
- Any Atlus statement or patch for the USA version.

**Could not read:** TCRF (it sent a decoy page aimed at bots instead of the article), GameFAQs, Fandom and Tropedia, megatenwiki.com, TV Tropes, Giant Bomb, Siliconera, GBAtemp, NeoGAF, Neoseeker, RPGamer (all refuse), Reddit (blocked for my tool), Ghostlight and the Citra forum (no answer). For the refusing sites I used search extracts where they existed. TCRF is worth opening by hand.

## Sources

Read directly unless marked (extract).

1. Japanese OC wiki, bug page: http://wikinavi.net/dsoc/index.php?%E3%83%90%E3%82%B0%E5%A0%B1%E5%91%8A
2. Same wiki, message board (page "Comments/掲示板1"). 2b: tips page (小ネタ・裏技). 2c: FAQ page (よくある質問). All linked from http://wikinavi.net/dsoc/
3. Spanish translation: https://github.com/johanderohan/shin-megami-tensei-devil-survivor-overclocked-traduccion-es
4. Its crash report: https://github.com/johanderohan/shin-megami-tensei-devil-survivor-overclocked-traduccion-es/issues/1
5. (extract) "Cause of freezing/crash after Beldr fight": https://gamefaqs.gamespot.com/boards/997806-shin-megami-tensei-devil-survivor-overclocked/69428759
6. (extract) "Game keeps freezing...": https://gamefaqs.gamespot.com/boards/997806-shin-megami-tensei-devil-survivor-overclocked/60302706
7. (extract) DS freeze thread: https://gamefaqs.gamespot.com/boards/954869-shin-megami-tensei-devil-survivor/53081826
8. (extract) "First glitch": https://gamefaqs.gamespot.com/boards/997806-shin-megami-tensei-devil-survivor-overclocked/60115931
9. (extract) "Big Glitch Need Help": https://gamefaqs.gamespot.com/boards/997806-shin-megami-tensei-devil-survivor-overclocked/60143228
10. (extract) "I found a bug !": https://gamefaqs.gamespot.com/boards/997806-shin-megami-tensei-devil-survivor-overclocked/63102501
11. (extract) USA freeze and lost save, on GBAtemp. The search did not show clearly which thread; probably https://gbatemp.net/threads/release-devil-survivor-overclocked-undub.373855/page-2
12. (extract) Suspend, restart, Analyze: https://www.giantbomb.com/shin-megami-tensei-devil-survivor-overclocked/3030-31810/forums/game-crash-bug-suspend-restart-analyze-freeze-514426/
13. Nintendo Life forum: https://www.nintendolife.com/forums/3ds/shin_megami_tensei_devil_survivor_overclocked . 13b: Nintendo World Report review: https://www.nintendoworldreport.com/review/27945/shin-megami-tensei-devil-survivor-overclocked-nintendo-3ds
14. Nintendo Life, patch news and comments: https://www.nintendolife.com/news/2013/05/devil_survivor_overclocked_patch_is_now_live_in_the_european_eshop
15. (extract) Walkthroughs: https://gamefaqs.gamespot.com/3ds/997806-shin-megami-tensei-devil-survivor-overclocked/faqs/62940 and https://www.neoseeker.com/shin-megami-tensei-devil-survivor-3ds/faqs/243768-shin-megami-tensei-ds-oc.html
16. (extract) "Yuzu's 8th day glitch?": https://gamefaqs.gamespot.com/boards/997806-shin-megami-tensei-devil-survivor-overclocked/75288098
17. Let's play by CullenDaGaDee: https://lpbeach.co.uk/viewtopic.php?t=1587 (Day 8 remarks: add `&start=80`)
18. Japanese OC wiki, Yuzu Day 8 (page "ユズルート(追加シナリオ)"), linked from http://wikinavi.net/dsoc/
19. All The Tropes: https://allthetropes.org/wiki/Devil_Survivor
20. (extract) Belberith: https://megamitensei.fandom.com/wiki/Belberith
21. (extract) "Cursed Dance does not do what the description says": https://gamefaqs.gamespot.com/boards/997806-shin-megami-tensei-devil-survivor-overclocked/60158110
22. Let's play by mads_in_zero: https://forums.somethingawful.com/showthread.php?threadid=4073287 (Cursed Dance page 5; voice lines and typo page 7)
23. (extract) https://www.rogueotakugamer.com/single-post/2019/07/29/devil-survivor-overclocked
24. (extract) https://gamefaqs.gamespot.com/3ds/997806-shin-megami-tensei-devil-survivor-overclocked/answers/511118-stat-skill-loss
25. ZenHAX, stereo request: http://zenhax.com/viewtopic.php@t=14996.html
26. (extract) DS high-quality BGM patch: https://gbatemp.net/threads/release-shin-megami-tensei-devil-survivor-high-quality-bgm-patch.584499/
27. HQ Audio, Stereo Edition: https://gamebanana.com/sounds/91411
28. Japanese user reviews: http://ndsmk2.net/3ds/title.php?title=97
29. Japanese review: https://varis.jp/gamereview-devilsurvivor_overclock/
30. (extract) https://gamefaqs.gamespot.com/boards/997806-shin-megami-tensei-devil-survivor-overclocked/60113351 and https://gamefaqs.gamespot.com/boards/997806-shin-megami-tensei-devil-survivor-overclocked/65804112
31. RPGFan review: https://www.rpgfan.com/review/shin-megami-tensei-devil-survivor-overclocked/
32. Japanese OC wiki, carry-over page (クリア後の引継ぎ), linked from http://wikinavi.net/dsoc/
33. (extract) RPGamer review: https://rpgamer.com/review/shin-megami-tensei-devil-survivor-overclocked-review/
34. Japanese OC wiki, automatic skills of humans (仲間/自動効果スキル), linked from http://wikinavi.net/dsoc/
35. (extract) "does one very annoying thing": https://gamefaqs.gamespot.com/boards/997614-nintendo-3ds/65942173 ; also read: https://consoledictionary.com/page.php?t=games&pid=35816
36. European patch: https://www.nintendo-insider.com/devil-survivor-overclocked-patch-now-available/ ; first news: https://www.nintendoworldreport.com/news/33732/european-release-of-devil-survivor-overclocked-affected-by-game-breaking-bugs
37. (extract) https://gamefaqs.gamespot.com/boards/997806-shin-megami-tensei-devil-survivor-overclocked/66764806
38. (extract) Undub thread, page 2: https://gbatemp.net/threads/release-devil-survivor-overclocked-undub.373855/page-2 . 38b (extract): https://gbatemp.net/threads/devil-survivor-overclocked-modding.401221/ and https://gbatemp.net/threads/help-target-bin-unpack-repack-dsoc.586938/
39. https://www.gamepressure.com/download/shin-megami-tensei-devil-survivor-overclocked-high-quality-bgm-m/zd13171
40. https://gamebanana.com/mods/725435
41. (extract) https://gbatemp.net/threads/release-devil-survivor-overclocked-undub.373855/
42. (extract) https://community.citra-emu.org/t/smt-devil-survivor-overclocked-hd-texture-pack/449665
43. https://gamebanana.com/mods/500409
44. https://github.com/FlagBrew/Sharkive (file `3ds/0004000000038800.txt`)
45. https://github.com/EgalLau37/Devil-Survivor-hacking
46. https://github.com/IcySon55/Kuriimu/issues/587
47. https://github.com/FanTranslatorsInternational/Kuriimu2/issues/182
48. https://github.com/caimantilla/DBAM
49. https://github.com/Artuvazro/DSSE
50. https://github.com/azahar-emu/compatibility-list/issues/84
51. https://github.com/azahar-emu/azahar/issues/2114 and the proposed fix https://github.com/adri22235/Azahar/pull/6
52. https://github.com/azahar-emu/compatibility-list/issues/24
53. https://github.com/riomoo/canopus-protocol
54. https://tinycartridge.com/post/2613867868/smt-devil-survivor-overclock-3ds-vs-ds-comparison
