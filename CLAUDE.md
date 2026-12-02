# Rapport360: notes for Claude

Amateur radio logbook with Rufzeichen-360 (everything known about the other station). Rust,
Tauri 2, Svelte 5; MPL-2.0, public at github.com/TechnikWeber/Rapport360. The maintainer is
DL4PW.

## Working rules

- Talk to the maintainer in German. Everything in the repository is English: README, docs, code
  comments, commit messages, release notes. No `README.de.md`.
- The app speaks German and English, following the system language, switchable in the settings.
  Every new text gets both languages in `ui/src/lib/i18n.svelte.ts`; the command line follows
  `LANG` (`RAPPORT360_LANG=de|en` decides instead).
- Commit and push after every finished change, so GitHub always matches the local tree.
- Commit messages are plain: no AI co-author lines, no session links. The repository has a local
  identity (TechnikWeber, noreply address); leave it as it is.
- Before each commit: `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo test --workspace --exclude rapport360-app`; after front-end changes also `pnpm check`
  and `pnpm build` in `ui/`.
- For now (since 2026-12-02) build and present locally: after a change, build the app on this
  machine and open it on the maintainer's desktop (normally `pnpm tauri dev`; a release build
  with `pnpm tauri build --no-bundle` only when it matters, e.g. performance or packaging), instead of tagging releases and waiting for
  GitHub's builds. Commit and push still; release only when the maintainer asks.
- README images show the German UI, made from the mock backend with `pnpm screenshots`; look at
  them before committing. Never real people's data in images or docs.

## Product principles

Decided with the maintainer; adjust details, not the direction:

- Minimal by default: the logging screen is the callsign field and the facts about the other
  station; everything else on demand. Reports, time, band and mode are prefilled.
- Offline first: logging never waits for the network; lookups and uploads catch up later. No
  server, no account; sync between devices strictly optional.
- Robust: never lose a QSO (journal, undo, daily backups, tolerant ADIF import that reports
  what it repaired); uploads count only when the service accepted them.
- Accessible: keyboard first, labels and live announcements, high contrast, phone width.
- Germany and Europe first: DOK, DCL, BNetzA, EDI, WWFF.
- The remote shack is a separate project later, talking to Rapport360 through its API.

## Layout

| Path | What |
|---|---|
| `crates/rapport360-adif` | ADIF 3.1.8 reader and writer (tolerant) |
| `crates/rapport360-core` | QSO model, bands, modes, prefilled reports, validation, station profiles |
| `crates/rapport360-geo` | Maidenhead, distance, bearing, great circles |
| `crates/rapport360-dxcc` | DXCC and zones from the AD1C country file |
| `crates/rapport360-store` | SQLite log: journal, undo, duplicates, backups, upload queue |
| `crates/rapport360-lookup` | Rufzeichen-360 engine and sources; BNetzA list (`bnetza.rs`); the suggestion index (`calls.rs`) |
| `crates/rapport360-upload` | LoTW (TQSL), eQSL, QRZ.com, Club Log, DCL |
| `crates/rapport360-rig` | Hamlib `rigctld`, flrig, the reconnecting poller, WSJT-X/JTDX UDP |
| `crates/rapport360-timeguard` | Clock check (SNTP) and fixes per system |
| `crates/rapport360-service` | The application core (`Core`) shared by the window and the network page (`http.rs`, allow-listed commands) |
| `crates/rapport360-cli` | `rapport360` command line |
| `src-tauri` | Desktop app: thin Tauri commands over `Core`; keychain access |
| `ui` | Front end: Vite, TypeScript, Svelte 5, own CSS; `src/lib/mock.ts` is the browser stand-in for the Rust side, keep it in step with new commands |
| `docs` | Roadmap, comparison with other loggers, issue analysis, concept, README images |

## Development environment

