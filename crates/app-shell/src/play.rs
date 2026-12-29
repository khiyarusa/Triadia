use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const ALLOWED_RESOLUTIONS: [&str; 4] = ["960x540", "1280x720", "1600x900", "1920x1080"];

pub const TWEAKABLE_PROPERTIES: [&str; 24] = [
    "walk_speed",
    "run_speed",
    "acceleration",
    "jump_height",
    "gravity",
    "coyote_time",
    "jump_buffer",
    "step_offset",
    "slope_limit_deg",
    "push_force",
    "distance",
    "height",
    "smoothing",
    "avoid_walls",
    "fov",
    "light_energy",
    "omni_range",
    "spot_range",
    "spot_angle",
    "value",
    "visible",
    "position_x",
    "position_y",
    "position_z",
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PlayFailure {
    pub code: String,
    pub message_fa: String,
    pub message_en: String,
}

#[cfg(not(unix))]
fn pid_alive(_pid: u32) -> bool {
    false
}

impl PlayFailure {
    pub fn new(code: &str, fa: impl Into<String>, en: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message_fa: fa.into(),
            message_en: en.into(),
        }
    }
}

pub struct PlayBuffer {
    pub lines: Vec<String>,
    pub running: bool,
    pub exit_code: Option<i32>,
    pub finished_ms: Option<u64>,
    pub stop_requested: bool,
}

