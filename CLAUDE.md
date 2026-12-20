# TrustCloak Redact Light

Free, MIT-licensed, local-first video redaction for YouTubers, by CPI. It blurs bystander faces,
on-screen personal details and license plates on the creator's own computer, keeping the
creator's face visible. Rust core + CLI (`trustcloak-redact-light`), Tauri desktop app later.

## Non-negotiable rules

1. Dependencies and model weights must allow MIT redistribution and commercial use.
   No GPL/AGPL code, no non-commercial weights.
2. No telemetry. No network calls except an opt-in model download with pinned SHA-256.
3. Fail safe: when unsure, blur.
4. Never store text read off the screen. Never store bystander face data.
5. Honest claims only: "helps you redact", never "100% secure".

## Layout

- `crates/` Rust workspace: redact-core, -video, -models, -detect, -track, -pii, -render, -cli
- `apps/desktop/` (T22), `tools/eval/` (T15), `schemas/` (T05), `models/` (T06): placeholders

## Commands

```sh
cargo build --workspace
cargo test --workspace            # or: cargo nextest run --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
cargo run -p redact-cli -- --help
scripts/check-licences.sh         # cargo-deny licence gate (docs/licensing.md)
```

## Plan

Goals, plan and task list (GOALS.md, PLAN.md, TASKS.md) live in a planning folder outside this repo. Work one
task at a time, test first, and keep each PR to its task's scope.
