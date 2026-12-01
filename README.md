<p align="center">
  <img src="ui/public/logo.svg" width="96" alt="Rapport360 logo">
</p>

<h1 align="center">Rapport360</h1>

<p align="center">
  <b>The calm, offline-first amateur radio logbook — with everything about the other operator at a glance.</b><br>
  Linux · Windows · macOS · (Android/iOS planned) · Open source (MPL-2.0)
</p>

<p align="center">
  🇩🇪 <a href="README.de.md">Deutsche Version</a> ·
  <a href="docs/concept.md">Concept</a> ·
  <a href="docs/comparison.md">Comparison</a> ·
  <a href="docs/issue-analysis.md">What we learned from 1,000 issues</a> ·
  <a href="ROADMAP.md">Roadmap</a>
</p>

> **Status: early development (v0.1).** The core (ADIF, log database, callsign lookup, clock guard, CLI)
> is working and tested; the desktop app is usable for everyday logging. Expect rough edges.

![Logging screen with Rufzeichen-360 card](docs/screenshots/log.png)

## Why another logger?

Most loggers are either powerful but cluttered (and Windows-only), web apps that need a server,
or simple mobile apps without depth. We read about 1,000 of the most discussed issues of
open-source loggers ([analysis](docs/issue-analysis.md)) — most pain is not about missing
features but about the hard basics: rig control, uploads, installation, imports, data safety.

Rapport360 is built around a few promises:

- **Minimal by default.** Type a callsign and press Enter. Time, band, mode and reports are prefilled
  (`59`, `599` or `-10 dB` depending on the mode); details appear only when you ask for them.
- **Everything about the other operator — "Rufzeichen-360°".** Name, QTH, locator, distance and
  beam heading, *last activity* across all sources (POTA, LoTW, PSK Reporter, callbooks …) as a
  chronological timeline, your **shared history**, and **connections**: stations near them you
  worked, members of the same DOK/club, stations from your log that heard them recently.
- **Offline-first.** Without internet it simply logs locally; lookups fall back to cached data
  (marked as such) and uploads wait in a queue. No account, no subscription, no lock-in.
- **No server setup.** A single app with a single database file. Want to log from your phone?
  Switch on *"Log over the network"* and scan the QR code — that's it.
- **Robust.** Tolerant ADIF import that repairs and reports instead of silently losing data,
  undo for every change, automatic daily backups, a journal of all edits.
- **Accessible.** Keyboard-first, screen-reader labels and live announcements, high-contrast theme,
  reduced motion, works at phone width.
- **Made in Europe, for Europe.** German and English from day one, DOK/DLD, DCL, BNetzA, EDI and
  WWFF are first-class citizens (see roadmap).

## Features (v0.1)

| | |
|---|---|
| 📝 **Logging** | Big callsign field, prefilled reports, mode suggestion from the IARU Region 1 band plan, frequency input with decimal comma (`14,074`) or kHz (`14074`), duplicate warning, undo (Ctrl+Z) |
| 🔎 **Rufzeichen-360°** | QRZ.com, HamQTH (optional accounts, stored in the OS keychain), POTA, PSK Reporter, LoTW activity, eQSL AG list, AD1C country file — merged, with source and age for every value |
| 🗺️ **World map** | Offline map (no tile server) with great-circle paths, distances, Maidenhead fields, azimuthal view centred on your QTH and a **timeline player** |
| ⏱️ **Clock guard** | Measures the clock against PTB/NTP servers and fixes it on Linux (chrony, timesyncd, ntpd), macOS and Windows with one click (system password prompt) |
| 📶 **LAN logging page** | Log from phone/tablet in the same network, protected by a key in the QR code; only logging commands are exposed |
| 📦 **ADIF 3.1.8** | Reads UTF-8 and Windows-1252, byte- or character-counted lengths, broken files; writes ASCII-safe (umlauts transliterated) or UTF-8 |
| 💻 **CLI** | `rapport360 lookup DL1ABC`, `log`, `recent`, `import`, `export`, `undo`, `station`, `time --fix` |

![World map with great-circle paths](docs/screenshots/map.png)

## How Rapport360 compares

We respect the work behind every logger below — many are excellent at what they focus on.
This is how Rapport360 is different (details in [docs/comparison.md](docs/comparison.md)):

