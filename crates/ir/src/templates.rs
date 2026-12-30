use crate::types::*;
use std::collections::BTreeMap;

/// Deterministic UUID-shaped id derived from a namespace + name. Stable across
/// runs so templates and goldens are byte-identical.
pub fn stable_id(namespace: &str, name: &str) -> String {
    let ns = uuid::Uuid::new_v5(&uuid::Uuid::NAMESPACE_OID, namespace.as_bytes());
    uuid::Uuid::new_v5(&ns, name.as_bytes()).to_string()
}

pub fn default_game_strings() -> BTreeMap<String, BTreeMap<String, String>> {
    let mut fa = BTreeMap::new();
    fa.insert("game.title".into(), "بازی من".into());
    fa.insert("hud.score".into(), "امتیاز".into());
    fa.insert("hud.collectibles".into(), "ستاره‌ها".into());
    fa.insert("hud.goal".into(), "برس به پرچم".into());
    fa.insert("hud.win".into(), "آفرین! مرحله تموم شد".into());
    fa.insert("hud.restart".into(), "شروع دوباره".into());
    fa.insert("hud.paused".into(), "مکث".into());
    fa.insert("hud.play".into(), "بازی کن".into());
    fa.insert(
        "hud.controls".into(),
        "WASD برای حرکت، Space برای پرش".into(),
    );
    let mut en = BTreeMap::new();
    en.insert("game.title".into(), "My game".into());
    en.insert("hud.score".into(), "Score".into());
    en.insert("hud.collectibles".into(), "Stars".into());
    en.insert("hud.goal".into(), "Reach the flag".into());
    en.insert("hud.win".into(), "Nice! Level complete".into());
    en.insert("hud.restart".into(), "Play again".into());
    en.insert("hud.paused".into(), "Paused".into());
    en.insert("hud.play".into(), "Play".into());
    en.insert("hud.controls".into(), "WASD to move, Space to jump".into());
    let mut strings = BTreeMap::new();
    strings.insert("fa".to_string(), fa);
    strings.insert("en".to_string(), en);
    strings
}

fn mesh_box(w: f64, h: f64, d: f64) -> Component {
    Component::Mesh {
        shape: MeshShape::Box { size: [w, h, d] },
    }
}

fn material(color: &str, roughness: f64, metalness: f64) -> Component {
    Component::Material {
        color: color.into(),
        roughness,
        metalness,
        emissive: "#000000".into(),
        emissive_strength: 0.0,
        texture_asset_id: None,
        transparency: 0.0,
        uv_scale: 1.0,
    }
}

fn collider_box(size: [f64; 3], trigger: bool, layer: &str) -> Component {
    Component::Collider {
        shape: "box".into(),
        size,
        radius: 0.5,
        height: 2.0,
        trigger,
        layer: layer.into(),
    }
}

fn rigid(body_type: &str, mass: f64, moving: Option<Mover>) -> Component {
    Component::RigidBody {
        body_type: body_type.into(),
        mass,
        friction: 0.6,
        gravity_scale: 1.0,
        moving,
    }
}

fn behavior_component(behavior_id: &str) -> Component {
    Component::Behavior {
        behavior_id: behavior_id.into(),
    }
}

