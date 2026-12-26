use codegen::generate_project;
use ir::types::Preset;
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::time::Instant;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "triadia-s07-test-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn godot_binary() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("TRIADIA_GODOT_BIN") {
        let path = PathBuf::from(p);
        if path.exists() {
            return Some(path);
        }
    }
    let home = std::env::var("HOME").ok()?;
    let p = PathBuf::from(home)
        .join(".cache/triadia/tools/godot-4.8-stable/Godot_v4.8-stable_linux.x86_64");
    if p.exists() {
        Some(p)
    } else {
        None
    }
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn input_map_rebinding_gamepad_layers_and_slice_scripts() {
    let dir = temp_dir("rebind");
    let mut project = ir::slice_project("proj-rebind", "بازتعریف", "Rebind");
    project
        .settings
        .input
        .insert("jump".into(), vec!["E".into(), "Space".into()]);
    project
        .settings
        .input
        .insert("dash".into(), vec!["F".into()]);
    let out = dir.join("godot");
    generate_project(&project, None, &out, None).unwrap();
    let pg = fs::read_to_string(out.join("project.godot")).unwrap();
    assert!(pg.contains("[layer_names]"));
    assert!(pg.contains("3d_physics/layer_1=\"World — جهان\""));
    assert!(pg.contains("3d_physics/layer_2=\"Player — بازیکن\""));
    assert!(pg.contains("3d_physics/layer_5=\"Pickup — جمع‌کردنی\""));
    // jump action contains E (69), Space (32) and gamepad button 0.
    let jump_block = pg
        .split("jump={")
        .nth(1)
        .unwrap()
        .split("}\n")
        .next()
        .unwrap();
    assert!(jump_block.contains("physical_keycode\":69"));
    assert!(jump_block.contains("physical_keycode\":32"));
    assert!(jump_block.contains("InputEventJoypadButton"));
    assert!(pg.contains("dash={"));
    assert!(pg.contains("physical_keycode\":70"));
    // movement actions include joypad axis + dpad events.
    assert!(pg.contains("axis\":0,\"axis_value\":-1.0"));
    assert!(pg.contains("axis\":0,\"axis_value\":1.0"));
    assert!(pg.contains("axis\":1,\"axis_value\":-1.0"));
    assert!(pg.contains("axis\":1,\"axis_value\":1.0"));

    let player_gd = fs::read_to_string(out.join("scripts/player_controller.gd")).unwrap();
    assert!(player_gd.contains("push_force"));
    assert!(player_gd.contains("_try_step_up"));
    assert!(player_gd.contains("TRIADIA_ANIM"));
    let cam_gd = fs::read_to_string(out.join("scripts/third_person_camera.gd")).unwrap();
    assert!(cam_gd.contains("aim_offset"));
    assert!(cam_gd.contains("intersect_ray"));
    let hud_gd = fs::read_to_string(out.join("scripts/hud.gd")).unwrap();
    assert!(hud_gd.contains("TouchStickStub"));
    assert!(hud_gd.contains("has_won"));
    assert!(hud_gd.contains("TRIADIA_LOCALE"));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn headless_playthrough_reaches_goal_with_measured_controller_params() {
    let Some(godot) = godot_binary() else {
        if std::env::var("TRIADIA_REQUIRE_GODOT").ok().as_deref() == Some("1") {
            panic!("Godot binary required for stage 07 playthrough but not found");
        }
        eprintln!("skipping playthrough: Godot binary not found");
        return;
    };
    let dir = temp_dir("play");
    let mut project = ir::slice_project("proj-play", "برش بازی", "Slice play");
    project.settings.preset = Preset::Weak;
    let out = dir.join("godot");
    generate_project(&project, None, &out, None).unwrap();
    let import = Command::new(&godot)
        .args(["--headless", "--path"])
        .arg(&out)
        .arg("--import")
        .output()
        .unwrap();
    assert!(import.status.success());
    let script = repo_root().join("scripts/godot-playthrough.gd");
    let started = Instant::now();
    let run = Command::new(&godot)
        .args(["--headless", "--fixed-fps", "60", "--path"])
        .arg(&out)
        .args(["--script"])
        .arg(&script)
        .output()
        .unwrap();
    let wall_ms = started.elapsed().as_millis();
    let stdout = String::from_utf8_lossy(&run.stdout);
    let stderr = String::from_utf8_lossy(&run.stderr);
    let combined = format!("{stdout}\n{stderr}");
    eprintln!("playthrough wall {wall_ms} ms\n{combined}");
    assert!(run.status.success(), "playthrough failed: {combined}");
    assert!(
        combined.contains("TRIADIA_PLAYTEST_WIN"),
        "no win: {combined}"
    );
    assert!(combined.contains("TRIADIA_PLAYTEST_SCORE:1"));
    assert!(combined.contains("TRIADIA_PLAYTEST_CHECKPOINT:reached=true"));
    assert!(combined.contains("TRIADIA_PLAYTEST_RESPAWN"));
    assert!(combined.contains("TRIADIA_PLAYTEST_PUSH"));
    assert!(combined.contains("TRIADIA_PLAYTEST_PLATFORM"));
    assert!(combined.contains("TRIADIA_ANIM:walk"));
    assert!(combined.contains("TRIADIA_ANIM:jump"));
    assert!(combined.contains("TRIADIA_ANIM:idle"));
    assert!(!combined.contains("SCRIPT ERROR"));
    assert!(!combined.contains("PLAYTEST_FAIL"));
    // Jump height and speed measurements near IR values (1.6 m, 4.5 m/s).
    let jump_line = combined
        .lines()
        .find(|l| l.starts_with("TRIADIA_PLAYTEST_JUMP_HEIGHT:"))
        .unwrap();
    let jump: f64 = jump_line.split(':').nth(1).unwrap().parse().unwrap();
    assert!((1.4..=1.8).contains(&jump), "jump height {jump}");
    let speed_line = combined
        .lines()
        .find(|l| l.starts_with("TRIADIA_PLAYTEST_SPEED:"))
        .unwrap();
    let speed: f64 = speed_line.split(':').nth(1).unwrap().parse().unwrap();
    assert!((4.0..=5.0).contains(&speed), "speed {speed}");
    let _ = fs::remove_dir_all(&dir);
}
