<p align="center">
  <img src="ui/public/logo.svg" width="96" alt="Rapport360 Logo">
</p>

<h1 align="center">Rapport360</h1>

<p align="center">
  <b>Das ruhige, offline-fähige Amateurfunk-Logbuch – mit allem über den OM auf einen Blick.</b><br>
  Linux · Windows · macOS · (Android/iOS geplant) · Open Source (MPL-2.0)
</p>

<p align="center">
  🇬🇧 <a href="README.md">English version</a> ·
  <a href="docs/concept.md">Konzept</a> ·
  <a href="docs/comparison.md">Vergleich</a> ·
  <a href="docs/issue-analysis.md">Was wir aus 1.000 Issues gelernt haben</a> ·
  <a href="ROADMAP.md">Fahrplan</a>
</p>

> **Status: frühe Entwicklung (v0.1).** Der Kern (ADIF, Logdatenbank, Rufzeichen-Abfrage,
> Uhrzeitwächter, Kommandozeile) funktioniert und ist getestet; die Desktop-App ist für das
> tägliche Loggen nutzbar. Ecken und Kanten sind zu erwarten.

![Logging-Bildschirm mit Rufzeichen-360-Karte](docs/screenshots/log.png)

## Warum noch ein Logbuch?

Die meisten Logbücher sind entweder mächtig, aber überladen (und nur für Windows),
Web-Anwendungen, die einen Server brauchen, oder einfache Handy-Apps ohne Tiefe. Wir haben rund
1.000 der meistdiskutierten Issues quelloffener Logger ausgewertet
([Analyse](docs/issue-analysis.md)). Der meiste Ärger entsteht nicht durch fehlende Funktionen,
sondern bei den harten Grundlagen: Rig-Steuerung, Uploads, Installation, Import, Datensicherheit.

Rapport360 hält ein paar Versprechen:

- **Minimalistisch.** Rufzeichen eintippen, Enter drücken. Zeit, Band, Betriebsart und Rapporte
  sind vorausgefüllt (`59`, `599` oder `-10 dB`, je nach Betriebsart). Details gibt es auf Wunsch.
- **Alles über den OM – „Rufzeichen-360°“.** Name, QTH, Locator, Entfernung und Beam-Richtung,
  die *letzte Aktivität* aus allen Quellen (POTA, LoTW, PSK Reporter, Callbooks …) als
  chronologischer Zeitstrahl, eure **gemeinsame Geschichte** und **Verbindungen**: Stationen in
  seiner Nähe, die du gearbeitet hast, Mitglieder desselben OV (DOK), Stationen aus deinem Log, die
  ihn kürzlich gehört haben.
- **Offline zuerst.** Ohne Internet wird einfach lokal geloggt; Abfragen zeigen zwischengespeicherte
  Daten (als solche markiert), Uploads warten in einer Warteschlange. Kein Konto, kein Abo.
- **Keine Server-Einrichtung.** Eine App, eine Datenbankdatei. Vom Handy aus loggen? *„Im Netzwerk
  loggen“* einschalten, QR-Code scannen – fertig.
- **Robust.** Toleranter ADIF-Import, der repariert und berichtet statt still Daten zu verlieren,
  Rückgängig für jede Änderung, tägliche automatische Sicherungen, Protokoll aller Änderungen.
- **Barrierefrei.** Tastatur zuerst, Beschriftungen und Ansagen für Screenreader, Hochkontrast,
  reduzierte Bewegung, funktioniert auf Handybreite.
- **Aus Europa, für Europa.** Deutsch und Englisch vom ersten Tag an; DOK/DLD, DCL, BNetzA, EDI und
  WWFF sind feste Bestandteile (siehe Fahrplan).

## Funktionen (v0.1)

| | |
|---|---|
| 📝 **Loggen** | Großes Rufzeichenfeld, vorausgefüllte Rapporte, Betriebsart-Vorschlag nach IARU-Region-1-Bandplan, Frequenz mit Komma (`14,074`) oder in kHz (`14074`), Duplikat-Hinweis, Rückgängig (Strg+Z) |
| 🔎 **Rufzeichen-360°** | QRZ.com, HamQTH (optionale Zugänge, im Schlüsselbund des Systems), POTA, PSK Reporter, LoTW-Aktivität, eQSL-AG-Liste, AD1C-Länderdatei – zusammengeführt, mit Quelle und Alter jedes Werts |
| 🗺️ **Weltkarte** | Offline-Karte (kein Kachelserver) mit Großkreislinien, Entfernungen, Locator-Feldern, Großkreisansicht ab deinem QTH und **Zeitstrahl zum Abspielen** |
| ⏱️ **Uhrzeitwächter** | Prüft die Uhr gegen PTB-/NTP-Server und korrigiert sie unter Linux (chrony, timesyncd, ntpd), macOS und Windows per Klick (Passwortabfrage des Systems) |
| 📶 **Loggen im Netzwerk** | Vom Handy/Tablet im selben Netz loggen, geschützt durch einen Schlüssel im QR-Code; nur Logging-Funktionen sind erreichbar |
| 📦 **ADIF 3.1.8** | Liest UTF-8 und Windows-1252, Längen in Bytes oder Zeichen, kaputte Dateien; schreibt ASCII-sicher (Umlaute umschrieben) oder UTF-8 |
| 💻 **Kommandozeile** | `rapport360 lookup DL1ABC`, `log`, `recent`, `import`, `export`, `undo`, `station`, `time --fix` |

