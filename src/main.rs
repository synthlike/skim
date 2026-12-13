use clap::Parser;
use scent::{
    input::read_hex,
    loader::{Program, SectionKind},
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
}

fn run(cli: Cli) -> Result<(), String> {
    let bytes = read_hex(cli.path.as_deref())?;
    let program = Program::load(&bytes, false, !cli.creation);
    let code = program
        .sections
        .iter()
        .find(|s| matches!(s.kind, SectionKind::Runtime))
        .and_then(|s| s.instructions.as_deref())
        .unwrap_or_default();
    let entries = skim::analyze(code);
    if entries.is_empty() {
        println!("No recognized entrypoints.");
    } else {
        println!("SELECTOR    ENTRY");
        for e in entries {
            println!("{}  0x{:04x}", e.selector, e.entry);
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
