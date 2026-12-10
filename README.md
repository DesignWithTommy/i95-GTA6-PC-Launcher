# i95: GTA 6 PC Launcher — try every GTA VI PC port from one app

> **i95 is no longer maintained.** Due to lack of support, the launcher, runtime list and website will not be updated anymore. The code stays up under GPL-3.0; forks are welcome.

**i95 is a free Windows app that lets you try all the fan projects running the Xbox version of GTA 6 on PC, from one window.** You pick a project, press Play, and i95 does the rest.

It does **not** include the game. You need your own copy of the Xbox Series game files. There are no game files, keys or cracks in it.

## Is GTA 6 playable on PC yet?

**Not properly.** The best projects reach 20 to 30+ frames a second in the open world, but only on fast graphics cards, and some graphics are still missing. El1xr's author reports 30 minutes of play at over 20 fps. Take-Two DMCA notices have taken 13 listed projects off GitHub, the former leaders among them, and 8 more were deleted by their authors; i95 no longer builds them.

## Why use i95 instead of downloading a "GTA 6 PC" exe?

Fake "GTA 6 PC" downloads are a common way to spread malware. **i95 never runs a program someone else built.** It downloads each project's public source code and builds it on your own PC, so what runs is exactly what you can read on GitHub (or the author's own Git host).

## How to start

1. Download `i95-<version>.zip` from the [latest release](https://github.com/DesignWithTommy/i95-GTA6-PC-Launcher/releases/latest), unzip it and run `i95.exe`.
2. Show it where your game folder is, and where to keep its files.
3. Pick a project and press **Play**. If a build tool is missing, press **Install…** and i95 installs it for you.

The first start of each project takes a while (it builds the project and prepares the graphics). After that it starts quickly.

**Have an 8 GB graphics card?** Pick the `8gb` or `series_s` preset, or the game will run out of video memory.

## What it does for you

- **Lists every project, best first**, ranked the same way as the PortWatch tracker.
- **Builds and updates them** automatically when their authors post changes.
- **Installs the tools they need** (Rust, Visual Studio's C++ tools, .NET, Python) after asking you.
- **Checks your PC** first and tells you what's missing.
- **Shows a loading screen** with real progress while graphics are prepared.
- **Presets** for common setups: Series S mode, 8 GB cards, 16 GB laptops, DLSS.
- **Tells you why a run ended** and saves a crash report on your PC. Nothing is sent anywhere.
- **Storage…** shows how much space each project uses and lets you delete what you don't need. Your saves are never touched.
- **Updates itself** and remembers your last choices.

## Which project should I try?

Start at the top of the standings. On NVIDIA: longroad, Darner, victory-tapin or El1xr. On AMD: Port Gellhorn, victory-merged-amd or ReVictory-RDNA3. On Intel Arc: VIctory-Intel-Arc.

All 56 runtimes are ranked on the **[website](https://designwithtommy.github.io/i95-GTA6-PC-Launcher/#standings)** and in [STANDINGS.md](STANDINGS.md), with each author's own results. Another 400+ runtimes are watched in [WATCHLIST.md](WATCHLIST.md), refreshed every update; repos that ship prebuilt exes or dlls, look like malware lures or re-upload taken-down code are left out ([WATCH-EXCLUDED.txt](WATCH-EXCLUDED.txt)). What changed lately is on the [News](https://designwithtommy.github.io/i95-GTA6-PC-Launcher/news.html) page.

## Questions

- **Windows 10?** Most projects work, but some need Windows 11's newer DirectX 12.
- **Is this a crack?** No. No game files, keys or protection bypasses.
- **Who made the projects?** Their authors, credited in [CREDITS.md](docs/CREDITS.md). i95 is only the launcher around them.

## For advanced users

Settings can be changed under **Advanced** next to Play, or with environment variables: `I95_UPDATE=0` turns off self-updates, `I95_CATALOG=0` turns off catalog sync, `I95_VENDOR` points at your own project configs, and `i95 --sync-catalog` refreshes them by hand.

## Credits and licence

Thanks to every project author ([CREDITS.md](docs/CREDITS.md)), and to [vuyp](https://github.com/vuyp) for the [GTA VI PC race tracker](https://vuyp.github.io/gta6-pc-race/) and [PortWatch VI](https://portwatch-vi.xyz/), whose scoring the ranks use.

i95 is GPL-3.0-or-later ([LICENSE](LICENSE)). Each project keeps its own licence in `vendor/<name>/LICENSE`. Grand Theft Auto, GTA and Rockstar Games are trademarks of Take-Two Interactive. Xbox is a trademark of Microsoft. i95 isn't affiliated with or endorsed by them.

<sub>Keywords: GTA 6 PC, GTA VI PC, GTA 6 PC download, GTA 6 PC port, GTA 6 launcher, Grand Theft Auto VI PC, Grand Theft Auto 6 Windows, Xbox Series X|S to PC, Scarlett, VIctory, victory-fork, El1xr, Hydra, victory-tapin, VIctory-Neo, VIctory_sm86, mavis-9070xt, ClaudeTheftAuto, CTA.</sub>
