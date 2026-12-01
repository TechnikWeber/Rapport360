# Rapport360 compared with other logbooks

*Last reviewed: December 2026. Corrections welcome — please open an issue.*

Every program listed here is the result of years of volunteer or commercial work, and many are
excellent at what they focus on. This page is not a ranking; it explains where Rapport360 takes a
different path, so you can choose what fits you. Where another program is the better choice, we
say so.

## Desktop loggers

### Log4OM 2
*Windows · free · very feature-rich (CAT, cluster, awards, LoTW/eQSL/QRZ/ClubLog sync).*
**Rapport360 differs:** native on Linux and macOS as well as Windows; a deliberately minimal
logging screen where details (timeline, connections, extra fields) appear on demand instead of
many panels at once; open source.

### DXLab Suite (DXKeeper, Commander, SpotCollector …)
*Windows · free · a set of cooperating applications, very powerful for DXCC chasers.*
**Rapport360 differs:** one integrated application with one database instead of several programs
that must be configured to work together; cross-platform; modern accessible UI.

### Ham Radio Deluxe (HRD Logbook)
*Windows · commercial (perpetual licence, optional paid support renewal) · logbook plus rig
control, digital modes and satellite tracking.*
**Rapport360 differs:** free and open source; local-first with no vendor account; cross-platform.

### N1MM Logger+
*Windows · free · the de-facto standard for contesting.*
**Rapport360 differs:** focuses on everyday, DX and portable logging. Cabrillo/EDI export and a
light contest mode are planned, but for serious contest operation N1MM Logger+ (or not1mm on Linux)
remains the better tool — Rapport360 will import those logs.

### UcxLog (DL7UCX)
*Windows · free · widely used in Germany, with contest support and DOK handling.*
**Rapport360 differs:** cross-platform including Linux and macOS, an accessible modern UI,
Rufzeichen-360° with activity timeline, built-in LAN logging page for phones.

### HAM Office (ARCOMM, Berlin)
*Windows and iOS companion · commercial · German logbook with maps, cluster and awards.*
**Rapport360 differs:** free and open source; offline-first on every platform.

### QLog
*Linux, Windows, macOS · GPL-3.0 · modern Qt logger with rig/rotator control, cluster, WSJT-X
integration and online services.* An excellent project — we learned a lot from its issue tracker.
**Rapport360 differs:** Rufzeichen-360° (merged profile, chronological activity from many
sources, shared history, connections via neighbours/DOK/heard-by); tolerant ADIF import that
reports every repair; clock guard that can *fix* the clock; LAN logging page; mobile apps planned
with the same core.

### CQRLOG
*Linux · GPL-2.0 · long-standing, feature-rich, uses MariaDB/MySQL.*
**Rapport360 differs:** no database server to install or repair (a single SQLite file), HiDPI
support, packages for all platforms.

### KLog
*Linux, Windows, macOS · GPL-3.0 · Qt-based multiplatform logger.*
**Rapport360 differs:** as with QLog, plus a deliberately reduced interface and progressive
disclosure.

### MacLoggerDX · RUMlogNG (DL2RUM) · SkookumLogger
*macOS only (RUMlogNG also on iPhone/iPad) · mature Mac-native loggers.*
**Rapport360 differs:** the same logbook and UI on Linux, Windows and macOS (and later mobile).

## Web and cloud logbooks

### Wavelog · Cloudlog
*Web applications (PHP/MySQL) · MIT · self-hosted; Wavelog is very active, with a European team
and DCL upload.*
**Rapport360 differs:** nothing to host — install, start, log. Works without internet. Native
desktop capabilities (clock fix, file dialogs, rig control planned). If you want access from
other devices, switch on the built-in LAN page instead of running a server. Uploading to Wavelog
is planned for people who use both.

### QRZ.com Logbook · World Radio League · HRDLog.net · ClubLog
*Online services; some with paid tiers.*
**Rapport360 differs:** your log lives on your computer; services are optional upload targets, not
the place your data depends on.

## Mobile and portable

### Ham2K PoLo
*iOS/Android · MPL-2.0 · award-winning portable logger for POTA, SOTA, WWFF and more, with an
optional paid sync service.* If you mainly operate portable from a phone today, PoLo is a great
choice.
**Rapport360 differs:** desktop depth (Rufzeichen-360°, map, imports, clock guard) and — planned —
the same core on mobile with optional device sync; German/European specifics (DOK, DCL, EDI).

### HAMRS / HAMRS Pro
*Cross-platform · portable/POTA focused · Pro features as paid tier.*
**Rapport360 differs:** open source; full desktop logbook; Rufzeichen-360°.

### CloudLogOffline
*iOS/Android · companion app that logs offline and syncs to Cloudlog/Wavelog.*
**Rapport360 differs:** no server behind it is needed.

## Contest specialists

**not1mm** (Linux/macOS, GPL-3.0), **Tucnak** (VHF/UHF contests, EDI), **Win-Test**, **DXLog.net**,
**SD (EI5DI)**, **TLF** — tools built for contests. Rapport360 is complementary: use them in the
contest, import the ADIF afterwards. EDI export for DARC VHF contests is on our roadmap.

## Callbooks and lookup services

**QRZ.com**, **HamQTH**, **QRZCQ**, **HamCall** answer "who is this?". **HamAlert**, **DXHeat**,
**PSK Reporter** and the **Reverse Beacon Network** answer "who is on the air?".
**Rapport360 combines** them: one profile, one chronological activity timeline, your shared
history and connections — and it keeps working offline with cached data.

## Companion tools

**GridTracker**, **JTAlert**, **WSJT-X**, **fldigi**, **flrig**, **Hamlib** — Rapport360 will
integrate rather than replace them (WSJT-X UDP, Hamlib/flrig/TCI rig control).
