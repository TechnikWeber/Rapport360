//! Callsign suggestions while typing.
//!
//! All known callsigns (your log, the BNetzA list, LoTW and eQSL AG users) are
//! kept in one sorted in-memory index, so a prefix query is a binary search plus
//! a short scan: well under a millisecond, no lag while typing.

use std::collections::{BTreeMap, HashMap, HashSet};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

const WORKED: u8 = 1;
const BNETZA: u8 = 2;
const LOTW: u8 = 4;
const EQSL: u8 = 8;

#[derive(Debug, Clone)]
struct Entry {
    call: Box<str>,
    flags: u8,
    /// Days since the last LoTW upload (u16::MAX = unknown).
    lotw_age_days: u16,
}

/// What the log knows about a station.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Worked {
    pub qso_count: u32,
    pub last: Option<DateTime<Utc>>,
    pub name: Option<String>,
    pub qth: Option<String>,
}

/// One suggestion for the callsign field.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Suggestion {
    pub call: String,
    /// QSOs with this station in your log.
    pub worked: u32,
    pub last_qso: Option<DateTime<Utc>>,
    pub name: Option<String>,
    pub qth: Option<String>,
    /// Licence class from the BNetzA list (German stations).
    pub class: Option<String>,
    pub lotw: bool,
    pub eqsl_ag: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Suggestions {
    /// The most likely complete callsign (for inline completion).
    pub completion: Option<String>,
    pub items: Vec<Suggestion>,
}

/// Static index (lists) plus the worked calls, which change while logging.
#[derive(Debug, Default)]
pub struct CallIndex {
    entries: Vec<Entry>,
    worked: BTreeMap<String, Worked>,
    bnetza: HashMap<String, (String, Option<String>, String)>,
}

/// Sources for [`CallIndex::build`].
#[derive(Default)]
pub struct Sources<'a> {
    pub bnetza: Option<&'a crate::bnetza::List>,
    pub lotw: Option<&'a HashMap<String, DateTime<Utc>>>,
    pub eqsl_ag: Option<&'a HashSet<String>>,
    pub worked: Vec<(String, Worked)>,
}

fn normalize(input: &str) -> String {
    rapport360_core::callsign::normalize(input)
}

