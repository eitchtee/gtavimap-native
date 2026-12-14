<p align="center"><a href="assets/app.png"><img src="assets/app.png" alt="GTAVIMap icon" width="128" height="128"></a></p>

# GTAVIMap Native

A small native Windows companion map (a single ~1 MB `.exe`, written in Rust with Win32/GDI) for tracking GTA VI collectibles alongside LarpCity and VODKA. It renders on the CPU (0 MB dedicated GPU VRAM, usually 20 to 45 MB of RAM; a maximized 4K view holds more tile cache) so you can `Alt+Tab` to it on 8 GB GPUs without triggering VRAM spillover.
https://fluxer.com/channels/1578808364215840768/1580864011774197761
![GTAVIMap Native live tracking preview](assets/preview.png?v=2)

![Waypoint pin matching between GTAVIMap (left) and the in-game map (right)](assets/waypoint-sync.jpg?v=1)

## Features

- Pure CPU Win32/GDI rendering (no Chromium, WebView2, OpenGL, DX12, or Vulkan).
- Fetches high-zoom Day and Night map tiles and the [Open GTA 6 Map](https://github.com/fbritoferreira/gta6) dataset (`categories.json` + `locations.json`, cached locally in `cache/`). It snaps collectible pins 1-to-1 to exact RPF native coordinates where available, moves RNG yellow-box card pins into Yellow loot boxes, and merges duplicate same-card pins within 30 m.
- Shows wrapped descriptions, CPU-decoded `.webp` hover screenshots (4 parallel workers, 360 px downscale, cursor-proximity prefetch, 4 MB byte-budget LRU + local disk cache), `$` cash/drug markers, RNG container warnings, and chapter/tool lock notes.
- Attaches read-only to `larp.exe` or `vodka.exe` (`ReadProcessMemory`, leaving game executables and your shader cache untouched) using `logs/play.log` or a direct PE memory scan when no `play.log` is present. Decodes live player position and heading (verified on build `1.0.2.1`), auto-enables `Follow (G)` once per session (polling position at 60 Hz, so Follow pans smoothly), shows distance to hovered pins, and polls `CCollectableManager` every 1.5 s to auto-mark collected items live. Falls back to reading your latest `ASAV` save when the game is closed.
- Click markers to toggle found state (saved atomically to `progress.json` next to `GTAVIMap.exe`). Permanent places (safehouses, shops, ATMs, hospitals, ...) stay visible under Hide Found.
- Syncs your latest `ASAV` save offline: collectibles, hideout luxury watches, completion %, and discovered locations / cleared gang operations / discovered vehicles counts.
- Reads robberies (`robbed` stats), stunt jumps / knife flights / under-the-bridge flights (`completionstate` stats) and cleared gang operations from your save, and marks each one's pin by name or position (ids named by [NotHGM/gta6-hash-database](https://github.com/NotHGM/gta6-hash-database), MIT).
- Optional VISE mods (`mod/gtavimap_sync.luau` and `mod/gtavimap_waypoint.luau`): copy them to your runner's `scripts\` folder (VODKA: `vodka\scripts\`, LarpCity: `bin\scripts\`) to get the same robberies, stunts and gang operations live instead of at the next save, auto-open aiming with the camera, and unique weapons marked found once you own them (weapon ids and pins from [Matotoru/LootGoblinTracker](https://github.com/Matotoru/LootGoblinTracker) `unique_weapons.json`, fetched at runtime). It only reads game stats, inventory, the camera angle, and the active waypoint, and writes the done ids, camera yaw, and waypoint state to `scripts\.data\gtavimap_sync.json`, which GTAVIMap reads. The waypoint bridge is the one exception to read-only: double-clicking the map rewrites `gtavimap_waypoint.luau` with those coordinates, VISE hot-reloads it, and it places an in-game waypoint at that spot.
- Weapon, vehicle, gang and `Other` pins are split by subtype (unique weapons vs pickups, vehicle requests/spawns, Wyman cars, shipwrecks, car meets, ...); saved category toggles from older versions carry over.
- Live 250-point breadcrumb trail (`T`, `Shift+T` clears), nearest-uncollected jump (`N`), auto-open (`A`: while Following, a card in the bottom-right shows the nearest marker up to 500 m away and within 15° of where you aim, and rings it on the map; the menu beside the button picks whether you aim with the camera, which needs the VISE mod, or with your character, and the map arrow points the same way), custom pins with a route-distance line (`Shift` + right-click drops a pin, `X` clears), and an in-game waypoint where you double-click the map, which also follows destinations set inside the game (needs `gtavimap_waypoint.luau` in the runner's `scripts\` folder).
- Hotkeys: search (`F`), jump to first search result (`Enter`), solo category (right-click), hide found (`H`), toggle Day/Night (`D`), follow player (`G`), breadcrumb trail (`T`, `Shift+T` clears), nearest uncollected (`N`), auto-open (`A`), clear waypoint (`Delete`), clear custom pins (`X`), reset camera (`R`), collapse sidebar (`Tab`).
- Font size slider in the sidebar (75% to 250%, saved in `progress.json`) scales all interface text, list rows, and the status bar. Handy at TV distance where Windows display scaling renders inconsistently between apps.

## What it tracks

Pin counts come from the current Open GTA 6 Map dataset as the app builds it: 64 categories and 8,786 pins. The Refresh button re-fetches every dataset (Open GTA 6 Map, native coordinates, card and weapon data, hash database), so counts can change after a refresh. In the sidebar, `found/total` next to a category is your own progress. A green `$` means the category pays cash, and `!` means a chapter or tool lock applies.

Collectibles auto-sync from your ASAV save and from live game RAM while you play. Gang operations, robberies, stunt jumps, knife flights and under-the-bridge flights also sync from save stats. You track everything else by clicking a pin to mark it found (or unfound). Found state saves to `progress.json`.

<details>
<summary>Collectibles (4,226 pins)</summary>

| Category | Pins | Notes |
| --- | ---: | --- |
| 1010 murals | 5 | Photo and street art progress and unlocks |
| Ahol Street Art | 113 | Photo and street art progress and unlocks |
| Book swaps | 8 | Exploration and 100% progress |
| Clothing pickups | 68 | Wearable gear and clothing pickups |
| Cocaine flamingos | 125 | $ Destroy a white-beaked flamingo for sellable cocaine. 50 found unlocks a cheat |
| Collectible cards | 545 | $ Sell cards and sets for milestone rewards and a trophy |
| Doubloons | 80 | $ Sell relics to Capt. Kenton. Needs scuba or a metal detector after the Key Lento mission |
| Hidden packages | 297 | $ Cash, weed, coke and cash stashes |
| Luxury watches | 43 | Wearable watch styles, plus time cheats at 10 and 20 found. Some sit in safes or hideouts |
| Magazines, books and comics | 187 | Readable or WAiNK scans. Unlocks styles and tattoos |
| Messages in a bottle | 6 | Exploration and 100% progress |
| Meteorites | 327 | $ Sell fragments to Kenton, pawn shops or Lifeinvader |
| SCOOP containers | 370 | $ Cash, drugs, weapons and loot. Locked in chapter 1, needs the Cut-Off Tool in chapter 3 |
| Standout vehicles | 716 | Unique and standout vehicles. Locked luxury cars may need the Slim Jim or Key Cloner |
| Treasures | 60 | $ Sell relics to Capt. Kenton. Needs scuba or a metal detector |
| Underwater discoveries | 33 | $ Sell relics to Capt. Kenton. Needs scuba or a metal detector |
| Unique playlists | 7 | Unlocks music playlists |
| Unique weapons | 119 | Unique weapons, often looted from gang operations |
| Vehicle requests | 28 | Vehicles wanted by Moses, Randy and Wyman. Locked luxury cars may need the Slim Jim or Key Cloner |
| Vehicle spawns | 10 | Parked vehicle spawns, including aircraft. Locked luxury cars may need the Slim Jim or Key Cloner |
| WAiNK scans | 127 | WAiNK phone scan progress and outfit unlocks |
| Yellow loot boxes | 952 | $ Cards and random loot from yellow boxes and kickable mailboxes |

</details>

<details>
<summary>Crime (922 pins)</summary>

| Category | Pins | Notes |
| --- | ---: | --- |
| Banks and vaults | 22 | $ Robbery payout |
| Fences and Pay n Spray | 33 | $ Sell hot goods and respray vehicles |
| Gang compounds | 3 | $ Gang operation payout |
| Gang operations | 41 | $ Illegal operations. Cleared operations sync from your save |
| Kitty Litter labs | 20 | $ About $2,000 to $2,500 per lab destroyed. Unlocks in chapter 3 |
| Payday loans | 7 | $ Robbery payout |
| Safes | 326 | $ Safe payouts. Codes are in each pin description |
| Smash 'n' Grabs | 35 | $ Robbery payout |
| Stores to stick up | 87 | $ Robbery payout |
| Towable ATMs | 121 | $ Robbery payout |
| Weapon pickups | 227 | Free weapon pickups |

</details>

<details>
<summary>Activities (1,688 pins)</summary>

| Category | Pins | Notes |
| --- | ---: | --- |
| BASE jumps and parachuting | 60 | Activity and 100% progress |
| Basketball hoops | 100 | Activity and 100% progress |
| Drone time trials | 42 | Activity and 100% progress |
| Fishing spots | 38 | Activity and 100% progress |
| Hunting | 60 | Activity and 100% progress |
| Knife flights | 40 | Activity and 100% progress. Syncs from save stats |
| Meditation spots | 11 | Focus spots and 100% progress. Some unlock by chapter |
| Races | 56 | Activity and 100% progress |
| Random events | 883 | Random events around the map |
| Shooting ranges | 15 | Activity and 100% progress |
| Stunts and stunt jumps | 130 | Activity and 100% progress. Syncs from save stats |
| Under the bridge | 202 | Fly under bridges. Syncs from save stats |
| Video games, pool and mini golf | 51 | Activity and 100% progress |

</details>

<details>
<summary>Places (1,650 pins)</summary>

These pins stay visible with Hide Found on.

| Category | Pins | Notes |
| --- | ---: | --- |
| Buildings and landmarks | 79 | Landmarks and named places |
| Food, bars and clubs | 464 | Restaurants, bars, cafes and clubs |
| Leisure and sport | 14 | Cinemas, golf and gyms |
| Police, hospitals and government | 47 | Police stations, hospitals, fire stations and government buildings |
| Safehouses | 27 | Safehouses and garages |
| Shops and services | 558 | Ammu-Nation, ATMs, gas stations, mod shops, clothes, EV chargers, car washes and more |
| Transport | 461 | Airports, bus stops, ferries, helipads, marinas, parking garages and stations |

</details>

<details>
<summary>Other (300 pins)</summary>

| Category | Pins | Notes |
| --- | ---: | --- |
| Armor Spawn | 2 | Body armor spawns |
| Car Dealership | 5 | Vehicle dealerships |
| Car Meet | 6 | Car meet spots |
| Clothing Souvenir | 2 | Souvenir clothing shops |
| Clothing Sportswear | 1 | Sportswear shop |
| Secrets and easter eggs | 238 | Easter eggs and secrets |
| Shipwreck | 7 | Shipwrecks, mostly around the Keys |
| Side Mission | 6 | Side missions and flyer leads |
| Vice City Portal | 14 | Portal and substation locations |
| Waink Noflusher | 4 | No Flusher tag locations |
| Wyman Car | 15 | Wyman's project car parts |

</details>

Discovered locations, cleared gang operations and discovered vehicle models have no pins of their own, so the sidebar progress header shows them as counts next to your save completion percentage.

## If Windows Defender flags the exe

v0.4.7 was reported as `Trojan:Win32/Bearfoos.B!ml` on one machine. The file scans clean locally and Microsoft's engine reports Undetected on VirusTotal. The remaining flags are ML heuristics on an unsigned binary (issue #14), and a false positive submission is pending at Microsoft. If it happens to you, the detection name from Protection history is the most useful detail to share. You can also build the same exe from source (see Build below).

## Build

```powershell
cargo build --release
```

Output: `target/release/GTAVIMap.exe`.

The build embeds the icon, application manifest and version info from `app.rc` and `app.manifest`. That step needs MSVC `rc.exe` or `windres` on PATH. With only llvm-rc the build still succeeds and runs, but the version block comes out malformed and Explorer shows no version details.

## Credits

- Marker and location data: [Open GTA 6 Map](https://github.com/fbritoferreira/gta6) (CC BY 4.0).
- `ASAV` save decryption and LZ4 block decoding adapted from [Noamb15/gta6-ps5-to-victory](https://github.com/Noamb15/gta6-ps5-to-victory) (MIT License); crypto parameters are fetched at runtime and verified by SHA-256, and none are stored in this repo.
- Build `1.0.2.1` `COLLECTABLE` native RVA reference via [letilav0/VISE](https://github.com/letilav0/VISE) (`profiles/natives.1.0.2.1.json`).
- Card positions by native hash: `card_map.json` from [Matotoru/LootGoblinTracker](https://github.com/Matotoru/LootGoblinTracker), fetched at runtime.
- Stunt positions by stat id: [GTAVIMap](https://jeanropke.github.io/GTAVIMap/) native data, fetched at runtime.
- Marker icons (`assets/icons.webp`): rasterized from the SVG icons in [Matotoru/LootGoblinTracker](https://github.com/Matotoru/LootGoblinTracker) (`dashboard/icons.js`).
- Map tiles: fetched at runtime from `map-tiles.b-cdn.net` (Day/Night zoom 8 to 17). Map imagery belongs to Rockstar Games.
- This repository contains original Rust client code only.