![Weltkarte mit Großkreislinien](docs/screenshots/map.png)

## Rapport360 im Vergleich

Wir schätzen die Arbeit hinter jedem der folgenden Programme – viele sind hervorragend in dem,
worauf sie sich konzentrieren. So unterscheidet sich Rapport360
(ausführlich in [docs/comparison.md](docs/comparison.md)):

| Programm | Plattform / Modell | Rapport360 hebt sich ab durch … |
|---|---|---|
| **Log4OM 2** | Windows, kostenlos | native Versionen für Linux/macOS/Windows; minimalistische Oberfläche, Details auf Wunsch |
| **DXLab Suite** (DXKeeper …) | Windows, kostenlos, mehrere zusammenarbeitende Programme | eine integrierte App, keine Einrichtung mehrerer Programme |
| **Ham Radio Deluxe** | Windows, kommerziell | kostenlos, quelloffen, lokal zuerst |
| **N1MM Logger+** | Windows, kostenlos, Contest-Standard | Fokus auf Alltag und Portabel; Cabrillo/EDI-Export geplant – kein Ersatz für große Contests |
| **UcxLog** (DL7UCX) | Windows, kostenlos, in DL beliebt | plattformübergreifend, moderne barrierefreie Oberfläche, Rufzeichen-360, LAN-Seite |
| **HAM Office** (ARCOMM) | Windows/iOS, kommerziell | kostenlos und quelloffen |
| **QLog** | Linux/Windows/macOS, GPL-3.0 | Aktivitäts-Zeitstrahl und Verbindungen, LAN-Logging-Seite, toleranter Import mit Reparaturbericht, Uhrkorrektur, Mobil geplant |
| **CQRLOG** | Linux, GPL-2.0, MariaDB | kein Datenbankserver, eine Datei, HiDPI, plattformübergreifend |
| **KLog** | Linux/Windows/macOS, GPL-3.0 | wie bei QLog, dazu bewusst minimalistische Oberfläche |
| **MacLoggerDX, RUMlogNG, SkookumLogger** | nur macOS | plattformübergreifend, überall dasselbe Log |
| **Wavelog / Cloudlog** | Web, PHP/MySQL, selbst gehostet, MIT | kein Server nötig, funktioniert offline, native Desktop-Funktionen; Upload zu Wavelog geplant |
| **QRZ.com Logbook, World Radio League** | Cloud-Dienste | deine Daten bleiben auf deinem Rechner; Hochladen bleibt möglich |
| **Ham2K PoLo** | iOS/Android, MPL-2.0, hervorragend für POTA/SOTA | Desktop-Tiefe und dasselbe Log auf allen Geräten; DOK/DCL-Fokus |
| **HAMRS** | plattformübergreifend, portabel | quelloffen, Desktop-Tiefe, Rufzeichen-360 |
| **not1mm, Tucnak, Win-Test, DXLog.net** | Contest-Spezialisten | Ergänzung – für Contests nutzen, Logs importieren |
| **QRZ.com, HamQTH, QRZCQ, HamCall** | Callbooks | Rapport360 *verbindet* sie mit Aktivitäts- und Bestätigungsdaten |

## Loslegen (Entwicklung)

Voraussetzungen: Rust (stable, ≥ 1.85), Node.js ≥ 22 mit pnpm und die
[Tauri-Voraussetzungen](https://v2.tauri.app/start/prerequisites/) deines Systems.

```bash
cargo test                                   # Kernbibliotheken und Kommandozeile
cargo run -p rapport360-cli -- lookup DL1ABC
cd ui && pnpm install && pnpm tauri dev      # Desktop-App
cd ui && pnpm dev                            # nur Oberfläche, mit Test-Backend im Browser
```

Unter Fedora (auch Silverblue/Kinoite) oder um das System sauber zu halten: siehe
[CONTRIBUTING.md](CONTRIBUTING.md) für eine fertige Toolbox-Einrichtung.

Die Fernsteuerung der Station („Remote-Shack“) entsteht als eigenes, schlankeres Projekt, das über
die Schnittstelle mit Rapport360 zusammenarbeitet.

## Mitmachen

Fehlerberichte, Ideen und Pull-Requests sind willkommen – siehe [CONTRIBUTING.md](CONTRIBUTING.md).

## Lizenz

[Mozilla Public License 2.0](LICENSE). ADIF-Referenzdaten aus der
[ADIF-Spezifikation](https://adif.org/); Länderdaten © AD1C ([country-files.com](https://www.country-files.com/)),
zur Laufzeit geladen; Weltkarte von [Natural Earth](https://www.naturalearthdata.com/) über world-atlas (gemeinfrei).

73 de den Rapport360-Mitwirkenden
