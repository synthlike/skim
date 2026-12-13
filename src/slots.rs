//! Invert the entrypoint report without losing ambiguous names or coverage gaps.
use crate::Entry;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Serialize, Clone, Copy)]
pub struct Function<'a> {
    pub selector: &'a str,
    pub entry: usize,
    pub signatures: &'a [String],
}

#[derive(Serialize, Default)]
pub struct Access<'a> {
    pub readers: Vec<Function<'a>>,
    pub writers: Vec<Function<'a>>,
}

#[derive(Serialize)]
pub struct Gap<'a> {
    pub function: Function<'a>,
    pub unresolved_jumps: &'a BTreeSet<usize>,
    pub truncated: bool,
}

#[derive(Serialize, Default)]
pub struct Report<'a> {
    pub slots: BTreeMap<&'a str, Access<'a>>,
    pub unknown: Access<'a>,
    pub gaps: Vec<Gap<'a>>,
}

pub fn by_slot(entries: &[Entry]) -> Report<'_> {
    let mut report = Report::default();
    for entry in entries {
        let function = Function {
            selector: &entry.selector,
            entry: entry.entry,
            signatures: &entry.signatures,
        };
        for (keys, write) in [(&entry.reads, false), (&entry.writes, true)] {
            for key in keys {
                let access = if key == "?" {
                    &mut report.unknown
                } else {
                    report.slots.entry(key).or_default()
                };
                if write {
                    access.writers.push(function);
                } else {
                    access.readers.push(function);
                }
            }
        }
        if entry.truncated || !entry.unresolved_jumps.is_empty() {
            report.gaps.push(Gap {
                function,
                unresolved_jumps: &entry.unresolved_jumps,
                truncated: entry.truncated,
            });
        }
    }
    report
}
