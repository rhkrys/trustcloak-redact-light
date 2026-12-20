//! Integration tests for the `trustcloak-redact-light` binary.

use assert_cmd::Command;
use predicates::prelude::*;

const BIN: &str = "trustcloak-redact-light";

fn cli() -> Command {
    Command::cargo_bin(BIN).expect("binary should be built by cargo")
}

#[test]
fn version_prints_name_and_version() {
    let expected = format!("{BIN} {}\n", env!("CARGO_PKG_VERSION"));

    cli()
        .arg("--version")
        .assert()
        .success()
        .stdout(predicate::eq(expected));
}

#[test]
fn help_mentions_local_and_redact() {
    cli()
        .arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("local").and(predicate::str::contains("redact")));
}
