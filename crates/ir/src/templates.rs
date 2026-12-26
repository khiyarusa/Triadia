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
        strings: default_game_strings(),
        meta: Meta::default(),
    }
}
