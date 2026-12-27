use ir::terrain::*;
use ir::types::Preset;
use ir::*;
use proptest::prelude::*;

fn sample_terrain() -> Terrain {
    Terrain::flat(32, [64.0, 64.0], 6.0, 42)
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

#[test]
fn compressed_grid_roundtrip_hash_and_corruption() {
    let heights = vec![0.1f32, -0.25, 0.5, 0.0];
    let grid = encode_f32_grid(2, 2, &heights);
    assert_eq!(decode_f32_grid(&grid).unwrap(), heights);
    assert_eq!(
        grid.hash,
        ir::hash_bytes(&{
            let mut raw = Vec::new();
            for h in &heights {
                raw.extend_from_slice(&h.to_le_bytes());
            }
            raw
        })
    );
    let mut tampered = grid.clone();
    tampered.data = "AAAA".into();
    assert!(decode_f32_grid(&tampered).is_err());
    let bad_hash = EncodedGrid {
        hash: "0".repeat(64),
        ..grid.clone()
    };
    assert!(decode_f32_grid(&bad_hash).is_err());
    let splat = encode_u8_grid(2, 2, 2, &[255, 0, 128, 127, 0, 255, 0, 255]);
    assert_eq!(
        decode_u8_grid(&splat).unwrap(),
        vec![255, 0, 128, 127, 0, 255, 0, 255]
    );
    let issues = validate_project(&{
        let mut p = slice_project("proj-t", "زمین", "Terrain");
        let t = p.scenes[0].terrain.insert(sample_terrain());
        t.heightmap = tampered;
        p
    });
    assert!(issues.iter().any(|i| i.code == "TERRAIN_CORRUPT"));
    assert!(issues
        .iter()
        .any(|i| i.message_fa.contains("خراب") && i.message_en.contains("corrupt")));
}

#[test]
fn sculpt_brushes_are_deterministic_and_respect_falloff() {
    let mut a = sample_terrain();
    let mut b = sample_terrain();
    let stroke = TerrainSculptStroke {
        mode: "raise".into(),
        dabs: vec![dab(0.0, 0.0, 10.0, 0.4)],
        flatten_height: None,
        ramp: None,
    };
    apply_sculpt(&mut a, &stroke).unwrap();
    apply_sculpt(&mut b, &stroke).unwrap();
    assert_eq!(a.heightmap.hash, b.heightmap.hash);
    assert_eq!(
        content_hash(&slice_with(&a)).unwrap(),
        content_hash(&slice_with(&b)).unwrap()
    );
    assert!(a.height_at(0.0, 0.0) > 2.0);
    assert!(a.height_at(0.0, 0.0) > a.height_at(8.0, 0.0));
    assert_eq!(a.height_at(24.0, 24.0), 0.0);

    let before = a.height_at(0.0, 0.0);
    apply_sculpt(
        &mut a,
        &TerrainSculptStroke {
            mode: "lower".into(),
            dabs: vec![dab(0.0, 0.0, 10.0, 0.5)],
            flatten_height: None,
            ramp: None,
        },
    )
    .unwrap();
    assert!(a.height_at(0.0, 0.0) < before);

    let mut smooth_target = sample_terrain();
    apply_sculpt(
        &mut smooth_target,
        &TerrainSculptStroke {
            mode: "raise".into(),
            dabs: vec![dab(4.0, 4.0, 4.0, 0.8)],
            flatten_height: None,
            ramp: None,
        },
    )
    .unwrap();
    let peak = smooth_target.height_at(4.0, 4.0);
    apply_sculpt(
        &mut smooth_target,
        &TerrainSculptStroke {
            mode: "smooth".into(),
            dabs: vec![dab(4.0, 4.0, 5.0, 0.8)],
            flatten_height: None,
            ramp: None,
        },
    )
    .unwrap();
    assert!(smooth_target.height_at(4.0, 4.0) < peak);

    let mut flat = sample_terrain();
    apply_sculpt(
        &mut flat,
        &TerrainSculptStroke {
            mode: "flatten".into(),
            dabs: vec![dab(0.0, 0.0, 12.0, 1.0)],
            flatten_height: Some(0.5),
            ramp: None,
        },
    )
    .unwrap();
    assert!((flat.height_at(0.0, 0.0) - 3.0).abs() < 0.5);

    let mut ramp = sample_terrain();
    apply_sculpt(
        &mut ramp,
        &TerrainSculptStroke {
            mode: "ramp".into(),
            dabs: vec![],
            flatten_height: None,
            ramp: Some(TerrainRamp {
                start: [-10.0, 0.0],
                end: [10.0, 0.0],
                width: 6.0,
                height_start: -0.2,
                height_end: 0.4,
                falloff: 0.5,
                strength: 1.0,
            }),
        },
    )
    .unwrap();
    let left = ramp.height_at(-10.0, 0.0);
    let right = ramp.height_at(10.0, 0.0);
    assert!(left < right - 1.0, "ramp should rise: {left} -> {right}");

    let mut sym = sample_terrain();
    apply_sculpt(
        &mut sym,
        &TerrainSculptStroke {
            mode: "raise".into(),
            dabs: vec![TerrainDab {
                center: [5.0, 0.0],
                radius: 5.0,
                strength: 0.5,
                falloff: 0.5,
                mirror_x: true,
            }],
            flatten_height: None,
            ramp: None,
        },
    )
    .unwrap();
    assert!((sym.height_at(5.0, 0.0) - sym.height_at(-5.0, 0.0)).abs() < 1e-3);

    // Non-finite and oversized inputs fail with messages, never panic.
    let mut bad = TerrainDab {
        center: [f64::NAN, 0.0],
        ..dab(0.0, 0.0, 2.0, 0.2)
    };
    bad.center[0] = f64::NAN;
    assert!(apply_sculpt(
        &mut a,
        &TerrainSculptStroke {
            mode: "raise".into(),
            dabs: vec![bad],
            flatten_height: None,
            ramp: None,
        }
    )
    .is_err());
}

fn slice_with(t: &Terrain) -> Project {
    let mut p = slice_project("proj-t", "زمین", "Terrain");
    p.scenes[0].terrain = Some(t.clone());
    p
}

#[test]
fn paint_blends_layers_and_normalises_and_erases() {
    let mut t = sample_terrain();
    let layers = t.layers.len();
    apply_paint(
        &mut t,
        &TerrainPaintStroke {
            layer: 1,
            dabs: vec![dab(0.0, 0.0, 10.0, 1.0)],
            erase: false,
            opacity: 1.0,
        },
    )
    .unwrap();
    let splat = t.splat(layers).unwrap();
    let cell_at = |x: f64, z: f64| {
        let res = t.resolution as usize;
        let ix = (((x / t.size[0] + 0.5) * (res - 1) as f64).round() as usize).min(res - 1);
        let iz = (((z / t.size[1] + 0.5) * (res - 1) as f64).round() as usize).min(res - 1);
        let base = (iz * res + ix) * layers;
        splat[base..base + layers].to_vec()
    };
    let painted = cell_at(0.0, 0.0);
    assert!(painted[1] > 200, "rock should dominate centre: {painted:?}");
    for c in painted.chunks_exact(layers) {
        let sum: u32 = c.iter().map(|v| *v as u32).sum();
        assert_eq!(sum, 255, "weights must sum to 255, got {sum}");
    }
    assert_eq!(cell_at(24.0, 24.0), vec![255, 0, 0]);

    apply_paint(
        &mut t,
        &TerrainPaintStroke {
            layer: 1,
            dabs: vec![dab(0.0, 0.0, 10.0, 1.0)],
            erase: true,
            opacity: 1.0,
        },
    )
    .unwrap();
    let erased = t.splat(layers).unwrap();
    let res = t.resolution as usize;
    let ix = (res - 1) / 2;
    let base = (ix * res + ix) * layers;
    assert!(
        erased[base] > 230,
        "erasing rock restores grass layer: {erased:?}"
    );
    assert!(erased[base + 1] < 25, "rock should be nearly erased");
    assert_eq!(
        erased[base] as u32 + erased[base + 1] as u32 + erased[base + 2] as u32,
        255
    );
}

#[test]
fn layers_max_eight_and_weights_preserved_by_id() {
    let mut t = sample_terrain();
    let mut layers = default_layers();
    assert!(set_layers(&mut t, layers.clone()).is_ok());
    for i in 3..9 {
        layers.push(TerrainLayer {
            id: format!("layer-extra-{i}"),
            name_fa: format!("لایهٔ {i}"),
            name_en: format!("Layer {i}"),
            texture_asset_id: None,
            color: [0.5, 0.5, 0.5],
            tiling: 4.0,
            normal_detail: 0.5,
            roughness: 0.85,
            scatter_kind: String::new(),
        });
    }
    assert!(set_layers(&mut t, layers.clone())
        .unwrap_err()
        .contains("8"));
    let five = default_layers()[..2].to_vec();
    set_layers(&mut t, five.clone()).unwrap();
    let splat = t.splat(2).unwrap();
    let res = t.resolution as usize;
    assert_eq!(splat[(res * res / 2) * 2], 255);
    // Removing/re-adding keeps weights by id.
    let mut reordered = five.clone();
    reordered.insert(
        0,
        TerrainLayer {
            id: "layer-new".into(),
            ..TerrainLayer::default()
        },
    );
    set_layers(&mut t, reordered.clone()).unwrap();
    let after = t.splat(3).unwrap();
    assert_eq!(after[(res * res / 2) * 3], 0, "new layer starts empty");
    assert_eq!(
        after[(res * res / 2) * 3 + 1],
        255,
        "grass weight preserved"
    );
}

#[test]
fn flatten_pad_and_auto_paint_and_scatter_hook() {
    let mut t = sample_terrain();
    generate_terrain(&mut t, "island", 99, 0.9, 2).unwrap();
    let original_mid = t.height_at(7.5, -2.0);
    let original_out = t.height_at(12.0, -2.0);
    let target = flatten_pad_target(&t, 1.5);
    flatten_pad(&mut t, [3.0, -2.0], 5.0, 4.0, target).unwrap();
    assert!((t.height_at(3.0, -2.0) - 1.5).abs() < 0.25);
    assert!((t.height_at(5.5, -2.0) - 1.5).abs() < 0.25);
    let blend = t.height_at(7.5, -2.0);
    assert!((blend - 1.5).abs() < (original_mid - 1.5).abs().max(0.05));
    assert!((t.height_at(12.0, -2.0) - original_out).abs() < 0.05);

    auto_paint_terrain(&mut t, 30.0, -0.5).unwrap();
    let layers = t.layers.len();
    let _ = t.splat(layers).unwrap();
    let grass = scatter_points(&t, "grass", 64);
    let rock = scatter_points(&t, "rock", 64);
    assert_eq!(grass.len(), scatter_points(&t, "grass", 64).len());
    // seed change alters or keeps deterministically, never panics
    let mut t2 = t.clone();
    t2.scatter.seed = 12345;
    let grass2 = scatter_points(&t2, "grass", 64);
    assert!(grass.len() <= 64 && rock.len() <= 64 && grass2.len() <= 64);
}

#[test]
fn generators_seeded_deterministic_and_erosion() {
    let mut a = sample_terrain();
    let mut b = sample_terrain();
    for preset in ["hills", "canyon", "island"] {
        let mut h1 = sample_terrain();
        let mut h2 = sample_terrain();
        let mut h3 = sample_terrain();
        generate_terrain(&mut h1, preset, 7, 0.8, 3).unwrap();
        generate_terrain(&mut h2, preset, 7, 0.8, 3).unwrap();
        generate_terrain(&mut h3, preset, 8, 0.8, 3).unwrap();
        assert_eq!(
            h1.heightmap.hash, h2.heightmap.hash,
            "{preset} deterministic"
        );
        assert_ne!(
            h1.heightmap.hash, h3.heightmap.hash,
            "{preset} seed matters"
        );
        assert!(
            h1.heights().unwrap().iter().any(|v| v.abs() > 0.05),
            "{preset} has relief"
        );
    }
    generate_terrain(&mut a, "hills", 5, 0.7, 0).unwrap();
    generate_terrain(&mut b, "hills", 5, 0.7, 4).unwrap();
    assert_ne!(a.heightmap.hash, b.heightmap.hash, "erosion changes output");
    assert!(generate_terrain(&mut a, "volcano", 1, 0.5, 0).is_err());
    assert!(generate_terrain(&mut a, "hills", 1, 5.0, 0).is_err());
}

#[test]
fn preset_budget_caps_weak_and_warns_specifics() {
    let t = Terrain::flat(128, [64.0, 64.0], 6.0, 1);
    let weak = t.budget(Preset::Weak);
    assert_eq!(weak.effective_resolution, 32);
    assert_eq!(weak.triangles, 2 * 31 * 31);
    assert!(!weak.triangles_over);
    let ultra = t.budget(Preset::Ultra);
    assert_eq!(ultra.effective_resolution, 128);
    assert_eq!(ultra.triangles, 2 * 127 * 127);
    assert!(!ultra.triangles_over);

    let mut textured = Terrain::flat(64, [64.0, 64.0], 6.0, 1);
    let mut layers = default_layers();
    for i in 3..6 {
        layers.push(TerrainLayer {
            id: format!("layer-tex-{i}"),
            name_fa: "بافت".into(),
            name_en: "Texture".into(),
            texture_asset_id: None,
            color: [0.5, 0.5, 0.5],
            tiling: 4.0,
            normal_detail: 0.5,
            roughness: 0.85,
            scatter_kind: String::new(),
        });
    }
    set_layers(&mut textured, layers).unwrap();
    for l in textured.layers.iter_mut() {
        l.texture_asset_id = Some("asset-tex".into());
    }
    let weak_tex = textured.budget(Preset::Weak);
    assert!(weak_tex.texture_over, "6 layers * 1MB > 4MB");
    let warnings_fa_en = weak_tex.warnings();
    assert!(!warnings_fa_en.is_empty());
    assert!(warnings_fa_en[0].0.contains("بافت") && warnings_fa_en[0].1.contains("texture"));
}

#[test]
fn resample_is_deterministic_and_preserves_shape() {
    let mut t = sample_terrain();
    generate_terrain(&mut t, "hills", 3, 0.7, 1).unwrap();
    let mut a = t.clone();
    let mut b = t.clone();
    resample_terrain(&mut a, 64).unwrap();
    resample_terrain(&mut b, 64).unwrap();
    assert_eq!(a.heightmap.hash, b.heightmap.hash);
    assert_eq!(a.splat(3).unwrap().len(), 64 * 64 * 3);
    assert_eq!(a.holes().unwrap().len(), 64 * 64);
    let center_a = a.height_at(0.0, 0.0);
    let center_t = t.height_at(0.0, 0.0);
    assert!((center_a - center_t).abs() < 0.6);
    assert!(resample_terrain(&mut a, 8).is_err());
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(16))]

    #[test]
    fn random_sculpt_and_paint_strokes_roundtrip_deterministically(
        ops in proptest::collection::vec(
            (0u8..5, -20.0f64..20.0, -20.0f64..20.0, 1.0f64..15.0, 0.05f64..0.8),
            1..6
        )
    ) {
        let base = sample_terrain();
        let mut a = base.clone();
        let mut b = base.clone();
        for (kind, x, z, r, s) in &ops {
            match kind {
                0 => {
                    let stroke = TerrainSculptStroke {
                        mode: "raise".into(),
                        dabs: vec![dab(*x, *z, *r, *s)],
                        flatten_height: None,
                        ramp: None,
                    };
                    apply_sculpt(&mut a, &stroke).unwrap();
                    apply_sculpt(&mut b, &stroke).unwrap();
                }
                1 => {
                    let stroke = TerrainSculptStroke {
                        mode: "lower".into(),
                        dabs: vec![dab(*x, *z, *r, *s)],
                        flatten_height: None,
                        ramp: None,
                    };
                    apply_sculpt(&mut a, &stroke).unwrap();
                    apply_sculpt(&mut b, &stroke).unwrap();
                }
                2 => {
                    let stroke = TerrainSculptStroke {
                        mode: "smooth".into(),
                        dabs: vec![dab(*x, *z, *r, *s)],
                        flatten_height: None,
                        ramp: None,
                    };
                    apply_sculpt(&mut a, &stroke).unwrap();
                    apply_sculpt(&mut b, &stroke).unwrap();
                }
                3 => {
                    let stroke = TerrainPaintStroke {
                        layer: 1,
                        dabs: vec![dab(*x, *z, *r, *s)],
                        erase: false,
                        opacity: 0.8,
                    };
                    apply_paint(&mut a, &stroke).unwrap();
                    apply_paint(&mut b, &stroke).unwrap();
                }
                _ => {
                    let stroke = TerrainPaintStroke {
                        layer: 0,
                        dabs: vec![dab(*x, *z, *r, *s)],
                        erase: true,
                        opacity: 0.5,
                    };
                    apply_paint(&mut a, &stroke).unwrap();
                    apply_paint(&mut b, &stroke).unwrap();
                }
            }
        }
        prop_assert_eq!(&a.heightmap.hash, &b.heightmap.hash);
        prop_assert_eq!(&a.splat(3).unwrap(), &b.splat(3).unwrap());
        let heights = a.heights().unwrap();
        prop_assert!(heights.iter().all(|h| h.is_finite() && h.abs() <= 1.0));
        let splat = a.splat(3).unwrap();
        for cell in splat.chunks_exact(3) {
            let sum: u32 = cell.iter().map(|v| *v as u32).sum();
            prop_assert_eq!(sum, 255);
        }
        prop_assert!(content_hash(&slice_with(&a)).is_ok());
    }
}
