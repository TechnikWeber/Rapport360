//! `rapport360` command-line tool. Uses the same log database as the app.

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use chrono::Utc;
use clap::{Parser, Subcommand};
use rapport360_adif::Charset;
use rapport360_core::QsoDraft;
use rapport360_lookup::{Cache, Credentials, Engine, LookupConfig};
use rapport360_store::{ImportOptions, Store};

#[derive(Parser)]
#[command(
    name = "rapport360",
    version,
    about = "Rapport360 – amateur radio logbook and callsign lookup"
)]
struct Cli {
    /// Log database (default: the app's database in your data directory)
    #[arg(long, global = true, env = "RAPPORT360_DB")]
    db: Option<PathBuf>,
    /// Output as JSON
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Everything known about a callsign (Rufzeichen-360°)
    Lookup {
        call: String,
        /// Use only cached and local data
        #[arg(long)]
        offline: bool,
    },
    /// Log a QSO: rapport360 log DL1ABC --freq 14,074 (mode, report, time are prefilled)
    Log {
        call: String,
        #[arg(long)]
        freq: Option<String>,
        #[arg(long)]
        band: Option<String>,
        #[arg(long)]
        mode: Option<String>,
        #[arg(long)]
        sent: Option<String>,
        #[arg(long)]
        rcvd: Option<String>,
        #[arg(long)]
        name: Option<String>,
        #[arg(long)]
        grid: Option<String>,
        #[arg(long)]
        comment: Option<String>,
    },
    /// Show the most recent QSOs
    Recent {
        #[arg(default_value_t = 20)]
        count: usize,
    },
    /// Import an ADIF file (duplicates are skipped)
    Import { file: PathBuf },
    /// Export the whole log as ADIF
    Export {
        file: PathBuf,
        /// ascii (safe, default), utf8, utf8-bytes
        #[arg(long, default_value = "ascii")]
        charset: String,
    },
    /// Undo the last change
    Undo,
    /// Set your station (used for new QSOs, distances and the map)
    Station {
        call: String,
        #[arg(long)]
        grid: Option<String>,
        #[arg(long)]
        dok: Option<String>,
        #[arg(long)]
        power: Option<String>,
    },
    /// Check the system clock against NTP servers
    Time {
        /// Offer and run the fix for your operating system
        #[arg(long)]
        fix: bool,
    },
}

fn data_dir() -> PathBuf {
    directories::ProjectDirs::from("de", "Rapport360", "Rapport360")
        .map(|d| d.data_dir().to_path_buf())
        .unwrap_or_else(|| PathBuf::from(".rapport360"))
}

fn open_store(db: &Option<PathBuf>) -> Result<Store, String> {
    let path = db.clone().unwrap_or_else(|| data_dir().join("log.sqlite"));
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    Store::open(&path).map_err(|e| format!("{}: {e}", path.display()))
}

struct StoreCache(Mutex<Store>);

impl Cache for StoreCache {
    fn get(
        &self,
        source: &str,
        key: &str,
        allow_stale: bool,
    ) -> Option<(String, chrono::DateTime<Utc>)> {
        self.0
            .lock()
            .ok()?
            .cache_get(source, key, allow_stale)
            .ok()
            .flatten()
    }
    fn put(&self, source: &str, key: &str, payload: &str, ttl: chrono::Duration) {
        if let Ok(s) = self.0.lock() {
            let _ = s.cache_put(source, key, payload, ttl);
        }
    }
}