- Everything builds in the Fedora toolbox `rapport360-dev` (Rust, Node 22, pnpm, WebKitGTK, TQSL,
  Hamlib, headless Chromium, Xvfb, xdotool, ImageMagick):
  `toolbox run -c rapport360-dev bash -lc 'cd ~/Projekte/rapport360 && …' </dev/null`. Keep the
  `</dev/null`, or a command can wait on stdin forever.
- Never show a test window on the maintainer's desktop. For the real app, use Xvfb:
  `unset WAYLAND_DISPLAY; export GDK_BACKEND=x11 DISPLAY=:96`, throw-away `XDG_DATA_HOME`,
  `XDG_CONFIG_HOME` and `XDG_CACHE_HOME`, `DBUS_SESSION_BUS_ADDRESS=unix:path=/nonexistent` (no
  keychain prompts), `xdotool` to type, `import -window root` for screenshots. A debug build
  loads the dev server (`pnpm dev` on port 5173): start it first.
- Data: `~/.local/share/rapport360` (log, backups, `lists/`); the web view keeps its storage under
  the identifier `io.github.technikweber.rapport360`.
- The workspace declares Rust 1.85, so Cargo's resolver picks the newest crates that build with
  it (Tauri 2.11 for now). `tauri build` refuses npm packages of Tauri with another minor version
  than the crates: `@tauri-apps/api` and the plugins are pinned with `~` in `ui/package.json`.
  Update both sides together.

## Status

Progress and next steps are the checkboxes in [docs/ROADMAP.md](docs/ROADMAP.md); keep them up
to date. The uploads follow the services' documentation and have not been tried with real
accounts; Club Log needs an application API key (for now each user enters one). Rig control is
tested against Hamlib's simulated radio (`cargo test -p rapport360-rig -- --ignored`), not yet a
real radio.

## Releases

Bump the version in `Cargo.toml`, `ui/package.json` and `src-tauri/tauri.conf.json` (0.x: minor
for features), add the `CHANGELOG.md` section (`## X.Y.Z – YYYY-MM-DD`, one line, bold-lead
bullets), run `pnpm screenshots`, commit, then tag `vX.Y.Z` and push the tag:
`.github/workflows/release.yml` builds the desktop app (`Rapport360-Desktop-…` AppImage with
update information and `.zsync`, `rapport360-desktop` deb and rpm for x86_64 and aarch64 that also
install the `rapport360` command, Windows setup exe and msi, universal dmg) and the command line on
its own (`rapport360-cli-…`: Linux tar.gz for x86_64 and aarch64, Windows exe for x86_64 and arm64,
macOS universal tar.gz), then publishes the release with a download table in its notes. Check the
published files afterwards. Never rename the desktop AppImage: installed copies look for
`Rapport360-Desktop-*-x86_64.AppImage.zsync`. Only versions with a suffix (`-rc.1`) are
pre-releases: the newest release must be GitHub's "latest". Started by hand, the workflow only
builds.

## Commands

```sh
cargo test --workspace --exclude rapport360-app
cargo run -p rapport360-cli -- lookup DL1ABC
cargo run -p rapport360-cli -- suggest DL4P          # after `bnetza`
cargo test -p rapport360-rig -- --ignored            # against Hamlib's simulated radio
cargo test -p rapport360-timeguard -- --ignored      # real NTP servers

# Front end (in ui/, after pnpm install)
pnpm dev               # browser with the mock backend
pnpm tauri dev         # the window, with live reload
pnpm tauri build       # packages for this system (`pnpm tauri build --bundles appimage`)
pnpm check && pnpm build
pnpm screenshots       # README images into docs/images (headless Chromium, mock, German)
```

URL states for the mock: `?call=DL1ABC` (a looked-up station), `?suggest=DL1AB` (the suggestion
list), `?setup` (first start), `?edit` (QSO editor, with `#book`), `?section=uploads-section` or
`radio-section` (with `#settings`), `?lang=de|en`, `?theme=dark|light|contrast`; the hash picks
the screen: `#log`, `#map`, `#book`, `#settings`.
