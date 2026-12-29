use ir::profiler::*;
use ir::types::*;
use ir::*;

fn base() -> Project {
    let mut p = slice_project("proj-s37", "پروفایلر", "Profiler");
    p.settings.preset = Preset::Weak;
    p
}

fn add_box(p: &mut Project, id: &str, x: f64, color: &str, texture: Option<&str>) {
    let node = Node {
        id: id.into(),
        parent_id: None,
        name: id.into(),
        transform: Transform {
            position: [x, 0.5, 0.0],
            rotation_euler_deg: [0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
        },
        kind: NodeKind::Prop,
        components: vec![
            Component::Mesh {
                shape: MeshShape::Box {
                    size: [1.0, 1.0, 1.0],
                },
            },
            Component::Material {
                color: color.into(),
                roughness: 0.7,
                metalness: 0.0,
                emissive: "#000000".into(),
                emissive_strength: 0.0,
                texture_asset_id: texture.map(|s| s.to_string()),
                transparency: 0.0,
                uv_scale: 1.0,
            },
        ],
        visible: true,
        locked: false,
        tags: vec![],
    };
    p.scenes[0].root_node_ids.push(id.into());
    p.scenes[0].nodes.push(node);
}

fn add_omni(p: &mut Project, id: &str, x: f64) {
    let node = Node {
        id: id.into(),
        parent_id: None,
        name: id.into(),
        transform: Transform {
            position: [x, 3.0, 0.0],
            ..Default::default()
        },
        kind: NodeKind::Light,
        components: vec![Component::Light {
            light_type: "omni".into(),
            color: [1.0, 1.0, 1.0],
            intensity: 1.0,
            range: 8.0,
            shadows: false,
            direction: [0.0, -90.0, 0.0],
        }],
        visible: true,
        locked: false,
        tags: vec![],
    };
    p.scenes[0].root_node_ids.push(id.into());
    p.scenes[0].nodes.push(node);
}

#[test]
fn stage37_budget_rows_match_independent_recount_and_traffic_lights() {
    let mut p = base();
    for i in 0..4 {
        add_box(&mut p, &format!("rep-{i}"), i as f64, "#4dd4c6", None);
    }
    let report = analyze_profiler(&p, None, None, None).unwrap();
    let rc = recount_scene(&p, None, Preset::Weak).unwrap();
    assert_eq!(report.recount, rc);
    assert_eq!(report.recount.instanced_groups, 0);
    // Independent entities/triangles recount over visible nodes + terrain.
    let scene = &p.scenes[0];
    let visible = scene.nodes.iter().filter(|n| n.visible).count() as u32;
    assert_eq!(rc.entities, visible);
    let tris: u32 = scene
        .nodes
        .iter()
        .filter(|n| n.visible)
        .flat_map(|n| n.components.iter())
        .filter_map(|c| match c {
            Component::Mesh { shape } => Some(estimate_triangles(shape)),
            _ => None,
        })
        .sum();
    assert_eq!(rc.triangles, tris);
    // Row actuals equal recount values and statuses follow the 80/100% rules.
    for row in &report.rows {
        let expected = match row.id.as_str() {
            "triangles" => rc.triangles as f64,
            "drawCalls" => rc.draw_calls as f64,
            "entities" => rc.entities as f64,
            "lights" => rc.lights as f64,
            "shadowLights" => rc.shadow_lights as f64,
            "particles" => rc.particles as f64,
            _ => continue,
        };
        assert_eq!(row.actual, expected, "{}", row.id);
        let ratio = expected / row.limit;
        let status = if ratio <= 0.8 {
            "green"
        } else if ratio <= 1.0 {
            "amber"
        } else {
            "red"
        };
        assert_eq!(row.status, status, "{} {}", row.id, row.message_en);
    }
    assert_eq!(report.within_budget, report.red == 0);
    let expected_overall = if report.red > 0 {
        "red"
    } else if report.amber > 0 {
        "amber"
    } else {
        "green"
    };
    assert_eq!(report.overall, expected_overall);
}

#[test]
fn stage37_one_click_fixes_for_light_limits_lod_texture_and_instancing() {
    let mut p = base();
    for i in 0..4 {
        add_box(
            &mut p,
            &format!("rep-{i}"),
            i as f64,
            "#4dd4c6",
            Some("tex-1"),
        );
    }
    for i in 0..6 {
        add_omni(&mut p, &format!("lamp-{i}"), i as f64 * 2.0);
    }
    let sphere = Node {
        id: "ball-1".into(),
        parent_id: None,
        name: "Ball".into(),
        transform: Transform {
            position: [5.0, 1.0, 5.0],
            rotation_euler_deg: [0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
        },
        kind: NodeKind::Prop,
        components: vec![
            Component::Mesh {
                shape: MeshShape::Sphere { radius: 1.0 },
            },
            Component::Material {
                color: "#ffffff".into(),
                roughness: 0.5,
                metalness: 0.0,
                emissive: "#000000".into(),
                emissive_strength: 0.0,
                texture_asset_id: None,
                transparency: 0.0,
                uv_scale: 1.0,
            },
        ],
        visible: true,
        locked: false,
        tags: vec![],
    };
    p.scenes[0].root_node_ids.push("ball-1".into());
    p.scenes[0].nodes.push(sphere);
    let report = analyze_profiler(&p, None, Some(Preset::Weak), None).unwrap();
    let kinds: std::collections::BTreeSet<String> =
        report.fixes.iter().map(|f| f.kind.clone()).collect();
    assert!(kinds.contains("light_limits"), "{kinds:?}");
    assert!(kinds.contains("instancing"), "{kinds:?}");
    assert!(kinds.contains("texture_resize"), "{kinds:?}");
    assert!(kinds.contains("lod"), "{kinds:?}");
    // Instancing fix tags repeated nodes; applying tags reduces draw calls and
    // creates an instanced group in the independent recount.
    let inst = report
        .fixes
        .iter()
        .find(|f| f.kind == "instancing")
        .unwrap();
    assert_eq!(inst.node_ids.len(), 4);
    for cmd in &inst.commands {
        let tags: Vec<String> = cmd["tags"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_string())
            .collect();
        assert!(tags.iter().any(|t| t.starts_with("instanced:")));
        let nid = cmd["nodeId"].as_str().unwrap();
        let node = p.scenes[0].nodes.iter_mut().find(|n| n.id == nid).unwrap();
        node.tags = tags;
    }
    let before_dc = report.recount.draw_calls;
    let after = analyze_profiler(&p, None, Some(Preset::Weak), None).unwrap();
    assert!(after.recount.instanced_groups >= 1);
    assert!(after.recount.draw_calls < before_dc);
    // Light-limits fix commands target extra lights via setVisible.
    let light_fix = report
        .fixes
        .iter()
        .find(|f| f.kind == "light_limits")
        .unwrap();
    assert!(!light_fix.commands.is_empty());
    assert!(light_fix.commands.iter().any(|c| c["type"] == "setVisible"));
    // Texture fix carries the preset pixel cap and node id.
    let tex = report
        .fixes
        .iter()
        .find(|f| f.kind == "texture_resize")
        .unwrap();
    assert_eq!(tex.max_texture_size, 512);
    assert!(tex.commands.is_empty());
}

#[test]
fn stage37_runtime_tolerance_and_authoring_warnings_and_benchmark_signature() {
    let mut p = base();
    for i in 0..4 {
        add_box(&mut p, &format!("rep-{i}"), i as f64, "#4dd4c6", None);
    }
    let est = analyze_profiler(&p, None, None, None).unwrap();
    let rc = &est.recount;
    let matching = ProfilerRuntime {
        source: "play".into(),
        fps: 30.0,
        frame_ms: 33.3,
        draw_calls: rc.draw_calls,
        triangles: rc.triangles,
        texture_bytes: rc.texture_bytes,
        entities: rc.entities,
    };
    let ok = analyze_profiler(&p, None, None, Some(matching)).unwrap();
    assert!(ok.runtime_comparison.available);
    assert!(ok.runtime_comparison.within_tolerance);
    assert_eq!(ok.runtime_comparison.triangles_delta_pct, 0.0);
    assert!(ok
        .rows
        .iter()
        .any(|r| r.id == "runtimeFps" && r.status == "green"));
    let far = ProfilerRuntime {
        source: "play".into(),
        fps: 10.0,
        frame_ms: 100.0,
        draw_calls: rc.draw_calls * 3 + 10,
        triangles: rc.triangles * 4 + 100,
        texture_bytes: 0,
        entities: rc.entities,
    };
    let bad = analyze_profiler(&p, None, None, Some(far)).unwrap();
    assert!(!bad.runtime_comparison.within_tolerance);
    assert!(bad
        .rows
        .iter()
        .any(|r| r.id == "runtimeFps" && r.status == "red"));
    // Benchmark signature deterministic and changes with scene.
    let bench1 = est.benchmark.clone();
    let bench2 = analyze_profiler(&p, None, None, None).unwrap().benchmark;
    assert_eq!(bench1, bench2);
    add_box(&mut p, "extra", 9.0, "#ffb703", None);
    let bench3 = analyze_profiler(&p, None, None, None).unwrap().benchmark;
    assert_ne!(bench1["entities"], bench3["entities"]);
    // Entities over weak cap produce an authoring warning.
    let mut big = base();
    for i in 0..320 {
        add_box(&mut big, &format!("b-{i}"), i as f64, "#cccccc", None);
    }
    let issues = validate_profiler(&big);
    assert!(issues.iter().any(|i| i.code == "PROFILE_ENTITIES_OVER"));
    assert!(issues
        .iter()
        .all(|i| i.severity == ir::IssueSeverity::Warning));
}

#[test]
fn stage37_benchmark_regression_scenes_stay_under_ci_thresholds() {
    // Fixed regression scenes tracked in CI: cheap slice and a procedural city.
    let slice = base();
    let r_slice = analyze_profiler(&slice, None, Some(Preset::Weak), None).unwrap();
    assert!(r_slice.recount.entities <= 80);
    assert!(r_slice.recount.triangles <= 20_000);
    assert!(r_slice.recount.draw_calls <= 120);
    let mut city = base();
    let out = generate_proc(
        &city,
        "city",
        42,
        &ProcParams {
            size: 72.0,
            density: 1.0,
            floors: 6,
            ..ProcParams::default()
        },
        0,
    )
    .unwrap();
    city.scenes[0]
        .root_node_ids
        .push(out.batch.root_node_id.clone());
    city.scenes[0].nodes.extend(out.nodes);
    city.procedural.batches.push(out.batch);
    let r_city_weak = analyze_profiler(&city, None, Some(Preset::Weak), None).unwrap();
    // Generation caps at 70 nodes; profiler metrics must stay in documented bands.
    assert!(r_city_weak.recount.entities <= 120);
    assert!(r_city_weak.recount.triangles <= 100_000);
    assert!(r_city_weak.recount.draw_calls <= 250);
    assert_eq!(r_city_weak.benchmark["preset"], "weak");
}
