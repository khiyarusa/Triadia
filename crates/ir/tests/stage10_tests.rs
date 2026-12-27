use ir::terrain::*;
use ir::types::Preset;

fn flat() -> Terrain {
    Terrain::flat(32, [32.0, 32.0], 8.0, 7)
}

#[test]
fn terrain_grids_are_compressed_hashed_and_corruption_is_rejected() {
    let mut t = flat();
    assert_eq!(t.heights().unwrap().len(), 32 * 32);
    assert_eq!(t.splat(3).unwrap().len(), 32 * 32 * 3);
    assert_eq!(t.holes().unwrap().len(), 32 * 32);
    let h = t.heightmap.clone();
    assert_eq!(h.encoding, "f32le-zlib-b64");
    assert!(h.data.len() < 32 * 32 * 4);
    assert!(!h.hash.is_empty());
    // Corrupt data hash mismatch is rejected.
    let mut bad = t.clone();
    bad.heightmap.hash = "00".repeat(32);
    assert!(bad.heights().is_err());
    // Corrupt base64 is rejected.
    bad.heightmap.hash = h.hash.clone();
    bad.heightmap.data = "not-base64!!".into();
    assert!(bad.heights().is_err());
    // Corrupt splat too.
    let mut bad_splat = t.clone();
    bad_splat.splat.data = bad_splat.splat.data.chars().rev().collect();
    assert!(bad_splat.splat(3).is_err());
    t.heightmap.hash = ir::hash_bytes(&[1, 2, 3]);
    assert!(t.heights().is_err());
}

