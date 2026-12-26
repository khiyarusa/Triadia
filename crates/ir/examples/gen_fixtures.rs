//! Regenerates golden IR fixtures. Run with `cargo run -p ir --example gen_fixtures`.
use std::fs;
use std::path::Path;

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures");
    fs::create_dir_all(&root).unwrap();

    let legacy_raw = fs::read_to_string(root.join("v0_legacy.json")).unwrap();
    let project = ir::parse_project_bytes(legacy_raw.as_bytes()).unwrap();
    let canonical = ir::canonical_json(&project).unwrap();
    fs::write(
        root.join("v0_legacy.migrated.json"),
        format!("{canonical}\n"),
    )
    .unwrap();
    let hash = ir::content_hash(&project).unwrap();
    fs::write(root.join("v0_legacy.hash"), format!("{hash}\n")).unwrap();

    let full = ir::full_fixture_project();
    let full_canonical = ir::canonical_json(&full).unwrap();
    fs::write(
        root.join("full_scene.canonical.json"),
        format!("{full_canonical}\n"),
    )
    .unwrap();
    let full_hash = ir::content_hash(&full).unwrap();
    fs::write(root.join("full_scene.hash"), format!("{full_hash}\n")).unwrap();

    let blank = ir::blank_project("proj-blank", "بازی تازه", "New game");
    let blank_canonical = ir::canonical_json(&blank).unwrap();
    fs::write(
        root.join("blank.canonical.json"),
        format!("{blank_canonical}\n"),
    )
    .unwrap();

    println!("golden fixtures written to {}", root.display());
}