impl CallIndex {
    pub fn build(src: Sources<'_>) -> Self {
        let now = Utc::now();
        let mut map: HashMap<String, (u8, u16)> = HashMap::new();
        if let Some(list) = src.bnetza {
            for call in list.entries.keys() {
                map.entry(call.clone()).or_insert((0, u16::MAX)).0 |= BNETZA;
            }
        }
        if let Some(lotw) = src.lotw {
            for (call, last) in lotw {
                let age = (now - *last).num_days().clamp(0, u16::MAX as i64 - 1) as u16;
                let e = map.entry(call.clone()).or_insert((0, u16::MAX));
                e.0 |= LOTW;
                e.1 = e.1.min(age);
            }
        }
        if let Some(eqsl) = src.eqsl_ag {
            for call in eqsl {
                map.entry(call.clone()).or_insert((0, u16::MAX)).0 |= EQSL;
            }
        }
        let mut entries: Vec<Entry> = map
            .into_iter()
            .filter(|(call, _)| call.len() >= 3 && call.len() <= 16)
            .map(|(call, (flags, lotw_age_days))| Entry {
                call: call.into_boxed_str(),
                flags,
                lotw_age_days,
            })
            .collect();
        entries.sort_by(|a, b| a.call.cmp(&b.call));
        let bnetza = src
            .bnetza
            .map(|list| {
                list.entries
                    .values()
                    .map(|e| {
                        (
                            e.call.clone(),
                            (e.name.clone(), e.city.clone(), e.class.clone()),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default();
        Self {
            entries,
            worked: src.worked.into_iter().collect(),
            bnetza,
        }
    }

    /// Name and QTH known without the network: from the log first, then the BNetzA list.
    pub fn known(&self, call: &str) -> (Option<String>, Option<String>) {
        let worked = self.worked.get(call);
        let bnetza = self.bnetza.get(call);
        (
            worked
                .and_then(|w| w.name.clone())
                .or_else(|| bnetza.map(|b| b.0.clone()))
                .filter(|n| !n.is_empty()),
            worked
                .and_then(|w| w.qth.clone())
                .or_else(|| bnetza.and_then(|b| b.1.clone()))
                .filter(|q| !q.is_empty()),
        )
    }

    pub fn len(&self) -> usize {
        self.entries.len() + self.worked.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Records a QSO just logged (keeps suggestions current without a rebuild).
    pub fn note_qso(
        &mut self,
        base_call: &str,
        when: DateTime<Utc>,
        name: Option<&str>,
        qth: Option<&str>,
    ) {
        let w = self.worked.entry(base_call.to_string()).or_default();
        w.qso_count += 1;
        if w.last.is_none_or(|l| l < when) {
            w.last = Some(when);
            if name.is_some() {
                w.name = name.map(str::to_string);
            }
            if qth.is_some() {
                w.qth = qth.map(str::to_string);
            }
        }
    }

    /// Replaces the worked calls (after imports, deletes, undo).
    pub fn set_worked(&mut self, worked: Vec<(String, Worked)>) {
        self.worked = worked.into_iter().collect();
    }

    /// Up to `limit` callsigns starting with `prefix`, best first: stations you
    /// worked (most QSOs, most recent), then German calls from the BNetzA list,
    /// then active LoTW users, then eQSL AG members.
    pub fn suggest(&self, prefix: &str, limit: usize) -> Suggestions {
        let p = normalize(prefix);
        if p.len() < 2 || limit == 0 {
            return Suggestions::default();
        }
        let mut scored: HashMap<&str, (i64, u8, u16)> = HashMap::new();

        for (call, w) in self.worked.range(p.clone()..) {
            if !call.starts_with(&p) {
                break;
            }
            let recency = w
                .last
                .map_or(0, |l| 365 - (Utc::now() - l).num_days().clamp(0, 365));
            scored.insert(
                call.as_str(),
                (
                    1_000_000 + w.qso_count as i64 * 1000 + recency,
                    WORKED,
                    u16::MAX,
                ),
            );
        }

        let start = self.entries.partition_point(|e| &*e.call < p.as_str());
        for e in self.entries[start..].iter().take(4000) {
            if !e.call.starts_with(&p) {
                break;
            }
            let mut score = 0i64;
            if e.flags & BNETZA != 0 {
                score += 10_000;
            }
            if e.flags & LOTW != 0 {
                score += 5_000 - (e.lotw_age_days.min(3650) as i64);
            }
            if e.flags & EQSL != 0 {
                score += 500;
            }
            if e.call.contains('/') {
                score -= 3_000;
            }
            let slot = scored.entry(&e.call).or_insert((0, 0, u16::MAX));
            slot.0 += score;
            slot.1 |= e.flags;
            slot.2 = slot.2.min(e.lotw_age_days);
        }

        let mut ranked: Vec<(&str, (i64, u8, u16))> = scored.into_iter().collect();
        ranked.sort_by(|a, b| {
            b.1.0
                .cmp(&a.1.0)
                .then(a.0.len().cmp(&b.0.len()))
                .then(a.0.cmp(b.0))
        });
        let items: Vec<Suggestion> = ranked
            .into_iter()
            .take(limit)
            .map(|(call, (_, flags, _))| {
                let worked = self.worked.get(call);
                let bnetza = self.bnetza.get(call);
                Suggestion {
                    call: call.to_string(),
                    worked: worked.map_or(0, |w| w.qso_count),
                    last_qso: worked.and_then(|w| w.last),
                    name: worked
                        .and_then(|w| w.name.clone())
                        .or_else(|| bnetza.map(|b| b.0.clone())),
                    qth: worked
                        .and_then(|w| w.qth.clone())
                        .or_else(|| bnetza.and_then(|b| b.1.clone())),
                    class: bnetza.map(|b| b.2.clone()),
                    lotw: flags & LOTW != 0,
                    eqsl_ag: flags & EQSL != 0,
                }
            })
            .collect();
        let completion = items
            .first()
            .filter(|s| s.call.len() > p.len())
            .map(|s| s.call.clone());
        Suggestions { completion, items }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bnetza;

    fn index() -> CallIndex {
        let (entries, _) = bnetza::parse_text(
            "DL4PA, A, Anna Alt; Weg 1, 12345 Altstadt\nDL4PW, A, Paul Weber; Gasse 2, 54321 Neustadt\nDL4PWX, E, Xaver Test\n",
        );
        let list = bnetza::List {
            entries: entries.into_iter().map(|e| (e.call.clone(), e)).collect(),
        };
        let lotw: HashMap<String, DateTime<Utc>> = [
            ("DL4PB".to_string(), Utc::now()),
            ("DL4PW".to_string(), Utc::now() - chrono::Duration::days(3)),
            ("DL/OK1ABC".to_string(), Utc::now()),
        ]
        .into_iter()
        .collect();
        let eqsl: HashSet<String> = ["DL4PC".to_string()].into_iter().collect();
        CallIndex::build(Sources {
            bnetza: Some(&list),
            lotw: Some(&lotw),
            eqsl_ag: Some(&eqsl),
            worked: vec![(
                "DL4PX".to_string(),
                Worked {
                    qso_count: 2,
                    last: Some(Utc::now()),
                    name: Some("Max".into()),
                    qth: None,
                },
            )],
        })
    }

    #[test]
    fn worked_first_then_bnetza_then_lotw() {
        let idx = index();
        let s = idx.suggest("dl4p", 10);
        let calls: Vec<&str> = s.items.iter().map(|i| i.call.as_str()).collect();
        assert_eq!(calls[0], "DL4PX"); // worked
        assert_eq!(calls[1], "DL4PW"); // BNetzA + LoTW
        assert!(calls.contains(&"DL4PA") && calls.contains(&"DL4PB") && calls.contains(&"DL4PC"));
        assert_eq!(s.completion.as_deref(), Some("DL4PX"));
        let pw = &s.items[1];
        assert_eq!(pw.name.as_deref(), Some("Paul Weber"));
        assert_eq!(pw.qth.as_deref(), Some("Neustadt"));
        assert!(pw.lotw);
        assert_eq!(s.items[0].worked, 2);
    }

    #[test]
    fn narrows_while_typing_and_learns_new_qsos() {
        let mut idx = index();
        let s = idx.suggest("DL4PW", 10);
        assert_eq!(
            s.items.iter().map(|i| i.call.as_str()).collect::<Vec<_>>(),
            vec!["DL4PW", "DL4PWX"]
        );
        assert_eq!(s.completion, None); // exact match is the best suggestion
        assert!(idx.suggest("D", 10).items.is_empty());
        assert!(idx.suggest("ZZ9", 10).items.is_empty());

        idx.note_qso("DL4PWX", Utc::now(), Some("Xaver"), None);
        let s = idx.suggest("DL4PW", 10);
        assert_eq!(s.items[0].call, "DL4PWX");
        assert_eq!(s.items[0].name.as_deref(), Some("Xaver"));
    }

    #[test]
    fn portable_variants_rank_low() {
        let idx = index();
        let s = idx.suggest("DL", 50);
        let pos = |c: &str| s.items.iter().position(|i| i.call == c).unwrap();
        // A fresh LoTW upload alone does not lift a portable variant above base calls.
        assert!(pos("DL/OK1ABC") > pos("DL4PB"));
        assert!(pos("DL/OK1ABC") > pos("DL4PA"));
    }
}
