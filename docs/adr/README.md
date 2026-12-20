# Architecture decision records

Short records of decisions that shape TrustCloak Redact Light. Each has Context, Decision,
Consequences and Alternatives. To change a decision, add a new ADR that supersedes the old one;
do not rewrite history.

| ADR | Title | Status |
|---|---|---|
| [0001](0001-stack.md) | Stack: Rust core and CLI, Tauri v2 desktop app, `ort` for inference | Accepted |
| [0002](0002-ffmpeg.md) | ffmpeg as a separate LGPL program over pipes; no OpenH264 in v1 | Accepted |
| [0003](0003-sidecar.md) | Two-pass pipeline with a JSON sidecar and append-only revisions | Accepted |
| [0004](0004-extension-boundary.md) | Extension boundary at crate level through traits | Accepted |
| [0005](0005-text-classifier-protocol.md) | `TextClassifier` trait and local JSON protocol for the v2 helper | Accepted |