fn creds(prefix: &str) -> Option<Credentials> {
    Some(Credentials {
        username: std::env::var(format!("RAPPORT360_{prefix}_USER")).ok()?,
        password: std::env::var(format!("RAPPORT360_{prefix}_PASSWORD")).ok()?,
        ..Default::default()
    })
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("Fehler / error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> Result<(), String> {
    match cli.command {
        Command::Lookup { call, offline } => lookup(&cli.db, &call, offline, cli.json),
        Command::Log {
            call,
            freq,
            band,
            mode,
            sent,
            rcvd,
            name,
            grid,
            comment,
        } => {
            let mut store = open_store(&cli.db)?;
            let station = store.default_station().map_err(|e| e.to_string())?;
            let draft = QsoDraft {
                call,
                freq,
                band,
                mode,
                rst_sent: sent,
                rst_rcvd: rcvd,
                name,
                gridsquare: grid,
                comment,
                ..Default::default()
            };
            match draft.into_qso(station.as_ref(), Utc::now()) {
                Ok((qso, issues)) => {
                    store.insert_qso(&qso).map_err(|e| e.to_string())?;
                    println!(
                        "✓ {} {} {} {} {}/{}",
                        qso.start.format("%Y-%m-%d %H:%M UTC"),
                        qso.call,
                        qso.band.as_deref().unwrap_or("?"),
                        qso.submode.as_deref().unwrap_or(&qso.mode),
                        qso.rst_sent.as_deref().unwrap_or(""),
                        qso.rst_rcvd.as_deref().unwrap_or("")
                    );
                    for i in issues {
                        println!(
                            "  ℹ {:?} {:?} {}",
                            i.code,
                            i.field.unwrap_or_default(),
                            i.detail
                        );
                    }
                    Ok(())
                }
                Err(issues) => Err(issues
                    .iter()
                    .map(|i| format!("{:?} {}", i.code, i.detail))
                    .collect::<Vec<_>>()
                    .join("; ")),
            }
        }
        Command::Recent { count } => {
            let store = open_store(&cli.db)?;
            let qsos = store.recent(count).map_err(|e| e.to_string())?;
            if cli.json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&qsos).map_err(|e| e.to_string())?
                );
                return Ok(());
            }
            for q in qsos {
                println!(
                    "{}  {:<12} {:>5} {:<6} {:>4} {:>4}  {}",
                    q.start.format("%Y-%m-%d %H:%M"),
                    q.call,
                    q.band.as_deref().unwrap_or("?"),
                    q.submode.as_deref().unwrap_or(&q.mode),
                    q.rst_sent.as_deref().unwrap_or(""),
                    q.rst_rcvd.as_deref().unwrap_or(""),
                    q.name.as_deref().unwrap_or("")
                );
            }
            Ok(())
        }
        Command::Import { file } => {
            let mut store = open_store(&cli.db)?;
            let bytes = std::fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))?;
            let station = store.default_station().map_err(|e| e.to_string())?;
            let report = store
                .import_adif(
                    &bytes,
                    &ImportOptions {
                        station,
                        skip_duplicates: true,
                    },
                )
                .map_err(|e| e.to_string())?;
            if cli.json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?
                );
                return Ok(());
            }
            println!(
                "{} Datensätze: {} importiert, {} Duplikate übersprungen, {} abgelehnt",
                report.records,
                report.imported,
                report.duplicates,
                report.rejected.len()
            );
            for w in report.file_warnings.iter().take(20) {
                println!("  ⚠ {w}");
            }
            for (idx, issues) in report.rejected.iter().take(20) {
                let why: Vec<String> = issues
                    .iter()
                    .map(|i| format!("{:?} {}", i.code, i.detail))
                    .collect();
                println!("  ✗ #{}: {}", idx + 1, why.join(", "));
            }
            Ok(())
        }
        Command::Export { file, charset } => {
            let store = open_store(&cli.db)?;
            let charset = match charset.as_str() {
                "utf8" => Charset::Utf8CharLength,
                "utf8-bytes" => Charset::Utf8ByteLength,
                _ => Charset::AsciiTransliterate,
            };
            let text = store.export_adif(charset).map_err(|e| e.to_string())?;
            std::fs::write(&file, text).map_err(|e| e.to_string())?;
            println!(
                "✓ {} QSOs → {}",
                store.count().map_err(|e| e.to_string())?,
                file.display()
            );
            Ok(())
        }
        Command::Undo => {
            let mut store = open_store(&cli.db)?;
            match store.undo().map_err(|e| e.to_string())? {
                Some(u) => println!("↶ {} ({}) rückgängig gemacht", u.call, u.op),
                None => println!("Nichts rückgängig zu machen."),
            }
            Ok(())
        }
        Command::Time { fix } => time(fix, cli.json),
        Command::Station {
            call,
            grid,
            dok,
            power,
        } => {
            let mut store = open_store(&cli.db)?;
            let mut profile = store
                .default_station()
                .map_err(|e| e.to_string())?
                .unwrap_or_else(|| rapport360_core::StationProfile::new("Home", &call));
            profile.station_callsign = rapport360_core::callsign::normalize(&call);
            if grid.is_some() {
                profile.my_gridsquare = grid;
            }
            if dok.is_some() {
                profile.my_dok = dok.map(|d| d.to_ascii_uppercase());
            }
            if power.is_some() {
                profile.tx_pwr = power;
            }
            store
                .save_station(&profile, true)
                .map_err(|e| e.to_string())?;
            println!(
                "✓ {} {} {}",
                profile.station_callsign,
                profile.my_gridsquare.as_deref().unwrap_or(""),
                profile.my_dok.as_deref().unwrap_or("")
            );
            Ok(())
        }
    }
}

