# Rapport360

<p>
  <img alt="Status: alpha" src="https://img.shields.io/badge/status-alpha-orange">
  <a href="https://github.com/TechnikWeber/Rapport360/releases"><img alt="Download" src="https://img.shields.io/github/v/release/TechnikWeber/Rapport360?include_prereleases&label=download&color=2ea44f"></a>
  <a href="https://github.com/TechnikWeber/Rapport360/releases"><img alt="Downloads" src="https://img.shields.io/github/downloads/TechnikWeber/Rapport360/total?color=blue"></a>
  <a href="https://github.com/TechnikWeber/Rapport360/stargazers"><img alt="Stars" src="https://img.shields.io/github/stars/TechnikWeber/Rapport360?style=flat&color=yellow"></a>
  <a href="https://github.com/TechnikWeber/Rapport360/actions/workflows/ci.yml"><img alt="Build" src="https://img.shields.io/github/actions/workflow/status/TechnikWeber/Rapport360/ci.yml?branch=main&label=build"></a>
  <img alt="Platform: Linux | Windows | macOS" src="https://img.shields.io/badge/platform-Linux%20%7C%20Windows%20%7C%20macOS-blue">
  <img alt="UI: English | Deutsch" src="https://img.shields.io/badge/UI-English%20%7C%20Deutsch-informational">
  <a href="LICENSE"><img alt="License: MPL-2.0" src="https://img.shields.io/badge/license-MPL--2.0-green"></a>
  <a href="https://discord.gg/KsQeNTcgbB"><img alt="Join TechnikWeber on Discord" src="https://img.shields.io/badge/Discord-TechnikWeber-5865F2?logo=discord&amp;logoColor=white"></a>
</p>

<p>
  <a href="https://github.com/TechnikWeber/Rapport360/releases"><b>Download</b></a> &nbsp;·&nbsp;
  <a href="#download"><b>Install</b></a> &nbsp;·&nbsp;
  <a href="docs/ROADMAP.md"><b>Roadmap</b></a> &nbsp;·&nbsp;
  <a href="docs/concept.md"><b>Concept</b></a> &nbsp;·&nbsp;
  <a href="docs/comparison.md"><b>Compared with other loggers</b></a> &nbsp;·&nbsp;
  <a href="docs/issue-analysis.md"><b>What 1,000 issues taught us</b></a> &nbsp;·&nbsp;
  <a href="https://technikweber.github.io/2026/rapport360-logbuch-fuer-den-amateurfunk/"><b>Blog post (German)</b></a>
</p>

A calm amateur radio logbook for Linux, Windows and macOS. Type a callsign and press Enter: time,
band, mode and reports are filled in. Next to the form, Rufzeichen-360 shows what is known about
the other station: name, QTH, locator, distance, when and where it was last active, and your
history with it. Uploads to LoTW, eQSL, QRZ.com, Club Log and the DCL wait in a queue until the
service has accepted them. Written in Rust; works offline, needs no server and no account.

> **Alpha.** Logging, ADIF import and export, the lookups, the BNetzA list and the suggestions
> work and are covered by tests. Rig control is tested against Hamlib's simulated radio, WSJT-X
> with test messages in its format. The uploads follow each service's documentation but have not
> been tried with real accounts yet: check your first uploads on the service's website.
> Rapport360 backs up the log every day; keep the export of your old logger as well for now.

![The logging screen: the callsign DL1ABC with name and QTH filled in from the BNetzA list, on the right the Rufzeichen-360 card with distance, last activity, shared history and connections](docs/images/log.png)

## What works today

- **Logging:** a big callsign field; time, band, mode and reports are prefilled (`59`, `599` or
  `-10` depending on the mode), the mode follows the IARU Region 1 band plan, the frequency takes
  a decimal comma (`14,074`) or kHz. Enter logs, Esc clears, Ctrl+Z undoes the last QSO; a
  warning for duplicates.