| Program | Platform / model | Rapport360 differs by … |
|---|---|---|
| **Log4OM 2** | Windows, free | running natively on Linux/macOS/Windows; a minimal UI that reveals detail on demand |
| **DXLab Suite** (DXKeeper …) | Windows, free, several cooperating apps | one integrated app, no multi-program setup |
| **Ham Radio Deluxe** | Windows, commercial | free and open source, local-first |
| **N1MM Logger+** | Windows, free, contest standard | focusing on everyday/portable logging; Cabrillo/EDI export planned — not a big-contest replacement |
| **UcxLog** (DL7UCX) | Windows, free, popular in Germany | cross-platform, modern accessible UI, Rufzeichen-360, LAN page |
| **HAM Office** (ARCOMM) | Windows/iOS, commercial | free and open source |
| **QLog** | Linux/Windows/macOS, GPL-3.0 | activity timeline & connections, LAN logging page, tolerant import with repair report, clock fix, mobile planned |
| **CQRLOG** | Linux, GPL-2.0, MariaDB | no database server, single file, HiDPI, cross-platform |
| **KLog** | Linux/Windows/macOS, GPL-3.0 | same as QLog, plus a deliberately minimal UI |
| **MacLoggerDX, RUMlogNG, SkookumLogger** | macOS only | cross-platform with the same log everywhere |
| **Wavelog / Cloudlog** | Web, PHP/MySQL, self-hosted, MIT | no server to run, works offline, native desktop features; Wavelog upload planned |
| **QRZ.com Logbook, World Radio League** | Cloud services | your data stays on your computer; uploading to them stays possible |
| **Ham2K PoLo** | iOS/Android, MPL-2.0, excellent for POTA/SOTA | desktop depth and the same log on all devices; DOK/DCL focus |
| **HAMRS** | Cross-platform, portable focus | open source, desktop depth, Rufzeichen-360 |
| **not1mm, Tucnak, Win-Test, DXLog.net** | Contest specialists | complementary — use them for contests, import the logs |
| **QRZ.com, HamQTH, QRZCQ, HamCall** | Callbooks | Rapport360 *combines* them with activity and confirmation data |

## Getting started (developers)

Requirements: Rust (stable, ≥ 1.85), Node.js ≥ 22 with pnpm, and the
[Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your OS.

```bash
# core libraries and CLI
cargo test
cargo run -p rapport360-cli -- lookup DL1ABC

# desktop app (UI in ui/, shell in src-tauri/)
cd ui && pnpm install && pnpm tauri dev

# UI only, with an in-memory mock backend (no Rust needed)
cd ui && pnpm dev
```

On Fedora Silverblue/Kinoite or to keep your system clean, see
[CONTRIBUTING.md](CONTRIBUTING.md) for a ready-made toolbox setup.

## Project layout

```
crates/
  rapport360-adif       ADIF reader/writer (robust, tolerant)
  rapport360-core       QSO model, bands, modes, prefilled reports, validation
  rapport360-geo        Maidenhead, distance, bearing, great circles
  rapport360-dxcc       DXCC/zone resolution (AD1C country files)
  rapport360-store      SQLite log: journal, undo, dedupe, backups
  rapport360-lookup     Rufzeichen-360° engine and data sources
  rapport360-timeguard  clock check (SNTP) and OS fixes
  rapport360-service    shared application core + LAN logging server
  rapport360-cli        `rapport360` command-line tool
src-tauri/              desktop/mobile shell (Tauri 2)
ui/                     user interface (Svelte 5, TypeScript)
```

Remote station control ("remote shack") will live in a separate, slimmer project that talks to
Rapport360 through its API.

## Contributing

Bug reports, ideas and pull requests are welcome — see [CONTRIBUTING.md](CONTRIBUTING.md).
Please be kind: this project exists because of the work of many radio amateurs before us.

## License

[Mozilla Public License 2.0](LICENSE). ADIF reference data derived from the
[ADIF specification](https://adif.org/); country data © AD1C ([country-files.com](https://www.country-files.com/)),
downloaded at runtime; world map from [Natural Earth](https://www.naturalearthdata.com/) via world-atlas (public domain).

73 de the Rapport360 contributors
