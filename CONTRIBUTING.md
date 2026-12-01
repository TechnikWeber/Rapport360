# Contributing to Rapport360

Thank you for helping! Bug reports, ideas, translations and code are all welcome.
Issues may be written in **German or English**.

## Ground rules

- **Never lose user data.** Changes to the database go through migrations (append-only,
  `crates/rapport360-store/src/schema.rs`) and the change journal.
- **Minimal by default.** New UI must not add clutter to the logging screen; prefer
  progressive disclosure.
- **Accessible.** Every control needs a label, keyboard operation and visible focus;
  check with a screen reader when you can.
- **Offline-first.** Every feature must degrade gracefully without network.
- **Tests.** Pure logic lives in the Rust crates and has unit tests; run `cargo test` before a PR.

## Building

Requirements: Rust stable (≥ 1.85), Node.js ≥ 22, pnpm, and the
[Tauri prerequisites](https://v2.tauri.app/start/prerequisites/).

```bash
cargo test                          # all crates except the Tauri shell
cargo clippy --workspace --exclude rapport360-app
cd ui && pnpm install
pnpm check                          # Svelte/TypeScript type check
pnpm dev                            # UI in the browser with a mock backend
pnpm tauri dev                      # full desktop app
```

### Fedora toolbox (keeps your system clean)

```bash
toolbox create rapport360-dev
toolbox run -c rapport360-dev sudo dnf install -y gcc gcc-c++ make git rust cargo rustfmt clippy \
  webkit2gtk4.1-devel openssl-devel libappindicator-gtk3-devel librsvg2-devel libxdo-devel \
  sqlite-devel systemd-devel alsa-lib-devel nodejs npm
toolbox run -c rapport360-dev sudo npm install -g pnpm
toolbox enter rapport360-dev        # then build as above
```

If the app window stays blank on Linux with NVIDIA graphics, start it with
`WEBKIT_DISABLE_DMABUF_RENDERER=1` (a known WebKitGTK issue).

## Live tests

Some tests talk to real services or NTP servers and are ignored by default:

```bash
cargo test -p rapport360-timeguard -- --ignored --nocapture
cargo test -p rapport360-lookup -- --ignored --nocapture
RAPPORT360_CTY_CSV=/path/to/cty.csv cargo test -p rapport360-dxcc -- --ignored
```

## Commit style

Short imperative subject line, body explaining *why*. One topic per pull request.

## Licence

By contributing you agree that your contribution is licensed under the
[MPL-2.0](LICENSE).
