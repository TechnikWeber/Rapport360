# Rapport360 — concept

## Guiding principles

1. **Logging first, information about the other operator second — everything else on demand.**
   The main screen is a callsign field, prefilled reports and a card about the station. Maps,
   timelines, statistics and integrations exist, but never crowd the logging screen.
2. **Offline-first.** The local log is the source of truth. Without connection Rapport360 logs
   locally; lookups use cached data (marked as such); uploads and sync happen later.
3. **Optional, never required.** Accounts (QRZ.com, HamQTH, LoTW …), multi-device sync, the LAN
   page and every integration are opt-in. A single PC without any account is a first-class setup.
4. **Robust and honest.** Never lose data, never claim success that did not happen, always say
   where a piece of information comes from and how old it is.
5. **Accessible.** Keyboard-first, screen-reader friendly, high contrast, scalable, reduced motion.
6. **Germany and Europe first, world-ready.** German and English UI, DOK/DLD, DCL, BNetzA, EDI,
   WWFF, DARC QSL bureau, licence classes N/E/A.

## Rufzeichen-360°

One profile per callsign, merged from all sources, each field with its source:

- **Identity:** QRZ.com, HamQTH (accounts optional), POTA profile, BNetzA list (planned),
  AD1C country file (country, DXCC, zones, continent, approximate position).
- **Confirmation readiness:** LoTW user and date of last upload, eQSL AG, paper/QSL via.
- **Activity timeline:** POTA activations and log uploads, PSK Reporter receptions, LoTW uploads,
  QSOs with you — merged chronologically. The card shows only *"last active …"*; *"more"* opens
  the last three entries, *"show all"* the full list.
- **Shared history:** number of QSOs, first/last date, band/mode slots, the last QSOs with notes.
- **Connections** (the "friends of friends" idea, privacy-respecting):
  - *neighbours* — stations you worked within 30 km of this station ("you also worked DL4XX from
    JN48KG, 3 km away"),
  - *same club* — stations with the same DOK,
  - *heard by people you know* — PSK Reporter receivers who are in your log,
  - *planned:* mutual contacts from public sources (published contest logs, POTA/SOTA logs where
    public) and, strictly opt-in, from other Rapport360 users who choose to share.
- **Path:** distance, short/long path, beam heading, local time.

## Map and timeline

Offline world map (Natural Earth; no tile server), two views:
*world* (Natural Earth projection) and *great circle from my QTH* (azimuthal equidistant — the
radio amateur's map: straight lines are beam headings, rings are distances). Optional layers:
stations, great-circle paths, distance labels, Maidenhead fields. A timeline slider and player
replays your log over time. Planned: filters by band/mode/period, heat map, "firsts" (new DXCC,
new DOK), the selected station's path from the logging screen, grey line.

## Propagation (optional, planned)

Solar data (N0NBH/NOAA), MUF/foF2 maps (KC2G), and evidence from PSK Reporter / RBN near your
QTH turned into a simple band outlook ("20 m open to North America, 40 m to Europe"), shown as a
small optional widget — never in the way.

## Clock guard

Checks the clock at start and every 15 minutes against the PTB servers (Germany's national time)
and pools. Green/yellow/red in the header. One click runs the right fix for the system —
chrony/timesyncd/ntpd via polkit on Linux, `sntp` on macOS, `w32tm` with UAC on Windows (with an
optional precise mode using the PTB servers). Rapport360 never sees the password.

## Sync and LAN

- **Single PC:** nothing to configure.
- **LAN page (v0.1):** one switch shares a logging page in the local network; a QR code with a
  random key opens it on a phone. Only logging commands are exposed.
- **Multi-device sync (planned):** QSO-level, conflict-free merge based on the change journal that
  every database already keeps; via a folder (Syncthing/Nextcloud), a self-hosted relay, or
  directly between devices. Always optional.

## QSL cards

- **Input (planned):** scan or photograph received cards; recognise call, date, time, band and mode;
  match to the QSO; store front/back images; mark as received.
- **Output (planned):** design cards from templates, print on card stock or labels
  (e.g. Avery Zweckform), sort for the DARC bureau, send as image by e-mail, export PDF.

## Services (planned beyond v0.1)

Upload/download with status per QSO and an outage-tolerant queue: LoTW (TQSL signing without a
separate window), eQSL, QRZ.com Logbook, ClubLog, HRDLog, DCL, Wavelog/Cloudlog, HamQTH, POTA,
SOTA, WWFF. DX cluster and RBN, WSJT-X/JTDX UDP, Hamlib/flrig/TCI rig control, rotators.

## Remote shack (separate project)

A slim, separate project for remote station control (multiple rigs and devices, audio,
PTT, rotators) that talks to Rapport360 through its API, so people can use it on its own.

## Architecture

```
            ┌───────── UI (Svelte 5, TypeScript) ──────────┐
            │  Tauri app  │  LAN page (browser)  │  mock   │
            └──────┬───────────────┬───────────────────────┘
          invoke   │               │  HTTP + key
            ┌──────▼───────────────▼──────┐
            │   rapport360-service (Core) │  one implementation of every command
            └──┬────────┬────────┬────────┘
     store ◄───┘  lookup│   timeguard
   (SQLite,      (sources,     (SNTP, OS fixes)
    journal)      cache)
        ▲            ▲
   core · adif · geo · dxcc   (pure, no I/O, fully tested)
```

All logic lives in Rust crates that are pure where possible and tested in isolation; the UI only
displays and asks. The same core will run in the mobile apps and in a headless server.
