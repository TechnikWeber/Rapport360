# Changelog

## 0.3.0 – 2026-12-02

Logging that knows what is new, station profiles for clubs and training, upload states per QSO, and a command palette.

- **Logging form:** the UTC clock above the reports (a click turns it into a time field); band and mode preselect a frequency from the IARU band plan with two alternatives; modes grouped and coloured (voice, CW, digital, digital voice), SSB with a USB/LSB switch set by band; a quick Enter keeps name and QTH (from the log and the BNetzA list); rows of the list open the editor, Ctrl+E opens the last QSO.
- **New-one hints:** new country, a country new on this band or kind of mode, new DOK, new locator square on VHF and up, first QSO in a mode.
- **Notes per callsign,** shown with every lookup.
- **Command palette (Ctrl+K)** for everything without a button of its own.
- **Status marks per QSO** like a messenger: saved, at every service, confirmed, rejected, changed after the upload. Corrections are uploaded again (QRZ.com replaces).
- **ADIF import keeps upload and confirmation states** and merges them into QSOs already in the log; a report per service uploads the missing ones.
- **Station profiles** switched in the header: home, portable, club station (operator field), training operation (trainee field); licence class A, E or N with warnings about band and power (AFuV annex 1).
- **Map:** Europe and own-country views with finer coastlines; the great-circle view is a toggle of its own.
- **Sources:** PSK Reporter at most every five minutes as its operator asks; WWFF spots; the last APRS position from aprs.fi with your own key.
- **Modes:** FT2, FST4, JTTY, VARA HF/FM, FreeDATA, SCAMP and M17 (ADIF 3.1.8).
- **Fixes:** the name of the previous station no longer stays in the form; the AppImage draws with the CPU, as its WebKit crashed with current Mesa; the map fits the window.

## 0.2.0 – 2026-12-01

Uploads, rig control and WSJT-X, the BNetzA list with suggestions while typing, editing QSOs, a
first start, and packages for every system.

- **Upload centre:** LoTW (signed by TQSL with your certificate and station location), eQSL, the
  QRZ.com Logbook, Club Log and the DARC Community Logbook (DCL, connected through your DARC
  account in the browser). New QSOs wait in a queue that survives outages and being offline: the
  next try after 1, 5 and 15 minutes, then after 1, 3 and 12 hours. A QSO counts as uploaded only
  when the service has accepted it; rejected QSOs are listed with the reason. Older QSOs are
  queued with one click, LoTW confirmations are downloaded and matched to your QSOs. Passwords
  and keys stay in the system's keychain.
- **Rig control:** Hamlib's `rigctld` (Rapport360 starts it for your radio if you like, with the
  model list of the installed Hamlib) or flrig; reconnects by itself. The logging form follows
  the radio's frequency and mode; a frequency typed by hand counts for that QSO. A pill at the top
  shows the frequency.
- **WSJT-X and JTDX:** QSOs logged there are taken over once, also over multicast; the station
  being worked is looked up while the form is empty.
- **BNetzA call list:** downloaded on request (offered at the first start for German callsigns),
  read from the PDF and kept as a table; names, QTHs and licence classes work offline; a new list
  is looked for every week.
- **Suggestions while typing:** from the second character, from your log, the BNetzA list and
  the LoTW and eQSL users, stations you worked first. Tab takes the suggestion, the arrow keys
  choose another. The index lives in memory and answers in well under a millisecond.
- **Edit QSOs:** a click on the callsign in the logbook opens every field, date and times in UTC
  and the QSL status per service; edits can be undone like everything else.
- **First start:** your callsign or SWL, the locator suggested from your BNetzA address, a
  callbook, a place search (OpenStreetMap) or roughly from the internet connection, and the DOK.
  Everything can be changed later.
- **Packages:** AppImage (with update information for Gear Lever), deb and rpm for x86_64 and
  aarch64 (with the `rapport360` command), Windows setup and msi, a universal dmg for macOS, and
  the command line on its own for every system.
- **Command line:** `bnetza` and `suggest`; the output follows the system language (German or
  English).

## 0.1.0 – 2026-12-01

The foundation; not released as packages.

- **Logging** with prefilled reports, band-plan mode suggestions, duplicate warnings and undo.
- **Rufzeichen-360:** QRZ.com, HamQTH, POTA, PSK Reporter, LoTW, eQSL AG and the country file,
  merged; shared history; neighbours, DOK and heard-by.
- **World map,** offline, with great-circle view and timeline.
- **Clock guard** with fixes for Linux, macOS and Windows.
- **Logging page for the local network,** reached with a QR code.
- **ADIF 3.1.8,** a tolerant reader and writer; the SQLite log with journal, undo and daily
  backups.
- The desktop app (Tauri) and the command line, in English and German.
