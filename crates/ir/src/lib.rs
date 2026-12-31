//! Triadia intermediate representation (IR).
//!
//! One IR document is the single source of truth for the editor preview,
//! deterministic Godot codegen, agent tools and project save files.

pub mod accessibility;
pub mod adventure;
pub mod agent;
pub mod agent_tools;
pub mod ai;
pub mod android;
pub mod anim;
pub mod audio;
pub mod cache;
pub mod canonical;
pub mod cards;
pub mod characters;
pub mod code;
pub mod code_interp;
pub mod combat;
pub mod coop;
pub mod credits;
pub mod cutscene;
pub mod environment;
pub mod fps;
pub mod gallery;
pub mod gen;
pub mod graph;
pub mod graph_sim;
pub mod graphics;
pub mod level;
pub mod licence;
pub mod lighting;
pub mod localisation;
pub mod materials;
pub mod matrix;
pub mod migrate;
pub mod pc;
pub mod physics_fun;
pub mod platformer;
pub mod playtest_bots;
pub mod plugin;
pub mod procedural;
pub mod profiler;
pub mod profiles_saves;
pub mod racing;
pub mod security;
pub mod sentences;
pub mod shader_graph;
pub mod state_ui;
pub mod templates;
pub mod terrain;
pub mod touch;
pub mod types;
pub mod updater;
pub mod validate;
pub mod vfx;

pub use adventure::*;
pub use agent::*;
pub use agent_tools::*;
pub use ai::*;
pub use android::*;
pub use audio::*;
pub use canonical::{
    canonical_json, canonical_json_value, canonical_scene_json, canonicalize_project,
    canonicalize_value, content_hash, scene_hash,
};
pub use cards::*;
pub use characters::*;
pub use combat::*;
pub use coop::*;
pub use cutscene::*;
pub use fps::*;
pub use graphics::*;
pub use level::*;
pub use licence::{classify_licence, is_blocked_licence, LicenceVerdict};
pub use lighting::*;
pub use localisation::*;
pub use materials::*;
pub use migrate::{
    migrate_and_parse_value, migrate_value, parse_and_validate, parse_project_bytes,
    save_canonical, IrError, Migration,
};
pub use pc::*;
pub use platformer::*;
pub use plugin::*;
pub use procedural::*;
pub use profiler::*;
pub use racing::*;
pub use sentences::*;
pub use state_ui::*;
pub use templates::{
    blank_project, default_game_strings, graphics_menu_strings, slice_project, stable_id,
};
pub use terrain::*;
pub use touch::*;
pub use types::budget_for;
pub use types::*;
pub use validate::{
    has_errors, preset_name_en, preset_name_fa, validate_project, IssueSeverity, ValidationIssue,
};
pub use vfx::*;

/// Renameable product name. Tentative and unconfirmed; never add a suffix.
pub const PRODUCT_NAME: &str = "Triadia";
pub const IR_SCHEMA_VERSION: u32 = 1;

/// Content hash used for scene identity and undo equality checks.
pub fn hash_bytes(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex().to_string()
}

