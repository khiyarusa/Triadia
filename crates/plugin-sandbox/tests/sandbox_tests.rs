use command_bus::{Actor, Command, CommandBus};
use ir::plugin::*;
use ir::*;
use plugin_sandbox::*;
use proptest::prelude::*;
use std::thread;
use std::time::{Duration, Instant};

fn actor_plugin() -> Actor {
    Actor {
        kind: "plugin".into(),
        tool: Some("starlight-generator:lanterns".into()),
        token_cost: None,
    }
}

#[test]
fn stage41_builtin_plugins_valid_hash_and_tamper_rejected() {
    let defs = builtin_definitions();
    assert_eq!(defs.len(), 3);
    let kinds: Vec<&str> = defs
        .iter()
        .flat_map(|(m, _)| m.entry_points.iter().map(|e| e.kind.as_str()))
        .collect();
    assert!(kinds.contains(&"generator"));
    assert!(kinds.contains(&"exporter_tweak"));
    assert!(kinds.contains(&"panel"));
    for (m, progs) in &defs {
        validate_definition(m, progs).unwrap();
        let rec = install_record(m, progs, m.permissions.clone(), "builtin").unwrap();
        assert_eq!(rec.sha256.len(), 64);
        assert_eq!(rec.signature, "unsigned");
        assert!(verify_record(&rec).is_ok());
        // Tampering with content without updating the hash is rejected.
        let mut tampered = rec.clone();
        tampered.manifest.name_en.push_str(" tampered");
        let res = run_plugin(
            &tampered,
            &tampered.manifest.entry_points[0].id,
            &slice_project("p", "پ", "P"),
            SandboxLimits::default(),
            &SandboxControl::new(),
        );
        assert_eq!(res.status, "PLUGIN_HASH_MISMATCH");
        assert!(res.commands.is_empty());
    }
    // Unknown licence, unknown permission and bad entry kind are blocked.
    let (mut m, progs) = defs[0].clone();
    m.licence = "Unknown".into();
    assert_eq!(
        validate_definition(&m, &progs).unwrap_err().code,
        "PLUGIN_LICENCE_UNKNOWN"
    );
    let (mut m, progs) = defs[0].clone();
    m.permissions.push("network".into());
    assert_eq!(
        validate_definition(&m, &progs).unwrap_err().code,
        "PLUGIN_PERMISSION_UNKNOWN"
    );
    let (mut m, progs) = defs[0].clone();
    m.entry_points[0].kind = "native".into();
    assert_eq!(
        validate_definition(&m, &progs).unwrap_err().code,
        "PLUGIN_ENTRY_INVALID"
    );
}

