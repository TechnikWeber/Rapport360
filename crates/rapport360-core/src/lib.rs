//! Domain model of Rapport360.
//!
//! Everything here is pure (no I/O) so it can run in the desktop app, on a phone,
//! in the LAN web server and in tests alike.

pub mod adif_data;
pub mod band;
pub mod bandplan;
pub mod callsign;
pub mod freq;
pub mod mode;
pub mod qso;
pub mod station;
pub mod validate;

pub use callsign::Callsign;
pub use qso::{Qso, QsoDraft};
pub use station::StationProfile;
pub use validate::{Issue, IssueCode, Severity};
