use command_bus::{apply_command, Actor, Command, CommandBus};
use ir::terrain::*;
use ir::*;
use proptest::prelude::*;

fn hash(p: &Project) -> String {
    content_hash(p).unwrap()
}

fn terrain_cmd() -> Command {
    Command::CreateTerrain {
        scene_id: None,
        resolution: 32,
        size: [64.0, 64.0],
        height_scale: 6.0,
        seed: 11,
    }
}

fn dab(x: f64, z: f64, radius: f64, strength: f64) -> TerrainDab {
    TerrainDab {
        center: [x, z],
        radius,
        strength,
        falloff: 0.5,
        mirror_x: false,
    }
}

fn assert_inverse_roundtrip(setup: impl Fn(&mut Project), cmd: Command) -> Vec<Command> {
    let mut p = slice_project("proj-bus10", "زمین", "Terrain");
    setup(&mut p);
    let before = hash(&p);
    let inverse = apply_command(&mut p, &cmd).unwrap();
    assert_ne!(hash(&p), before, "{} should change project", cmd.kind());
    for inv in inverse.clone().into_iter().rev() {
        apply_command(&mut p, &inv).unwrap();
    }
    assert_eq!(
        hash(&p),
        before,
        "inverse of {} must restore exact hash",
        cmd.kind()
    );
    inverse
}

fn with_terrain(p: &mut Project) {
    apply_command(p, &terrain_cmd()).unwrap();
}

#[test]
fn terrain_commands_inverse_restore_exact_hash() {
    let create_inv = assert_inverse_roundtrip(|_| {}, terrain_cmd());
    assert_eq!(create_inv.len(), 1);
    assert_inverse_roundtrip(with_terrain, Command::DeleteTerrain { scene_id: None });
    assert_inverse_roundtrip(
        with_terrain,
        Command::TerrainSculpt {
            scene_id: None,
            stroke: TerrainSculptStroke {
                mode: "raise".into(),
                dabs: vec![dab(0.0, 0.0, 8.0, 0.5)],
                flatten_height: None,
                ramp: None,
            },
        },
    );
    assert_inverse_roundtrip(
        with_terrain,
        Command::TerrainPaint {
            scene_id: None,
            stroke: TerrainPaintStroke {
                layer: 1,
                dabs: vec![dab(0.0, 0.0, 9.0, 1.0)],
                erase: false,
                opacity: 0.9,
            },
        },
    );
    assert_inverse_roundtrip(
        with_terrain,
        Command::TerrainHoleBrush {
            scene_id: None,
            dabs: vec![dab(6.0, 6.0, 4.0, 1.0)],
            hole: true,
        },
    );
    assert_inverse_roundtrip(
        with_terrain,
        Command::TerrainFlattenPad {
            scene_id: None,
            center: Some([4.0, -3.0]),
            radius: 5.0,
            blend_radius: 3.0,
            target_height: Some(1.0),
            node_id: None,
        },
    );
    let stream_id = {
        let mut q = slice_project("proj-bus10", "زمین", "Terrain");
        with_terrain(&mut q);
        q.scenes[0].nodes[0].id.clone()
    };
    assert_inverse_roundtrip(
        with_terrain,
        Command::TerrainFlattenPad {
            scene_id: None,
            center: None,
            radius: 4.0,
            blend_radius: 2.0,
            target_height: None,
            node_id: Some(stream_id),
        },
    );
    assert_inverse_roundtrip(
        with_terrain,
        Command::TerrainGenerate {
            scene_id: None,
            preset: "hills".into(),
            seed: 5,
            amplitude: 0.7,
            erosion_passes: 2,
        },
    );
    assert_inverse_roundtrip(
        |p| {
            with_terrain(p);
            apply_command(
                p,
                &Command::TerrainGenerate {
                    scene_id: None,
                    preset: "hills".into(),
                    seed: 3,
                    amplitude: 0.9,
                    erosion_passes: 1,
                },
            )
            .unwrap();
        },
        Command::TerrainAutoPaint {
            scene_id: None,
            slope_threshold_deg: 25.0,
            water_level: 0.5,
        },
    );
    assert_inverse_roundtrip(
        with_terrain,
        Command::TerrainSetResolution {
            scene_id: None,
            resolution: 64,
        },
    );
    let mut layers = default_layers();
    layers[0].color = [0.2, 0.7, 0.3];
    layers.push(TerrainLayer {
        id: "layer-clay".into(),
        name_fa: "رس".into(),
        name_en: "Clay".into(),
        texture_asset_id: None,
        color: [0.7, 0.4, 0.3],
        tiling: 5.0,
        normal_detail: 0.4,
        roughness: 0.9,
        scatter_kind: String::new(),
    });
    assert_inverse_roundtrip(
        with_terrain,
        Command::TerrainSetLayers {
            scene_id: None,
            layers,
        },
    );
    assert_inverse_roundtrip(
        with_terrain,
        Command::TerrainSetScatter {
            scene_id: None,
            scatter: TerrainScatter {
                enabled: true,
                grass_density: 0.8,
                rock_density: 0.2,
                seed: 99,
            },
        },
    );
}