#[test]
fn stage41_generator_through_bus_is_diff_audit_undo_and_disable_keeps_project() {
    let project = slice_project("proj-plugin", "افزونه", "Plugin");
    let initial = content_hash(&project).unwrap();
    let rec = builtin_record("starlight-generator").unwrap();
    let entry = &rec.manifest.entry_points[0].id;
    let res = run_plugin(
        &rec,
        entry,
        &project,
        SandboxLimits::default(),
        &SandboxControl::new(),
    );
    assert_eq!(res.status, "ok", "{}", res.message_en);
    assert_eq!(res.commands.len(), 4);
    assert!(res.steps > 0 && res.memory_bytes > 0);
    for c in &res.commands {
        if let Command::CreateNode { node, .. } = c {
            assert!(node
                .tags
                .iter()
                .any(|t| t == "plugin:starlight-generator:lanterns"));
        }
    }
    let mut bus = CommandBus::new(project.clone());
    let outcome = bus
        .apply_batch(actor_plugin(), res.commands.clone(), true, None)
        .unwrap();
    assert_ne!(outcome.hash, initial);
    assert!(outcome.diff.summary_en.contains("added"));
    assert_eq!(outcome.audit.actor_kind, "plugin");
    assert_eq!(
        outcome.audit.tool.as_deref(),
        Some("starlight-generator:lanterns")
    );
    assert!(!bus.undo().unwrap().scenes.is_empty());
    assert_eq!(content_hash(bus.project()).unwrap(), initial);
    // Install registry through the Command Bus with undo.
    let mut registry = PluginRegistry::default();
    registry.installed.push(rec.clone());
    let cmd = Command::SetPlugins {
        plugins: registry.clone(),
    };
    let outcome = bus
        .apply_batch(actor_plugin(), vec![cmd], true, None)
        .unwrap();
    assert_ne!(outcome.hash, initial);
    assert!(outcome.diff.summary_en.contains("installed"));
    assert_eq!(outcome.audit.licence, "MIT");
    assert_eq!(outcome.audit.asset_hash, rec.sha256);
    assert_eq!(bus.project().plugins, registry);
    bus.undo().unwrap();
    assert_eq!(content_hash(bus.project()).unwrap(), initial);
    // Save/load round-trip with registry is identity.
    let mut with_plugins = bus.project().clone();
    with_plugins.plugins = registry.clone();
    let canonical = save_canonical(&with_plugins).unwrap();
    let parsed = parse_project_bytes(canonical.as_bytes()).unwrap();
    assert_eq!(
        content_hash(&parsed).unwrap(),
        content_hash(&with_plugins).unwrap()
    );
    // Running generator then revoking leaves project openable with notices.
    let mut generated = bus.project().clone();
    for c in &res.commands {
        command_bus::apply_command(&mut generated, c).unwrap();
    }
    let notes_ok = registry.missing_notices(&generated);
    assert!(notes_ok.is_empty());
    let mut revoked = registry.clone();
    let r = revoked
        .installed
        .iter_mut()
        .find(|p| p.manifest.id == "starlight-generator")
        .unwrap();
    r.enabled = false;
    r.granted_permissions.clear();
    let notes = revoked.missing_notices(&generated);
    assert_eq!(notes.len(), 1);
    assert!(notes[0]["messageFa"]
        .as_str()
        .unwrap()
        .contains("starlight-generator"));
    assert!(notes[0]["messageEn"]
        .as_str()
        .unwrap()
        .contains("not installed or enabled"));
    let mut opened = generated.clone();
    opened.plugins = revoked.clone();
    let parsed = parse_project_bytes(save_canonical(&opened).unwrap().as_bytes()).unwrap();
    assert!(validate_project(&parsed)
        .iter()
        .all(|i| i.severity != IssueSeverity::Error));
    assert_eq!(revoked.missing_notices(&parsed).len(), 1);
    // Project without plugin (unknown tag) also opens with notice.
    let mut ghost = slice_project("proj-ghost", "روح", "Ghost");
    ghost.scenes[0].nodes[0]
        .tags
        .push("plugin:ghost-plugin:entry".into());
    let notes = PluginRegistry::default().missing_notices(&ghost);
    assert_eq!(notes.len(), 1);
    assert_eq!(notes[0]["pluginId"], "ghost-plugin");
}

