#!/usr/bin/env bash
# Proves the licence gate works, in both directions:
#   1. A throwaway crate (in a temp dir outside the repo) that depends on a
#      GPL-3.0 crate from crates.io must be REJECTED by the repo's deny.toml.
#   2. The real workspace must PASS the same gate.
# Needs network access (crates.io index and the RustSec advisory database).
set -euo pipefail

# Known GPL-3.0-or-later crate. Pinned so the test does not drift.
readonly GPL_CRATE="notmuch"
readonly GPL_VERSION="0.8.1"

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
readonly REPO_ROOT
readonly CONFIG="${REPO_ROOT}/deny.toml"

fail() {
    echo "FAIL: $*" >&2
    exit 1
}

command -v cargo-deny >/dev/null 2>&1 || fail "cargo-deny not found (cargo install --locked cargo-deny)"
[[ -f "${CONFIG}" ]] || fail "missing ${CONFIG}"

PROBE_DIR="$(mktemp -d "${TMPDIR:-/tmp}/licence-gate-probe.XXXXXX")"
readonly PROBE_DIR
trap 'rm -rf "${PROBE_DIR}"' EXIT

mkdir -p "${PROBE_DIR}/src"
cat >"${PROBE_DIR}/Cargo.toml" <<TOML
[package]
name = "licence-gate-probe"
version = "0.0.0"
edition = "2021"
license = "MIT"
publish = false

[dependencies]
${GPL_CRATE} = "=${GPL_VERSION}"

[workspace]
TOML
echo 'fn main() {}' >"${PROBE_DIR}/src/main.rs"

# Run cargo from the repo root so the pinned toolchain is used.
cd "${REPO_ROOT}"
cargo generate-lockfile --quiet --manifest-path "${PROBE_DIR}/Cargo.toml"

echo "--- negative case: ${GPL_CRATE} ${GPL_VERSION} (GPL-3.0) must be rejected"
set +e
probe_output="$(cargo deny --color never --manifest-path "${PROBE_DIR}/Cargo.toml" \
    --config "${CONFIG}" check licenses 2>&1)"
probe_status=$?
set -e

if [[ ${probe_status} -eq 0 ]]; then
    echo "${probe_output}" >&2
    fail "licence gate accepted a GPL-3.0 dependency"
fi
if ! grep -q "rejected" <<<"${probe_output}" || ! grep -q "GPL-3.0" <<<"${probe_output}"; then
    echo "${probe_output}" >&2
    fail "cargo-deny failed, but not because of the GPL-3.0 licence"
fi
echo "ok: GPL-3.0 crate rejected"

echo "--- positive case: the real workspace must pass"
if ! cargo deny --color never --config "${CONFIG}" check licenses bans sources; then
    fail "the workspace does not pass the licence gate"
fi
echo "ok: workspace passes"

echo "PASS: licence gate works"
