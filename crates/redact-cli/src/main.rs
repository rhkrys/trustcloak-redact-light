//! `trustcloak-redact-light` command-line interface.
//!
//! Subcommands arrive in later tasks. For now the binary only answers `--help` and `--version`.

use clap::Parser;

/// Helps you redact bystander faces, on-screen personal details and license plates in your
/// videos. Processes your videos on your own computer; nothing is uploaded.
#[derive(Debug, Parser)]
#[command(name = "trustcloak-redact-light", version, long_about = None)]
struct Cli {}

fn main() {
    let _cli = Cli::parse();
}