/// Playable vertical-slice template: ground, ramp, stairs, moving platform,
/// crates, collectibles, checkpoint, goal trigger, respawn, player controller
/// and third-person camera — all authored as IR nodes/components/behaviors.
pub fn slice_project(id: &str, name_fa: &str, name_en: &str) -> Project {
    let sid = |name: &str| stable_id(&format!("{id}:slice-v1"), name);
    let n_ground = sid("ground");
    let n_ramp = sid("ramp");
    let n_step1 = sid("step-1");
    let n_step2 = sid("step-2");
    let n_step3 = sid("step-3");
    let n_moving = sid("moving-platform");
    let n_crate1 = sid("crate-1");
    let n_crate2 = sid("crate-2");
    let n_player = sid("player");
    let n_camera = sid("camera");
    let n_star1 = sid("star-1");
    let n_star2 = sid("star-2");
    let n_star3 = sid("star-3");
    let n_goal = sid("goal");
    let n_checkpoint = sid("checkpoint");
    let n_sun = sid("sun");

    let b_move = sid("behavior-move");
    let b_goal = sid("behavior-goal");
    let b_respawn = sid("behavior-respawn");
    let b_moving = sid("behavior-moving");
    let b_checkpoint = sid("behavior-checkpoint");
    let b_star1 = sid("behavior-star-1");
    let b_star2 = sid("behavior-star-2");
    let b_star3 = sid("behavior-star-3");

    let mut nodes = Vec::new();
    nodes.push(Node {
        id: n_ground.clone(),
        parent_id: None,
        name: "Ground".into(),
        transform: Transform::at(0.0, -0.5, 0.0),
        kind: NodeKind::Platform,
        components: vec![
            mesh_box(40.0, 1.0, 40.0),
            material("#4d8b55", 0.85, 0.05),
            collider_box([40.0, 1.0, 40.0], false, "World"),
            rigid("static", 1.0, None),
        ],
        visible: true,
        locked: false,
        tags: vec!["ground".into()],
    });
    nodes.push(Node {
        id: n_ramp.clone(),
        parent_id: None,
        name: "Ramp".into(),
        transform: Transform {
            position: [6.0, 0.85, -5.0],
            rotation_euler_deg: [18.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
        },
        kind: NodeKind::Platform,
        components: vec![
            Component::Mesh {
                shape: MeshShape::Ramp {
                    size: [4.0, 0.35, 6.0],
                },
            },
            material("#8b6f4d", 0.8, 0.0),
            collider_box([4.0, 0.35, 6.0], false, "World"),
            rigid("static", 1.0, None),
        ],
        visible: true,
        locked: false,
        tags: vec!["ramp".into()],
    });
    for (i, (x, z, y)) in [(-5.0, -5.0, 0.25), (-5.0, -6.2, 0.75), (-5.0, -7.4, 1.25)]
        .into_iter()
        .enumerate()
    {
        let id = match i {
            0 => n_step1.clone(),
            1 => n_step2.clone(),
            _ => n_step3.clone(),
        };
        nodes.push(Node {
            id,
            parent_id: None,
            name: format!("Step {}", i + 1),
            transform: Transform::at(x, y, z),
            kind: NodeKind::Platform,
            components: vec![
                mesh_box(3.0, 0.5, 1.2),
                material("#9aa5b1", 0.7, 0.15),
                collider_box([3.0, 0.5, 1.2], false, "World"),
                rigid("static", 1.0, None),
            ],
            visible: true,
            locked: false,
            tags: vec!["stairs".into()],
        });
    }
    nodes.push(Node {
        id: n_moving.clone(),
        parent_id: None,
        name: "Moving platform".into(),
        transform: Transform::at(8.0, 1.6, 4.0),
        kind: NodeKind::Platform,
        components: vec![
            mesh_box(4.0, 0.4, 4.0),
            material("#c77dff", 0.6, 0.2),
            collider_box([4.0, 0.4, 4.0], false, "World"),
            rigid(
                "kinematic",
                1.0,
                Some(Mover {
                    to: [8.0, 1.6, -3.0],
                    speed: 2.0,
                    pause: 1.0,
                }),
            ),
            behavior_component(&b_moving),
        ],
        visible: true,
        locked: false,
        tags: vec!["moving".into()],
    });
    for (i, (x, z)) in [(2.0, -7.0), (-2.0, -9.0)].into_iter().enumerate() {
        nodes.push(Node {
            id: if i == 0 {
                n_crate1.clone()
            } else {
                n_crate2.clone()
            },
            parent_id: None,
            name: format!("Crate {}", i + 1),
            transform: Transform::at(x, 0.5, z),
            kind: NodeKind::Prop,
            components: vec![
                mesh_box(1.0, 1.0, 1.0),
                material("#d9a441", 0.75, 0.05),
                collider_box([1.0, 1.0, 1.0], false, "World"),
                rigid("dynamic", 5.0, None),
            ],
            visible: true,
            locked: false,
            tags: vec!["crate".into()],
        });
    }
    nodes.push(Node {
        id: n_player.clone(),
        parent_id: None,
        name: "Player".into(),
        transform: Transform::at(0.0, 1.2, 8.0),
        kind: NodeKind::Character,
        components: vec![
            Component::Mesh {
                shape: MeshShape::Capsule {
                    radius: 0.35,
                    height: 1.6,
                },
            },
            material("#ff8a3d", 0.45, 0.1),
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
            behavior_component(&b_move),
            behavior_component(&b_respawn),
        ],
        visible: true,
        locked: false,
        tags: vec!["player".into()],
    });
    nodes.push(Node {
        id: n_camera.clone(),
        parent_id: None,
        name: "Third-person camera".into(),
        transform: Transform::at(0.0, 3.2, 14.0),
        kind: NodeKind::Camera,
        components: vec![Component::Camera {
            fov: 60.0,
            active: true,
            distance: 5.5,
            height: 2.2,
            collision: true,
            smoothing: 8.0,
        }],
        visible: true,
        locked: false,
        tags: vec!["camera".into()],
    });
    for (i, (x, y, z)) in [(4.0, 0.8, 2.0), (7.5, 2.8, -1.0), (-5.0, 2.2, -7.4)]
        .into_iter()
        .enumerate()
    {
        let (node_id, b_id) = match i {
            0 => (n_star1.clone(), b_star1.clone()),
            1 => (n_star2.clone(), b_star2.clone()),
            _ => (n_star3.clone(), b_star3.clone()),
        };
        nodes.push(Node {
            id: node_id,
            parent_id: None,
            name: format!("Star {}", i + 1),
            transform: Transform::at(x, y, z),
            kind: NodeKind::Collectible,
            components: vec![
                Component::Mesh {
                    shape: MeshShape::Sphere { radius: 0.35 },
                },
                Component::Material {
                    color: "#ffd166".into(),
                    roughness: 0.25,
                    metalness: 0.4,
                    emissive: "#ffb703".into(),
                    emissive_strength: 0.8,
                    texture_asset_id: None,
                    transparency: 0.0,
                    uv_scale: 1.0,
                },
                Component::Collider {
                    shape: "sphere".into(),
                    size: [0.7, 0.7, 0.7],
                    radius: 0.35,
                    height: 0.7,
                    trigger: true,
                    layer: "Pickup".into(),
                },
                behavior_component(&b_id),
            ],
            visible: true,
            locked: false,
            tags: vec!["collectible".into()],
        });
    }
    nodes.push(Node {
        id: n_goal.clone(),
        parent_id: None,
        name: "Goal flag".into(),
        transform: Transform::at(0.0, 1.2, -16.0),
        kind: NodeKind::Trigger,
        components: vec![
            mesh_box(2.2, 2.4, 0.25),
            material("#4dd4c6", 0.5, 0.1),
            collider_box([2.2, 2.4, 0.6], true, "Trigger"),
            behavior_component(&b_goal),
        ],
        visible: true,
        locked: false,
        tags: vec!["goal".into()],
    });
    nodes.push(Node {
        id: n_checkpoint.clone(),
        parent_id: None,
        name: "Checkpoint".into(),
        transform: Transform::at(0.0, 0.6, -8.0),
        kind: NodeKind::Checkpoint,
        components: vec![
            Component::Mesh {
                shape: MeshShape::Cylinder {
                    radius: 0.5,
                    height: 1.2,
                },
            },
            material("#5bc0eb", 0.5, 0.1),
            Component::Collider {
                shape: "sphere".into(),
                size: [1.4, 1.4, 1.4],
                radius: 0.9,
                height: 1.2,
                trigger: true,
                layer: "Trigger".into(),
            },
            behavior_component(&b_checkpoint),
        ],
        visible: true,
        locked: false,
        tags: vec!["checkpoint".into()],
    });
    nodes.push(Node {
        id: n_sun.clone(),
        parent_id: None,
        name: "Sun".into(),
        transform: Transform::default(),
        kind: NodeKind::Light,
        components: vec![Component::Light {
            light_type: "directional".into(),
            color: [1.0, 0.94, 0.82],
            intensity: 1.15,
            range: 100.0,
            shadows: true,
            direction: [-50.0, -35.0, 0.0],
        }],
        visible: true,
        locked: false,
        tags: vec!["sun".into()],
    });

    let behaviors = vec![
        BehaviorDef {
            id: b_move,
            target_node_id: n_player.clone(),
            card_kind: "player_move".into(),
            params: BTreeMap::from([
                ("speed".to_string(), serde_json::json!(4.5)),
                ("jump_height".to_string(), serde_json::json!(1.6)),
            ]),
            sentence_fa: "بازیکن با WASD حرکت کنه و با Space بپره".into(),
            sentence_en: "The player moves with WASD and jumps with Space".into(),

            cards: Vec::new(),
            enabled: true,
            once: false,
            cooldown_secs: 0.0,
            priority: 0,
        },
        BehaviorDef {
            id: b_respawn,
            target_node_id: n_player.clone(),
            card_kind: "respawn_fall".into(),
            params: BTreeMap::from([("fall_y".to_string(), serde_json::json!(-8.0))]),
            sentence_fa: "اگه بازیکن افتاد، از چک‌پوینت یا شروع دوباره بلند شه".into(),
            sentence_en: "If the player falls, respawn at the checkpoint or start".into(),

            cards: Vec::new(),
            enabled: true,
            once: false,
            cooldown_secs: 0.0,
            priority: 0,
        },
        BehaviorDef {
            id: b_goal,
            target_node_id: n_goal.clone(),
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
        BehaviorDef {
            id: b_moving,
            target_node_id: n_moving.clone(),
            card_kind: "moving_platform".into(),
            params: BTreeMap::new(),
            sentence_fa: "سکو بین دو نقطه جلو و عقب بره".into(),
            sentence_en: "The platform moves back and forth between two points".into(),

            cards: Vec::new(),
            enabled: true,
            once: false,
            cooldown_secs: 0.0,
            priority: 0,
        },
        BehaviorDef {
            id: b_checkpoint,
            target_node_id: n_checkpoint.clone(),
            card_kind: "checkpoint".into(),
            params: BTreeMap::new(),
            sentence_fa: "وقتی بازیکن به اینجا رسید، نقطهٔ شروع عوض بشه".into(),
            sentence_en: "When the player reaches it, move the respawn point here".into(),

            cards: Vec::new(),
            enabled: true,
            once: false,
            cooldown_secs: 0.0,
            priority: 0,
        },
        BehaviorDef {
            id: b_star1,
            target_node_id: n_star1.clone(),
            card_kind: "collectible".into(),
            params: BTreeMap::from([("value".to_string(), serde_json::json!(1))]),
            sentence_fa: "وقتی بازیکن این ستاره رو گرفت، یکی به امتیاز اضافه بشه".into(),
            sentence_en: "When the player takes this star, add one to the score".into(),

            cards: Vec::new(),
            enabled: true,
            once: false,
            cooldown_secs: 0.0,
            priority: 0,
        },
        BehaviorDef {
            id: b_star2,
            target_node_id: n_star2.clone(),
            card_kind: "collectible".into(),
            params: BTreeMap::from([("value".to_string(), serde_json::json!(1))]),
            sentence_fa: "وقتی بازیکن این ستاره رو گرفت، یکی به امتیاز اضافه بشه".into(),
            sentence_en: "When the player takes this star, add one to the score".into(),

            cards: Vec::new(),
            enabled: true,
            once: false,
            cooldown_secs: 0.0,
            priority: 0,
        },
        BehaviorDef {
            id: b_star3,
            target_node_id: n_star3.clone(),
            card_kind: "collectible".into(),
            params: BTreeMap::from([("value".to_string(), serde_json::json!(1))]),
            sentence_fa: "وقتی بازیکن این ستاره رو گرفت، یکی به امتیاز اضافه بشه".into(),
            sentence_en: "When the player takes this star, add one to the score".into(),

            cards: Vec::new(),
            enabled: true,
            once: false,
            cooldown_secs: 0.0,
            priority: 0,
        },
    ];

    let scene = Scene {
        id: stable_id(id, "scene-main"),
        name_fa: "صحنهٔ اصلی".into(),
        name_en: "Main scene".into(),
        root_node_ids: nodes.iter().map(|n| n.id.clone()).collect(),
        nodes,
        environment: Environment {
            sky_preset: "sunset".into(),
            ..Environment::default()
        },
        spawn_points: vec![SpawnPoint {
            id: sid("spawn-start"),
            node_id: n_player.clone(),
            name: "Start".into(),
        }],
        terrain: None,
    };

    Project {
        ir_version: crate::IR_SCHEMA_VERSION,
        id: id.to_string(),
        name_fa: name_fa.to_string(),
        name_en: name_en.to_string(),
        template_origin: "slice-v1".into(),
        created_with: format!("{} {}", crate::PRODUCT_NAME, env!("CARGO_PKG_VERSION")),
        settings: Settings::default(),
        scenes: vec![scene],
        assets: Vec::new(),
        behaviors,
        prefabs: Vec::new(),
        materials: Vec::new(),
        strings: default_game_strings(),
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
}

pub fn blank_project(id: &str, name_fa: &str, name_en: &str) -> Project {
    let scene_id = stable_id(id, "scene-main");
    let scene = Scene {
        id: scene_id,
        name_fa: "صحنهٔ اصلی".into(),
        name_en: "Main scene".into(),
        root_node_ids: Vec::new(),
        nodes: Vec::new(),
        environment: Environment::default(),
        spawn_points: Vec::new(),
        terrain: None,
    };
    Project {
        ir_version: crate::IR_SCHEMA_VERSION,
        id: id.to_string(),
        name_fa: name_fa.to_string(),
        name_en: name_en.to_string(),
        template_origin: "blank".into(),
        created_with: format!("{} {}", crate::PRODUCT_NAME, env!("CARGO_PKG_VERSION")),
        settings: Settings::default(),
        scenes: vec![scene],
        assets: Vec::new(),
        behaviors: Vec::new(),
        prefabs: Vec::new(),
        materials: Vec::new(),
        strings: default_game_strings(),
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
}

/// Bilingual strings for the generated in-game graphics settings menu.
pub fn graphics_menu_strings() -> BTreeMap<String, BTreeMap<String, String>> {
    let mut fa = BTreeMap::new();
    fa.insert("hud.settingsHint".into(), "Esc برای تنظیمات گرافیک".into());
    fa.insert("settings.title".into(), "تنظیمات بازی".into());
    fa.insert("settings.graphics".into(), "کیفیت گرافیک".into());
    fa.insert("settings.quality.weak".into(), "سبک".into());
    fa.insert("settings.quality.balanced".into(), "متعادل".into());
    fa.insert("settings.quality.ultra".into(), "فوق‌العاده".into());
    fa.insert(
        "settings.qualityNote".into(),
        "روی گوشی ضعیف حالت سبک رو انتخاب کن تا بازی روون بمونه.".into(),
    );
    fa.insert(
        "settings.dynamic".into(),
        "رزولوشن پویا برای رسیدن به ۳۰ فریم".into(),
    );
    fa.insert("settings.fullscreen".into(), "تمام‌صفحه".into());
    fa.insert("settings.master".into(), "صدای کل".into());
    fa.insert("settings.music".into(), "موسیقی".into());
    fa.insert("settings.sfx".into(), "صدای افکت‌ها".into());
    fa.insert("settings.close".into(), "بستن".into());
    fa.insert("settings.restartNote".into(), "عوض کردن موتور رندر کامل بعد از بستن و باز کردن دوبارهٔ بازی اعمال می‌شه؛ بقیهٔ تغییرها همین‌جا اعمال می‌شن.".into());
    fa.insert(
        "settings.openHint".into(),
        "Esc برای باز کردن تنظیمات".into(),
    );
    let mut en = BTreeMap::new();
    en.insert(
        "hud.settingsHint".into(),
        "Esc for graphics settings".into(),
    );
    en.insert("settings.title".into(), "Game settings".into());
    en.insert("settings.graphics".into(), "Graphics quality".into());
    en.insert("settings.quality.weak".into(), "Weak".into());
    en.insert("settings.quality.balanced".into(), "Balanced".into());
    en.insert("settings.quality.ultra".into(), "Ultra".into());
    en.insert(
        "settings.qualityNote".into(),
        "On a weak phone pick Weak so the game stays smooth.".into(),
    );
    en.insert(
        "settings.dynamic".into(),
        "Dynamic resolution (target 30 fps)".into(),
    );
    en.insert("settings.fullscreen".into(), "Fullscreen".into());
    en.insert("settings.master".into(), "Master volume".into());
    en.insert("settings.music".into(), "Music".into());
    en.insert("settings.sfx".into(), "Sound effects".into());
    en.insert("settings.close".into(), "Close".into());
    en.insert("settings.restartNote".into(), "Changing the full renderer takes effect after you close and reopen the game; the rest applies right away.".into());
    en.insert("settings.openHint".into(), "Esc opens settings".into());
    let mut strings = BTreeMap::new();
    strings.insert("fa".to_string(), fa);
    strings.insert("en".to_string(), en);
    strings
}