#[test]
fn stage41_permissions_deny_and_export_tweak_and_panel() {
    let project = slice_project("proj-perm", "مجوز", "Perm");
    let rec = builtin_record("starlight-generator").unwrap();
    let mut denied = rec.clone();
    denied.granted_permissions.clear();
    let res = run_plugin(
        &denied,
        "lanterns",
        &project,
        SandboxLimits::default(),
        &SandboxControl::new(),
    );
    assert_eq!(res.status, "denied");
    assert!(res.commands.is_empty());
    // Revoked plugin cannot run at all.
    let mut disabled = rec.clone();
    disabled.enabled = false;
    let res = run_plugin(
        &disabled,
        "lanterns",
        &project,
        SandboxLimits::default(),
        &SandboxControl::new(),
    );
    assert_eq!(res.status, "disabled");
    assert!(res.commands.is_empty());
    // Exporter tweak returns key/values only with permission.
    let tweak = builtin_record("export-credit-note").unwrap();
    let res = run_plugin(
        &tweak,
        "credit_note",
        &project,
        SandboxLimits::default(),
        &SandboxControl::new(),
    );
    assert_eq!(res.status, "ok", "{}", res.message_en);
    assert_eq!(
        res.export_tweaks.get("creditsLine").map(String::as_str),
        Some("Example plugin: Export credit note (MIT)")
    );
    let mut proj_with = project.clone();
    proj_with.plugins.installed.push(tweak.clone());
    let tweaks = collect_export_tweaks(&proj_with);
    assert_eq!(tweaks.len(), 3);
    assert!(tweaks.contains_key("shareNoteFa") && tweaks.contains_key("shareNoteEn"));
    // Panel uses read_scene + panel_ui and reports entity count.
    let panel = builtin_record("scene-summary-panel").unwrap();
    let res = run_plugin(
        &panel,
        "summary",
        &project,
        SandboxLimits::default(),
        &SandboxControl::new(),
    );
    assert_eq!(res.status, "ok", "{}", res.message_en);
    assert_eq!(res.panel_rows.len(), 3);
    let count_row = res.panel_rows.iter().find(|r| r.key == "entities").unwrap();
    assert!(count_row
        .value_en
        .contains(&project.scenes[0].nodes.len().to_string()));
    assert!(count_row.value_fa.contains("تعداد جسم‌های صحنه"));
    // Removing panel_ui causes clean denial.
    let mut no_panel = panel.clone();
    no_panel.granted_permissions.retain(|p| p != "panel_ui");
    let res = run_plugin(
        &no_panel,
        "summary",
        &project,
        SandboxLimits::default(),
        &SandboxControl::new(),
    );
    assert_eq!(res.status, "denied");
    assert!(res.panel_rows.is_empty());
}

