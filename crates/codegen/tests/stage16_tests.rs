use codegen::generate_project;
use ir::sentences::*;
use ir::types::*;
use serde_json::json;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "triadia-s16-test-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}
fn read_tree(dir: &Path) -> std::collections::BTreeMap<String, Vec<u8>> {
    let mut out = std::collections::BTreeMap::new();
    fn walk(root: &Path, dir: &Path, out: &mut std::collections::BTreeMap<String, Vec<u8>>) {
        for e in fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                if p.file_name().and_then(|n| n.to_str()) == Some(".godot") {
                    continue;
                }
                walk(root, &p, out);
            } else if p.is_file() {
                out.insert(
                    p.strip_prefix(root)
                        .unwrap()
                        .to_string_lossy()
                        .replace('\\', "/"),
                    fs::read(&p).unwrap(),
                );
            }
        }
    }
    walk(dir, dir, &mut out);
    out
}

fn base() -> (Project, String) {
    let p = ir::slice_project("proj-s16-cg", "جمله", "Sentence codegen");
    let target = p.scenes[0].nodes[0].id.clone();
    (p, target)
}

#[test]
fn sentence_and_card_edits_compile_to_identical_gdscript_hash() {
    let dir = temp_dir("parity");
    let (project, target) = base();
    let mut slots10 = BTreeMap::new();
    slots10.insert("who".into(), json!(target));
    slots10.insert("amount".into(), json!(10.0));
    let built = build_sentence_behavior(&project, "collect_coin", &slots10, "seed-a").unwrap();

    // Path A: start from sentence amount=10, then edit the card param to 7
    // through card-side sync (same effect as UpdateCard command).
    let mut a = project.clone();
    let mut a_behavior = built.clone();
    a_behavior.cards[1]
        .params
        .insert("value".into(), json!(7.0));
    a.behaviors.push(a_behavior);
    sync_behavior_sentences(&mut a);
    let a_b = a.behaviors.last().unwrap();
    assert!(a_b.sentence_fa.contains("۷"));

    // Path B: author the same sentence with amount=7 from the sentence side.
    let mut slots7 = BTreeMap::new();
    slots7.insert("who".into(), json!(target));
    slots7.insert("amount".into(), json!(7.0));
    let mut b = project.clone();
    b.behaviors
        .push(build_sentence_behavior(&project, "collect_coin", &slots7, "seed-a").unwrap());
    assert_eq!(
        ir::content_hash(&a).unwrap(),
        ir::content_hash(&b).unwrap(),
        "sentence-side and card-side edits must produce the identical IR"
    );

    let oa = dir.join("a");
    let ob = dir.join("b");
    let ra = generate_project(&a, None, &oa, None).unwrap();
    let rb = generate_project(&b, None, &ob, None).unwrap();
    assert_eq!(ra.generated_hash, rb.generated_hash);
    assert_eq!(read_tree(&oa), read_tree(&ob));
    // Deterministic repeated generation.
    let ra2 = generate_project(&a, None, &dir.join("a2"), None).unwrap();
    assert_eq!(ra2.generated_hash, ra.generated_hash);
    // The compiled script has the concrete card code from the sentence.
    let script = fs::read_to_string(oa.join("scripts/card_stacks.gd")).unwrap();
    assert!(script.contains("_card_add_score(7)"));
    assert!(script.contains("add_to_group(\"collectible\")"));
    assert!(script.contains(&format!("# CARD:{}:c2", a_b.id)));
    let mapping: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(oa.join("mapping.json")).unwrap()).unwrap();
    let cards = mapping["cards"].as_array().unwrap();
    let mine: Vec<&serde_json::Value> = cards
        .iter()
        .filter(|c| c["behaviorId"] == a_b.id.as_str())
        .collect();
    assert_eq!(mine.len(), 2);
    assert!(mine.iter().all(|c| c["sourceLine"].as_u64().is_some()));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn all_sentence_templates_emit_deterministic_godot_projects() {
    let dir = temp_dir("all");
    let (project, target) = base();
    for t in sentence_templates() {
        let mut slots = BTreeMap::new();
        for def in &t.slots {
            let v = match def.kind.as_str() {
                "entity_ref" => json!(target),
                "animation" => json!("idle"),
                "variable" => json!("coins"),
                "sound" => continue, // no audio asset in slice; skip this template's sound build below
                _ => def.default.clone(),
            };
            slots.insert(def.id.clone(), v);
        }
        let result = build_sentence_behavior(&project, &t.id, &slots, "s");
        if t.id == "collect_with_sound" {
            assert!(
                result.is_err(),
                "sound template must require an audio asset"
            );
            continue;
        }
        let b = result.unwrap_or_else(|e| panic!("{}: {}", t.id, e.message_en));
        let mut p = project.clone();
        p.behaviors.push(b);
        let r1 = generate_project(&p, None, &dir.join(format!("{}-1", t.id)), None).unwrap();
        let r2 = generate_project(&p, None, &dir.join(format!("{}-2", t.id)), None).unwrap();
        assert_eq!(r1.generated_hash, r2.generated_hash, "{}", t.id);
        let script = fs::read_to_string(
            dir.join(format!("{}-1", t.id))
                .join("scripts/card_stacks.gd"),
        )
        .unwrap();
        assert!(script.contains("# CARD:"), "{} missing markers", t.id);
    }
    let _ = fs::remove_dir_all(&dir);
}
