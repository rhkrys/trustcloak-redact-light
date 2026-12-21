# ADR 0003: Two passes and a JSON sidecar

Status: Accepted (2026-12)

## Context

Detection is slow; review and re-export must be fast. The user needs to unblur false positives,
add missed boxes and mark their own face without running detection again. We must never store
text read off the screen or any face data of bystanders, and when unsure we blur.

## Decision

- **Two passes.** Pass 1 (analyse) decodes, detects and tracks, and writes a sidecar file
  `video.trustcloak.json`. Review edits the sidecar. Pass 2 (render) applies the masks from the
  sidecar and encodes.
- **Sidecar schema v1** (`schemas/sidecar.v1.schema.json`, generated from `redact-core` types):
  - header: schema version, app version, source SHA-256, duration, frame rate, size, rotation,
    settings, and the models used (id, version, SHA-256);
  - tracks: id, class (`face`, `plate`, `text_pii`, `text_any`, `person_head`, `manual`), entity
    type for `text_pii` (`EMAIL`, `PHONE`, `CARD`, `IBAN`, `IP`, `URL_TOKEN`, `API_KEY`, and
    `ADDRESS`, `PERSON_NAME` for the v2 classifier),
    keyframes `[frame, x, y, w, h, conf]`, decision (`blur` by default or `keep`), decision
    source (`auto`, `creator_mark`, `guest_mark`, `user`) and min/max confidence;
  - revisions: numbered, timestamped lists of edits that are only ever appended.
- **Never stored:** recognised text, face embeddings, crops, thumbnails or any other face data.
  The types make this hard to get wrong:
  - unknown fields are rejected at every level;
  - every string is either a closed enum or one of three identifier patterns with a fixed
    maximum length (SHA-256 hex, model/profile id, numeric version);
  - a test walks the whole generated schema and fails if any string is outside that list,
    any object accepts extra properties, any list holds plain numbers instead of named object
    types (so there is nowhere to put an embedding vector), any tuple has a variable length,
    or any node accepts arbitrary values.
- **What the schema does not prove.** Identifiers and numbers (track ids, box coordinates,
  timestamps, model ids) could still be used to encode data by a hostile writer, and box
  positions and timings show where something was hidden. A sidecar is therefore a **private
  file**: writers MUST create it with owner-only permissions (mode `0600` on Unix, owner-only
  ACL on Windows). This is implemented with the file-writing code, not in the schema types.
  Model and profile ids will be limited to registry ids once the model registry exists.
- **Rust checks after parsing.** The JSON Schema describes the shape only. Cross-field rules
  are checked in Rust: decisions, keyframe order, confidence range, revision numbers and
  times, keyframes inside the video, and size limits (file bytes, tracks, keyframes per track,
  revisions, edits per revision, models). Error messages never repeat input
  values other than track ids.
- **Creator and guests are user-marked face tracks; everyone else is blurred.** The user marks
  face tracks as the creator (`creator_mark`, edit `mark_creator`) or as a guest who agreed to
  appear (`guest_mark`, edit `mark_guest`). Any number of tracks may carry either mark, because
  the tracker can split one person into several tracks; nothing tries to enforce "one person".
  v1 has no face recognition model and creates no embeddings.
- **Fail-safe rules in the types:** automatic decisions can never be `keep`; both marks mean
  `keep` and apply only to face tracks; both marks come only from the user, either at analysis time
  (for example CLI flags) or in review, never from automatic detection; setting a marked track back to `blur` clears the mark (source `user`);
  anything not decided is blurred.

## Consequences

- Re-export needs no detection; edits are cheap and reversible.
- The sidecar does not let anyone read back the hidden text, but it is still a private file
  (see above).
- Tracks are shared between the analysis list and the edited list, so an edit copies only
  the track it changes.
- Revisions grow the file over time; compaction, if ever needed, will be a new schema version.
- Any new field needs a schema change and a regenerated schema file (a test enforces this).

## Alternatives

- **Single pass**: simpler, but every edit means re-running detection.
- **Store OCR text for review**: nicer UI, but breaks the privacy rule.
- **SQLite project file**: good for huge projects, but harder to diff, validate and inspect.
- **Mutable decisions without history**: smaller, but loses the audit trail of review edits.
