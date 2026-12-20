# schemas

- `sidecar.v1.schema.json`: JSON Schema (draft 2020-12) of the sidecar file
  (`video.trustcloak.json`). It is generated from the Rust types in `crates/redact-core` and must
  not be edited by hand.

Regenerate after changing the sidecar types:

```sh
cargo run -p redact-core --example write-schema
```

A test (`committed_schema_matches_generated_schema`) fails if the committed file is stale.
