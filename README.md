<p align="center"><a href="assets/app.png"><img src="assets/app.png" alt="GTAVIMap icon" width="128" height="128"></a></p>

# GTAVIMap Native

Small native Windows companion map (~850 KB single `.exe`, written in Rust with Win32/GDI) for tracking GTA VI collectibles alongside LarpCity. It renders on the CPU (0 MB dedicated GPU VRAM, around 26 to 40 MB of RAM) so you can `Alt+Tab` to it on 8 GB GPUs without triggering VRAM spillover.

![GTAVIMap Native live tracking preview](assets/preview.png)

## Features

- Pure CPU Win32/GDI rendering (no Chromium, WebView2, OpenGL, DX12, or Vulkan).
- Fetches high-zoom Day and Night map tiles and the [Open GTA 6 Map](https://github.com/fbritoferreira/gta6) dataset (`categories.json` + `locations.json`, cached locally in `cache/`), snaps collectible pins 1-to-1 to exact RPF native coordinates where available, moves RNG yellow-box card pins into Yellow loot boxes, and merges duplicate same-card pins within 30 m.
- Shows wrapped descriptions, CPU-decoded `.webp` hover screenshots (4 parallel workers, 360 px downscale, cursor-proximity prefetch, 32-image LRU RAM cap + local disk cache), `$` cash/drug markers, RNG container warnings, and chapter/tool lock notes.
- Attaches read-only to `larp.exe` or `vodka.exe` (`ReadProcessMemory`, leaving game executables and your shader cache untouched) using `logs/play.log` or a direct PE memory scan when no `play.log` is present. Decodes live player position and heading (verified on build `1.0.2.1`), auto-enables `Follow (G)` once per session, shows distance to hovered pins, and polls `CCollectableManager` every 1.5 s to auto-mark collected items live. Falls back to reading your latest `ASAV` save when the game is closed.
- Click markers to toggle found state (saved atomically to `progress.json` next to `GTAVIMap.exe`). Permanent places (safehouses, shops, ATMs, hospitals, ...) stay visible under Hide Found.
- Syncs your latest `ASAV` save offline: collectibles, hideout luxury watches, completion %, and discovered locations / cleared gang operations / discovered vehicles counts.
- Reads robberies (`robbed` stats), stunt jumps / knife flights / under-the-bridge flights (`completionstate` stats) and cleared gang operations from your save, and marks each one's pin by name or position (ids named by [NotHGM/gta6-hash-database](https://github.com/NotHGM/gta6-hash-database), MIT).
- Optional VISE mod (`mod/gtavimap_sync.luau`): copy it to your runner's `scripts\` folder (VODKA: `vodka\scripts\`, LarpCity: `bin\scripts\`) to get the same robberies, stunts and gang operations live instead of at the next save, and unique weapons marked found once you own them (weapon ids and pins from [Matotoru/LootGoblinTracker](https://github.com/Matotoru/LootGoblinTracker) `unique_weapons.json`, fetched at runtime). It only reads game stats and inventory and writes the done ids to `scripts\.data\gtavimap_sync.json`, which GTAVIMap reads.
- Weapon, vehicle, gang and `Other` pins are split by subtype (unique weapons vs pickups, vehicle requests/spawns, Wyman cars, shipwrecks, car meets, ...); saved category toggles from older versions carry over.
- Live 250-point breadcrumb trail (`T`, `Shift+T` clears), nearest-uncollected jump (`N`), and custom pins with a route-distance line (`Shift` + right-click drops a pin, `X` clears).
- Hotkeys: search (`F`), solo category (right-click), hide found (`H`), toggle Day/Night (`D`), follow player (`G`), collapse sidebar (`Tab`).

## Build

```powershell
cargo build --release
```

Output: `target/release/GTAVIMap.exe`.

## Credits

- Marker and location data: [Open GTA 6 Map](https://github.com/fbritoferreira/gta6) (CC BY 4.0).
- `ASAV` save decryption and LZ4 block decoding adapted from [Noamb15/gta6-ps5-to-victory](https://github.com/Noamb15/gta6-ps5-to-victory) (MIT License); crypto parameters are fetched at runtime and verified by SHA-256, and none are stored in this repo.
- Build `1.0.2.1` `COLLECTABLE` native RVA reference via [letilav0/VISE](https://github.com/letilav0/VISE) (`profiles/natives.1.0.2.1.json`).
- Card positions by native hash: `card_map.json` from [Matotoru/LootGoblinTracker](https://github.com/Matotoru/LootGoblinTracker), fetched at runtime.
- Stunt positions by stat id: [GTAVIMap](https://jeanropke.github.io/GTAVIMap/) native data, fetched at runtime.
- Marker icons (`assets/icons.webp`): rasterized from the SVG icons in [Matotoru/LootGoblinTracker](https://github.com/Matotoru/LootGoblinTracker) (`dashboard/icons.js`).
- Map tiles: fetched at runtime from `map-tiles.b-cdn.net` (Day/Night zoom 8 to 17). Map imagery belongs to Rockstar Games.
- This repository contains original Rust client code only.
