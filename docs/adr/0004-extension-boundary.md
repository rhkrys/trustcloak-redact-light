# ADR 0004: Extension boundary at crate level

Status: Accepted (2026-12)

## Context

TrustCloak Redact Light is free and MIT-licensed. A separate commercial TrustCloak product adds
features for other markets. Rust has no stable runtime plug-in ABI, and we do not want the
open-source app to load unknown native code.

## Decision

- The boundary is **at crate level**. `redact-core` defines small, stable traits:
  `FrameSource`, `OutputSink`, `Profile`, `EventHook`, `Detector`, `TextClassifier`.
- The open-source crates implement them (in later tasks) for local files, MP4 output, the `default` and `safety`
  profiles, a no-op or local-log hook, and the v1 face, plate and text-pattern detectors.
- Other projects (including the commercial product) are separate Rust projects that **depend on
  these crates** and build their own binaries. **The open-source code never depends on private
  code**, and nothing here loads plug-ins at run time.
- **Out of scope for this repository:** live stream sources, an encrypted-original vault and
  audited unlock, webhooks and audit logs, industry profiles, hosted deployment. The traits leave
  room for them; no code for them lives here.
- Trait errors use `PluginError`. Its variants hold only static strings, an `io::ErrorKind`
  or an already sanitised sidecar error; there is no source chain that could carry an
  arbitrary message, so implementations cannot leak recognised text through errors. Events
  carry stages and counts only.
- Traits are object-safe and `Send + Sync`. Per-frame calls reuse caller buffers: a source
  fills a caller-owned `Frame`, and detectors and classifiers append to a caller-owned `Vec`.

## Consequences

- Trait changes are breaking changes for downstream projects; keep traits small and add methods
  with defaults where possible.
- Downstream products choose their own release cadence and licences for their own code.
- No dynamic loading means no plug-in security surface in the free app.

## Alternatives

- **Dynamic libraries (`cdylib`) loaded at run time**: no stable Rust ABI, more attack surface.
- **WebAssembly plug-ins**: safe sandbox, but too slow for per-frame video work today.
- **Feature flags in one repo**: would put private code in a public tree.
