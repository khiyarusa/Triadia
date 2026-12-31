use std::fs;
use std::time::Instant;

fn bench<F: FnMut()>(name: &str, iters: u32, mut f: F) -> (String, f64) {
    // warmup
    for _ in 0..3 {
        f();
    }
    let t0 = Instant::now();
    for _ in 0..iters {
        f();
    }
    let ms = t0.elapsed().as_secs_f64() * 1000.0 / iters as f64;
    (name.to_string(), ms)
}

fn rss_kb() -> u64 {
    fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines().find(|l| l.starts_with("VmRSS:")).map(|l| {
                l.split_whitespace()
                    .nth(1)
                    .and_then(|v| v.parse::<u64>().ok())
                    .unwrap_or(0)
            })
        })
        .unwrap_or(0)
}

fn main() {
    let tag = std::env::args().nth(1).unwrap_or_else(|| "run".into());
    let mut results = Vec::new();
    let project = ir::slice_project("proj-bench", "بنچ", "Bench");
    results.push(bench("canonical_hash_slice", 2000, || {
        let _ = ir::content_hash(&project).unwrap();
    }));
    results.push(bench("canonical_json_slice", 2000, || {
        let _ = ir::save_canonical(&project).unwrap();
    }));
    let json = ir::save_canonical(&project).unwrap();
    results.push(bench("parse_project_bytes_slice", 2000, || {
        let _ = ir::parse_project_bytes(json.as_bytes()).unwrap();
    }));
    results.push(bench("validate_project_slice", 500, || {
        let _ = ir::validate_project(&project);
    }));
    results.push(bench("create_slice_project", 2000, || {
        let _ = ir::slice_project("proj-bench-x", "بنچ", "Bench");
    }));
    // Search/filter panels hot path (node list + string search).
    let scene_nodes = project.scenes[0].nodes.clone();
    results.push(bench("search_nodes_slice", 5000, || {
        let _ = scene_nodes
            .iter()
            .filter(|n| n.name.to_lowercase().contains("crate"))
            .count();
    }));
    // Agent tool lookup hot path.
    results.push(bench("agent_tool_lookup", 20000, || {
        let _ = agent_tools::tool("run_bots");
        let _ = ir::agent_tools::tool_tier("run_bots");
    }));
    // Codegen generation on weak preset (small sample project).
    let dir = std::env::temp_dir().join(format!("triadia-bench-{}-{}", std::process::id(), tag));
    let _ = fs::remove_dir_all(&dir);
    let mut weak = ir::slice_project("proj-bench-cg", "بنچ", "Bench");
    weak.settings.preset = ir::types::Preset::Weak;
    let t0 = Instant::now();
    for i in 0..5 {
        let out = dir.join(format!("g{i}"));
        let _ = codegen::generate_project(&weak, None, &out, None).unwrap();
    }
    let gen_ms = t0.elapsed().as_secs_f64() * 1000.0 / 5.0;
    results.push(("codegen_generate_weak".to_string(), gen_ms));
    // Startup-ish: app state/store creation on a temp data dir.
    let data =
        std::env::temp_dir().join(format!("triadia-bench-data-{}-{}", std::process::id(), tag));
    let _ = fs::remove_dir_all(&data);
    let paths = app_shell::datadir::AppPaths::new(&data);
    let t0 = Instant::now();
    let state =
        app_shell::server::AppState::new(paths, std::path::PathBuf::from("ui/dist")).unwrap();
    let startup_ms = t0.elapsed().as_secs_f64() * 1000.0;
    results.push(("app_state_startup".to_string(), startup_ms));
    let _ = state;
    let rss = rss_kb();
    let _ = fs::remove_dir_all(&dir);
    let _ = fs::remove_dir_all(&data);
    let out_dir = std::path::PathBuf::from("docs/evidence/stage-56");
    let _ = fs::create_dir_all(&out_dir);
    let mut json_out = serde_json::Map::new();
    json_out.insert("tag".into(), serde_json::json!(tag));
    json_out.insert("rssKb".into(), serde_json::json!(rss));
    json_out.insert("memoryBudgetMb".into(), serde_json::json!(512));
    json_out.insert("startupBudgetMs".into(), serde_json::json!(1500));
    json_out.insert("startupTargetMs".into(), serde_json::json!(800));
    let map: serde_json::Map<String, serde_json::Value> = results
        .iter()
        .map(|(n, ms)| (n.clone(), serde_json::json!((ms * 1000.0).round() / 1000.0)))
        .collect();
    json_out.insert("benchmarksMs".into(), serde_json::Value::Object(map));
    let path = out_dir.join(format!("bench-{tag}.json"));
    let _ = fs::write(
        &path,
        serde_json::to_string_pretty(&serde_json::Value::Object(json_out)).unwrap() + "\n",
    );
    for (n, ms) in &results {
        println!("{n}: {ms:.3} ms");
    }
    println!("rssKb: {rss} startupMs: {startup_ms:.3}");
}
