# i95Loader: GTA 6 PC Launcher for every GTA VI Xbox Series runtime (Vice-Tay, VIctory-NVIDIA, Vilocity, El1xr and more)

Try them all from one window.

i95 is a Windows launcher for the projects trying to run the Xbox Series version of GTA VI on PC. It doesn't include or download the game, and there are no game files, keys or protection bypasses in it.

**It builds every runtime from source on your PC.** Each runtime's source code is pinned to one commit you can read on GitHub, and i95 compiles it locally with Rust, so you never run an .exe someone else built. That's safer than downloading prebuilt runtime exes, which is how fake "GTA 6 PC" malware spreads.

## Get started

1. Download `i95-<version>.zip` from the [latest release](https://github.com/DesignWithTommy/i95-GTA6-PC-Launcher/releases/latest), unzip it anywhere and run `i95.exe`.
2. Point it at your own copy of the game's Xbox Series folder and pick a runtime. If the runtime needs a build tool you don't have (Rust, Visual Studio Build Tools with the C++ tools, the .NET SDK or Python), press **Install…** and i95 installs it with winget after one prompt. Without winget it opens each tool's download page.
3. Pick a preset and press **Play**. The first start of a runtime builds it and prepares its shaders, which can take a while; later starts are quick.

On an 8 GB card, pick a runtime's `8gb` or `series_s` preset: most runtimes default to Series X and run out of graphics memory there.

## What it does

- **One list of runtimes**, ranked like the race tracker, each with its author's own default launch settings.
- **Starts from the runtime snapshot for its version**: each release ZIP includes the executable, [catalog.txt](catalog.txt), and the `vendor/` files from the same release. After verifying the new snapshot, the launcher moves a legacy `vendor/` folder beside the executable aside to `vendor-local/` (your edits stay there) and deletes older `release-<version>/` folders. Set `I95_VENDOR` to keep using a custom vendor folder.
- **Refreshes runtime configs from the online catalog** when opening the picker. Run `i95 --sync-catalog` to refresh them manually or set `I95_CATALOG=0` to disable catalog sync.
- **Builds and rebuilds** a runtime only when its source changed, and keeps each runtime's shader cache when it does. Runtimes run as their authors ship them: i95's own patches, shared saves and shared caches are off unless you turn them on.
- **Prepares shaders** before the game starts, with a loading screen that shows real progress. Your own `splash.bmp` in the output folder shows on the loading screen.
- **Installs build tools** with winget (Rust, Visual Studio Build Tools' C++ tools, .NET SDK, Python), after asking, and finds them right away without a restart. An existing Visual Studio without the C++ tools gets them added.
- **Storage…** lists every folder i95 keeps (each runtime's build and caches, old source trees, VIctory's shared shader cache) with its size, and deletes the one you pick. Game saves are never offered.
- **First launch** asks for the output folder (builds, caches, saves, logs, crash reports) and the game's folder before anything else.
- **Checks your PC first**: graphics card features (D3D12, Shader Model 6.6, mesh shaders), RAM and free disk, and names what's missing.
- **Presets** per runtime, such as Series S, 8 GB cards, 16 GB laptops, DLSS to 4K, 16 GB of RAM (Vice-Tay's `4060` preset: 38 min at ~10 fps on an RTX 4060 here) and crash diagnostics, plus any extra setting a runtime reads.
- **In game**: each runtime's own overlay as its author ships it, a controls overlay (F1), and the display kept awake. i95 adds no fps counter of its own.
- **Advanced** (next to Play) has on / off boxes, remembered between runs, so nothing needs a command: the runtime's own overlay, the controls overlay, one save folder for every victory runtime, saving a run log, extra runtime logging and diagnostics (the logs and diagnostics are off by default). It also takes any extra `KEY=VALUE` setting a runtime reads, with **Options list** showing them.
- **After a run**: explains why it ended by reading the log, writes a short timeline, and can file an issue report. A run that crashes leaves a crash report (exit code, settings and its last 300 lines, even with logging off) in `crashes` in the output folder; nothing is sent anywhere.
- **Updates itself** from the latest release at start (`I95_UPDATE=0` skips it), and remembers your last runtime, preset, settings, Advanced boxes and output folder.
- **Asks before downloading** a runtime's source or an optional extra.

**None of these runtimes is confirmed playable yet.** The tracker's bar for playable is 20 fps and 30 minutes without a crash. Two authors report clearing it: Vice-Tay (a 30-minute session at a 21.1 fps median on an RTX 4090) and El1xr (about 24 fps at 1440p over 30 minutes on an RTX 5090). Vilocity reports a 33 fps median through the opening. Nobody outside the projects has checked these, and every runtime still misses some graphics.

## Standings

All 46 runtimes, ranked with [PortWatch VI](https://portwatch-vi.xyz/)'s scoring formula, are on the **[website](https://designwithtommy.github.io/i95-GTA6-PC-Launcher/#standings)** and in [STANDINGS.md](STANDINGS.md), with each author's own report and our results on an RTX 4060. The launcher lists them in the same order. What changed across them lately is on the [News](https://designwithtommy.github.io/i95-GTA6-PC-Launcher/news.html) page.

## FAQ

- **Does it work on Windows 10?** Not for every runtime. KLBF Lab needs Shader Model 6.6, and Windows 10's built-in DirectX 12 stops at 6.5; KLBF doesn't load Microsoft's newer DirectX 12 (the Agility SDK), so it crashes on Windows 10. Vilocity does load it, and now also sends the game's own root signatures through it, which fixed its crash on Windows 10.
- **Can I play GTA 6 on PC with this?** Not properly yet. The best runtimes reach the open world at 20 to 33 fps by their authors' reports on fast cards, but graphics are still missing and none is independently confirmed.
- **Which runtime should I try first?** The top of the standings: Vice-Tay, VIctory-NVIDIA, VIctorious and Vilocity on NVIDIA; VIctorious, mavis-9070xt and VIctory-RDNA on AMD. On an 8 GB card, use a runtime's `8gb` or `series_s` preset.
- **Is this a download or a crack?** No. There are no game files, keys or protection bypasses.
- **Whose work is this?** Mostly the people who make the runtimes. i95 is the launcher around them. See [CREDITS.md](docs/CREDITS.md).

## Credits

Every runtime and every project i95 borrows from is in [CREDITS.md](docs/CREDITS.md), with its authors, licence and version. Thanks to all of them, and to [vuyp](https://github.com/vuyp) for the [GTA VI PC race tracker](https://vuyp.github.io/gta6-pc-race/) ([repo](https://github.com/vuyp/gta6-pc-race)) and [PortWatch VI](https://portwatch-vi.xyz/), whose scoring the ranks use.

## Licence

GPL-3.0-or-later ([LICENSE](LICENSE)). Each runtime keeps its own licence in `vendor/<name>/LICENSE`. The VIctory forks and ScarlettPort are GPL-3.0, and i95's own TuxBox-based code is Apache-2.0. Grand Theft Auto, GTA and Rockstar Games are trademarks of Take-Two Interactive. Xbox is a trademark of Microsoft. i95 isn't affiliated with or endorsed by them.

<sub>Keywords: GTA 6 PC, GTA VI PC, GTA 6 launcher, Grand Theft Auto VI Windows, Xbox Series X|S to PC, Scarlett, VIctory, victory-fork, Vice-Tay, VIctory-NVIDIA, VIctorious, El1xr, Hydra, BigCheese, victory-tapin, AnyXboxX, Kelvaroq, KLBF Lab, Flamingo, Belobug, VItoriaBr, ScarlettPort, Vilocity, cool_fox, Mandy, XCL, ClaudeTheftAuto, CTA.</sub>
