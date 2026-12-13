use clap::Parser;
use scent::{
    input::read_hex,
    loader::{Program, SectionKind},
    selectors::read_signatures,
};
use skim::slots::{Function, Report, by_slot};
use std::path::PathBuf;

#[derive(Parser)]
#[command(version, about)]
struct Cli {
    /// Runtime hex file (omit or use - for stdin)
    path: Option<PathBuf>,
    /// Detect and skip Solidity creation code
    #[arg(long)]
    creation: bool,
    /// Resolve selectors with a sift JSON export
    #[arg(long)]
    selectors: Option<PathBuf>,
    /// Group readers and writers by storage slot
    #[arg(long)]
    slots: bool,
    /// Print machine-readable results
    #[arg(long)]
    json: bool,
}

fn list(items: impl IntoIterator<Item = String>) -> String {
    let joined = items.into_iter().collect::<Vec<_>>().join(", ");
    if joined.is_empty() {
        "-".into()
    } else {
        joined
    }
}

fn table<const N: usize>(rows: Vec<[String; N]>) {
    let widths: [usize; N] =
        std::array::from_fn(|i| rows.iter().map(|r| r[i].chars().count()).max().unwrap_or(0));
    for row in rows {
        for (i, column) in row.iter().enumerate() {
            if i + 1 == N {
                println!("{column}");
            } else {
                print!("{column:width$}  ", width = widths[i]);
            }
        }
    }
}

fn name(f: &Function<'_>) -> String {
    if f.signatures.is_empty() {
        f.selector.to_owned()
    } else {
        f.signatures.join(" | ")
    }
}

fn gaps(jumps: &std::collections::BTreeSet<usize>, truncated: bool) -> String {
    let mut result: Vec<_> = jumps.iter().map(|pc| format!("jump@0x{pc:04x}")).collect();
    if truncated {
        result.push("limit".into());
    }
    list(result)
}

fn print_slots(report: Report<'_>) {
    let mut rows = vec![["SLOT", "READERS", "WRITERS"].map(String::from)];
    let mut slots = report.slots;
    if !report.unknown.readers.is_empty() || !report.unknown.writers.is_empty() {
        slots.insert("?", report.unknown);
    }
    for (key, access) in slots {
        rows.push([
            key.to_string(),
            list(access.readers.iter().map(name)),
            list(access.writers.iter().map(name)),
        ]);
    }
    if rows.len() == 1 {
        println!("No storage accesses observed.");
    } else {
        table(rows);
    }
    for gap in report.gaps {
        println!(
            "GAPS  {}  {}",
            name(&gap.function),
            gaps(gap.unresolved_jumps, gap.truncated)
        );
    }
}

fn print_json(value: &impl serde::Serialize) -> Result<(), String> {
    println!(
        "{}",
        serde_json::to_string_pretty(value).map_err(|e| e.to_string())?
    );
    Ok(())
}

fn run(cli: Cli) -> Result<(), String> {
    let bytes = read_hex(cli.path.as_deref())?;
    let names = cli
        .selectors
        .map(read_signatures)
        .transpose()?
        .unwrap_or_default();
    let program = Program::load(&bytes, false, !cli.creation);
    let code = program
        .sections
        .iter()
        .find(|s| matches!(s.kind, SectionKind::Runtime))
        .and_then(|s| s.instructions.as_deref())
        .unwrap_or_default();
    let entries = skim::analyze(code, &names);
    if cli.json {
        return if cli.slots {
            print_json(&by_slot(&entries))
        } else {
            print_json(&entries)
        };
    }
    if entries.is_empty() {
        println!("No recognized entrypoints.");
    } else if cli.slots {
        print_slots(by_slot(&entries));
    } else {
        let mut rows =
            vec![["SELECTOR", "SIGNATURE", "ENTRY", "READS", "WRITES", "GAPS"].map(String::from)];
        for e in entries {
            rows.push([
                e.selector,
                list(e.signatures),
                format!("0x{:04x}", e.entry),
                list(e.reads),
                list(e.writes),
                gaps(&e.unresolved_jumps, e.truncated),
            ]);
        }
        table(rows);
    }
    Ok(())
}

fn main() {
    if let Err(error) = run(Cli::parse()) {
        eprintln!("skim: {error}");
        std::process::exit(1);
    }
}
