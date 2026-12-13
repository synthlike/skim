use scent::{analysis::analyze_function_entrypoints, parser::Instruction};
use std::collections::BTreeSet;

#[derive(Debug)]
pub struct Entry {
    pub selector: String,

    pub entry: usize,
}

/// Identify distinct selector and destination pairs.
pub fn analyze(code: &[Instruction]) -> Vec<Entry> {
    let mut seen = BTreeSet::new();
    let mut entries = Vec::new();
    for candidate in analyze_function_entrypoints(code) {
        let entry = candidate.offset;
        let id = u32::from_be_bytes(candidate.selector);
        if !seen.insert((id, entry)) {
            continue;
        }
        let Ok(i) = code.binary_search_by_key(&entry, |inst| inst.offset) else {
            continue;
        };
        if code[i].opcode != 0x5b {
            continue;
        }
        entries.push(Entry {
            selector: format!("0x{id:08x}"),

            entry,
        });
    }
    entries
}