#[test]
fn sculpt_inverse_uses_tile_deltas_not_full_copies() {
    let mut p = slice_project("proj-tile", "زمین", "Terrain");
    apply_command(
        &mut p,
        &Command::CreateTerrain {
            scene_id: None,
            resolution: 64,
            size: [64.0, 64.0],
            height_scale: 6.0,
            seed: 1,
        },
    )
    .unwrap();
    let inverse = apply_command(
        &mut p,
        &Command::TerrainSculpt {
            scene_id: None,
            stroke: TerrainSculptStroke {
                mode: "raise".into(),
                dabs: vec![dab(0.0, 0.0, 4.0, 0.4)],
                flatten_height: None,
                ramp: None,
            },
        },
    )
    .unwrap();
    let Command::TerrainRestoreGrid {
        grid,
        tile_size,
        tiles,
        ..
    } = &inverse[0]
    else {
        panic!("expected tile restore inverse");
    };
    assert_eq!(grid, "heightmap");
    assert_eq!(*tile_size, 8);
    let total_tiles = (64u32.div_ceil(*tile_size)).pow(2);
    assert!(
        tiles.len() < (total_tiles as usize) / 2,
        "small dab should touch only a few tiles: {} of {total_tiles}",
        tiles.len()
    );
    for tile in tiles {
        assert!(tile.width <= *tile_size && tile.height <= *tile_size);
    }
    // Applying inverse restores exact prior hash.
    let before_sculpt = {
        let mut q = p.clone();
        for inv in inverse.iter().rev() {
            apply_command(&mut q, inv).unwrap();
        }
        hash(&q)
    };
    for inv in inverse {
        apply_command(&mut p, &inv).unwrap();
    }
    assert_eq!(hash(&p), before_sculpt);
}

#[test]
fn coalesced_sculpt_strokes_are_one_undo_step() {
    let mut bus = CommandBus::new(slice_project("proj-stroke", "زمین", "Terrain"));
    bus.apply(Actor::user(), terrain_cmd(), true).unwrap();
    let before = bus.project_hash();
    for i in 0..6 {
        let cmd = Command::TerrainSculpt {
            scene_id: None,
            stroke: TerrainSculptStroke {
                mode: "raise".into(),
                dabs: vec![dab(i as f64, 0.0, 5.0, 0.25)],
                flatten_height: None,
                ramp: None,
            },
        };
        let mut txn = bus.begin(Actor::user());
        txn.set_coalesce_key(Some("terrain-sculpt:proj:paint-1".into()));
        txn.stage(cmd).unwrap();
        txn.commit(&mut bus, true).unwrap();
    }
    assert_eq!(bus.undo_depth(), 2, "create + one coalesced stroke");
    let after = bus.project_hash();
    assert_ne!(after, before);
    bus.undo().unwrap();
    assert_eq!(bus.project_hash(), before, "one undo removes whole stroke");
    bus.redo().unwrap();
    assert_eq!(bus.project_hash(), after);
}

