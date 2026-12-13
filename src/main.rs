use clap::Parser;
use scent::{
    input::read_hex,
    loader::{Program, SectionKind},
    selectors::read_signatures,
};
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
        println!(
            "{}",
            serde_json::to_string_pretty(&entries).map_err(|e| e.to_string())?
        );
    } else if entries.is_empty() {
        println!("No recognized entrypoints.");
    } else {
        let mut rows =
            vec![["SELECTOR", "SIGNATURE", "ENTRY", "READS", "WRITES", "GAPS"].map(String::from)];
        for e in entries {
            let mut gaps: Vec<_> = e
                .unresolved_jumps
                .iter()
                .map(|pc| format!("jump@0x{pc:04x}"))
                .collect();
            if e.truncated {
                gaps.push("limit".into());
            }
            rows.push([
                e.selector,
                list(e.signatures),
                format!("0x{:04x}", e.entry),
                list(e.reads),
                list(e.writes),
                list(gaps),
            ]);
        }
        let widths: [usize; 6] =
            std::array::from_fn(|i| rows.iter().map(|r| r[i].chars().count()).max().unwrap_or(0));
        for row in rows {
            for (i, column) in row.iter().enumerate() {
                if i == 5 {
                    println!("{column}");
                } else {
                    print!("{column:width$}  ", width = widths[i]);
                }
            }
        }
    }
    Ok(())
}

fn main() {
    if let Err(error) = run(Cli::parse()) {
        eprintln!("skim: {error}");
        std::process::exit(1);
    }
}
