//! Detects how the operating system keeps its clock and builds fix steps.
//!
//! Every step runs the system's own tool with the system's own elevation
//! prompt (polkit on Linux, the administrator dialog on macOS, UAC on Windows).
//! Rapport360 never asks for or stores passwords.

use std::path::Path;
use std::process::Command;

use serde::{Deserialize, Serialize};

/// The service responsible for time synchronisation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SyncService {
    Chrony,
    SystemdTimesyncd,
    Ntpd,
    /// Linux with systemd but no recognised NTP daemon.
    LinuxUnknown,
    MacOs,
    WindowsTime,
    Unknown,
}

/// A fix the user can trigger.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FixStep {
    /// Stable id, e.g. `sync_now`, `enable_ntp`, `precise_windows`.
    pub id: String,
    pub title_de: String,
    pub title_en: String,
    pub program: String,
    pub args: Vec<String>,
    /// The system will ask for an administrator password / confirmation.
    pub needs_admin: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FixOutcome {
    pub success: bool,
    pub stdout: String,
    pub stderr: String,
}

fn which(program: &str) -> bool {
    std::env::var_os("PATH")
        .is_some_and(|paths| std::env::split_paths(&paths).any(|dir| dir.join(program).is_file()))
}

/// True inside a Flatpak sandbox or a Toolbx container: system tools (systemctl,
/// pkexec, timedatectl) must then run on the host via `flatpak-spawn --host`.
fn in_flatpak() -> bool {
    Path::new("/.flatpak-info").exists()
        || (Path::new("/run/.toolboxenv").exists() && which("flatpak-spawn"))
}

fn systemd_unit_active(unit: &str) -> bool {
    host_command("systemctl", &["is-active", "--quiet", unit])
        .status()
        .is_ok_and(|s| s.success())
}

fn host_command(program: &str, args: &[&str]) -> Command {
    if in_flatpak() {
        let mut c = Command::new("flatpak-spawn");
        c.arg("--host").arg(program).args(args);
        c
    } else {
        let mut c = Command::new(program);
        c.args(args);
        c
    }
}

/// Detects the time service of the running system.
pub fn detect_service() -> SyncService {
    match std::env::consts::OS {
        "macos" => SyncService::MacOs,
        "windows" => SyncService::WindowsTime,
        "linux" => {
            if systemd_unit_active("chronyd") || systemd_unit_active("chrony") {
                SyncService::Chrony
            } else if systemd_unit_active("systemd-timesyncd") {
                SyncService::SystemdTimesyncd
            } else if systemd_unit_active("ntpd")
                || systemd_unit_active("ntp")
                || systemd_unit_active("ntpsec")
            {
                SyncService::Ntpd
            } else if which("chronyc") {
                SyncService::Chrony
            } else {
                SyncService::LinuxUnknown
            }
        }
        _ => SyncService::Unknown,
    }
}

fn step(id: &str, de: &str, en: &str, program: &str, args: &[&str], needs_admin: bool) -> FixStep {
    let (program, args): (String, Vec<String>) = if in_flatpak() && std::env::consts::OS == "linux"
    {
        let mut a = vec!["--host".to_string(), program.to_string()];
        a.extend(args.iter().map(|s| (*s).to_string()));
        ("flatpak-spawn".to_string(), a)
    } else {
        (
            program.to_string(),
            args.iter().map(|s| (*s).to_string()).collect(),
        )
    };
    FixStep {
        id: id.into(),
        title_de: de.into(),
        title_en: en.into(),
        program,
        args,
        needs_admin,
    }
}

const PTB_PEERS: &str = "ptbtime1.ptb.de,0x8 ptbtime2.ptb.de,0x8 ptbtime3.ptb.de,0x8";