/// Build a full project exercising every component in schema v1. Used by
/// round-trip fixtures and golden files.
pub fn full_fixture_project() -> Project {
    use std::collections::BTreeMap;
    let mut project = blank_project("proj-fixture", "پروژهٔ نمونه", "Fixture project");
    let scene = &mut project.scenes[0];
    scene.environment.sky_preset = "sunset".into();
    scene.nodes = vec![
        Node {
            id: "n-ground".into(),
            parent_id: None,
            name: "Ground".into(),
            transform: Transform::at(0.0, -0.5, 0.0),
            kind: NodeKind::Platform,
            components: vec![
                Component::Mesh {
                    shape: MeshShape::Box {
                        size: [30.0, 1.0, 30.0],
                    },
                },
                Component::Material {
                    color: "#4d8b55".into(),
                    roughness: 0.8,
                    metalness: 0.05,
                    emissive: "#000000".into(),
                    emissive_strength: 0.0,
                    texture_asset_id: Some("asset-tex".into()),
                    transparency: 0.0,
                    uv_scale: 2.0,
                },
                Component::Collider {
                    shape: "box".into(),
                    size: [30.0, 1.0, 30.0],
                    radius: 0.5,
                    height: 2.0,
                    trigger: false,
                    layer: "World".into(),
                },
                Component::RigidBody {
                    body_type: "static".into(),
                    mass: 1.0,
                    friction: 0.8,
                    gravity_scale: 1.0,
                    moving: None,
                },
            ],
            visible: true,
            locked: false,
            tags: vec!["ground".into()],
        },
        Node {
            id: "n-player".into(),
            parent_id: None,
            name: "Player".into(),
            transform: Transform::at(0.0, 1.2, 4.0),
            kind: NodeKind::Character,
            components: vec![
                Component::Mesh {
                    shape: MeshShape::Capsule {
                        radius: 0.35,
                        height: 1.6,
                    },
                },
                Component::Material {
                    color: "#ff8a3d".into(),
                    roughness: 0.5,
                    metalness: 0.1,
                    emissive: "#000000".into(),
                    emissive_strength: 0.0,
                    texture_asset_id: None,
                    transparency: 0.0,
                    uv_scale: 1.0,
                },
                Component::Collider {
                    shape: "capsule".into(),
                    size: [0.7, 1.6, 0.7],
                    radius: 0.35,
                    height: 1.6,
                    trigger: false,
                    layer: "Player".into(),
                },
                Component::Character {
                    speed: 4.5,
                    run_speed: 7.0,
                    accel: 18.0,
                    jump_height: 1.6,
                    gravity: 20.0,
                    coyote_time: 0.12,
                    jump_buffer: 0.12,
                    step_offset: 0.35,
                    slope_limit_deg: 45.0,
                    camera_follow: true,
                },
                Component::Behavior {
                    behavior_id: "b-move".into(),
                },
                Component::Particle {
                    amount: 24,
                    lifetime: 0.8,
                    color: [1.0, 0.65, 0.3],
                    emitting: true,
                },
            ],
            visible: true,
            locked: false,
            tags: vec!["hero".into()],
        },
        Node {
            id: "n-camera".into(),
            parent_id: Some("n-player".into()),
            name: "Camera rig".into(),
            transform: Transform::at(0.0, 1.6, 0.0),
            kind: NodeKind::Camera,
            components: vec![Component::Camera {
                fov: 65.0,
                active: true,
                distance: 5.5,
                height: 2.2,
                collision: true,
                smoothing: 8.0,
            }],
            visible: true,
            locked: false,
            tags: vec!["camera".into()],
        },
        Node {
            id: "n-light".into(),
            parent_id: None,
            name: "Sun".into(),
            transform: Transform::at(0.0, 8.0, 0.0),
            kind: NodeKind::Light,
            components: vec![Component::Light {
                light_type: "directional".into(),
                color: [1.0, 0.95, 0.85],
                intensity: 1.2,
                range: 12.0,
                shadows: true,
                direction: [-50.0, -35.0, 0.0],
            }],
            visible: true,
            locked: false,
            tags: vec![],
        },
        Node {
            id: "n-audio".into(),
            parent_id: None,
            name: "Music".into(),
            transform: Transform::default(),
            kind: NodeKind::Audio,
            components: vec![Component::Audio {
                asset_id: Some("asset-audio".into()),
                autoplay: true,
                looped: true,
                volume_db: -12.0,
            }],
            visible: true,
            locked: false,
            tags: vec![],
        },
        Node {
            id: "n-trigger".into(),
            parent_id: None,
            name: "Goal".into(),
            transform: Transform::at(0.0, 1.0, -10.0),
            kind: NodeKind::Trigger,
            components: vec![
                Component::Collider {
                    shape: "box".into(),
                    size: [2.0, 2.0, 2.0],
                    radius: 1.0,
                    height: 2.0,
                    trigger: true,
                    layer: "Trigger".into(),
                },
                Component::Behavior {
                    behavior_id: "b-goal".into(),
                },
            ],
            visible: true,
            locked: false,
            tags: vec!["goal".into()],
        },
    ];
    scene.root_node_ids = vec![
        "n-ground".into(),
        "n-player".into(),
        "n-light".into(),
        "n-audio".into(),
        "n-trigger".into(),
    ];
    scene.spawn_points = vec![SpawnPoint {
        id: "spawn-1".into(),
        node_id: "n-player".into(),
        name: "Start".into(),
    }];
    project.assets = vec![
        AssetRef {
            id: "asset-tex".into(),
            hash: "b".repeat(64),
            kind: AssetKind::Texture,
            path: "assets/bbbb.png".into(),
            source_url: "https://example.invalid/grass.png".into(),
            licence: "CC0".into(),
            licence_url: "https://creativecommons.org/publicdomain/zero/1.0/".into(),
            author: "Test Author".into(),
            retrieved_at: "2026-12-26".into(),
            original_name: "grass.png".into(),
            optimized_variants: vec!["512".into()],
        },
        AssetRef {
            id: "asset-audio".into(),
            hash: "c".repeat(64),
            kind: AssetKind::Audio,
            path: "assets/cccc.wav".into(),
            source_url: "https://example.invalid/loop.wav".into(),
            licence: "CC0".into(),
            licence_url: "https://creativecommons.org/publicdomain/zero/1.0/".into(),
            author: "Test Author".into(),
            retrieved_at: "2026-12-26".into(),
            original_name: "loop.wav".into(),
            optimized_variants: vec![],
        },
    ];
    let mut move_params = BTreeMap::new();
    move_params.insert("speed".into(), serde_json::json!(4.5));
    move_params.insert("jump_height".into(), serde_json::json!(1.6));
    project.behaviors = vec![
        BehaviorDef {
            id: "b-move".into(),
            target_node_id: "n-player".into(),
            card_kind: "player_move".into(),
            params: move_params,
            sentence_fa: "بازیکن با WASD حرکت کنه و با Space بپره".into(),
            sentence_en: "The player moves with WASD and jumps with Space".into(),

            cards: Vec::new(),
            enabled: true,
            once: false,
            cooldown_secs: 0.0,
            priority: 0,
        },
        BehaviorDef {
            id: "b-goal".into(),
            target_node_id: "n-trigger".into(),
            card_kind: "goal_win".into(),
            params: BTreeMap::new(),
            sentence_fa: "وقتی بازیکن به پرچم رسید، مرحله تموم بشه".into(),
            sentence_en: "When the player reaches the flag, win the level".into(),

            cards: Vec::new(),
            enabled: true,
            once: false,
            cooldown_secs: 0.0,
            priority: 0,
        },
    ];
    project
}