#[test]
fn broad_terrain_commands_need_confirmation_with_bilingual_copy() {
    let mut bus = CommandBus::new(slice_project("proj-confirm", "زمین", "Terrain"));
    let none = bus.project_hash();
    bus.apply(Actor::user(), terrain_cmd(), true).unwrap();
    let before = bus.project_hash();
    let broad = [
        Command::DeleteTerrain { scene_id: None },
        Command::TerrainGenerate {
            scene_id: None,
            preset: "canyon".into(),
            seed: 4,
            amplitude: 0.8,
            erosion_passes: 1,
        },
        Command::TerrainAutoPaint {
            scene_id: None,
            slope_threshold_deg: 30.0,
            water_level: 0.0,
        },
        Command::TerrainSetResolution {
            scene_id: None,
            resolution: 64,
        },
    ];
    for cmd in broad {
        let err = bus.apply(Actor::user(), cmd.clone(), false).unwrap_err();
        assert_eq!(err.code, "CONFIRMATION_REQUIRED", "{}", cmd.kind());
        assert!(!err.message_fa.is_empty() && !err.message_en.is_empty());
        assert_eq!(bus.project_hash(), before);
        let outcome = bus
            .apply(Actor::agent("terrain_tool", 12), cmd, true)
            .unwrap();
        assert!(!outcome.diff.summary_fa.is_empty());
        assert!(!outcome.diff.summary_en.is_empty());
        assert!(outcome
            .diff
            .changed_fields
            .iter()
            .any(|c| c.field == "terrain" && !c.label_fa.is_empty() && !c.label_en.is_empty()));
        bus.undo().unwrap();
        assert_eq!(bus.project_hash(), before);
    }
    assert_ne!(before, none);
}

#[test]
fn internal_terrain_inverse_commands_are_rejected() {
    let mut bus = CommandBus::new(slice_project("proj-int", "زمین", "Terrain"));
    bus.apply(Actor::user(), terrain_cmd(), true).unwrap();
    let before = bus.project_hash();
    for cmd in [
        Command::RestoreTerrain {
            scene_id: None,
            terrain: None,
        },
        Command::TerrainRestoreGrid {
            scene_id: None,
            grid: "heightmap".into(),
            tile_size: 8,
            channels: 1,
            tiles: vec![],
        },
    ] {
        let err = bus
            .apply(Actor::agent("terrain_tool", 1), cmd, true)
            .unwrap_err();
        assert_eq!(err.code, "INTERNAL_COMMAND");
        assert_eq!(bus.project_hash(), before);
    }
}

#[test]
fn corrupt_terrain_tiles_fail_atomically_with_bilingual_error() {
    let mut bus = CommandBus::new(slice_project("proj-corrupt", "زمین", "Terrain"));
    bus.apply(Actor::user(), terrain_cmd(), true).unwrap();
    let before = bus.project_hash();
    let bad = Command::TerrainRestoreGrid {
        scene_id: None,
        grid: "heightmap".into(),
        tile_size: 8,
        channels: 1,
        tiles: vec![command_bus::command::TerrainGridTile {
            x: 0,
            y: 0,
            width: 4,
            height: 4,
            data: "!!!not-base64!!!".into(),
        }],
    };
    let mut p = bus.project().clone();
    let err = apply_command(&mut p, &bad).unwrap_err();
    assert_eq!(err.code, "TERRAIN_TILE");
    assert!(err.message_fa.contains("تکه") && err.message_en.contains("tile"));
    assert_eq!(bus.project_hash(), before);
    let bus_err = bus
        .apply(Actor::agent("terrain_tool", 1), bad, true)
        .unwrap_err();
    assert_eq!(bus_err.code, "INTERNAL_COMMAND");
    assert_eq!(bus.project_hash(), before);
}

