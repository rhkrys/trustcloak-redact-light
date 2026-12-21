# ADR 0005: TextClassifier trait and local helper protocol

Status: Accepted (2026-12)

## Context

v1 finds personal details in on-screen text with patterns (e-mail, phone, card, IBAN, IP,
token URLs, API keys). Street addresses and names need NLP; the best tools today are Python
(for example Presidio with spaCy). The main installer must stay Python-free, and recognised
text must never be written to disk or logs.

## Decision

- `redact-core` defines **`TextClassifier`**: `classify(&mut self, text: &str, out: &mut
  Vec<EntityMatch>)` appends matches (entity type, byte range, score) and **never the text**. The v1 pattern
  classifier implements it in Rust.
- v2 adds an address and name check in one of two forms, chosen by evaluation:
  **A.** a small permissively licensed model run in-process through `ort`; or
  **B.** an optional, separately installed helper program run as a **local child process**.
- **Helper protocol (option B)**: JSON Lines over the child's stdin/stdout, UTF-8, one object per
  line, one request in flight at a time.
  - Start-up: the helper writes
    `{"protocol":1,"entity_types":["ADDRESS","PERSON_NAME"]}`.
  - Request: `{"id":7,"text":"..."}`.
  - Response: `{"id":7,"matches":[{"entity_type":"ADDRESS","start":0,"end":18,"score":0.91}]}`
    with byte offsets into the UTF-8 text, or `{"id":7,"error":"<static code>"}`.
  - Shutdown: the app closes stdin; the helper exits.
- **Rules for the helper:** no network access, no files written, nothing logged that contains
  input text (stderr carries only static messages), strings held in memory only for the request.
  The app starts it with an argument list (no shell), a cleared environment except what it
  needs, and a time limit per request. If the helper fails or times out, the app treats the line
  as sensitive and blurs it (fail safe).
- `EntityType` already includes `ADDRESS` and `PERSON_NAME` for v2, so the v2 classifier
  needs no schema change. The enum is `#[non_exhaustive]`; any further type comes with a
  sidecar schema update.

## Consequences

- v1 ships with no Python and the same trait serves v1 patterns, a Rust model, or the helper.
- Text crosses a process boundary only through an anonymous pipe, never a file or socket.
- The helper is a separate download with its own licence review.

## Alternatives

- **Embed Python**: large installer, hard to sign, against the "no Python" goal.
- **Local HTTP server for the helper**: opens a port that other programs could reach.
- **Return the matched substrings**: easier to debug, but moves text into more places.
