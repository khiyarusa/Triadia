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

    if method == Method::Get && path == "/api/registry/sources" {
        respond_json(
            request,
            200,
            &json!({ "sources": asset_pipeline::registry::sources() }),
        );
        return;
    }

    if method == Method::Get && path == "/api/agent/tools" {
        respond_json(request, 200, &json!({ "tools": agent_tools::catalogue() }));
        return;
    }

    if method == Method::Get && path == "/api/registry/search" {
        let q = parse_query(&url);
        let query = q.get("q").cloned().unwrap_or_default();
        let source = q
            .get("source")
            .cloned()
            .filter(|s| !s.is_empty() && s != "all");
        let kind = q
            .get("kind")
            .cloned()
            .filter(|k| !k.is_empty() && k != "all");
        let limit = q
            .get("limit")
            .and_then(|l| l.parse::<usize>().ok())
            .unwrap_or(20)
            .clamp(1, 50);
        let client = asset_pipeline::registry::RegistryClient::new(&state.paths.cache);
        let mut items = client.search(&query, source.as_deref(), kind.as_deref());
        items.truncate(limit);
        let verified_at = asset_pipeline::registry::bundled_snapshot()
            .map(|s| s.verified_at)
            .unwrap_or_default();
        log_event(
            "info",
            "registry.search",
            &[("q", &query), ("count", &items.len().to_string())],
        );
        respond_json(
            request,
            200,
            &json!({
                "items": items,
                "verifiedAt": verified_at,
                "offlineFallback": false,
                "sources": asset_pipeline::registry::sources(),
            }),
        );
        return;
    }

    if method == Method::Get && path == "/api/registry/thumb" {
        let q = parse_query(&url);
        let id = q.get("id").cloned().unwrap_or_default();
        let client = asset_pipeline::registry::RegistryClient::new(&state.paths.cache);
        if let Some((bytes, mime)) = asset_pipeline::registry::cached_thumbnail(&client, &id) {
            respond_bytes(request, 200, bytes, &mime, None);
        } else {
            respond_json(
                request,
                404,
                &json!({"error": {"code": "THUMB_NOT_FOUND", "messageFa": "تصویر بندانگشتی در دسترس نیست.", "messageEn": "Thumbnail is not available."}}),
            );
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

        if method == Method::Get && action == "assets" {
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let project = bus.project();
                    let manifest = asset_pipeline::load_manifest(&state.store.project_dir(&id));
                    let preset = format!("{:?}", project.settings.preset).to_ascii_lowercase();
                    let issues =
                        asset_pipeline::budget::budget_issues(project, &manifest.records, &preset);
                    let limits = asset_pipeline::budget::preset_limits(&preset);
                    let mut records: Vec<Value> = Vec::new();
                    for asset in &project.assets {
                        if let Some(rec) = manifest.records.get(&asset.id) {
                            records.push(json!(rec));
                        }
                    }
                    respond_json(
                        request,
                        200,
                        &json!({
                            "assets": project.assets,
                            "records": records,
                            "issues": issues,
                            "limits": limits,
                            "preset": preset,
                        }),
                    );
                }
                Err((status, err)) => respond_json(request, status, &err),
            }
            return;
        }

        if method == Method::Post && action == "assets/import" {
            let raw = match read_body(&mut request) {
                Ok(b) => b,
                Err(e) => {
                    respond_json(request, 400, &json!({"error": e}));
                    return;
                }
            };
            let body: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
            let file_name = body
                .get("fileName")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            let content_b64 = body
                .get("contentBase64")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let rights = body
                .get("rightsAcknowledged")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            if file_name.is_empty() || content_b64.is_empty() {
                respond_json(
                    request,
                    400,
                    &json!({"error": {"code": "MISSING_INPUT", "messageFa": "نام و محتوای فایل لازمه.", "messageEn": "File name and content are required."}}),
                );
                return;
            }
            if !rights {
                respond_json(
                    request,
                    400,
                    &json!({"error": {"code": "RIGHTS_NOT_ACKNOWLEDGED", "messageFa": "اول باید تأیید کنی حق استفاده از این فایل رو داری.", "messageEn": "You must acknowledge that you have the rights to use this file."}}),
                );
                return;
            }
            use base64::Engine;
            let bytes = match base64::engine::general_purpose::STANDARD.decode(content_b64.trim()) {
                Ok(b) => b,
                Err(_) => {
                    respond_json(
                        request,
                        400,
                        &json!({"error": {"code": "BAD_BASE64", "messageFa": "محتوای فایل خرابه.", "messageEn": "The uploaded file content is not valid base64."}}),
                    );
                    return;
                }
            };
            if bytes.len() > 200 * 1024 * 1024 {
                respond_json(
                    request,
                    413,
                    &json!({"error": {"code": "FILE_TOO_LARGE", "messageFa": "حجم فایل از سقف ۲۰۰ مگابایت بیشتره.", "messageEn": "The file exceeds the 200 MB import cap."}}),
                );
                return;
            }
            let opts = asset_pipeline::ImportOptions {
                max_texture_size: body
                    .get("options")
                    .and_then(|o| o.get("maxTextureSize"))
                    .and_then(|v| v.as_u64())
                    .map(|v| v as u32),
                normalize_audio: body
                    .get("options")
                    .and_then(|o| o.get("normalizeAudio"))
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false),
            };
            let kind_hint = body.get("kind").and_then(|v| v.as_str());
            let prepared =
                match asset_pipeline::inspect_and_prepare(&file_name, &bytes, kind_hint, &opts) {
                    Ok(p) => p,
                    Err(err) => {
                        respond_json(request, 422, &json!({"error": err}));
                        return;
                    }
                };
            let licence = body
                .get("licence")
                .and_then(|v| v.as_str())
                .filter(|s| !s.trim().is_empty())
                .unwrap_or("user-supplied, rights asserted by user")
                .to_string();
            let author = body
                .get("author")
                .and_then(|v| v.as_str())
                .filter(|s| !s.trim().is_empty())
                .unwrap_or("You")
                .to_string();
            let source_url = body
                .get("sourceUrl")
                .and_then(|v| v.as_str())
                .filter(|s| !s.trim().is_empty())
                .map(|s| s.to_string())
                .unwrap_or_else(|| format!("user-supplied://local/{file_name}"));
            let ctx = asset_pipeline::InstallContext {
                source: "User-supplied".into(),
                source_url,
                author,
                licence,
                licence_url: body
                    .get("licenceUrl")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                licence_evidence:
                    "User confirmed they have the rights to use this file at import time.".into(),
                retrieved_at: String::new(),
                original_name: file_name.clone(),
                kind_hint: kind_hint.map(|s| s.to_string()),
            };
            let project_dir = state.store.project_dir(&id);
            let stored = match asset_pipeline::store_prepared(&project_dir, &prepared, &ctx) {
                Ok(s) => s,
                Err(err) => {
                    respond_json(request, 422, &json!({"error": err}));
                    return;
                }
            };
            let mut manifest = asset_pipeline::load_manifest(&project_dir);
            let previous_record = manifest.records.get(&stored.asset.id).cloned();
            manifest
                .records
                .insert(stored.asset.id.clone(), stored.record.clone());
            if let Err(e) = asset_pipeline::store::write_manifest(&project_dir, &manifest) {
                asset_pipeline::cleanup_created(&project_dir, &stored.created_files);
                respond_json(request, 500, &json!({"error": e.to_string()}));
                return;
            }
            let actor: Actor = body
                .get("actor")
                .cloned()
                .and_then(|v| serde_json::from_value(v).ok())
                .unwrap_or_else(Actor::user);
            let mut buses = state.buses.lock().unwrap();
            let outcome_res = match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let mut txn = bus.begin(actor);
                    match txn.stage_batch(vec![Command::InstallAsset {
                        asset: stored.asset.clone(),
                    }]) {
                        Ok(_) => txn.commit(bus, true),
                        Err(e) => Err(e),
                    }
                }
                Err((status, err)) => {
                    rollback_install(
                        &project_dir,
                        &stored.asset.id,
                        previous_record.as_ref(),
                        &stored.created_files,
                    );
                    respond_json(request, status, &err);
                    return;
                }
            };
            drop(buses);
            match outcome_res {
                Ok(outcome) => {
                    let save_result = {
                        let buses2 = state.buses.lock().unwrap();
                        let bus = buses2.get(&id).unwrap();
                        state.store.save(bus.project())
                    };
                    if let Err(e) = save_result {
                        rollback_install(
                            &project_dir,
                            &stored.asset.id,
                            previous_record.as_ref(),
                            &stored.created_files,
                        );
                        respond_json(request, 500, &json!({"error": e}));
                        return;
                    }
                    let (issues, history, hash, project_clone) = {
                        let buses2 = state.buses.lock().unwrap();
                        let bus = buses2.get(&id).unwrap();
                        (
                            ir::validate_project(bus.project()),
                            bus.history_summary(),
                            bus.project_hash(),
                            bus.project().clone(),
                        )
                    };
                    log_event(
                        "info",
                        "asset.import",
                        &[("id", &id), ("asset", &stored.asset.id)],
                    );
                    respond_json(
                        request,
                        200,
                        &json!({
                            "outcome": outcome,
                            "issues": issues,
                            "history": history,
                            "hash": hash,
                            "asset": stored.asset,
                            "record": stored.record,
                            "warnings": prepared.warnings,
                            "project": project_clone,
                        }),
                    );
                }
                Err(err) => {
                    rollback_install(
                        &project_dir,
                        &stored.asset.id,
                        previous_record.as_ref(),
                        &stored.created_files,
                    );
                    respond_bus_error(request, &err);
                }
            }
            return;
        }

        if method == Method::Post && action == "assets/install" {
            let raw = match read_body(&mut request) {
                Ok(b) => b,
                Err(e) => {
                    respond_json(request, 400, &json!({"error": e}));
                    return;
                }
            };
            let body: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
            let confirmed = body
                .get("confirmed")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let actor: Actor = body
                .get("actor")
                .cloned()
                .and_then(|v| serde_json::from_value(v).ok())
                .unwrap_or_else(Actor::user);
            let mut args: BTreeMap<String, Value> = BTreeMap::new();
            for key in ["assetId", "maxTextureSize", "normalizeAudio"] {
                if let Some(v) = body
                    .get(key)
                    .or_else(|| body.get("options").and_then(|o| o.get(key)))
                {
                    args.insert(key.into(), v.clone());
                }
            }
            let (asset_id, max_texture, normalize_audio) =
                match agent_tools::validate_install_args(&args) {
                    Ok(v) => v,
                    Err(err) => {
                        respond_json(request, 400, &json!({"error": err}));
                        return;
                    }
                };
            let client = asset_pipeline::registry::RegistryClient::new(&state.paths.cache);
            let Some(reg_asset) = client.find(&asset_id) else {
                respond_json(
                    request,
                    404,
                    &json!({"error": {"code": "REGISTRY_ASSET_NOT_FOUND", "messageFa": "این دارایی در فهرست CC0 پیدا نشد.", "messageEn": "That asset was not found in the CC0 registry."}}),
                );
                return;
            };
            if let Err(err) = asset_pipeline::registry::validate_registry_asset(&reg_asset) {
                respond_json(request, 422, &json!({"error": err}));
                return;
            }
            if reg_asset.download_size > 100 * 1024 * 1024 {
                respond_json(
                    request,
                    413,
                    &json!({"error": {"code": "ASSET_SIZE_CAP", "messageFa": "حجم این دارایی از سقف ۱۰۰ مگابایتی هر دارایی بیشتره.", "messageEn": "This asset is over the 100 MB per-asset cap."}}),
                );
                return;
            }
            if !confirmed {
                respond_json(
                    request,
                    409,
                    &json!({
                        "error": {
                            "code": "CONFIRMATION_REQUIRED",
                            "messageFa": format!("دانلود «{}» از {} با مجوز {} ({} بایتی) تأیید می‌خواد؛ مقصد: assets/", reg_asset.name, reg_asset.source_name, reg_asset.licence, reg_asset.download_size),
                            "messageEn": format!("Downloading \"{}\" from {} under {} ({} bytes) needs confirmation; destination: assets/", reg_asset.name, reg_asset.source_name, reg_asset.licence, reg_asset.download_size),
                            "suggestionFa": "منبع، مجوز، حجم و مقصد را نشان بده و از کاربر تأیید بگیر.",
                            "suggestionEn": "Show source, licence, size and destination and ask the user to confirm.",
                            "details": {
                                "assetId": reg_asset.id,
                                "source": reg_asset.source_name,
                                "sourceUrl": reg_asset.source_url,
                                "licence": reg_asset.licence,
                                "licenceUrl": reg_asset.licence_url,
                                "author": reg_asset.author,
                                "sizeBytes": reg_asset.download_size,
                                "destination": "assets/",
                            }
                        }
                    }),
                );
                return;
            }
            let downloaded = match asset_pipeline::registry::download_bytes(
                &reg_asset.download_url,
                asset_pipeline::registry::MAX_DOWNLOAD_BYTES,
            ) {
                Ok(b) => b,
                Err(err) => {
                    respond_json(request, 502, &json!({"error": err}));
                    return;
                }
            };
            let downloaded_len = downloaded.len();
            let opts = asset_pipeline::ImportOptions {
                max_texture_size: max_texture,
                normalize_audio,
            };
            let project_dir = state.store.project_dir(&id);
            let (file_name, bytes_to_install, extra_files, map_names) = if reg_asset.download_format
                == "zip"
            {
                let files =
                    match asset_pipeline::zip::extract_zip_files(&downloaded, 180 * 1024 * 1024) {
                        Ok(f) => f,
                        Err(err) => {
                            respond_json(request, 422, &json!({"error": err}));
                            return;
                        }
                    };
                let (primary_name, primary_bytes, names) =
                    match asset_pipeline::registry::pick_primary_zip_map(&files) {
                        Some(v) => (v.0.to_string(), v.1.to_vec(), v.2),
                        None => {
                            respond_json(
                                request,
                                422,
                                &json!({"error": {"code": "ZIP_NO_PNG_MAP", "messageFa": "داخل این بستهٔ CC0 نقشهٔ PNG پیدا نشد.", "messageEn": "No PNG map was found inside this CC0 bundle."}}),
                            );
                            return;
                        }
                    };
                let extras: Vec<(String, Vec<u8>)> = files
                    .into_iter()
                    .filter(|(n, _)| n != &primary_name && n.to_ascii_lowercase().ends_with(".png"))
                    .collect();
                (primary_name, primary_bytes, extras, names)
            } else {
                let name = reg_asset
                    .download_url
                    .rsplit('/')
                    .next()
                    .unwrap_or("asset")
                    .split('?')
                    .next()
                    .unwrap_or("asset")
                    .to_string();
                (name, downloaded, Vec::new(), Vec::new())
            };
            let kind_hint = if reg_asset.kind == "material" {
                "material"
            } else {
                "texture"
            };
            let prepared = match asset_pipeline::inspect_and_prepare(
                &file_name,
                &bytes_to_install,
                Some(kind_hint),
                &opts,
            ) {
                Ok(p) => p,
                Err(err) => {
                    respond_json(request, 422, &json!({"error": err}));
                    return;
                }
            };
            let ctx = asset_pipeline::InstallContext {
                source: reg_asset.source_name.clone(),
                source_url: reg_asset.source_url.clone(),
                author: reg_asset.author.clone(),
                licence: reg_asset.licence.clone(),
                licence_url: reg_asset.licence_url.clone(),
                licence_evidence: reg_asset.licence_evidence.clone(),
                retrieved_at: String::new(),
                original_name: file_name.clone(),
                kind_hint: Some(kind_hint.to_string()),
            };
            let stored = match asset_pipeline::store_prepared(&project_dir, &prepared, &ctx) {
                Ok(s) => s,
                Err(err) => {
                    respond_json(request, 422, &json!({"error": err}));
                    return;
                }
            };
            let mut created = stored.created_files.clone();
            let mut record = stored.record.clone();
            if !extra_files.is_empty() {
                for (name, data) in &extra_files {
                    let ext = asset_pipeline::store::extension_for_filename(name);
                    if let Ok((_h, rel, was_created)) =
                        asset_pipeline::store::write_content_addressed(&project_dir, data, &ext)
                    {
                        if was_created {
                            created.push(rel.clone());
                        }
                        record.component_files.push(rel);
                    }
                }
                record.texture_maps = asset_pipeline::material_map_tags(&map_names);
            }
            let mut manifest = asset_pipeline::load_manifest(&project_dir);
            let previous_record = manifest.records.get(&stored.asset.id).cloned();
            manifest
                .records
                .insert(stored.asset.id.clone(), record.clone());
            if let Err(e) = asset_pipeline::store::write_manifest(&project_dir, &manifest) {
                asset_pipeline::cleanup_created(&project_dir, &created);
                respond_json(request, 500, &json!({"error": e.to_string()}));
                return;
            }
            let mut buses = state.buses.lock().unwrap();
            let outcome_res = match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let mut txn = bus.begin(actor);
                    match txn.stage_batch(vec![Command::InstallAsset {
                        asset: stored.asset.clone(),
                    }]) {
                        Ok(_) => txn.commit(bus, true),
                        Err(e) => Err(e),
                    }
                }
                Err((status, err)) => {
                    rollback_install(
                        &project_dir,
                        &stored.asset.id,
                        previous_record.as_ref(),
                        &created,
                    );
                    respond_json(request, status, &err);
                    return;
                }
            };
            drop(buses);
            match outcome_res {
                Ok(outcome) => {
                    let save_result = {
                        let buses2 = state.buses.lock().unwrap();
                        let bus = buses2.get(&id).unwrap();
                        state.store.save(bus.project())
                    };
                    if let Err(e) = save_result {
                        rollback_install(
                            &project_dir,
                            &stored.asset.id,
                            previous_record.as_ref(),
                            &created,
                        );
                        respond_json(request, 500, &json!({"error": e}));
                        return;
                    }
                    let (issues, history, hash, project_clone) = {
                        let buses2 = state.buses.lock().unwrap();
                        let bus = buses2.get(&id).unwrap();
                        (
                            ir::validate_project(bus.project()),
                            bus.history_summary(),
                            bus.project_hash(),
                            bus.project().clone(),
                        )
                    };
                    log_event(
                        "info",
                        "asset.install",
                        &[
                            ("id", &id),
                            ("asset", &stored.asset.id),
                            ("source", &reg_asset.source),
                        ],
                    );
                    respond_json(
                        request,
                        200,
                        &json!({
                            "outcome": outcome,
                            "issues": issues,
                            "history": history,
                            "hash": hash,
                            "asset": stored.asset,
                            "record": record,
                            "warnings": prepared.warnings,
                            "project": project_clone,
                            "downloadedBytes": downloaded_len,
                        }),
                    );
                }
                Err(err) => {
                    rollback_install(
                        &project_dir,
                        &stored.asset.id,
                        previous_record.as_ref(),
                        &created,
                    );
                    respond_bus_error(request, &err);
                }
            }
            return;
        }

        if method == Method::Get && action.starts_with("assets/") && action.ends_with("/thumb") {
            let asset_id = action
                .trim_start_matches("assets/")
                .trim_end_matches("/thumb")
                .trim_end_matches('/');
            let manifest = asset_pipeline::load_manifest(&state.store.project_dir(&id));
            if let Some(rec) = manifest.records.get(asset_id) {
                let rel = rec.thumbnail.trim_start_matches('/');
                if !rel.contains("..") {
                    if let Ok(bytes) = fs::read(state.store.project_dir(&id).join(rel)) {
                        respond_bytes(request, 200, bytes, "image/png", None);
                        return;
                    }
                }
            }
            respond_json(
                request,
                404,
                &json!({"error": {"code": "THUMB_NOT_FOUND", "messageFa": "بندانگشتی این دارایی پیدا نشد.", "messageEn": "Thumbnail not found for this asset."}}),
            );
            return;
        }

        if method == Method::Get && action == "licence-report" {
            let q = parse_query(&url);
            let format = q.get("format").map(|s| s.as_str()).unwrap_or("txt");
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let manifest = asset_pipeline::load_manifest(&state.store.project_dir(&id));
                    let report = asset_pipeline::report::build_licence_report(
                        bus.project(),
                        &manifest.records,
                    );
                    if format == "json" {
                        let body = asset_pipeline::report::licence_report_json(&report);
                        respond_bytes(
                            request,
                            200,
                            (body + "\n").into_bytes(),
                            "application/json; charset=utf-8",
                            Some("licence-report.json"),
                        );
                    } else {
                        let body = asset_pipeline::report::licence_report_text(&report);
                        respond_bytes(
                            request,
                            200,
                            body.into_bytes(),
                            "text/plain; charset=utf-8",
                            Some("licence-report.txt"),
                        );
                    }
                }
                Err((status, err)) => respond_json(request, status, &err),
            }
            return;
        }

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

        if method == Method::Post && action == "codegen" {
            let project = {
                let mut buses = state.buses.lock().unwrap();
                match ensure_bus(state, &mut buses, &id) {
                    Ok(bus) => bus.project().clone(),
                    Err((status, err)) => {
                        respond_json(request, status, &err);
                        return;
                    }
                }
            };
            let project_dir = state.store.project_dir(&id);
            match codegen::generate_for_project_dir(&project, &project_dir) {
                Ok(report) => {
                    log_event(
                        "info",
                        "project.codegen",
                        &[("id", &id), ("hash", &report.generated_hash)],
                    );
                    respond_json(request, 200, &json!({ "report": report }));
                }
                Err(err) => respond_json(request, 422, &json!({ "error": err })),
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

fn parse_query(url: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let Some(q) = url.split_once('?').map(|(_, q)| q) else {
        return out;
    };
    for pair in q.split('&') {
        if pair.is_empty() {
            continue;
        }
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        out.insert(percent_decode(k), percent_decode(v));
    }
    out
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).ok();
            if let Some(v) = hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        if bytes[i] == b'+' {
            out.push(b' ');
        } else {
            out.push(bytes[i]);
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

fn respond_bytes(
    request: Request,
    status: u16,
    bytes: Vec<u8>,
    content_type: &str,
    attachment: Option<&str>,
) {
    let ct = Header::from_bytes(&b"Content-Type"[..], content_type.as_bytes()).unwrap();
    let mut response = Response::from_data(bytes)
        .with_status_code(StatusCode(status))
        .with_header(ct);
    if let Some(name) = attachment {
        if let Ok(h) = Header::from_bytes(
            &b"Content-Disposition"[..],
            format!("attachment; filename=\"{name}\"").as_bytes(),
        ) {
            response = response.with_header(h);
        }
    }
    let _ = request.respond(response);
}

fn rollback_install(
    project_dir: &Path,
    asset_id: &str,
    previous_record: Option<&asset_pipeline::ProvenanceRecord>,
    created_files: &[String],
) {
    let mut manifest = asset_pipeline::load_manifest(project_dir);
    if let Some(prev) = previous_record {
        manifest.records.insert(asset_id.to_string(), prev.clone());
    } else {
        manifest.records.remove(asset_id);
    }
    let _ = asset_pipeline::store::write_manifest(project_dir, &manifest);
    asset_pipeline::cleanup_created(project_dir, created_files);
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