#[derive(Clone)]
pub struct PlaySession {
    pub pid: u32,
    pub started_ms: u64,
    pub resolution: String,
    pub weak_simulation: bool,
    pub perf_overlay: bool,
    pub replay_path: Option<PathBuf>,
    pub log_path: PathBuf,
    pub buffer: Arc<Mutex<PlayBuffer>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MappedLine {
    pub raw: String,
    pub severity: String,
    pub entity_id: Option<String>,
    pub node_path: Option<String>,
    pub message_fa: String,
    pub message_en: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub behavior_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card_type: Option<String>,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn append_log_line(log: &Arc<Mutex<File>>, buffer: &Arc<Mutex<PlayBuffer>>, line: String) {
    {
        let mut buf = buffer.lock().unwrap();
        if buf.lines.len() >= 4000 {
            buf.lines.remove(0);
        }
        buf.lines.push(line.clone());
    }
    if let Ok(mut f) = log.lock() {
        let _ = writeln!(f, "{line}");
        let _ = f.flush();
    }
}

fn reader_thread<R: std::io::Read + Send + 'static>(
    stream: R,
    log: Arc<Mutex<File>>,
    buffer: Arc<Mutex<PlayBuffer>>,
) {
    thread::spawn(move || {
        let reader = BufReader::new(stream);
        for line in reader.lines() {
            match line {
                Ok(l) => append_log_line(&log, &buffer, l),
                Err(_) => break,
            }
        }
    });
}

#[allow(clippy::too_many_arguments)]
pub fn spawn_play(
    godot_bin: &Path,
    gen_dir: &Path,
    log_path: &Path,
    resolution: &str,
    weak_simulation: bool,
    perf_overlay: bool,
    replay_path: Option<&Path>,
    extra_user_args: &[String],
) -> Result<PlaySession, PlayFailure> {
    if !ALLOWED_RESOLUTIONS.contains(&resolution) {
        return Err(PlayFailure::new(
            "PLAY_BAD_RESOLUTION",
            format!("اندازهٔ پنجرهٔ «{resolution}» مجاز نیست."),
            format!("Resolution \"{resolution}\" is not allowed."),
        ));
    }
    if !godot_bin.exists() {
        return Err(PlayFailure::new(
            "GODOT_BINARY_MISSING",
            "فایل اجرایی گودو 4.8 پیدا نشد؛ اول اسکریپت fetch-godot.sh رو اجرا کن.",
            "The pinned Godot 4.8 binary was not found; run scripts/fetch-godot.sh first.",
        ));
    }
    if !gen_dir.join("project.godot").exists() {
        return Err(PlayFailure::new(
            "PLAY_NO_GENERATED_PROJECT",
            "پروژهٔ گودوی تولیدشده پیدا نشد؛ اول کد تولید کن.",
            "The generated Godot project was not found; generate code first.",
        ));
    }
    api_log(log_path);
    let mut cmd = Command::new(godot_bin);
    cmd.current_dir(gen_dir)
        .arg("--path")
        .arg(gen_dir)
        .arg("--resolution")
        .arg(resolution)
        .arg("--position")
        .arg("40,40")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if weak_simulation {
        cmd.arg("--rendering-method").arg("gl_compatibility");
    }
    if let Ok(driver) = std::env::var("TRIADIA_PLAY_RENDER_DRIVER") {
        if !driver.is_empty() {
            cmd.arg("--rendering-driver").arg(driver);
        }
    }
    if std::env::var("TRIADIA_PLAY_DUMMY_AUDIO").ok().as_deref() == Some("1") {
        cmd.arg("--audio-driver").arg("Dummy");
    }
    let mut user_args: Vec<String> = extra_user_args.to_vec();
    if perf_overlay {
        user_args.push("--perf-overlay=1".into());
    }
    if let Some(replay) = replay_path {
        if let Some(parent) = replay.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::write(replay, "");
        user_args.push(format!("--record-input={}", replay.display()));
    }
    if !user_args.is_empty() {
        cmd.arg("--");
        for arg in &user_args {
            cmd.arg(arg);
        }
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    let mut child = cmd.spawn().map_err(|e| {
        PlayFailure::new(
            "PLAY_SPAWN_FAILED",
            format!("اجرای گودو ممکن نشد: {e}"),
            format!("Could not start Godot: {e}"),
        )
    })?;
    let pid = child.id();
    let started_ms = now_ms();
    let log_file = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(log_path)
        .map_err(|e| {
            PlayFailure::new(
                "PLAY_LOG_FAILED",
                format!("ساخت فایل لاگ اجرا ممکن نشد: {e}"),
                format!("Could not create the Play log file: {e}"),
            )
        })?;
    let log = Arc::new(Mutex::new(log_file));
    let buffer = Arc::new(Mutex::new(PlayBuffer {
        lines: Vec::new(),
        running: true,
        exit_code: None,
        finished_ms: None,
        stop_requested: false,
    }));
    if let Some(stdout) = child.stdout.take() {
        reader_thread(stdout, log.clone(), buffer.clone());
    }
    if let Some(stderr) = child.stderr.take() {
        reader_thread(stderr, log.clone(), buffer.clone());
    }
    let buf_wait = buffer.clone();
    let log_wait = log.clone();
    thread::spawn(move || {
        let code = child.wait().ok().and_then(|s| s.code());
        append_log_line(
            &log_wait,
            &buf_wait,
            format!("TRIADIA_PLAY_EXIT:{}", code.unwrap_or(-1)),
        );
        let mut b = buf_wait.lock().unwrap();
        b.running = false;
        b.exit_code = code;
        b.finished_ms = Some(now_ms());
    });
    Ok(PlaySession {
        pid,
        started_ms,
        resolution: resolution.to_string(),
        weak_simulation,
        perf_overlay,
        replay_path: replay_path.map(|p| p.to_path_buf()),
        log_path: log_path.to_path_buf(),
        buffer,
    })
}

fn api_log(path: &Path) {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
}

#[cfg(unix)]
fn pid_alive(pid: u32) -> bool {
    Path::new(&format!("/proc/{pid}")).exists()
}

#[cfg(unix)]
fn collect_descendants(pid: u32) -> Vec<u32> {
    let mut out = Vec::new();
    let task_dir = PathBuf::from(format!("/proc/{pid}/task"));
    let mut children = Vec::new();
    if let Ok(entries) = fs::read_dir(&task_dir) {
        for entry in entries.flatten() {
            let path = entry.path().join("children");
            if let Ok(raw) = fs::read_to_string(path) {
                for token in raw.split_whitespace() {
                    if let Ok(child) = token.parse::<u32>() {
                        children.push(child);
                    }
                }
            }
        }
    }
    for child in children {
        out.extend(collect_descendants(child));
        out.push(child);
    }
    out
}

#[cfg(unix)]
fn signal_pid(pid: u32, signal: &str) -> bool {
    Command::new("kill")
        .arg(signal)
        .arg(pid.to_string())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// Stop the Play process tree cleanly, verify no orphan remains, and mark the
/// session as user-stopped (not a crash).
pub fn stop_play(session: &PlaySession) -> (bool, bool) {
    {
        let mut b = session.buffer.lock().unwrap();
        b.stop_requested = true;
        if !b.running {
            return (false, false);
        }
    }
    let pid = session.pid;
    #[cfg(unix)]
    {
        let tree = collect_descendants(pid);
        for target in tree.iter().rev() {
            let _ = signal_pid(*target, "-TERM");
        }
        let _ = signal_pid(pid, "-TERM");
        for _ in 0..25 {
            if !session.buffer.lock().unwrap().running {
                break;
            }
            thread::sleep(Duration::from_millis(40));
        }
        if session.buffer.lock().unwrap().running {
            let tree = collect_descendants(pid);
            for target in tree.iter().rev() {
                let _ = signal_pid(*target, "-KILL");
            }
            let _ = signal_pid(pid, "-KILL");
            for _ in 0..25 {
                if !session.buffer.lock().unwrap().running {
                    break;
                }
                thread::sleep(Duration::from_millis(40));
            }
        }
    }
    #[cfg(not(unix))]
    {
        let _ = Command::new("taskkill")
            .args(["/PID", &pid.to_string(), "/T", "/F"])
            .status();
        thread::sleep(Duration::from_millis(200));
    }
    let orphan = pid_alive(pid);
    (!orphan, orphan)
}

pub fn focus_window(pid: u32) -> (bool, String) {
    if std::env::var("DISPLAY").unwrap_or_default().is_empty() {
        return (
            false,
            "No display server; focus is only available on a desktop session.".into(),
        );
    }
    let search = Command::new("xdotool")
        .args(["search", "--onlyvisible", "--pid", &pid.to_string()])
        .output();
    match search {
        Ok(out) if out.status.success() => {
            let ids = String::from_utf8_lossy(&out.stdout);
            if let Some(id) = ids.lines().map(str::trim).find(|l| !l.is_empty()) {
                let act = Command::new("xdotool")
                    .args(["windowactivate", "--sync", id])
                    .status();
                if let Ok(s) = act {
                    if s.success() {
                        return (true, format!("Focused Godot window {id}"));
                    }
                }
                // No window manager (e.g. Xvfb): fall back to direct X focus.
                let focus = Command::new("xdotool").args(["windowfocus", id]).status();
                if let Ok(s) = focus {
                    if s.success() {
                        return (true, format!("Focused Godot window {id} (windowfocus)"));
                    }
                }
            }
            (false, "Could not activate the Godot window.".into())
        }
        _ => (false, "xdotool could not find the Godot window.".into()),
    }
}

/// Map raw Godot log lines back to IR entities using mapping.json, flagging
/// errors/warnings with bilingual guidance.
pub fn map_log_lines(lines: &[String], mapping_json: &str) -> Vec<MappedLine> {
    let mut matchers: Vec<(String, String, String)> = Vec::new();
    let mut scripts: BTreeMap<String, String> = BTreeMap::new();
    if let Ok(value) = serde_json::from_str::<Value>(mapping_json) {
        if let Some(entities) = value.get("entities").and_then(|e| e.as_object()) {
            for (entity_id, entry) in entities {
                let node_path = entry
                    .get("nodePath")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                if !node_path.is_empty() {
                    matchers.push((node_path.clone(), entity_id.clone(), node_path.clone()));
                }
                if let Some(script) = entry.get("script").and_then(|v| v.as_str()) {
                    scripts
                        .entry(script.to_string())
                        .or_insert_with(|| entity_id.clone());
                }
            }
        }
    }
    for (script, entity_id) in scripts {
        matchers.push((script, entity_id, String::new()));
    }
    matchers.sort_by(|a, b| b.0.len().cmp(&a.0.len()).then(a.0.cmp(&b.0)));

    // Stage 15: card stack mapping (key -> target entity, node path, type and
    // generated source line in scripts/card_stacks.gd).
    #[derive(Clone)]
    struct CardMap {
        entity_id: String,
        node_path: Option<String>,
        card_type: String,
    }
    let mut cards: BTreeMap<String, CardMap> = BTreeMap::new();
    let mut cards_by_line: BTreeMap<u64, String> = BTreeMap::new();
    if let Ok(value) = serde_json::from_str::<Value>(mapping_json) {
        if let Some(arr) = value.get("cards").and_then(|c| c.as_array()) {
            for entry in arr {
                let (Some(bid), Some(cid)) = (
                    entry.get("behaviorId").and_then(|v| v.as_str()),
                    entry.get("cardId").and_then(|v| v.as_str()),
                ) else {
                    continue;
                };
                let key = format!("{bid}:{cid}");
                let source_line = entry.get("sourceLine").and_then(|v| v.as_u64());
                cards.insert(
                    key.clone(),
                    CardMap {
                        entity_id: entry
                            .get("targetNodeId")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string(),
                        node_path: entry
                            .get("nodePath")
                            .and_then(|v| v.as_str())
                            .map(|s| s.to_string()),
                        card_type: entry
                            .get("cardType")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string(),
                    },
                );
                if let Some(line) = source_line {
                    cards_by_line.insert(line, key);
                }
            }
        }
    }

    let mut previous_error = false;
    lines
        .iter()
        .map(|raw| {
            let lower = raw.to_ascii_lowercase();
            let trimmed = raw.trim_start();
            let severity = if lower.contains("script error")
                || lower.contains("error:")
                || lower.starts_with("error")
            {
                "error"
            } else if lower.contains("warning:") || lower.starts_with("warning") {
                "warning"
            } else if previous_error
                && (lower.contains(" at:")
                    || lower.contains("gdscript backtrace")
                    || lower.contains("backtrace")
                    || trimmed.starts_with('[')
                    || trimmed.contains("(res://"))
            {
                "error"
            } else {
                "info"
            };
            previous_error = severity == "error";
            // Card runtime error / breakpoint / generated source line mapping.
            let mut card_key: Option<String> = None;
            let mut card_note: Option<String> = None;
            if let Some(rest) = raw.split("TRIADIA_CARD_ERROR:").nth(1) {
                let mut parts = rest.splitn(3, ':');
                if let (Some(bid), Some(cid)) = (parts.next(), parts.next()) {
                    card_key = Some(format!("{bid}:{cid}"));
                    card_note = Some(parts.next().unwrap_or("card runtime error").to_string());
                }
            } else if let Some(rest) = raw.split("TRIADIA_CARD_BREAK:").nth(1) {
                let mut parts = rest.splitn(2, ':');
                if let (Some(bid), Some(cid)) = (parts.next(), parts.next()) {
                    card_key = Some(format!("{bid}:{cid}"));
                    card_note = Some("breakpoint".to_string());
                }
            } else if lower.contains("card_stacks.gd:") {
                if let Some(line_no) = raw.split("card_stacks.gd:").nth(1).and_then(|rest| {
                    rest.chars()
                        .take_while(|c| c.is_ascii_digit())
                        .collect::<String>()
                        .parse::<u64>()
                        .ok()
                }) {
                    card_key = cards_by_line.get(&line_no).cloned();
                }
            }
            let card = card_key.as_ref().and_then(|k| cards.get(k));
            let found = matchers
                .iter()
                .find(|(needle, _, _)| !needle.is_empty() && raw.contains(needle.as_str()));
            let entity_id = card
                .map(|c| c.entity_id.clone())
                .filter(|s| !s.is_empty())
                .or_else(|| found.map(|(_, id, _)| id.clone()));
            let node_path = card
                .and_then(|c| c.node_path.clone())
                .or_else(|| found.map(|(_, _, p)| p.clone()).filter(|p| !p.is_empty()));
            let card_type = card.map(|c| c.card_type.clone());
            let (fa, en) = if let (Some(key), Some(c)) = (&card_key, card) {
                let cid = key.split_once(':').map(|x| x.1).unwrap_or(key);
                if raw.contains("TRIADIA_CARD_BREAK:") {
                    (
                        format!("نقطهٔ توقف کارت {cid} ({}) در اجرا رسید.", c.card_type),
                        format!(
                            "Card breakpoint {cid} ({}) was reached in Play.",
                            c.card_type
                        ),
                    )
                } else {
                    (
                        format!(
                            "خطای کارت {cid} ({}) در اجرای بازی: {}؛ کارتش رو در ویرایشگر باز کن.",
                            c.card_type,
                            card_note.clone().unwrap_or_else(|| "خطای اجرا".into())
                        ),
                        format!(
                            "Card {} ({}) runtime error: {}; open it in the editor.",
                            cid,
                            c.card_type,
                            card_note.clone().unwrap_or_else(|| "runtime error".into())
                        ),
                    )
                }
            } else {
                match (severity, &entity_id, &node_path) {
                    ("error", Some(id), Some(path)) => (
                        format!("خطای اجرای بازی نزدیک «{id}» ({path})؛ توی ویرایشگر انتخابش کن."),
                        format!(
                        "Runtime error near \"{id}\" ({path}); select it in the editor to inspect."
                    ),
                    ),
                    ("error", Some(id), None) => (
                        format!("خطای اسکریپت نزدیک «{id}»؛ توی ویرایشگر انتخابش کن."),
                        format!("Script error near \"{id}\"; select it in the editor to inspect."),
                    ),
                    ("error", _, _) => (
                        "خطای اجرایی در گودو رخ داد؛ خط فنی پایین رو ببین.".into(),
                        "The game hit a Godot runtime error; see the technical line below.".into(),
                    ),
                    ("warning", Some(id), _) => (
                        format!("هشدار اجرای بازی نزدیک «{id}»."),
                        format!("Play warning near \"{id}\"."),
                    ),
                    ("warning", _, _) => (
                        "هشدار اجرای بازی در گودو.".into(),
                        "Godot Play warning.".into(),
                    ),
                    _ => (String::new(), String::new()),
                }
            };
            let behavior_id = card_key
                .as_ref()
                .and_then(|k| k.split_once(':').map(|x| x.0.to_string()));
            let card_id = card_key
                .as_ref()
                .and_then(|k| k.split_once(':').map(|x| x.1.to_string()));
            MappedLine {
                raw: raw.clone(),
                severity: severity.into(),
                entity_id,
                node_path,
                message_fa: fa,
                message_en: en,
                behavior_id,
                card_id,
                card_type,
            }
        })
        .collect()
}

pub fn crash_messages(exit_code: Option<i32>) -> (String, String) {
    let code = exit_code.unwrap_or(-1);
    (
        format!("بازی با کد خطای {code} بسته شد؛ لاگ اجرا رو ببین و دوباره امتحان کن."),
        format!("The game closed with exit code {code}; check the Play log and try again."),
    )
}

/// Validate and write a non-persistent live tweak into the project's
/// .triadia/play_tweaks.json file (polled by the generated PlayTweaks autoload).
pub fn write_tweak(
    project_dir: &Path,
    entity_id: &str,
    property: &str,
    value: &Value,
) -> Result<Value, PlayFailure> {
    if !TWEAKABLE_PROPERTIES.contains(&property) {
        return Err(PlayFailure::new(
            "TWEAK_PROPERTY_NOT_ALLOWED",
            format!("پارامتر «{property}» برای تغییر زنده مجاز نیست."),
            format!("Property \"{property}\" is not allowed for live tweaks."),
        ));
    }
    let valid_value = match property {
        "avoid_walls" | "visible" => value.is_boolean(),
        "position_x" | "position_y" | "position_z" => {
            value.as_f64().map(|v| v.is_finite()).unwrap_or(false)
        }
        _ => value
            .as_f64()
            .map(|v| v.is_finite())
            .unwrap_or_else(|| value.is_boolean()),
    };
    if !valid_value {
        return Err(PlayFailure::new(
            "TWEAK_VALUE_INVALID",
            "مقدار تغییر زنده معتبر نیست.",
            "The live tweak value is not valid.",
        ));
    }
    let dir = project_dir.join(".triadia");
    fs::create_dir_all(&dir).map_err(|e| {
        PlayFailure::new(
            "TWEAK_WRITE_FAILED",
            format!("نوشتن کانال تغییر زنده ممکن نشد: {e}"),
            format!("Could not write the live tweak channel: {e}"),
        )
    })?;
    let path = dir.join("play_tweaks.json");
    let mut root: Value = fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .filter(|v| v.get("tweaks").map(|t| t.is_object()).unwrap_or(false))
        .unwrap_or_else(|| json!({ "tweaks": {} }));
    if let Some(entities) = root.get_mut("tweaks").and_then(|v| v.as_object_mut()) {
        let entry = entities
            .entry(entity_id.to_string())
            .or_insert_with(|| json!({}));
        if let Some(obj) = entry.as_object_mut() {
            obj.insert(property.to_string(), value.clone());
        }
    }
    let tmp = dir.join("play_tweaks.json.tmp");
    fs::write(
        &tmp,
        serde_json::to_string_pretty(&root).unwrap_or_else(|_| "{}".into()),
    )
    .map_err(|e| {
        PlayFailure::new(
            "TWEAK_WRITE_FAILED",
            format!("نوشتن کانال تغییر زنده ممکن نشد: {e}"),
            format!("Could not write the live tweak channel: {e}"),
        )
    })?;
    fs::rename(&tmp, &path).map_err(|e| {
        PlayFailure::new(
            "TWEAK_WRITE_FAILED",
            format!("نوشتن کانال تغییر زنده ممکن نشد: {e}"),
            format!("Could not write the live tweak channel: {e}"),
        )
    })?;
    Ok(json!({
        "applied": true,
        "persistent": false,
        "entityId": entity_id,
        "property": property,
        "value": value,
        "noteFa": "فقط تا وقتی بازی در حال اجراست اعمال می‌شه و توی IR ذخیره نمی‌شه.",
        "noteEn": "Applies only while Play is running and is not saved to the IR.",
    }))
}

/// Run a Godot helper script (capture/parity) with a timeout. Wraps in
/// xvfb-run when no display is available on Linux.
#[allow(clippy::too_many_arguments)]
pub fn run_godot_script(
    godot_bin: &Path,
    gen_dir: &Path,
    script_path: &Path,
    out_png: &Path,
    width: u32,
    height: u32,
    language: &str,
    user_args: &[String],
) -> Result<String, PlayFailure> {
    if !godot_bin.exists() {
        return Err(PlayFailure::new(
            "GODOT_BINARY_MISSING",
            "فایل اجرایی گودو 4.8 پیدا نشد.",
            "The pinned Godot 4.8 binary was not found.",
        ));
    }
    if let Some(parent) = out_png.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let resolution = format!("{width}x{height}");
    let display_available = !std::env::var("DISPLAY").unwrap_or_default().is_empty();
    let mut args: Vec<String> = Vec::new();
    if !display_available && cfg!(unix) {
        args.push("-a".into());
        args.push("-s".into());
        args.push(format!("-screen 0 {resolution}x24"));
    }
    let launch = if !display_available && cfg!(unix) {
        args.push(godot_bin.to_string_lossy().to_string());
        "xvfb-run".to_string()
    } else {
        godot_bin.to_string_lossy().to_string()
    };
    args.extend([
        "--path".into(),
        gen_dir.to_string_lossy().to_string(),
        "--rendering-driver".into(),
        "opengl3".into(),
        "--audio-driver".into(),
        "Dummy".into(),
        "--resolution".into(),
        resolution.clone(),
        "--language".into(),
        language.to_string(),
        "--script".into(),
        script_path.to_string_lossy().to_string(),
        "--".into(),
        out_png.to_string_lossy().to_string(),
    ]);
    args.extend(user_args.iter().cloned());
    let mut cmd = Command::new(&launch);
    cmd.args(&args)
        .env("LP_NUM_THREADS", "1")
        .env("LIBGL_ALWAYS_SOFTWARE", "1")
        .current_dir(gen_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd.spawn().map_err(|e| {
        PlayFailure::new(
            "CAPTURE_SPAWN_FAILED",
            format!("اجرای گودو برای عکس‌برداری ممکن نشد: {e}"),
            format!("Could not start Godot for capture: {e}"),
        )
    })?;
    let deadline = std::time::Instant::now() + Duration::from_secs(60);
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let output = child.wait_with_output().map_err(|e| {
                    PlayFailure::new(
                        "CAPTURE_FAILED",
                        format!("خروجی عکس‌برداری خونده نشد: {e}"),
                        format!("Could not read the capture output: {e}"),
                    )
                })?;
                let text = format!(
                    "{}{}",
                    String::from_utf8_lossy(&output.stdout),
                    String::from_utf8_lossy(&output.stderr)
                );
                if !status.success() || !out_png.exists() {
                    return Err(PlayFailure::new(
                        "CAPTURE_FAILED",
                        "عکس‌برداری از نمای گودو انجام نشد؛ لاگ عکس‌برداری رو ببین.",
                        "The Godot capture failed; check the capture log.",
                    ));
                }
                return Ok(text);
            }
            Ok(None) => {
                if std::time::Instant::now() > deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(PlayFailure::new(
                        "CAPTURE_TIMEOUT",
                        "عکس‌برداری از گودو طول کشید و متوقف شد.",
                        "Godot capture timed out and was stopped.",
                    ));
                }
                thread::sleep(Duration::from_millis(40));
            }
            Err(e) => {
                return Err(PlayFailure::new(
                    "CAPTURE_FAILED",
                    format!("وضعیت گودو خونده نشد: {e}"),
                    format!("Could not read the Godot status: {e}"),
                ));
            }
        }
    }
}