#[test]
fn stage41_runaway_plugins_hit_steps_time_memory_and_kill_switch() {
    let project = slice_project("proj-runaway", "فرار", "Runaway");
    let (mut manifest, _) = builtin_definitions()[2].clone();
    manifest.id = "runaway-test".into();
    manifest.permissions = vec!["panel_ui".into()];
    let program = PluginProgram {
        entry_id: "summary".into(),
        ops: vec![PluginOp::Repeat {
            times: 100_000,
            body: vec![PluginOp::PanelRow {
                key: "tick".into(),
                value_fa: "تیک".into(),
                value_en: "tick".into(),
            }],
        }],
    };
    let rec = install_record(&manifest, &[program], vec!["panel_ui".into()], "test").unwrap();
    // Step cap.
    let limits = SandboxLimits {
        max_steps: 50,
        max_wall_ms: 5_000,
        ..SandboxLimits::default()
    };
    let res = run_plugin(&rec, "summary", &project, limits, &SandboxControl::new());
    assert_eq!(res.status, "limit_exceeded");
    assert!(res.panel_rows.is_empty());
    assert!(res.commands.is_empty());
    // Memory/output cap.
    let limits = SandboxLimits {
        max_steps: 100_000,
        max_wall_ms: 5_000,
        max_memory_bytes: 200,
        max_outputs: 1_000,
    };
    let res = run_plugin(&rec, "summary", &project, limits, &SandboxControl::new());
    assert_eq!(res.status, "limit_exceeded");
    assert!(res.panel_rows.is_empty());
    // Wall-clock cap on a huge repetition with large step budget.
    let limits = SandboxLimits {
        max_steps: 10_000_000,
        max_wall_ms: 2,
        max_memory_bytes: 64 * 1024 * 1024,
        max_outputs: 10_000_000,
    };
    let started = Instant::now();
    let res = run_plugin(&rec, "summary", &project, limits, &SandboxControl::new());
    assert_eq!(res.status, "limit_exceeded");
    assert!(started.elapsed() < Duration::from_secs(2));
    // Kill switch from another thread stops the plugin quickly.
    let control = SandboxControl::new();
    let c2 = control.clone();
    let rec2 = rec.clone();
    let proj2 = project.clone();
    let handle = thread::spawn(move || {
        let limits = SandboxLimits {
            max_steps: 100_000_000,
            max_wall_ms: 60_000,
            max_memory_bytes: 256 * 1024 * 1024,
            max_outputs: 100_000_000,
        };
        let started = Instant::now();
        let res = run_plugin(&rec2, "summary", &proj2, limits, &c2);
        (res, started.elapsed())
    });
    thread::sleep(Duration::from_millis(25));
    control.kill();
    let (res, elapsed) = handle.join().unwrap();
    assert_eq!(res.status, "killed");
    assert!(elapsed < Duration::from_secs(2), "killed in {elapsed:?}");
    assert!(res.panel_rows.is_empty());
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]
    #[test]
    fn stage41_fuzzed_plugin_api_calls_cannot_escape_permissions(
        tool in prop_oneof![
            Just("place_box".to_string()),
            Just("move_entity".to_string()),
            Just("delete_objects".to_string()),
            Just("download_install_asset".to_string()),
            Just("network_fetch".to_string()),
        ],
        x in -50.0f64..50.0,
        grant_edit in any::<bool>(),
        reps in 1u8..40,
    ) {
        let project = slice_project("proj-fuzz", "فاز", "Fuzz");
        let (mut manifest, _) = builtin_definitions()[0].clone();
        manifest.id = "fuzz-plugin".into();
        manifest.permissions = vec!["edit_scene".into()];
        let args = if tool == "move_entity" {
            serde_json::json!({"nodeId": "does-not-exist", "position": [x, 1.0, 0.0]})
        } else if tool == "delete_objects" || tool == "download_install_asset" || tool == "network_fetch" {
            serde_json::json!({"nodeIds": ["x"], "assetId": "a"})
        } else {
            serde_json::json!({"name": "Box", "position": [x, 0.5, 0.0], "size": [1.0, 1.0, 1.0]})
        };
        let program = PluginProgram {
            entry_id: "lanterns".into(),
            ops: vec![PluginOp::Repeat {
                times: reps as u32,
                body: vec![PluginOp::CallTool { tool: tool.clone(), args }],
            }],
        };
        let granted = if grant_edit { vec!["edit_scene".to_string()] } else { vec![] };
        let rec = install_record(&manifest, &[program], granted, "fuzz").unwrap();
        let res = run_plugin(
            &rec,
            "lanterns",
            &project,
            SandboxLimits::default(),
            &SandboxControl::new(),
        );
        if !grant_edit {
            prop_assert_eq!(res.status, "denied");
            prop_assert!(res.commands.is_empty());
        } else if tool == "delete_objects" || tool == "download_install_asset" || tool == "network_fetch" {
            prop_assert_eq!(res.status, "denied");
            prop_assert!(res.commands.is_empty());
        } else {
            // Only allowlisted scene commands can appear; no delete/network/file command ever.
            for c in &res.commands {
                let allowed = matches!(
                    c,
                    Command::CreateNode { .. }
                        | Command::SetTransform { .. }
                        | Command::SetComponentField { .. }
                );
                prop_assert!(allowed);
            }
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]
    #[test]
    fn stage41_undo_all_after_command_sequences_restores_initial_hash(
        install_gen in any::<bool>(),
        install_panel in any::<bool>(),
        install_export in any::<bool>(),
        runs in 0u8..4,
        revoke_after in any::<bool>(),
        truncate_len in 0usize..4,
    ) {
        let project = slice_project("proj-undo-seq", "برگشت", "UndoSeq");
        let initial = content_hash(&project).unwrap();
        let mut bus = CommandBus::new(project.clone());
        let mut registry = PluginRegistry::default();
        let mut records: Vec<PluginRecord> = Vec::new();
        for (idx, flag) in [install_gen, install_panel, install_export].iter().enumerate() {
            if *flag {
                let rec = builtin_record(builtin_definitions()[idx].0.id.as_str()).unwrap();
                records.push(rec.clone());
                registry.installed.push(rec);
                let outcome = bus
                    .apply_batch(
                        actor_plugin(),
                        vec![Command::SetPlugins { plugins: registry.clone() }],
                        true,
                        None,
                    )
                    .unwrap();
                prop_assert_ne!(outcome.hash, initial.clone());
            }
        }
        for _ in 0..runs {
            for rec in &records {
                if !rec.enabled {
                    continue;
                }
                for entry in &rec.manifest.entry_points {
                    if entry.kind == "generator" {
                        let res = run_plugin(rec, &entry.id, bus.project(), SandboxLimits::default(), &SandboxControl::new());
                        prop_assert_eq!(res.status.as_str(), "ok");
                        if !res.commands.is_empty() {
                            if let Ok(_o) = bus.apply_batch(actor_plugin(), res.commands, true, None) {
                                // applied through the Command Bus with audit
                            }
                        }
                    }
                }
            }
        }
        if revoke_after {
            if let Some(rec) = registry
                .installed
                .iter_mut()
                .find(|r| r.manifest.id == "starlight-generator")
            {
                rec.enabled = false;
                rec.granted_permissions.clear();
                let _ = bus.apply_batch(
                    actor_plugin(),
                    vec![Command::SetPlugins { plugins: registry.clone() }],
                    true,
                    None,
                );
            }
        }
        if registry.installed.len() > truncate_len {
            registry.installed.truncate(truncate_len);
            let _ = bus.apply_batch(
                actor_plugin(),
                vec![Command::SetPlugins { plugins: registry }],
                true,
                None,
            );
        }
        while bus.undo().is_ok() {}
        prop_assert_eq!(content_hash(bus.project()).unwrap(), initial);
    }
}

