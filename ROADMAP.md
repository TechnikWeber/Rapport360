# Roadmap

Priorities follow two rules: *robust basics before new features* and *minimal by default*.

## v0.1 — foundation ✅ (December 2026)

- ADIF 3.1.8 reader/writer (tolerant, lossless), QSO model, prefilled reports, band-plan mode suggestion
- SQLite log with journal, undo, duplicate detection, daily backups
- Rufzeichen-360°: QRZ.com, HamQTH, POTA, PSK Reporter, LoTW, eQSL AG, country file; shared history; neighbours / DOK / heard-by
- Offline world map with great-circle view and timeline player
- Clock guard with fixes for Linux, macOS and Windows
- LAN logging page with QR code
- Desktop app (Tauri), CLI, German and English

## v0.2 — daily driver

- [ ] Station profiles UI (home, portable, club station, training operation)
- [ ] Edit QSOs, search and filters in the logbook
- [ ] Upload centre with outage-tolerant queue: LoTW (incl. TQSL signing), eQSL, QRZ.com, ClubLog, DCL, HRDLog, Wavelog
- [ ] Confirmation downloads (LoTW, eQSL, QRZ, DCL) and QSL status per QSO
- [ ] BNetzA call list (offline index, respecting opt-outs)
- [ ] Rig control via Hamlib (rigctld) and flrig; WSJT-X/JTDX UDP
- [ ] DX cluster and RBN with "needed" highlighting
- [ ] Packages: Flatpak, AppImage, .deb/.rpm, MSI/winget, dmg/Homebrew; signed auto-update

## v0.3 — Europe & awards

- [ ] Explainable award engine: DXCC, WAZ, WAE, WPX, IOTA, VUCC, DOK/DLD, POTA/SOTA/WWFF, CW clubs
- [ ] Licence-class and band-plan guard (N/E/A, IARU R1)
- [ ] EDI and Cabrillo export, DARC contests, light contest mode
- [ ] Fast Log Entry (FLE) syntax and paper-log photo import
- [ ] QSL cards: scan/recognise (input), design/print/labels/e-mail (output), DARC bureau sorting

## v0.4 — everywhere

- [ ] Android and iOS apps (same core), offline maps, GPS locator, POTA/SOTA/WWFF portable mode with self-spotting
- [ ] Optional multi-device sync (folder, self-hosted relay, direct), conflict-free at QSO level
- [ ] Live multi-operator logging (field day, club station)

## Later / ideas

- [ ] "Can I work this?" score for spots (needs + reception evidence near your QTH + propagation)
- [ ] Award navigator (shortest path to the next award, best QSL route)
- [ ] Antenna lab (A/B comparisons with RBN/WSPR/PSK Reporter statistics)
- [ ] Propagation widget (solar data, MUF maps, band outlook)
- [ ] Local speech/CW assistant (suggests call/name/report, never logs on its own), QSO audio recordings
- [ ] Mutual contacts from public sources and opt-in sharing
- [ ] Automations (MQTT/Home Assistant), plugin API
- [ ] Remote shack as separate project with API integration