- **Suggestions while typing:** from the second character Rapport360 completes the callsign from
  your log, the BNetzA list and the LoTW and eQSL users (`DL4P` shows `DL4PW` and the others),
  stations you worked first. The index lives in memory and answers in well under a millisecond,
  so typing never lags; Tab takes the suggestion.
- **Rufzeichen-360:** QRZ.com and HamQTH (optional accounts), the BNetzA list, POTA, PSK
  Reporter, LoTW and eQSL activity and the AD1C country file, merged, with the source and age of
  every value. The last activity comes first, more on demand; your shared history; connections
  (stations near them you worked, the same DOK, stations from your log that heard them).
- **Uploads with a queue:** LoTW (signed by TQSL with your certificate), eQSL, the QRZ.com
  Logbook, Club Log and the DARC Community Logbook (DCL). New QSOs wait in a queue; when a
  service is down or you are offline, Rapport360 tries again later (after 1 minute, up to every
  12 hours). A QSO counts as uploaded only when the service has accepted it; rejected QSOs are
  listed with the reason. Older QSOs are queued with one click; LoTW confirmations are downloaded
  and matched to your QSOs.
- **Rig control:** frequency and mode from Hamlib's `rigctld` (Rapport360 starts it for your
  radio if you like) or from flrig; it reconnects by itself. The form follows the radio; a
  frequency typed by hand counts for that QSO.
- **WSJT-X and JTDX:** QSOs logged there are taken over, once, even when the program sends them
  twice; the station being worked is looked up straight away.
- **BNetzA call list:** the list of German callsigns (about 70,000, with name, class and the
  address where it is published) is downloaded on request and checked for updates every week;
  names, QTHs and suggestions then work offline.
- **Edit QSOs:** every field, date and times in UTC, the QSL status per service. Every change
  can be undone, and a journal keeps the old values.
- **First start:** asks for your callsign (or that you are an SWL) and your locator. The locator
  is suggested from your BNetzA address, a callbook, a place search (OpenStreetMap) or, roughly,
  from your internet connection. Everything can be changed later.
- **World map:** offline, without a tile server: great-circle paths, distances, locator fields,
  an azimuthal view around your QTH, and a timeline that plays your log back.
- **Clock guard:** checks the clock against NTP servers and fixes it with one click on Linux
  (chrony, timesyncd, ntpd), macOS and Windows.
- **Logging from the phone:** switch on logging over the network and scan the QR code; only
  logging commands are reachable, protected by a key.
- **ADIF 3.1.8:** reads UTF-8 and Windows-1252, lengths counted in bytes or characters, and
  broken files, and reports what it repaired; writes ASCII-safe or UTF-8.
- **Safe with your data:** one SQLite file, a backup every day, undo for every change, a journal
  of all edits. Without internet it simply logs; lookups and uploads catch up later.
- **Accessible:** keyboard first, labels and announcements for screen readers, a high-contrast
  theme, works at phone width. English and German following the system, light and dark.
- **Command line:** `rapport360 lookup`, `log`, `recent`, `import`, `export`, `undo`, `station`,
  `bnetza`, `suggest` and `time --fix`.

The DX cluster, awards, QSL cards and the apps for Android and iOS are next: see the
[roadmap](docs/ROADMAP.md).

## Desktop app

Start typing a callsign and the suggestions appear below the field: stations from your log first
(with the number of QSOs), then the BNetzA list, LoTW and eQSL users. The grey rest in the field is
what Tab takes.

![Suggestions for DL1AB: DL1ABC worked twice, then DL1ABD, DL1ABE, DL1ABF and DL1ABK with name, place, licence class and LoTW](docs/images/suggestions.png)

At the first start Rapport360 asks for two things only: your callsign and your locator. Any QSO
in the logbook opens for editing with a click on the callsign.

<p>
  <img alt="The first start: callsign, SWL option, locator with the buttons for an automatic location and a place search" src="docs/images/setup.png" width="49%">
  <img alt="Editing a QSO: callsign, date and times in UTC, band, frequency, mode, reports, name, QTH, locator, DOK, POTA, WWFF, comment and the QSL status per service" src="docs/images/edit.png" width="49%">