fn lookup(db: &Option<PathBuf>, call: &str, offline: bool, json: bool) -> Result<(), String> {
    let store = open_store(db)?;
    let history = store.history(call, 3).map_err(|e| e.to_string())?;
    let cache: Arc<dyn Cache> = Arc::new(StoreCache(Mutex::new(store)));
    let config = LookupConfig {
        qrz: creds("QRZ"),
        hamqth: creds("HAMQTH"),
        data_dir: data_dir().join("lists"),
        timeout: Duration::from_secs(10),
        offline,
    };
    let engine = Engine::new(config, Some(cache)).map_err(|e| e.to_string())?;
    let rt = tokio::runtime::Runtime::new().map_err(|e| e.to_string())?;
    let r = rt.block_on(engine.lookup(call));
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&r).map_err(|e| e.to_string())?
        );
        return Ok(());
    }
    let p = &r.profile.data;
    println!("\n  {}  {}", r.call, p.name.as_deref().unwrap_or(""));
    let line = [p.qth.clone(), p.gridsquare.clone(), p.country.clone()]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" · ");
    if !line.is_empty() {
        println!("  {line}");
    }
    if let (Some(dxcc), Some(cq), Some(itu)) = (p.dxcc, p.cq_zone, p.itu_zone) {
        println!(
            "  DXCC {dxcc} · CQ {cq} · ITU {itu}{}",
            p.continent
                .as_ref()
                .map(|c| format!(" · {c}"))
                .unwrap_or_default()
        );
    }
    let mut qsl = Vec::new();
    if let Some(at) = p.lotw_last_upload {
        qsl.push(format!("LoTW ✓ (Upload {})", at.format("%d.%m.%Y")));
    }
    if p.eqsl_ag == Some(true) {
        qsl.push("eQSL AG ✓".into());
    }
    if let Some(via) = &p.qsl_via {
        qsl.push(format!("QSL via {via}"));
    }
    if !qsl.is_empty() {
        println!("  {}", qsl.join(" · "));
    }
    match r.last_activity() {
        Some(a) => println!(
            "  Zuletzt aktiv: {} – {}",
            if a.date_only {
                a.at.format("%d.%m.%Y").to_string()
            } else {
                a.at.format("%d.%m.%Y %H:%M UTC").to_string()
            },
            a.title
        ),
        None => println!("  Keine Aktivität bekannt"),
    }
    if history.qso_count > 0 {
        println!(
            "  Gemeinsame Geschichte: {} QSO(s), zuletzt {} · {}",
            history.qso_count,
            history
                .last
                .map(|t| t.format("%d.%m.%Y").to_string())
                .unwrap_or_default(),
            history.slots.join(", ")
        );
    } else {
        println!("  Noch kein QSO mit dieser Station");
    }
    println!();
    for a in r.timeline.iter().take(3) {
        println!(
            "  {:<16} {:<12} {}",
            if a.date_only {
                a.at.format("%d.%m.%Y").to_string()
            } else {
                a.at.format("%d.%m.%Y %H:%M").to_string()
            },
            a.source.id(),
            a.title
        );
    }
    let failed: Vec<String> = r
        .sources
        .iter()
        .filter(|s| {
            matches!(
                s.state,
                rapport360_lookup::SourceState::Failed | rapport360_lookup::SourceState::Stale
            )
        })
        .map(|s| {
            format!(
                "{} ({})",
                s.source.id(),
                s.message.clone().unwrap_or_default()
            )
        })
        .collect();
    if !failed.is_empty() {
        println!("\n  nicht erreichbar/veraltet: {}", failed.join(", "));
    }
    println!();
    Ok(())
}

fn time(fix: bool, json: bool) -> Result<(), String> {
    let status = rapport360_timeguard::check(
        rapport360_timeguard::DEFAULT_SERVERS,
        Duration::from_secs(3),
    );
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&status).map_err(|e| e.to_string())?
        );
    } else {
        match status.offset_ms {
            Some(ms) => println!(
                "Ihre Uhr geht {:.0} ms {} ({:?}) – {} Server geantwortet",
                ms.abs(),
                if ms > 0.0 { "nach" } else { "vor" },
                status.level,
                status.samples.len()
            ),
            None => println!("Kein Zeitserver erreichbar (offline?)"),
        }
    }
    if fix {
        let service = rapport360_timeguard::detect_service();
        let steps = rapport360_timeguard::fix_steps(service);
        let Some(step) = steps.first() else {
            return Err(format!("keine Korrektur für {service:?} bekannt"));
        };
        println!(
            "Führe aus: {} (das System fragt nach dem Passwort)",
            step.title_de
        );
        let out = rapport360_timeguard::run_fix(step).map_err(|e| e.to_string())?;
        if out.success {
            println!("✓ erledigt");
        } else {
            return Err(format!("fehlgeschlagen: {}", out.stderr.trim()));
        }
    }
    Ok(())
}