#[test]
fn stage41_fa_en_parity_for_parallel_outcomes() {
    let project = slice_project("proj-parity", "پاریتی", "Parity");
    let panel = builtin_record("scene-summary-panel").unwrap();
    let res = run_plugin(
        &panel,
        "summary",
        &project,
        SandboxLimits::default(),
        &SandboxControl::new(),
    );
    assert_eq!(res.status, "ok");
    assert_eq!(res.panel_rows.len(), 3);
    assert!(!res.message_fa.is_empty() && !res.message_en.is_empty());
    for row in &res.panel_rows {
        assert!(!row.value_fa.is_empty() && !row.value_en.is_empty());
    }
    let entities = res.panel_rows.iter().find(|r| r.key == "entities").unwrap();
    let n = project.scenes[0].nodes.len();
    assert!(entities.value_en.contains(&n.to_string()));
    assert!(
        entities.value_fa.contains(&fa_digits(n)),
        "{}",
        entities.value_fa
    );
    let denied = {
        let mut r = panel.clone();
        r.granted_permissions.clear();
        run_plugin(
            &r,
            "summary",
            &project,
            SandboxLimits::default(),
            &SandboxControl::new(),
        )
    };
    assert_eq!(denied.status, "denied");
    assert!(denied.message_fa.contains("اجازه"));
    assert!(denied.message_en.contains("permission"));
    let tw = builtin_record("export-credit-note").unwrap();
    let tw_res = run_plugin(
        &tw,
        "credit_note",
        &project,
        SandboxLimits::default(),
        &SandboxControl::new(),
    );
    assert_eq!(tw_res.status, "ok");
    assert!(tw_res.export_tweaks.contains_key("shareNoteFa"));
    assert!(tw_res.export_tweaks.contains_key("shareNoteEn"));
}
