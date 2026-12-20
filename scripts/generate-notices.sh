#!/usr/bin/env bash
# Regenerates THIRD_PARTY_NOTICES.md from the current Rust dependency tree.
# Run after any change to Cargo.lock and commit the result.
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "${REPO_ROOT}"

if ! command -v cargo-about >/dev/null 2>&1; then
    echo "cargo-about not found. Install it with: cargo install --locked cargo-about --features cli" >&2
    exit 1
fi

cargo about generate --config about.toml --workspace --all-features --locked \
    --output-file THIRD_PARTY_NOTICES.md scripts/about/notices.md.hbs
