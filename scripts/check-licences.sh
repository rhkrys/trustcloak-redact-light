#!/usr/bin/env bash
# Licence, ban, source and advisory gate for the Rust workspace.
# Config: deny.toml at the repo root. See docs/licensing.md.
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "${REPO_ROOT}"

if ! command -v cargo-deny >/dev/null 2>&1; then
    echo "cargo-deny not found. Install it with: cargo install --locked cargo-deny" >&2
    exit 1
fi

cargo deny --config "${REPO_ROOT}/deny.toml" check licenses bans sources advisories