pub fn godot_binary_path() -> PathBuf {
    if let Ok(p) = std::env::var("TRIADIA_GODOT_BIN") {
        return PathBuf::from(p);
    }
    let home = std::env::var("HOME").unwrap_or_default();
    PathBuf::from(home).join(".cache/triadia/tools/godot-4.8-stable/Godot_v4.8-stable_linux.x86_64")
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAPPING: &str = r#"{
        "entities": {
            "player-1": {"nodePath": "Main/Player_abcdef12", "script": "res://scripts/player_controller.gd"},
            "star-1": {"nodePath": "Main/Star1_11111111", "script": "res://scripts/collectible.gd"}
        }
    }"#;

    #[test]
    fn log_mapping_maps_script_and_node_paths_to_entities() {
        let lines = vec![
            "SCRIPT ERROR: Invalid access".into(),
            "   at: _physics_process (res://scripts/player_controller.gd:85)".into(),
            "ERROR: Something near Main/Star1_11111111 failed".into(),
            "WARNING: General warning".into(),
            "TRIADIA_LOCALE:fa".into(),
        ];
        let mapped = map_log_lines(&lines, MAPPING);
        assert_eq!(mapped[1].severity, "error");
        assert_eq!(mapped[1].entity_id.as_deref(), Some("player-1"));
        assert!(mapped[1].message_fa.contains("player-1"));
        assert!(mapped[1].message_en.contains("player-1"));
        assert_eq!(mapped[2].entity_id.as_deref(), Some("star-1"));
        assert_eq!(mapped[2].node_path.as_deref(), Some("Main/Star1_11111111"));
        assert_eq!(mapped[3].severity, "warning");
        assert_eq!(mapped[4].severity, "info");
        assert!(mapped[2].message_fa.contains("star-1"));
    }

    #[test]
    fn tweak_validation_and_file_roundtrip() {
        let dir = std::env::temp_dir().join(format!("triadia-tweak-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let res = write_tweak(&dir, "player-1", "walk_speed", &json!(6.5)).unwrap();
        assert_eq!(res["applied"], true);
        assert_eq!(res["persistent"], false);
        let raw = fs::read_to_string(dir.join(".triadia/play_tweaks.json")).unwrap();
        let parsed: Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(parsed["tweaks"]["player-1"]["walk_speed"], 6.5);
        let bad = write_tweak(&dir, "player-1", "script", &json!("evil")).unwrap_err();
        assert_eq!(bad.code, "TWEAK_PROPERTY_NOT_ALLOWED");
        let bad_val = write_tweak(&dir, "player-1", "walk_speed", &json!("fast")).unwrap_err();
        assert_eq!(bad_val.code, "TWEAK_VALUE_INVALID");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn crash_messages_are_bilingual() {
        let (fa, en) = crash_messages(Some(139));
        assert!(fa.contains("139"));
        assert!(en.contains("139"));
        assert_ne!(fa, en);
    }
}
