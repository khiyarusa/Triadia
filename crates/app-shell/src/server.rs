use crate::datadir::AppPaths;
use crate::logging::{log_event, read_tail};
use crate::projects::ProjectStore;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use tiny_http::{Header, Method, Request, Response, Server, StatusCode};

pub struct AppState {
    pub paths: AppPaths,
    pub store: ProjectStore,
    pub ui_dir: PathBuf,
}

impl AppState {
    pub fn new(paths: AppPaths, ui_dir: PathBuf) -> Result<Self, String> {
        paths.ensure_layout().map_err(|e| e.to_string())?;
        Ok(Self {
            store: ProjectStore::new(paths.clone()),
            paths,
            ui_dir,
        })
    }
}

pub fn serve(addr: &str, state: AppState) -> Result<(), String> {
    let server = Server::http(addr).map_err(|e| format!("could not bind {addr}: {e}"))?;
    log_event("info", "server.listen", &[("addr", addr)]);
    for request in server.incoming_requests() {
        handle(request, &state);
    }
    Ok(())
}

fn json_header() -> Header {
    Header::from_bytes(
        &b"Content-Type"[..],
        &b"application/json; charset=utf-8"[..],
    )
    .unwrap()
}

fn respond_json(request: Request, status: u16, body: &Value) {
    let text = body.to_string();
    let response = Response::from_string(text)
        .with_status_code(StatusCode(status))
        .with_header(json_header());
    let _ = request.respond(response);
}

fn read_body(request: &mut Request) -> Result<Vec<u8>, String> {
    let mut buf = Vec::new();
    request
        .as_reader()
        .read_to_end(&mut buf)
        .map_err(|e| e.to_string())?;
    Ok(buf)
}

fn mime_for(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "ttf" => "font/ttf",
        "woff2" => "font/woff2",
        "json" => "application/json; charset=utf-8",
        "ico" => "image/x-icon",
        _ => "application/octet-stream",
    }
}

fn serve_static(request: Request, ui_dir: &Path, url_path: &str) {
    let clean = url_path.trim_start_matches('/');
    if clean.contains("..") {
        let _ = request.respond(Response::from_string("bad path").with_status_code(400));
        return;
    }
    let mut candidate = ui_dir.join(clean);
    if clean.is_empty() || !candidate.is_file() {
        candidate = ui_dir.join("index.html");
    }
    match fs::read(&candidate) {
        Ok(bytes) => {
            let header =
                Header::from_bytes(&b"Content-Type"[..], mime_for(&candidate).as_bytes()).unwrap();
            let cache = Header::from_bytes(&b"Cache-Control"[..], &b"no-cache"[..]).unwrap();
            let _ = request.respond(
                Response::from_data(bytes)
                    .with_header(header)
                    .with_header(cache),
            );
        }
        Err(_) => {
            let _ = request.respond(
                Response::from_string("UI build not found. Run `bun run build` in ui/.")
                    .with_status_code(404),
            );
        }
    }
}

fn handle(mut request: Request, state: &AppState) {
    let method = request.method().clone();
    let url = request.url().to_string();
    let path = url.split('?').next().unwrap_or(&url).to_string();

    if !path.starts_with("/api/") {
        if method == Method::Get {
            serve_static(request, &state.ui_dir, &path);
        } else {
            let _ =
                request.respond(Response::from_string("method not allowed").with_status_code(405));
        }
        return;
    }

    if method == Method::Get && path == "/api/health" {
        respond_json(
            request,
            200,
            &json!({
                "productName": ir::PRODUCT_NAME,
                "version": env!("CARGO_PKG_VERSION"),
                "irVersion": ir::IR_SCHEMA_VERSION,
                "godotPin": "4.8-stable",
                "layoutVersion": crate::datadir::LAYOUT_VERSION,
            }),
        );
        return;
    }

    if method == Method::Get && path == "/api/logs" {
        let lines = read_tail(&state.paths.log_file(), 200);
        respond_json(request, 200, &json!({ "lines": lines }));
        return;
    }

    if method == Method::Get && path == "/api/projects" {
        respond_json(request, 200, &json!({ "projects": state.store.list() }));
        return;
    }

    if method == Method::Post && path == "/api/projects" {
        let raw = match read_body(&mut request) {
            Ok(b) => b,
            Err(e) => {
                respond_json(request, 400, &json!({"error": e}));
                return;
            }
        };
        let body: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
        let name_fa = body
            .get("nameFa")
            .and_then(|v| v.as_str())
            .unwrap_or("بازی تازه");
        let name_en = body
            .get("nameEn")
            .and_then(|v| v.as_str())
            .unwrap_or("New game");
        match state.store.create_blank(name_fa, name_en) {
            Ok(project) => {
                log_event("info", "project.create", &[("id", &project.id)]);
                respond_json(request, 201, &json!({ "project": project }));
            }
            Err(e) => respond_json(request, 500, &json!({ "error": e })),
        }
        return;
    }

    if method == Method::Get && path.starts_with("/api/projects/") {
        let id = path.trim_start_matches("/api/projects/").to_string();
        match state.store.load(&id) {
            Ok(project) => respond_json(request, 200, &json!({ "project": project })),
            Err(e) => respond_json(request, 404, &json!({ "error": e })),
        }
        return;
    }

    if method == Method::Post && path.starts_with("/api/projects/") && path.ends_with("/save") {
        let id = path
            .trim_start_matches("/api/projects/")
            .trim_end_matches("/save")
            .trim_end_matches('/')
            .to_string();
        let raw = match read_body(&mut request) {
            Ok(b) => b,
            Err(e) => {
                respond_json(request, 400, &json!({"error": e}));
                return;
            }
        };
        let body: Value = match serde_json::from_slice(&raw) {
            Ok(v) => v,
            Err(e) => {
                respond_json(request, 400, &json!({"error": e.to_string()}));
                return;
            }
        };
        let project_value = body.get("project").cloned().unwrap_or(body);
        match serde_json::from_value::<ir::Project>(project_value) {
            Ok(mut project) => {
                if project.id != id {
                    respond_json(request, 400, &json!({"error": "project id mismatch"}));
                    return;
                }
                project.ir_version = ir::IR_SCHEMA_VERSION;
                let issues = ir::validate_project(&project);
                if ir::has_errors(&issues) {
                    // Saving a loaded-and-edited copy must still reject hard errors,
                    // but a deliberate migration/save path only warns.
                    respond_json(
                        request,
                        422,
                        &json!({"error": "invalid project", "issues": issues}),
                    );
                    return;
                }
                match state.store.save(&project) {
                    Ok(()) => {
                        log_event("info", "project.save", &[("id", &project.id)]);
                        respond_json(request, 200, &json!({ "ok": true }));
                    }
                    Err(e) => respond_json(request, 500, &json!({ "error": e })),
                }
            }
            Err(e) => respond_json(request, 400, &json!({"error": e.to_string()})),
        }
        return;
    }

    let _ = request.respond(Response::from_string("not found").with_status_code(404));
}

#[cfg(test)]
mod tests {
    #[test]
    fn health_payload_shape() {
        // Pure check on the health constants used by the server route.
        assert_eq!(ir::PRODUCT_NAME, "Triadia");
        assert_eq!(ir::IR_SCHEMA_VERSION, 1);
    }
}