#[test]
fn terrain_diff_and_budget_delta_are_reported() {
    let mut bus = CommandBus::new(slice_project("proj-diff", "زمین", "Terrain"));
    let outcome = bus.apply(Actor::user(), terrain_cmd(), true).unwrap();
    assert_eq!(outcome.diff.budget_delta.terrain_triangles_delta, 1922);
    assert!(outcome
        .diff
        .human_en
        .iter()
        .any(|s| s.contains("Terrain added")));
    assert!(outcome.diff.human_fa.iter().any(|s| s.contains("زمین")));
    let sculpt = bus
        .apply(
            Actor::user(),
            Command::TerrainSculpt {
                scene_id: None,
                stroke: TerrainSculptStroke {
                    mode: "raise".into(),
                    dabs: vec![dab(0.0, 0.0, 6.0, 0.4)],
                    flatten_height: None,
                    ramp: None,
                },
            },
            true,
        )
        .unwrap();
    assert!(sculpt
        .diff
        .human_en
        .iter()
        .any(|s| s.contains("Terrain heights change")));
    assert!(sculpt.diff.human_fa.iter().any(|s| s.contains("ارتفاع")));
    // Verify agent actor is recorded in audit with tool/cost.
    let audit = bus.audit_entries().last().unwrap();
    assert_eq!(audit.actor_kind, "user");
    let agent_out = bus
        .apply(
            Actor::agent("terrain_paint", 14),
            Command::TerrainPaint {
                scene_id: None,
                stroke: TerrainPaintStroke {
                    layer: 2,
                    dabs: vec![dab(1.0, 1.0, 6.0, 1.0)],
                    erase: false,
                    opacity: 0.8,
                },
            },
            true,
        )
        .unwrap();
    assert_eq!(agent_out.audit.actor_kind, "agent");
    assert_eq!(agent_out.audit.tool.as_deref(), Some("terrain_paint"));
    assert_eq!(agent_out.audit.token_cost, Some(14));
    assert!(bus.history_summary().undo_label_en.is_some());
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(12))]

    #[test]
    fn random_terrain_command_sequences_undo_redo_exact(
        ops in proptest::collection::vec(
            (0u8..5, -20.0f64..20.0, -20.0f64..20.0, 2.0f64..10.0, 0.1f64..0.8),
            1..7
        )
    ) {
        let initial_project = slice_project("proj-prop", "زمین", "Terrain");
        let initial = hash(&initial_project);
        let mut bus = CommandBus::new(initial_project);
        bus.apply(Actor::user(), terrain_cmd(), true).unwrap();
        let mut hashes = Vec::new();
        for (kind, x, z, r, s) in &ops {
            let cmd = match kind {
                0 => Command::TerrainSculpt {
                    scene_id: None,
                    stroke: TerrainSculptStroke {
                        mode: "raise".into(),
                        dabs: vec![dab(*x, *z, *r, *s)],
                        flatten_height: None,
                        ramp: None,
                    },
                },
                1 => Command::TerrainSculpt {
                    scene_id: None,
                    stroke: TerrainSculptStroke {
                        mode: "smooth".into(),
                        dabs: vec![dab(*x, *z, *r, *s)],
                        flatten_height: None,
                        ramp: None,
                    },
                },
                2 => Command::TerrainPaint {
                    scene_id: None,
                    stroke: TerrainPaintStroke {
                        layer: 1,
                        dabs: vec![dab(*x, *z, *r, *s)],
                        erase: false,
                        opacity: 0.8,
                    },
                },
                3 => Command::TerrainPaint {
                    scene_id: None,
                    stroke: TerrainPaintStroke {
                        layer: 1,
                        dabs: vec![dab(*x, *z, *r, *s)],
                        erase: true,
                        opacity: 0.6,
                    },
                },
                _ => Command::TerrainHoleBrush {
                    scene_id: None,
                    dabs: vec![dab(*x, *z, *r, 1.0)],
                    hole: true,
                },
            };
            bus.apply(Actor::user(), cmd, true).unwrap();
            hashes.push(bus.project_hash());
        }
        let final_hash = hashes.last().unwrap().clone();
        while bus.can_undo() {
            bus.undo().unwrap();
        }
        prop_assert_eq!(bus.project_hash(), initial);
        while bus.can_redo() {
            bus.redo().unwrap();
        }
        prop_assert_eq!(bus.project_hash(), final_hash);
    }
}
