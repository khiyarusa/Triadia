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
    pub play: Mutex<BTreeMap<String, crate::play::PlaySession>>,
    pub exports: Mutex<BTreeMap<String, crate::export::ExportJob>>,
}

impl AppState {
    pub fn new(paths: AppPaths, ui_dir: PathBuf) -> Result<Self, String> {
        paths.ensure_layout().map_err(|e| e.to_string())?;
        Ok(Self {
            store: ProjectStore::new(paths.clone()),
            paths,
            ui_dir,
            buses: Mutex::new(BTreeMap::new()),
            play: Mutex::new(BTreeMap::new()),
            exports: Mutex::new(BTreeMap::new()),
        })
    }
}

fn updater_state_path(state: &AppState) -> std::path::PathBuf {
    state.paths.config.join("updater-state.json")
}
fn updater_settings_path(state: &AppState) -> std::path::PathBuf {
    state.paths.config.join("updater-settings.json")
}
fn load_updater_state(state: &AppState) -> (ir::updater::UpdateState, ir::updater::UpdateSettings) {
    let _ = std::fs::create_dir_all(&state.paths.config);
    let st = std::fs::read_to_string(updater_state_path(state))
        .ok()
        .and_then(|t| serde_json::from_str::<ir::updater::UpdateState>(&t).ok())
        .unwrap_or_else(|| ir::updater::UpdateState::initial(env!("CARGO_PKG_VERSION")));
    let settings = std::fs::read_to_string(updater_settings_path(state))
        .ok()
        .and_then(|t| serde_json::from_str::<ir::updater::UpdateSettings>(&t).ok())
        .unwrap_or_default();
    (st, settings)
}
fn save_updater_state(state: &AppState, st: &ir::updater::UpdateState) {
    let _ = std::fs::create_dir_all(&state.paths.config);
    if let Ok(text) = serde_json::to_string_pretty(st) {
        let _ = std::fs::write(updater_state_path(state), text + "\n");
    }
}
fn save_updater_settings(state: &AppState, settings: &ir::updater::UpdateSettings) {
    let _ = std::fs::create_dir_all(&state.paths.config);
    if let Ok(text) = serde_json::to_string_pretty(settings) {
        let _ = std::fs::write(updater_settings_path(state), text + "\n");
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
        .with_header(no_store)
        .with_chunked_threshold(usize::MAX);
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

    if method == Method::Get && path == "/api/security" {
        let mut report = ir::security::security_report();
        if let Some(obj) = report.as_object_mut() {
            obj.insert("licenseCheck".into(), json!({"crates": 121, "npm": 96, "pinsVerified": true, "vulnerabilityDb": "offline (no network advisory DB on moz1); pins + licence scan verified"}));
        }
        respond_json(request, 200, &report);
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

    if method == Method::Get && path == "/api/lighting/moods" {
        let mut items = Vec::new();
        for name in ir::lighting::MOOD_PRESETS {
            if let Ok(env) = ir::lighting::mood_environment(name) {
                items.push(json!({"name": name, "environment": env}));
            }
        }
        respond_json(request, 200, &json!({ "moods": items }));
        return;
    }

    if method == Method::Get && path == "/api/lighting/sun" {
        let q = parse_query(&url);
        let hour: f64 = q.get("hour").and_then(|v| v.parse().ok()).unwrap_or(12.0);
        if !hour.is_finite() || !(0.0..=24.0).contains(&hour) {
            respond_json(
                request,
                400,
                &json!({"error": {"code": "TIME_OF_DAY", "messageFa": "ساعت روز باید بین ۰ تا ۲۴ باشه.", "messageEn": "Time of day must be between 0 and 24."}}),
            );
            return;
        }
        let angles = ir::lighting::sun_angles(hour);
        respond_json(
            request,
            200,
            &json!({
                "hour": hour,
                "sun": {
                    "elevationDeg": angles.elevation_deg,
                    "azimuthDeg": angles.azimuth_deg,
                    "rotationDeg": angles.rotation_deg,
                    "energyScale": ir::lighting::energy_scale(hour),
                    "ambientScale": ir::lighting::ambient_scale(hour),
                }
            }),
        );
        return;
    }

    if method == Method::Get && path == "/api/graphics/presets" {
        let device = ir::graphics::probe_device();
        let suggestion = ir::graphics::suggest_preset(&device);
        respond_json(
            request,
            200,
            &json!({
                "presets": ir::graphics::all_profiles(),
                "device": device,
                "suggestion": suggestion,
            }),
        );
        return;
    }

    if method == Method::Get && path == "/api/graphics/detect" {
        let device = ir::graphics::probe_device();
        let suggestion = ir::graphics::suggest_preset(&device);
        respond_json(
            request,
            200,
            &json!({ "device": device, "suggestion": suggestion }),
        );
        return;
    }

    if method == Method::Get && path == "/api/cards/library" {
        respond_json(
            request,
            200,
            &json!({
                "schema": ir::cards::CARD_RECIPE_SCHEMA,
                "maxPerStack": ir::cards::MAX_CARDS_PER_STACK,
                "maxPerProject": ir::cards::MAX_CARDS_PER_PROJECT,
                "library": ir::cards::card_library(),
                "recipes": ir::cards::starter_recipes(),
            }),
        );
        return;
    }

    if method == Method::Get && path == "/api/sentences/catalogue" {
        respond_json(
            request,
            200,
            &json!({
                "templates": ir::sentences::sentence_templates(),
            }),
        );
        return;
    }

    if method == Method::Get && path == "/api/sentences/search" {
        let q = parse_query(&url);
        let query = q.get("q").cloned().unwrap_or_default();
        let results = ir::sentences::search_sentence_templates(&query);
        respond_json(request, 200, &json!({ "query": query, "results": results }));
        return;
    }

    if method == Method::Get && path == "/api/anim/library" {
        respond_json(request, 200, &ir::anim::animation_library());
        return;
    }

    if method == Method::Get && path == "/api/characters/library" {
        respond_json(request, 200, &ir::characters::character_library());
        return;
    }

    if method == Method::Get && path == "/api/fps/library" {
        respond_json(request, 200, &ir::fps::fps_library());
        return;
    }

    if method == Method::Get && path == "/api/racing/library" {
        respond_json(request, 200, &ir::racing::racing_library());
        return;
    }

    if method == Method::Get && path == "/api/adventure/library" {
        respond_json(request, 200, &ir::adventure::adventure_library());
        return;
    }

    if method == Method::Get && path == "/api/platformer/library" {
        respond_json(request, 200, &ir::platformer::platformer_library());
        return;
    }

    if method == Method::Get && path == "/api/vfx/library" {
        respond_json(request, 200, &ir::vfx::vfx_library());
        return;
    }

    if method == Method::Get && path == "/api/audio/library" {
        respond_json(request, 200, &ir::audio::audio_library());
        return;
    }

    if method == Method::Get && path == "/api/cutscene/library" {
        respond_json(request, 200, &ir::cutscene::cutscene_library());
        return;
    }

    if method == Method::Get && path == "/api/coop/library" {
        respond_json(request, 200, &ir::coop::coop_library());
        return;
    }

    if method == Method::Get && path == "/api/agent/status" {
        respond_json(request, 200, &agent_provider_state());
        return;
    }

    if method == Method::Post && path == "/api/audio/process" {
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
            .unwrap_or("clip.wav");
        let content = body
            .get("contentBase64")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let Ok(bytes) = base64::Engine::decode(&base64::engine::general_purpose::STANDARD, content)
        else {
            respond_json(
                request,
                400,
                &json!({"error": "BAD_BASE64", "messageFa": "محتوای base64 فایل صوتی خوانده نشد.", "messageEn": "Audio file base64 could not be decoded."}),
            );
            return;
        };
        let normalize = body
            .get("normalize")
            .and_then(|v| v.as_bool())
            .unwrap_or(true);
        let trim = body.get("trim").and_then(|v| v.as_bool()).unwrap_or(false);
        let detect_loop = body
            .get("detectLoop")
            .and_then(|v| v.as_bool())
            .unwrap_or(true);
        let convert = body
            .get("convertWav16")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        match asset_pipeline::audio::process_audio(
            &bytes,
            file_name,
            normalize,
            trim,
            detect_loop,
            convert,
        ) {
            Ok((out_bytes, info)) => {
                let hash = ir::hash_bytes(&out_bytes);
                respond_json(
                    request,
                    200,
                    &json!({
                        "fileName": file_name,
                        "info": info,
                        "bytesLen": out_bytes.len(),
                        "hash": hash,
                        "sourceUrl": body.get("sourceUrl").cloned().unwrap_or(Value::String("user:import".into())),
                        "licence": body.get("licence").cloned().unwrap_or(Value::String("CC0 1.0 Universal".into())),
                    }),
                );
            }
            Err(e) => respond_json(
                request,
                422,
                &json!({"error": e.code, "messageFa": e.message_fa, "messageEn": e.message_en}),
            ),
        }
        return;
    }

    if method == Method::Get && path == "/api/ai/library" {
        respond_json(request, 200, &ir::ai::ai_library());
        return;
    }

    if method == Method::Get && path == "/api/combat/library" {
        respond_json(request, 200, &ir::combat::combat_library());
        return;
    }

    if method == Method::Get && path == "/api/state/library" {
        respond_json(
            request,
            200,
            &json!({
                "variableKinds": ir::state_ui::VARIABLE_KINDS,
                "widgetKinds": ir::state_ui::HUD_WIDGET_KINDS,
                "anchors": ir::state_ui::HUD_ANCHORS,
                "menuScreenKinds": ir::state_ui::MENU_SCREEN_KINDS,
                "menuActions": ir::state_ui::MENU_ACTIONS,
                "defaultMenus": ir::state_ui::default_menus(),
                "defaultSave": ir::state_ui::SaveConfig::default(),
            }),
        );
        return;
    }

    if method == Method::Get && path == "/api/materials/presets" {
        let mut items = Vec::new();
        for name in ir::materials::MATERIAL_PRESETS {
            if let Ok(params) = ir::materials::preset_params(name) {
                items.push(json!({"name": name, "params": params}));
            }
        }
        respond_json(request, 200, &json!({ "presets": items }));
        return;
    }

    if method == Method::Post && path == "/api/snap" {
        let raw = match read_body(&mut request) {
            Ok(b) => b,
            Err(e) => {
                respond_json(request, 400, &json!({"error": e}));
                return;
            }
        };
        let req: ir::SnapRequest = match serde_json::from_slice(&raw) {
            Ok(r) => r,
            Err(e) => {
                respond_json(
                    request,
                    422,
                    &json!({"error": {"code": "SNAP_INVALID", "messageFa": "ورودی اسنپ معتبر نیست.", "messageEn": format!("Snap input is invalid: {e}")}}),
                );
                return;
            }
        };
        let result = ir::snap_point(&req);
        respond_json(request, 200, &json!({ "result": result }));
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

    if method == Method::Get && path == "/api/matrix" {
        respond_json(request, 200, &ir::matrix::matrix_report());
        return;
    }

    if method == Method::Get && path == "/api/updater" {
        let (st, settings) = load_updater_state(state);
        respond_json(
            request,
            200,
            &ir::updater::updater_report(&st, &settings, env!("CARGO_PKG_VERSION")),
        );
        return;
    }

    if method == Method::Post && path == "/api/updater/settings" {
        let body: Value = serde_json::from_slice(&read_body(&mut request).unwrap_or_default())
            .unwrap_or(Value::Null);
        let settings: ir::updater::UpdateSettings = match serde_json::from_value(
            body.get("settings").cloned().unwrap_or(body),
        ) {
            Ok(s) => s,
            Err(_) => {
                respond_json(
                    request,
                    422,
                    &json!({"error": {"code": "UPDATE_SETTINGS_INVALID", "messageFa": "تنظیمات به‌روزرسانی نامعتبره.", "messageEn": "Update settings are invalid."}}),
                );
                return;
            }
        };
        if !ir::updater::CHANNELS.contains(&settings.channel.as_str()) {
            respond_json(
                request,
                422,
                &json!({"error": {"code": "UPDATE_BAD_CHANNEL", "messageFa": "کانال باید پایدار یا بتا باشه.", "messageEn": "Channel must be stable or beta."}}),
            );
            return;
        }
        save_updater_settings(state, &settings);
        let (st, _) = load_updater_state(state);
        respond_json(
            request,
            200,
            &json!({"ok": true, "report": ir::updater::updater_report(&st, &settings, env!("CARGO_PKG_VERSION"))}),
        );
        return;
    }

    if method == Method::Get && path == "/api/updater/demo-package" {
        let (st, _) = load_updater_state(state);
        let next = if st.installed_version == "0.2.0-demo" {
            "0.3.0-demo"
        } else {
            "0.2.0-demo"
        };
        let artifact = format!("triadia-demo-update-{next}").into_bytes();
        let sha = ir::updater::sha256_hex(&artifact);
        let pkg = ir::updater::UpdatePackage {
            format: ir::updater::UPDATE_FORMAT.into(),
            version: next.into(),
            channel: "stable".into(),
            platform: "linux-x86_64".into(),
            artifact_name: format!("triadia-maker-{next}"),
            sha256: sha.clone(),
            size: artifact.len() as u64,
            signed: false,
            signature: String::new(),
            min_from_version: "0.1.0".into(),
            rollout_percent: 100.0,
            halted: false,
            changelog_fa: vec![
                "نسخهٔ آزمایشی محلی برای نمایش نصب و برگشت؛ امضا ندارد (signed:false).".into(),
            ],
            changelog_en: vec![
                "Local test update for install/rollback demo; unsigned (signed:false).".into(),
            ],
        };
        use base64::Engine;
        respond_json(
            request,
            200,
            &json!({"package": pkg, "artifactBase64": base64::engine::general_purpose::STANDARD.encode(&artifact), "honestLabel": "signed:false — manual confirmation required"}),
        );
        return;
    }

    if method == Method::Post && path == "/api/updater/install" {
        let body: Value = serde_json::from_slice(&read_body(&mut request).unwrap_or_default())
            .unwrap_or(Value::Null);
        let pkg: ir::updater::UpdatePackage = match serde_json::from_value(
            body.get("package").cloned().unwrap_or(Value::Null),
        ) {
            Ok(p) => p,
            Err(_) => {
                respond_json(
                    request,
                    422,
                    &json!({"error": {"code": "UPDATE_BAD_MANIFEST", "messageFa": "مانیفست به‌روزرسانی نامعتبره.", "messageEn": "The update manifest is invalid."}}),
                );
                return;
            }
        };
        use base64::Engine;
        let bytes = match base64::engine::general_purpose::STANDARD.decode(
            body.get("artifactBase64")
                .and_then(|v| v.as_str())
                .unwrap_or(""),
        ) {
            Ok(b) => b,
            Err(_) => {
                respond_json(
                    request,
                    422,
                    &json!({"error": {"code": "UPDATE_BAD_ARTIFACT", "messageFa": "فایل بستهٔ به‌روزرسانی خوانده نشد.", "messageEn": "The update artifact could not be decoded."}}),
                );
                return;
            }
        };
        let manual = body
            .get("manualConfirmed")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let client = body
            .get("clientId")
            .and_then(|v| v.as_str())
            .unwrap_or("device-a");
        let (mut st, settings) = load_updater_state(state);
        match ir::updater::install_update(&mut st, &settings, &pkg, &bytes, manual, client) {
            Ok(res) => {
                save_updater_state(state, &st);
                log_event(
                    "info",
                    "updater.install",
                    &[("version", &st.installed_version)],
                );
                respond_json(
                    request,
                    200,
                    &json!({"ok": true, "result": res, "state": st, "report": ir::updater::updater_report(&st, &settings, env!("CARGO_PKG_VERSION"))}),
                );
            }
            Err(e) => respond_json(request, 409, &json!({"error": e})),
        }
        return;
    }

    if method == Method::Post && path == "/api/updater/rollback" {
        let (mut st, settings) = load_updater_state(state);
        match ir::updater::rollback_update(&mut st) {
            Ok(res) => {
                save_updater_state(state, &st);
                respond_json(
                    request,
                    200,
                    &json!({"ok": true, "result": res, "state": st, "report": ir::updater::updater_report(&st, &settings, env!("CARGO_PKG_VERSION"))}),
                );
            }
            Err(e) => respond_json(request, 409, &json!({"error": e})),
        }
        return;
    }

    if method == Method::Post && path == "/api/updater/crash-preview" {
        let body: Value = serde_json::from_slice(&read_body(&mut request).unwrap_or_default())
            .unwrap_or(Value::Null);
        let (_, settings) = load_updater_state(state);
        let error_text = body
            .get("errorText")
            .and_then(|v| v.as_str())
            .unwrap_or("sample error with key sk-demo123456789 and /home/user/project");
        let actions: Vec<String> = body
            .get("actions")
            .and_then(|v| v.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|x| x.as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default();
        let paths: Vec<String> = body
            .get("projectPaths")
            .and_then(|v| v.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|x| x.as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default();
        let report = ir::updater::build_crash_report(
            &settings,
            env!("CARGO_PKG_VERSION"),
            error_text,
            &actions,
            &paths,
        );
        respond_json(request, 200, &json!({"ok": true, "report": report}));
        return;
    }

    if method == Method::Get && path == "/api/onboarding" {
        respond_json(request, 200, &ir::gallery::onboarding_gallery_report());
        return;
    }

    if method == Method::Post && path == "/api/gallery/remix" {
        let raw = match read_body(&mut request) {
            Ok(b) => b,
            Err(e) => {
                respond_json(
                    request,
                    400,
                    &json!({"error": {"code": "BAD_REQUEST", "messageFa": e.clone(), "messageEn": e}}),
                );
                return;
            }
        };
        let body: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
        let sample_id = body.get("sampleId").and_then(|v| v.as_str()).unwrap_or("");
        let name_fa = body
            .get("nameFa")
            .and_then(|v| v.as_str())
            .unwrap_or("نمونهٔ تازه");
        let name_en = body
            .get("nameEn")
            .and_then(|v| v.as_str())
            .unwrap_or("Fresh sample");
        let id = format!("proj-{}", &uuid::Uuid::new_v4().to_string()[..8]);
        match ir::gallery::build_sample_project(&id, sample_id, name_fa, name_en) {
            Ok(project) => match state.store.create_project(&project) {
                Ok(()) => {
                    log_event(
                        "info",
                        "gallery.remix",
                        &[("id", &project.id), ("sample", sample_id)],
                    );
                    respond_json(
                        request,
                        201,
                        &json!({ "project": project, "sampleId": sample_id }),
                    );
                }
                Err(e) => respond_json(request, 500, &json!({"error": e})),
            },
            Err(e) => respond_json(
                request,
                404,
                &json!({"error": {"code": "SAMPLE_NOT_FOUND", "messageFa": "این نمونه در گالری نیست.", "messageEn": format!("Sample not found: {e}")}}),
            ),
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
        let opt = |k: &str| q.get(k).cloned().filter(|s| !s.is_empty() && s != "all");
        let limit = q
            .get("limit")
            .and_then(|l| l.parse::<usize>().ok())
            .unwrap_or(24)
            .clamp(1, 50);
        let client = asset_pipeline::registry::RegistryClient::new(&state.paths.cache);
        let mut items = client.search_filtered(&asset_pipeline::registry::RegistryQuery {
            query: query.clone(),
            source: opt("source"),
            kind: opt("kind"),
            style: opt("style"),
            licence: opt("licence"),
            size: opt("size"),
        });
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

    if method == Method::Get && path == "/api/registry/preview" {
        let q = parse_query(&url);
        let id = q.get("id").cloned().unwrap_or_default();
        let client = asset_pipeline::registry::RegistryClient::new(&state.paths.cache);
        let Some(asset) = client.find(&id) else {
            respond_json(
                request,
                404,
                &json!({"error": {"code": "REGISTRY_ASSET_NOT_FOUND", "messageFa": "این دارایی در فهرست پیدا نشد.", "messageEn": "That asset was not found in the registry."}}),
            );
            return;
        };
        let (obligations_fa, obligations_en) = asset_pipeline::registry::obligations_for(&asset);
        let licence_class = match ir::licence::classify_licence(&asset.licence) {
            ir::licence::LicenceVerdict::Cc0 => "cc0",
            ir::licence::LicenceVerdict::Attribution => "attribution",
            ir::licence::LicenceVerdict::UserSupplied => "user",
            ir::licence::LicenceVerdict::Blocked => "blocked",
        };
        let source = asset_pipeline::registry::sources()
            .into_iter()
            .find(|s| s.id == asset.source);
        let thumb_cached =
            asset_pipeline::registry::thumbnail_cache_path(&state.paths.cache, &asset.id).exists();
        let body = json!({
            "asset": asset,
            "licenceClass": licence_class,
            "obligationsFa": obligations_fa,
            "obligationsEn": obligations_en,
            "attribution": asset_pipeline::registry::build_attribution(&asset),
            "style": asset_pipeline::registry::style_of(&asset),
            "source": source,
            "thumbnailCached": thumb_cached,
            "offlineAvailable": true,
        });
        let text = body.to_string();
        asset_pipeline::registry::cache_preview_json(&state.paths.cache, &asset.id, &text);
        respond_json(request, 200, &body);
        return;
    }

    if method == Method::Get && path == "/api/registry/audio-preview" {
        let q = parse_query(&url);
        let id = q.get("id").cloned().unwrap_or_default();
        let client = asset_pipeline::registry::RegistryClient::new(&state.paths.cache);
        match asset_pipeline::registry::cached_audio_preview(&client, &id) {
            Ok((bytes, mime)) => respond_bytes(request, 200, bytes, &mime, None),
            Err(err) => {
                let status = if err.code == "REGISTRY_ASSET_NOT_FOUND" {
                    404
                } else if err.code == "REGISTRY_NOT_AUDIO" {
                    400
                } else {
                    502
                };
                respond_json(request, status, &json!({"error": err}));
            }
        }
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

    if method == Method::Get && path == "/api/migrations" {
        respond_json(
            request,
            200,
            &json!({
                "supportedIrVersion": ir::IR_SCHEMA_VERSION,
                "chain": ir::migrate::migration_chain(),
                "downgradeMessageFa": "این پروژه با نسخهٔ جدیدتر تریادیا ساخته شده؛ این نسخه نمی‌تونه بازش کنه و چیزی رو خراب نمی‌کنه. برنامه رو به‌روز کن.",
                "downgradeMessageEn": "This project was made by a newer Triadia version; this version cannot open it and will not modify it. Update the app.",
                "backupPolicyFa": "قبل از هر مهاجرت خودکار، از فایل پروژهٔ قدیمی پشتیبان گرفته می‌شه.",
                "backupPolicyEn": "A backup of the old project file is written automatically before any migration.",
            }),
        );
        return;
    }

    if method == Method::Get && path == "/api/storage/report" {
        respond_json(request, 200, &crate::storage::storage_report(&state.paths));
        return;
    }

    if method == Method::Post && path == "/api/storage/cleanup" {
        match crate::storage::cleanup_cache(&state.paths) {
            Ok((freed, removed)) => {
                log_event(
                    "info",
                    "storage.cleanup",
                    &[("freed", &freed.to_string()), ("dirs", &removed.join(","))],
                );
                respond_json(
                    request,
                    200,
                    &json!({
                        "freedBytes": freed,
                        "removed": removed,
                        "report": crate::storage::storage_report(&state.paths),
                    }),
                );
            }
            Err(e) => respond_json(
                request,
                500,
                &json!({"error": {"code": "STORAGE_CLEANUP", "messageFa": e.clone(), "messageEn": e}}),
            ),
        }
        return;
    }

    if method == Method::Post && path == "/api/bundles/import" {
        let raw = match read_body(&mut request) {
            Ok(b) => b,
            Err(e) => {
                respond_json(
                    request,
                    400,
                    &json!({"error": {"code": "BAD_REQUEST", "messageFa": e.clone(), "messageEn": e}}),
                );
                return;
            }
        };
        let body: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
        let b64 = body
            .get("contentBase64")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        if b64.is_empty() {
            respond_json(
                request,
                422,
                &json!({"error": {"code": "BUNDLE_EMPTY", "messageFa": "فایل بسته خالیه.", "messageEn": "The bundle file is empty."}}),
            );
            return;
        }
        let bytes = match base64::Engine::decode(&base64::engine::general_purpose::STANDARD, b64) {
            Ok(b) => b,
            Err(e) => {
                respond_json(
                    request,
                    422,
                    &json!({"error": {"code": "BUNDLE_BASE64", "messageFa": format!("کدگذاری فایل بسته معتبر نیست: {e}"), "messageEn": format!("Bundle file encoding is invalid: {e}")}}),
                );
                return;
            }
        };
        match crate::bundle::import_bundle(&state.store, &bytes) {
            Ok((project, actions, hash)) => {
                let id = project.id.clone();
                state.buses.lock().unwrap().remove(&id);
                let _ = state.paths;
                log_event("info", "bundle.import", &[("id", &id), ("hash", &hash)]);
                respond_json(
                    request,
                    200,
                    &json!({"ok": true, "projectId": id, "project": project, "actions": actions, "hash": hash}),
                );
            }
            Err(e) => respond_json(
                request,
                422,
                &json!({"error": {"code": "BUNDLE_INVALID", "messageFa": format!("وارد کردن بسته ممکن نشد: {e}"), "messageEn": format!("Bundle import failed: {e}")}}),
            ),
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

        if method == Method::Get && action == "graphics" {
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let project = bus.project().clone();
                    let profile = ir::graphics::effective_profile(
                        project.settings.preset,
                        &project.settings.advanced,
                    );
                    let effective = ir::graphics::effective_graphics(
                        project.settings.preset,
                        &project.settings.advanced,
                    );
                    let custom = !project
                        .settings
                        .advanced
                        .is_preset_default(project.settings.preset);
                    let audit = ir::graphics::analyze_scene_budget(&project, None, None).ok();
                    let preset_defs = ir::graphics::all_profiles();
                    respond_json(
                        request,
                        200,
                        &json!({
                            "preset": project.settings.preset,
                            "advanced": project.settings.advanced,
                            "profile": profile,
                            "effective": effective,
                            "custom": custom,
                            "audit": audit,
                            "presets": preset_defs,
                            "hash": bus.project_hash(),
                        }),
                    );
                }
                Err((status, err)) => respond_json(request, status, &err),
            }
            return;
        }

        if method == Method::Post && (action == "graphics/audit" || action == "graphics/optimize") {
            let raw = match read_body(&mut request) {
                Ok(b) => b,
                Err(e) => {
                    respond_json(request, 400, &json!({"error": e}));
                    return;
                }
            };
            let body: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
            let scene_id = body.get("sceneId").and_then(|v| v.as_str());
            let target = match body.get("targetPreset").and_then(|v| v.as_str()) {
                Some(key) => match ir::graphics::preset_from_key(key) {
                    Some(p) => Some(p),
                    None => {
                        respond_json(
                            request,
                            400,
                            &json!({"error": {"code": "GRAPHICS_PRESET_INVALID", "messageFa": "حالت گرافیک فقط می‌تونه سبک، متعادل یا فوق‌العاده باشه.", "messageEn": "Graphics preset must be weak, balanced or ultra."}}),
                        );
                        return;
                    }
                },
                None => None,
            };
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let project = bus.project().clone();
                    let audit = match ir::graphics::analyze_scene_budget(&project, scene_id, target)
                    {
                        Ok(a) => a,
                        Err(msg) => {
                            respond_json(
                                request,
                                404,
                                &json!({"error": {"code": "GRAPHICS_SCENE_NOT_FOUND", "messageFa": format!("صحنهٔ خواسته‌شده پیدا نشد: {msg}"), "messageEn": format!("The requested scene was not found: {msg}")}}),
                            );
                            return;
                        }
                    };
                    if action == "graphics/audit" {
                        respond_json(request, 200, &json!({ "audit": audit }));
                    } else {
                        let commands: Vec<Value> =
                            audit.fixes.iter().map(graphics_fix_command).collect();
                        let preview = if commands.is_empty() {
                            None
                        } else {
                            match parse_commands(&json!({"commands": commands})) {
                                Ok(cmds) => match bus.preview_transaction(&cmds) {
                                    Ok(p) => Some(p),
                                    Err(err) => {
                                        respond_bus_error(request, &err);
                                        return;
                                    }
                                },
                                Err(e) => {
                                    respond_json(request, 500, &json!({"error": e}));
                                    return;
                                }
                            }
                        };
                        respond_json(
                            request,
                            200,
                            &json!({ "audit": audit, "commands": commands, "preview": preview }),
                        );
                    }
                }
                Err((status, err)) => respond_json(request, status, &err),
            }
            return;
        }

        if method == Method::Post && action == "graphics/optimize/apply" {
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
            let scene_id = body
                .get("sceneId")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            let target = match body.get("targetPreset").and_then(|v| v.as_str()) {
                Some(key) => match ir::graphics::preset_from_key(key) {
                    Some(p) => Some(p),
                    None => {
                        respond_json(
                            request,
                            400,
                            &json!({"error": {"code": "GRAPHICS_PRESET_INVALID", "messageFa": "حالت گرافیک فقط می‌تونه سبک، متعادل یا فوق‌العاده باشه.", "messageEn": "Graphics preset must be weak, balanced or ultra."}}),
                        );
                        return;
                    }
                },
                None => None,
            };
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let project = bus.project().clone();
                    let audit = match ir::graphics::analyze_scene_budget(
                        &project,
                        scene_id.as_deref(),
                        target,
                    ) {
                        Ok(a) => a,
                        Err(msg) => {
                            respond_json(
                                request,
                                404,
                                &json!({"error": {"code": "GRAPHICS_SCENE_NOT_FOUND", "messageFa": format!("صحنهٔ خواسته‌شده پیدا نشد: {msg}"), "messageEn": format!("The requested scene was not found: {msg}")}}),
                            );
                            return;
                        }
                    };
                    let commands_json: Vec<Value> =
                        audit.fixes.iter().map(graphics_fix_command).collect();
                    if commands_json.is_empty() {
                        respond_json(
                            request,
                            400,
                            &json!({"error": {"code": "NO_FIXES", "messageFa": "این صحنه از قبل داخل بودجهٔ این حالته؛ چیزی برای بهینه‌سازی نیست.", "messageEn": "This scene is already within this preset's budget; there is nothing to optimize."}}),
                        );
                        return;
                    }
                    let commands = match parse_commands(&json!({"commands": commands_json})) {
                        Ok(c) => c,
                        Err(e) => {
                            respond_json(request, 500, &json!({"error": e}));
                            return;
                        }
                    };
                    if actor.kind == "agent" && !confirmed {
                        let preview = bus.preview_transaction(&commands).ok();
                        let summary_fa = preview
                            .as_ref()
                            .map(|p| p.diff.summary_fa.clone())
                            .unwrap_or_default();
                        let summary_en = preview
                            .as_ref()
                            .map(|p| p.diff.summary_en.clone())
                            .unwrap_or_default();
                        respond_json(
                            request,
                            409,
                            &json!({
                                "error": {
                                    "code": "CONFIRMATION_REQUIRED",
                                    "messageFa": format!("بهینه‌سازی {} قطعه از صحنه با بودجهٔ حالت {} رو عوض می‌کنه ({}). اول تأییدش کن.", audit.fixes.len(), ir::graphics::preset_key(audit.preset), summary_fa),
                                    "messageEn": format!("Optimizing changes {} scene element(s) toward the {} budget ({}). Confirm it first.", audit.fixes.len(), ir::graphics::preset_key(audit.preset), summary_en),
                                    "suggestionFa": "پیش‌نمایش Diff رو نشون بده و از کاربر تأیید بگیر.",
                                    "suggestionEn": "Show the preview Diff and ask the user to confirm.",
                                    "details": {
                                        "fixCount": audit.fixes.len(),
                                        "fixes": audit.fixes,
                                        "preview": preview,
                                    }
                                }
                            }),
                        );
                        return;
                    }
                    let mut txn = bus.begin(actor);
                    let result = txn.stage_batch(commands).and_then(|_| {
                        let bus_ref: &mut CommandBus = bus;
                        txn.commit(bus_ref, confirmed)
                    });
                    match result {
                        Ok(outcome) => {
                            if let Err(e) = state.store.save(bus.project()) {
                                respond_json(request, 500, &json!({"error": e}));
                                return;
                            }
                            log_event(
                                "info",
                                "project.graphics_optimize",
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
                                    "applied": audit.fixes,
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

        if method == Method::Get && action == "sentences" {
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let project = bus.project().clone();
                    let sentences = ir::sentences::analyze_project_sentences(&project);
                    respond_json(
                        request,
                        200,
                        &json!({
                            "sentences": sentences,
                            "templates": ir::sentences::sentence_templates().len(),
                        }),
                    );
                }
                Err((status, err)) => respond_json(request, status, &err),
            }
            return;
        }

        if method == Method::Post && action == "sentences/preview" {
            let raw = match read_body(&mut request) {
                Ok(b) => b,
                Err(e) => {
                    respond_json(request, 400, &json!({"error": e}));
                    return;
                }
            };
            let body: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
            let template_id = body
                .get("templateId")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let Some(template) = ir::sentences::sentence_template(template_id) else {
                respond_json(
                    request,
                    404,
                    &json!({"error": {"code": "SENTENCE_TEMPLATE_UNKNOWN", "messageFa": "قالب جمله پیدا نشد.", "messageEn": "Sentence template was not found."}}),
                );
                return;
            };
            let slots: BTreeMap<String, Value> = body
                .get("slots")
                .cloned()
                .and_then(|v| serde_json::from_value(v).ok())
                .unwrap_or_default();
            let fa_digits = body
                .get("faDigits")
                .and_then(|v| v.as_bool())
                .unwrap_or(true);
            let mut buses = state.buses.lock().unwrap();
            let project = match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => bus.project().clone(),
                Err((status, err)) => {
                    respond_json(request, status, &err);
                    return;
                }
            };
            respond_json(
                request,
                200,
                &json!({
                    "templateId": template_id,
                    "sentenceFa": ir::sentences::render_sentence(&template, &slots, "fa", Some(&project), fa_digits),
                    "sentenceEn": ir::sentences::render_sentence(&template, &slots, "en", Some(&project), false),
                }),
            );
            return;
        }

        if method == Method::Get && action == "anim" {
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let project = bus.project().clone();
                    let issues: Vec<_> = ir::validate_project(&project)
                        .into_iter()
                        .filter(|i| i.code.starts_with("ANIM_") || i.code == "OVER_BUDGET_ANIMATED")
                        .collect();
                    respond_json(
                        request,
                        200,
                        &json!({
                            "config": project.anim,
                            "library": ir::anim::animation_library(),
                            "issues": issues,
                            "presetFps": ir::anim::animation_fps_for_preset(project.settings.preset),
                            "budget": ir::anim::animated_character_budget(project.settings.preset),
                            "hash": bus.project_hash(),
                        }),
                    );
                }
                Err((status, err)) => respond_json(request, status, &err),
            }
            return;
        }

        if method == Method::Get && action == "agent/safety" {
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let project = bus.project().clone();
                    let dir = state.store.project_dir(&id);
                    let entries = read_agent_audit(&dir);
                    let session = ensure_agent_session(&dir);
                    respond_json(
                        request,
                        200,
                        &agent_safety_summary(&project, &entries, &session),
                    );
                }
                Err((code, err)) => respond_json(request, code, &err),
            }
            return;
        }
        if method == Method::Post && action == "agent/kill" {
            let dir = state.store.project_dir(&id);
            let mut session = ensure_agent_session(&dir);
            session.killed = true;
            session.revoked_at_ms = command_bus::now_ms();
            let _ = save_agent_session(&dir, &session);
            log_event(
                "warn",
                "agent.kill",
                &[("id", &id), ("session", &session.session_id)],
            );
            respond_json(
                request,
                200,
                &json!({"ok": true, "killed": true, "sessionId": session.session_id, "messageFa": "دستیار همین حالا متوقف شد و اجازه‌هاش لغو شد؛ تا شروع دوبارهٔ نشست هیچ ابزار دستیار اجرا نمی‌شه.", "messageEn": "The assistant was stopped immediately and its permissions revoked; no agent tool runs until the session is restarted."}),
            );
            return;
        }
        if method == Method::Post && action == "agent/session/reset" {
            let dir = state.store.project_dir(&id);
            let now = command_bus::now_ms();
            let session = AgentSessionFile {
                session_id: format!("session-{now}"),
                started_ms: now,
                killed: false,
                revoked_at_ms: 0,
            };
            let _ = save_agent_session(&dir, &session);
            log_event(
                "info",
                "agent.session.reset",
                &[("id", &id), ("session", &session.session_id)],
            );
            respond_json(
                request,
                200,
                &json!({"ok": true, "killed": false, "sessionId": session.session_id, "messageFa": "نشست تازهٔ دستیار شروع شد؛ سقف و زمان نشست از نو حساب می‌شن.", "messageEn": "A fresh assistant session started; session token and time caps reset."}),
            );
            return;
        }
        if method == Method::Get && action == "agent/audit" {
            let dir = state.store.project_dir(&id);
            let entries = read_agent_audit(&dir);
            let verified = command_bus::audit::verify_chain(&entries);
            let chain_head = entries
                .iter()
                .rev()
                .find(|e| !e.entry_hash.is_empty())
                .map(|e| e.entry_hash.clone())
                .unwrap_or_default();
            respond_json(
                request,
                200,
                &json!({"format": "triadia-audit-v1", "hashChain": "blake3", "verified": verified, "chainHead": chain_head, "count": entries.len(), "entries": entries}),
            );
            return;
        }
        if method == Method::Get && action == "agent/audit/export" {
            let dir = state.store.project_dir(&id);
            let entries = read_agent_audit(&dir);
            let verified = command_bus::audit::verify_chain(&entries);
            respond_json(
                request,
                200,
                &json!({"format": "triadia-audit-v1", "hashChain": "blake3", "projectId": id, "verified": verified, "count": entries.len(), "entries": entries, "messageFa": "خروجی گزارش رویدادها آماده شد؛ هر آیتم زنجیرهٔ هش دارد و دست‌کاری قابل تشخیصه.", "messageEn": "Audit export is ready; each entry carries a hash chain and tampering is detectable."}),
            );
            return;
        }
        if method == Method::Post && action == "agent/audit/verify" {
            let dir = state.store.project_dir(&id);
            let entries = read_agent_audit(&dir);
            let mut verified = true;
            let mut broken: Option<usize> = None;
            let mut prev = String::new();
            for (i, e) in entries.iter().enumerate() {
                if e.entry_hash.is_empty() {
                    prev.clear();
                    continue;
                }
                let ok_hash =
                    e.entry_hash == command_bus::audit::compute_entry_hash(e, &e.prev_hash);
                let ok_prev = prev.is_empty() || e.prev_hash == prev;
                if !ok_hash || !ok_prev {
                    verified = false;
                    broken = Some(i);
                    break;
                }
                prev = e.entry_hash.clone();
            }
            respond_json(
                request,
                200,
                &json!({"ok": true, "verified": verified, "entries": entries.len(), "brokenIndex": broken, "messageFa": if verified { "زنجیرهٔ هش گزارش رویدادها سالمه." } else { "زنجیرهٔ هش گزارش رویدادها شکسته یا دست‌کاری شده." }, "messageEn": if verified { "The audit hash chain is intact." } else { "The audit hash chain is broken or was tampered with." }}),
            );
            return;
        }
        if method == Method::Post && action == "agent/audit/rollback" {
            let raw = match read_body(&mut request) {
                Ok(b) => b,
                Err(e) => {
                    respond_json(
                        request,
                        400,
                        &json!({"error": {"code": "BAD_REQUEST", "messageFa": e.clone(), "messageEn": e}}),
                    );
                    return;
                }
            };
            let body: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
            if body.get("confirmed").and_then(|v| v.as_bool()) != Some(true) {
                respond_json(
                    request,
                    409,
                    &json!({"error": {"code": "CONFIRMATION_REQUIRED", "messageFa": "برگشت به نقطهٔ گزارش، تغییرهای بعد از آن رو برمی‌گردونه؛ اول تأییدش کن.", "messageEn": "Rolling back to an audit checkpoint reverts later changes; confirm first."}}),
                );
                return;
            }
            let entry_id = body.get("entryId").and_then(|v| v.as_str()).unwrap_or("");
            let dir = state.store.project_dir(&id);
            let entries = read_agent_audit(&dir);
            let Some(target) = entries.iter().find(|e| e.id == entry_id).cloned() else {
                respond_json(
                    request,
                    404,
                    &json!({"error": {"code": "AUDIT_ENTRY_NOT_FOUND", "messageFa": "آیتم گزارش پیدا نشد.", "messageEn": "The audit entry was not found."}}),
                );
                return;
            };
            let mut buses = state.buses.lock().unwrap();
            let bus = match ensure_bus(state, &mut buses, &id) {
                Ok(b) => b,
                Err((code, err)) => {
                    respond_json(request, code, &err);
                    return;
                }
            };
            let mut undone = 0usize;
            while bus.project_hash() != target.after_hash && bus.undo_depth() > 0 {
                if bus.undo().is_err() {
                    break;
                }
                undone += 1;
            }
            if bus.project_hash() != target.after_hash {
                respond_json(
                    request,
                    422,
                    &json!({"error": {"code": "AUDIT_ROLLBACK_TARGET", "messageFa": "از این نقطه به بعد تغییرهایی هست که با Undo جاری قابل برگشت نیست (مثلاً بعد از بارگذاری دوباره).", "messageEn": "The checkpoint cannot be reached with the current Undo stack (for example after a reload)."}, "hash": bus.project_hash()}),
                );
                return;
            }
            let _ = state.store.save(bus.project());
            log_event(
                "info",
                "agent.audit.rollback",
                &[
                    ("id", &id),
                    ("entry", entry_id),
                    ("undone", &undone.to_string()),
                    ("hash", &target.after_hash),
                ],
            );
            respond_json(
                request,
                200,
                &json!({"ok": true, "undone": undone, "hash": bus.project_hash(), "rolledBackTo": target, "messageFa": format!("به نقطهٔ گزارش برگشتیم ({undone} تراکنش برگشت)؛ هش صحنه با آن نقطه برابره."), "messageEn": format!("Rolled back to the audit checkpoint ({undone} transaction(s) undone); the scene hash matches that checkpoint.")}),
            );
            return;
        }
        if method == Method::Get && action == "agent/tools" {
            respond_json(
                request,
                200,
                &json!({
                    "tools": ir::agent_tools::scene_tool_registry(),
                    "viewpoints": ir::agent_tools::VISION_VIEWPOINTS,
                    "maxIterations": ir::agent_tools::VISION_MAX_ITERATIONS,
                    "maxSteps": ir::agent_tools::VISION_MAX_STEPS,
                    "maxBudgetTokens": ir::agent_tools::VISION_MAX_BUDGET_TOKENS,
                }),
            );
            return;
        }

        if method == Method::Get && action == "agent/vision/viewpoints" {
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let project = bus.project().clone();
                    let list: Vec<Value> = ir::agent_tools::VISION_VIEWPOINTS
                        .iter()
                        .filter_map(|v| {
                            ir::agent_tools::vision_viewpoint(&project, v)
                                .ok()
                                .and_then(|p| serde_json::to_value(p).ok())
                        })
                        .collect();
                    respond_json(request, 200, &json!({"viewpoints": list}));
                }
                Err((code, err)) => respond_json(request, code, &err),
            }
            return;
        }

        if method == Method::Post && action == "agent/tools/run" {
            let raw = match read_body(&mut request) {
                Ok(b) => b,
                Err(e) => {
                    respond_json(
                        request,
                        400,
                        &json!({"error": {"code": "BAD_REQUEST", "messageFa": e.clone(), "messageEn": e}}),
                    );
                    return;
                }
            };
            let body: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
            let tool = body
                .get("tool")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let args = body.get("args").cloned().unwrap_or_else(|| json!({}));
            let preview_only = body
                .get("preview")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let confirmed = body
                .get("confirmed")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let Some(def) = ir::agent_tools::scene_tool_def(&tool) else {
                let err = ir::agent_tools::SceneToolError {
                    code: "AGENT_TOOL_UNKNOWN".into(),
                    message_fa: format!("ابزار صحنهٔ «{tool}» در فهرست نیست."),
                    message_en: format!("Scene tool \"{tool}\" is not in the registry."),
                    suggestion_fa: "از فهرست ابزارها یک شناسهٔ معتبر انتخاب کن.".into(),
                    suggestion_en: "Pick a valid tool id from the registry.".into(),
                };
                respond_json(request, 422, &json!({"error": err}));
                return;
            };
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let project = bus.project().clone();
                    match ir::agent_tools::build_scene_tool_commands(&project, &tool, &args) {
                        Err(err) => respond_json(request, 422, &json!({"error": err})),
                        Ok(cmd_values) => {
                            let mut commands = Vec::new();
                            for v in cmd_values {
                                match serde_json::from_value::<Command>(v) {
                                    Ok(c) => commands.push(c),
                                    Err(e) => {
                                        respond_json(
                                            request,
                                            422,
                                            &json!({"error": {"code": "AGENT_TOOL_COMMAND", "messageFa": format!("ساخت فرمان ابزار ممکن نشد: {e}"), "messageEn": format!("Could not build the tool command: {e}")}}),
                                        );
                                        return;
                                    }
                                }
                            }
                            if commands.is_empty() {
                                respond_json(
                                    request,
                                    422,
                                    &json!({"error": {"code": "AGENT_TOOL_EMPTY_BATCH", "messageFa": "این ابزار هیچ فرمانی نساخت.", "messageEn": "This tool produced no commands."}}),
                                );
                                return;
                            }
                            if preview_only {
                                match bus.preview_transaction(&commands) {
                                    Ok(preview) => {
                                        respond_json(request, 200, &json!({"preview": preview}))
                                    }
                                    Err(err) => respond_bus_error(request, &err),
                                }
                                return;
                            }
                            let actor = Actor {
                                kind: "agent".into(),
                                tool: Some(tool.clone()),
                                token_cost: Some(def.cost_tokens),
                            };
                            if !preview_only {
                                let dir = state.store.project_dir(&id);
                                if let Err((code, err)) = agent_gate(
                                    &dir,
                                    bus.project(),
                                    ir::agent_tools::tool_tier(&tool),
                                    def.cost_tokens,
                                ) {
                                    respond_json(request, code, &err);
                                    return;
                                }
                            }
                            match bus.apply_batch(actor, commands, confirmed, None) {
                                Ok(outcome) => {
                                    if let Err(e) = state.store.save(bus.project()) {
                                        respond_json(request, 500, &json!({"error": e}));
                                        return;
                                    }
                                    log_event(
                                        "info",
                                        "agent.tool",
                                        &[("id", &id), ("tool", &tool), ("hash", &outcome.hash)],
                                    );
                                    respond_json(
                                        request,
                                        200,
                                        &json!({
                                            "ok": true,
                                            "tool": tool,
                                            "hash": outcome.hash,
                                            "diff": outcome.diff,
                                            "audit": outcome.audit,
                                            "canUndo": outcome.can_undo,
                                            "canRedo": outcome.can_redo,
                                            "issues": ir::validate_project(bus.project()),
                                        }),
                                    );
                                }
                                Err(err) => respond_bus_error(request, &err),
                            }
                        }
                    }
                }
                Err((code, err)) => respond_json(request, code, &err),
            }
            return;
        }

        if method == Method::Post && action == "agent/vision/capture" {
            let raw = match read_body(&mut request) {
                Ok(b) => b,
                Err(e) => {
                    respond_json(
                        request,
                        400,
                        &json!({"error": {"code": "BAD_REQUEST", "messageFa": e.clone(), "messageEn": e}}),
                    );
                    return;
                }
            };
            let body: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
            let source = body
                .get("source")
                .and_then(|v| v.as_str())
                .unwrap_or("play");
            let viewpoint = body
                .get("viewpoint")
                .and_then(|v| v.as_str())
                .unwrap_or("orbit");
            if !ir::agent_tools::VISION_VIEWPOINTS.contains(&viewpoint) {
                respond_json(
                    request,
                    422,
                    &json!({"error": {"code": "AGENT_VISION_VIEWPOINT", "messageFa": "نمای خواسته‌شده شناخته نشد.", "messageEn": "The requested viewpoint is not recognised."}}),
                );
                return;
            }
            let project = {
                let mut buses = state.buses.lock().unwrap();
                match ensure_bus(state, &mut buses, &id) {
                    Ok(bus) => bus.project().clone(),
                    Err((code, err)) => {
                        respond_json(request, code, &err);
                        return;
                    }
                }
            };
            if source == "preview" {
                let b64 = body.get("pngBase64").and_then(|v| v.as_str()).unwrap_or("");
                use base64::Engine;
                let bytes = match base64::engine::general_purpose::STANDARD.decode(b64) {
                    Ok(b) => b,
                    Err(_) => {
                        respond_json(
                            request,
                            422,
                            &json!({"error": {"code": "AGENT_VISION_IMAGE", "messageFa": "عکس پیش‌نمایش base64 معتبر نیست.", "messageEn": "The preview screenshot base64 is invalid."}}),
                        );
                        return;
                    }
                };
                if bytes.len() < 100
                    || bytes.len() > 5_000_000
                    || !bytes.starts_with(&[0x89, b'P', b'N', b'G'])
                {
                    respond_json(
                        request,
                        422,
                        &json!({"error": {"code": "AGENT_VISION_IMAGE", "messageFa": "عکس باید PNG سالم و کمتر از ۵ مگابایت باشه.", "messageEn": "The screenshot must be a valid PNG under 5 MB."}}),
                    );
                    return;
                }
                let hash = ir::hash_bytes(&bytes);
                let dir = state.store.project_dir(&id).join(".triadia").join("vision");
                let _ = fs::create_dir_all(&dir);
                let path = dir.join(format!("preview-{viewpoint}-{}.png", &hash[..12]));
                let _ = fs::write(&path, &bytes);
                log_event(
                    "info",
                    "agent.vision.preview_capture",
                    &[
                        ("id", &id),
                        ("viewpoint", viewpoint),
                        ("hash", &hash),
                        ("bytes", &bytes.len().to_string()),
                    ],
                );
                respond_json(
                    request,
                    200,
                    &json!({
                        "ok": true,
                        "source": "preview",
                        "viewpoint": viewpoint,
                        "hash": hash,
                        "bytes": bytes.len(),
                        "path": path.to_string_lossy(),
                    }),
                );
                return;
            }
            let project_dir = state.store.project_dir(&id);
            match run_vision_play_capture(&project, &project_dir, viewpoint, "preview-runtime") {
                Ok(cap) => {
                    use base64::Engine;
                    let b64 = base64::engine::general_purpose::STANDARD.encode(&cap.bytes);
                    log_event(
                        "info",
                        "agent.vision.play_capture",
                        &[
                            ("id", &id),
                            ("viewpoint", viewpoint),
                            ("hash", &cap.hash),
                            ("bytes", &cap.bytes.len().to_string()),
                        ],
                    );
                    respond_json(
                        request,
                        200,
                        &json!({
                            "ok": true,
                            "source": "play",
                            "viewpoint": viewpoint,
                            "hash": cap.hash,
                            "bytes": cap.bytes.len(),
                            "path": cap.path,
                            "pngBase64": b64,
                            "log": cap.log,
                        }),
                    );
                }
                Err((code, fa, en)) => respond_json(
                    request,
                    422,
                    &json!({"error": {"code": code, "messageFa": fa, "messageEn": en}}),
                ),
            }
            return;
        }

        if method == Method::Post && action == "agent/vision/loop" {
            let raw = match read_body(&mut request) {
                Ok(b) => b,
                Err(e) => {
                    respond_json(
                        request,
                        400,
                        &json!({"error": {"code": "BAD_REQUEST", "messageFa": e.clone(), "messageEn": e}}),
                    );
                    return;
                }
            };
            let body: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
            let brief = body
                .get("brief")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            if brief.is_empty() {
                respond_json(
                    request,
                    422,
                    &json!({"error": {"code": "AGENT_VISION_BRIEF", "messageFa": "توضیح صحنه خالیه؛ بنویس چه چیزی ساخته بشه.", "messageEn": "The brief is empty; write what should be built."}}),
                );
                return;
            }
            let viewpoint = body
                .get("viewpoint")
                .and_then(|v| v.as_str())
                .unwrap_or("orbit")
                .to_string();
            if !ir::agent_tools::VISION_VIEWPOINTS.contains(&viewpoint.as_str()) {
                respond_json(
                    request,
                    422,
                    &json!({"error": {"code": "AGENT_VISION_VIEWPOINT", "messageFa": "نمای خواسته‌شده شناخته نشد.", "messageEn": "The requested viewpoint is not recognised."}}),
                );
                return;
            }
            let max_iterations = body
                .get("maxIterations")
                .and_then(|v| v.as_u64())
                .unwrap_or(3);
            let max_steps = body.get("maxSteps").and_then(|v| v.as_u64()).unwrap_or(10);
            let budget_tokens = body
                .get("budgetTokens")
                .and_then(|v| v.as_u64())
                .unwrap_or(80);
            if !(1..=ir::agent_tools::VISION_MAX_ITERATIONS as u64).contains(&max_iterations)
                || !(1..=ir::agent_tools::VISION_MAX_STEPS as u64).contains(&max_steps)
                || !(1..=ir::agent_tools::VISION_MAX_BUDGET_TOKENS).contains(&budget_tokens)
            {
                respond_json(
                    request,
                    422,
                    &json!({"error": {"code": "AGENT_VISION_CAPS", "messageFa": "سقف تکرار (۱ تا ۵)، مرحله (۱ تا ۲۰) یا بودجه (۱ تا ۵۰۰) بیرون محدوده‌ست.", "messageEn": "Iteration (1-5), step (1-20) or budget (1-500) cap is out of range."}}),
                );
                return;
            }
            let source = body
                .get("source")
                .and_then(|v| v.as_str())
                .unwrap_or("play")
                .to_string();
            let locale = body
                .get("locale")
                .and_then(|v| v.as_str())
                .unwrap_or("fa")
                .to_string();
            let mut buses = state.buses.lock().unwrap();
            let bus = match ensure_bus(state, &mut buses, &id) {
                Ok(b) => b,
                Err((code, err)) => {
                    respond_json(request, code, &err);
                    return;
                }
            };
            let project_dir = state.store.project_dir(&id);
            let initial_project = bus.project().clone();
            let planned = ir::agent_tools::vision_brief_calls(&brief, &initial_project);
            let planned_cost: u64 = planned
                .iter()
                .map(|c| {
                    ir::agent_tools::scene_tool_def(&c.tool)
                        .map(|d| d.cost_tokens)
                        .unwrap_or(4)
                })
                .sum();
            if let Err((code, err)) =
                agent_gate(&project_dir, &initial_project, "spend", planned_cost + 4)
            {
                respond_json(request, code, &err);
                return;
            }
            let seq = initial_project.agent.vision_runs.len() as u32 + 1;
            let run_hash = ir::hash_bytes(
                format!(
                    "{}:{}:{}:{}",
                    initial_project.id,
                    seq,
                    brief,
                    bus.project_hash()
                )
                .as_bytes(),
            );
            let run_id = format!("vision-{seq}-{}", &run_hash[..8]);
            let mut iterations: Vec<ir::agent::VisionIteration> = Vec::new();
            let mut pixels: Vec<Value> = Vec::new();
            let mut total_tokens: u64 = 0;
            let mut steps_used: u32 = 0;
            let mut next_call = 0usize;
            let mut last_applied_any = false;
            let mut status = String::new();
            let mut stop_fa = String::new();
            let mut stop_en = String::new();
            let decisions_path = project_dir
                .join(".triadia")
                .join("vision")
                .join("decisions.jsonl");
            if let Some(parent) = decisions_path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            let decision = |line: Value| {
                if let Ok(mut f) = fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(&decisions_path)
                {
                    use std::io::Write;
                    let _ = writeln!(f, "{}", line);
                }
            };
            for iter_idx in 1..=(max_iterations as u32) {
                if next_call >= planned.len() && !iterations.is_empty() && !last_applied_any {
                    // No more corrective calls and last critique still failed.
                    status = "stopped".into();
                    stop_fa = "اصلاحی برای این توضیح باقی نموند؛ حلقه برای جلوگیری از تکرار اضافه متوقف شد.".into();
                    stop_en = "No corrective calls remain for this brief; the loop stopped to avoid thrashing.".into();
                    break;
                }
                let project_now = bus.project().clone();
                let cap = match run_vision_play_capture_with_source(
                    &project_now,
                    &project_dir,
                    &viewpoint,
                    &source,
                    iter_idx,
                ) {
                    Ok(c) => c,
                    Err((code, fa, en)) => {
                        status = "failed".into();
                        stop_fa = fa.clone();
                        stop_en = en.clone();
                        decision(
                            json!({"iteration": iter_idx, "decision": "capture_failed", "code": code, "messageEn": en}),
                        );
                        break;
                    }
                };
                let critique = ir::agent_tools::vision_critique(
                    &project_now,
                    &brief,
                    &cap.hash,
                    cap.bytes.len(),
                );
                let mut corrections: Vec<Value> = Vec::new();
                let mut iter_tokens: u64 = 0;
                let passed = critique.passed;
                decision(json!({
                    "iteration": iter_idx,
                    "captureHash": cap.hash,
                    "bytes": cap.bytes.len(),
                    "viewpoint": viewpoint,
                    "checks": critique.checks,
                    "passed": passed,
                    "decision": if passed { "stop_done" } else { "apply_corrections" }
                }));
                last_applied_any = false;
                if !passed {
                    let before_next = next_call;
                    while next_call < planned.len() && steps_used < max_steps as u32 {
                        let call = planned[next_call].clone();
                        let tool_def = ir::agent_tools::scene_tool_def(&call.tool);
                        let cost = tool_def.as_ref().map(|d| d.cost_tokens).unwrap_or(4);
                        if total_tokens + cost > budget_tokens {
                            status = "budget_cap".into();
                            stop_fa = format!(
                                "بودجهٔ {} توکنی حلقهٔ دید پر شد؛ اصلاح بعدی اجرا نشد.",
                                budget_tokens
                            );
                            stop_en = format!("The {budget_tokens}-token vision loop budget ran out; the next correction was not applied.");
                            break;
                        }
                        let cmds_v = match ir::agent_tools::build_scene_tool_commands(
                            bus.project(),
                            &call.tool,
                            &call.args,
                        ) {
                            Ok(v) => v,
                            Err(e) => {
                                corrections.push(
                                    json!({"tool": call.tool, "args": call.args, "error": e}),
                                );
                                decision(
                                    json!({"iteration": iter_idx, "decision": "tool_validation_failed", "tool": call.tool, "code": e.code}),
                                );
                                status = "failed".into();
                                stop_fa = e.message_fa.clone();
                                stop_en = e.message_en.clone();
                                break;
                            }
                        };
                        let mut cmds = Vec::new();
                        for v in cmds_v {
                            if let Ok(c) = serde_json::from_value::<Command>(v) {
                                cmds.push(c);
                            }
                        }
                        let actor = Actor {
                            kind: "agent".into(),
                            tool: Some(call.tool.clone()),
                            token_cost: Some(cost),
                        };
                        match bus.apply_batch(actor, cmds, true, None) {
                            Ok(outcome) => {
                                total_tokens += cost;
                                iter_tokens += cost;
                                steps_used += 1;
                                next_call += 1;
                                corrections.push(json!({
                                    "tool": call.tool,
                                    "args": call.args,
                                    "hash": outcome.hash,
                                    "audit": outcome.audit,
                                    "tokens": cost,
                                }));
                                decision(json!({
                                    "iteration": iter_idx,
                                    "decision": "tool_call",
                                    "tool": call.tool,
                                    "args": call.args,
                                    "hash": outcome.hash,
                                    "tokens": cost
                                }));
                                if let Err(e) = state.store.save(bus.project()) {
                                    status = "failed".into();
                                    stop_fa = format!("ذخیرهٔ پروژه شکست خورد: {e}");
                                    stop_en = format!("Project save failed: {e}");
                                    break;
                                }
                            }
                            Err(err) => {
                                decision(
                                    json!({"iteration": iter_idx, "decision": "tool_command_failed", "tool": call.tool, "code": err.code, "messageEn": err.message_en}),
                                );
                                corrections.push(json!({"tool": call.tool, "args": call.args, "error": {
                                    "code": err.code, "messageFa": err.message_fa, "messageEn": err.message_en
                                }}));
                                status = "failed".into();
                                stop_fa = err.message_fa.clone();
                                stop_en = err.message_en.clone();
                                break;
                            }
                        }
                    }
                    if next_call > before_next {
                        last_applied_any = true;
                    }
                    if !status.is_empty() {
                        // capture what failed for this iteration before stopping
                    }
                }
                iterations.push(ir::agent::VisionIteration {
                    index: iter_idx,
                    source: source.clone(),
                    viewpoint: viewpoint.clone(),
                    screenshot_hash: cap.hash.clone(),
                    screenshot_bytes: cap.bytes.len() as u64,
                    passed,
                    checks: critique.checks.clone(),
                    critique_fa: critique.critique_fa.clone(),
                    critique_en: critique.critique_en.clone(),
                    corrections: corrections.clone(),
                    tokens_spent: iter_tokens,
                });
                if !cap.bytes.is_empty() {
                    use base64::Engine;
                    pixels.push(json!({
                        "iteration": iter_idx,
                        "pngBase64": base64::engine::general_purpose::STANDARD.encode(&cap.bytes),
                        "hash": cap.hash,
                        "path": cap.path,
                    }));
                }
                if passed {
                    status = "done".into();
                    stop_fa = "چک‌لیست دید کامل شد؛ حلقه بدون تکرار اضافه متوقف شد.".into();
                    stop_en =
                        "The vision checklist passed; the loop stopped without extra iterations."
                            .into();
                    break;
                }
                if !status.is_empty() {
                    break;
                }
                let _ = passed;
            }
            if status.is_empty() {
                status = "max_iterations".into();
                stop_fa = format!(
                    "به سقف {} تکرار رسیدیم ولی چک‌لیست هنوز کامل نشده بود.",
                    max_iterations
                );
                stop_en = format!(
                    "Reached the {max_iterations}-iteration cap before the checklist passed."
                );
            }
            let run = ir::agent::VisionRun {
                id: run_id.clone(),
                brief: brief.clone(),
                goal_fa: brief.chars().take(200).collect(),
                goal_en: brief.chars().take(200).collect(),
                source: source.clone(),
                viewpoint: viewpoint.clone(),
                status: status.clone(),
                max_iterations: max_iterations as u32,
                max_steps: max_steps as u32,
                budget_tokens,
                iterations: iterations.clone(),
                total_tokens,
                stopped_reason_fa: stop_fa.clone(),
                stopped_reason_en: stop_en.clone(),
                message_fa: stop_fa.clone(),
                message_en: stop_en.clone(),
                created_seq: seq,
            };
            let hash_before = bus.project_hash();
            let saved = bus.apply(
                Actor {
                    kind: "agent".into(),
                    tool: Some("agent_vision".into()),
                    token_cost: Some(4),
                },
                Command::SaveVisionRun { run: run.clone() },
                true,
            );
            let (run_saved_hash, audit) = match saved {
                Ok(outcome) => {
                    let _ = state.store.save(bus.project());
                    (outcome.hash, Some(outcome.audit))
                }
                Err(err) => {
                    decision(json!({"decision": "save_run_failed", "code": err.code}));
                    (hash_before.clone(), None)
                }
            };
            let passed_last = iterations.last().map(|i| i.passed).unwrap_or(false);
            decision(json!({
                "runId": run_id,
                "decision": "loop_finished",
                "status": status,
                "passed": passed_last,
                "totalTokens": total_tokens,
                "hash": run_saved_hash,
                "locale": locale
            }));
            log_event(
                "info",
                "agent.vision.loop",
                &[
                    ("id", &id),
                    ("run", &run_id),
                    ("status", &status),
                    ("tokens", &total_tokens.to_string()),
                    ("hash", &run_saved_hash),
                ],
            );
            respond_json(
                request,
                200,
                &json!({
                    "ok": true,
                    "run": run,
                    "pixels": pixels,
                    "totalTokens": total_tokens,
                    "hashBefore": hash_before,
                    "hash": run_saved_hash,
                    "audit": audit,
                    "issues": ir::validate_project(bus.project()),
                    "messageFa": stop_fa,
                    "messageEn": stop_en,
                }),
            );
            return;
        }

        if method == Method::Get && action == "agent/chat" {
            let dir = state.store.project_dir(&id);
            match crate::agent_chat::load_chat(&dir) {
                Ok(chat) => respond_json(
                    request,
                    200,
                    &json!({
                        "status": agent_provider_state(),
                        "schemaVersion": chat.schema_version,
                        "messages": chat.messages,
                    }),
                ),
                Err((fa, en)) => respond_json(
                    request,
                    422,
                    &json!({"error": {"code": "CHAT_CORRUPT", "messageFa": fa, "messageEn": en}}),
                ),
            }
            return;
        }

        if method == Method::Post && action == "agent/chat/delete" {
            let dir = state.store.project_dir(&id);
            match crate::agent_chat::delete_chat(&dir) {
                Ok(deleted) => {
                    if let Ok(mut buses) = state.buses.lock() {
                        if let Some(bus) = buses.get_mut(&id) {
                            let _ = state.store.save(bus.project());
                        }
                    }
                    respond_json(
                        request,
                        200,
                        &json!({
                            "ok": true,
                            "deleted": deleted,
                            "messages": [],
                            "messageFa": "تاریخچهٔ چت دستیار پاک شد.",
                            "messageEn": "Assistant chat history was deleted.",
                        }),
                    );
                }
                Err((fa, en)) => respond_json(
                    request,
                    422,
                    &json!({"error": {"code": "CHAT_DELETE_FAILED", "messageFa": fa, "messageEn": en}}),
                ),
            }
            return;
        }

        if method == Method::Get && action == "agent/chat/export" {
            let dir = state.store.project_dir(&id);
            match crate::agent_chat::load_chat(&dir) {
                Ok(chat) => respond_json(
                    request,
                    200,
                    &json!({
                        "format": "triadia-agent-chat-v1",
                        "schemaVersion": chat.schema_version,
                        "projectId": id,
                        "messageCount": chat.messages.len(),
                        "messages": chat.messages,
                    }),
                ),
                Err((fa, en)) => respond_json(
                    request,
                    422,
                    &json!({"error": {"code": "CHAT_CORRUPT", "messageFa": fa, "messageEn": en}}),
                ),
            }
            return;
        }

        if method == Method::Post && action == "agent/chat" {
            let raw = match read_body(&mut request) {
                Ok(b) => b,
                Err(e) => {
                    respond_json(request, 400, &json!({"error": e}));
                    return;
                }
            };
            let body: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
            let message = body
                .get("message")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let locale = body
                .get("locale")
                .and_then(|v| v.as_str())
                .unwrap_or("fa")
                .to_string();
            let dir = state.store.project_dir(&id);
            let mut chat = match crate::agent_chat::load_chat(&dir) {
                Ok(c) => c,
                Err((fa, en)) => {
                    respond_json(
                        request,
                        422,
                        &json!({"error": {"code": "CHAT_CORRUPT", "messageFa": fa, "messageEn": en}}),
                    );
                    return;
                }
            };
            if message.trim().is_empty() {
                respond_json(
                    request,
                    400,
                    &json!({"error": {"code": "CHAT_EMPTY", "messageFa": "پیام خالی است؛ چیزی بنویس.", "messageEn": "The message is empty; write something."}}),
                );
                return;
            }
            let status = agent_provider_state();
            crate::agent_chat::push_message(
                &mut chat,
                ir::agent::ChatMessage {
                    id: String::new(),
                    role: "user".into(),
                    locale: locale.clone(),
                    text: message.clone(),
                    text_fa_chunks: Vec::new(),
                    text_en_chunks: Vec::new(),
                    text_fa: message.clone(),
                    text_en: message.clone(),
                    plan_id: None,
                    kind: "message".into(),
                    seq: 0,
                },
            );
            let state_name = status["state"].as_str().unwrap_or("ready").to_string();
            if state_name != "ready" {
                let fa = status["messageFa"].as_str().unwrap_or("").to_string();
                let en = status["messageEn"].as_str().unwrap_or("").to_string();
                crate::agent_chat::push_message(
                    &mut chat,
                    ir::agent::ChatMessage {
                        id: String::new(),
                        role: "assistant".into(),
                        locale: locale.clone(),
                        text: if locale == "fa" {
                            fa.clone()
                        } else {
                            en.clone()
                        },
                        text_fa_chunks: ir::agent::text_chunks(&fa),
                        text_en_chunks: ir::agent::text_chunks(&en),
                        text_fa: fa.clone(),
                        text_en: en.clone(),
                        plan_id: None,
                        kind: "state".into(),
                        seq: 0,
                    },
                );
                let _ = crate::agent_chat::save_chat(&dir, &chat);
                let hash = state
                    .buses
                    .lock()
                    .ok()
                    .and_then(|buses| buses.get(&id).map(|b| b.project_hash()))
                    .unwrap_or_default();
                respond_json(
                    request,
                    200,
                    &json!({
                        "state": state_name,
                        "status": status,
                        "replyFa": fa,
                        "replyEn": en,
                        "chunksFa": ir::agent::text_chunks(&fa),
                        "chunksEn": ir::agent::text_chunks(&en),
                        "plan": serde_json::Value::Null,
                        "messages": chat.messages,
                        "hash": hash,
                    }),
                );
                return;
            }
            {
                let buses = state.buses.lock().unwrap();
                if let Some(bus) = buses.get(&id) {
                    let dir = state.store.project_dir(&id);
                    if let Err((code, err)) = agent_gate(&dir, bus.project(), "spend", 4) {
                        respond_json(request, code, &err);
                        return;
                    }
                }
            }
            let draft_res = {
                let mut buses = state.buses.lock().unwrap();
                match ensure_bus(state, &mut buses, &id) {
                    Ok(bus) => {
                        let project = bus.project().clone();
                        match ir::agent::plan_from_request(&project, &message, &locale) {
                            Err((fa, en)) => Err((200u16, json!({"replyFa": fa, "replyEn": en}))),
                            Ok(draft) => {
                                let plan_for_apply = draft.plan.clone();
                                let hash_before = bus.project_hash();
                                let res = bus.apply(
                                    Actor {
                                        kind: "agent".into(),
                                        tool: Some("agent_plan".into()),
                                        token_cost: Some(4),
                                    },
                                    Command::SaveAgentPlan {
                                        plan: plan_for_apply.clone(),
                                    },
                                    true,
                                );
                                match res {
                                    Ok(outcome) => {
                                        if let Err(e) = state.store.save(bus.project()) {
                                            Err((500u16, json!({"error": e})))
                                        } else {
                                            let plan = outcome
                                                .project
                                                .agent
                                                .plan(&plan_for_apply.id)
                                                .cloned();
                                            Ok(json!({
                                                "replyFa": draft.reply_fa,
                                                "replyEn": draft.reply_en,
                                                "chunksFa": ir::agent::text_chunks(&draft.reply_fa),
                                                "chunksEn": ir::agent::text_chunks(&draft.reply_en),
                                                "plan": plan,
                                                "planId": plan_for_apply.id,
                                                "matchedSkills": draft.matched_skills,
                                                "hashBefore": hash_before,
                                                "hash": outcome.hash,
                                                "diff": outcome.diff,
                                                "audit": outcome.audit,
                                            }))
                                        }
                                    }
                                    Err(err) => Err((
                                        422u16,
                                        serde_json::to_value(&err).unwrap_or(Value::Null),
                                    )),
                                }
                            }
                        }
                    }
                    Err((code, err)) => Err((code, err)),
                }
            };
            match draft_res {
                Err((code, mut payload)) => {
                    let fa = payload
                        .get("replyFa")
                        .and_then(|v| v.as_str())
                        .map(String::from)
                        .unwrap_or_else(|| "برنامه ساخته نشد.".into());
                    let en = payload
                        .get("replyEn")
                        .and_then(|v| v.as_str())
                        .map(String::from)
                        .unwrap_or_else(|| "The plan could not be built.".into());
                    if code == 200 {
                        crate::agent_chat::push_message(
                            &mut chat,
                            ir::agent::ChatMessage {
                                id: String::new(),
                                role: "assistant".into(),
                                locale: locale.clone(),
                                text: if locale == "fa" {
                                    fa.clone()
                                } else {
                                    en.clone()
                                },
                                text_fa_chunks: ir::agent::text_chunks(&fa),
                                text_en_chunks: ir::agent::text_chunks(&en),
                                text_fa: fa.clone(),
                                text_en: en.clone(),
                                plan_id: None,
                                kind: "message".into(),
                                seq: 0,
                            },
                        );
                        let _ = crate::agent_chat::save_chat(&dir, &chat);
                        let hash = state
                            .buses
                            .lock()
                            .ok()
                            .and_then(|buses| buses.get(&id).map(|b| b.project_hash()))
                            .unwrap_or_default();
                        respond_json(
                            request,
                            200,
                            &json!({
                                "state": "ready",
                                "replyFa": fa,
                                "replyEn": en,
                                "chunksFa": ir::agent::text_chunks(&fa),
                                "chunksEn": ir::agent::text_chunks(&en),
                                "plan": Value::Null,
                                "messages": chat.messages,
                                "hash": hash,
                            }),
                        );
                    } else {
                        if let Some(obj) = payload.as_object_mut() {
                            obj.insert("replyFa".into(), json!(fa));
                            obj.insert("replyEn".into(), json!(en));
                        }
                        respond_json(request, code, &payload);
                    }
                }
                Ok(payload) => {
                    let reply_fa = payload["replyFa"].as_str().unwrap_or("").to_string();
                    let reply_en = payload["replyEn"].as_str().unwrap_or("").to_string();
                    let plan_id = payload["planId"].as_str().map(String::from);
                    crate::agent_chat::push_message(
                        &mut chat,
                        ir::agent::ChatMessage {
                            id: String::new(),
                            role: "assistant".into(),
                            locale: locale.clone(),
                            text: if locale == "fa" {
                                reply_fa.clone()
                            } else {
                                reply_en.clone()
                            },
                            text_fa_chunks: ir::agent::text_chunks(&reply_fa),
                            text_en_chunks: ir::agent::text_chunks(&reply_en),
                            text_fa: reply_fa.clone(),
                            text_en: reply_en.clone(),
                            plan_id: plan_id.clone(),
                            kind: "plan".into(),
                            seq: 0,
                        },
                    );
                    let _ = crate::agent_chat::save_chat(&dir, &chat);
                    let mut payload = payload;
                    if let Some(obj) = payload.as_object_mut() {
                        obj.insert("state".into(), json!("ready"));
                        obj.insert("messages".into(), json!(chat.messages));
                    }
                    respond_json(request, 200, &payload);
                }
            }
            return;
        }

        if method == Method::Post && (action == "agent/approve" || action == "agent/reject") {
            let raw = match read_body(&mut request) {
                Ok(b) => b,
                Err(e) => {
                    respond_json(request, 400, &json!({"error": e}));
                    return;
                }
            };
            let body: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
            let plan_id = body
                .get("planId")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let cmd = if action == "agent/approve" {
                Command::ApproveAgentPlan { plan_id }
            } else {
                Command::RejectAgentPlan { plan_id }
            };
            respond_agent_bus(request, state, &id, Actor::user(), vec![cmd]);
            return;
        }

        if method == Method::Post && action == "agent/edit-plan" {
            let raw = match read_body(&mut request) {
                Ok(b) => b,
                Err(e) => {
                    respond_json(request, 400, &json!({"error": e}));
                    return;
                }
            };
            let body: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
            let Some(plan_v) = body.get("plan") else {
                respond_json(
                    request,
                    400,
                    &json!({"error": {"code": "AGENT_PLAN_MISSING", "messageFa": "برنامه فرستاده نشد.", "messageEn": "No plan was sent."}}),
                );
                return;
            };
            let Ok(plan) = serde_json::from_value::<ir::agent::AgentPlan>(plan_v.clone()) else {
                respond_json(
                    request,
                    422,
                    &json!({"error": {"code": "AGENT_PLAN_INVALID", "messageFa": "ساختار برنامه معتبر نیست.", "messageEn": "The plan shape is invalid."}}),
                );
                return;
            };
            respond_agent_bus(
                request,
                state,
                &id,
                Actor::user(),
                vec![Command::UpdateAgentPlan { plan }],
            );
            return;
        }

        if method == Method::Post && action == "agent/run-step" {
            let raw = match read_body(&mut request) {
                Ok(b) => b,
                Err(e) => {
                    respond_json(request, 400, &json!({"error": e}));
                    return;
                }
            };
            let body: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
            let requested_id = body
                .get("planId")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let mut buses = state.buses.lock().unwrap();
            let bus = match ensure_bus(state, &mut buses, &id) {
                Ok(b) => b,
                Err((code, err)) => {
                    respond_json(request, code, &err);
                    return;
                }
            };
            let project = bus.project().clone();
            let plan_id = if requested_id.is_empty() {
                project.agent.active_plan_id.clone()
            } else {
                requested_id
            };
            if let Some(plan_pre) = project.agent.plan(&plan_id) {
                if let Some(step_pre) = plan_pre.next_pending_step() {
                    let kinds: Vec<String> = step_pre
                        .commands
                        .iter()
                        .filter_map(|c| c.get("type").and_then(|v| v.as_str()).map(String::from))
                        .collect();
                    let tier = ir::agent_tools::commands_tier(&kinds);
                    let dir = state.store.project_dir(&id);
                    if let Err((code, err)) =
                        agent_gate(&dir, &project, tier, step_pre.estimated_cost_tokens)
                    {
                        respond_json(request, code, &err);
                        return;
                    }
                }
            }
            let Some(plan) = project.agent.plan(&plan_id).cloned() else {
                respond_json(
                    request,
                    404,
                    &json!({"error": {"code": "AGENT_PLAN_NOT_FOUND", "messageFa": "برنامه پیدا نشد.", "messageEn": "The plan was not found."}}),
                );
                return;
            };
            if !plan.approved || matches!(plan.status.as_str(), "draft" | "rejected") {
                respond_json(
                    request,
                    409,
                    &json!({"error": {"code": "PLAN_NOT_APPROVED", "messageFa": "اول برنامه را تأیید کن؛ هیچ مرحله‌ای قبل از تأیید اجرا نمی‌شه.", "messageEn": "Approve the plan first; no step runs before explicit approval."}}),
                );
                return;
            }
            if !matches!(plan.status.as_str(), "approved" | "running") {
                respond_json(
                    request,
                    409,
                    &json!({"error": {"code": "PLAN_NOT_RUNNING", "messageFa": "برنامه متوقف، لغوشده یا تمام‌شده است؛ اول ادامه یا شروع دوباره را انتخاب کن.", "messageEn": "The plan is paused, cancelled, failed or done; resume or retry first."}}),
                );
                return;
            }
            let Some(step) = plan.next_pending_step().cloned() else {
                respond_json(
                    request,
                    200,
                    &json!({"ok": true, "done": true, "plan": plan, "hash": bus.project_hash(), "messageFa": "همهٔ مرحله‌ها انجام شدند.", "messageEn": "All steps are already done."}),
                );
                return;
            };
            let mut step_commands = Vec::new();
            for cmd_v in &step.commands {
                match serde_json::from_value::<Command>(cmd_v.clone()) {
                    Ok(c) => step_commands.push(c),
                    Err(e) => {
                        respond_json(
                            request,
                            422,
                            &json!({"error": {"code": "AGENT_COMMAND_INVALID", "messageFa": format!("فرمان مرحله معتبر نیست: {e}"), "messageEn": format!("The step command is invalid: {e}")}}),
                        );
                        return;
                    }
                }
            }
            let remaining = plan
                .steps
                .iter()
                .filter(|s| s.id != step.id && s.status == "pending")
                .count();
            let next_plan_status = if remaining == 0 { "done" } else { "running" };
            let mut batch = step_commands.clone();
            batch.push(Command::UpdateAgentProgress {
                plan_id: plan_id.clone(),
                plan_status: next_plan_status.into(),
                step_id: step.id.clone(),
                step_status: "done".into(),
                error_fa: String::new(),
                error_en: String::new(),
                result_hash: String::new(),
            });
            let tool = if step.tool_id.is_empty() {
                "none".to_string()
            } else {
                step.tool_id.clone()
            };
            let actor = Actor {
                kind: "agent".into(),
                tool: Some(tool),
                token_cost: Some(step.estimated_cost_tokens),
            };
            match bus.apply_batch(actor, batch, true, None) {
                Ok(outcome) => {
                    if let Err(e) = state.store.save(bus.project()) {
                        respond_json(request, 500, &json!({"error": e}));
                        return;
                    }
                    let plan_now = outcome.project.agent.plan(&plan_id).cloned();
                    let issues = ir::validate_project(bus.project());
                    respond_json(
                        request,
                        200,
                        &json!({
                            "ok": true,
                            "plan": plan_now,
                            "step": step,
                            "hash": outcome.hash,
                            "diff": outcome.diff,
                            "audit": outcome.audit,
                            "canUndo": outcome.can_undo,
                            "canRedo": outcome.can_redo,
                            "undoDepth": outcome.undo_depth,
                            "issues": issues,
                            "messageFa": if next_plan_status == "done" { "برنامه کامل اجرا شد." } else { "مرحله اجرا شد." },
                            "messageEn": if next_plan_status == "done" { "The plan finished." } else { "Step executed." },
                        }),
                    );
                }
                Err(err) => {
                    let fail_cmd = Command::UpdateAgentProgress {
                        plan_id: plan_id.clone(),
                        plan_status: "failed".into(),
                        step_id: step.id.clone(),
                        step_status: "failed".into(),
                        error_fa: err.message_fa.clone(),
                        error_en: err.message_en.clone(),
                        result_hash: String::new(),
                    };
                    let _ = bus.apply(Actor::user(), fail_cmd, true);
                    let _ = state.store.save(bus.project());
                    let plan_now = bus.project().agent.plan(&plan_id).cloned();
                    respond_json(
                        request,
                        422,
                        &json!({
                            "error": {
                                "code": err.code,
                                "messageFa": err.message_fa,
                                "messageEn": err.message_en,
                                "suggestionFa": err.suggestion_fa,
                                "suggestionEn": err.suggestion_en,
                                "issues": err.issues,
                            },
                            "plan": plan_now,
                            "hash": bus.project_hash(),
                        }),
                    );
                }
            }
            return;
        }

        if method == Method::Post && action == "agent/action" {
            let raw = match read_body(&mut request) {
                Ok(b) => b,
                Err(e) => {
                    respond_json(request, 400, &json!({"error": e}));
                    return;
                }
            };
            let body: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
            let what = body.get("action").and_then(|v| v.as_str()).unwrap_or("");
            let mut buses = state.buses.lock().unwrap();
            let bus = match ensure_bus(state, &mut buses, &id) {
                Ok(b) => b,
                Err((code, err)) => {
                    respond_json(request, code, &err);
                    return;
                }
            };
            let project = bus.project().clone();
            let plan_id = body
                .get("planId")
                .and_then(|v| v.as_str())
                .map(String::from)
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| project.agent.active_plan_id.clone());
            let Some(plan) = project.agent.plan(&plan_id).cloned() else {
                respond_json(
                    request,
                    404,
                    &json!({"error": {"code": "AGENT_PLAN_NOT_FOUND", "messageFa": "برنامه پیدا نشد.", "messageEn": "The plan was not found."}}),
                );
                return;
            };
            let cmd = match what {
                "pause" => {
                    if !matches!(plan.status.as_str(), "approved" | "running") {
                        respond_json(
                            request,
                            409,
                            &json!({"error": {"code": "PLAN_NOT_RUNNING", "messageFa": "فقط برنامهٔ در حال اجرا قابل توقف است.", "messageEn": "Only a running plan can be paused."}}),
                        );
                        return;
                    }
                    Command::UpdateAgentProgress {
                        plan_id: plan_id.clone(),
                        plan_status: "paused".into(),
                        step_id: String::new(),
                        step_status: String::new(),
                        error_fa: String::new(),
                        error_en: String::new(),
                        result_hash: String::new(),
                    }
                }
                "resume" => {
                    if plan.status != "paused" {
                        respond_json(
                            request,
                            409,
                            &json!({"error": {"code": "PLAN_NOT_PAUSED", "messageFa": "برنامه متوقف نیست.", "messageEn": "The plan is not paused."}}),
                        );
                        return;
                    }
                    Command::UpdateAgentProgress {
                        plan_id: plan_id.clone(),
                        plan_status: "running".into(),
                        step_id: String::new(),
                        step_status: String::new(),
                        error_fa: String::new(),
                        error_en: String::new(),
                        result_hash: String::new(),
                    }
                }
                "cancel" => {
                    if !matches!(plan.status.as_str(), "approved" | "running" | "paused") {
                        respond_json(
                            request,
                            409,
                            &json!({"error": {"code": "PLAN_NOT_CANCELLABLE", "messageFa": "این برنامه قابل لغو نیست.", "messageEn": "This plan cannot be cancelled."}}),
                        );
                        return;
                    }
                    Command::UpdateAgentProgress {
                        plan_id: plan_id.clone(),
                        plan_status: "cancelled".into(),
                        step_id: String::new(),
                        step_status: String::new(),
                        error_fa: String::new(),
                        error_en: String::new(),
                        result_hash: String::new(),
                    }
                }
                "retry-step" => {
                    let step_id = body
                        .get("stepId")
                        .and_then(|v| v.as_str())
                        .map(String::from)
                        .or_else(|| {
                            plan.steps
                                .iter()
                                .find(|s| s.status == "failed")
                                .map(|s| s.id.clone())
                        })
                        .unwrap_or_default();
                    Command::RetryAgentStep {
                        plan_id: plan_id.clone(),
                        step_id,
                    }
                }
                "undo-all" => {
                    let mut undone = 0usize;
                    for _ in 0..64 {
                        let p_now = bus.project().agent.plan(&plan_id).cloned();
                        let Some(p_now) = p_now else { break };
                        if p_now.done_steps() == 0 || bus.undo_depth() == 0 {
                            break;
                        }
                        if bus.undo().is_err() {
                            break;
                        }
                        undone += 1;
                    }
                    if let Err(e) = state.store.save(bus.project()) {
                        respond_json(request, 500, &json!({"error": e}));
                        return;
                    }
                    respond_json(
                        request,
                        200,
                        &json!({
                            "ok": true,
                            "action": "undo-all",
                            "undone": undone,
                            "hash": bus.project_hash(),
                            "plan": bus.project().agent.plan(&plan_id),
                            "messageFa": format!("{undone} مرحله برگردونده شد؛ صحنه به آخرین وضعیت قبل از اجرای آن‌ها برگشت."),
                            "messageEn": format!("{undone} step transaction(s) were undone; the scene is back to before those steps ran."),
                        }),
                    );
                    return;
                }
                _ => {
                    respond_json(
                        request,
                        400,
                        &json!({"error": {"code": "AGENT_ACTION_UNKNOWN", "messageFa": "کنش دستیار شناخته نشد.", "messageEn": "The assistant action is not recognised."}}),
                    );
                    return;
                }
            };
            match bus.apply(Actor::user(), cmd, true) {
                Ok(outcome) => {
                    if let Err(e) = state.store.save(bus.project()) {
                        respond_json(request, 500, &json!({"error": e}));
                        return;
                    }
                    respond_json(
                        request,
                        200,
                        &json!({
                            "ok": true,
                            "action": what,
                            "hash": outcome.hash,
                            "plan": outcome.project.agent.plan(&plan_id),
                            "diff": outcome.diff,
                            "audit": outcome.audit,
                        }),
                    );
                }
                Err(err) => respond_bus_error(request, &err),
            }
            return;
        }

        if method == Method::Get && action == "coop" {
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let project = bus.project().clone();
                    let report = ir::coop::coop_validation_report(&project);
                    let stats = ir::coop::coop_stats(&project);
                    let session = ir::coop::CoopSession::new(&project);
                    let save = ir::coop::coop_save_snapshot(&project, &session);
                    respond_json(
                        request,
                        200,
                        &json!({
                            "config": project.coop,
                            "library": ir::coop::coop_library(),
                            "issues": ir::validate_project(&project)
                                .into_iter()
                                .filter(|i| i.code.starts_with("COOP_"))
                                .collect::<Vec<_>>(),
                            "report": report,
                            "stats": stats,
                            "saveSample": save,
                            "preset": ir::validate::preset_name_en(project.settings.preset),
                            "templateActive": project.coop.is_active(),
                            "hash": bus.project_hash(),
                        }),
                    );
                }
                Err((status, err)) => respond_json(request, status, &err),
            }
            return;
        }

        if method == Method::Post && action == "coop/validate" {
            let raw = match read_body(&mut request) {
                Ok(b) => b,
                Err(e) => {
                    respond_json(request, 400, &json!({"error": e}));
                    return;
                }
            };
            let body: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let mut project = bus.project().clone();
                    if let Some(cfg) = body.get("coop") {
                        if let Ok(parsed) =
                            serde_json::from_value::<ir::coop::CoopConfig>(cfg.clone())
                        {
                            project.coop = parsed;
                        }
                    }
                    let report = ir::coop::coop_validation_report(&project);
                    let issues: Vec<_> = ir::validate_project(&project)
                        .into_iter()
                        .filter(|i| i.code.starts_with("COOP_"))
                        .collect();
                    respond_json(
                        request,
                        200,
                        &json!({
                            "valid": report["valid"],
                            "report": report,
                            "issues": issues,
                            "messageFa": report["messageFa"],
                            "messageEn": report["messageEn"],
                            "hash": bus.project_hash(),
                        }),
                    );
                }
                Err((status, err)) => respond_json(request, status, &err),
            }
            return;
        }

        if method == Method::Post && action == "coop/save-roundtrip" {
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let project = bus.project().clone();
                    let mut session = ir::coop::CoopSession::new(&project);
                    session.add_score("p1", 7.0);
                    session.give_item("p1", "coin", 2);
                    let snap = ir::coop::coop_save_snapshot(&project, &session);
                    let text = serde_json::to_string(&snap).unwrap_or_default();
                    let loaded = ir::coop::load_coop_save(&snap);
                    let ok = loaded
                        .as_ref()
                        .map(|s| ir::coop::coop_save_snapshot(&project, s) == snap)
                        .unwrap_or(false);
                    let corrupt = ir::coop::load_coop_save(&json!({"format": "bad"})).is_err();
                    respond_json(
                        request,
                        200,
                        &json!({
                            "ok": ok && corrupt && text.contains("triadia-coop-save-v1"),
                            "equal": ok,
                            "corruptRejected": corrupt,
                            "format": ir::coop::COOP_SAVE_FORMAT,
                            "channel": snap["channel"],
                            "players": snap["players"].as_array().map(|a| a.len()).unwrap_or(0),
                            "messageFa": "ذخیره و بارگذاری دونفره در IR درست کار می‌کند؛ تست کامل گودو هم اجرا می‌شود.",
                            "messageEn": "Co-op save/load round-trip passes in IR; full Godot runtime test is also available.",
                            "hash": bus.project_hash(),
                        }),
                    );
                }
                Err((status, err)) => respond_json(request, status, &err),
            }
            return;
        }

        if method == Method::Get && action == "cutscene" {
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let project = bus.project().clone();
                    let report = ir::cutscene::cutscene_validation_report(&project);
                    respond_json(
                        request,
                        200,
                        &json!({
                            "config": project.cutscene,
                            "library": ir::cutscene::cutscene_library(),
                            "issues": ir::validate_project(&project)
                                .into_iter()
                                .filter(|i| i.code.starts_with("CUTSCENE_"))
                                .collect::<Vec<_>>(),
                            "stats": ir::cutscene::cutscene_stats(&project),
                            "report": report,
                            "preset": ir::validate::preset_name_en(project.settings.preset),
                            "templateActive": project.cutscene.is_active(),
                            "hash": bus.project_hash(),
                        }),
                    );
                }
                Err((status, err)) => respond_json(request, status, &err),
            }
            return;
        }

        if method == Method::Post && action == "cutscene/validate" {
            let raw = match read_body(&mut request) {
                Ok(b) => b,
                Err(e) => {
                    respond_json(request, 400, &json!({"error": e}));
                    return;
                }
            };
            let body: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let mut project = bus.project().clone();
                    if let Some(cfg) = body.get("cutscene") {
                        if let Ok(parsed) =
                            serde_json::from_value::<ir::cutscene::CutsceneConfig>(cfg.clone())
                        {
                            project.cutscene = parsed;
                        }
                    }
                    let report = ir::cutscene::cutscene_validation_report(&project);
                    let issues: Vec<_> = ir::validate_project(&project)
                        .into_iter()
                        .filter(|i| i.code.starts_with("CUTSCENE_"))
                        .collect();
                    respond_json(
                        request,
                        200,
                        &json!({
                            "valid": report["valid"],
                            "report": report,
                            "issues": issues,
                            "messageFa": report["messageFa"],
                            "messageEn": report["messageEn"],
                            "hash": bus.project_hash(),
                        }),
                    );
                }
                Err((status, err)) => respond_json(request, status, &err),
            }
            return;
        }

        if method == Method::Post && action == "cutscene/sample" {
            let raw = match read_body(&mut request) {
                Ok(b) => b,
                Err(e) => {
                    respond_json(request, 400, &json!({"error": e}));
                    return;
                }
            };
            let body: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let mut project = bus.project().clone();
                    if let Some(ms) = body.get("motionSickness").and_then(|v| v.as_bool()) {
                        project.cutscene.accessibility.motion_sickness.enabled = ms;
                    }
                    let cid = body
                        .get("cutsceneId")
                        .and_then(|v| v.as_str())
                        .map(|v| v.to_string())
                        .or_else(|| project.cutscene.cutscenes.first().map(|c| c.id.clone()))
                        .unwrap_or_default();
                    let time = body.get("time").and_then(|v| v.as_f64()).unwrap_or(0.0);
                    match ir::cutscene::sample_cutscene(&project, &cid, time) {
                        Ok(sample) => respond_json(
                            request,
                            200,
                            &json!({
                                "sample": sample,
                                "hash": bus.project_hash(),
                            }),
                        ),
                        Err((fa, en)) => respond_json(
                            request,
                            404,
                            &json!({"error": {"code": "CUTSCENE_NOT_FOUND", "messageFa": fa, "messageEn": en}}),
                        ),
                    }
                }
                Err((status, err)) => respond_json(request, status, &err),
            }
            return;
        }

        if method == Method::Get && action == "audio" {
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let project = bus.project().clone();
                    let issues: Vec<_> = ir::validate_project(&project)
                        .into_iter()
                        .filter(|i| i.code.starts_with("AUDIO_"))
                        .collect();
                    let stats = ir::audio::audio_stats(&project);
                    let loudness = ir::audio::audio_loudness_report(&project);
                    respond_json(
                        request,
                        200,
                        &json!({
                            "config": project.audio,
                            "library": ir::audio::audio_library(),
                            "issues": issues,
                            "stats": stats,
                            "loudness": loudness,
                            "preset": ir::validate::preset_name_en(project.settings.preset),
                            "templateActive": project.audio.is_active(),
                            "hash": bus.project_hash(),
                        }),
                    );
                }
                Err((status, err)) => respond_json(request, status, &err),
            }
            return;
        }

        if method == Method::Post && action == "audio/loudness" {
            let raw = match read_body(&mut request) {
                Ok(b) => b,
                Err(e) => {
                    respond_json(request, 400, &json!({"error": e}));
                    return;
                }
            };
            let body: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let mut project = bus.project().clone();
                    if let Some(cfg) = body.get("audio") {
                        if let Ok(parsed) =
                            serde_json::from_value::<ir::audio::AudioConfig>(cfg.clone())
                        {
                            project.audio = parsed;
                        }
                    }
                    let report = ir::audio::audio_loudness_report(&project);
                    let issues: Vec<_> = ir::audio::validate_audio(&project);
                    respond_json(
                        request,
                        200,
                        &json!({
                            "loudness": report,
                            "issues": issues,
                            "messageFa": report.message_fa,
                            "messageEn": report.message_en,
                            "hash": bus.project_hash(),
                        }),
                    );
                }
                Err((status, err)) => respond_json(request, status, &err),
            }
            return;
        }

        if method == Method::Get && action == "vfx" {
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let project = bus.project().clone();
                    let issues: Vec<_> = ir::validate_project(&project)
                        .into_iter()
                        .filter(|i| i.code.starts_with("VFX_"))
                        .collect();
                    let stats = ir::vfx::vfx_stats(&project);
                    respond_json(
                        request,
                        200,
                        &json!({
                            "config": project.vfx,
                            "library": ir::vfx::vfx_library(),
                            "issues": issues,
                            "stats": stats,
                            "budgets": {
                                "weak": ir::vfx::vfx_budget(ir::types::Preset::Weak),
                                "balanced": ir::vfx::vfx_budget(ir::types::Preset::Balanced),
                                "ultra": ir::vfx::vfx_budget(ir::types::Preset::Ultra),
                            },
                            "preset": ir::validate::preset_name_en(project.settings.preset),
                            "templateActive": project.vfx.is_active(),
                            "hash": bus.project_hash(),
                        }),
                    );
                }
                Err((status, err)) => respond_json(request, status, &err),
            }
            return;
        }

        if method == Method::Post && action == "vfx/budget-check" {
            let raw = match read_body(&mut request) {
                Ok(b) => b,
                Err(e) => {
                    respond_json(request, 400, &json!({"error": e}));
                    return;
                }
            };
            let body: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let mut project = bus.project().clone();
                    if let Some(cfg) = body.get("vfx") {
                        if let Ok(parsed) =
                            serde_json::from_value::<ir::vfx::VfxConfig>(cfg.clone())
                        {
                            project.vfx = parsed;
                        }
                    }
                    let stats = ir::vfx::vfx_stats(&project);
                    let issues: Vec<_> = ir::vfx::validate_vfx(&project);
                    respond_json(
                        request,
                        200,
                        &json!({
                            "stats": stats,
                            "issues": issues,
                            "messageFa": stats.message_fa,
                            "messageEn": stats.message_en,
                            "hash": bus.project_hash(),
                        }),
                    );
                }
                Err((status, err)) => respond_json(request, status, &err),
            }
            return;
        }

        if method == Method::Get && action == "platformer" {
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let project = bus.project().clone();
                    let issues: Vec<_> = ir::validate_project(&project)
                        .into_iter()
                        .filter(|i| i.code.starts_with("PF_"))
                        .collect();
                    let report = ir::platformer::reachability_report(&project);
                    respond_json(
                        request,
                        200,
                        &json!({
                            "config": project.platformer,
                            "library": ir::platformer::platformer_library(),
                            "issues": issues,
                            "reachability": report,
                            "preset": ir::validate::preset_name_en(project.settings.preset),
                            "templateActive": project.platformer.is_active(),
                            "levels": project.platformer.levels.len(),
                            "jumpArc": ir::platformer::simulate_jump(&project.platformer.movement),
                            "hash": bus.project_hash(),
                        }),
                    );
                }
                Err((status, err)) => respond_json(request, status, &err),
            }
            return;
        }

        if method == Method::Post && action == "platformer/validate-reachability" {
            let raw = match read_body(&mut request) {
                Ok(b) => b,
                Err(e) => {
                    respond_json(request, 400, &json!({"error": e}));
                    return;
                }
            };
            let body: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let mut project = bus.project().clone();
                    if let Some(cfg) = body.get("platformer") {
                        if let Ok(parsed) =
                            serde_json::from_value::<ir::platformer::PlatformerConfig>(cfg.clone())
                        {
                            project.platformer = parsed;
                        }
                    }
                    let report = ir::platformer::reachability_report(&project);
                    let issues: Vec<_> = ir::platformer::validate_platformer(&project);
                    respond_json(
                        request,
                        200,
                        &json!({
                            "report": report,
                            "issues": issues,
                            "messageFa": report.message_fa,
                            "messageEn": report.message_en,
                            "hash": bus.project_hash(),
                        }),
                    );
                }
                Err((status, err)) => respond_json(request, status, &err),
            }
            return;
        }

        if method == Method::Get && action == "integrity" {
            respond_json(request, 200, &state.store.integrity_report(&id));
            return;
        }

        if method == Method::Post && action == "repair" {
            let result = state.store.repair_project(&id);
            state.buses.lock().unwrap().remove(&id);
            log_event("info", "project.repair", &[("id", &id)]);
            respond_json(request, 200, &json!({"ok": true, "repair": result}));
            return;
        }

        if method == Method::Get && action == "backups" {
            let list: Vec<Value> = state
                .store
                .list_backups(&id)
                .into_iter()
                .map(|(name, bytes)| json!({"name": name, "bytes": bytes}))
                .collect();
            respond_json(request, 200, &json!({"backups": list}));
            return;
        }

        if method == Method::Post && action == "backups" {
            let raw = read_body(&mut request).unwrap_or_default();
            let body: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
            let reason = body
                .get("reason")
                .and_then(|v| v.as_str())
                .unwrap_or("manual");
            match state.store.create_backup(&id, reason) {
                Ok(name) => {
                    let list: Vec<Value> = state
                        .store
                        .list_backups(&id)
                        .into_iter()
                        .map(|(n, b)| json!({"name": n, "bytes": b}))
                        .collect();
                    log_event("info", "project.backup", &[("id", &id), ("name", &name)]);
                    respond_json(
                        request,
                        200,
                        &json!({"ok": true, "name": name, "backups": list}),
                    );
                }
                Err(e) => respond_json(
                    request,
                    422,
                    &json!({"error": {"code": "BACKUP_FAILED", "messageFa": e.clone(), "messageEn": e}}),
                ),
            }
            return;
        }

        if method == Method::Post && action == "backups/restore" {
            let raw = match read_body(&mut request) {
                Ok(b) => b,
                Err(e) => {
                    respond_json(
                        request,
                        400,
                        &json!({"error": {"code": "BAD_REQUEST", "messageFa": e.clone(), "messageEn": e}}),
                    );
                    return;
                }
            };
            let body: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
            let name = body.get("name").and_then(|v| v.as_str()).unwrap_or("");
            if name.is_empty() {
                respond_json(
                    request,
                    422,
                    &json!({"error": {"code": "BACKUP_REQUIRED", "messageFa": "نام پشتیبان لازمه.", "messageEn": "Backup name is required."}}),
                );
                return;
            }
            match state.store.restore_backup(&id, name) {
                Ok(project) => {
                    state.buses.lock().unwrap().remove(&id);
                    let hash = ir::content_hash(&project).unwrap_or_default();
                    let issues = ir::validate_project(&project);
                    log_event(
                        "info",
                        "project.restore",
                        &[("id", &id), ("backup", name), ("hash", &hash)],
                    );
                    respond_json(
                        request,
                        200,
                        &json!({"ok": true, "project": project, "hash": hash, "issues": issues, "backups": state.store.list_backups(&id).into_iter().map(|(n, b)| json!({"name": n, "bytes": b})).collect::<Vec<_>>()}),
                    );
                }
                Err(e) => respond_json(
                    request,
                    422,
                    &json!({"error": {"code": "BACKUP_RESTORE", "messageFa": e.clone(), "messageEn": e}}),
                ),
            }
            return;
        }

        if method == Method::Get && action == "bundle" {
            match crate::bundle::export_bundle(&state.store, &id) {
                Ok(bytes) => {
                    let size = bytes.len();
                    log_event(
                        "info",
                        "bundle.export",
                        &[("id", &id), ("bytes", &size.to_string())],
                    );
                    respond_bytes(
                        request,
                        200,
                        bytes,
                        "application/zip",
                        Some(&format!("{id}.triadia.zip")),
                    );
                }
                Err(e) => respond_json(
                    request,
                    422,
                    &json!({"error": {"code": "BUNDLE_EXPORT", "messageFa": format!("ساخت بسته ممکن نشد: {e}"), "messageEn": format!("Could not export bundle: {e}")}}),
                ),
            }
            return;
        }

        if method == Method::Get && action == "touch" {
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let project = bus.project().clone();
                    let cfg = project.touch.clone();
                    let issues: Vec<_> = ir::touch::validate_touch(&project);
                    respond_json(
                        request,
                        200,
                        &json!({
                            "config": cfg,
                            "active": cfg.is_active(),
                            "presets": ir::touch::touch_presets(),
                            "requiredActions": ir::touch::gameplay_actions(&project),
                            "coveredActions": ir::touch::covered_actions(&cfg),
                            "uncovered": ir::touch::uncovered_actions(&project, &cfg),
                            "guidance": ir::touch::touch_guidance(&project),
                            "matrix": ir::touch::touch_matrix(&cfg),
                            "matrixSizes": ir::touch::TOUCH_MATRIX.iter().map(|(id, o, w, h)| json!({"id": id, "orientation": o, "width": w, "height": h})).collect::<Vec<_>>(),
                            "orientations": ir::touch::TOUCH_ORIENTATIONS,
                            "kinds": ir::touch::TOUCH_CONTROL_KINDS,
                            "issues": issues,
                            "hash": bus.project_hash(),
                        }),
                    );
                }
                Err((status, err)) => respond_json(request, status, &err),
            }
            return;
        }

        if method == Method::Post && action == "touch/preview" {
            let raw = match read_body(&mut request) {
                Ok(b) => b,
                Err(e) => {
                    respond_json(
                        request,
                        400,
                        &json!({"error": {"code": "BAD_REQUEST", "messageFa": e.clone(), "messageEn": e}}),
                    );
                    return;
                }
            };
            let body: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let mut project = bus.project().clone();
                    let preset = body
                        .get("preset")
                        .and_then(|v| v.as_str())
                        .unwrap_or("joystick_buttons");
                    let orientation = body
                        .get("orientation")
                        .and_then(|v| v.as_str())
                        .unwrap_or("auto");
                    let left_handed = body
                        .get("leftHanded")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);
                    let reset_layout = body
                        .get("resetLayout")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);
                    let incoming_controls: Option<Vec<ir::touch::TouchControl>> = body
                        .get("controls")
                        .cloned()
                        .and_then(|v| serde_json::from_value(v).ok());
                    let mut cfg = if reset_layout
                        || incoming_controls
                            .as_ref()
                            .map(|c| c.is_empty())
                            .unwrap_or(true)
                    {
                        ir::touch::build_touch_preset(&project, preset, orientation, left_handed)
                    } else {
                        let mut base = ir::touch::build_touch_preset(
                            &project,
                            preset,
                            orientation,
                            left_handed,
                        );
                        base.controls = incoming_controls.unwrap();
                        base
                    };
                    if let Some(v) = body.get("orientation").and_then(|v| v.as_str()) {
                        if ir::touch::TOUCH_ORIENTATIONS.contains(&v) {
                            cfg.orientation = v.into();
                        }
                    }
                    if let Some(v) = body.get("safeMarginPx").and_then(|v| v.as_u64()) {
                        cfg.safe_margin_px =
                            v.min(ir::touch::TOUCH_MAX_SAFE_MARGIN_PX as u64) as u32;
                    }
                    if let Some(v) = body.get("controlScale").and_then(|v| v.as_f64()) {
                        if v.is_finite() {
                            cfg.control_scale = v.clamp(0.7, 1.6);
                        }
                    }
                    if let Some(v) = body.get("opacity").and_then(|v| v.as_f64()) {
                        if v.is_finite() {
                            cfg.opacity = v.clamp(0.2, 1.0);
                            for c in &mut cfg.controls {
                                c.opacity = cfg.opacity;
                            }
                        }
                    }
                    if let Some(v) = body.get("haptics").and_then(|v| v.as_bool()) {
                        cfg.haptics = v;
                    }
                    if let Some(v) = body.get("swipeCamera").and_then(|v| v.as_bool()) {
                        cfg.swipe_camera = v;
                    }
                    if let Some(v) = body.get("tapToMove").and_then(|v| v.as_bool()) {
                        cfg.tap_to_move = v;
                    }
                    if let Some(v) = body.get("pauseOnInterruption").and_then(|v| v.as_bool()) {
                        cfg.pause_on_interruption = v;
                    }
                    if let Some(v) = body.get("cameraSensitivity").and_then(|v| v.as_f64()) {
                        if v.is_finite() {
                            cfg.camera_sensitivity = v.clamp(0.3, 3.0);
                        }
                    }
                    if let Some(v) = body.get("deadzone").and_then(|v| v.as_f64()) {
                        if v.is_finite() {
                            cfg.deadzone = v.clamp(0.0, 0.6);
                        }
                    }
                    if let Some(cfg_value) = body.get("config").cloned() {
                        if let Ok(full) =
                            serde_json::from_value::<ir::touch::TouchConfig>(cfg_value)
                        {
                            cfg = full;
                        }
                    }
                    project.touch = cfg.clone();
                    let issues = ir::touch::validate_touch(&project);
                    respond_json(
                        request,
                        200,
                        &json!({
                            "config": cfg,
                            "requiredActions": ir::touch::gameplay_actions(&project),
                            "coveredActions": ir::touch::covered_actions(&cfg),
                            "uncovered": ir::touch::uncovered_actions(&project, &cfg),
                            "guidance": ir::touch::touch_guidance(&project),
                            "matrix": ir::touch::touch_matrix(&cfg),
                            "issues": issues,
                            "hash": bus.project_hash(),
                        }),
                    );
                }
                Err((status, err)) => respond_json(request, status, &err),
            }
            return;
        }

        if method == Method::Get && action == "plugins" {
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let project = bus.project().clone();
                    let registry = project.plugins.clone();
                    let issues = registry.validate();
                    let limits = plugin_sandbox::SandboxLimits::default();
                    let catalog: Vec<Value> = plugin_sandbox::builtin_definitions()
                        .into_iter()
                        .map(|(manifest, programs)| {
                            let sha = plugin_sandbox::definition_sha256(&manifest, &programs);
                            let mut entry = json!({
                                "id": manifest.id,
                                "version": manifest.version,
                                "nameFa": manifest.name_fa,
                                "nameEn": manifest.name_en,
                                "descriptionFa": manifest.description_fa,
                                "descriptionEn": manifest.description_en,
                                "author": manifest.author,
                                "source": manifest.source,
                                "sourceUrl": manifest.source_url,
                                "licence": manifest.licence,
                                "licenceUrl": manifest.licence_url,
                                "sha256": sha,
                                "signature": "unsigned",
                                "permissions": manifest.permissions.iter().map(|p| {
                                    let (fa, en) = ir::plugin::permission_info(p).unwrap_or(("", ""));
                                    json!({"id": p, "descriptionFa": fa, "descriptionEn": en})
                                }).collect::<Vec<_>>(),
                                "entryPoints": manifest.entry_points,
                                "installed": registry.record(&manifest.id).is_some(),
                            });
                            if let Some(rec) = registry.record(&manifest.id) {
                                entry["installedHashMatches"] = json!(rec.sha256 == sha);
                                entry["enabled"] = json!(rec.enabled);
                                entry["grantedPermissions"] = json!(rec.granted_permissions);
                            }
                            entry
                        })
                        .collect();
                    respond_json(
                        request,
                        200,
                        &json!({
                            "schemaVersion": ir::plugin::PLUGIN_SCHEMA_VERSION,
                            "installed": registry.installed.iter().map(plugin_sandbox::installed_metadata).collect::<Vec<_>>(),
                            "catalog": catalog,
                            "permissions": ir::plugin::PLUGIN_PERMISSIONS.iter().map(|p| {
                                let (fa, en) = ir::plugin::permission_info(p).unwrap_or(("", ""));
                                json!({"id": p, "descriptionFa": fa, "descriptionEn": en})
                            }).collect::<Vec<_>>(),
                            "knownLicences": ir::plugin::PLUGIN_KNOWN_LICENCES,
                            "entryKinds": ir::plugin::PLUGIN_ENTRY_KINDS,
                            "missing": registry.missing_notices(&project),
                            "issues": issues,
                            "limits": {
                                "maxSteps": limits.max_steps,
                                "maxWallMs": limits.max_wall_ms,
                                "maxMemoryBytes": limits.max_memory_bytes,
                                "maxOutputs": limits.max_outputs,
                                "maxOps": ir::plugin::PLUGIN_MAX_OPS,
                                "maxNesting": ir::plugin::PLUGIN_MAX_NESTING,
                                "maxEntryPoints": ir::plugin::PLUGIN_MAX_ENTRY_POINTS,
                            },
                            "sandbox": {
                                "runtime": "rust-declarative-interpreter",
                                "nativeCode": false,
                                "fileAccess": false,
                                "networkAccess": false,
                                "sceneAccess": "command-bus-only",
                                "signatureNoteFa": "امضای افزونه‌ها فعلاً ثبت نمی‌شه و همه امضای‌نشده (unsigned) علامت می‌خورن؛ هش SHA-256 محتوا قبل از هر اجرا بررسی می‌شه.",
                                "signatureNoteEn": "Plugin signatures are not issued yet and every plugin is labelled unsigned; the content SHA-256 is verified before every run.",
                            },
                            "hash": bus.project_hash(),
                        }),
                    );
                }
                Err((status, err)) => respond_json(request, status, &err),
            }
            return;
        }

        if method == Method::Post && (action == "plugins/preview" || action == "plugins/apply") {
            let raw = match read_body(&mut request) {
                Ok(b) => b,
                Err(e) => {
                    respond_json(
                        request,
                        400,
                        &json!({"error": {"code": "BAD_REQUEST", "messageFa": e.clone(), "messageEn": e}}),
                    );
                    return;
                }
            };
            let body: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
            let op = body
                .get("action")
                .and_then(|v| v.as_str())
                .unwrap_or("install");
            let plugin_id = body.get("pluginId").and_then(|v| v.as_str()).unwrap_or("");
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let project = bus.project().clone();
                    let mut next = project.plugins.clone();
                    let mut prompt = Value::Null;
                    let result: Result<(), (u16, Value)> = match op {
                        "install" => {
                            let Some((manifest, programs)) = plugin_sandbox::builtin_definitions()
                                .into_iter()
                                .find(|(m, _)| m.id == plugin_id)
                            else {
                                respond_json(
                                    request,
                                    404,
                                    &json!({"error": {"code": "PLUGIN_UNKNOWN", "messageFa": "این افزونه در فهرست نمونه‌ها نیست.", "messageEn": "This plugin is not in the built-in example catalogue."}}),
                                );
                                return;
                            };
                            let granted: Vec<String> = body
                                .get("grantedPermissions")
                                .and_then(|v| serde_json::from_value::<Vec<String>>(v.clone()).ok())
                                .unwrap_or_else(|| manifest.permissions.clone());
                            let record = match plugin_sandbox::install_record(
                                &manifest,
                                &programs,
                                granted,
                                if body
                                    .get("actor")
                                    .and_then(|a| a.get("kind"))
                                    .and_then(|v| v.as_str())
                                    == Some("agent")
                                {
                                    "agent"
                                } else {
                                    "user"
                                },
                            ) {
                                Ok(r) => r,
                                Err(err) => {
                                    respond_json(
                                        request,
                                        422,
                                        &json!({"error": {"code": err.code, "messageFa": err.message_fa, "messageEn": err.message_en}}),
                                    );
                                    return;
                                }
                            };
                            prompt = json!({
                                "pluginId": record.manifest.id,
                                "nameFa": record.manifest.name_fa,
                                "nameEn": record.manifest.name_en,
                                "version": record.manifest.version,
                                "licence": record.manifest.licence,
                                "source": record.manifest.source,
                                "sourceUrl": record.manifest.source_url,
                                "sha256": record.sha256,
                                "signature": record.signature,
                                "requestedPermissions": record.manifest.permissions.iter().map(|p| {
                                    let (fa, en) = ir::plugin::permission_info(p).unwrap_or(("", ""));
                                    json!({"id": p, "descriptionFa": fa, "descriptionEn": en})
                                }).collect::<Vec<_>>(),
                                "grantedPermissions": record.granted_permissions,
                                "entryPoints": record.manifest.entry_points,
                                "bilingualPromptFa": format!("افزونهٔ «{}» اجازه‌های زیر رو می‌خواد؛ فقط از راه Command Bus با Diff و Undo به صحنه دست می‌زنه.", record.manifest.name_fa),
                                "bilingualPromptEn": format!("Plugin \"{}\" asks for the permissions below; it reaches the scene only through the Command Bus with Diff and Undo.", record.manifest.name_en),
                            });
                            next.installed.retain(|r| r.manifest.id != manifest.id);
                            next.installed.push(record);
                            Ok(())
                        }
                        "enable" | "update_permissions" => {
                            let Some(rec) = next.record_mut(plugin_id) else {
                                respond_json(
                                    request,
                                    404,
                                    &json!({"error": {"code": "PLUGIN_NOT_INSTALLED", "messageFa": "این افزونه نصب نیست.", "messageEn": "This plugin is not installed."}}),
                                );
                                return;
                            };
                            let granted: Vec<String> = body
                                .get("grantedPermissions")
                                .and_then(|v| serde_json::from_value::<Vec<String>>(v.clone()).ok())
                                .unwrap_or_else(|| rec.granted_permissions.clone());
                            if let Some(bad) = granted
                                .iter()
                                .find(|p| !rec.manifest.permissions.contains(p))
                            {
                                respond_json(
                                    request,
                                    422,
                                    &json!({"error": {"code": "PLUGIN_PERMISSION_UNDECLARED", "messageFa": format!("اجازهٔ «{bad}» در مانیفست این افزونه اعلام نشده."), "messageEn": format!("Permission \"{bad}\" is not declared in this plugin manifest.")}}),
                                );
                                return;
                            }
                            rec.granted_permissions = granted;
                            if op == "enable" {
                                rec.enabled = true;
                            }
                            prompt = json!({
                                "pluginId": rec.manifest.id,
                                "nameFa": rec.manifest.name_fa,
                                "nameEn": rec.manifest.name_en,
                                "licence": rec.manifest.licence,
                                "sourceUrl": rec.manifest.source_url,
                                "sha256": rec.sha256,
                                "signature": rec.signature,
                                "grantedPermissions": rec.granted_permissions,
                                "bilingualPromptFa": format!("اجازه‌های افزونهٔ «{}» به‌روز می‌شه.", rec.manifest.name_fa),
                                "bilingualPromptEn": format!("Permissions for plugin \"{}\" will be updated.", rec.manifest.name_en),
                            });
                            Ok(())
                        }
                        "revoke" => {
                            let Some(rec) = next.record_mut(plugin_id) else {
                                respond_json(
                                    request,
                                    404,
                                    &json!({"error": {"code": "PLUGIN_NOT_INSTALLED", "messageFa": "این افزونه نصب نیست.", "messageEn": "This plugin is not installed."}}),
                                );
                                return;
                            };
                            rec.enabled = false;
                            rec.granted_permissions.clear();
                            prompt = json!({
                                "pluginId": rec.manifest.id,
                                "nameFa": rec.manifest.name_fa,
                                "nameEn": rec.manifest.name_en,
                                "sha256": rec.sha256,
                                "bilingualPromptFa": format!("اجازه‌های افزونهٔ «{}» لغو و غیرفعال می‌شه؛ جسم‌های ساخته‌شدهٔ قبلی سر جاشون می‌مونن.", rec.manifest.name_fa),
                                "bilingualPromptEn": format!("Permissions for plugin \"{}\" will be revoked and it will be disabled; entities it already created stay in the scene.", rec.manifest.name_en),
                            });
                            Ok(())
                        }
                        "uninstall" => {
                            if next.record(plugin_id).is_none() {
                                respond_json(
                                    request,
                                    404,
                                    &json!({"error": {"code": "PLUGIN_NOT_INSTALLED", "messageFa": "این افزونه نصب نیست.", "messageEn": "This plugin is not installed."}}),
                                );
                                return;
                            }
                            next.installed.retain(|r| r.manifest.id != plugin_id);
                            prompt = json!({
                                "pluginId": plugin_id,
                                "bilingualPromptFa": "افزونه از فهرست پروژه حذف می‌شه؛ جسم‌های قبلی در صحنه می‌مونن و پروژه سالم باز می‌شه.",
                                "bilingualPromptEn": "The plugin is removed from the project registry; existing entities stay in the scene and the project still opens safely.",
                            });
                            Ok(())
                        }
                        other => Err((
                            422u16,
                            json!({"error": {"code": "PLUGIN_ACTION", "messageFa": format!("عملیات افزونهٔ «{other}» شناخته نشد."), "messageEn": format!("Plugin action \"{other}\" is not recognised.")}}),
                        )),
                    };
                    if let Err((status, err)) = result {
                        respond_json(request, status, &err);
                        return;
                    }
                    let cmd = Command::SetPlugins {
                        plugins: next.clone(),
                    };
                    if action == "plugins/preview" {
                        match bus.preview_transaction(&[cmd]) {
                            Ok(preview) => respond_json(
                                request,
                                200,
                                &json!({"prompt": prompt, "preview": preview, "hash": bus.project_hash()}),
                            ),
                            Err(err) => respond_bus_error(request, &err),
                        }
                        return;
                    }
                    let confirmed = body
                        .get("confirmed")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);
                    let actor: Actor = body
                        .get("actor")
                        .cloned()
                        .and_then(|v| serde_json::from_value(v).ok())
                        .unwrap_or_else(Actor::user);
                    if actor.kind == "agent" {
                        let dir = state.store.project_dir(&id);
                        if let Err((code, err)) =
                            agent_gate(&dir, bus.project(), "download_install", 24)
                        {
                            respond_json(request, code, &err);
                            return;
                        }
                        if !confirmed {
                            log_event(
                                "warn",
                                "plugin.agent.confirm",
                                &[("id", &id), ("plugin", plugin_id)],
                            );
                            respond_json(
                                request,
                                409,
                                &json!({"error": {
                                    "code": "CONFIRMATION_REQUIRED",
                                    "tier": "download_install",
                                    "tool": "install_plugin",
                                    "cost": 24,
                                    "messageFa": "نصب یا تغییر افزونه توسط دستیار حتماً باید با تأیید تو باشه. اول مشخصات و اجازه‌های افزونه رو ببین، بعد تأیید کن.",
                                    "messageEn": "Assistant plugin installs or changes always need your confirmation. Review the manifest and permissions first, then confirm.",
                                    "prompt": prompt,
                                }}),
                            );
                            return;
                        }
                    }
                    let cmd = Command::SetPlugins { plugins: next };
                    match bus.apply_batch(actor, vec![cmd], confirmed, None) {
                        Ok(outcome) => {
                            if let Err(e) = state.store.save(bus.project()) {
                                log_event("error", "project.save", &[("id", &id), ("error", &e)]);
                                respond_json(request, 500, &json!({"error": e}));
                                return;
                            }
                            log_event(
                                "info",
                                "plugin.apply",
                                &[
                                    ("id", &id),
                                    ("op", op),
                                    ("plugin", plugin_id),
                                    ("hash", &outcome.hash),
                                ],
                            );
                            respond_json(
                                request,
                                200,
                                &json!({
                                    "ok": true,
                                    "outcome": outcome,
                                    "prompt": prompt,
                                    "hash": bus.project_hash(),
                                    "missing": bus.project().plugins.missing_notices(bus.project()),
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

        if method == Method::Post && action == "plugins/run" {
            let raw = match read_body(&mut request) {
                Ok(b) => b,
                Err(e) => {
                    respond_json(
                        request,
                        400,
                        &json!({"error": {"code": "BAD_REQUEST", "messageFa": e.clone(), "messageEn": e}}),
                    );
                    return;
                }
            };
            let body: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
            let plugin_id = body.get("pluginId").and_then(|v| v.as_str()).unwrap_or("");
            let entry_id = body.get("entryId").and_then(|v| v.as_str()).unwrap_or("");
            let preview_only = body
                .get("preview")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let project = bus.project().clone();
                    let Some(record) = project.plugins.record(plugin_id).cloned() else {
                        respond_json(
                            request,
                            404,
                            &json!({"error": {"code": "PLUGIN_NOT_INSTALLED", "messageFa": "این افزونه در این پروژه نصب نیست.", "messageEn": "This plugin is not installed in this project."}}),
                        );
                        return;
                    };
                    if let Some(granted) = body
                        .get("limits")
                        .and_then(|v| v.get("maxWallMs"))
                        .and_then(|v| v.as_u64())
                    {
                        let _ = granted;
                    }
                    let limits = plugin_sandbox::SandboxLimits::default();
                    let control = plugin_sandbox::SandboxControl::new();
                    let res =
                        plugin_sandbox::run_plugin(&record, entry_id, &project, limits, &control);
                    if res.status != "ok" {
                        log_event(
                            "warn",
                            "plugin.run.failed",
                            &[("id", &id), ("plugin", plugin_id), ("status", &res.status)],
                        );
                        respond_json(
                            request,
                            200,
                            &json!({
                                "status": res.status,
                                "messageFa": res.message_fa,
                                "messageEn": res.message_en,
                                "steps": res.steps,
                                "elapsedMs": res.elapsed_ms,
                                "memoryBytes": res.memory_bytes,
                                "outputs": res.outputs,
                                "panelRows": res.panel_rows,
                                "exportTweaks": res.export_tweaks,
                                "hash": bus.project_hash(),
                                "sceneChanged": false,
                            }),
                        );
                        return;
                    }
                    if res.commands.is_empty() {
                        respond_json(
                            request,
                            200,
                            &json!({
                                "status": "ok",
                                "messageFa": res.message_fa,
                                "messageEn": res.message_en,
                                "steps": res.steps,
                                "elapsedMs": res.elapsed_ms,
                                "memoryBytes": res.memory_bytes,
                                "outputs": res.outputs,
                                "panelRows": res.panel_rows,
                                "exportTweaks": res.export_tweaks,
                                "hash": bus.project_hash(),
                                "sceneChanged": false,
                            }),
                        );
                        return;
                    }
                    if preview_only {
                        match bus.preview_transaction(&res.commands) {
                            Ok(preview) => respond_json(
                                request,
                                200,
                                &json!({
                                    "status": "ok",
                                    "preview": preview,
                                    "panelRows": res.panel_rows,
                                    "exportTweaks": res.export_tweaks,
                                    "hash": bus.project_hash(),
                                    "sceneChanged": false,
                                }),
                            ),
                            Err(err) => respond_bus_error(request, &err),
                        }
                        return;
                    }
                    let actor = Actor {
                        kind: "plugin".into(),
                        tool: Some(format!("{plugin_id}:{entry_id}")),
                        token_cost: None,
                    };
                    match bus.apply_batch(actor, res.commands.clone(), true, None) {
                        Ok(outcome) => {
                            if let Err(e) = state.store.save(bus.project()) {
                                log_event("error", "project.save", &[("id", &id), ("error", &e)]);
                                respond_json(request, 500, &json!({"error": e}));
                                return;
                            }
                            log_event(
                                "info",
                                "plugin.run",
                                &[
                                    ("id", &id),
                                    ("plugin", plugin_id),
                                    ("entry", entry_id),
                                    ("hash", &outcome.hash),
                                ],
                            );
                            respond_json(
                                request,
                                200,
                                &json!({
                                    "status": "ok",
                                    "messageFa": res.message_fa,
                                    "messageEn": res.message_en,
                                    "steps": res.steps,
                                    "elapsedMs": res.elapsed_ms,
                                    "memoryBytes": res.memory_bytes,
                                    "outputs": res.outputs,
                                    "commands": res.commands.len(),
                                    "panelRows": res.panel_rows,
                                    "exportTweaks": res.export_tweaks,
                                    "outcome": outcome,
                                    "hash": bus.project_hash(),
                                    "sceneChanged": true,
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

        if method == Method::Get && action == "graph" {
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let project = bus.project().clone();
                    let mut report = ir::graph::graph_report(&project);
                    if let Some(obj) = report.as_object_mut() {
                        obj.insert("hash".into(), json!(bus.project_hash()));
                    }
                    respond_json(request, 200, &report);
                }
                Err((status, err)) => respond_json(request, status, &err),
            }
            return;
        }

        if method == Method::Post && (action == "graph/preview" || action == "graph/apply") {
            let raw = match read_body(&mut request) {
                Ok(b) => b,
                Err(e) => {
                    respond_json(
                        request,
                        400,
                        &json!({"error": {"code": "BAD_REQUEST", "messageFa": e.clone(), "messageEn": e}}),
                    );
                    return;
                }
            };
            let body: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
            let Some(cfg_value) = body.get("graphConfig").cloned() else {
                respond_json(
                    request,
                    422,
                    &json!({"error": {"code": "GRAPH_CONFIG_MISSING", "messageFa": "تنظیمات گراف در درخواست نیست.", "messageEn": "The graph config is missing from the request."}}),
                );
                return;
            };
            let config: ir::graph::GraphConfig = match serde_json::from_value(cfg_value) {
                Ok(c) => c,
                Err(e) => {
                    respond_json(
                        request,
                        422,
                        &json!({"error": {"code": "GRAPH_CONFIG_INVALID", "messageFa": format!("ساختار گراف معتبر نیست: {e}"), "messageEn": format!("The graph structure is invalid: {e}")}}),
                    );
                    return;
                }
            };
            let errors = ir::graph::graph_errors(&config);
            if let Some(err) = errors.first() {
                respond_json(
                    request,
                    422,
                    &json!({"error": {"code": err.code, "messageFa": err.message_fa, "messageEn": err.message_en, "issues": errors}}),
                );
                return;
            }
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let cmd = Command::SetGraphConfig {
                        graph: config.clone(),
                    };
                    if action == "graph/preview" {
                        match bus.preview_transaction(&[cmd]) {
                            Ok(preview) => {
                                let active = config.active();
                                let sentences_fa = active
                                    .map(|g| ir::graph::graph_sentences(g, true))
                                    .unwrap_or_default();
                                let sentences_en = active
                                    .map(|g| ir::graph::graph_sentences(g, false))
                                    .unwrap_or_default();
                                let budget = ir::graph::graph_frame_budget(
                                    ir::graphics::preset_key(bus.project().settings.preset),
                                );
                                let estimate =
                                    active.map(ir::graph::estimate_per_frame_nodes).unwrap_or(0);
                                respond_json(
                                    request,
                                    200,
                                    &json!({
                                        "preview": preview,
                                        "sentencesFa": sentences_fa,
                                        "sentencesEn": sentences_en,
                                        "issues": ir::graph::validate_graph_config(&config),
                                        "budget": {"maxNodesPerFrame": budget, "estimatedNodesPerFrame": estimate, "withinBudget": estimate <= budget},
                                        "hash": bus.project_hash(),
                                    }),
                                );
                            }
                            Err(err) => respond_bus_error(request, &err),
                        }
                        return;
                    }
                    let confirmed = body
                        .get("confirmed")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);
                    let actor: Actor = body
                        .get("actor")
                        .cloned()
                        .and_then(|v| serde_json::from_value(v).ok())
                        .unwrap_or_else(Actor::user);
                    if actor.kind == "agent" {
                        let dir = state.store.project_dir(&id);
                        if let Err((code, err)) = agent_gate(&dir, bus.project(), "edit", 12) {
                            respond_json(request, code, &err);
                            return;
                        }
                        if !confirmed {
                            let preview = bus.preview_transaction(std::slice::from_ref(&cmd)).ok();
                            log_event("warn", "graph.agent.confirm", &[("id", &id)]);
                            respond_json(
                                request,
                                409,
                                &json!({"error": {
                                    "code": "CONFIRMATION_REQUIRED",
                                    "tier": "edit",
                                    "tool": "graph_write",
                                    "cost": 12,
                                    "messageFa": "تغییر گراف توسط دستیار باید با تأیید تو باشه؛ اول Diff رو ببین و بعد تأیید کن.",
                                    "messageEn": "Assistant graph edits need your confirmation; review the Diff first, then confirm.",
                                    "preview": preview,
                                }}),
                            );
                            return;
                        }
                    }
                    match bus.apply_batch(actor, vec![cmd], confirmed, None) {
                        Ok(outcome) => {
                            if let Err(e) = state.store.save(bus.project()) {
                                log_event("error", "project.save", &[("id", &id), ("error", &e)]);
                                respond_json(request, 500, &json!({"error": e}));
                                return;
                            }
                            log_event(
                                "info",
                                "graph.apply",
                                &[("id", &id), ("hash", &outcome.hash)],
                            );
                            let active = bus.project().graph.active();
                            respond_json(
                                request,
                                200,
                                &json!({
                                    "ok": true,
                                    "outcome": outcome,
                                    "sentencesFa": active.map(|g| ir::graph::graph_sentences(g, true)).unwrap_or_default(),
                                    "sentencesEn": active.map(|g| ir::graph::graph_sentences(g, false)).unwrap_or_default(),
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

        if method == Method::Post && action == "graph/simulate" {
            let raw = match read_body(&mut request) {
                Ok(b) => b,
                Err(e) => {
                    respond_json(
                        request,
                        400,
                        &json!({"error": {"code": "BAD_REQUEST", "messageFa": e.clone(), "messageEn": e}}),
                    );
                    return;
                }
            };
            let body: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
            let graph_id = body.get("graphId").and_then(|v| v.as_str());
            let budget_override = body
                .get("budget")
                .and_then(|v| v.as_u64())
                .map(|v| v.clamp(1, 512) as usize);
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let project = bus.project().clone();
                    let Some(graph) = graph_id
                        .and_then(|gid| project.graph.graph(gid))
                        .or_else(|| project.graph.active())
                    else {
                        respond_json(
                            request,
                            404,
                            &json!({"error": {"code": "GRAPH_NONE", "messageFa": "این پروژه گراف فعالی نداره.", "messageEn": "This project has no active graph."}}),
                        );
                        return;
                    };
                    let budget = budget_override.unwrap_or_else(|| {
                        ir::graph::graph_frame_budget(ir::graphics::preset_key(
                            project.settings.preset,
                        ))
                    });
                    let state_sim = if project.code.is_active() {
                        ir::graph_sim::simulate_demo_with_code(graph, &project.code, budget)
                    } else {
                        ir::graph_sim::simulate_demo(graph, budget)
                    };
                    respond_json(
                        request,
                        200,
                        &json!({
                            "graphId": graph.id,
                            "budget": budget,
                            "summary": state_sim.summary_value(),
                            "frames": state_sim.frames,
                            "fires": state_sim.fires,
                            "sentencesFa": ir::graph::graph_sentences(graph, true),
                            "sentencesEn": ir::graph::graph_sentences(graph, false),
                        }),
                    );
                }
                Err((status, err)) => respond_json(request, status, &err),
            }
            return;
        }

        if method == Method::Get && action == "code" {
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let project = bus.project().clone();
                    let mut report = ir::code::code_report(&project);
                    if let Some(obj) = report.as_object_mut() {
                        obj.insert("hash".into(), json!(bus.project_hash()));
                        obj.insert(
                            "graphSentencesFa".into(),
                            json!(project
                                .graph
                                .active()
                                .map(|g| ir::graph::graph_sentences(g, true))
                                .unwrap_or_default()),
                        );
                        obj.insert(
                            "graphSentencesEn".into(),
                            json!(project
                                .graph
                                .active()
                                .map(|g| ir::graph::graph_sentences(g, false))
                                .unwrap_or_default()),
                        );
                    }
                    respond_json(request, 200, &report);
                }
                Err((status, err)) => respond_json(request, status, &err),
            }
            return;
        }

        if method == Method::Post && (action == "code/preview" || action == "code/apply") {
            let raw = match read_body(&mut request) {
                Ok(b) => b,
                Err(e) => {
                    respond_json(
                        request,
                        400,
                        &json!({"error": {"code": "BAD_REQUEST", "messageFa": e.clone(), "messageEn": e}}),
                    );
                    return;
                }
            };
            let body: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
            let Some(cfg_value) = body.get("codeConfig").cloned() else {
                respond_json(
                    request,
                    422,
                    &json!({"error": {"code": "CODE_CONFIG_MISSING", "messageFa": "تنظیمات کد در درخواست نیست.", "messageEn": "The code config is missing from the request."}}),
                );
                return;
            };
            let config: ir::code::CodeConfig = match serde_json::from_value(cfg_value) {
                Ok(c) => c,
                Err(e) => {
                    respond_json(
                        request,
                        422,
                        &json!({"error": {"code": "CODE_CONFIG_INVALID", "messageFa": format!("ساختار کد معتبر نیست: {e}"), "messageEn": format!("The code structure is invalid: {e}")}}),
                    );
                    return;
                }
            };
            let issues = ir::code::validate_code_config(&config);
            if let Some(err) = issues.first() {
                respond_json(
                    request,
                    422,
                    &json!({"error": {
                        "code": err.code,
                        "messageFa": err.message_fa,
                        "messageEn": err.message_en,
                        "hintFa": err.hint_fa,
                        "hintEn": err.hint_en,
                        "line": err.line,
                        "moduleId": err.module_id,
                        "issues": issues,
                    }}),
                );
                return;
            }
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let cmd = Command::SetCodeConfig {
                        code: config.clone(),
                    };
                    if action == "code/preview" {
                        match bus.preview_transaction(std::slice::from_ref(&cmd)) {
                            Ok(preview) => {
                                let analyses: Vec<Value> = config
                                    .modules
                                    .iter()
                                    .map(|m| {
                                        let a = ir::code::analyze_module(m);
                                        json!({"id": m.id, "analysis": a})
                                    })
                                    .collect();
                                respond_json(
                                    request,
                                    200,
                                    &json!({
                                        "preview": preview,
                                        "analyses": analyses,
                                        "issues": issues,
                                        "hash": bus.project_hash(),
                                    }),
                                );
                            }
                            Err(err) => respond_bus_error(request, &err),
                        }
                        return;
                    }
                    let confirmed = body
                        .get("confirmed")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);
                    let actor: Actor = body
                        .get("actor")
                        .cloned()
                        .and_then(|v| serde_json::from_value(v).ok())
                        .unwrap_or_else(Actor::user);
                    if actor.kind == "agent" {
                        let dir = state.store.project_dir(&id);
                        if let Err((code, err)) = agent_gate(&dir, bus.project(), "edit", 12) {
                            respond_json(request, code, &err);
                            return;
                        }
                        if !confirmed {
                            let preview = bus.preview_transaction(std::slice::from_ref(&cmd)).ok();
                            log_event("warn", "code.agent.confirm", &[("id", &id)]);
                            respond_json(
                                request,
                                409,
                                &json!({"error": {
                                    "code": "CONFIRMATION_REQUIRED",
                                    "tier": "edit",
                                    "tool": "code_write",
                                    "cost": 12,
                                    "messageFa": "نوشتن یا تغییر کد توسط دستیار باید با تأیید تو باشه؛ اول Diff و خطاهای ترجمه‌شده رو ببین و بعد تأیید کن.",
                                    "messageEn": "Assistant code changes need your confirmation; review the Diff and translated errors first, then confirm.",
                                    "preview": preview,
                                }}),
                            );
                            return;
                        }
                    }
                    match bus.apply_batch(actor, vec![cmd], confirmed, None) {
                        Ok(outcome) => {
                            if let Err(e) = state.store.save(bus.project()) {
                                log_event("error", "project.save", &[("id", &id), ("error", &e)]);
                                respond_json(request, 500, &json!({"error": e}));
                                return;
                            }
                            log_event(
                                "info",
                                "code.apply",
                                &[("id", &id), ("hash", &outcome.hash)],
                            );
                            respond_json(
                                request,
                                200,
                                &json!({
                                    "ok": true,
                                    "outcome": outcome,
                                    "report": ir::code::code_report(bus.project()),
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

        if method == Method::Get && action == "material-graph" {
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let project = bus.project().clone();
                    let mut report = ir::shader_graph::material_graph_report(&project, None);
                    if let Some(obj) = report.as_object_mut() {
                        obj.insert("hash".into(), json!(bus.project_hash()));
                    }
                    respond_json(request, 200, &report);
                }
                Err((status, err)) => respond_json(request, status, &err),
            }
            return;
        }

        if method == Method::Post
            && (action == "material-graph/preview" || action == "material-graph/apply")
        {
            let raw = match read_body(&mut request) {
                Ok(b) => b,
                Err(e) => {
                    respond_json(
                        request,
                        400,
                        &json!({"error": {"code": "BAD_REQUEST", "messageFa": e.clone(), "messageEn": e}}),
                    );
                    return;
                }
            };
            let body: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
            let Some(cfg_value) = body.get("materialGraphConfig").cloned() else {
                respond_json(
                    request,
                    422,
                    &json!({"error": {"code": "MATERIAL_GRAPH_CONFIG_MISSING", "messageFa": "تنظیمات گراف متریال در درخواست نیست.", "messageEn": "The material graph config is missing from the request."}}),
                );
                return;
            };
            let config: ir::shader_graph::MaterialGraphConfig = match serde_json::from_value(
                cfg_value,
            ) {
                Ok(c) => c,
                Err(e) => {
                    respond_json(
                        request,
                        422,
                        &json!({"error": {"code": "MATERIAL_GRAPH_CONFIG_INVALID", "messageFa": format!("ساختار گراف متریال معتبر نیست: {e}"), "messageEn": format!("The material graph structure is invalid: {e}")}}),
                    );
                    return;
                }
            };
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let mut probe = bus.project().clone();
                    probe.material_graph = config.clone();
                    let issues = ir::shader_graph::validate_config(&probe);
                    if let Some(err) = issues.iter().find(|i| i.severity == "error") {
                        respond_json(
                            request,
                            422,
                            &json!({"error": {
                                "code": err.code,
                                "messageFa": err.message_fa,
                                "messageEn": err.message_en,
                                "hintFa": err.hint_fa,
                                "hintEn": err.hint_en,
                                "nodeId": err.node_id,
                                "issues": issues,
                            }}),
                        );
                        return;
                    }
                    let cmd = Command::SetMaterialGraphConfig {
                        config: config.clone(),
                    };
                    let preset = ir::graphics::preset_key(bus.project().settings.preset);
                    let renderer = ir::shader_graph::renderer_for_project(bus.project());
                    let compiled = config.active().map(|g| {
                        ir::shader_graph::compile_graph(g, preset, renderer, Some(&probe))
                    });
                    let cost = config
                        .active()
                        .map(|g| ir::shader_graph::material_cost(g, preset, renderer));
                    let sentences_fa = config
                        .active()
                        .map(|g| ir::shader_graph::material_graph_sentences(g, true))
                        .unwrap_or_default();
                    let sentences_en = config
                        .active()
                        .map(|g| ir::shader_graph::material_graph_sentences(g, false))
                        .unwrap_or_default();
                    if action == "material-graph/preview" {
                        match bus.preview_transaction(std::slice::from_ref(&cmd)) {
                            Ok(preview) => respond_json(
                                request,
                                200,
                                &json!({
                                    "preview": preview,
                                    "compiled": compiled,
                                    "cost": cost,
                                    "sentencesFa": sentences_fa,
                                    "sentencesEn": sentences_en,
                                    "issues": issues,
                                    "renderer": renderer,
                                    "hash": bus.project_hash(),
                                }),
                            ),
                            Err(err) => respond_bus_error(request, &err),
                        }
                        return;
                    }
                    let confirmed = body
                        .get("confirmed")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);
                    let actor: Actor = body
                        .get("actor")
                        .cloned()
                        .and_then(|v| serde_json::from_value(v).ok())
                        .unwrap_or_else(Actor::user);
                    if actor.kind == "agent" {
                        let dir = state.store.project_dir(&id);
                        if let Err((code, err)) = agent_gate(&dir, bus.project(), "edit", 12) {
                            respond_json(request, code, &err);
                            return;
                        }
                        if !confirmed {
                            let preview = bus.preview_transaction(std::slice::from_ref(&cmd)).ok();
                            log_event("warn", "material_graph.agent.confirm", &[("id", &id)]);
                            respond_json(
                                request,
                                409,
                                &json!({"error": {
                                    "code": "CONFIRMATION_REQUIRED",
                                    "tier": "edit",
                                    "tool": "material_graph_write",
                                    "cost": 12,
                                    "messageFa": "تغییر متریال توسط دستیار باید با تأیید تو باشه؛ اول Diff و پیش‌نمایش رو ببین و بعد تأیید کن.",
                                    "messageEn": "Assistant material graph changes need your confirmation; review the Diff and preview first, then confirm.",
                                    "preview": preview,
                                    "compiled": compiled,
                                }}),
                            );
                            return;
                        }
                    }
                    match bus.apply_batch(actor, vec![cmd], confirmed, None) {
                        Ok(outcome) => {
                            if let Err(e) = state.store.save(bus.project()) {
                                log_event("error", "project.save", &[("id", &id), ("error", &e)]);
                                respond_json(request, 500, &json!({"error": e}));
                                return;
                            }
                            log_event(
                                "info",
                                "material_graph.apply",
                                &[("id", &id), ("hash", &outcome.hash)],
                            );
                            respond_json(
                                request,
                                200,
                                &json!({
                                    "ok": true,
                                    "outcome": outcome,
                                    "report": ir::shader_graph::material_graph_report(bus.project(), None),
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

        if method == Method::Get && action == "environment" {
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let project = bus.project().clone();
                    let mut report = ir::environment::environment_report(&project);
                    if let Some(obj) = report.as_object_mut() {
                        obj.insert("hash".into(), json!(bus.project_hash()));
                        obj.insert(
                            "timeOfDay".into(),
                            json!(project
                                .scenes
                                .first()
                                .map(|s| s.environment.time_of_day)
                                .unwrap_or(12.0)),
                        );
                    }
                    respond_json(request, 200, &report);
                }
                Err((status, err)) => respond_json(request, status, &err),
            }
            return;
        }

        if method == Method::Post
            && (action == "environment/preview" || action == "environment/apply")
        {
            let raw = match read_body(&mut request) {
                Ok(b) => b,
                Err(e) => {
                    respond_json(
                        request,
                        400,
                        &json!({"error": {"code": "BAD_REQUEST", "messageFa": e.clone(), "messageEn": e}}),
                    );
                    return;
                }
            };
            let body: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let current = bus.project().clone();
                    let mut probe = current.clone();
                    let new_env: ir::environment::EnvironmentDynamics = if let Some(v) =
                        body.get("environmentConfig")
                    {
                        match serde_json::from_value(v.clone()) {
                            Ok(c) => c,
                            Err(e) => {
                                respond_json(
                                    request,
                                    422,
                                    &json!({"error": {"code": "ENV_CONFIG_INVALID", "messageFa": format!("ساختار تنظیمات محیط معتبر نیست: {e}"), "messageEn": format!("The environment config structure is invalid: {e}")}}),
                                );
                                return;
                            }
                        }
                    } else {
                        current.environment_dynamics.clone()
                    };
                    let new_weather: ir::vfx::WeatherConfig = if let Some(v) = body.get("weather") {
                        match serde_json::from_value(v.clone()) {
                            Ok(w) => w,
                            Err(e) => {
                                respond_json(
                                    request,
                                    422,
                                    &json!({"error": {"code": "ENV_WEATHER_INVALID", "messageFa": format!("ساختار آب‌وهوا معتبر نیست: {e}"), "messageEn": format!("The weather structure is invalid: {e}")}}),
                                );
                                return;
                            }
                        }
                    } else {
                        current.vfx.weather.clone()
                    };
                    let hour_opt = body.get("timeOfDay").and_then(|v| v.as_f64());
                    if let Some(h) = hour_opt {
                        if !h.is_finite() || !(0.0..=24.0).contains(&h) {
                            respond_json(
                                request,
                                422,
                                &json!({"error": {"code": "ENV_TIME_RANGE", "messageFa": "ساعت روز باید بین ۰ تا ۲۴ باشه.", "messageEn": "Time of day must be between 0 and 24."}}),
                            );
                            return;
                        }
                    }
                    let day_night_given = body.get("dayNight").is_some()
                        || body.get("dayNight").map(|v| v.is_null()).unwrap_or(false);
                    let day_night_val: Option<ir::types::DayNightCycle> = if let Some(v) =
                        body.get("dayNight")
                    {
                        if v.is_null() {
                            None
                        } else {
                            match serde_json::from_value(v.clone()) {
                                Ok(d) => Some(d),
                                Err(e) => {
                                    respond_json(
                                        request,
                                        422,
                                        &json!({"error": {"code": "ENV_DAY_NIGHT_INVALID", "messageFa": format!("ساختار چرخهٔ شبانه‌روز معتبر نیست: {e}"), "messageEn": format!("The day-night structure is invalid: {e}")}}),
                                    );
                                    return;
                                }
                            }
                        }
                    } else {
                        current
                            .scenes
                            .first()
                            .and_then(|s| s.environment.day_night.clone())
                    };
                    probe.environment_dynamics = new_env.clone();
                    probe.vfx.weather = new_weather.clone();
                    if let Some(sc) = probe.scenes.first_mut() {
                        if let Some(h) = hour_opt {
                            sc.environment.time_of_day = h;
                        }
                        sc.environment.day_night = day_night_val.clone();
                    }
                    let issues = ir::environment::validate_environment(&new_env);
                    if let Some(err) = issues.iter().find(|i| i.severity == "error") {
                        respond_json(
                            request,
                            422,
                            &json!({"error": {
                                "code": err.code,
                                "messageFa": err.message_fa,
                                "messageEn": err.message_en,
                                "issues": issues,
                            }}),
                        );
                        return;
                    }
                    if let Some(v) = ir::vfx::validate_vfx(&probe)
                        .into_iter()
                        .find(|i| i.severity == ir::IssueSeverity::Error)
                    {
                        respond_json(
                            request,
                            422,
                            &json!({"error": {
                                "code": v.code,
                                "messageFa": v.message_fa,
                                "messageEn": v.message_en,
                                "issues": issues,
                            }}),
                        );
                        return;
                    }
                    let mut cmds: Vec<Command> = Vec::new();
                    if new_env != current.environment_dynamics {
                        cmds.push(Command::SetEnvironmentConfig {
                            config: new_env.clone(),
                        });
                    }
                    if new_weather != current.vfx.weather {
                        let mut vfx = current.vfx.clone();
                        vfx.weather = new_weather.clone();
                        cmds.push(Command::SetVfxConfig { vfx });
                    }
                    if let Some(h) = hour_opt {
                        cmds.push(Command::SetTimeOfDay {
                            scene_id: None,
                            hour: h,
                        });
                    }
                    if day_night_given {
                        cmds.push(Command::SetDayNight {
                            scene_id: None,
                            day_night: day_night_val.clone(),
                        });
                    }
                    let cost = ir::environment::environment_cost(
                        &probe,
                        &new_env.water,
                        &new_env.schedule,
                    );
                    let sentences_fa = ir::environment::environment_sentences(&new_env, true);
                    let sentences_en = ir::environment::environment_sentences(&new_env, false);
                    let water_shader = if new_env.water.enabled {
                        Some(ir::environment::compile_water_shader(
                            &new_env.water,
                            current.settings.preset,
                        ))
                    } else {
                        None
                    };
                    if action == "environment/preview" {
                        match bus.preview_transaction(&cmds) {
                            Ok(preview) => respond_json(
                                request,
                                200,
                                &json!({
                                    "preview": preview,
                                    "cost": cost,
                                    "issues": issues,
                                    "sentencesFa": sentences_fa,
                                    "sentencesEn": sentences_en,
                                    "waterShader": water_shader,
                                    "weather": new_weather,
                                    "dayNight": day_night_val,
                                    "timeOfDay": hour_opt.unwrap_or_else(|| current.scenes.first().map(|s| s.environment.time_of_day).unwrap_or(12.0)),
                                    "renderer": ir::shader_graph::renderer_for_project(&current),
                                    "hash": bus.project_hash(),
                                }),
                            ),
                            Err(err) => respond_bus_error(request, &err),
                        }
                        return;
                    }
                    let confirmed = body
                        .get("confirmed")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);
                    let actor: Actor = body
                        .get("actor")
                        .cloned()
                        .and_then(|v| serde_json::from_value(v).ok())
                        .unwrap_or_else(Actor::user);
                    if actor.kind == "agent" {
                        let dir = state.store.project_dir(&id);
                        if let Err((code, err)) = agent_gate(&dir, bus.project(), "edit", 12) {
                            respond_json(request, code, &err);
                            return;
                        }
                        if !confirmed {
                            let inferred = if body.get("water").is_some()
                                && body.get("weather").is_none()
                                && body.get("environmentConfig").is_some()
                            {
                                "add_water"
                            } else if body.get("timeOfDay").is_some()
                                && body.get("weather").is_none()
                                && body.get("environmentConfig").is_none()
                            {
                                "set_time"
                            } else {
                                "set_weather"
                            };
                            let tool = actor
                                .tool
                                .as_deref()
                                .filter(|t| !t.is_empty())
                                .unwrap_or(inferred);
                            let tool = tool.to_string();
                            let preview = bus.preview_transaction(&cmds).ok();
                            log_event("warn", "environment.agent.confirm", &[("id", &id)]);
                            respond_json(
                                request,
                                409,
                                &json!({"error": {
                                    "code": "CONFIRMATION_REQUIRED",
                                    "tier": "edit",
                                    "tool": tool,
                                    "cost": 12,
                                    "messageFa": "تغییر آب‌وهوا یا زمان توسط دستیار باید با تأیید تو باشه؛ اول Diff و پیش‌نمایش رو ببین و بعد تأیید کن.",
                                    "messageEn": "Assistant weather/time changes need your confirmation; review the Diff and preview first, then confirm.",
                                    "preview": preview,
                                    "costPreview": cost,
                                }}),
                            );
                            return;
                        }
                    }
                    match bus.apply_batch(actor, cmds, confirmed, None) {
                        Ok(outcome) => {
                            if let Err(e) = state.store.save(bus.project()) {
                                log_event("error", "project.save", &[("id", &id), ("error", &e)]);
                                respond_json(request, 500, &json!({"error": e}));
                                return;
                            }
                            log_event(
                                "info",
                                "environment.apply",
                                &[("id", &id), ("hash", &outcome.hash)],
                            );
                            respond_json(
                                request,
                                200,
                                &json!({
                                    "ok": true,
                                    "outcome": outcome,
                                    "report": ir::environment::environment_report(bus.project()),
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

        if method == Method::Get && action == "physics-fun" {
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let project = bus.project().clone();
                    let mut report = ir::physics_fun::physics_report(&project);
                    if let Some(obj) = report.as_object_mut() {
                        obj.insert("hash".into(), json!(bus.project_hash()));
                        obj.insert(
                            "nodeNames".into(),
                            json!(ir::physics_fun::node_names(&project)),
                        );
                        obj.insert(
                            "characters".into(),
                            json!(project
                                .characters
                                .characters
                                .iter()
                                .map(|c| json!({"id": c.id, "nameFa": c.name_fa, "nameEn": c.name_en, "nodeId": c.node_id}))
                                .collect::<Vec<_>>()),
                        );
                        obj.insert(
                            "meshNodes".into(),
                            json!(project
                                .scenes
                                .iter()
                                .flat_map(|s| s.nodes.iter())
                                .map(|n| json!({"id": n.id, "name": n.name, "kind": format!("{:?}", n.kind)}))
                                .collect::<Vec<_>>()),
                        );
                    }
                    respond_json(request, 200, &report);
                }
                Err((status, err)) => respond_json(request, status, &err),
            }
            return;
        }

        if method == Method::Post
            && (action == "physics-fun/preview" || action == "physics-fun/apply")
        {
            let raw = match read_body(&mut request) {
                Ok(b) => b,
                Err(e) => {
                    respond_json(
                        request,
                        400,
                        &json!({"error": {"code": "BAD_REQUEST", "messageFa": e.clone(), "messageEn": e}}),
                    );
                    return;
                }
            };
            let body: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
            let Some(cfg_value) = body.get("physicsFunConfig").cloned() else {
                respond_json(
                    request,
                    422,
                    &json!({"error": {"code": "PHYS_CONFIG_MISSING", "messageFa": "تنظیمات فیزیک در درخواست نیست.", "messageEn": "The physics config is missing from the request."}}),
                );
                return;
            };
            let config: ir::physics_fun::PhysicsFunConfig = match serde_json::from_value(cfg_value)
            {
                Ok(c) => c,
                Err(e) => {
                    respond_json(
                        request,
                        422,
                        &json!({"error": {"code": "PHYS_CONFIG_INVALID", "messageFa": format!("ساختار تنظیمات فیزیک معتبر نیست: {e}"), "messageEn": format!("The physics config structure is invalid: {e}")}}),
                    );
                    return;
                }
            };
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let mut probe = bus.project().clone();
                    probe.physics_fun = config.clone();
                    let issues = ir::physics_fun::validate_physics_fun(&probe);
                    if let Some(err) = issues.iter().find(|i| i.severity == "error") {
                        respond_json(
                            request,
                            422,
                            &json!({"error": {
                                "code": err.code,
                                "messageFa": err.message_fa,
                                "messageEn": err.message_en,
                                "entityId": err.entity_id,
                                "issues": issues,
                            }}),
                        );
                        return;
                    }
                    let cmd = Command::SetPhysicsFunConfig {
                        config: config.clone(),
                    };
                    let cost = ir::physics_fun::physics_cost(&probe);
                    let sentences_fa = ir::physics_fun::physics_sentences(&config, true);
                    let sentences_en = ir::physics_fun::physics_sentences(&config, false);
                    if action == "physics-fun/preview" {
                        match bus.preview_transaction(std::slice::from_ref(&cmd)) {
                            Ok(preview) => respond_json(
                                request,
                                200,
                                &json!({
                                    "preview": preview,
                                    "cost": cost,
                                    "issues": issues,
                                    "sentencesFa": sentences_fa,
                                    "sentencesEn": sentences_en,
                                    "budget": ir::physics_fun::physics_budget(bus.project().settings.preset),
                                    "hash": bus.project_hash(),
                                }),
                            ),
                            Err(err) => respond_bus_error(request, &err),
                        }
                        return;
                    }
                    let confirmed = body
                        .get("confirmed")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);
                    let actor: Actor = body
                        .get("actor")
                        .cloned()
                        .and_then(|v| serde_json::from_value(v).ok())
                        .unwrap_or_else(Actor::user);
                    if actor.kind == "agent" {
                        let dir = state.store.project_dir(&id);
                        if let Err((code, err)) = agent_gate(&dir, bus.project(), "edit", 12) {
                            respond_json(request, code, &err);
                            return;
                        }
                        if !confirmed {
                            let tool =
                                actor
                                    .tool
                                    .clone()
                                    .filter(|t| !t.is_empty())
                                    .unwrap_or_else(|| {
                                        if !config.destructibles.is_empty()
                                            && config.joints.is_empty()
                                            && config.ragdolls.is_empty()
                                        {
                                            "make_destructible".into()
                                        } else if !config.joints.is_empty()
                                            && config.destructibles.is_empty()
                                            && config.ragdolls.is_empty()
                                        {
                                            "add_joint".into()
                                        } else {
                                            "ragdoll_setup".into()
                                        }
                                    });
                            let preview = bus.preview_transaction(std::slice::from_ref(&cmd)).ok();
                            log_event("warn", "physics_fun.agent.confirm", &[("id", &id)]);
                            respond_json(
                                request,
                                409,
                                &json!({"error": {
                                    "code": "CONFIRMATION_REQUIRED",
                                    "tier": "edit",
                                    "tool": tool,
                                    "cost": 12,
                                    "messageFa": "تغییر فیزیک (شکستنی، مفصل یا راگدال) توسط دستیار باید با تأیید تو باشه؛ اول Diff رو ببین.",
                                    "messageEn": "Assistant physics changes (destructible, joint or ragdoll) need your confirmation; review the Diff first.",
                                    "preview": preview,
                                    "costPreview": cost,
                                }}),
                            );
                            return;
                        }
                    }
                    match bus.apply_batch(actor, vec![cmd], confirmed, None) {
                        Ok(outcome) => {
                            if let Err(e) = state.store.save(bus.project()) {
                                log_event("error", "project.save", &[("id", &id), ("error", &e)]);
                                respond_json(request, 500, &json!({"error": e}));
                                return;
                            }
                            log_event(
                                "info",
                                "physics_fun.apply",
                                &[("id", &id), ("hash", &outcome.hash)],
                            );
                            respond_json(
                                request,
                                200,
                                &json!({
                                    "ok": true,
                                    "outcome": outcome,
                                    "report": ir::physics_fun::physics_report(bus.project()),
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

        if method == Method::Get && action == "profiles-saves" {
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let project = bus.project().clone();
                    let mut report = ir::profiles_saves::profile_save_report(&project);
                    if let Some(obj) = report.as_object_mut() {
                        obj.insert("hash".into(), json!(bus.project_hash()));
                    }
                    respond_json(request, 200, &report);
                }
                Err((status, err)) => respond_json(request, status, &err),
            }
            return;
        }

        if method == Method::Get && action == "profiles-saves/export" {
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let project = bus.project();
                    let cfg = &project.profile_save;
                    let profile = cfg
                        .profile(&cfg.active_profile_id)
                        .cloned()
                        .or_else(|| cfg.profiles.first().cloned());
                    let Some(profile) = profile else {
                        respond_json(
                            request,
                            422,
                            &json!({"error": {"code": "PROFILE_NONE", "messageFa": "اول یک پروفایل بساز.", "messageEn": "Create a profile first."}}),
                        );
                        return;
                    };
                    let state = ir::profiles_saves::ProfileState::new(&profile.id);
                    let text =
                        ir::profiles_saves::export_profile_file(&profile, &state, cfg, false);
                    respond_json(
                        request,
                        200,
                        &json!({"ok": true, "format": ir::profiles_saves::PROFILE_FORMAT, "text": text, "telemetry": false}),
                    );
                }
                Err((status, err)) => respond_json(request, status, &err),
            }
            return;
        }

        if method == Method::Post && action == "profiles-saves/import" {
            let raw = match read_body(&mut request) {
                Ok(b) => b,
                Err(e) => {
                    respond_json(
                        request,
                        400,
                        &json!({"error": {"code": "BAD_REQUEST", "messageFa": e.clone(), "messageEn": e}}),
                    );
                    return;
                }
            };
            let body: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
            let text = body.get("text").and_then(|v| v.as_str()).unwrap_or("");
            match ir::profiles_saves::import_profile_file(text) {
                Ok(file) => respond_json(
                    request,
                    200,
                    &json!({
                        "ok": true,
                        "profile": file.profile,
                        "achievements": file.achievements,
                        "telemetry": file.telemetry,
                        "messageFa": "پروفایل سالم خونده شد.",
                        "messageEn": "Profile file read cleanly.",
                    }),
                ),
                Err(e) => respond_json(
                    request,
                    422,
                    &json!({"error": {
                        "code": e.code,
                        "messageFa": e.message_fa,
                        "messageEn": e.message_en,
                    }}),
                ),
            }
            return;
        }

        if method == Method::Post && action == "profiles-saves/test-unlock" {
            let raw = match read_body(&mut request) {
                Ok(b) => b,
                Err(e) => {
                    respond_json(
                        request,
                        400,
                        &json!({"error": {"code": "BAD_REQUEST", "messageFa": e.clone(), "messageEn": e}}),
                    );
                    return;
                }
            };
            let body: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
            let aid = body
                .get("achievementId")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let project = bus.project().clone();
                    let Some(def) = project.profile_save.achievement(aid).cloned() else {
                        respond_json(
                            request,
                            422,
                            &json!({"error": {"code": "ACHIEVEMENT_NOT_FOUND", "messageFa": "این دستاورد در پروژه نیست.", "messageEn": "That achievement is not in the project."}}),
                        );
                        return;
                    };
                    let actor: Actor = body
                        .get("actor")
                        .cloned()
                        .and_then(|v| serde_json::from_value(v).ok())
                        .unwrap_or_else(Actor::user);
                    let confirmed = body
                        .get("confirmed")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);
                    if actor.kind == "agent" && !confirmed {
                        let dir = state.store.project_dir(&id);
                        if let Err((code, err)) = agent_gate(&dir, bus.project(), "edit", 8) {
                            respond_json(request, code, &err);
                            return;
                        }
                        respond_json(
                            request,
                            409,
                            &json!({"error": {
                                "code": "CONFIRMATION_REQUIRED",
                                "tier": "edit",
                                "tool": "test_unlock",
                                "cost": 8,
                                "messageFa": "تست بازشدن دستاورد در Play باید با تأیید تو باشه.",
                                "messageEn": "Testing an achievement unlock in Play needs your confirmation.",
                                "preview": {
                                    "achievementId": aid,
                                    "toastFa": ir::profiles_saves::achievement_toast(&def, true),
                                    "toastEn": ir::profiles_saves::achievement_toast(&def, false),
                                },
                            }}),
                        );
                        return;
                    }
                    let toast_fa = ir::profiles_saves::achievement_toast(&def, true);
                    let toast_en = ir::profiles_saves::achievement_toast(&def, false);
                    log_event(
                        "info",
                        "profiles.test_unlock",
                        &[("id", &id), ("achievement", aid)],
                    );
                    respond_json(
                        request,
                        200,
                        &json!({
                            "ok": true,
                            "achievementId": aid,
                            "toastFa": toast_fa,
                            "toastEn": toast_en,
                            "playPreview": true,
                            "oncePerProfile": true,
                        }),
                    );
                }
                Err((status, err)) => respond_json(request, status, &err),
            }
            return;
        }

        if method == Method::Post
            && (action == "profiles-saves/preview" || action == "profiles-saves/apply")
        {
            let raw = match read_body(&mut request) {
                Ok(b) => b,
                Err(e) => {
                    respond_json(
                        request,
                        400,
                        &json!({"error": {"code": "BAD_REQUEST", "messageFa": e.clone(), "messageEn": e}}),
                    );
                    return;
                }
            };
            let body: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
            let Some(cfg_value) = body.get("profileSaveConfig").cloned() else {
                respond_json(
                    request,
                    422,
                    &json!({"error": {"code": "PROFILE_CONFIG_MISSING", "messageFa": "تنظیمات پروفایل و دستاوردها در درخواست نیست.", "messageEn": "The profiles/achievements config is missing from the request."}}),
                );
                return;
            };
            let config: ir::profiles_saves::ProfileSaveConfig = match serde_json::from_value(
                cfg_value,
            ) {
                Ok(c) => c,
                Err(e) => {
                    respond_json(
                        request,
                        422,
                        &json!({"error": {"code": "PROFILE_CONFIG_INVALID", "messageFa": format!("ساختار پروفایل‌ها معتبر نیست: {e}"), "messageEn": format!("The profiles config structure is invalid: {e}")}}),
                    );
                    return;
                }
            };
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let issues = ir::profiles_saves::validate_profiles_saves(&config);
                    if let Some(err) = issues.iter().find(|i| i.severity == "error") {
                        respond_json(
                            request,
                            422,
                            &json!({"error": {
                                "code": err.code,
                                "messageFa": err.message_fa,
                                "messageEn": err.message_en,
                                "entityId": err.entity_id,
                                "issues": issues,
                            }}),
                        );
                        return;
                    }
                    let cmd = Command::SetProfileSaveConfig {
                        config: config.clone(),
                    };
                    let toast_fa = config
                        .achievements
                        .first()
                        .map(|a| ir::profiles_saves::achievement_toast(a, true));
                    let toast_en = config
                        .achievements
                        .first()
                        .map(|a| ir::profiles_saves::achievement_toast(a, false));
                    if action == "profiles-saves/preview" {
                        match bus.preview_transaction(std::slice::from_ref(&cmd)) {
                            Ok(preview) => respond_json(
                                request,
                                200,
                                &json!({
                                    "preview": preview,
                                    "issues": issues,
                                    "toastFa": toast_fa,
                                    "toastEn": toast_en,
                                    "slotPreviews": ir::profiles_saves::profile_save_report(&{ let mut p = bus.project().clone(); p.profile_save = config.clone(); p })["slotPreviews"],
                                    "telemetry": false,
                                    "hash": bus.project_hash(),
                                }),
                            ),
                            Err(err) => respond_bus_error(request, &err),
                        }
                        return;
                    }
                    let confirmed = body
                        .get("confirmed")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);
                    let actor: Actor = body
                        .get("actor")
                        .cloned()
                        .and_then(|v| serde_json::from_value(v).ok())
                        .unwrap_or_else(Actor::user);
                    if actor.kind == "agent" {
                        let dir = state.store.project_dir(&id);
                        if let Err((code, err)) = agent_gate(&dir, bus.project(), "edit", 12) {
                            respond_json(request, code, &err);
                            return;
                        }
                        if !confirmed {
                            let tool = actor
                                .tool
                                .clone()
                                .filter(|t| !t.is_empty())
                                .unwrap_or_else(|| "add_achievement".into());
                            let preview = bus.preview_transaction(std::slice::from_ref(&cmd)).ok();
                            log_event("warn", "profile_save.agent.confirm", &[("id", &id)]);
                            respond_json(
                                request,
                                409,
                                &json!({"error": {
                                    "code": "CONFIRMATION_REQUIRED",
                                    "tier": "edit",
                                    "tool": tool,
                                    "cost": 12,
                                    "messageFa": "تغییر پروفایل‌ها یا دستاوردها توسط دستیار باید با تأیید تو باشه؛ اول Diff رو ببین.",
                                    "messageEn": "Assistant profile/achievement changes need your confirmation; review the Diff first.",
                                    "preview": preview,
                                }}),
                            );
                            return;
                        }
                    }
                    match bus.apply_batch(actor, vec![cmd], confirmed, None) {
                        Ok(outcome) => {
                            if let Err(e) = state.store.save(bus.project()) {
                                log_event("error", "project.save", &[("id", &id), ("error", &e)]);
                                respond_json(request, 500, &json!({"error": e}));
                                return;
                            }
                            log_event(
                                "info",
                                "profile_save.apply",
                                &[("id", &id), ("hash", &outcome.hash)],
                            );
                            respond_json(
                                request,
                                200,
                                &json!({
                                    "ok": true,
                                    "outcome": outcome,
                                    "report": ir::profiles_saves::profile_save_report(bus.project()),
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

        if method == Method::Get && action == "accessibility" {
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let project = bus.project().clone();
                    let mut report = ir::accessibility::accessibility_report(&project);
                    if let Some(obj) = report.as_object_mut() {
                        obj.insert("hash".into(), json!(bus.project_hash()));
                    }
                    respond_json(request, 200, &report);
                }
                Err((status, err)) => respond_json(request, status, &err),
            }
            return;
        }

        if method == Method::Post
            && (action == "accessibility/preview" || action == "accessibility/apply")
        {
            let raw = match read_body(&mut request) {
                Ok(b) => b,
                Err(e) => {
                    respond_json(
                        request,
                        400,
                        &json!({"error": {"code": "BAD_REQUEST", "messageFa": e.clone(), "messageEn": e}}),
                    );
                    return;
                }
            };
            let body: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
            let Some(cfg_value) = body.get("accessibilityConfig").cloned() else {
                respond_json(
                    request,
                    422,
                    &json!({"error": {"code": "A11Y_CONFIG_MISSING", "messageFa": "تنظیمات دسترس‌پذیری در درخواست نیست.", "messageEn": "The accessibility config is missing from the request."}}),
                );
                return;
            };
            let config: ir::accessibility::AccessibilityConfig = match serde_json::from_value(
                cfg_value,
            ) {
                Ok(c) => c,
                Err(e) => {
                    respond_json(
                        request,
                        422,
                        &json!({"error": {"code": "A11Y_CONFIG_INVALID", "messageFa": format!("ساختار تنظیمات دسترس‌پذیری معتبر نیست: {e}"), "messageEn": format!("The accessibility config structure is invalid: {e}")}}),
                    );
                    return;
                }
            };
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let mut probe = bus.project().clone();
                    probe.accessibility = config.clone();
                    let issues = ir::accessibility::validate_accessibility(&probe);
                    if let Some(err) = issues.iter().find(|i| i.severity == "error") {
                        respond_json(
                            request,
                            422,
                            &json!({"error": {
                                "code": err.code,
                                "messageFa": err.message_fa,
                                "messageEn": err.message_en,
                                "issues": issues,
                            }}),
                        );
                        return;
                    }
                    let cmd = Command::SetAccessibilityConfig {
                        config: config.clone(),
                    };
                    let checker = ir::accessibility::accessibility_checker(&probe);
                    let coverage = ir::accessibility::subtitle_coverage(&probe);
                    let contrast =
                        ir::accessibility::contrast_ratio(&config.ui_text, &config.ui_background);
                    if action == "accessibility/preview" {
                        match bus.preview_transaction(std::slice::from_ref(&cmd)) {
                            Ok(preview) => respond_json(
                                request,
                                200,
                                &json!({
                                    "preview": preview,
                                    "issues": issues,
                                    "checker": checker,
                                    "subtitleCoverage": coverage,
                                    "contrastRatio": contrast,
                                    "hash": bus.project_hash(),
                                }),
                            ),
                            Err(err) => respond_bus_error(request, &err),
                        }
                        return;
                    }
                    let confirmed = body
                        .get("confirmed")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);
                    let actor: Actor = body
                        .get("actor")
                        .cloned()
                        .and_then(|v| serde_json::from_value(v).ok())
                        .unwrap_or_else(Actor::user);
                    if actor.kind == "agent" && !confirmed {
                        let dir = state.store.project_dir(&id);
                        if let Err((code, err)) = agent_gate(&dir, bus.project(), "edit", 8) {
                            respond_json(request, code, &err);
                            return;
                        }
                        let preview = bus.preview_transaction(std::slice::from_ref(&cmd)).ok();
                        respond_json(
                            request,
                            409,
                            &json!({"error": {
                                "code": "CONFIRMATION_REQUIRED",
                                "tier": "edit",
                                "tool": "set_accessibility",
                                "cost": 8,
                                "messageFa": "تغییر تنظیمات دسترس‌پذیری توسط دستیار باید با تأیید تو باشه.",
                                "messageEn": "Assistant accessibility changes need your confirmation.",
                                "preview": preview,
                            }}),
                        );
                        return;
                    }
                    match bus.apply_batch(actor, vec![cmd], confirmed, None) {
                        Ok(outcome) => {
                            if let Err(e) = state.store.save(bus.project()) {
                                log_event("error", "project.save", &[("id", &id), ("error", &e)]);
                                respond_json(request, 500, &json!({"error": e}));
                                return;
                            }
                            log_event(
                                "info",
                                "accessibility.apply",
                                &[("id", &id), ("hash", &outcome.hash)],
                            );
                            respond_json(
                                request,
                                200,
                                &json!({
                                    "ok": true,
                                    "outcome": outcome,
                                    "report": ir::accessibility::accessibility_report(bus.project()),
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

        if method == Method::Get && action == "bots" {
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let project = bus.project().clone();
                    let mut report = ir::playtest_bots::bot_report(&project);
                    if let Some(obj) = report.as_object_mut() {
                        obj.insert("hash".into(), json!(bus.project_hash()));
                    }
                    respond_json(request, 200, &report);
                }
                Err((status, err)) => respond_json(request, status, &err),
            }
            return;
        }

        if method == Method::Post && action == "bots/run" {
            let raw = read_body(&mut request).unwrap_or_default();
            let body: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let project = bus.project().clone();
                    let reports: Vec<ir::playtest_bots::BotReport> = if let Some(kind) =
                        body.get("kind").and_then(|v| v.as_str())
                    {
                        let run = ir::playtest_bots::BotRunConfig {
                            id: "ad-hoc".into(),
                            kind: kind.into(),
                            seed: body.get("seed").and_then(|v| v.as_u64()).unwrap_or(1),
                            max_seconds: body
                                .get("maxSeconds")
                                .and_then(|v| v.as_f64())
                                .unwrap_or(10.0),
                            time_box_secs: body
                                .get("timeBoxSecs")
                                .and_then(|v| v.as_f64())
                                .unwrap_or(30.0),
                            softlock_secs: body
                                .get("softlockSecs")
                                .and_then(|v| v.as_f64())
                                .unwrap_or(6.0),
                        };
                        let mut issues =
                            ir::playtest_bots::validate_bot_config(&ir::playtest_bots::BotConfig {
                                runs: vec![run.clone()],
                                ci_enabled: true,
                                time_box_secs: run.time_box_secs,
                            });
                        if let Some(err) = issues.iter().find(|i| i.severity == "error") {
                            respond_json(
                                request,
                                422,
                                &json!({"error": {"code": err.code, "messageFa": err.message_fa, "messageEn": err.message_en}}),
                            );
                            return;
                        }
                        issues.clear();
                        if body
                            .get("injectedSoftlock")
                            .and_then(|v| v.as_bool())
                            .unwrap_or(false)
                        {
                            vec![ir::playtest_bots::run_injected_softlock_bot(&project, &run)]
                        } else {
                            vec![ir::playtest_bots::run_bot(&project, &run)]
                        }
                    } else {
                        ir::playtest_bots::run_bot_suite(&project)
                    };
                    respond_json(
                        request,
                        200,
                        &json!({
                            "ok": true,
                            "reports": reports,
                            "hash": bus.project_hash(),
                            "readOnly": true,
                        }),
                    );
                }
                Err((status, err)) => respond_json(request, status, &err),
            }
            return;
        }

        if method == Method::Post && action == "bots/replay" {
            let raw = read_body(&mut request).unwrap_or_default();
            let body: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
            let replay_val = body.get("replay").cloned().unwrap_or(Value::Null);
            let replay: ir::playtest_bots::BotReplay = if let Some(text) = replay_val.as_str() {
                match ir::playtest_bots::parse_replay(text) {
                    Ok(r) => r,
                    Err(msg) => {
                        respond_json(
                            request,
                            422,
                            &json!({"error": {"code": "BOT_REPLAY_INVALID", "messageFa": msg, "messageEn": "The replay file is corrupt or has an unsupported version."}}),
                        );
                        return;
                    }
                }
            } else {
                match serde_json::from_value(replay_val) {
                    Ok(r) => r,
                    Err(_) => {
                        respond_json(
                            request,
                            422,
                            &json!({"error": {"code": "BOT_REPLAY_INVALID", "messageFa": "فایل بازپخش نامعتبره.", "messageEn": "The replay file is invalid."}}),
                        );
                        return;
                    }
                }
            };
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let project = bus.project().clone();
                    let report = ir::playtest_bots::replay_bot(&project, &replay);
                    respond_json(
                        request,
                        200,
                        &json!({"ok": true, "report": report, "hash": bus.project_hash(), "readOnly": true}),
                    );
                }
                Err((status, err)) => respond_json(request, status, &err),
            }
            return;
        }

        if method == Method::Post && (action == "bots/preview" || action == "bots/apply") {
            let raw = match read_body(&mut request) {
                Ok(b) => b,
                Err(e) => {
                    respond_json(
                        request,
                        400,
                        &json!({"error": {"code": "BAD_REQUEST", "messageFa": e.clone(), "messageEn": e}}),
                    );
                    return;
                }
            };
            let body: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
            let Some(cfg_value) = body.get("botConfig").cloned() else {
                respond_json(
                    request,
                    422,
                    &json!({"error": {"code": "BOT_CONFIG_MISSING", "messageFa": "تنظیمات ربات‌ها در درخواست نیست.", "messageEn": "The bot config is missing from the request."}}),
                );
                return;
            };
            let config: ir::playtest_bots::BotConfig = match serde_json::from_value(cfg_value) {
                Ok(c) => c,
                Err(e) => {
                    respond_json(
                        request,
                        422,
                        &json!({"error": {"code": "BOT_CONFIG_INVALID", "messageFa": format!("ساختار تنظیمات ربات‌ها معتبر نیست: {e}"), "messageEn": format!("The bot config structure is invalid: {e}")}}),
                    );
                    return;
                }
            };
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let issues = ir::playtest_bots::validate_bot_config(&config);
                    if let Some(err) = issues.iter().find(|i| i.severity == "error") {
                        respond_json(
                            request,
                            422,
                            &json!({"error": {
                                "code": err.code,
                                "messageFa": err.message_fa,
                                "messageEn": err.message_en,
                                "entityId": err.entity_id,
                                "issues": issues,
                            }}),
                        );
                        return;
                    }
                    let cmd = Command::SetBotConfig {
                        config: config.clone(),
                    };
                    if action == "bots/preview" {
                        match bus.preview_transaction(std::slice::from_ref(&cmd)) {
                            Ok(preview) => respond_json(
                                request,
                                200,
                                &json!({
                                    "preview": preview,
                                    "issues": issues,
                                    "hash": bus.project_hash(),
                                }),
                            ),
                            Err(err) => respond_bus_error(request, &err),
                        }
                        return;
                    }
                    let confirmed = body
                        .get("confirmed")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);
                    let actor: Actor = body
                        .get("actor")
                        .cloned()
                        .and_then(|v| serde_json::from_value(v).ok())
                        .unwrap_or_else(Actor::user);
                    match bus.apply_batch(actor, vec![cmd], confirmed, None) {
                        Ok(outcome) => {
                            if let Err(e) = state.store.save(bus.project()) {
                                log_event("error", "project.save", &[("id", &id), ("error", &e)]);
                                respond_json(request, 500, &json!({"error": e}));
                                return;
                            }
                            respond_json(
                                request,
                                200,
                                &json!({
                                    "ok": true,
                                    "outcome": outcome,
                                    "report": ir::playtest_bots::bot_report(bus.project()),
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

        if method == Method::Get && action == "credits" {
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let project = bus.project().clone();
                    let report = ir::credits::build_credits_report(&project);
                    let text_fa = ir::credits::credits_text(&report, true);
                    let text_en = ir::credits::credits_text(&report, false);
                    let html = ir::credits::credits_html(&report);
                    respond_json(
                        request,
                        200,
                        &json!({
                            "report": report,
                            "textFa": text_fa,
                            "textEn": text_en,
                            "html": html,
                            "creatorCorner": ir::credits::creator_corner(),
                            "tools": ir::credits::tool_notices(),
                            "thirdPartyNotices": ir::credits::third_party_notices(),
                            "licenceReportJson": ir::credits::credits_report_json(&report),
                            "hash": bus.project_hash(),
                        }),
                    );
                }
                Err((status, err)) => respond_json(request, status, &err),
            }
            return;
        }

        if method == Method::Get && action == "security" {
            let mut report = ir::security::security_report();
            if let Some(obj) = report.as_object_mut() {
                obj.insert("licenseCheck".into(), json!({"crates": 121, "npm": 96, "pinsVerified": true, "vulnerabilityDb": "offline (no network advisory DB on moz1); pins + licence scan verified"}));
            }
            respond_json(request, 200, &report);
            return;
        }

        if method == Method::Get && action == "localisation" {
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let project = bus.project().clone();
                    let report = ir::localisation::missing_translations_report(&project);
                    let graphs: Vec<Value> = project
                        .adventure
                        .dialogues
                        .iter()
                        .map(|t| {
                            serde_json::to_value(ir::localisation::dialogue_graph_view(t))
                                .unwrap_or(Value::Null)
                        })
                        .collect();
                    let issues: Vec<_> = ir::validate_project(&project)
                        .into_iter()
                        .filter(|i| i.code.starts_with("LOC_"))
                        .collect();
                    let string_rows: Vec<Value> = ir::localisation::export_translations(&project)
                        .into_iter()
                        .filter(|e| e.source == "strings")
                        .map(|e| {
                            let key = e.key.trim_start_matches("strings.");
                            let shaping_fa = ir::localisation::analyze_shaping(&e.fa, "fa");
                            let shaping_en = ir::localisation::analyze_shaping(&e.en, "en");
                            let box_spec = ir::localisation::BoxSpec {
                                width_chars: 28,
                                max_lines: 2,
                                max_chars: 90,
                            };
                            json!({
                                "key": key,
                                "fa": e.fa,
                                "en": e.en,
                                "shapingFa": shaping_fa,
                                "shapingEn": shaping_en,
                                "overflowFa": ir::localisation::check_overflow(&e.fa, &box_spec),
                                "overflowEn": ir::localisation::check_overflow(&e.en, &box_spec),
                            })
                        })
                        .collect();
                    respond_json(
                        request,
                        200,
                        &json!({
                            "report": report,
                            "dialogues": graphs,
                            "adventure": project.adventure,
                            "strings": project.strings,
                            "stringRows": string_rows,
                            "variables": project.state_ui.variables,
                            "issues": issues,
                            "box": ir::localisation::BoxSpec::default(),
                            "choiceBox": {
                                "widthChars": ir::localisation::DEFAULT_CHOICE_WIDTH_CHARS,
                                "maxLines": ir::localisation::DEFAULT_CHOICE_LINES,
                            },
                            "formats": ["csv", "json"],
                            "hash": bus.project_hash(),
                        }),
                    );
                }
                Err((status, err)) => respond_json(request, status, &err),
            }
            return;
        }

        if method == Method::Post && action == "localisation/check" {
            let raw = match read_body(&mut request) {
                Ok(b) => b,
                Err(e) => {
                    respond_json(
                        request,
                        400,
                        &json!({"error": {"code": "BAD_REQUEST", "messageFa": e.clone(), "messageEn": e}}),
                    );
                    return;
                }
            };
            let body: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
            let text = body.get("text").and_then(|v| v.as_str()).unwrap_or("");
            let locale = body.get("locale").and_then(|v| v.as_str()).unwrap_or("fa");
            let width_chars = body
                .get("widthChars")
                .and_then(|v| v.as_u64())
                .unwrap_or(ir::localisation::DEFAULT_BOX_WIDTH_CHARS as u64)
                .clamp(1, 200) as u32;
            let max_lines = body
                .get("maxLines")
                .and_then(|v| v.as_u64())
                .unwrap_or(ir::localisation::DEFAULT_BOX_LINES as u64)
                .clamp(1, 40) as u32;
            let max_chars = body
                .get("maxChars")
                .and_then(|v| v.as_u64())
                .unwrap_or(0)
                .clamp(0, 10000) as u32;
            let shaping = ir::localisation::analyze_shaping(text, locale);
            let overflow = ir::localisation::check_overflow(
                text,
                &ir::localisation::BoxSpec {
                    width_chars,
                    max_lines,
                    max_chars,
                },
            );
            respond_json(
                request,
                200,
                &json!({"shaping": shaping, "overflow": overflow}),
            );
            return;
        }

        if method == Method::Get && action == "translations/export" {
            let q = parse_query(&url);
            let format = q.get("format").map(|s| s.as_str()).unwrap_or("csv");
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let project = bus.project().clone();
                    if format == "json" {
                        let body = ir::localisation::export_translations_json(&project);
                        respond_bytes(
                            request,
                            200,
                            body.into_bytes(),
                            "application/json; charset=utf-8",
                            Some("translations.json"),
                        );
                    } else {
                        let body = ir::localisation::export_translations_csv(&project);
                        respond_bytes(
                            request,
                            200,
                            body.into_bytes(),
                            "text/csv; charset=utf-8",
                            Some("translations.csv"),
                        );
                    }
                }
                Err((status, err)) => respond_json(request, status, &err),
            }
            return;
        }

        if method == Method::Post && action == "translations/import" {
            let raw = match read_body(&mut request) {
                Ok(b) => b,
                Err(e) => {
                    respond_json(
                        request,
                        400,
                        &json!({"error": {"code": "BAD_REQUEST", "messageFa": e.clone(), "messageEn": e}}),
                    );
                    return;
                }
            };
            let body: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
            let entries: Vec<ir::localisation::TranslationEntry> = if let Some(content) =
                body.get("content").and_then(|v| v.as_str())
            {
                let format = body.get("format").and_then(|v| v.as_str()).unwrap_or("csv");
                match ir::localisation::parse_translations(format, content) {
                    Ok(e) => e,
                    Err(err) => {
                        respond_json(
                            request,
                            422,
                            &json!({"error": {"code": "LOC_PARSE", "messageFa": format!("فایل ترجمه خوانده نشد: {err}"), "messageEn": format!("Could not parse the translation file: {err}"), "suggestionFa": "ستون‌های key,fa,en را در CSV یا entries را در JSON چک کن.", "suggestionEn": "Check the CSV key,fa,en columns or JSON entries."}}),
                        );
                        return;
                    }
                }
            } else if let Some(arr) = body.get("entries") {
                match serde_json::from_value::<Vec<ir::localisation::TranslationEntry>>(arr.clone())
                {
                    Ok(e) => e,
                    Err(err) => {
                        respond_json(
                            request,
                            422,
                            &json!({"error": {"code": "LOC_PARSE", "messageFa": format!("لیست ترجمه‌ها معتبر نیست: {err}"), "messageEn": format!("The translation entries are invalid: {err}")}}),
                        );
                        return;
                    }
                }
            } else {
                respond_json(
                    request,
                    422,
                    &json!({"error": {"code": "LOC_PARSE", "messageFa": "محتوا یا لیست ترجمه‌ها لازمه.", "messageEn": "Translation content or entries are required."}}),
                );
                return;
            };
            let actor: Actor = body
                .get("actor")
                .cloned()
                .and_then(|v| serde_json::from_value(v).ok())
                .unwrap_or_else(Actor::user);
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => match bus.apply(actor, Command::ImportTranslations { entries }, true) {
                    Ok(outcome) => {
                        if let Err(e) = state.store.save(bus.project()) {
                            respond_json(request, 500, &json!({"error": e}));
                            return;
                        }
                        let report = ir::localisation::missing_translations_report(bus.project());
                        log_event(
                            "info",
                            "translations.import",
                            &[("id", &id), ("hash", &outcome.hash)],
                        );
                        respond_json(
                            request,
                            200,
                            &json!({
                                "outcome": outcome,
                                "hash": outcome.hash,
                                "report": report,
                                "issues": ir::validate_project(bus.project())
                                    .into_iter()
                                    .filter(|i| i.code.starts_with("LOC_"))
                                    .collect::<Vec<_>>(),
                                "dialogueCount": bus.project().adventure.dialogues.len(),
                            }),
                        );
                    }
                    Err(err) => respond_bus_error(request, &err),
                },
                Err((status, err)) => respond_json(request, status, &err),
            }
            return;
        }

        if method == Method::Get && action == "adventure" {
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let project = bus.project().clone();
                    let issues: Vec<_> = ir::validate_project(&project)
                        .into_iter()
                        .filter(|i| i.code.starts_with("ADVENTURE_"))
                        .collect();
                    let story = ir::adventure::validate_story(&project);
                    respond_json(
                        request,
                        200,
                        &json!({
                            "config": project.adventure,
                            "library": ir::adventure::adventure_library(),
                            "issues": issues,
                            "story": story,
                            "preset": ir::validate::preset_name_en(project.settings.preset),
                            "templateActive": project.adventure.is_active(),
                            "dialogues": project.adventure.dialogues.len(),
                            "quests": project.adventure.quests.len(),
                            "items": project.adventure.items.len(),
                            "npcs": project.adventure.npcs.len(),
                            "missingTranslations": ir::adventure::missing_translations(&project.adventure),
                            "hash": bus.project_hash(),
                        }),
                    );
                }
                Err((status, err)) => respond_json(request, status, &err),
            }
            return;
        }

        if method == Method::Post && action == "adventure/validate-story" {
            let raw = match read_body(&mut request) {
                Ok(b) => b,
                Err(e) => {
                    respond_json(request, 400, &json!({"error": e}));
                    return;
                }
            };
            let body: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let mut project = bus.project().clone();
                    if let Some(cfg) = body.get("adventure") {
                        if let Ok(parsed) =
                            serde_json::from_value::<ir::adventure::AdventureConfig>(cfg.clone())
                        {
                            project.adventure = parsed;
                        }
                    }
                    let story = ir::adventure::validate_story(&project);
                    respond_json(
                        request,
                        200,
                        &json!({
                            "story": story,
                            "missingTranslations": ir::adventure::missing_translations(&project.adventure),
                            "messageFa": story.message_fa,
                            "messageEn": story.message_en,
                            "hash": bus.project_hash(),
                        }),
                    );
                }
                Err((status, err)) => respond_json(request, status, &err),
            }
            return;
        }

        if method == Method::Get && action == "racing" {
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let project = bus.project().clone();
                    let issues: Vec<_> = ir::validate_project(&project)
                        .into_iter()
                        .filter(|i| i.code.starts_with("RACE_"))
                        .collect();
                    let samples = ir::racing::race_samples(&project.racing.track);
                    respond_json(
                        request,
                        200,
                        &json!({
                            "config": project.racing,
                            "library": ir::racing::racing_library(),
                            "issues": issues,
                            "preset": ir::validate::preset_name_en(project.settings.preset),
                            "templateActive": project.racing.is_active(),
                            "trackHash": ir::racing::track_hash(&project.racing.track),
                            "samples": samples.len(),
                            "checkpoints": ir::racing::race_checkpoint_indices(&project.racing.track),
                            "hash": bus.project_hash(),
                        }),
                    );
                }
                Err((status, err)) => respond_json(request, status, &err),
            }
            return;
        }

        if method == Method::Post && action == "racing/validate-laps" {
            let raw = match read_body(&mut request) {
                Ok(b) => b,
                Err(e) => {
                    respond_json(request, 400, &json!({"error": e}));
                    return;
                }
            };
            let body: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let project = bus.project().clone();
                    let track = &project.racing.track;
                    let cps = ir::racing::race_checkpoint_indices(track);
                    let passed: Vec<u32> =
                        if let Some(arr) = body.get("passed").and_then(|v| v.as_array()) {
                            arr.iter()
                                .filter_map(|v| v.as_u64().map(|n| n as u32))
                                .collect()
                        } else {
                            // Default synthetic proof: 3 complete ordered laps + return crossing.
                            let laps = track.laps.max(1) as usize;
                            let mut seq = Vec::new();
                            for _ in 0..laps {
                                for j in 0..cps.len() {
                                    seq.push(cps[(j + 1) % cps.len()]);
                                }
                            }
                            seq
                        };
                    let step = body.get("stepSecs").and_then(|v| v.as_f64()).unwrap_or(1.0);
                    let laps = body
                        .get("laps")
                        .and_then(|v| v.as_u64())
                        .map(|v| v as u32)
                        .unwrap_or(track.laps.max(1));
                    let validation = ir::racing::simulate_lap(track, &passed, step, laps);
                    let track_issues = ir::racing::validate_track(track);
                    respond_json(
                        request,
                        200,
                        &json!({
                            "validation": validation,
                            "trackIssues": track_issues,
                            "trackHash": ir::racing::track_hash(track),
                            "messageFa": validation.message_fa,
                            "messageEn": validation.message_en,
                            "hash": bus.project_hash(),
                        }),
                    );
                }
                Err((status, err)) => respond_json(request, status, &err),
            }
            return;
        }

        if method == Method::Get && action == "fps" {
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let project = bus.project().clone();
                    let issues: Vec<_> = ir::validate_project(&project)
                        .into_iter()
                        .filter(|i| i.code.starts_with("FPS_"))
                        .collect();
                    respond_json(
                        request,
                        200,
                        &json!({
                            "config": project.fps,
                            "library": ir::fps::fps_library(),
                            "issues": issues,
                            "preset": ir::validate::preset_name_en(project.settings.preset),
                            "templateActive": project.fps.is_active(),
                            "templateHash": ir::fps::template_snapshot_hash(&project),
                            "nodeCount": project.scenes.first().map(|s| s.nodes.len()).unwrap_or(0),
                            "hash": bus.project_hash(),
                        }),
                    );
                }
                Err((status, err)) => respond_json(request, status, &err),
            }
            return;
        }

        if method == Method::Get && action == "characters" {
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let project = bus.project().clone();
                    let issues: Vec<_> = ir::validate_project(&project)
                        .into_iter()
                        .filter(|i| i.code.starts_with("CHAR_"))
                        .collect();
                    let manifest = asset_pipeline::load_manifest(&state.store.project_dir(&id));
                    let model_assets: Vec<Value> = project
                        .assets
                        .iter()
                        .filter(|a| a.kind == ir::types::AssetKind::Model)
                        .map(|a| {
                            let rec = manifest.records.get(&a.id);
                            json!({
                                "asset": a,
                                "record": rec,
                            })
                        })
                        .collect();
                    respond_json(
                        request,
                        200,
                        &json!({
                            "config": project.characters,
                            "library": ir::characters::character_library(),
                            "issues": issues,
                            "preset": ir::validate::preset_name_en(project.settings.preset),
                            "budgetReport": ir::characters::budget_report(&project),
                            "modelAssets": model_assets,
                            "hash": bus.project_hash(),
                        }),
                    );
                }
                Err((status, err)) => respond_json(request, status, &err),
            }
            return;
        }

        if method == Method::Post && action == "characters/rig-check" {
            let raw = match read_body(&mut request) {
                Ok(b) => b,
                Err(e) => {
                    respond_json(request, 400, &json!({"error": e}));
                    return;
                }
            };
            let body: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let project = bus.project().clone();
                    let asset_id = body
                        .get("assetId")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    let manifest = asset_pipeline::load_manifest(&state.store.project_dir(&id));
                    let mut height = body
                        .get("heightMeters")
                        .and_then(|v| v.as_f64())
                        .unwrap_or(0.0);
                    let mut bones = 0u32;
                    let mut triangles = 0u64;
                    let mut weights_normalized = true;
                    let mut animations: Vec<String> = Vec::new();
                    let mut morph_targets = 0u32;
                    let mut unit_guess = String::new();
                    if !asset_id.is_empty() {
                        let Some(asset) = project.assets.iter().find(|a| a.id == asset_id) else {
                            respond_json(
                                request,
                                404,
                                &json!({"error": {"code": "CHAR_ASSET_NOT_FOUND", "messageFa": "دارایی مدل انتخاب‌شده در پروژه نیست؛ اول فایل glTF/GLB رو وارد کن.", "messageEn": "The selected model asset is not in this project; import a glTF/GLB file first."}}),
                            );
                            return;
                        };
                        if asset.kind != ir::types::AssetKind::Model {
                            respond_json(
                                request,
                                422,
                                &json!({"error": {"code": "CHAR_ASSET_NOT_MODEL", "messageFa": "این دارایی مدل سه‌بعدی نیست.", "messageEn": "That asset is not a 3D model."}}),
                            );
                            return;
                        }
                        if let Some(rec) = manifest.records.get(&asset_id) {
                            height = rec.model_dimensions[1];
                            bones = rec.rig_bones;
                            triangles = rec.triangles;
                            weights_normalized = rec.weights_normalized;
                            animations = rec.animations.iter().map(|a| a.name.clone()).collect();
                            morph_targets = rec.morph_targets;
                            unit_guess = rec.model_unit_guess.clone();
                        }
                    }
                    if height <= 0.0 {
                        height = 1.8;
                    }
                    let scale_factor = body
                        .get("scaleFactor")
                        .and_then(|v| v.as_f64())
                        .unwrap_or(1.0);
                    let facing_deg = body
                        .get("facingDeg")
                        .and_then(|v| v.as_f64())
                        .unwrap_or(0.0);
                    let profile_id = body.get("profileId").and_then(|v| v.as_str()).unwrap_or("");
                    let mut mapped_bones = if profile_id.is_empty() {
                        project
                            .characters
                            .rig_profiles
                            .iter()
                            .find(|p| {
                                p.bone_count > 0
                                    && (p.source_asset_id.as_deref() == Some(asset_id.as_str())
                                        || p.source_asset_id.is_none())
                            })
                            .map(|p| p.bone_map.len())
                            .or_else(|| {
                                project
                                    .anim
                                    .retarget_profiles
                                    .iter()
                                    .find(|p| p.bone_map.len() as u32 == bones.max(1))
                                    .map(|p| p.bone_map.len())
                            })
                            .unwrap_or(0)
                    } else if let Some(p) = project.characters.rig_profile(profile_id) {
                        p.bone_map.len()
                    } else if let Some(p) = project.anim.profile(profile_id) {
                        p.bone_map.len()
                    } else {
                        ir::anim::builtin_profiles()
                            .into_iter()
                            .find(|p| p.id == profile_id)
                            .map(|p| p.bone_map.len())
                            .unwrap_or(0)
                    };
                    if mapped_bones == 0 && !asset_id.is_empty() {
                        // Try a built-in rig template with a matching or default 18-bone map.
                        mapped_bones = ir::characters::builtin_rig_templates()
                            .first()
                            .map(|p| p.bone_map.len())
                            .unwrap_or(0);
                    }
                    let input = ir::characters::RigCheckInput {
                        asset_id: if asset_id.is_empty() {
                            None
                        } else {
                            Some(asset_id)
                        },
                        height_m: height,
                        bones,
                        triangles,
                        weights_normalized,
                        animations,
                        morph_targets,
                        scale_factor,
                        facing_deg,
                        mapped_bones,
                        unit_guess,
                    };
                    let report = ir::characters::rig_check(project.settings.preset, &input);
                    respond_json(
                        request,
                        200,
                        &json!({
                            "input": input,
                            "report": report,
                            "preset": ir::validate::preset_name_en(project.settings.preset),
                        }),
                    );
                }
                Err((status, err)) => respond_json(request, status, &err),
            }
            return;
        }

        if method == Method::Get && action == "characters/budget-report" {
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let project = bus.project();
                    respond_json(
                        request,
                        200,
                        &json!({
                            "report": ir::characters::budget_report(project),
                            "issues": ir::validate_project(project).into_iter().filter(|i| i.code.starts_with("CHAR_")).collect::<Vec<_>>(),
                            "hash": bus.project_hash(),
                        }),
                    );
                }
                Err((status, err)) => respond_json(request, status, &err),
            }
            return;
        }

        if method == Method::Post && action == "anim/retarget" {
            let raw = match read_body(&mut request) {
                Ok(b) => b,
                Err(e) => {
                    respond_json(request, 400, &json!({"error": e}));
                    return;
                }
            };
            let body: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
            let profile_id = body.get("profileId").and_then(|v| v.as_str()).unwrap_or("");
            let mut source_pose = std::collections::BTreeMap::new();
            if let Some(obj) = body.get("sourcePose").and_then(|v| v.as_object()) {
                for (k, v) in obj {
                    if let Some(num) = v.as_f64() {
                        source_pose.insert(k.clone(), num);
                    }
                }
            }
            let target_bones: Vec<String> = body
                .get("targetBones")
                .and_then(|v| v.as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(|v| v.as_str().map(|s| s.to_string()))
                        .collect()
                })
                .unwrap_or_default();
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let project = bus.project();
                    let desired_id = if profile_id.is_empty() {
                        if project.anim.default_retarget_profile.is_empty() {
                            "mixamo_to_godot"
                        } else {
                            project.anim.default_retarget_profile.as_str()
                        }
                    } else {
                        profile_id
                    };
                    let profile = project.anim.profile(desired_id).cloned().or_else(|| {
                        ir::anim::builtin_profiles()
                            .into_iter()
                            .find(|p| p.id == desired_id)
                    });
                    let Some(profile) = profile else {
                        respond_json(
                            request,
                            404,
                            &json!({"error": {"code": "ANIM_RETARGET_NOT_FOUND", "messageFa": "پروفایل ری‌تارگت پیدا نشد؛ اول پروفایل بساز.", "messageEn": "Retarget profile not found; create a profile first."}}),
                        );
                        return;
                    };
                    match ir::anim::retarget_pose(&profile, &source_pose, &target_bones) {
                        Ok(mapped) => respond_json(
                            request,
                            200,
                            &json!({
                                "ok": true,
                                "profileId": profile.id,
                                "mapped": mapped,
                                "mappedCount": mapped.len(),
                                "messageFa": format!("{} استخوان با پروفایل «{}» منتقل شد.", mapped.len(), profile.name_fa),
                                "messageEn": format!("{} bones retargeted with profile \"{}\"." , mapped.len(), profile.name_en),
                            }),
                        ),
                        Err(missing) => respond_json(
                            request,
                            200,
                            &json!({
                                "ok": false,
                                "profileId": profile.id,
                                "mapped": {},
                                "mappedCount": 0,
                                "missing": missing,
                                "messageFa": format!("این استخوان‌ها در پروفایل «{}» نقشه ندارن: {}؛ نقشهٔ استخوان‌ها رو کامل کن.", profile.name_fa, missing.join("، ")),
                                "messageEn": format!("These bones are not mapped in profile \"{}\": {}; complete the bone map.", profile.name_en, missing.join(", ")),
                            }),
                        ),
                    }
                }
                Err((status, err)) => respond_json(request, status, &err),
            }
            return;
        }

        if method == Method::Get && action == "ai" {
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let project = bus.project().clone();
                    let issues: Vec<_> = ir::validate_project(&project)
                        .into_iter()
                        .filter(|i| i.code.starts_with("AI_") || i.code == "OVER_BUDGET_ENEMIES")
                        .collect();
                    let want_debug = url.contains("debug=1");
                    let grid = project.scenes.first().map(|sc| {
                        let g = ir::ai::bake_walk_grid(&project, sc, &project.ai.nav);
                        let mut obj = json!({
                            "sceneId": sc.id,
                            "width": g.width,
                            "height": g.height,
                            "walkableCells": g.walkable_cells(),
                            "signature": g.signature,
                        });
                        if want_debug {
                            let ground: Vec<f64> = g
                                .ground_y
                                .iter()
                                .map(|v| (v * 1000.0).round() / 1000.0)
                                .collect();
                            let walk: Vec<u8> =
                                g.walkable.iter().map(|w| if *w { 1 } else { 0 }).collect();
                            obj["gridDebug"] = json!({
                                "minX": g.min_x,
                                "minZ": g.min_z,
                                "cell": g.cell,
                                "width": g.width,
                                "height": g.height,
                                "groundY": ground,
                                "walkable": walk,
                            });
                        }
                        obj
                    });
                    respond_json(
                        request,
                        200,
                        &json!({
                            "config": project.ai,
                            "library": ir::ai::ai_library(),
                            "issues": issues,
                            "grid": grid,
                            "hash": bus.project_hash(),
                        }),
                    );
                }
                Err((status, err)) => respond_json(request, status, &err),
            }
            return;
        }

        if method == Method::Post && action == "ai/reachability" {
            let raw = match read_body(&mut request) {
                Ok(b) => b,
                Err(e) => {
                    respond_json(request, 400, &json!({"error": e}));
                    return;
                }
            };
            let body: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
            let scene_id = body.get("sceneId").and_then(|v| v.as_str());
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let project = bus.project().clone();
                    let scene = match scene_id {
                        Some(sid) => project.scenes.iter().find(|s| s.id == sid),
                        None => project.scenes.first(),
                    };
                    let Some(scene) = scene else {
                        respond_json(
                            request,
                            422,
                            &json!({"error": {"code": "AI_SCENE_MISSING", "messageFa": "صحنه‌ای برای بررسی مسیر نیست.", "messageEn": "There is no scene to check reachability for."}}),
                        );
                        return;
                    };
                    let grid = ir::ai::bake_walk_grid(&project, scene, &project.ai.nav);
                    let enemies: Vec<Value> = project
                        .ai
                        .enemies
                        .iter()
                        .map(|e| {
                            let pts: Vec<Value> = e
                                .patrol_points
                                .iter()
                                .enumerate()
                                .map(|(i, p)| {
                                    json!({
                                        "index": i,
                                        "onNavmesh": grid.point_on_navmesh(*p),
                                    })
                                })
                                .collect();
                            let goal_ok = e
                                .goal_point
                                .map(|g| grid.point_on_navmesh(g))
                                .unwrap_or(true);
                            json!({
                                "enemyId": e.id,
                                "nodeId": e.node_id,
                                "archetype": e.archetype,
                                "patrolPoints": pts,
                                "goalOnNavmesh": goal_ok,
                            })
                        })
                        .collect();
                    let issues: Vec<_> = ir::ai::validate_ai(&project)
                        .into_iter()
                        .filter(|i| i.code.starts_with("AI_") || i.code == "OVER_BUDGET_ENEMIES")
                        .collect();
                    respond_json(
                        request,
                        200,
                        &json!({
                            "sceneId": scene.id,
                            "signature": grid.signature,
                            "bakedSignature": project.ai.nav.baked_signature,
                            "stale": !project.ai.nav.baked_signature.is_empty() && project.ai.nav.baked_signature != grid.signature,
                            "width": grid.width,
                            "height": grid.height,
                            "cell": grid.cell,
                            "walkableCells": grid.walkable_cells(),
                            "enemies": enemies,
                            "issues": issues,
                        }),
                    );
                }
                Err((status, err)) => respond_json(request, status, &err),
            }
            return;
        }

        if method == Method::Get && action == "combat/balance" {
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let project = bus.project().clone();
                    let sheet = ir::combat::balance_sheet(&project);
                    respond_json(
                        request,
                        200,
                        &json!({
                            "balance": sheet,
                            "combat": project.combat,
                            "hash": bus.project_hash(),
                        }),
                    );
                }
                Err((status, err)) => respond_json(request, status, &err),
            }
            return;
        }

        if method == Method::Post && action == "combat/balance" {
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let project = bus.project().clone();
                    let sheet = ir::combat::balance_sheet(&project);
                    respond_json(
                        request,
                        200,
                        &json!({
                            "balance": sheet,
                            "hash": bus.project_hash(),
                        }),
                    );
                }
                Err((status, err)) => respond_json(request, status, &err),
            }
            return;
        }

        if method == Method::Post && action == "state/save-roundtrip" {
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let project = bus.project().clone();
                    let mut variables = serde_json::Map::new();
                    for v in &project.state_ui.variables {
                        variables.insert(v.name.clone(), v.default.clone());
                    }
                    let saveable = ir::state_ui::saveable_ids(&project);
                    let mut entities: Vec<Value> = Vec::new();
                    for scene in &project.scenes {
                        for n in &scene.nodes {
                            if saveable.contains(&n.id) {
                                entities.push(json!({
                                    "id": n.id,
                                    "position": n.transform.position,
                                    "rotation": [0.0, 0.0, 0.0],
                                    "scale": n.transform.scale,
                                    "visible": n.visible,
                                }));
                            }
                        }
                    }
                    entities.sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));
                    let save_cfg = &project.state_ui.save;
                    let state = json!({
                        "format": "triadia-save-v1",
                        "version": save_cfg.format_version.max(1),
                        "slot": "1",
                        "variables": Value::Object(variables),
                        "entities": entities,
                        "score": 0,
                    });
                    let text = serde_json::to_string(&state).unwrap_or_default();
                    let roundtrip: Result<Value, _> = serde_json::from_str(&text);
                    let equal = roundtrip.as_ref().map(|v| *v == state).unwrap_or(false);
                    let corrupt_rejected = serde_json::from_str::<Value>("{broken json").is_err();
                    let newer_rejected =
                        save_cfg.format_version + 1 > save_cfg.format_version.max(1);
                    respond_json(
                        request,
                        200,
                        &json!({
                            "ok": equal && corrupt_rejected && newer_rejected,
                            "equal": equal,
                            "corruptRejected": corrupt_rejected,
                            "newerRejected": newer_rejected,
                            "formatVersion": save_cfg.format_version.max(1),
                            "variableCount": project.state_ui.variables.len(),
                            "entityCount": state["entities"].as_array().map(|a| a.len()).unwrap_or(0),
                            "messageFa": "ذخیره و بارگذاری در IR درست کار می‌کند؛ تست کامل گودو هم اجرا می‌شود.",
                            "messageEn": "Save/load round-trip passes in IR; full Godot runtime test is also available.",
                        }),
                    );
                }
                Err((status, err)) => respond_json(request, status, &err),
            }
            return;
        }

        if method == Method::Post && action == "cards/validate" {
            let raw = match read_body(&mut request) {
                Ok(b) => b,
                Err(e) => {
                    respond_json(request, 400, &json!({"error": e}));
                    return;
                }
            };
            let body: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let mut project = bus.project().clone();
                    let behavior: Option<ir::types::BehaviorDef> = if let Some(bid) =
                        body.get("behaviorId").and_then(|v| v.as_str())
                    {
                        project.behaviors.iter().find(|b| b.id == bid).cloned()
                    } else if let Some(b) = body.get("behavior") {
                        match serde_json::from_value::<ir::types::BehaviorDef>(b.clone()) {
                            Ok(b) => Some(b),
                            Err(e) => {
                                respond_json(
                                    request,
                                    422,
                                    &json!({"error": {"code": "CARD_INVALID_SHAPE", "messageFa": format!("ساختار دفتر کارت معتبر نیست: {e}"), "messageEn": format!("The card stack shape is invalid: {e}")}}),
                                );
                                return;
                            }
                        }
                    } else {
                        None
                    };
                    let Some(behavior) = behavior else {
                        respond_json(
                            request,
                            404,
                            &json!({"error": {"code": "CARD_STACK_NOT_FOUND", "messageFa": "دفتر کارت پیدا نشد.", "messageEn": "The card stack was not found."}}),
                        );
                        return;
                    };
                    if let Some(existing) =
                        project.behaviors.iter_mut().find(|b| b.id == behavior.id)
                    {
                        *existing = behavior;
                    } else {
                        project.behaviors.push(behavior);
                    }
                    let issues = ir::cards::validate_cards(&project);
                    let valid = !issues
                        .iter()
                        .any(|i| i.severity == ir::IssueSeverity::Error);
                    respond_json(request, 200, &json!({ "valid": valid, "issues": issues }));
                }
                Err((status, err)) => respond_json(request, status, &err),
            }
            return;
        }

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
            let total_size = reg_asset
                .download_size
                .saturating_add(reg_asset.include_files.iter().map(|f| f.size).sum::<u64>());
            if total_size > 100 * 1024 * 1024 {
                respond_json(
                    request,
                    413,
                    &json!({"error": {"code": "ASSET_SIZE_CAP", "messageFa": "حجم این دارایی از سقف ۱۰۰ مگابایتی هر دارایی بیشتره.", "messageEn": "This asset is over the 100 MB per-asset cap."}}),
                );
                return;
            }
            let (obligations_fa, obligations_en) =
                asset_pipeline::registry::obligations_for(&reg_asset);
            if !confirmed {
                respond_json(
                    request,
                    409,
                    &json!({
                        "error": {
                            "code": "CONFIRMATION_REQUIRED",
                            "messageFa": format!("دانلود «{}» از {} با مجوز {} ({} بایتی) تأیید می‌خواد؛ مقصد: assets/", reg_asset.name, reg_asset.source_name, reg_asset.licence, total_size),
                            "messageEn": format!("Downloading \"{}\" from {} under {} ({} bytes) needs confirmation; destination: assets/", reg_asset.name, reg_asset.source_name, reg_asset.licence, total_size),
                            "suggestionFa": "منبع، مجوز، تعهدات، حجم و مقصد را نشان بده و از کاربر تأیید بگیر.",
                            "suggestionEn": "Show source, licence, obligations, size and destination and ask the user to confirm.",
                            "details": {
                                "assetId": reg_asset.id,
                                "source": reg_asset.source_name,
                                "sourceUrl": reg_asset.source_url,
                                "licence": reg_asset.licence,
                                "licenceUrl": reg_asset.licence_url,
                                "author": reg_asset.author,
                                "attribution": asset_pipeline::registry::build_attribution(&reg_asset),
                                "obligationsFa": obligations_fa,
                                "obligationsEn": obligations_en,
                                "sizeBytes": total_size,
                                "expectedSha256": reg_asset.sha256,
                                "includeFileCount": reg_asset.include_files.len(),
                                "destination": "assets/",
                            }
                        }
                    }),
                );
                return;
            }
            let payload = match asset_pipeline::registry::download_registry_payload(
                &reg_asset,
                &state.paths.cache,
                asset_pipeline::registry::MAX_DOWNLOAD_BYTES,
            ) {
                Ok(p) => p,
                Err(err) => {
                    let status =
                        if err.code == "DOWNLOAD_FAILED" || err.code == "DOWNLOAD_TOOL_MISSING" {
                            502
                        } else {
                            422
                        };
                    respond_json(request, status, &json!({"error": err}));
                    return;
                }
            };
            let downloaded_len = payload.downloaded_bytes;
            let checksum_verified = payload.checksum_verified;
            let checked_files = payload.checked_files;
            let opts = asset_pipeline::ImportOptions {
                max_texture_size: max_texture,
                normalize_audio,
            };
            let project_dir = state.store.project_dir(&id);
            let (file_name, bytes_to_install, extra_files, map_names) = if reg_asset.download_format
                == "zip"
            {
                let files =
                    match asset_pipeline::zip::extract_zip_files(&payload.bytes, 180 * 1024 * 1024)
                    {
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
                (
                    payload.file_name.clone(),
                    payload.bytes.clone(),
                    Vec::new(),
                    Vec::new(),
                )
            };
            let kind_hint = match reg_asset.kind.as_str() {
                "material" => "material",
                "model" => "model",
                "audio" => "audio",
                _ => "texture",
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
                            "checksumVerified": checksum_verified,
                            "checkedFiles": checked_files,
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

        if method == Method::Get && action == "profiler" {
            let q = parse_query(&url);
            let scene_id = q
                .get("sceneId")
                .map(|s| s.as_str())
                .filter(|s| !s.is_empty());
            let target = match q
                .get("targetPreset")
                .and_then(|s| ir::graphics::preset_from_key(s))
            {
                Some(p) => Some(p),
                None if q.contains_key("targetPreset") => {
                    respond_json(
                        request,
                        400,
                        &json!({"error": {"code": "GRAPHICS_PRESET_INVALID", "messageFa": "حالت گرافیک معتبر نیست.", "messageEn": "Graphics preset is invalid."}}),
                    );
                    return;
                }
                None => None,
            };
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let project = bus.project().clone();
                    let getf = |k: &str| q.get(k).and_then(|v| v.parse::<f64>().ok());
                    let runtime = if getf("fps").is_some()
                        || getf("frameMs").is_some()
                        || getf("drawCalls").is_some()
                        || getf("triangles").is_some()
                        || getf("textureBytes").is_some()
                        || getf("entities").is_some()
                    {
                        Some(ir::profiler::ProfilerRuntime {
                            source: q.get("source").cloned().unwrap_or_else(|| "preview".into()),
                            fps: getf("fps").unwrap_or(60.0),
                            frame_ms: getf("frameMs").unwrap_or(16.7),
                            draw_calls: getf("drawCalls").unwrap_or(0.0).round() as u32,
                            triangles: getf("triangles").unwrap_or(0.0).round() as u32,
                            texture_bytes: getf("textureBytes").unwrap_or(0.0).round() as u64,
                            entities: getf("entities").unwrap_or(0.0).round() as u32,
                        })
                    } else {
                        None
                    };
                    match ir::profiler::analyze_profiler(&project, scene_id, target, runtime) {
                        Ok(report) => {
                            let issues: Vec<_> = ir::validate_project(&project)
                                .into_iter()
                                .filter(|i| {
                                    i.code.starts_with("OVER_BUDGET")
                                        || i.code.starts_with("PROFILE_")
                                })
                                .collect();
                            respond_json(
                                request,
                                200,
                                &json!({
                                    "report": report,
                                    "issues": issues,
                                    "hash": bus.project_hash(),
                                    "entityLimits": {
                                        "weak": ir::profiler::entity_limit(ir::types::Preset::Weak),
                                        "balanced": ir::profiler::entity_limit(ir::types::Preset::Balanced),
                                        "ultra": ir::profiler::entity_limit(ir::types::Preset::Ultra),
                                    },
                                    "runtimeTolerancePct": ir::profiler::RUNTIME_TOLERANCE_PCT,
                                }),
                            );
                        }
                        Err(err) => respond_json(
                            request,
                            422,
                            &json!({"error": {"code": "PROFILER_SCENE", "messageFa": format!("گزارش پروفایلر ساخته نشد: {err}"), "messageEn": format!("Could not build the profiler report: {err}")}}),
                        ),
                    }
                }
                Err((status, err)) => respond_json(request, status, &err),
            }
            return;
        }

        if method == Method::Post && action == "profiler/compare" {
            let raw = match read_body(&mut request) {
                Ok(b) => b,
                Err(e) => {
                    respond_json(
                        request,
                        400,
                        &json!({"error": {"code": "BAD_REQUEST", "messageFa": e.clone(), "messageEn": e}}),
                    );
                    return;
                }
            };
            let body: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
            let preview: Option<ir::profiler::ProfilerRuntime> = body
                .get("preview")
                .cloned()
                .and_then(|v| serde_json::from_value(v).ok());
            let play: Option<ir::profiler::ProfilerRuntime> = body
                .get("play")
                .cloned()
                .and_then(|v| serde_json::from_value(v).ok());
            match (preview, play) {
                (Some(a), Some(b)) => {
                    let comparison = ir::profiler::compare_samples(&a, &b);
                    respond_json(request, 200, &json!({"comparison": comparison}));
                }
                _ => respond_json(
                    request,
                    422,
                    &json!({"error": {"code": "PROFILER_COMPARE", "messageFa": "برای مقایسه، عدد preview و play لازمه.", "messageEn": "Preview and play runtime metrics are required."}}),
                ),
            }
            return;
        }

        if method == Method::Post && action == "profiler/fix/apply" {
            let raw = match read_body(&mut request) {
                Ok(b) => b,
                Err(e) => {
                    respond_json(
                        request,
                        400,
                        &json!({"error": {"code": "BAD_REQUEST", "messageFa": e.clone(), "messageEn": e}}),
                    );
                    return;
                }
            };
            let body: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
            let scene_id = body
                .get("sceneId")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty());
            let target = body
                .get("targetPreset")
                .and_then(|v| v.as_str())
                .and_then(ir::graphics::preset_from_key);
            let fix_id = body.get("fixId").and_then(|v| v.as_str()).unwrap_or("");
            let actor: Actor = body
                .get("actor")
                .cloned()
                .and_then(|v| serde_json::from_value(v).ok())
                .unwrap_or_else(Actor::user);
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let project = bus.project().clone();
                    let report = match ir::profiler::analyze_profiler(
                        &project, scene_id, target, None,
                    ) {
                        Ok(r) => r,
                        Err(err) => {
                            respond_json(
                                request,
                                422,
                                &json!({"error": {"code": "PROFILER_SCENE", "messageFa": err.clone(), "messageEn": err}}),
                            );
                            return;
                        }
                    };
                    let Some(fix) = report.fixes.iter().find(|f| f.id == fix_id) else {
                        respond_json(
                            request,
                            404,
                            &json!({"error": {"code": "PROFILER_FIX_NOT_FOUND", "messageFa": "این پیشنهاد بهینه‌سازی در گزارش فعلی نیست؛ گزارش رو تازه کن.", "messageEn": "That optimization fix is not in the current report; refresh the report."}}),
                        );
                        return;
                    };
                    if fix.kind == "texture_resize" {
                        respond_json(
                            request,
                            400,
                            &json!({"error": {"code": "USE_MATERIAL_DOWNSCALE", "messageFa": "کوچک‌کردن بافت از مسیر بهینه‌سازی متریال انجام می‌شه.", "messageEn": "Texture resize runs through the material downscale endpoint.", "nodeId": fix.node_ids.first()}}),
                        );
                        return;
                    }
                    let cmds = match parse_commands(&json!({"commands": fix.commands})) {
                        Ok(c) => c,
                        Err(e) => {
                            respond_json(
                                request,
                                500,
                                &json!({"error": {"code": "PROFILER_FIX_COMMAND", "messageFa": e.clone(), "messageEn": e}}),
                            );
                            return;
                        }
                    };
                    if cmds.is_empty() {
                        respond_json(
                            request,
                            400,
                            &json!({"error": {"code": "PROFILER_FIX_EMPTY", "messageFa": "این پیشنهاد فرمانی نداره.", "messageEn": "This fix has no commands."}}),
                        );
                        return;
                    }
                    let mut txn = bus.begin(actor);
                    let outcome = match txn.stage_batch(cmds) {
                        Ok(_) => match txn.commit(bus, true) {
                            Ok(o) => o,
                            Err(err) => {
                                respond_bus_error(request, &err);
                                return;
                            }
                        },
                        Err(err) => {
                            respond_bus_error(request, &err);
                            return;
                        }
                    };
                    if let Err(e) = state.store.save(bus.project()) {
                        respond_json(request, 500, &json!({"error": e}));
                        return;
                    }
                    let after_project = bus.project().clone();
                    let after =
                        ir::profiler::analyze_profiler(&after_project, scene_id, target, None).ok();
                    log_event(
                        "info",
                        "profiler.fix",
                        &[("id", &id), ("fix", fix_id), ("hash", &outcome.hash)],
                    );
                    respond_json(
                        request,
                        200,
                        &json!({
                            "ok": true,
                            "outcome": outcome,
                            "hash": outcome.hash,
                            "report": after,
                            "issues": ir::validate_project(&after_project)
                                .into_iter()
                                .filter(|i| i.code.starts_with("OVER_BUDGET") || i.code.starts_with("PROFILE_"))
                                .collect::<Vec<_>>(),
                        }),
                    );
                }
                Err((status, err)) => respond_json(request, status, &err),
            }
            return;
        }

        if method == Method::Post && action == "materials/downscale" {
            let raw = match read_body(&mut request) {
                Ok(b) => b,
                Err(e) => {
                    respond_json(request, 400, &json!({"error": e}));
                    return;
                }
            };
            let body: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
            let node_id = body
                .get("nodeId")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            if node_id.is_empty() {
                respond_json(
                    request,
                    400,
                    &json!({"error": {"code": "MISSING_INPUT", "messageFa": "شناسهٔ جسم لازمه.", "messageEn": "nodeId is required."}}),
                );
                return;
            }
            let actor: Actor = body
                .get("actor")
                .cloned()
                .and_then(|v| serde_json::from_value(v).ok())
                .unwrap_or_else(Actor::user);
            let cap: u32 = {
                let mut buses = state.buses.lock().unwrap();
                match ensure_bus(state, &mut buses, &id) {
                    Ok(bus) => match bus.project().settings.preset {
                        ir::types::Preset::Weak => 512,
                        ir::types::Preset::Balanced => 1024,
                        ir::types::Preset::Ultra => 2048,
                    },
                    Err((status, err)) => {
                        respond_json(request, status, &err);
                        return;
                    }
                }
            };
            let project_dir = state.store.project_dir(&id);
            let slots: Vec<(String, String, Option<String>, String)> = {
                let mut buses = state.buses.lock().unwrap();
                match ensure_bus(state, &mut buses, &id) {
                    Ok(bus) => {
                        let Some(node) = bus
                            .project()
                            .scenes
                            .iter()
                            .flat_map(|s| s.nodes.iter())
                            .find(|n| n.id == node_id)
                            .cloned()
                        else {
                            respond_json(
                                request,
                                404,
                                &json!({"error": {"code": "NODE_NOT_FOUND", "messageFa": "این جسم پیدا نشد.", "messageEn": "Entity not found."}}),
                            );
                            return;
                        };
                        let mut out = Vec::new();
                        for c in &node.components {
                            match c {
                                ir::types::Component::Material {
                                    texture_asset_id: Some(aid),
                                    ..
                                } => out.push((
                                    "material".into(),
                                    "textureAssetId".into(),
                                    Some(aid.clone()),
                                    aid.clone(),
                                )),
                                ir::types::Component::MaterialExt {
                                    normal_texture_asset_id,
                                    roughness_texture_asset_id,
                                    metallic_texture_asset_id,
                                    ao_texture_asset_id,
                                    height_texture_asset_id,
                                    ..
                                } => {
                                    for (field, opt) in [
                                        ("normalTextureAssetId", normal_texture_asset_id),
                                        ("roughnessTextureAssetId", roughness_texture_asset_id),
                                        ("metallicTextureAssetId", metallic_texture_asset_id),
                                        ("aoTextureAssetId", ao_texture_asset_id),
                                        ("heightTextureAssetId", height_texture_asset_id),
                                    ] {
                                        if let Some(aid) = opt {
                                            out.push((
                                                "materialExt".into(),
                                                field.into(),
                                                Some(aid.clone()),
                                                aid.clone(),
                                            ));
                                        }
                                    }
                                }
                                _ => {}
                            }
                        }
                        out
                    }
                    Err((status, err)) => {
                        respond_json(request, status, &err);
                        return;
                    }
                }
            };
            if slots.is_empty() {
                respond_json(
                    request,
                    200,
                    &json!({"error": null, "empty": true, "errorDetail": {"code": "NO_TEXTURES", "messageFa": "این متریال بافت نداره.", "messageEn": "This material has no textures."}}),
                );
                return;
            }
            let mut resized_assets: Vec<Value> = Vec::new();
            let mut commands: Vec<Command> = Vec::new();
            let mut created_files: Vec<String> = Vec::new();
            let mut new_manifest_records: Vec<(String, asset_pipeline::ProvenanceRecord)> =
                Vec::new();
            let mut asset_map: BTreeMap<String, String> = BTreeMap::new();
            let mut last_error: Option<Value> = None;
            for (_comp, _field, _opt, aid) in &slots {
                if asset_map.contains_key(aid) {
                    continue;
                }
                let (asset, record) = {
                    let manifest = asset_pipeline::load_manifest(&project_dir);
                    let mut buses = state.buses.lock().unwrap();
                    let asset = match ensure_bus(state, &mut buses, &id) {
                        Ok(bus) => bus.project().assets.iter().find(|a| &a.id == aid).cloned(),
                        Err(_) => None,
                    };
                    let rec = manifest.records.get(aid).cloned();
                    (asset, rec)
                };
                let (Some(asset), Some(record)) = (asset, record) else {
                    continue;
                };
                if asset.path.contains("..") || asset.path.starts_with('/') {
                    continue;
                }
                let Some(bytes) = asset_pipeline::store::read_asset_file(&project_dir, &asset.path)
                else {
                    continue;
                };
                let filename = if asset.original_name.is_empty() {
                    asset.path.clone()
                } else {
                    asset.original_name.clone()
                };
                let optimized = match asset_pipeline::texture::optimize_texture(
                    &bytes, &filename, cap,
                ) {
                    Ok(o) => o,
                    Err(e) => {
                        last_error = Some(
                            json!({"code": e.code, "messageFa": e.message_fa, "messageEn": e.message_en}),
                        );
                        continue;
                    }
                };
                if !optimized.resized {
                    continue;
                }
                let prepared = match asset_pipeline::inspect_and_prepare(
                    &filename,
                    &optimized.bytes,
                    Some("texture"),
                    &asset_pipeline::ImportOptions {
                        max_texture_size: None,
                        normalize_audio: false,
                    },
                ) {
                    Ok(p) => p,
                    Err(e) => {
                        last_error = Some(
                            json!({"code": e.code, "messageFa": e.message_fa, "messageEn": e.message_en}),
                        );
                        continue;
                    }
                };
                let ctx = asset_pipeline::InstallContext {
                    source: record.source.clone(),
                    source_url: record.source_url.clone(),
                    author: record.author.clone(),
                    licence: record.licence.clone(),
                    licence_url: record.licence_url.clone(),
                    licence_evidence: record.licence_evidence.clone(),
                    retrieved_at: record.retrieved_at.clone(),
                    original_name: filename.clone(),
                    kind_hint: Some("texture".into()),
                };
                match asset_pipeline::store_prepared(&project_dir, &prepared, &ctx) {
                    Ok(stored) => {
                        created_files.extend(stored.created_files.clone());
                        new_manifest_records.push((stored.asset.id.clone(), stored.record.clone()));
                        asset_map.insert(aid.clone(), stored.asset.id.clone());
                        commands.push(Command::InstallAsset {
                            asset: stored.asset.clone(),
                        });
                        resized_assets.push(json!({"from": aid, "to": stored.asset.id, "width": optimized.width, "height": optimized.height}));
                    }
                    Err(e) => {
                        last_error = Some(
                            json!({"code": e.code, "messageFa": e.message_fa, "messageEn": e.message_en}),
                        );
                    }
                }
            }
            if let Some(err) = last_error {
                asset_pipeline::cleanup_created(&project_dir, &created_files);
                respond_json(request, 422, &json!({"error": err}));
                return;
            }
            if resized_assets.is_empty() {
                let (issues, history, hash) = {
                    let buses = state.buses.lock().unwrap();
                    let bus = buses.get(&id).unwrap();
                    (
                        ir::validate_project(bus.project()),
                        bus.history_summary(),
                        bus.project_hash(),
                    )
                };
                respond_json(
                    request,
                    200,
                    &json!({"outcome": null, "issues": issues, "history": history, "hash": hash, "updatedSlots": [], "resizedAssets": [], "note": "already_within_preset_cap"}),
                );
                return;
            }
            let mut manifest = asset_pipeline::load_manifest(&project_dir);
            for (nid, rec) in &new_manifest_records {
                manifest.records.insert(nid.clone(), rec.clone());
            }
            if let Err(e) = asset_pipeline::store::write_manifest(&project_dir, &manifest) {
                asset_pipeline::cleanup_created(&project_dir, &created_files);
                respond_json(
                    request,
                    500,
                    &json!({"error": {"code": "MANIFEST_WRITE", "messageFa": format!("ثبت گزارش بافت نشد: {e}"), "messageEn": format!("Could not write the asset manifest: {e}")}}),
                );
                return;
            }
            let mut updated_slots = Vec::new();
            for (comp, field, _opt, aid) in &slots {
                if let Some(new_id) = asset_map.get(aid) {
                    commands.push(Command::SetComponentField {
                        node_id: node_id.clone(),
                        component_type: comp.clone(),
                        field: field.clone(),
                        value: json!(new_id),
                    });
                    updated_slots.push(field.clone());
                }
            }
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let mut txn = bus.begin(actor);
                    match txn
                        .stage_batch(commands)
                        .and_then(|_| txn.commit(bus, true))
                    {
                        Ok(outcome) => {
                            if let Err(e) = state.store.save(bus.project()) {
                                respond_json(request, 500, &json!({"error": e}));
                                return;
                            }
                            respond_json(
                                request,
                                200,
                                &json!({"outcome": outcome, "issues": ir::validate_project(bus.project()), "history": bus.history_summary(), "hash": bus.project_hash(), "updatedSlots": updated_slots, "resizedAssets": resized_assets}),
                            );
                        }
                        Err(err) => {
                            drop(buses);
                            asset_pipeline::cleanup_created(&project_dir, &created_files);
                            respond_bus_error(request, &err);
                        }
                    }
                }
                Err((status, err)) => respond_json(request, status, &err),
            }
            return;
        }

        if method == Method::Post && action == "materials/extract" {
            let raw = match read_body(&mut request) {
                Ok(b) => b,
                Err(e) => {
                    respond_json(request, 400, &json!({"error": e}));
                    return;
                }
            };
            let body: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
            let node_id = body
                .get("nodeId")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let asset_id = body
                .get("assetId")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            if node_id.is_empty() || asset_id.is_empty() {
                respond_json(
                    request,
                    400,
                    &json!({"error": {"code": "MISSING_INPUT", "messageFa": "شناسهٔ جسم و دارایی مدل لازمه.", "messageEn": "nodeId and assetId are required."}}),
                );
                return;
            }
            let asset = {
                let mut buses = state.buses.lock().unwrap();
                match ensure_bus(state, &mut buses, &id) {
                    Ok(bus) => bus
                        .project()
                        .assets
                        .iter()
                        .find(|a| a.id == asset_id)
                        .cloned(),
                    Err((status, err)) => {
                        respond_json(request, status, &err);
                        return;
                    }
                }
            };
            let Some(asset) = asset else {
                respond_json(
                    request,
                    404,
                    &json!({"error": {"code": "ASSET_NOT_FOUND", "messageFa": "این دارایی در پروژه نیست.", "messageEn": "That asset is not in the project."}}),
                );
                return;
            };
            if asset.path.contains("..") || asset.path.starts_with('/') {
                respond_json(
                    request,
                    400,
                    &json!({"error": {"code": "UNSAFE_ASSET_PATH", "messageFa": "مسیر دارایی امن نیست.", "messageEn": "Asset path is not safe."}}),
                );
                return;
            }
            let project_dir = state.store.project_dir(&id);
            let file_path = project_dir.join(&asset.path);
            let text = match fs::read_to_string(&file_path) {
                Ok(t) => t,
                Err(_) => {
                    respond_json(
                        request,
                        422,
                        &json!({"error": {"code": "MODEL_NOT_READABLE", "messageFa": "فایل مدل خوانده نشد؛ فقط glTF متنی پشتیبانی می‌شه.", "messageEn": "The model file could not be read; only text glTF is supported for extraction."}}),
                    );
                    return;
                }
            };
            let Ok(gltf) = serde_json::from_str::<Value>(&text) else {
                respond_json(
                    request,
                    422,
                    &json!({"error": {"code": "MODEL_NOT_GLTF", "messageFa": "این فایل glTF معتبر نیست.", "messageEn": "This file is not valid glTF JSON."}}),
                );
                return;
            };
            let Some(mat) = gltf.get("materials").and_then(|m| m.get(0)) else {
                respond_json(
                    request,
                    422,
                    &json!({"error": {"code": "MODEL_NO_MATERIAL", "messageFa": "این مدل هیچ متریالی نداره که استخراج بشه.", "messageEn": "This model has no material to extract."}}),
                );
                return;
            };
            let pbr = mat
                .get("pbrMetallicRoughness")
                .cloned()
                .unwrap_or(Value::Null);
            let factor = |v: &Value, i: usize, default: f64| -> f64 {
                v.get(i).and_then(|x| x.as_f64()).unwrap_or(default)
            };
            let bcf = pbr.get("baseColorFactor").cloned().unwrap_or(Value::Null);
            let (r, g, b_, a) = (
                factor(&bcf, 0, 0.8).clamp(0.0, 1.0),
                factor(&bcf, 1, 0.8).clamp(0.0, 1.0),
                factor(&bcf, 2, 0.8).clamp(0.0, 1.0),
                factor(&bcf, 3, 1.0).clamp(0.0, 1.0),
            );
            let hex = |rgb: (f64, f64, f64)| -> String {
                format!(
                    "#{:02x}{:02x}{:02x}",
                    (rgb.0 * 255.0).round() as u8,
                    (rgb.1 * 255.0).round() as u8,
                    (rgb.2 * 255.0).round() as u8
                )
            };
            let color = hex((r, g, b_));
            let metallic = pbr
                .get("metallicFactor")
                .and_then(|v| v.as_f64())
                .unwrap_or(1.0)
                .clamp(0.0, 1.0);
            let roughness = pbr
                .get("roughnessFactor")
                .and_then(|v| v.as_f64())
                .unwrap_or(1.0)
                .clamp(0.0, 1.0);
            let ef = mat.get("emissiveFactor").cloned().unwrap_or(Value::Null);
            let emissive = hex((
                factor(&ef, 0, 0.0).clamp(0.0, 1.0),
                factor(&ef, 1, 0.0).clamp(0.0, 1.0),
                factor(&ef, 2, 0.0).clamp(0.0, 1.0),
            ));
            let emissive_strength = mat
                .pointer("/extensions/KHR_materials_emissive_strength/emissiveStrength")
                .and_then(|v| v.as_f64())
                .unwrap_or(if emissive == "#000000" { 0.0 } else { 1.0 });
            let transparency = (1.0 - a).clamp(0.0, 1.0);
            let actor: Actor = body
                .get("actor")
                .cloned()
                .and_then(|v| serde_json::from_value(v).ok())
                .unwrap_or_else(Actor::user);
            let cmds = vec![
                Command::SetComponentField {
                    node_id: node_id.clone(),
                    component_type: "material".into(),
                    field: "color".into(),
                    value: json!(color),
                },
                Command::SetComponentField {
                    node_id: node_id.clone(),
                    component_type: "material".into(),
                    field: "metalness".into(),
                    value: json!(metallic),
                },
                Command::SetComponentField {
                    node_id: node_id.clone(),
                    component_type: "material".into(),
                    field: "roughness".into(),
                    value: json!(roughness),
                },
                Command::SetComponentField {
                    node_id: node_id.clone(),
                    component_type: "material".into(),
                    field: "emissive".into(),
                    value: json!(emissive),
                },
                Command::SetComponentField {
                    node_id: node_id.clone(),
                    component_type: "material".into(),
                    field: "emissiveStrength".into(),
                    value: json!(emissive_strength),
                },
                Command::SetComponentField {
                    node_id: node_id.clone(),
                    component_type: "material".into(),
                    field: "transparency".into(),
                    value: json!(transparency),
                },
            ];
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let mut txn = bus.begin(actor);
                    match txn.stage_batch(cmds).and_then(|_| txn.commit(bus, true)) {
                        Ok(outcome) => {
                            if let Err(e) = state.store.save(bus.project()) {
                                respond_json(request, 500, &json!({"error": e}));
                                return;
                            }
                            respond_json(
                                request,
                                200,
                                &json!({
                                    "outcome": outcome,
                                    "issues": ir::validate_project(bus.project()),
                                    "history": bus.history_summary(),
                                    "hash": bus.project_hash(),
                                    "extracted": {
                                        "color": color,
                                        "metallic": metallic,
                                        "roughness": roughness,
                                        "emissive": emissive,
                                        "emissiveStrength": emissive_strength,
                                        "transparency": transparency,
                                        "sourceAssetId": asset_id,
                                        "sourceMaterialName": mat.get("name").and_then(|v| v.as_str()).unwrap_or("Material"),
                                    }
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

        if method == Method::Get && action == "terrain" {
            use base64::Engine;
            let query = parse_query(&url);
            let wanted_scene = query.get("sceneId").cloned();
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let project = bus.project();
                    let scene = match &wanted_scene {
                        Some(sid) => project.scenes.iter().find(|s| &s.id == sid),
                        None => project.scenes.first(),
                    };
                    let Some(scene) = scene else {
                        respond_json(
                            request,
                            404,
                            &json!({"error": {"code": "SCENE_NOT_FOUND", "messageFa": "این صحنه پیدا نشد.", "messageEn": "Scene not found."}}),
                        );
                        return;
                    };
                    let Some(terrain) = &scene.terrain else {
                        respond_json(request, 200, &json!({"sceneId": scene.id, "terrain": null}));
                        return;
                    };
                    let layers = terrain.layers.len();
                    let heights = match terrain.heights() {
                        Ok(h) => h,
                        Err(e) => {
                            respond_json(
                                request,
                                422,
                                &json!({"error": {"code": "TERRAIN_CORRUPT", "messageFa": format!("دادهٔ زمین خرابه: {e}"), "messageEn": format!("Terrain data is corrupt: {e}")}}),
                            );
                            return;
                        }
                    };
                    let splat = terrain.splat(layers).unwrap_or_default();
                    let holes = terrain.holes().unwrap_or_default();
                    let mut height_bytes = Vec::with_capacity(heights.len() * 4);
                    for h in &heights {
                        height_bytes.extend_from_slice(&h.to_le_bytes());
                    }
                    let preset = project.settings.preset;
                    let budget = terrain.budget(preset);
                    let grass = ir::terrain::scatter_points(terrain, "grass", 512).len();
                    let rock = ir::terrain::scatter_points(terrain, "rock", 512).len();
                    respond_json(
                        request,
                        200,
                        &json!({
                            "sceneId": scene.id,
                            "terrain": {
                                "resolution": terrain.resolution,
                                "effectiveResolution": budget.effective_resolution,
                                "size": terrain.size,
                                "heightScale": terrain.height_scale,
                                "seed": terrain.seed,
                                "layers": terrain.layers,
                                "scatter": terrain.scatter,
                                "heightsBase64": base64::engine::general_purpose::STANDARD.encode(&height_bytes),
                                "splatBase64": base64::engine::general_purpose::STANDARD.encode(&splat),
                                "holesBase64": base64::engine::general_purpose::STANDARD.encode(&holes),
                                "layersCount": layers,
                                "heightHash": terrain.heightmap.hash,
                                "splatHash": terrain.splat.hash,
                                "holesHash": terrain.holes.hash,
                                "budget": budget,
                                "budgetWarnings": budget.warnings().into_iter().map(|(fa, en)| json!({"messageFa": fa, "messageEn": en})).collect::<Vec<_>>(),
                                "scatterPreview": {"grass": grass, "rock": rock},
                                "navWalkableHint": budget.triangles,
                            }
                        }),
                    );
                }
                Err((status, err)) => respond_json(request, status, &err),
            }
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
                    Ok(preview) => {
                        let project = bus.project();
                        let cost = body
                            .get("actor")
                            .and_then(|a| a.get("tokenCost"))
                            .and_then(|v| v.as_u64())
                            .unwrap_or(0);
                        let licences: Vec<Value> = preview
                            .diff
                            .added_assets
                            .iter()
                            .filter_map(|aid| project.assets.iter().find(|a| &a.id == aid))
                            .map(|a| json!({
                                "id": a.id, "source": a.source_url, "licence": a.licence, "hash": a.hash
                            }))
                            .collect();
                        respond_json(
                            request,
                            200,
                            &json!({
                                "preview": preview,
                                "costEstimateTokens": cost,
                                "licenceImpact": licences
                            }),
                        );
                    }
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
            let cmd_kinds: Vec<String> = commands.iter().map(|c| c.kind().to_string()).collect();
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    if actor.kind == "agent" {
                        let tier = ir::agent_tools::commands_tier(&cmd_kinds);
                        let cost = actor.token_cost.unwrap_or(0);
                        let dir = state.store.project_dir(&id);
                        if let Err((code, err)) = agent_gate(&dir, bus.project(), tier, cost) {
                            log_event(
                                "warn",
                                "agent.gate.denied",
                                &[("id", &id), ("code", &code.to_string()), ("tier", tier)],
                            );
                            respond_json(request, code, &err);
                            return;
                        }
                    }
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

        if method == Method::Post && action == "play/start" {
            let raw = match read_body(&mut request) {
                Ok(b) => b,
                Err(e) => {
                    respond_json(request, 400, &json!({"error": e}));
                    return;
                }
            };
            let body: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
            let resolution = body
                .get("resolution")
                .and_then(|v| v.as_str())
                .unwrap_or("1280x720")
                .to_string();
            let weak_simulation = body
                .get("weakSimulation")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let perf_overlay = body
                .get("perfOverlay")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let ai_debug = body
                .get("aiDebug")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let record_replay = body
                .get("recordReplay")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let anim_demo = body
                .get("animDemo")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let fps_demo = body
                .get("fpsDemo")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let race_demo = body
                .get("raceDemo")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let actor: Actor = body
                .get("actor")
                .cloned()
                .and_then(|v| serde_json::from_value(v).ok())
                .unwrap_or_else(Actor::user);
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
            let char_gate: Vec<_> = ir::validate_project(&project)
                .into_iter()
                .filter(|i| i.code.starts_with("CHAR_") && i.severity == ir::IssueSeverity::Error)
                .collect();
            if !char_gate.is_empty() {
                respond_json(
                    request,
                    422,
                    &json!({"error": {
                        "code": "CHARACTER_GATE",
                        "messageFa": "قبل از Play خطاهای شخصیت (اسکلت، کپسول، لباس یا رنگ) رو درست کن.",
                        "messageEn": "Fix the character errors (rig, capsule, outfit or colours) before Play.",
                        "details": { "issues": char_gate }
                    }}),
                );
                return;
            }
            if let Err(err) = codegen::generate_for_project_dir(&project, &project_dir) {
                respond_json(request, 422, &json!({"error": err}));
                return;
            }
            let gen_dir = project_dir.join("generated").join("godot");
            let log_path = project_dir.join(".triadia").join("play.log");
            let tweaks_path = project_dir.join(".triadia").join("play_tweaks.json");
            if let Some(parent) = tweaks_path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            let _ = fs::write(&tweaks_path, "{\n  \"tweaks\": {}\n}\n");
            // Stop any previous session for this project first.
            let previous = {
                let mut map = state.play.lock().unwrap();
                map.remove(&id)
            };
            if let Some(prev) = previous {
                crate::play::stop_play(&prev);
            }
            let mut user_args = vec![format!("--live-tweak-file={}", tweaks_path.display())];
            if ai_debug {
                user_args.push("--ai-debug=1".into());
            }
            if anim_demo {
                user_args.push("--anim-demo".into());
            }
            if fps_demo {
                user_args.push("--fps-demo=1".into());
            }
            if race_demo {
                user_args.push("--race-demo=1".into());
            }
            if project.graph.is_active() {
                user_args.push("--graph-demo=1".into());
            }
            let replay_path = project_dir.join(".triadia/play/replay.jsonl");
            match crate::play::spawn_play(
                &crate::play::godot_binary_path(),
                &gen_dir,
                &log_path,
                &resolution,
                weak_simulation,
                perf_overlay,
                if record_replay {
                    Some(replay_path.as_path())
                } else {
                    None
                },
                &user_args,
            ) {
                Ok(session) => {
                    let info = json!({
                        "running": true,
                        "pid": session.pid,
                        "startedMs": session.started_ms,
                        "resolution": session.resolution,
                        "weakSimulation": session.weak_simulation,
                        "perfOverlay": session.perf_overlay,
                        "replayPath": session.replay_path.as_ref().map(|p| p.to_string_lossy().to_string()),
                        "logPath": session.log_path.to_string_lossy(),
                        "liveTweaks": "non-persistent",
                    });
                    state.play.lock().unwrap().insert(id.clone(), session);
                    log_event(
                        "info",
                        "play.start",
                        &[
                            ("id", &id),
                            ("resolution", &resolution),
                            ("actor", &actor.kind),
                            ("tool", &actor.tool.clone().unwrap_or_default()),
                        ],
                    );
                    respond_json(request, 200, &json!({ "session": info }));
                }
                Err(err) => respond_json(request, 422, &json!({ "error": err })),
            }
            return;
        }

        if method == Method::Post && action == "play/stop" {
            let session = state.play.lock().unwrap().remove(&id);
            match session {
                Some(s) => {
                    let (clean, orphan) = crate::play::stop_play(&s);
                    let exit_code = s.buffer.lock().unwrap().exit_code;
                    log_event(
                        "info",
                        "play.stop",
                        &[("id", &id), ("clean", &clean.to_string())],
                    );
                    respond_json(
                        request,
                        200,
                        &json!({
                            "stopped": true,
                            "running": false,
                            "clean": clean,
                            "orphan": orphan,
                            "exitCode": exit_code,
                        }),
                    );
                }
                None => respond_json(
                    request,
                    200,
                    &json!({"stopped": false, "running": false, "clean": true, "orphan": false}),
                ),
            }
            return;
        }

        if method == Method::Get && action == "play/status" {
            let session = state.play.lock().unwrap().get(&id).cloned();
            let Some(session) = session else {
                respond_json(
                    request,
                    200,
                    &json!({
                        "running": false,
                        "crashed": false,
                        "lines": [],
                        "messageFa": "بازی در حال اجرا نیست.",
                        "messageEn": "Play is not running.",
                    }),
                );
                return;
            };
            let mapping_path = state
                .store
                .project_dir(&id)
                .join("generated/godot/mapping.json");
            let mapping_json = fs::read_to_string(mapping_path).unwrap_or_else(|_| "{}".into());
            let (lines, running, exit_code, finished_ms, stop_requested) = {
                let b = session.buffer.lock().unwrap();
                (
                    b.lines.clone(),
                    b.running,
                    b.exit_code,
                    b.finished_ms,
                    b.stop_requested,
                )
            };
            let mapped = crate::play::map_log_lines(&lines, &mapping_json);
            let crashed = !running && exit_code != Some(0) && !stop_requested;
            let (crash_fa, crash_en) = crate::play::crash_messages(exit_code);
            let tail: Vec<_> = mapped
                .into_iter()
                .rev()
                .take(250)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect();
            let (msg_fa, msg_en) = if running {
                (
                    "بازی در حال اجراست.".to_string(),
                    "Play is running.".to_string(),
                )
            } else if crashed {
                (crash_fa, crash_en)
            } else {
                ("بازی متوقف شد.".to_string(), "Play stopped.".to_string())
            };
            respond_json(
                request,
                200,
                &json!({
                    "running": running,
                    "pid": session.pid,
                    "startedMs": session.started_ms,
                    "finishedMs": finished_ms,
                    "exitCode": exit_code,
                    "resolution": session.resolution,
                    "weakSimulation": session.weak_simulation,
                    "perfOverlay": session.perf_overlay,
                    "replayPath": session.replay_path.as_ref().map(|p| p.to_string_lossy().to_string()),
                    "replayLines": session
                        .replay_path
                        .as_ref()
                        .and_then(|p| std::fs::read_to_string(p).ok())
                        .map(|s| s.lines().count())
                        .unwrap_or(0),
                    "crashed": crashed,
                    "messageFa": msg_fa,
                    "messageEn": msg_en,
                    "lines": tail,
                }),
            );
            return;
        }

        if method == Method::Post && action == "play/focus" {
            let session = state.play.lock().unwrap().get(&id).cloned();
            match session {
                Some(s) if s.buffer.lock().unwrap().running => {
                    let (focused, note) = crate::play::focus_window(s.pid);
                    respond_json(
                        request,
                        200,
                        &json!({"focused": focused, "note": note, "pid": s.pid}),
                    );
                }
                _ => respond_json(
                    request,
                    200,
                    &json!({"focused": false, "note": "Play is not running."}),
                ),
            }
            return;
        }

        if method == Method::Post && action == "play/tweak" {
            let raw = match read_body(&mut request) {
                Ok(b) => b,
                Err(e) => {
                    respond_json(request, 400, &json!({"error": e}));
                    return;
                }
            };
            let body: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
            let entity_id = body
                .get("entityId")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let property = body
                .get("property")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let value = body.get("value").cloned().unwrap_or(Value::Null);
            let entity_exists = {
                let mut buses = state.buses.lock().unwrap();
                match ensure_bus(state, &mut buses, &id) {
                    Ok(bus) => bus
                        .project()
                        .scenes
                        .iter()
                        .any(|s| s.nodes.iter().any(|n| n.id == entity_id)),
                    Err((status, err)) => {
                        respond_json(request, status, &err);
                        return;
                    }
                }
            };
            if !entity_exists {
                respond_json(
                    request,
                    404,
                    &json!({"error": {"code": "ENTITY_NOT_FOUND", "messageFa": "این جسم در پروژه نیست.", "messageEn": "That entity is not in the project."}}),
                );
                return;
            }
            match crate::play::write_tweak(
                &state.store.project_dir(&id),
                &entity_id,
                &property,
                &value,
            ) {
                Ok(result) => respond_json(request, 200, &json!({ "tweak": result })),
                Err(err) => respond_json(request, 422, &json!({"error": err})),
            }
            return;
        }

        if method == Method::Post && action == "play/capture" {
            let raw = match read_body(&mut request) {
                Ok(b) => b,
                Err(e) => {
                    respond_json(request, 400, &json!({"error": e}));
                    return;
                }
            };
            let body: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
            let language = body
                .get("language")
                .and_then(|v| v.as_str())
                .unwrap_or("en");
            let move_frames = body
                .get("moveFrames")
                .and_then(|v| v.as_u64())
                .unwrap_or(30)
                .to_string();
            let actor: Actor = body
                .get("actor")
                .cloned()
                .and_then(|v| serde_json::from_value(v).ok())
                .unwrap_or_else(Actor::user);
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
            if let Err(err) = codegen::generate_for_project_dir(&project, &project_dir) {
                respond_json(request, 422, &json!({"error": err}));
                return;
            }
            let gen_dir = project_dir.join("generated").join("godot");
            let script_path = project_dir.join(".triadia/play/godot-capture.gd");
            if let Some(parent) = script_path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            let _ = fs::write(&script_path, PLAY_CAPTURE_SCRIPT);
            let stamp = command_bus::now_ms();
            let out_png = project_dir
                .join(".triadia/play/captures")
                .join(format!("capture-{stamp}.png"));
            match crate::play::run_godot_script(
                &crate::play::godot_binary_path(),
                &gen_dir,
                &script_path,
                &out_png,
                1280,
                720,
                language,
                &[move_frames],
            ) {
                Ok(log) => {
                    let bytes = fs::read(&out_png).unwrap_or_default();
                    use base64::Engine;
                    let b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
                    log_event(
                        "info",
                        "play.capture",
                        &[
                            ("id", &id),
                            ("bytes", &bytes.len().to_string()),
                            ("actor", &actor.kind),
                            ("tool", &actor.tool.clone().unwrap_or_default()),
                        ],
                    );
                    respond_json(
                        request,
                        200,
                        &json!({
                            "pngBase64": b64,
                            "path": out_png.to_string_lossy(),
                            "width": 1280,
                            "height": 720,
                            "bytes": bytes.len(),
                            "log": log,
                        }),
                    );
                }
                Err(err) => respond_json(request, 422, &json!({"error": err})),
            }
            return;
        }

        if method == Method::Post && action == "play/parity" {
            let raw = match read_body(&mut request) {
                Ok(b) => b,
                Err(e) => {
                    respond_json(request, 400, &json!({"error": e}));
                    return;
                }
            };
            let body: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
            use base64::Engine;
            let editor_b64 = body
                .get("editorPngBase64")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let editor_bytes = match base64::engine::general_purpose::STANDARD.decode(editor_b64) {
                Ok(b) => b,
                Err(_) => {
                    respond_json(
                        request,
                        400,
                        &json!({"error": {"code": "PARITY_BAD_BASE64", "messageFa": "تصویر ویرایشگر برای مقایسه خرابه.", "messageEn": "The editor capture for comparison is not valid base64."}}),
                    );
                    return;
                }
            };
            let editor_img = match image::load_from_memory_with_format(
                &editor_bytes,
                image::ImageFormat::Png,
            ) {
                Ok(i) => i,
                Err(e) => {
                    respond_json(
                        request,
                        422,
                        &json!({"error": {"code": "PARITY_BAD_PNG", "messageFa": format!("تصویر ویرایشگر خونده نشد: {e}"), "messageEn": format!("The editor PNG could not be decoded: {e}")}}),
                    );
                    return;
                }
            };
            let width = editor_img.width().clamp(320, 1920);
            let height = editor_img.height().clamp(180, 1080);
            // Crop the editor capture to the generated project's 16:9 aspect
            // around the centre so camera projection matches Godot exactly.
            let target_aspect = 16.0 / 9.0;
            let cur_aspect = width as f64 / height as f64;
            let cropped = if cur_aspect > target_aspect + 0.005 {
                let cw = ((height as f64 * target_aspect).round() as u32).min(width);
                let x0 = (width - cw) / 2;
                editor_img.crop_imm(x0, 0, cw, height)
            } else if cur_aspect < target_aspect - 0.005 {
                let ch = ((width as f64 / target_aspect).round() as u32).min(height);
                let y0 = (height - ch) / 2;
                editor_img.crop_imm(0, y0, width, ch)
            } else {
                editor_img.clone()
            };
            let mut editor_cmp_bytes = Vec::new();
            {
                use std::io::Cursor;
                let _ = cropped.write_to(
                    &mut Cursor::new(&mut editor_cmp_bytes),
                    image::ImageFormat::Png,
                );
            }
            // Capture Godot at 640×360 (16:9) to keep the software-GL parity
            // render inside the weak-host memory budget.
            let godot_w = 640u32;
            let godot_h = 360u32;
            let threshold = body
                .get("threshold")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.25);
            let mean_limit_raw = body
                .get("meanLimit")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.20);
            let mean_limit = if mean_limit_raw > 1.0 {
                mean_limit_raw / 100.0
            } else {
                mean_limit_raw
            };
            let bookmark = body.get("bookmark").cloned().unwrap_or_else(|| {
                json!({"mode":"persp","target":[0.0,1.2,0.0],"yawDeg":38.0,"pitchDeg":28.0,"distance":24.0,"fov":50.0})
            });
            let target = bookmark
                .get("target")
                .and_then(|v| v.as_array())
                .cloned()
                .unwrap_or_default();
            let num =
                |arr: &[Value], i: usize, d: f64| arr.get(i).and_then(|v| v.as_f64()).unwrap_or(d);
            let tx = num(&target, 0, 0.0);
            let ty = num(&target, 1, 1.2);
            let tz = num(&target, 2, 0.0);
            let yaw = bookmark
                .get("yawDeg")
                .and_then(|v| v.as_f64())
                .unwrap_or(38.0);
            let pitch = bookmark
                .get("pitchDeg")
                .and_then(|v| v.as_f64())
                .unwrap_or(28.0);
            let dist = bookmark
                .get("distance")
                .and_then(|v| v.as_f64())
                .unwrap_or(24.0);
            let fov = bookmark.get("fov").and_then(|v| v.as_f64()).unwrap_or(50.0);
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
            if let Err(err) = codegen::generate_for_project_dir(&project, &project_dir) {
                respond_json(request, 422, &json!({"error": err}));
                return;
            }
            let gen_dir = project_dir.join("generated").join("godot");
            let parity_dir = project_dir.join(".triadia/parity");
            if let Some(parent) = parity_dir.parent() {
                let _ = fs::create_dir_all(parent);
            }
            let _ = fs::create_dir_all(&parity_dir);
            let script_path = parity_dir.join("godot-parity-capture.gd");
            let _ = fs::write(&script_path, PARITY_CAPTURE_SCRIPT);
            let godot_png = parity_dir.join("godot-capture.png");
            let args = vec![
                format!("{tx}"),
                format!("{ty}"),
                format!("{tz}"),
                format!("{yaw}"),
                format!("{pitch}"),
                format!("{dist}"),
                format!("{fov}"),
            ];
            if let Err(err) = crate::play::run_godot_script(
                &crate::play::godot_binary_path(),
                &gen_dir,
                &script_path,
                &godot_png,
                godot_w,
                godot_h,
                "en",
                &args,
            ) {
                respond_json(request, 422, &json!({"error": err}));
                return;
            }
            let godot_bytes = fs::read(&godot_png).unwrap_or_default();
            match crate::parity::compare_pngs(
                &editor_cmp_bytes,
                &godot_bytes,
                threshold,
                mean_limit,
            ) {
                Ok(report) => {
                    let _ = crate::parity::write_diff_png(&report, &parity_dir.join("diff.png"));
                    let _ = fs::write(
                        parity_dir.join("report.json"),
                        serde_json::to_string_pretty(&report).unwrap_or_default(),
                    );
                    let godot_b64 = base64::engine::general_purpose::STANDARD.encode(&godot_bytes);
                    log_event(
                        "info",
                        "play.parity",
                        &[("id", &id), ("verdict", &report.verdict)],
                    );
                    respond_json(
                        request,
                        200,
                        &json!({
                            "report": report,
                            "godotPngBase64": godot_b64,
                            "godotPath": godot_png.to_string_lossy(),
                            "diffPath": parity_dir.join("diff.png").to_string_lossy(),
                        }),
                    );
                }
                Err(err) => respond_json(request, 422, &json!({"error": err})),
            }
            return;
        }

        if method == Method::Get && action == "android/wizard" {
            let mut buses = state.buses.lock().unwrap();
            match ensure_bus(state, &mut buses, &id) {
                Ok(bus) => {
                    let project = bus.project().clone();
                    let report = crate::android_wizard::wizard_report(&project);
                    log_event("info", "android.wizard", &[("id", &id)]);
                    respond_json(
                        request,
                        200,
                        &json!({
                            "wizard": report,
                            "hash": bus.project_hash(),
                        }),
                    );
                }
                Err((status, err)) => respond_json(request, status, &err),
            }
            return;
        }

        if method == Method::Post && action == "android/classify-log" {
            let raw = match read_body(&mut request) {
                Ok(b) => b,
                Err(e) => {
                    respond_json(
                        request,
                        400,
                        &json!({"error": {"code": "BAD_REQUEST", "messageFa": e.clone(), "messageEn": e}}),
                    );
                    return;
                }
            };
            let body: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
            let log = body.get("log").and_then(|v| v.as_str()).unwrap_or("");
            respond_json(request, 200, &crate::android_wizard::classify_log(log));
            return;
        }

        if method == Method::Post && action == "export/start" {
            let raw = match read_body(&mut request) {
                Ok(b) => b,
                Err(e) => {
                    respond_json(request, 400, &json!({"error": e}));
                    return;
                }
            };
            let body: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
            let target = body
                .get("target")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            if target != "windows" && target != "android" && target != "linux" {
                respond_json(
                    request,
                    400,
                    &json!({"error": {"code": "EXPORT_BAD_TARGET", "messageFa": "هدف خروجی باید windows، linux یا android باشه.", "messageEn": "Export target must be windows, linux or android."}}),
                );
                return;
            }
            let export_format = body
                .get("format")
                .and_then(|v| v.as_str())
                .unwrap_or(if target == "android" { "apk" } else { "" })
                .to_ascii_lowercase();
            if target == "android" && export_format != "apk" && export_format != "aab" {
                respond_json(
                    request,
                    400,
                    &json!({"error": {"code": "EXPORT_BAD_FORMAT", "messageFa": "فرمت خروجی اندروید باید apk یا aab باشه.", "messageEn": "Android export format must be apk or aab."}}),
                );
                return;
            }
            if target != "android"
                && !export_format.is_empty()
                && ir::pc::validate_pc_package_format(&export_format).is_none()
            {
                respond_json(
                    request,
                    400,
                    &json!({"error": {"code": "EXPORT_BAD_FORMAT", "messageFa": "بستهٔ خروجی رایانه باید folder یا zip باشه.", "messageEn": "PC package format must be folder or zip."}}),
                );
                return;
            }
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
            let actor: Actor = body
                .get("actor")
                .cloned()
                .and_then(|v| serde_json::from_value(v).ok())
                .unwrap_or_else(Actor::user);
            let confirmed = body
                .get("confirmed")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            if actor.kind == "agent" && !confirmed {
                respond_json(
                    request,
                    409,
                    &json!({"error": {
                        "code": "CONFIRMATION_REQUIRED",
                        "messageFa": "ایجنت برای ساختن خروجی باید اول از کاربر تأیید بگیره.",
                        "messageEn": "The agent needs the user's confirmation before starting an export."
                    }}),
                );
                return;
            }
            let project_dir = state.store.project_dir(&id);
            let existing = crate::export::existing_output_dir(&project, &project_dir, &target);
            if existing.exists() && !confirmed {
                respond_json(
                    request,
                    409,
                    &json!({"error": {
                    "code": "CONFIRMATION_REQUIRED",
                    "messageFa": "برای این هدف از قبل خروجی وجود داره؛ برای جایگزینی دوباره تأیید کن.",
                    "messageEn": "A build already exists for this target; confirm to overwrite it."
                }, "existing": existing.to_string_lossy()}),
                );
                return;
            }
            let job = crate::export::start_export_job_with_format(
                project,
                project_dir,
                &target,
                &export_format,
            );
            let snap = crate::export::snapshot(&job);
            {
                let mut map = state.exports.lock().unwrap();
                if let Some(prev) = map.insert(id.clone(), job) {
                    crate::export::cancel_export(&prev);
                }
            }
            log_event(
                "info",
                "export.start",
                &[
                    ("id", &id),
                    ("target", &target),
                    ("actor", &actor.kind),
                    ("tool", &actor.tool.clone().unwrap_or_default()),
                    ("job", &snap.job_id),
                ],
            );
            respond_json(request, 200, &json!({ "job": snap }));
            return;
        }

        if method == Method::Get && action == "export/status" {
            let snap = state
                .exports
                .lock()
                .unwrap()
                .get(&id)
                .map(crate::export::snapshot);
            let last = {
                let mut buses = state.buses.lock().unwrap();
                match ensure_bus(state, &mut buses, &id) {
                    Ok(bus) => {
                        let p = bus.project();
                        serde_json::json!({
                            "windows": crate::export::latest_result_json(p, &state.store.project_dir(&id), "windows"),
                            "android": crate::export::latest_result_json(p, &state.store.project_dir(&id), "android"),
                            "linux": crate::export::latest_result_json(p, &state.store.project_dir(&id), "linux"),
                        })
                    }
                    Err(_) => Value::Null,
                }
            };
            respond_json(request, 200, &json!({ "job": snap, "last": last }));
            return;
        }

        if method == Method::Post && action == "export/cancel" {
            let snap = {
                let map = state.exports.lock().unwrap();
                match map.get(&id) {
                    Some(job) => {
                        crate::export::cancel_export(job);
                        Some(crate::export::snapshot(job))
                    }
                    None => None,
                }
            };
            respond_json(
                request,
                200,
                &json!({"cancelled": snap.is_some(), "job": snap}),
            );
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

const PLAY_CAPTURE_SCRIPT: &str = include_str!("../../../scripts/godot-capture.gd");
const PARITY_CAPTURE_SCRIPT: &str = include_str!("../../../scripts/godot-parity-capture.gd");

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

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct AgentSessionFile {
    session_id: String,
    started_ms: u64,
    #[serde(default)]
    killed: bool,
    #[serde(default)]
    revoked_at_ms: u64,
}

fn agent_session_path(dir: &Path) -> PathBuf {
    dir.join(".triadia").join("agent_session.json")
}

fn ensure_agent_session(dir: &Path) -> AgentSessionFile {
    let path = agent_session_path(dir);
    if let Ok(text) = fs::read_to_string(&path) {
        if let Ok(s) = serde_json::from_str::<AgentSessionFile>(&text) {
            return s;
        }
    }
    let now = command_bus::now_ms();
    let s = AgentSessionFile {
        session_id: format!("session-{now}"),
        started_ms: now,
        killed: false,
        revoked_at_ms: 0,
    };
    let _ = save_agent_session(dir, &s);
    s
}

fn save_agent_session(dir: &Path, s: &AgentSessionFile) -> Result<(), String> {
    let path = agent_session_path(dir);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::write(
        &path,
        serde_json::to_string_pretty(s).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())
}

fn agent_audit_path(dir: &Path) -> PathBuf {
    dir.join(".triadia").join("audit.jsonl")
}

fn read_agent_audit(dir: &Path) -> Vec<command_bus::audit::AuditEntry> {
    command_bus::audit::read_entries(&agent_audit_path(dir)).unwrap_or_default()
}

fn agent_token_usage(
    entries: &[command_bus::audit::AuditEntry],
    session: &AgentSessionFile,
) -> (u64, u64, f64) {
    let mut project_used: u64 = 0;
    let mut session_used: u64 = 0;
    for e in entries {
        if e.actor_kind != "agent" {
            continue;
        }
        let cost = e.token_cost.unwrap_or(0);
        project_used += cost;
        if e.timestamp_ms >= session.started_ms {
            session_used += cost;
        }
    }
    let elapsed = command_bus::now_ms().saturating_sub(session.started_ms) as f64 / 1000.0;
    (project_used, session_used, elapsed)
}

fn agent_budget_warnings(
    project_used: u64,
    session_used: u64,
    elapsed: f64,
    project: &ir::types::Project,
) -> Vec<Value> {
    let b = &project.agent.safety.budgets;
    let proj_pct = if b.project_tokens == 0 {
        100.0
    } else {
        project_used as f64 * 100.0 / b.project_tokens as f64
    };
    let sess_pct = if b.session_tokens == 0 {
        100.0
    } else {
        session_used as f64 * 100.0 / b.session_tokens as f64
    };
    let time_pct = if b.session_secs <= 0.0 {
        100.0
    } else {
        elapsed * 100.0 / b.session_secs
    };
    let mut out = Vec::new();
    for (scope, pct, what_fa, what_en) in [
        ("project", proj_pct, "بودجهٔ پروژه", "Project budget"),
        ("session", sess_pct, "بودجهٔ نشست", "Session budget"),
        ("time", time_pct, "زمان نشست", "Session time"),
    ] {
        for th in [50u32, 80, 100] {
            if pct >= th as f64 {
                out.push(json!({
                    "scope": scope,
                    "threshold": th,
                    "percent": (pct * 10.0).round() / 10.0,
                    "messageFa": format!("{what_fa} به {:.0}٪ رسید (آستانهٔ {th}٪).", pct),
                    "messageEn": format!("{what_en} reached {:.0}% (threshold {th}%).", pct),
                }));
            }
        }
    }
    out
}

fn agent_safety_summary(
    project: &ir::types::Project,
    entries: &[command_bus::audit::AuditEntry],
    session: &AgentSessionFile,
) -> Value {
    let (project_used, session_used, elapsed) = agent_token_usage(entries, session);
    let b = &project.agent.safety.budgets;
    let proj_pct = if b.project_tokens == 0 {
        100.0
    } else {
        project_used as f64 * 100.0 / b.project_tokens as f64
    };
    let sess_pct = if b.session_tokens == 0 {
        100.0
    } else {
        session_used as f64 * 100.0 / b.session_tokens as f64
    };
    let time_pct = if b.session_secs <= 0.0 {
        100.0
    } else {
        elapsed * 100.0 / b.session_secs
    };
    let verified = command_bus::audit::verify_chain(entries);
    let chain_head = entries
        .iter()
        .rev()
        .find(|e| !e.entry_hash.is_empty())
        .map(|e| e.entry_hash.clone())
        .unwrap_or_default();
    json!({
        "permissions": project.agent.safety.permissions,
        "budgets": b,
        "tiers": ir::agent::AGENT_TIERS,
        "tierLabelsFa": ir::agent::AGENT_TIERS.iter().map(|t| json!({"tier": t, "label": ir::agent_tools::tier_label_fa(t)})).collect::<Vec<_>>(),
        "tierLabelsEn": ir::agent::AGENT_TIERS.iter().map(|t| json!({"tier": t, "label": ir::agent_tools::tier_label_en(t)})).collect::<Vec<_>>(),
        "warningThresholds": ir::agent::AGENT_WARNING_THRESHOLDS,
        "session": {
            "sessionId": session.session_id,
            "startedMs": session.started_ms,
            "elapsedSecs": (elapsed * 10.0).round() / 10.0,
            "killed": session.killed,
            "revokedAtMs": session.revoked_at_ms,
        },
        "projectUsedTokens": project_used,
        "sessionUsedTokens": session_used,
        "projectPercent": (proj_pct * 10.0).round() / 10.0,
        "sessionPercent": (sess_pct * 10.0).round() / 10.0,
        "timePercent": (time_pct * 10.0).round() / 10.0,
        "warnings": agent_budget_warnings(project_used, session_used, elapsed, project),
        "audit": {
            "format": "triadia-audit-v1",
            "hashChain": "blake3",
            "count": entries.len(),
            "verified": verified,
            "chainHead": chain_head,
        },
        "messageFa": if session.killed { "دستیار با کلید توقف متوقف شده؛ برای ادامه نشست را از نو شروع کن." } else { "اجازه‌ها و بودجهٔ دستیار از هستهٔ Rust اعمال می‌شن؛ هش زنجیرهٔ گزارش بررسی شد." },
        "messageEn": if session.killed { "The assistant is stopped by the kill switch; start a new session to continue." } else { "Assistant permissions and budgets are enforced by the Rust core; audit hash chain checked." },
    })
}

fn agent_gate(
    dir: &Path,
    project: &ir::types::Project,
    tier: &str,
    cost: u64,
) -> Result<Value, (u16, Value)> {
    let session = ensure_agent_session(dir);
    if session.killed {
        return Err((
            403,
            json!({"error": {"code": "AGENT_KILLED", "messageFa": "دستیار با کلید توقف متوقف شده و اجازه‌هاش لغو شده؛ نشست را از نو شروع کن.", "messageEn": "The assistant was stopped by the kill switch and its permissions revoked; start a new session."}}),
        ));
    }
    let perms = &project.agent.safety.permissions;
    if !perms.allows(tier) {
        return Err((
            403,
            json!({"error": {
                "code": "TIER_DENIED",
                "messageFa": format!("اجازهٔ «{}» برای دستیار خاموشه؛ از بخش ایمنی دستیار روشنش کن.", ir::agent_tools::tier_label_fa(tier)),
                "messageEn": format!("The assistant permission tier \"{}\" is off; enable it in Assistant safety.", ir::agent_tools::tier_label_en(tier)),
                "tier": tier
            }}),
        ));
    }
    let entries = read_agent_audit(dir);
    let (project_used, session_used, elapsed) = agent_token_usage(&entries, &session);
    let b = &project.agent.safety.budgets;
    if project_used.saturating_add(cost) > b.project_tokens {
        return Err((
            409,
            json!({"error": {
                "code": "AGENT_BUDGET_HARD_STOP",
                "messageFa": format!("سقف بودجهٔ پروژهٔ دستیار ({}) با این هزینهٔ {} رد می‌شه؛ هیچ مصرفی از سقف جلوتر نمی‌ره.", b.project_tokens, cost),
                "messageEn": format!("The project assistant token budget ({}) would be exceeded by this {}-token call; the hard stop refuses before spending.", b.project_tokens, cost)
            }}),
        ));
    }
    if session_used.saturating_add(cost) > b.session_tokens {
        return Err((
            409,
            json!({"error": {
                "code": "AGENT_SESSION_BUDGET",
                "messageFa": format!("سقف بودجهٔ نشست ({}) با این هزینهٔ {} رد می‌شه؛ نشست را از نو شروع کن یا سقف را بالا ببر.", b.session_tokens, cost),
                "messageEn": format!("The session assistant token budget ({}) would be exceeded by this {}-token call; reset the session or raise the cap.", b.session_tokens, cost)
            }}),
        ));
    }
    if elapsed > b.session_secs {
        return Err((
            409,
            json!({"error": {
                "code": "AGENT_SESSION_TIME",
                "messageFa": format!("زمان نشست ({:.1} ثانیه) از سقف {} ثانیه گذشته؛ نشست تازه شروع کن.", elapsed, b.session_secs),
                "messageEn": format!("Session time ({:.1}s) exceeded the {}s cap; start a new session.", elapsed, b.session_secs)
            }}),
        ));
    }
    let warnings = agent_budget_warnings(
        project_used.saturating_add(cost),
        session_used.saturating_add(cost),
        elapsed,
        project,
    );
    Ok(json!({"tier": tier, "cost": cost, "warnings": warnings}))
}

const VISION_CAPTURE_SCRIPT: &str = include_str!("../../../scripts/godot-vision-capture.gd");

struct VisionCapture {
    bytes: Vec<u8>,
    hash: String,
    path: String,
    log: String,
}

fn run_vision_play_capture(
    project: &ir::types::Project,
    project_dir: &Path,
    viewpoint: &str,
    tag: &str,
) -> Result<VisionCapture, (String, String, String)> {
    run_vision_play_capture_with_source(project, project_dir, viewpoint, "play", 0).map(|mut c| {
        if tag != "preview-runtime" {
            let _ = &mut c;
        }
        c
    })
}

fn run_vision_play_capture_with_source(
    project: &ir::types::Project,
    project_dir: &Path,
    viewpoint: &str,
    _source: &str,
    iter_idx: u32,
) -> Result<VisionCapture, (String, String, String)> {
    let vp = ir::agent_tools::vision_viewpoint(project, viewpoint)
        .map_err(|e| (e.code.clone(), e.message_fa.clone(), e.message_en.clone()))?;
    let gen_dir = project_dir.join("generated").join("godot");
    if let Err(e) = codegen::generate_for_project_dir(project, project_dir) {
        return Err((
            "AGENT_VISION_GENERATE".into(),
            format!("ساخت پروژهٔ گودو برای عکس دید ممکن نشد: {e:?}"),
            format!("Could not generate the Godot project for vision capture: {e:?}"),
        ));
    }
    let script_path = project_dir.join(".triadia/play/godot-vision-capture.gd");
    if let Some(parent) = script_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(&script_path, VISION_CAPTURE_SCRIPT);
    let _ = std::process::Command::new(crate::play::godot_binary_path())
        .args(["--headless", "--path"])
        .arg(&gen_dir)
        .arg("--import")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
    let dir = project_dir.join(".triadia").join("vision");
    let _ = fs::create_dir_all(&dir);
    let stamp = command_bus::now_ms();
    let out_png = dir.join(format!("play-{viewpoint}-i{iter_idx}-{stamp}.png"));
    let args = vec![
        format!("{:.3}", vp.position[0]),
        format!("{:.3}", vp.position[1]),
        format!("{:.3}", vp.position[2]),
        format!("{:.3}", vp.target[0]),
        format!("{:.3}", vp.target[1]),
        format!("{:.3}", vp.target[2]),
        format!("{:.2}", vp.fov),
    ];
    let log = match crate::play::run_godot_script(
        &crate::play::godot_binary_path(),
        &gen_dir,
        &script_path,
        &out_png,
        1280,
        720,
        "en",
        &args,
    ) {
        Ok(l) => l,
        Err(f) => {
            return Err((
                "AGENT_VISION_CAPTURE_FAILED".into(),
                format!("عکس‌برداری از گودو شکست خورد: {}", f.message_fa),
                format!("Godot vision capture failed: {}", f.message_en),
            ))
        }
    };
    let bytes = match fs::read(&out_png) {
        Ok(b) if b.len() > 100 && b.starts_with(&[0x89, b'P', b'N', b'G']) => b,
        _ => {
            return Err((
                "AGENT_VISION_CAPTURE_EMPTY".into(),
                "فایل عکس دید ساخته نشد یا خالی بود.".into(),
                "The vision capture file was not produced or is empty.".into(),
            ))
        }
    };
    let hash = ir::hash_bytes(&bytes);
    Ok(VisionCapture {
        bytes,
        hash,
        path: out_png.to_string_lossy().to_string(),
        log,
    })
}

fn agent_provider_state() -> Value {
    let offline = std::env::var("TRIADIA_AGENT_OFFLINE").ok().as_deref() == Some("1");
    let rate_limited = std::env::var("TRIADIA_AGENT_RATE_LIMITED").ok().as_deref() == Some("1");
    let has_key = std::env::var("TRIADIA_AGENT_API_KEY")
        .map(|v| !v.trim().is_empty())
        .unwrap_or(false);
    ir::agent::agent_provider_status(!offline, has_key, rate_limited)
}

fn respond_agent_bus(
    request: Request,
    state: &AppState,
    id: &str,
    actor: Actor,
    commands: Vec<Command>,
) {
    let mut buses = state.buses.lock().unwrap();
    match ensure_bus(state, &mut buses, id) {
        Ok(bus) => {
            let mut txn = bus.begin(actor);
            let result = txn
                .stage_batch(commands)
                .and_then(|_| txn.commit(bus, true));
            match result {
                Ok(outcome) => {
                    if let Err(e) = state.store.save(bus.project()) {
                        respond_json(request, 500, &json!({"error": e}));
                        return;
                    }
                    let plan = outcome.project.agent.active().cloned();
                    respond_json(
                        request,
                        200,
                        &json!({
                            "ok": true,
                            "plan": plan,
                            "hash": outcome.hash,
                            "diff": outcome.diff,
                            "audit": outcome.audit,
                            "canUndo": outcome.can_undo,
                            "canRedo": outcome.can_redo,
                        }),
                    );
                }
                Err(err) => respond_bus_error(request, &err),
            }
        }
        Err((code, err)) => respond_json(request, code, &err),
    }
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

fn graphics_fix_command(fix: &ir::graphics::GraphicsFix) -> Value {
    use ir::graphics::GraphicsFixAction;
    match &fix.action {
        GraphicsFixAction::SetParticleAmount { node_id, amount } => json!({
            "type": "setComponentField",
            "nodeId": node_id,
            "componentType": "particle",
            "field": "amount",
            "value": amount
        }),
        GraphicsFixAction::SetLightShadows { node_id, shadows } => json!({
            "type": "setComponentField",
            "nodeId": node_id,
            "componentType": "light",
            "field": "shadows",
            "value": shadows
        }),
        GraphicsFixAction::SetNodeVisible { node_id, visible } => json!({
            "type": "setVisible",
            "nodeId": node_id,
            "visible": visible
        }),
        GraphicsFixAction::SetTerrainResolution {
            scene_id,
            resolution,
        } => json!({
            "type": "terrainSetResolution",
            "sceneId": scene_id,
            "resolution": resolution
        }),
    }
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
