mod mapping;
pub mod slots;

use scent::{
    analysis::{analyze_function_entrypoints, walk::walk},
    blocks::control_flow,
    parser::Instruction,
    stack::Value,
};
use serde::Serialize;
use std::collections::{BTreeSet, HashMap};

#[derive(Debug, Serialize)]
pub struct Entry {
    pub selector: String,
    pub signatures: Vec<String>,
    pub entry: usize,
    pub reads: BTreeSet<String>,
    pub writes: BTreeSet<String>,
    pub unresolved_jumps: BTreeSet<usize>,
    pub truncated: bool,
}

fn slot(value: Value) -> String {
    match value {
        Value::Constant(word) => {
            let start = word.iter().position(|&b| b != 0).unwrap_or(31);
            format!("0x{}", hex::encode(&word[start..]))
        }
        _ => "?".into(),
    }
}

/// Explore each validated dispatcher destination with a separate stack.
pub fn analyze(code: &[Instruction], names: &HashMap<u32, Vec<String>>) -> Vec<Entry> {
    let graph: Vec<_> = control_flow(code).collect();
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
        let mut reads = BTreeSet::new();
        let mut writes = BTreeSet::new();
        let mut tracker = mapping::Tracker::default();
        let Some(coverage) = walk(&graph, entry, |inst, stack| {
            let mapping = tracker.step(inst.opcode, stack);
            let slots = match inst.opcode {
                0x54 => &mut reads,
                0x55 => &mut writes,
                _ => return,
            };
            slots.insert(mapping.unwrap_or_else(|| slot(stack.peek(0))));
        }) else {
            continue;
        };
        entries.push(Entry {
            selector: format!("0x{id:08x}"),
            signatures: names.get(&id).cloned().unwrap_or_default(),
            entry,
            reads,
            writes,
            unresolved_jumps: coverage.unresolved_jumps,
            truncated: coverage.truncated,
        });
    }
    entries
}
