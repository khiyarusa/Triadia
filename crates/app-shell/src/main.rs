use app_shell::datadir::AppPaths;
use app_shell::logging::init_logging;
use app_shell::projects::headless_smoke;
use app_shell::server::{serve, AppState};
use std::path::PathBuf;

fn resolve_ui_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("TRIADIA_UI_DIR") {
        return PathBuf::from(dir);
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            let beside = parent.join("ui/dist");
            if beside.is_dir() {
                return beside;
            }
            if let Some(grand) = parent.parent() {
                let nested = grand.join("ui/dist");
                if nested.is_dir() {
                    return nested;
                }
            }
        }
    }
    PathBuf::from("ui/dist")
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut data_dir: Option<PathBuf> = None;
    let mut port: u16 = std::env::var("TRIADIA_PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(4173);
    let mut smoke = false;
    let mut index = 1;
    while index < args.len() {
        match args[index].as_str() {
            "--data-dir" => {
                index += 1;
                data_dir = args.get(index).map(PathBuf::from);
            }
            "--port" => {
                index += 1;
                port = args.get(index).and_then(|p| p.parse().ok()).unwrap_or(4173);
            }
            "--smoke-test" => smoke = true,
            "--help" | "-h" => {
                println!("Triadia shell\n  --data-dir <dir>  --port <port>  --smoke-test");
                return;
            }
            other => {
                eprintln!("unknown argument: {other}");
                std::process::exit(2);
            }
        }
        index += 1;
    }

    let paths = data_dir
        .map(AppPaths::new)
        .unwrap_or_else(AppPaths::default_location);
    if let Err(e) = paths.ensure_layout() {
        eprintln!("could not prepare data dir: {e}");
        std::process::exit(1);
    }
    init_logging(paths.log_file());

    if smoke {
        match headless_smoke(&paths.root) {
            Ok(message) => {
                println!("{message}");
                return;
            }
            Err(e) => {
                eprintln!("smoke test failed: {e}");
                std::process::exit(1);
            }
        }
    }

    let ui_dir = resolve_ui_dir();
    let state = match AppState::new(paths, ui_dir) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("startup failed: {e}");
            std::process::exit(1);
        }
    };
    let addr = format!("127.0.0.1:{port}");
    println!("Triadia shell listening on http://{addr}");
    if let Err(e) = serve(&addr, state) {
        eprintln!("server error: {e}");
        std::process::exit(1);
    }
}
