# ADR 0001: Stack

Status: Accepted (2026-12)

## Context

The app runs on a YouTuber's own laptop (macOS, Windows, Linux). It must ship as one small
installer with no Python, no server and no telemetry, and every dependency must allow MIT
redistribution and commercial use.

## Decision

- **Core and CLI in Rust** (edition 2024, toolchain pinned in `rust-toolchain.toml`), as a Cargo
  workspace of small crates: `redact-core`, `-video`, `-models`, `-detect`, `-track`, `-pii`,
  `-render`, `-cli`.
- **Desktop app: Tauri v2 + Svelte + TypeScript**, added later. The UI calls the core through
  in-process Tauri commands, so there is no local web server to secure.
- **Inference: `ort`** (ONNX Runtime bindings) with CPU first and optional CoreML, DirectML or
  CUDA execution providers. Models are ONNX files with pinned SHA-256.
- Serialization with `serde`/`serde_json`, JSON Schema with `schemars`, errors with `thiserror`.
- Python is allowed only for dev tools (evaluation, synthetic clips) and is never shipped.

## Consequences

- One native binary per platform; small installer; memory safety without a garbage collector.
- Some best-in-class NLP tools are Python-only, so name and address detection waits for v2
  (see ADR 0005).
- ONNX Runtime is a native library; its build and licence (MIT) are tracked with the models.

## Alternatives

- **Python + PyInstaller**: easiest ML ecosystem, but large installers and slow start-up.
- **Electron**: familiar UI stack, but a much larger download and a bundled browser to patch.
- **`tract` instead of `ort`**: pure Rust, but not every model converts; kept as a fallback to
  evaluate.
