//! Proptest strategies for arbitrary valid IR projects. Later stages reuse
//! the same generators in their property tests.

use crate::types::*;
use proptest::prelude::*;
use std::collections::BTreeMap;

fn coord() -> impl Strategy<Value = f64> {
    (-1000i32..1000).prop_map(|v| v as f64 / 10.0)
}

fn color3() -> impl Strategy<Value = [f64; 3]> {
    (0.0f64..1.0, 0.0f64..1.0, 0.0f64..1.0).prop_map(|(r, g, b)| [r, g, b])
}

fn hex_color() -> impl Strategy<Value = String> {
    (any::<u8>(), any::<u8>(), any::<u8>()).prop_map(|(r, g, b)| format!("#{r:02x}{g:02x}{b:02x}"))
}

fn transform() -> impl Strategy<Value = Transform> {
    (coord(), coord(), coord(), coord(), coord(), coord()).prop_map(|(x, y, z, rx, ry, rz)| {
        Transform {
            position: [x, y, z],
            rotation_euler_deg: [rx, ry, rz],
            scale: [1.0, 1.0, 1.0],
        }
    })
}

fn mesh_shape() -> impl Strategy<Value = MeshShape> {
    prop_oneof![
        (0.1f64..10.0, 0.1f64..10.0, 0.1f64..10.0)
            .prop_map(|(a, b, c)| MeshShape::Box { size: [a, b, c] }),
        (0.1f64..5.0).prop_map(|r| MeshShape::Sphere { radius: r }),
        (0.1f64..5.0, 0.1f64..10.0).prop_map(|(r, h)| MeshShape::Cylinder {
            radius: r,
            height: h
        }),
        (0.1f64..2.0, 0.4f64..3.0).prop_map(|(r, h)| MeshShape::Capsule {
            radius: r,
            height: h
        }),
        (1.0f64..100.0, 0.1f64..2.0, 1.0f64..100.0)
            .prop_map(|(a, b, c)| MeshShape::Plane { size: [a, b, c] }),
        (1.0f64..10.0, 0.1f64..2.0, 1.0f64..10.0)
            .prop_map(|(a, b, c)| MeshShape::Ramp { size: [a, b, c] }),
        (0.1f64..5.0, 0.1f64..10.0).prop_map(|(r, h)| MeshShape::Cone {
            radius: r,
            height: h
        }),
    ]
}

fn component(asset_id: Option<String>) -> impl Strategy<Value = Component> {
    prop_oneof![
        mesh_shape().prop_map(|shape| Component::Mesh { shape }),
        (
            hex_color(),
            0.0f64..1.0,
            0.0f64..1.0,
            hex_color(),
            0.0f64..4.0
        )
            .prop_map(
                |(color, roughness, metalness, emissive, emissive_strength)| {
                    Component::Material {
                        color,
                        roughness,
                        metalness,
                        emissive,
                        emissive_strength,
                        texture_asset_id: None,
                        transparency: 0.0,
                        uv_scale: 1.0,
                    }
                }
            ),
        (
            prop_oneof![
                Just("directional".to_string()),
                Just("omni".to_string()),
                Just("spot".to_string())
            ],
            color3(),
            0.0f64..10.0,
            1.0f64..100.0,
            any::<bool>()
        )
            .prop_map(
                |(light_type, color, intensity, range, shadows)| Component::Light {
                    light_type,
                    color,
                    intensity,
                    range,
                    shadows,
                    direction: [-50.0, -35.0, 0.0],
                }
            ),
        (30.0f64..100.0, 0.5f64..20.0).prop_map(|(fov, distance)| Component::Camera {
            fov,
            active: true,
            distance,
            height: 2.2,
            collision: true,
            smoothing: 8.0,
        }),
        (0.1f64..10.0, 0.1f64..10.0, 0.1f64..10.0, any::<bool>()).prop_map(|(a, b, c, trigger)| {
            Component::Collider {
                shape: "box".into(),
                size: [a, b, c],
                radius: 0.5,
                height: 2.0,
                trigger,
                layer: "World".into(),
            }
        }),
        (0.1f64..100.0, 0.0f64..1.0).prop_map(|(mass, friction)| Component::RigidBody {
            body_type: "dynamic".into(),
            mass,
            friction,
            gravity_scale: 1.0,
            moving: None,
        }),
        (0.5f64..20.0, 0.5f64..30.0, 0.2f64..5.0).prop_map(|(speed, gravity, jump_height)| {
            Component::Character {
                speed,
                run_speed: speed * 1.5,
                accel: 18.0,
                jump_height,
                gravity,
                coyote_time: 0.12,
                jump_buffer: 0.12,
                step_offset: 0.35,
                slope_limit_deg: 45.0,
                camera_follow: true,
            }
        }),
        Just(Component::Audio {
            asset_id: asset_id.clone(),
            autoplay: false,
            looped: false,
            volume_db: -6.0,
        }),
        (1u32..1000, 0.1f64..10.0, color3()).prop_map(|(amount, lifetime, color)| {
            Component::Particle {
                amount,
                lifetime,
                color,
                emitting: true,
            }
        }),
    ]
}

