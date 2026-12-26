use crate::datadir::AppPaths;
use crate::logging::{log_event, read_tail};
use crate::projects::ProjectStore;
use command_bus::{Actor, BusError, Command, CommandBus};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tiny_http::{Header, Method, Request, Response, Server, StatusCode};

pub struct AppState {
    pub paths: AppPaths,
    pub store: ProjectStore,
    pub ui_dir: PathBuf,
    pub buses: Mutex<BTreeMap<String, CommandBus>>,
}

impl AppState {
    pub fn new(paths: AppPaths, ui_dir: PathBuf) -> Result<Self, String> {
        paths.ensure_layout().map_err(|e| e.to_string())?;
        Ok(Self {
            store: ProjectStore::new(paths.clone()),
            paths,
            ui_dir,
            buses: Mutex::new(BTreeMap::new()),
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
    let no_store = Header::from_bytes(&b"Cache-Control"[..], &b"no-store"[..]).unwrap();
    let response = Response::from_string(text)
        .with_status_code(StatusCode(status))
        .with_header(json_header())
        .with_header(no_store);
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
        let template = body
            .get("template")
            .and_then(|v| v.as_str())
            .unwrap_or("blank");
        match state.store.create_from_template(template, name_fa, name_en) {
            Ok(project) => {
                log_event("info", "project.create", &[("id", &project.id)]);
                respond_json(request, 201, &json!({ "project": project }));
            }
            Err(e) => respond_json(request, 500, &json!({ "error": e })),
        }
        return;
    }

    if path.starts_with("/api/projects/") {
        let rest = path.trim_start_matches("/api/projects/");
        let mut parts = rest.split('/');
        let id = parts.next().unwrap_or("").to_string();
        let tail: Vec<&str> = parts.collect();
        if id.is_empty() {
            respond_json(request, 400, &json!({"error": "missing project id"}));
            return;
        }
        let action = tail.join("/");

        if method == Method::Get && action.is_empty() {
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let issues = ir::validate_project(bus.project());
                    let history = bus.history_summary();
                    let audit: Vec<_> =
                        bus.audit_entries().iter().rev().take(50).cloned().collect();
                    respond_json(
                        request,
                        200,
                        &json!({
                            "project": bus.project(),
                            "issues": issues,
                            "history": history,
                            "audit": audit,
                            "hash": bus.project_hash(),
                        }),
                    );
                }
                Err((status, err)) => respond_json(request, status, &err),
            }
            return;
        }

        if method == Method::Get && action == "history" {
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => respond_json(
                    request,
                    200,
                    &json!({
                        "history": bus.history_summary(),
                        "audit": bus.audit_entries(),
                        "hash": bus.project_hash(),
                    }),
                ),
                Err((status, err)) => respond_json(request, status, &err),
            }
            return;
        }

