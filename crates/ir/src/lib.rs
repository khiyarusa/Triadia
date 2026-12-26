//! Triadia intermediate representation (IR).
//!
//! One IR document is the single source of truth for the editor preview,
//! deterministic Godot codegen, agent tools and project save files.

/// Renameable product name. Tentative and unconfirmed; never add a suffix.
pub const PRODUCT_NAME: &str = "Triadia";
pub const IR_SCHEMA_VERSION: u32 = 1;

/// Content hash used for scene identity and undo equality checks.
pub fn hash_bytes(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex().to_string()
}
