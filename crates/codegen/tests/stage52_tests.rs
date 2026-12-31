use codegen::generate_project;
use ir::gallery::*;
use ir::types::*;
use std::fs;
use std::path::Path;
use std::process::Command;

fn temp_dir(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "triadia-s52-test-{tag}-{}-{}",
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
#[test]
fn stage52_gallery_samples_generate_deterministically_on_weak() {
    let dir = temp_dir("det");
    for sample in gallery_samples() {
        let mut p =
            build_sample_project("proj-s52-cg", sample.id, sample.title_fa, sample.title_en)
                .unwrap();
        p.settings.preset = Preset::Weak;
        let a = dir.join(format!("{}_a", sample.id));
        let b = dir.join(format!("{}_b", sample.id));
        let r1 = generate_project(&p, None, &a, None).unwrap();
        let r2 = generate_project(&p, None, &b, None).unwrap();
        assert_eq!(r1.generated_hash, r2.generated_hash, "{}", sample.id);
        assert_eq!(read_tree(&a), read_tree(&b));
        assert!(r1.files.contains(&"project.godot".to_string()));
    }
    let _ = fs::remove_dir_all(&dir);
}
#[test]
fn stage52_gallery_platformer_headless_godot_opens() {
    let godot = std::env::var("TRIADIA_GODOT_BIN")
        .ok()
        .map(std::path::PathBuf::from)
        .filter(|p| p.exists())
        .or_else(|| {
            std::env::var("HOME")
                .ok()
                .map(|h| {
                    std::path::PathBuf::from(h).join(
                        ".cache/triadia/tools/godot-4.8-stable/Godot_v4.8-stable_linux.x86_64",
                    )
                })
                .filter(|p| p.exists())
        });
    let Some(godot) = godot else {
        if std::env::var("TRIADIA_REQUIRE_GODOT").ok().as_deref() == Some("1") {
            panic!("Godot required for stage 52");
        }
        return;
    };
    let dir = temp_dir("godot");
    let mut p =
        build_sample_project("proj-s52-gd", "platformer_hop", "پلتفرمر", "Platformer").unwrap();
    p.settings.preset = Preset::Weak;
    let out = dir.join("godot");
    generate_project(&p, None, &out, None).unwrap();
    let imp = Command::new(&godot)
        .env("XDG_DATA_HOME", dir.join("xdg-import"))
        .args(["--headless", "--path"])
        .arg(&out)
        .arg("--import")
        .output()
        .unwrap();
    assert!(imp.status.success());
    let run = Command::new(&godot)
        .env("XDG_DATA_HOME", dir.join("xdg-run"))
        .args([
            "--headless",
            "--path",
            out.to_str().unwrap(),
            "--language",
            "fa",
            "--quit-after",
            "40",
            "--",
            "--skip-menu=1",
        ])
        .output()
        .unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(
        !text.contains("SCRIPT ERROR") && !text.contains("Parse Error"),
        "{text}"
    );
    let _ = fs::remove_dir_all(&dir);
}
