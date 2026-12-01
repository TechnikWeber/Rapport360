# Roadmap

Priorities follow two rules: *robust basics before new features* and *minimal by default*.

## 0.1: foundation (December 2026)

- [x] ADIF 3.1.8 reader and writer (tolerant, lossless), QSO model, prefilled reports, band-plan mode suggestion
- [x] SQLite log with journal, undo, duplicate detection, daily backups
- [x] Rufzeichen-360: QRZ.com, HamQTH, POTA, PSK Reporter, LoTW, eQSL AG, country file; shared history; neighbours, DOK and heard-by
- [x] Offline world map with great-circle view and timeline player
- [x] Clock guard with fixes for Linux, macOS and Windows
- [x] LAN logging page with QR code
- [x] Desktop app (Tauri), command line, German and English

## 0.2: daily driver (December 2026)

- [x] Upload centre with an outage-tolerant queue: LoTW (signed by TQSL), eQSL, QRZ.com, Club Log, DCL
- [x] LoTW confirmations downloaded and matched to the QSOs
- [x] BNetzA call list, offline, checked weekly
- [x] Callsign suggestions while typing, from the log, the BNetzA list and the LoTW and eQSL users
- [x] Edit QSOs, with undo
- [x] First start: callsign or SWL, locator suggestions, DOK
- [x] Rig control via Hamlib (`rigctld`) and flrig; WSJT-X and JTDX over UDP
- [x] Packages: AppImage with updates through Gear Lever, deb and rpm (x86_64, aarch64), Windows setup and msi, macOS universal dmg, the command line for every system
- [ ] Try the uploads with real accounts; an application key for Club Log, so nobody has to ask for one
- [ ] Try rig control on real radios (so far Hamlib's simulated radio)
- [ ] Confirmations from eQSL, QRZ.com and the DCL; uploads to HRDLog and Wavelog
- [ ] Station profiles in the app (home, portable, club station, training operation)
- [ ] Logbook search with filters (band, mode, date, QSL status)
- [ ] DX cluster and RBN with "needed" highlighting
- [ ] Flatpak, winget, Homebrew; signed builds for Windows and macOS

## 0.3: Europe and awards

- [ ] Explainable award engine: DXCC, WAZ, WAE, WPX, IOTA, VUCC, DOK/DLD, POTA/SOTA/WWFF, CW clubs
- [ ] Licence-class and band-plan guard (N/E/A, IARU Region 1)
- [ ] EDI and Cabrillo export, DARC contests, light contest mode
- [ ] Fast Log Entry (FLE) syntax and paper-log photo import
- [ ] QSL cards: scan and recognise (input), design, print, labels and e-mail (output), DARC bureau sorting

## 0.4: everywhere

- [ ] Android and iOS apps (same core), offline maps, GPS locator, POTA/SOTA/WWFF portable mode with self-spotting
- [ ] Optional multi-device sync (folder, self-hosted relay, direct), conflict-free at QSO level
- [ ] Live multi-operator logging (field day, club station)

## Later, ideas

- [ ] "Can I work this?" score for spots (needs, reception near your QTH, propagation)
- [ ] Award navigator (shortest path to the next award, best QSL route)
- [ ] Antenna lab (A/B comparisons with RBN, WSPR and PSK Reporter statistics)
- [ ] Propagation widget (solar data, MUF maps, band outlook)
- [ ] Local speech and CW assistant (suggests call, name, report; never logs on its own), QSO audio recordings
- [ ] Mutual contacts from public sources and opt-in sharing
- [ ] Automations (MQTT, Home Assistant), plugin API
- [ ] Remote shack as a separate project, connected through Rapport360's API
