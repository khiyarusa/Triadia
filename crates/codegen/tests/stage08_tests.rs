use codegen::generate_project;
use std::fs;
use std::path::PathBuf;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "triadia-s08-test-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn generated_play_scripts_are_sandboxed_and_support_overlay_and_replay() {
    let dir = temp_dir("sandbox");
    let out = dir.join("godot");
    let project = ir::slice_project("proj-s08", "برش", "Slice");
    generate_project(&project, None, &out, None).unwrap();
    let live = fs::read_to_string(out.join("scripts/live_tweaks.gd")).unwrap();
    assert!(live.contains("--perf-overlay=1"));
    assert!(live.contains("--record-input="));
    assert!(live.contains("TRIADIA_PERF:"));
    assert!(live.contains("TRIADIA_REPLAY:"));
    assert!(live.contains("TRIADIA_TWEAK:"));
    let pg = fs::read_to_string(out.join("project.godot")).unwrap();
    assert!(pg.contains("PlayTweaks=\"*res://scripts/live_tweaks.gd\""));
    // Generated Play code must not open network sockets or shell out by default.
    let forbidden = [
        "HTTPRequest",
        "HTTPClient",
        "WebSocketPeer",
        "StreamPeerTCP",
        "PacketPeerUDP",
        "OS.execute",
        "OS.create_process",
        "OS.shell_open",
    ];
    let mut checked = 0usize;
    for entry in walk(&out) {
        if entry.extension().and_then(|e| e.to_str()) != Some("gd") {
            continue;
        }
        checked += 1;
        let text = fs::read_to_string(&entry).unwrap();
        for needle in forbidden {
            assert!(
                !text.contains(needle),
                "generated script {} uses forbidden {needle}",
                entry.display()
            );
        }
        // Absolute filesystem access is limited to the live-tweak/replay paths
        // explicitly passed by the editor over the command line.
        if let Some(pos) = text.find("FileAccess.open(") {
            let line = text[pos..].lines().next().unwrap_or("");
            assert!(
                line.contains("_replay_path")
                    || line.contains("\"user://")
                    || line.contains("res://"),
                "unexpected FileAccess.open in {}: {line}",
                entry.display()
            );
        }
    }
    assert!(
        checked >= 8,
        "expected generated gd scripts, checked {checked}"
    );
    let _ = fs::remove_dir_all(&dir);
}

fn walk(dir: &std::path::Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(cur) = stack.pop() {
        for entry in fs::read_dir(&cur).unwrap() {
            let p = entry.unwrap().path();
            if p.is_dir() {
                stack.push(p);
            } else {
                out.push(p);
            }
        }
    }
    out.sort();
    out
}
