# What we learned from ~1,000 logger issues

In December 2026 we read the most commented and most up-voted GitHub issues (about 100 + 100 per
project, ~1,000 unique) of **QLog, CQRLOG, KLog, Wavelog, Cloudlog and not1mm**, plus the most
discussed **Hamlib** issues and public reviews of closed-source loggers. Issue numbers below refer
to each project's tracker. A rough keyword count over the titles (a title can count in several
groups):

| Area | ≈ titles | Typical examples |
|---|---:|---|
| Usability | 177 | window layout lost after restart (QLog #418, not1mm #195); RST reverts to 59 (QLog #261); **Esc in a delete dialog deletes QSOs** (CQRLOG #364); no HiDPI (CQRLOG #178) |
| Upload / QSL services | 156 | LoTW certificate import fails (Wavelog #3231); QSOs marked "sent" although LoTW rejected them (Wavelog #627); cryptic "error 201"/"#99" (KLog #359, #784); repeated keychain prompts (QLog #975) |
| Rig control (CAT) | 121 | split/VFO-B (QLog #799), TCI/Thetis (QLog #327), logger and WSJT-X fighting over VFOs (KLog #493) |
| Installation / crashes | 110 | broken MariaDB dependency (CQRLOG #555, #592), AppImage does not start (CQRLOG #110), cron jobs not running (Wavelog #2208), "please provide a Flatpak" (not1mm #604) |
| Import / export | 79 | HRD import fails (CQRLOG #597), wrong field mapping (QLog #455), station locator ignored on import (CQRLOG #373), auto-create locations on import (Wavelog #788, 14 👍) |
| DXCC / awards | 76 | award counts disagree (Wavelog #2078, #3789), missing DXCC (QLog #1000), zones from locator (Wavelog #913) |

**Conclusion:** most pain is not missing features but the hard basics. A logger that gets
rig control, uploads, installation and imports *reliably* right is already better than most.

## How Rapport360 answers

| Problem | Rapport360 |
|---|---|
| Data loss by accident | Soft delete + journal + **undo for every change**; Esc never deletes; daily automatic backups (`VACUUM INTO`, 14 generations) |
| Broken imports | Tolerant ADIF reader: UTF-8 *and* Windows-1252, byte- *and* character-counted lengths, missing `<EOR>`, duplicate fields, junk between fields — every repair is reported; unknown fields are preserved losslessly |
| UTC vs. local time mistakes (Wavelog #1233, #2500) | Times are always UTC, the UI shows a UTC clock; manual time entry is explicit |
| Slashed zero `Ø` in callsigns (Wavelog #2501) | normalised to `0` on input |
| Database server problems | No server: one SQLite file in WAL mode |
| Upload status lies | Planned upload queue: a QSO is "sent" only after the service confirmed it; clear error messages |
| Keychain nagging (QLog #975) | Credentials are read once per session and cached |
| Clock problems for FT8 | Clock guard with PTB servers and one-click fix for Linux/macOS/Windows |
| Self-hosting effort (Wavelog/Cloudlog) | Desktop app with an optional LAN page — no server to administer |
| Rig control conflicts | Planned CAT hub: Rapport360 owns the rig and shares it with WSJT-X & co. via rigctld/flrig/TCI-compatible interfaces |
| Award numbers you cannot explain | Planned explainable award engine ("why does this QSO (not) count?") |
| Overloaded UIs | Minimal by default, progressive disclosure, workspaces planned |
| Accessibility | Labels, live regions, keyboard-first, high contrast from the start |

## Wishes we heard often

POTA/WWFF fields and logging (KLog #383, Cloudlog #1623), Fast Log Entry (Wavelog #2366),
QSL card images and email QSLs (Cloudlog #343, #346, #1424), DARC QSL shop / DCL (Wavelog #345),
CW club memberships (Wavelog #2326, QLog #60), band plan per region (KLog #636), alerts for
unconfirmed entities (QLog #913), common log for several operators (Cloudlog #1659),
satellite QSOs (QLog #291), Markdown notes (Wavelog #936), antennas per location (Wavelog #530).
They are on the [roadmap](../ROADMAP.md).