#[test]
fn sculpt_brushes_are_deterministic_and_apply_falloff_symmetry() {
    let mk = || flat();
    let stroke = TerrainSculptStroke {
        mode: "raise".into(),
        dabs: vec![TerrainDab {
            center: [0.0, 0.0],
            radius: 8.0,
            strength: 0.5,
            falloff: 0.5,
            mirror_x: false,
        }],
        flatten_height: None,
        ramp: None,
    };
    let mut a = mk();
    let mut b = mk();
    apply_sculpt(&mut a, &stroke).unwrap();
    apply_sculpt(&mut b, &stroke).unwrap();
    assert_eq!(a.heightmap, b.heightmap);
    let ha = a.heights().unwrap();
    // Centre rose, far corner unchanged.
    assert!(ha[16 * 32 + 16] > 0.4);
    assert_eq!(ha[0], 0.0);
    assert!(ir::validate_project(&{
        let mut p = ir::blank_project("p", "زمین", "Terrain");
        p.scenes[0].terrain = Some(a.clone());
        p
    })
    .iter()
    .all(|i| i.code != "TERRAIN_CORRUPT"));

    // Lower then smooth/flatten/ramp all deterministic.
    let mut lower = a.clone();
    apply_sculpt(
        &mut lower,
        &TerrainSculptStroke {
            mode: "lower".into(),
            dabs: vec![TerrainDab {
                center: [0.0, 0.0],
                radius: 8.0,
                strength: 0.4,
                falloff: 0.5,
                mirror_x: false,
            }],
            flatten_height: None,
            ramp: None,
        },
    )
    .unwrap();
    assert!(lower.heights().unwrap()[16 * 32 + 16] < ha[16 * 32 + 16]);

    let mut flattened = a.clone();
    apply_sculpt(
        &mut flattened,
        &TerrainSculptStroke {
            mode: "flatten".into(),
            dabs: vec![TerrainDab {
                center: [0.0, 0.0],
                radius: 12.0,
                strength: 1.0,
                falloff: 0.2,
                mirror_x: false,
            }],
            flatten_height: Some(0.25),
            ramp: None,
        },
    )
    .unwrap();
    let hf = flattened.heights().unwrap();
    assert!(
        (hf[16 * 32 + 16] - 0.25).abs() < 0.01,
        "hf={}",
        hf[16 * 32 + 16]
    );

    let ramp_stroke = TerrainSculptStroke {
        mode: "ramp".into(),
        dabs: Vec::new(),
        flatten_height: None,
        ramp: Some(TerrainRamp {
            start: [-10.0, 0.0],
            end: [10.0, 0.0],
            width: 5.0,
            height_start: -0.3,
            height_end: 0.6,
            falloff: 0.3,
            strength: 1.0,
        }),
    };
    let mut r1 = flat();
    let mut r2 = flat();
    apply_sculpt(&mut r1, &ramp_stroke).unwrap();
    apply_sculpt(&mut r2, &ramp_stroke).unwrap();
    assert_eq!(r1.heightmap, r2.heightmap);
    let hr = r1.heights().unwrap();
    assert!(hr[16 * 32 + 5] < hr[16 * 32 + 26]);

    // Symmetry mirror_x changes both sides identically.
    let mut sym = Terrain::flat(32, [32.0, 32.0], 8.0, 7);
    apply_sculpt(
        &mut sym,
        &TerrainSculptStroke {
            mode: "raise".into(),
            dabs: vec![TerrainDab {
                center: [-8.0, 0.0],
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
    let hs = sym.heights().unwrap();
    let left = ((0.0f64 - (-8.0)) / (32.0f64 / 31.0)).round() as usize + 16 * 32;
    let right = ((8.0f64) / (32.0f64 / 31.0)).round() as usize + 16 * 32;
    assert!(hs[left] > 0.3 && hs[right] > 0.3);
}

#[test]
fn paint_keeps_weights_normalised_and_scatter_follows_paint() {
    let mut t = flat();
    apply_paint(
        &mut t,
        &TerrainPaintStroke {
            layer: 1,
            dabs: vec![TerrainDab {
                center: [0.0, 0.0],
                radius: 10.0,
                strength: 1.0,
                falloff: 0.4,
                mirror_x: false,
            }],
            erase: false,
            opacity: 1.0,
        },
    )
    .unwrap();
    let splat = t.splat(3).unwrap();
    for cell in splat.chunks_exact(3) {
        assert_eq!(cell.iter().map(|v| *v as u32).sum::<u32>(), 255);
    }
    let center = 16 * 32 + 16;
    assert!(splat[center * 3 + 1] > 200);
    let rock_before = scatter_points(&t, "rock", 2000).len();
    let grass_before = scatter_points(&t, "grass", 2000).len();
    assert!(rock_before > 0);
    assert!(grass_before > rock_before);
    // Erase restores base layer and reduces rock scatter.
    apply_paint(
        &mut t,
        &TerrainPaintStroke {
            layer: 1,
            dabs: vec![TerrainDab {
                center: [0.0, 0.0],
                radius: 10.0,
                strength: 1.0,
                falloff: 0.4,
                mirror_x: false,
            }],
            erase: true,
            opacity: 1.0,
        },
    )
    .unwrap();
    assert!(scatter_points(&t, "rock", 2000).len() < rock_before);
    // Out-of-range layer is a clean error.
    let mut err = flat();
    assert!(apply_paint(
        &mut err,
        &TerrainPaintStroke {
            layer: 9,
            dabs: vec![],
            erase: false,
            opacity: 1.0
        }
    )
    .is_err());
}

#[test]
fn generators_are_seeded_bounded_and_auto_paint_marks_slopes() {
    for kind in ["hills", "canyon", "island"] {
        let mut a = flat();
        let mut b = flat();
        apply_sculpt(
            &mut a,
            &TerrainSculptStroke {
                mode: "raise".into(),
                dabs: vec![TerrainDab {
                    center: [0.0, 0.0],
                    radius: 20.0,
                    strength: 0.5,
                    falloff: 0.5,
                    mirror_x: false,
                }],
                flatten_height: None,
                ramp: None,
            },
        )
        .unwrap();
        generate_terrain(&mut a, kind, 42, 0.8, 2).unwrap();
        generate_terrain(&mut b, kind, 42, 0.8, 2).unwrap();
        assert_eq!(a.heightmap, b.heightmap, "{kind} deterministic");
        assert_eq!(a.seed, 42);
        let mut c = flat();
        generate_terrain(&mut c, kind, 43, 0.8, 2).unwrap();
        assert_ne!(a.heightmap, c.heightmap, "{kind} seed changes output");
        let hs = a.heights().unwrap();
        assert!(hs.iter().all(|h| h.is_finite() && h.abs() <= 1.0));
        assert!(hs.iter().any(|h| h.abs() > 0.05));
    }
    let mut island = flat();
    generate_terrain(&mut island, "island", 9, 0.9, 0).unwrap();
    let hi = island.heights().unwrap();
    assert!(hi[0].abs() < 0.2 && hi[31].abs() < 0.2);
    assert!(hi.iter().map(|h| h.abs()).fold(0.0f32, f32::max) > 0.2);

    let mut hill = flat();
    generate_terrain(&mut hill, "hills", 5, 1.0, 0).unwrap();
    auto_paint_terrain(&mut hill, 10.0, -100.0).unwrap();
    let splat = hill.splat(3).unwrap();
    let rock = splat.chunks_exact(3).filter(|c| c[1] > 200).count();
    assert!(rock > 0, "steep hills should get rock");
    auto_paint_terrain(&mut hill, 89.0, 100.0).unwrap();
    let splat = hill.splat(3).unwrap();
    assert_eq!(
        splat.chunks_exact(3).filter(|c| c[2] > 200).count(),
        32 * 32
    );
}

#[test]
fn flatten_pad_holes_resample_layers_and_budget_are_sane() {
    let mut t = flat();
    apply_sculpt(
        &mut t,
        &TerrainSculptStroke {
            mode: "raise".into(),
            dabs: vec![TerrainDab {
                center: [0.0, 0.0],
                radius: 12.0,
                strength: 0.8,
                falloff: 0.5,
                mirror_x: false,
            }],
            flatten_height: None,
            ramp: None,
        },
    )
    .unwrap();
    let target = flatten_pad_target(&t, 3.0);
    flatten_pad(&mut t, [2.0, -2.0], 4.0, 2.0, target).unwrap();
    let hs = t.heights().unwrap();
    let idx = 14 * 32 + 17;
    assert!(
        (hs[idx] as f64 - target).abs() < 0.05,
        "hs={} target={} idx={}",
        hs[idx],
        target,
        idx
    );

    apply_hole_brush(
        &mut t,
        &[TerrainDab {
            center: [0.0, 0.0],
            radius: 3.0,
            strength: 1.0,
            falloff: 0.5,
            mirror_x: false,
        }],
        true,
    )
    .unwrap();
    assert!(t.holes().unwrap().contains(&1));

    let mut resampled = t.clone();
    resample_terrain(&mut resampled, 16).unwrap();
    assert_eq!(resampled.resolution, 16);
    assert_eq!(resampled.heights().unwrap().len(), 256);
    let mut again = t.clone();
    resample_terrain(&mut again, 16).unwrap();
    assert_eq!(resampled.heightmap, again.heightmap);

    let mut layers_t = flat();
    let mut layers = layers_t.layers.clone();
    layers[1].name_en = "Stone".into();
    layers[1].scatter_kind = "rock".into();
    layers.truncate(2);
    set_layers(&mut layers_t, layers).unwrap();
    assert_eq!(layers_t.splat(2).unwrap().len(), 32 * 32 * 2);
    assert!(set_layers(&mut layers_t, vec![]).is_err());
    let mut too_many = default_layers();
    for i in 0..6 {
        let mut l = default_layers()[0].clone();
        l.id = format!("extra-{i}");
        too_many.push(l);
    }
    assert!(set_layers(&mut layers_t, too_many).is_err());

    let weak = t.budget(Preset::Weak);
    assert_eq!(weak.effective_resolution, 32);
    assert!(weak.triangles > 0);
    let big = Terrain::flat(128, [64.0, 64.0], 6.0, 1);
    let weak_big = big.budget(Preset::Weak);
    assert_eq!(weak_big.effective_resolution, 32);
    assert!(weak_big.triangles <= TERRAIN_WEAK_MAX_TRIANGLES);
    assert!(t.budget(Preset::Balanced).max_texture_bytes > 0);
}

#[test]
fn check_scratch_zero_wall_stop() {
    // A property-style invariant check: sculpt -> same seed/inputs = same bytes.
    let mut p = ir::slice_project("proj-terrain", "زمین", "Terrain");
    let mut t = Terrain::flat(32, [40.0, 40.0], 6.0, 11);
    generate_terrain(&mut t, "hills", 11, 0.5, 1).unwrap();
    assert!(t.budget(Preset::Balanced).warnings().is_empty());
    p.scenes[0].terrain = Some(t);
    let issues = ir::validate_project(&p);
    assert!(
        issues
            .iter()
            .all(|i| i.severity != ir::IssueSeverity::Error),
        "{issues:?}"
    );
    let first = ir::content_hash(&p).unwrap();
    let round = ir::parse_project_bytes(ir::save_canonical(&p).unwrap().as_bytes()).unwrap();
    assert_eq!(ir::content_hash(&round).unwrap(), first);
}