/// Fix steps for a service, most useful first.
pub fn fix_steps(service: SyncService) -> Vec<FixStep> {
    match service {
        SyncService::Chrony => vec![step(
            "sync_now",
            "Uhr jetzt stellen (chrony)",
            "Set the clock now (chrony)",
            "pkexec",
            &["sh", "-c", "timedatectl set-ntp true; chronyc -a makestep"],
            true,
        )],
        SyncService::SystemdTimesyncd => vec![step(
            "sync_now",
            "Zeitabgleich einschalten und neu starten (systemd-timesyncd)",
            "Enable and restart time sync (systemd-timesyncd)",
            "pkexec",
            &[
                "sh",
                "-c",
                "timedatectl set-ntp true && systemctl restart systemd-timesyncd",
            ],
            true,
        )],
        SyncService::Ntpd => vec![step(
            "sync_now",
            "NTP-Dienst neu starten",
            "Restart the NTP service",
            "pkexec",
            &[
                "sh",
                "-c",
                "systemctl restart ntpd 2>/dev/null || systemctl restart ntp 2>/dev/null || systemctl restart ntpsec",
            ],
            true,
        )],
        SyncService::LinuxUnknown => vec![step(
            "enable_ntp",
            "Automatischen Zeitabgleich einschalten",
            "Enable automatic time synchronisation",
            "pkexec",
            &["timedatectl", "set-ntp", "true"],
            true,
        )],
        SyncService::MacOs => vec![step(
            "sync_now",
            "Uhr jetzt stellen und Netzwerkzeit einschalten",
            "Set the clock now and enable network time",
            "osascript",
            &[
                "-e",
                "do shell script \"/usr/sbin/systemsetup -setusingnetworktime on >/dev/null 2>&1; /usr/bin/sntp -sS time.apple.com\" with administrator privileges",
            ],
            true,
        )],
        SyncService::WindowsTime => {
            let resync = "net start w32time >nul 2>&1 & w32tm /resync /force";
            let precise = format!(
                "net start w32time >nul 2>&1 & w32tm /config /manualpeerlist:\"{PTB_PEERS}\" /syncfromflags:manual /update & w32tm /resync /force"
            );
            let elevated = |cmdline: &str| {
                format!(
                    "Start-Process -Verb RunAs -Wait -WindowStyle Hidden -FilePath cmd.exe -ArgumentList '/c {}'",
                    cmdline.replace('\'', "''")
                )
            };
            vec![
                step(
                    "sync_now",
                    "Uhr jetzt stellen (Windows-Zeitdienst)",
                    "Set the clock now (Windows Time service)",
                    "powershell",
                    &["-NoProfile", "-Command", &elevated(resync)],
                    true,
                ),
                step(
                    "precise_windows",
                    "Genauer machen: PTB-Zeitserver verwenden",
                    "More precise: use the PTB time servers",
                    "powershell",
                    &["-NoProfile", "-Command", &elevated(&precise)],
                    true,
                ),
            ]
        }
        SyncService::Unknown => Vec::new(),
    }
}

/// Runs a fix step (blocking until the elevation prompt and command finish).
pub fn run_fix(step: &FixStep) -> std::io::Result<FixOutcome> {
    let out = Command::new(&step.program).args(&step.args).output()?;
    Ok(FixOutcome {
        success: out.status.success(),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_service_has_admin_steps() {
        for s in [
            SyncService::Chrony,
            SyncService::SystemdTimesyncd,
            SyncService::Ntpd,
            SyncService::LinuxUnknown,
            SyncService::MacOs,
            SyncService::WindowsTime,
        ] {
            let steps = fix_steps(s);
            assert!(!steps.is_empty(), "{s:?}");
            assert!(
                steps
                    .iter()
                    .all(|st| st.needs_admin && !st.program.is_empty())
            );
        }
        assert!(fix_steps(SyncService::Unknown).is_empty());
    }

    #[test]
    fn windows_precise_step_uses_ptb_peers() {
        let steps = fix_steps(SyncService::WindowsTime);
        let precise = steps.iter().find(|s| s.id == "precise_windows").unwrap();
        assert!(
            precise
                .args
                .iter()
                .any(|a| a.contains("ptbtime1.ptb.de,0x8"))
        );
        assert!(precise.args.iter().any(|a| a.contains("RunAs")));
    }

    #[test]
    fn detection_does_not_panic() {
        let _ = detect_service();
    }
}
