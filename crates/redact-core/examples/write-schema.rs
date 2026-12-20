//! Regenerates `schemas/sidecar.v1.schema.json` from the Rust types.
//!
//! Run: `cargo run -p redact-core --example write-schema`

use std::path::Path;

fn main() -> std::io::Result<()> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schemas/sidecar.v1.schema.json");
    std::fs::write(&path, redact_core::sidecar::schema_json_pretty())?;
    println!("wrote {}", path.display());
    Ok(())
}
