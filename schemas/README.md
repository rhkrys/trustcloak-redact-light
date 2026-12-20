# schemas

- `sidecar.v1.schema.json`: JSON Schema (draft 2020-12) of the sidecar file
  (`video.trustcloak.json`). It is generated from the Rust types in `crates/redact-core` and must
  not be edited by hand.

Regenerate after changing the sidecar types:

```sh
cargo run -p redact-core --example write-schema
```

A test (`committed_schema_matches_generated_schema`) fails if the committed file is stale.

The schema checks the shape of a sidecar: field names, closed sets of values, identifier
patterns and fixed-length keyframe tuples. It **cannot express cross-field rules**, for example
"automatic decisions never keep a track", "creator marks only apply to face tracks", keyframe
order, the min/max confidence matching the keyframes, revision numbering, keyframes lying
inside the video, or size limits. Passing schema validation alone does not make a file valid;
load sidecars with `redact_core::sidecar::Sidecar::from_json`, which checks all of these.