        if method == Method::Post && action == "commands/preview" {
            let raw = match read_body(&mut request) {
                Ok(b) => b,
                Err(e) => {
                    respond_json(request, 400, &json!({"error": e}));
                    return;
                }
            };
            let body: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
            let commands = match parse_commands(&body) {
                Ok(c) => c,
                Err(e) => {
                    respond_json(request, 400, &json!({"error": e}));
                    return;
                }
            };
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => match bus.preview_transaction(&commands) {
                    Ok(preview) => respond_json(request, 200, &json!({ "preview": preview })),
                    Err(err) => respond_bus_error(request, &err),
                },
                Err((status, err)) => respond_json(request, status, &err),
            }
            return;
        }

        if method == Method::Post && action == "commands" {
            let raw = match read_body(&mut request) {
                Ok(b) => b,
                Err(e) => {
                    respond_json(request, 400, &json!({"error": e}));
                    return;
                }
            };
            let body: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
            let commands = match parse_commands(&body) {
                Ok(c) => c,
                Err(e) => {
                    respond_json(request, 400, &json!({"error": e}));
                    return;
                }
            };
            let confirmed = body
                .get("confirmed")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let actor: Actor = body
                .get("actor")
                .cloned()
                .and_then(|v| serde_json::from_value(v).ok())
                .unwrap_or_else(Actor::user);
            let coalesce = body
                .get("coalesceKey")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let mut txn = bus.begin(actor);
                    if coalesce.is_some() {
                        txn.set_coalesce_key(coalesce);
                    }
                    let result = txn.stage_batch(commands).and_then(|_| {
                        let bus_ref: &mut CommandBus = bus;
                        // stage_batch held no borrow; commit swaps atomically.
                        let staged = bus_ref;
                        let txn = txn;
                        txn.commit(staged, confirmed)
                    });
                    match result {
                        Ok(outcome) => {
                            if let Err(e) = state.store.save(bus.project()) {
                                log_event("error", "project.save", &[("id", &id), ("error", &e)]);
                                respond_json(request, 500, &json!({"error": e}));
                                return;
                            }
                            log_event(
                                "info",
                                "project.command",
                                &[("id", &id), ("hash", &outcome.hash)],
                            );
                            let issues = ir::validate_project(bus.project());
                            respond_json(
                                request,
                                200,
                                &json!({
                                    "outcome": outcome,
                                    "issues": issues,
                                    "history": bus.history_summary(),
                                    "hash": bus.project_hash(),
                                }),
                            );
                        }
                        Err(err) => respond_bus_error(request, &err),
                    }
                }
                Err((status, err)) => respond_json(request, status, &err),
            }
            return;
        }

        if method == Method::Post && (action == "undo" || action == "redo") {
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let result = if action == "undo" {
                        bus.undo()
                    } else {
                        bus.redo()
                    };
                    match result {
                        Ok(_) => {
                            if let Err(e) = state.store.save(bus.project()) {
                                respond_json(request, 500, &json!({"error": e}));
                                return;
                            }
                            log_event(
                                "info",
                                "project.history",
                                &[("id", &id), ("action", &action)],
                            );
                            respond_json(
                                request,
                                200,
                                &json!({
                                    "project": bus.project(),
                                    "issues": ir::validate_project(bus.project()),
                                    "history": bus.history_summary(),
                                    "hash": bus.project_hash(),
                                    "audit": bus.audit_entries().iter().rev().take(20).cloned().collect::<Vec<_>>(),
                                }),
                            );
                        }
                        Err(err) => respond_bus_error(request, &err),
                    }
                }
                Err((status, err)) => respond_json(request, status, &err),
            }
            return;
        }

        if method == Method::Post && action == "save" {
            respond_json(
                request,
                405,
                &json!({
                    "error": {
                        "code": "USE_COMMAND_BUS",
                        "messageFa": "ذخیرهٔ مستقیم پروژه بسته‌ست؛ همهٔ تغییرها باید از مسیر فرمان‌ها برن.",
                        "messageEn": "Direct project saving is closed; all changes must go through the Command Bus."
                    }
                }),
            );
            return;
        }
    }

    let _ = request.respond(Response::from_string("not found").with_status_code(404));
}

fn ensure_bus<'a>(
    state: &AppState,
    buses: &'a mut BTreeMap<String, CommandBus>,
    id: &str,
) -> Result<&'a mut CommandBus, (u16, Value)> {
    if !buses.contains_key(id) {
        let project = state.store.load(id).map_err(|e| {
            (
                404u16,
                json!({"error": {"code": "PROJECT_NOT_FOUND", "messageFa": "این پروژه پیدا نشد.", "messageEn": e}}),
            )
        })?;
        let audit_path = state
            .store
            .project_dir(id)
            .join(".triadia")
            .join("audit.jsonl");
        let bus = CommandBus::with_audit_path(project, audit_path)
            .map_err(|e| (500u16, json!({"error": e})))?;
        buses.insert(id.to_string(), bus);
    }
    Ok(buses.get_mut(id).unwrap())
}

fn parse_commands(body: &Value) -> Result<Vec<Command>, String> {
    if let Some(arr) = body.get("commands").and_then(|v| v.as_array()) {
        return serde_json::from_value(Value::Array(arr.clone()))
            .map_err(|e| format!("invalid commands: {e}"));
    }
    if let Some(cmd) = body.get("command") {
        let one: Command =
            serde_json::from_value(cmd.clone()).map_err(|e| format!("invalid command: {e}"))?;
        return Ok(vec![one]);
    }
    let one: Command =
        serde_json::from_value(body.clone()).map_err(|e| format!("invalid command: {e}"))?;
    Ok(vec![one])
}

fn respond_bus_error(request: Request, err: &BusError) {
    let status = match err.code.as_str() {
        "CONFIRMATION_REQUIRED" | "STALE_TRANSACTION" => 409,
        "VALIDATION_FAILED" => 422,
        "NOTHING_TO_UNDO" | "NOTHING_TO_REDO" => 404,
        _ => 400,
    };
    respond_json(request, status, &json!({ "error": err }));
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