pub fn project_strategy() -> impl Strategy<Value = Project> {
    (
        prop::collection::vec((1u32..3, mesh_shape(), transform()), 1..6),
        prop_oneof![
            Just(Preset::Weak),
            Just(Preset::Balanced),
            Just(Preset::Ultra)
        ],
    )
        .prop_map(|(shapes, preset)| {
            let project_id = "00000000-0000-4000-8000-000000000001".to_string();
            let scene_id = "00000000-0000-4000-8000-000000000002".to_string();
            let mut nodes = Vec::new();
            let mut root_ids = Vec::new();
            let mut behaviors = Vec::new();
            let mut assets = Vec::new();
            if shapes.len() % 2 == 0 {
                let asset = AssetRef {
                    id: "asset-1".into(),
                    hash: "a".repeat(64),
                    kind: AssetKind::Texture,
                    path: "assets/aaaa.png".into(),
                    source_url: "https://example.invalid/asset".into(),
                    licence: "CC0".into(),
                    licence_url: "https://creativecommons.org/publicdomain/zero/1.0/".into(),
                    author: "Test".into(),
                    retrieved_at: "2026-12-26".into(),
                    original_name: "test.png".into(),
                    optimized_variants: vec![],
                };
                assets.push(asset);
            }
            for (idx, (_n, shape, node_transform)) in shapes.iter().enumerate() {
                let id = format!("00000000-0000-4000-8000-{:012x}", 100 + idx);
                let node = Node {
                    id: id.clone(),
                    parent_id: None,
                    name: format!("Node {idx}"),
                    transform: *node_transform,
                    kind: NodeKind::Mesh,
                    components: vec![Component::Mesh {
                        shape: shape.clone(),
                    }],
                    visible: true,
                    locked: false,
                    tags: vec!["prop".into()],
                };
                root_ids.push(id);
                nodes.push(node);
            }
            let behavior_id = "00000000-0000-4000-8000-00000000ffff".to_string();
            if let Some(first) = nodes.first() {
                behaviors.push(BehaviorDef {
                    id: behavior_id.clone(),
                    target_node_id: first.id.clone(),
                    card_kind: "player_move".into(),
                    params: BTreeMap::new(),
                    sentence_fa: "بازیکن حرکت کنه".into(),
                    sentence_en: "The player moves".into(),

                    cards: Vec::new(),
                    enabled: true,
                    once: false,
                    cooldown_secs: 0.0,
                    priority: 0,
                });
            }
            let mut strings = BTreeMap::new();
            let mut fa = BTreeMap::new();
            fa.insert("hud.score".to_string(), "امتیاز".to_string());
            let mut en = BTreeMap::new();
            en.insert("hud.score".to_string(), "Score".to_string());
            strings.insert("fa".to_string(), fa);
            strings.insert("en".to_string(), en);
            Project {
                ir_version: crate::IR_SCHEMA_VERSION,
                id: project_id,
                name_fa: "پروژهٔ آزمایشی".into(),
                name_en: "Test project".into(),
                template_origin: "proptest".into(),
                created_with: "test".into(),
                settings: Settings {
                    preset,
                    ..Settings::default()
                },
                scenes: vec![Scene {
                    id: scene_id,
                    name_fa: "صحنه".into(),
                    name_en: "Scene".into(),
                    root_node_ids: root_ids,
                    nodes,
                    environment: Environment::default(),
                    spawn_points: Vec::new(),
                    terrain: None,
                }],
                assets,
                behaviors,
                prefabs: Vec::new(),
                materials: Vec::new(),
                strings,
                meta: Meta::default(),
                state_ui: Default::default(),
                ai: Default::default(),
                anim: Default::default(),
                combat: Default::default(),
                characters: Default::default(),
                fps: Default::default(),
                racing: Default::default(),
                adventure: Default::default(),
                platformer: Default::default(),
                vfx: Default::default(),
                audio: Default::default(),
                cutscene: Default::default(),
                coop: Default::default(),
                agent: Default::default(),
                procedural: Default::default(),
                touch: Default::default(),
                plugins: Default::default(),
                graph: Default::default(),
                code: Default::default(),
                material_graph: Default::default(),
                environment_dynamics: Default::default(),
                physics_fun: Default::default(),
                profile_save: Default::default(),
                accessibility: Default::default(),
                bot: Default::default(),
            }
        })
}

pub fn component_strategy() -> impl Strategy<Value = Component> {
    component(None)
}