</p>

**Settings → Services & upload** switches each service on, says how many QSOs are uploaded or
waiting, when the next try is due, and which QSOs a service rejected and why. The pill at the top
of the window shows when something waits or failed.

![Services and upload: LoTW with its TQSL station location, eQSL with one rejected QSO, QRZ.com switched off, Club Log retrying, DCL connected](docs/images/uploads.png)

The world map draws every QSO from your QTH; the timeline below plays your log back.

![World map with great-circle paths from JO62QM to North America, the Canaries, Japan and Australia, and the timeline below](docs/images/map.png)

The same screen works on a phone over the network, and in dark mode:

<p>
  <img alt="The logging screen at phone width" src="docs/images/phone.png" width="24%">
  <img alt="The logging screen in dark mode" src="docs/images/dark.png" width="74%">
</p>

## Download

Pick the file for your system from the [releases](https://github.com/TechnikWeber/Rapport360/releases).

**Desktop app:**

| System | File |
|---|---|
| Any Linux | `Rapport360-Desktop-…-x86_64.AppImage` (or `aarch64`): `chmod +x`, then run it |
| Fedora, openSUSE | `rapport360-desktop-….x86_64.rpm`: `sudo dnf install ./rapport360-desktop-*.rpm` |
| Debian, Ubuntu, Raspberry Pi OS | `rapport360-desktop_…_amd64.deb` (or `arm64`): `sudo apt install ./rapport360-desktop_*.deb` |
| Windows | `Rapport360-Desktop-…-windows-x64-setup.exe` or `.msi` |
| macOS | `Rapport360-Desktop-…-macos-universal.dmg`; the first time, open it with right-click, **Open** |

**Command line** (`rapport360`, for scripts, a Raspberry Pi without a desktop, or a quick lookup):
the desktop app's `.rpm` and `.deb` packages install it as well. On its own:

| System | File | Start |
|---|---|---|
| Any Linux | `rapport360-cli-…-linux-x86_64.tar.gz` (or `aarch64`) | unpack, run `./rapport360` in a terminal |
| Windows | `rapport360-cli-…-windows-x86_64.exe` (or `arm64`) | run it from a terminal |
| macOS | `rapport360-cli-…-macos-universal.tar.gz` | unpack, `xattr -d com.apple.quarantine rapport360` |

Install the AppImage with an AppImage manager such as Gear Lever, and it finds new releases by
itself. Windows and macOS warn about an unknown developer, because the files are not signed.

For LoTW, install [TQSL](https://www.arrl.org/tqsl-download) with your certificate; Rapport360
finds it and offers its station locations. Rig control needs Hamlib (Fedora:
`sudo dnf install hamlib`, Debian and Ubuntu: `sudo apt install libhamlib-utils`, macOS:
`brew install hamlib`, Windows: from [hamlib.github.io](https://hamlib.github.io)) or flrig.

Then, in a terminal:

```sh
rapport360 bnetza                    # the German call list, once
rapport360 lookup DL1ABC             # everything known about a callsign
rapport360 log DL1ABC --freq 14,074  # mode, reports and time are filled in
rapport360 time --fix                # check the clock and correct it
```

### Build from source

With [Rust](https://rustup.rs) 1.85 or newer: `cargo run -p rapport360-cli -- --help`.

The desktop app also needs [Node.js](https://nodejs.org) 22 with [pnpm](https://pnpm.io) and, on
Linux, the web view's development files (Fedora: `webkit2gtk4.1-devel libxdo-devel
librsvg2-devel`; Debian, Ubuntu: `libwebkit2gtk-4.1-dev libxdo-dev librsvg2-dev`). Then:

```sh
cd ui
pnpm install
pnpm tauri dev      # the app with live reload
pnpm tauri build    # installable packages for your system
```

`pnpm dev` alone opens the front end in a browser, with a stand-in for the Rust side.
[CONTRIBUTING.md](CONTRIBUTING.md) has a ready-made Fedora toolbox.

## Your data

- The log is one SQLite file: `~/.local/share/rapport360/log.sqlite` on Linux,
  `%APPDATA%\Rapport360\Rapport360\data\log.sqlite` on Windows,
  `~/Library/Application Support/de.Rapport360.Rapport360/log.sqlite` on macOS. A backup is made
  every day, in `backups` next to it.
- Passwords and keys stay in the system's keychain (Secret Service on Linux, Credential Manager
  on Windows, Keychain on macOS), never in the log or a settings file.
- Rapport360 goes online only for what it shows you: the lookup sources listed on the card (with
  the country file and the lists of LoTW and eQSL users), the uploads you switched on, the clock
  check, and the BNetzA list when you ask for it. At the first start, OpenStreetMap turns your
  published address or a place you search for into a locator; the rough location (GeoJS) is
  asked only when you press its button.

## Related projects, and why Rapport360

Many good loggers exist, most of them the work of volunteers over many years. What Rapport360
does differently, or means to; the full comparison is in [docs/comparison.md](docs/comparison.md):

- **[QLog](https://github.com/foldynl/QLog)** (GPL-3.0, C++ and Qt) is the most complete open
  logger for Linux, with rig control, cluster, uploads and awards. *Rapport360* puts the other
  station first: suggestions from the BNetzA list while typing, last activity across POTA, PSK
  Reporter and LoTW, shared history and connections; uploads wait in a queue that survives
  outages; logging from the phone without a server; a clock guard; Germany-specific data (DOK,
  DCL, BNetzA) built in.
- **[CQRLOG](https://github.com/ok2cqr/cqrlog)** (GPL-2.0, Pascal) needs a MariaDB server and runs
  on Linux only. *Rapport360* keeps the log in a single file and runs on Linux, Windows and
  macOS.
- **[KLog](https://github.com/ea4k/klog)** (GPL-3.0, C++ and Qt) is a cross-platform logger with
  DX cluster and awards. *Rapport360* has a deliberately minimal logging screen that shows
  details on demand, Rufzeichen-360 and the upload queue.
- **[Wavelog](https://github.com/wavelog/wavelog)** and
  **[Cloudlog](https://github.com/magicbug/Cloudlog)** (MIT, PHP) are web loggers for your own
  server. *Rapport360* needs no server and works offline; its network page gives the phone access
  without one.
- **[Ham2K Portable Logger](https://github.com/ham2k/app-polo)** (MPL-2.0) is an excellent mobile
  logger for POTA, SOTA and WWFF. *Rapport360* starts on the desktop, with rig control, uploads and
  the BNetzA list; its mobile apps are on the roadmap.
- **[not1mm](https://github.com/mbridak/not1mm)**, N1MM Logger+ and other contest loggers stay the
  better tools for big contests; *Rapport360* imports their ADIF files.
- **Log4OM, DXLab, UcxLog, Ham Radio Deluxe** are powerful, but run on Windows only.
  *Rapport360* runs natively on all three systems, with the same log everywhere.

What Rapport360 learned from the issue trackers of these projects is in
[docs/issue-analysis.md](docs/issue-analysis.md).

## Trademarks

Logbook of The World and LoTW are trademarks of the ARRL; QRZ.com, eQSL.cc, Club Log, DCL and the
other names belong to their owners. Rapport360 is an independent project and is not affiliated
with, endorsed or sponsored by any of them. The names only say which services it works with.

## License

[Mozilla Public License 2.0](LICENSE). Country data © AD1C ([country-files.com](https://www.country-files.com/))
and the BNetzA call list ([bundesnetzagentur.de](https://www.bundesnetzagentur.de/)) are downloaded
at runtime, not shipped. The world map is from [Natural Earth](https://www.naturalearthdata.com/)
(public domain) via world-atlas.
