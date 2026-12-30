use crate::types::{estimate_triangles, Component, Node, Project, Scene};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ValidationIssue {
    pub severity: IssueSeverity,
    pub code: String,
    #[serde(default)]
    pub node_id: Option<String>,
    pub path: String,
    pub message_fa: String,
    pub message_en: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum IssueSeverity {
    Error,
    Warning,
}

fn issue(
    severity: IssueSeverity,
    code: &str,
    node_id: Option<String>,
    path: String,
    message_fa: String,
    message_en: String,
) -> ValidationIssue {
    ValidationIssue {
        severity,
        code: code.into(),
        node_id,
        path,
        message_fa,
        message_en,
    }
}

fn finite3(v: [f64; 3]) -> bool {
    v.iter().all(|x| x.is_finite())
}

fn validate_terrain(
    scene: &Scene,
    scene_path: &str,
    asset_map: &BTreeMap<&str, &crate::types::AssetRef>,
    preset: crate::types::Preset,
    issues: &mut Vec<ValidationIssue>,
) {
    use crate::terrain::{TERRAIN_MAX_LAYERS, TERRAIN_MAX_RES, TERRAIN_MIN_RES};
    let Some(terrain) = &scene.terrain else {
        return;
    };
    let path = format!("{scene_path}.terrain");
    if terrain.resolution < TERRAIN_MIN_RES || terrain.resolution > TERRAIN_MAX_RES {
        issues.push(issue(
            IssueSeverity::Error,
            "TERRAIN_RESOLUTION",
            None,
            format!("{path}.resolution"),
            format!(
                "رزولوشن زمین باید بین {} تا {} باشه.",
                TERRAIN_MIN_RES, TERRAIN_MAX_RES
            ),
            format!(
                "Terrain resolution must be between {} and {}.",
                TERRAIN_MIN_RES, TERRAIN_MAX_RES
            ),
        ));
    }
    if !terrain
        .size
        .iter()
        .all(|v| v.is_finite() && *v >= 4.0 && *v <= 512.0)
    {
        issues.push(issue(
            IssueSeverity::Error,
            "TERRAIN_SIZE",
            None,
            format!("{path}.size"),
            "اندازهٔ زمین باید بین ۴ تا ۵۱۲ متر باشه.".into(),
            "Terrain size must be between 4 and 512 metres.".into(),
        ));
    }
    if !terrain.height_scale.is_finite()
        || terrain.height_scale < 0.5
        || terrain.height_scale > 64.0
    {
        issues.push(issue(
            IssueSeverity::Error,
            "TERRAIN_HEIGHT_SCALE",
            None,
            format!("{path}.heightScale"),
            "ارتفاع زمین باید بین ۰٫۵ تا ۶۴ متر باشه.".into(),
            "Terrain height scale must be between 0.5 and 64 metres.".into(),
        ));
    }
    if terrain.layers.is_empty() || terrain.layers.len() > TERRAIN_MAX_LAYERS {
        issues.push(issue(
            IssueSeverity::Error,
            "TERRAIN_LAYERS",
            None,
            format!("{path}.layers"),
            format!("زمین باید بین ۱ تا {} لایه داشته باشه.", TERRAIN_MAX_LAYERS),
            format!(
                "Terrain must have between 1 and {} layers.",
                TERRAIN_MAX_LAYERS
            ),
        ));
    }
    let mut layer_ids = BTreeSet::new();
    for (i, layer) in terrain.layers.iter().enumerate() {
        if layer.id.trim().is_empty() || !layer_ids.insert(layer.id.as_str()) {
            issues.push(issue(
                IssueSeverity::Error,
                "TERRAIN_LAYER_ID",
                None,
                format!("{path}.layers[{i}].id"),
                "شناسهٔ لایهٔ زمین خالی یا تکراریه.".into(),
                "Terrain layer id is empty or duplicated.".into(),
            ));
        }
        if !layer.color.iter().all(|c| c.is_finite())
            || !layer.tiling.is_finite()
            || layer.tiling <= 0.0
            || !layer.normal_detail.is_finite()
            || !(0.0..=1.0).contains(&layer.normal_detail)
        {
            issues.push(issue(
                IssueSeverity::Error,
                "TERRAIN_LAYER_VALUE",
                None,
                format!("{path}.layers[{i}]"),
                format!("مقدارهای لایهٔ «{}» معتبر نیست.", layer.name_fa),
                format!("Values on layer \"{}\" are invalid.", layer.name_en),
            ));
        }
        if let Some(asset_id) = &layer.texture_asset_id {
            if !asset_map.contains_key(asset_id.as_str()) {
                issues.push(issue(
                    IssueSeverity::Error,
                    "TERRAIN_LAYER_ASSET",
                    None,
                    format!("{path}.layers[{i}].textureAssetId"),
                    format!(
                        "بافت لایهٔ «{}» به دارایی «{}» اشاره می‌کنه که در پروژه نیست.",
                        layer.name_fa, asset_id
                    ),
                    format!(
                        "Layer \"{}\" points to texture asset \"{}\" which is not in the project.",
                        layer.name_en, asset_id
                    ),
                ));
            }
        }
    }
    if let Err(e) = terrain.heights() {
        issues.push(issue(
            IssueSeverity::Error,
            "TERRAIN_CORRUPT",
            None,
            format!("{path}.heightmap"),
            format!("دادهٔ ارتفاع زمین خرابه: {e}"),
            format!("Terrain heightmap data is corrupt: {e}"),
        ));
    } else if let Err(e) = terrain.splat(terrain.layers.len()) {
        issues.push(issue(
            IssueSeverity::Error,
            "TERRAIN_CORRUPT",
            None,
            format!("{path}.splat"),
            format!("نقشهٔ رنگ زمین خرابه: {e}"),
            format!("Terrain splat data is corrupt: {e}"),
        ));
    } else if let Err(e) = terrain.holes() {
        issues.push(issue(
            IssueSeverity::Error,
            "TERRAIN_CORRUPT",
            None,
            format!("{path}.holes"),
            format!("ماسک سوراخ‌های زمین خرابه: {e}"),
            format!("Terrain hole mask is corrupt: {e}"),
        ));
    }
    if !terrain.scatter.grass_density.is_finite()
        || !(0.0..=1.0).contains(&terrain.scatter.grass_density)
        || !terrain.scatter.rock_density.is_finite()
        || !(0.0..=1.0).contains(&terrain.scatter.rock_density)
    {
        issues.push(issue(
            IssueSeverity::Error,
            "TERRAIN_SCATTER",
            None,
            format!("{path}.scatter"),
            "تراکم پراکندگی زمین باید بین ۰ تا ۱ باشه.".into(),
            "Terrain scatter density must be between 0 and 1.".into(),
        ));
    }
    for (fa, en) in terrain.budget(preset).warnings() {
        issues.push(issue(
            IssueSeverity::Warning,
            "OVER_BUDGET_TERRAIN",
            None,
            path.clone(),
            fa,
            en,
        ));
    }
}

/// Full IR validation: schema, definitions, hierarchy, transforms, assets,
/// references and preset budgets. Never panics on malformed input.
pub fn validate_project(project: &Project) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();
    if project.ir_version != crate::IR_SCHEMA_VERSION {
        issues.push(issue(
            IssueSeverity::Error,
            "SCHEMA_VERSION",
            None,
            "project.irVersion".into(),
            format!(
                "نسخهٔ IR این پروژه {} است ولی این برنامه نسخهٔ {} را می‌شناسد.",
                project.ir_version,
                crate::IR_SCHEMA_VERSION
            ),
            format!(
                "Project IR version is {} but this app supports version {}.",
                project.ir_version,
                crate::IR_SCHEMA_VERSION
            ),
        ));
    }
    if project.id.trim().is_empty() {
        issues.push(issue(
            IssueSeverity::Error,
            "MISSING_PROJECT_ID",
            None,
            "project.id".into(),
            "شناسهٔ پروژه خالیه.".into(),
            "Project id is empty.".into(),
        ));
    }

    validate_advanced_graphics(project, &mut issues);

    let mut asset_ids: BTreeSet<&str> = BTreeSet::new();
    let mut asset_map: BTreeMap<&str, &crate::types::AssetRef> = BTreeMap::new();
    for asset in &project.assets {
        if !asset_ids.insert(asset.id.as_str()) {
            issues.push(issue(
                IssueSeverity::Error,
                "DUPLICATE_ASSET_ID",
                None,
                format!("assets[{}]", asset.id),
                format!("دارایی تکراری با شناسهٔ {} پیدا شد.", asset.id),
                format!("Duplicate asset id {}.", asset.id),
            ));
        }
        asset_map.insert(asset.id.as_str(), asset);
        if asset.hash.trim().is_empty() {
            issues.push(issue(
                IssueSeverity::Error,
                "ASSET_HASH_MISSING",
                None,
                format!("assets[{}].hash", asset.id),
                format!(
                    "هش دارایی {} خالیه؛ بدون هش نمی‌شه مطمئن شد فایل همونیه.",
                    asset.id
                ),
                format!(
                    "Asset {} has no content hash; it cannot be verified.",
                    asset.id
                ),
            ));
        }
        if asset.source_url.trim().is_empty() || asset.licence.trim().is_empty() {
            issues.push(issue(
                IssueSeverity::Error,
                "LICENCE_MISSING",
                None,
                format!("assets[{}]", asset.id),
                format!(
                    "منبع یا مجوز دارایی «{}» ثبت نشده؛ تا مشخص نشه قابل استفاده و خروجی نیست.",
                    asset.original_name.if_empty(&asset.id)
                ),
                format!(
                    "Asset \"{}\" has no source or licence recorded and is blocked from use/export.",
                    asset.original_name.if_empty(&asset.id)
                ),
            ));
        } else {
            use crate::licence::{classify_licence, LicenceVerdict};
            match classify_licence(&asset.licence) {
                LicenceVerdict::Blocked => {
                    issues.push(issue(
                        IssueSeverity::Error,
                        "LICENCE_UNKNOWN",
                        None,
                        format!("assets[{}].licence", asset.id),
                        format!(
                            "مجوز دارایی «{}» نامشخص یا محدودکننده‌ست و به‌طور پیش‌فرض مسدوده.",
                            asset.original_name.if_empty(&asset.id)
                        ),
                        format!(
                            "Asset \"{}\" has an unknown or restrictive licence and is blocked by default.",
                            asset.original_name.if_empty(&asset.id)
                        ),
                    ));
                }
                LicenceVerdict::Attribution | LicenceVerdict::UserSupplied => {
                    issues.push(issue(
                        IssueSeverity::Warning,
                        "LICENCE_NON_CC0",
                        None,
                        format!("assets[{}].licence", asset.id),
                        format!(
                            "مجوز دارایی «{}» {} است، نه CC0؛ در گزارش خروجی ثبت می‌شه.",
                            asset.original_name.if_empty(&asset.id),
                            asset.licence
                        ),
                        format!(
                            "Asset \"{}\" is licensed {} rather than CC0; it will be listed in the export report.",
                            asset.original_name.if_empty(&asset.id),
                            asset.licence
                        ),
                    ));
                }
                LicenceVerdict::Cc0 => {}
            }
        }
    }

    let mut behavior_ids: BTreeSet<&str> = BTreeSet::new();
    let mut behavior_map: BTreeMap<&str, &crate::types::BehaviorDef> = BTreeMap::new();
    for behavior in &project.behaviors {
        if !behavior_ids.insert(behavior.id.as_str()) {
            issues.push(issue(
                IssueSeverity::Error,
                "DUPLICATE_BEHAVIOR_ID",
                None,
                format!("behaviors[{}]", behavior.id),
                format!("رفتار تکراری با شناسهٔ {} پیدا شد.", behavior.id),
                format!("Duplicate behavior id {}.", behavior.id),
            ));
        }
        if behavior.card_kind.trim().is_empty() {
            issues.push(issue(
                IssueSeverity::Error,
                "BEHAVIOR_CARD_KIND",
                Some(behavior.target_node_id.clone()),
                format!("behaviors[{}].cardKind", behavior.id),
                "نوع کارت رفتار خالیه.".into(),
                "Behavior card kind is empty.".into(),
            ));
        }
        if !behavior.params.is_empty() {
            for (k, v) in &behavior.params {
                if let Some(f) = v.as_f64() {
                    if !f.is_finite() {
                        issues.push(issue(
                            IssueSeverity::Error,
                            "NAN_PARAM",
                            Some(behavior.target_node_id.clone()),
                            format!("behaviors[{}].params.{}", behavior.id, k),
                            format!("مقدار پارامتر {} نامعتبره.", k),
                            format!("Parameter {} has a non-finite value.", k),
                        ));
                    }
                }
            }
        }
        behavior_map.insert(behavior.id.as_str(), behavior);
    }

    let mut scene_ids: BTreeSet<&str> = BTreeSet::new();
    let mut node_owner: BTreeMap<&str, &str> = BTreeMap::new();

    for scene in project.scenes.iter() {
        let scene_path = format!("scenes[{}]", scene.id);
        if !scene_ids.insert(scene.id.as_str()) {
            issues.push(issue(
                IssueSeverity::Error,
                "DUPLICATE_SCENE_ID",
                None,
                scene_path.clone(),
                format!("صحنهٔ تکراری با شناسهٔ {} پیدا شد.", scene.id),
                format!("Duplicate scene id {}.", scene.id),
            ));
        }
        if !finite3(scene.environment.ambient_color)
            || !finite3(scene.environment.sky_top_color)
            || !finite3(scene.environment.sky_bottom_color)
            || !finite3(scene.environment.ground_color)
            || !finite3(scene.environment.fog_color)
            || !finite3(scene.environment.sun_color)
            || !finite3(scene.environment.sun_direction_deg)
            || !scene.environment.ambient_energy.is_finite()
            || !scene.environment.fog_density.is_finite()
            || !scene.environment.sun_energy.is_finite()
        {
            issues.push(issue(
                IssueSeverity::Error,
                "NAN_ENVIRONMENT",
                None,
                format!("{scene_path}.environment"),
                "یکی از مقادیر محیط صحنه عدد معتبر نیست.".into(),
                "An environment value on this scene is not a finite number.".into(),
            ));
        }

        validate_terrain(
            scene,
            &scene_path,
            &asset_map,
            project.settings.preset,
            &mut issues,
        );

        validate_lighting(scene, &scene_path, project.settings.preset, &mut issues);
        let mut seen_nodes: BTreeSet<&str> = BTreeSet::new();
        let mut node_map: BTreeMap<&str, &Node> = BTreeMap::new();
        for node in &scene.nodes {
            if !seen_nodes.insert(node.id.as_str()) {
                issues.push(issue(
                    IssueSeverity::Error,
                    "DUPLICATE_NODE_ID",
                    Some(node.id.clone()),
                    format!("{scene_path}.nodes[{}]", node.id),
                    format!("دو تا جسم با شناسهٔ {} وجود داره.", node.id),
                    format!("Two entities share id {}.", node.id),
                ));
            }
            if node_owner
                .insert(node.id.as_str(), scene.id.as_str())
                .is_some_and(|prev_scene| prev_scene != scene.id)
            {
                issues.push(issue(
                    IssueSeverity::Error,
                    "DUPLICATE_NODE_ID",
                    Some(node.id.clone()),
                    format!("{scene_path}.nodes[{}]", node.id),
                    format!("شناسهٔ جسم {} در چند صحنه تکرار شده.", node.id),
                    format!("Entity id {} is repeated across scenes.", node.id),
                ));
            }
            node_map.insert(node.id.as_str(), node);
            if !finite3(node.transform.position)
                || !finite3(node.transform.rotation_euler_deg)
                || !finite3(node.transform.scale)
            {
                issues.push(issue(
                    IssueSeverity::Error,
                    "NAN_TRANSFORM",
                    Some(node.id.clone()),
                    format!("{scene_path}.nodes[{}].transform", node.id),
                    format!("مکان، چرخش یا اندازهٔ «{}» عدد معتبر نیست.", node.name),
                    format!(
                        "Transform of \"{}\" contains a non-finite number.",
                        node.name
                    ),
                ));
            } else if node.transform.scale.contains(&0.0) {
                issues.push(issue(
                    IssueSeverity::Warning,
                    "ZERO_SCALE",
                    Some(node.id.clone()),
                    format!("{scene_path}.nodes[{}].transform.scale", node.id),
                    format!("اندازهٔ «{}» در یک راستا صفره و ممکنه دیده نشه.", node.name),
                    format!(
                        "\"{}\" has zero scale on an axis and may not be visible.",
                        node.name
                    ),
                ));
            }
            for comp in &node.components {
                if matches!(comp, Component::Material { .. }) {
                    if let Some(params) = crate::materials::params_from_node(node) {
                        let used = crate::materials::estimated_texture_bytes(
                            &params,
                            project.settings.preset,
                        );
                        let cap =
                            crate::materials::material_texture_budget(project.settings.preset);
                        if used > cap {
                            issues.push(issue(
                                IssueSeverity::Warning,
                                "OVER_BUDGET_MATERIAL_TEXTURE",
                                Some(node.id.clone()),
                                format!("{scene_path}.nodes[{}].material", node.id),
                                format!(
                                    "بافت‌های متریال «{}» حدود {} مگابایته و از سقف {} مگابایتی حالت {} بیشتره؛ بافت‌ها رو کوچک‌تر کن.",
                                    node.name,
                                    used / (1024 * 1024),
                                    cap / (1024 * 1024),
                                    preset_name_fa(project.settings.preset)
                                ),
                                format!(
                                    "Textures on material \"{}\" need about {} MB, over the {} MB limit for {} mode; downscale the textures.",
                                    node.name,
                                    used / (1024 * 1024),
                                    cap / (1024 * 1024),
                                    preset_name_en(project.settings.preset)
                                ),
                            ));
                        }
                    }
                }
                validate_component(
                    comp,
                    node,
                    &scene_path,
                    &asset_map,
                    &behavior_map,
                    &mut issues,
                );
                if let Component::PrefabInstance {
                    prefab_id,
                    overrides,
                } = comp
                {
                    let prefab = project.prefabs.iter().find(|p| &p.id == prefab_id);
                    if prefab.is_none() {
                        issues.push(issue(
                            IssueSeverity::Error,
                            "PREFAB_NOT_FOUND",
                            Some(node.id.clone()),
                            format!("{scene_path}.nodes[{}]", node.id),
                            format!(
                                "پیش‌ساز «{prefab_id}» که «{}» بهش اشاره می‌کنه وجود نداره.",
                                node.name
                            ),
                            format!(
                                "Prefab \"{prefab_id}\" referenced by \"{}\" does not exist.",
                                node.name
                            ),
                        ));
                    } else if let Some(prefab) = prefab {
                        for ov in overrides {
                            let target = prefab.nodes.iter().find(|n| n.id == ov.node_id);
                            let err = if target.is_none() {
                                Some(format!("node \"{}\" is not in prefab", ov.node_id))
                            } else {
                                let mut probe = target.cloned().expect("checked");
                                crate::level::apply_override_to_node(
                                    &mut probe, &ov.field, &ov.value,
                                )
                                .err()
                            };
                            if let Some(err) = err {
                                issues.push(issue(
                                    IssueSeverity::Error,
                                    "PREFAB_OVERRIDE",
                                    Some(node.id.clone()),
                                    format!("{scene_path}.nodes[{}].overrides", node.id),
                                    format!("بازنویسی روی «{}» معتبر نیست: {err}", node.name),
                                    format!("Override on \"{}\" is invalid: {err}", node.name),
                                ));
                            }
                        }
                    }
                }
            }
        }

        // Parent existence + cycles.
        for node in &scene.nodes {
            if let Some(parent) = &node.parent_id {
                if !node_map.contains_key(parent.as_str()) {
                    issues.push(issue(
                        IssueSeverity::Error,
                        "DANGLING_PARENT",
                        Some(node.id.clone()),
                        format!("{scene_path}.nodes[{}].parentId", node.id),
                        format!("والد جسم «{}» در این صحنه پیدا نشد.", node.name),
                        format!("Parent of \"{}\" does not exist in this scene.", node.name),
                    ));
                }
            }
            let mut cursor = node.parent_id.as_deref();
            let mut hops = 0usize;
            while let Some(parent_id) = cursor {
                hops += 1;
                if hops > scene.nodes.len() + 1 {
                    issues.push(issue(
                        IssueSeverity::Error,
                        "HIERARCHY_CYCLE",
                        Some(node.id.clone()),
                        format!("{scene_path}.nodes[{}].parentId", node.id),
                        format!("والدهای جسم «{}» در یک حلقه گیر کردن.", node.name),
                        format!("Parents of \"{}\" form a cycle.", node.name),
                    ));
                    break;
                }
                if parent_id == node.id {
                    issues.push(issue(
                        IssueSeverity::Error,
                        "HIERARCHY_CYCLE",
                        Some(node.id.clone()),
                        format!("{scene_path}.nodes[{}].parentId", node.id),
                        format!("جسم «{}» نمی‌تونه والد خودش باشه.", node.name),
                        format!("\"{}\" cannot be its own parent.", node.name),
                    ));
                    break;
                }
                cursor = node_map.get(parent_id).and_then(|p| p.parent_id.as_deref());
            }
        }

        // Root id consistency.
        let actual_roots: BTreeSet<&str> = scene
            .nodes
            .iter()
            .filter(|n| n.parent_id.is_none())
            .map(|n| n.id.as_str())
            .collect();
        let listed_roots: BTreeSet<&str> = scene.root_node_ids.iter().map(|s| s.as_str()).collect();
        if listed_roots != actual_roots {
            issues.push(issue(
                IssueSeverity::Error,
                "ROOT_IDS_MISMATCH",
                None,
                format!("{scene_path}.rootNodeIds"),
                "فهرست ریشه‌های صحنه با والد جسم‌ها یکی نیست.".into(),
                "Scene rootNodeIds does not match nodes without a parent.".into(),
            ));
        }

        // Spawn points must point at nodes.
        for spawn in &scene.spawn_points {
            if !node_map.contains_key(spawn.node_id.as_str()) {
                issues.push(issue(
                    IssueSeverity::Error,
                    "DANGLING_SPAWN_POINT",
                    Some(spawn.node_id.clone()),
                    format!("{scene_path}.spawnPoints[{}]", spawn.id),
                    format!(
                        "نقطهٔ شروع «{}» به جسمی اشاره می‌کنه که وجود نداره.",
                        spawn.name
                    ),
                    format!("Spawn point \"{}\" points to a missing node.", spawn.name),
                ));
            }
        }

        let budget =
            crate::graphics::effective_budget(project.settings.preset, &project.settings.advanced);
        let expanded_nodes = match crate::level::expand_scene_nodes(project, scene) {
            Ok(nodes) => nodes,
            Err(e) => {
                issues.push(issue(
                    IssueSeverity::Error,
                    "PREFAB_CYCLE",
                    None,
                    format!("{scene_path}.nodes"),
                    format!("بازکردن پیش‌سازهای صحنه ممکن نشد: {e}"),
                    format!("Prefab expansion failed for this scene: {e}"),
                ));
                scene.nodes.clone()
            }
        };
        let light_count = expanded_nodes
            .iter()
            .filter(|n| {
                n.components.iter().any(
                    |c| matches!(c, Component::Light { light_type, .. } if light_type != "ambient"),
                )
            })
            .count() as u32;
        if light_count > budget.max_lights {
            issues.push(issue(
                IssueSeverity::Warning,
                "OVER_BUDGET_LIGHTS",
                None,
                format!("{scene_path}.lights"),
                format!(
                    "تعداد نورهای صحنه برای حالت {} زیاد است: {} تا هست ولی حدش {} تاست. چند تا رو کم کن یا نور خورشید رو نگه دار.",
                    preset_name_fa(project.settings.preset),
                    light_count,
                    budget.max_lights
                ),
                format!(
                    "Scene has {} lights but the {} preset allows {}.",
                    light_count,
                    preset_name_en(project.settings.preset),
                    budget.max_lights
                ),
            ));
        }
        let triangles: u32 = expanded_nodes
            .iter()
            .flat_map(|n| n.components.iter())
            .filter_map(|c| match c {
                Component::Mesh { shape } => Some(estimate_triangles(shape)),
                _ => None,
            })
            .sum();
        if triangles > budget.max_triangles {
            issues.push(issue(
                IssueSeverity::Warning,
                "OVER_BUDGET_TRIANGLES",
                None,
                format!("{scene_path}.triangles"),
                format!(
                    "حجم مش‌های صحنه حدود {} مثلثه و از حد {} برای حالت {} بیشتره.",
                    triangles,
                    budget.max_triangles,
                    preset_name_fa(project.settings.preset)
                ),
                format!(
                    "Scene meshes total about {} triangles, over the {} limit for the {} preset.",
                    triangles,
                    budget.max_triangles,
                    preset_name_en(project.settings.preset)
                ),
            ));
        }
        let particles: u32 = expanded_nodes
            .iter()
            .flat_map(|n| n.components.iter())
            .filter_map(|c| match c {
                Component::Particle {
                    amount, emitting, ..
                } if *emitting => Some(*amount),
                _ => None,
            })
            .sum();
        if particles > budget.max_particles {
            issues.push(issue(
                IssueSeverity::Warning,
                "OVER_BUDGET_PARTICLES",
                None,
                format!("{scene_path}.particles"),
                format!(
                    "تعداد ذره‌ها {} تاست و از حد {} در حالت {} بیشتره.",
                    particles,
                    budget.max_particles,
                    preset_name_fa(project.settings.preset)
                ),
                format!(
                    "Scene has {} live particles, over the {} limit for the {} preset.",
                    particles,
                    budget.max_particles,
                    preset_name_en(project.settings.preset)
                ),
            ));
        }
        let meshes_count = expanded_nodes
            .iter()
            .flat_map(|n| n.components.iter())
            .filter(|c| matches!(c, Component::Mesh { .. }))
            .count() as u32;
        let terrain_draw = if scene.terrain.is_some() { 2 } else { 0 };
        let draw_calls = meshes_count * 2 + terrain_draw;
        if draw_calls > budget.max_draw_calls {
            issues.push(issue(
                IssueSeverity::Warning,
                "OVER_BUDGET_DRAW_CALLS",
                None,
                format!("{scene_path}.drawCalls"),
                format!(
                    "تخمین تعداد draw callهای صحنه {} تاست و از سقف {} در حالت {} بیشتره؛ اجسام تکراری رو با پیش‌ساز یکی کن.",
                    draw_calls,
                    budget.max_draw_calls,
                    preset_name_fa(project.settings.preset)
                ),
                format!(
                    "Estimated draw calls for this scene are {}, over the {} limit for the {} preset; merge repeated objects with prefabs.",
                    draw_calls,
                    budget.max_draw_calls,
                    preset_name_en(project.settings.preset)
                ),
            ));
        }
        validate_level_layout(
            scene,
            &scene_path,
            &expanded_nodes,
            project.settings.preset,
            &mut issues,
        );
    }

    let texture_maps = crate::graphics::texture_map_count(project);
    let global_budget =
        crate::graphics::effective_budget(project.settings.preset, &project.settings.advanced);
    if texture_maps > global_budget.max_texture_maps as usize {
        issues.push(issue(
            IssueSeverity::Warning,
            "OVER_BUDGET_TEXTURES",
            None,
            "project.textures".into(),
            format!(
                "تعداد نقشه‌های بافت {} تاست و از سقف {} در حالت {} بیشتره؛ بافت‌های اضافه یا تکراری رو کم کن.",
                texture_maps,
                global_budget.max_texture_maps,
                preset_name_fa(project.settings.preset)
            ),
            format!(
                "Texture map count is {}, over the {} limit for the {} preset; remove or deduplicate extra textures.",
                texture_maps,
                global_budget.max_texture_maps,
                preset_name_en(project.settings.preset)
            ),
        ));
    }

    validate_prefab_defs(project, &mut issues);
    validate_material_defs(project, &mut issues);
    issues.extend(crate::cards::validate_behavior_cards(project));
    issues.extend(crate::state_ui::validate_state_ui(project));
    issues.extend(crate::ai::validate_ai(project));
    issues.extend(crate::combat::validate_combat(project));
    issues.extend(crate::anim::validate_anim(project));
    issues.extend(crate::characters::validate_characters(project));
    issues.extend(crate::fps::validate_fps(project));
    issues.extend(crate::racing::validate_racing(project));
    issues.extend(crate::adventure::validate_adventure(project));
    issues.extend(crate::platformer::validate_platformer(project));
    issues.extend(crate::vfx::validate_vfx(project));
    issues.extend(crate::audio::validate_audio(project));
    issues.extend(crate::cutscene::validate_cutscene(project));
    issues.extend(crate::coop::validate_coop(project));
    issues.extend(crate::agent::validate_agent(project));
    issues.extend(crate::procedural::validate_procgen(project));
    issues.extend(crate::localisation::validate_localisation(project));
    issues.extend(crate::touch::validate_touch(project));
    issues.extend(crate::profiler::validate_profiler(project));

    // Behaviors must target an existing node (or a prefab template node for
    // cards that propagate to prefab instances).
    let prefab_node_ids: BTreeSet<&str> = project
        .prefabs
        .iter()
        .flat_map(|p| p.nodes.iter().map(|n| n.id.as_str()))
        .collect();
    for behavior in &project.behaviors {
        if behavior.card_kind == "day_night_hook" {
            let event = behavior
                .params
                .get("event")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            if event != "dawn" && event != "dusk" {
                issues.push(issue(
                    IssueSeverity::Error,
                    "DAY_NIGHT_HOOK_EVENT",
                    Some(behavior.target_node_id.clone()),
                    format!("behaviors[{}].params.event", behavior.id),
                    "رخداد کارت شبانه‌روز باید dawn یا dusk باشه.".into(),
                    "A day/night hook card event must be dawn or dusk.".into(),
                ));
            }
        }
        if !node_owner.contains_key(behavior.target_node_id.as_str())
            && !prefab_node_ids.contains(behavior.target_node_id.as_str())
        {
            issues.push(issue(
                IssueSeverity::Error,
                "DANGLING_BEHAVIOR_TARGET",
                Some(behavior.target_node_id.clone()),
                format!("behaviors[{}].targetNodeId", behavior.id),
                format!(
                    "رفتار «{}» به جسمی اشاره می‌کنه که وجود نداره.",
                    behavior.card_kind
                ),
                format!(
                    "Behavior \"{}\" points to a missing entity.",
                    behavior.card_kind
                ),
            ));
        }
    }

    // fa/en string completeness: every key in fa should exist in en and vice versa.
    if let Some(fa) = project.strings.get("fa") {
        if let Some(en) = project.strings.get("en") {
            for key in fa.keys() {
                if !en.contains_key(key) {
                    issues.push(issue(
                        IssueSeverity::Warning,
                        "MISSING_EN_STRING",
                        None,
                        format!("strings.en.{key}"),
                        format!("ترجمهٔ انگلیسی متن «{}» جا افتاده.", key),
                        format!("English text for \"{}\" is missing.", key),
                    ));
                }
            }
            for key in en.keys() {
                if !fa.contains_key(key) {
                    issues.push(issue(
                        IssueSeverity::Warning,
                        "MISSING_FA_STRING",
                        None,
                        format!("strings.fa.{key}"),
                        format!("ترجمهٔ فارسی متن «{}» جا افتاده.", key),
                        format!("Persian text for \"{}\" is missing.", key),
                    ));
                }
            }
        }
    }
    for e in crate::playtest_bots::validate_bot_config(&project.bot) {
        issues.push(issue(
            if e.severity == "error" {
                IssueSeverity::Error
            } else {
                IssueSeverity::Warning
            },
            &e.code,
            e.entity_id.clone(),
            "bot".into(),
            e.message_fa.clone(),
            e.message_en.clone(),
        ));
    }
    if !project.accessibility.is_default() {
        for e in crate::accessibility::validate_accessibility(project) {
            issues.push(issue(
                if e.severity == "error" {
                    IssueSeverity::Error
                } else {
                    IssueSeverity::Warning
                },
                &e.code,
                None,
                "accessibility".into(),
                e.message_fa.clone(),
                e.message_en.clone(),
            ));
        }
    }
    for e in crate::profiles_saves::validate_profiles_saves(&project.profile_save) {
        issues.push(issue(
            if e.severity == "error" {
                IssueSeverity::Error
            } else {
                IssueSeverity::Warning
            },
            &e.code,
            e.entity_id.clone(),
            "profileSave".into(),
            e.message_fa.clone(),
            e.message_en.clone(),
        ));
    }
    for e in crate::physics_fun::validate_physics_fun(project) {
        issues.push(issue(
            if e.severity == "error" {
                IssueSeverity::Error
            } else {
                IssueSeverity::Warning
            },
            &e.code,
            e.entity_id.clone(),
            "physicsFun".into(),
            e.message_fa.clone(),
            e.message_en.clone(),
        ));
    }
    for e in crate::environment::validate_environment(&project.environment_dynamics) {
        issues.push(issue(
            if e.severity == "error" {
                IssueSeverity::Error
            } else {
                IssueSeverity::Warning
            },
            &e.code,
            None,
            "environmentDynamics".into(),
            e.message_fa.clone(),
            e.message_en.clone(),
        ));
    }
    if let Some(d) = project
        .scenes
        .first()
        .and_then(|s| s.environment.day_night.as_ref())
    {
        for hex in [&d.sky_top_day, &d.sky_top_night, &d.sky_horizon_dusk] {
            let b = hex.as_bytes();
            let ok = b.len() == 7 && b[0] == b'#' && b[1..].iter().all(|c| c.is_ascii_hexdigit());
            if !ok {
                issues.push(issue(
                    IssueSeverity::Error,
                    "LIGHTING_RANGE",
                    None,
                    "scenes[0].environment.dayNight".into(),
                    "رنگ آسمان چرخهٔ شبانه‌روز باید به شکل #rrggbb باشه.".into(),
                    "Day-night sky colours must use #rrggbb hex values.".into(),
                ));
                break;
            }
        }
    }
    issues
}

fn validate_component(
    comp: &Component,
    node: &Node,
    scene_path: &str,
    assets: &BTreeMap<&str, &crate::types::AssetRef>,
    behaviors: &BTreeMap<&str, &crate::types::BehaviorDef>,
    issues: &mut Vec<ValidationIssue>,
) {
    let path = format!("{scene_path}.nodes[{}].components", node.id);
    match comp {
        Component::Material {
            texture_asset_id: Some(asset_id),
            color,
            roughness,
            metalness,
            emissive,
            emissive_strength,
            transparency,
            uv_scale,
            ..
        } => {
            if !assets.contains_key(asset_id.as_str()) {
                issues.push(issue(
                    IssueSeverity::Error,
                    "DANGLING_ASSET_REF",
                    Some(node.id.clone()),
                    format!("{path}.textureAssetId"),
                    format!(
                        "بافت «{}» برای «{}» در فهرست دارایی‌ها نیست.",
                        asset_id, node.name
                    ),
                    format!(
                        "Texture \"{}\" on \"{}\" is not in the asset list.",
                        asset_id, node.name
                    ),
                ));
            }
            if !valid_hex_color(color) || !valid_hex_color(emissive) {
                issues.push(issue(
                    IssueSeverity::Error,
                    "INVALID_COLOR",
                    Some(node.id.clone()),
                    path.clone(),
                    format!("کد رنگ «{}» درست نیست؛ نمونهٔ درست #7ec8e3 است.", node.name),
                    format!(
                        "Colour code on \"{}\" is invalid; the format is #7ec8e3.",
                        node.name
                    ),
                ));
            }
            if !roughness.is_finite()
                || !metalness.is_finite()
                || !emissive_strength.is_finite()
                || !transparency.is_finite()
                || !uv_scale.is_finite()
                || *roughness < 0.0
                || *roughness > 1.0
                || *metalness < 0.0
                || *metalness > 1.0
                || *transparency < 0.0
                || *transparency > 1.0
                || *uv_scale <= 0.0
            {
                issues.push(issue(
                    IssueSeverity::Error,
                    "MATERIAL_RANGE",
                    Some(node.id.clone()),
                    path.clone(),
                    format!("یکی از مقدارهای متریال «{}» بیرون از محدوده‌ست.", node.name),
                    format!(
                        "A material value on \"{}\" is outside its allowed range.",
                        node.name
                    ),
                ));
            }
        }
        Component::Audio {
            asset_id: Some(asset_id),
            ..
        } => {
            if !assets.contains_key(asset_id.as_str()) {
                issues.push(issue(
                    IssueSeverity::Error,
                    "DANGLING_ASSET_REF",
                    Some(node.id.clone()),
                    format!("{path}.assetId"),
                    format!(
                        "صدای «{}» برای «{}» در فهرست دارایی‌ها نیست.",
                        asset_id, node.name
                    ),
                    format!(
                        "Audio \"{}\" on \"{}\" is not in the asset list.",
                        asset_id, node.name
                    ),
                ));
            }
        }
        Component::Behavior { behavior_id } => {
            if !behaviors.contains_key(behavior_id.as_str()) {
                issues.push(issue(
                    IssueSeverity::Error,
                    "DANGLING_BEHAVIOR_REF",
                    Some(node.id.clone()),
                    format!("{path}.behaviorId"),
                    format!(
                        "رفتار ارجاع‌شدهٔ «{}» روی «{}» تعریف نشده.",
                        behavior_id, node.name
                    ),
                    format!(
                        "Behavior \"{}\" referenced on \"{}\" is not defined.",
                        behavior_id, node.name
                    ),
                ));
            }
        }
        Component::Light {
            intensity,
            color,
            direction,
            range,
            ..
        } => {
            if !intensity.is_finite()
                || !range.is_finite()
                || *intensity < 0.0
                || *range <= 0.0
                || !finite3(*color)
                || !finite3(*direction)
            {
                issues.push(issue(
                    IssueSeverity::Error,
                    "LIGHT_RANGE",
                    Some(node.id.clone()),
                    path.clone(),
                    format!("تنظیمات نور «{}» معتبر نیست.", node.name),
                    format!("Light settings on \"{}\" are invalid.", node.name),
                ));
            }
        }
        Component::Character {
            speed,
            run_speed,
            jump_height,
            gravity,
            ..
        } => {
            if !speed.is_finite()
                || !run_speed.is_finite()
                || !jump_height.is_finite()
                || !gravity.is_finite()
                || *speed <= 0.0
                || *run_speed < *speed
                || *jump_height <= 0.0
                || *gravity <= 0.0
            {
                issues.push(issue(
                    IssueSeverity::Error,
                    "CHARACTER_RANGE",
                    Some(node.id.clone()),
                    path.clone(),
                    format!("تنظیمات حرکت «{}» معتبر نیست: سرعت‌ها و پرش باید مثبت باشن.", node.name),
                    format!("Movement settings on \"{}\" are invalid: speed, jump and gravity must be positive.", node.name),
                ));
            }
        }
        Component::RigidBody { mass, moving, .. } => {
            if !mass.is_finite() || *mass <= 0.0 {
                issues.push(issue(
                    IssueSeverity::Error,
                    "RIGID_BODY_MASS",
                    Some(node.id.clone()),
                    path.clone(),
                    format!("جرم جسم «{}» باید بیشتر از صفر باشه.", node.name),
                    format!("Mass on \"{}\" must be greater than zero.", node.name),
                ));
            }
            if let Some(mover) = moving {
                if !finite3(mover.to) || !mover.speed.is_finite() || mover.speed <= 0.0 {
                    issues.push(issue(
                        IssueSeverity::Error,
                        "MOVER_RANGE",
                        Some(node.id.clone()),
                        path.clone(),
                        format!("مسیر حرکت سکوی «{}» معتبر نیست.", node.name),
                        format!("Moving path on \"{}\" is invalid.", node.name),
                    ));
                }
            }
        }
        Component::LightExt {
            cookie_asset_id,
            light_layer,
            shadow_quality,
            bake_mode,
        } => {
            if let Some(id) = cookie_asset_id {
                if !assets.contains_key(id.as_str()) {
                    issues.push(issue(
                        IssueSeverity::Error,
                        "DANGLING_ASSET_REF",
                        Some(node.id.clone()),
                        format!("{path}.cookieAssetId"),
                        format!("بافت کوکی «{id}» برای «{}» در کتابخانه نیست.", node.name),
                        format!(
                            "Cookie texture \"{id}\" on \"{}\" is not in the library.",
                            node.name
                        ),
                    ));
                }
            }
            if *light_layer == 0
                || *light_layer > crate::lighting::LIGHT_LAYERS
                || !["auto", "pcf", "soft", "blob"].contains(&shadow_quality.as_str())
                || !["", "dynamic", "baked"].contains(&bake_mode.as_str())
            {
                issues.push(issue(
                    IssueSeverity::Error,
                    "LIGHT_EXT_RANGE",
                    Some(node.id.clone()),
                    path.clone(),
                    format!("تنظیمات نور «{}» معتبر نیست.", node.name),
                    format!("Light settings on \"{}\" are invalid.", node.name),
                ));
            }
        }
        Component::MaterialExt {
            normal_texture_asset_id,
            roughness_texture_asset_id,
            metallic_texture_asset_id,
            ao_texture_asset_id,
            height_texture_asset_id,
            parallax_depth,
            uv_offset,
            outline_color,
            material_preset,
            material_overrides,
            ..
        } => {
            for (label, opt) in [
                ("normalTextureAssetId", normal_texture_asset_id),
                ("roughnessTextureAssetId", roughness_texture_asset_id),
                ("metallicTextureAssetId", metallic_texture_asset_id),
                ("aoTextureAssetId", ao_texture_asset_id),
                ("heightTextureAssetId", height_texture_asset_id),
            ] {
                if let Some(id) = opt {
                    if !assets.contains_key(id.as_str()) {
                        issues.push(issue(
                            IssueSeverity::Error,
                            "DANGLING_ASSET_REF",
                            Some(node.id.clone()),
                            format!("{path}.{label}"),
                            format!("بافت «{id}» برای «{}» در فهرست دارایی‌ها نیست.", node.name),
                            format!(
                                "Texture \"{id}\" on \"{}\" is not in the asset list.",
                                node.name
                            ),
                        ));
                    }
                }
            }
            if !parallax_depth.is_finite()
                || !(0.0..=0.1).contains(parallax_depth)
                || !uv_offset.iter().all(|v| v.is_finite())
                || !valid_hex_color(outline_color)
                || (!material_preset.is_empty()
                    && !crate::materials::MATERIAL_PRESETS.contains(&material_preset.as_str()))
            {
                issues.push(issue(
                    IssueSeverity::Error,
                    "MATERIAL_EXT_RANGE",
                    Some(node.id.clone()),
                    path.clone(),
                    format!("تنظیمات تکمیلی متریال «{}» معتبر نیست.", node.name),
                    format!(
                        "Extended material settings on \"{}\" are invalid.",
                        node.name
                    ),
                ));
            }
            for key in material_overrides.keys() {
                if !crate::materials::MATERIAL_PARAM_FIELDS.contains(&key.as_str()) {
                    issues.push(issue(
                        IssueSeverity::Error,
                        "MATERIAL_OVERRIDE_FIELD",
                        Some(node.id.clone()),
                        path.clone(),
                        format!(
                            "پارامتر بازنویسی «{key}» برای متریال «{}» شناخته نشد.",
                            node.name
                        ),
                        format!(
                            "Override parameter \"{key}\" on \"{}\" is not recognised.",
                            node.name
                        ),
                    ));
                }
            }
        }
        Component::Particle {
            amount,
            lifetime,
            color,
            ..
        } => {
            if *amount > 50_000 || !lifetime.is_finite() || *lifetime <= 0.0 || !finite3(*color) {
                issues.push(issue(
                    IssueSeverity::Error,
                    "PARTICLE_RANGE",
                    Some(node.id.clone()),
                    path.clone(),
                    format!("تنظیمات ذره‌ها روی «{}» معتبر نیست.", node.name),
                    format!("Particle settings on \"{}\" are invalid.", node.name),
                ));
            }
        }
        _ => {}
    }
}

fn validate_advanced_graphics(project: &Project, issues: &mut Vec<ValidationIssue>) {
    let a = &project.settings.advanced;
    let budget = crate::types::budget_for(project.settings.preset);
    let shadow_ok = ["blob", "low", "medium", "high"].contains(&a.shadow_quality.as_str());
    let aa_ok = ["none", "fxaa", "msaa2x", "msaa4x"].contains(&a.aa_mode.as_str());
    let effects_ok = ["cheap", "standard", "full"].contains(&a.effects.as_str());
    let tex_pow2 = a.texture_max >= 256 && a.texture_max <= 4096 && a.texture_max.is_power_of_two();
    if !a.render_scale.is_finite()
        || !(0.5..=1.5).contains(&a.render_scale)
        || !shadow_ok
        || !(1..=32).contains(&a.max_lights)
        || !tex_pow2
        || !a.particle_multiplier.is_finite()
        || !(0.1..=4.0).contains(&a.particle_multiplier)
        || !aa_ok
        || !a.shadow_distance.is_finite()
        || !(5.0..=200.0).contains(&a.shadow_distance)
        || !a.lod_far.is_finite()
        || !(10.0..=1000.0).contains(&a.lod_far)
        || !(30..=240).contains(&a.physics_tick_hz)
        || !effects_ok
        || !(15..=240).contains(&a.fps_target)
    {
        issues.push(issue(
            IssueSeverity::Error,
            "ADVANCED_GRAPHICS_RANGE",
            None,
            "settings.advanced".into(),
            "یکی از تنظیمات پیشرفتهٔ گرافیک خارج از محدودهٔ مجازه.".into(),
            "One of the advanced graphics settings is outside its valid range.".into(),
        ));
    }
    if a.max_lights > budget.max_lights || a.texture_max > budget.max_texture {
        issues.push(issue(
            IssueSeverity::Warning,
            "ADVANCED_OVER_PRESET_BUDGET",
            None,
            "settings.advanced".into(),
            format!(
                "تنظیمات پیشرفته از سقف حالت {} بیشتره (نور {} از {}، بافت {} از {}). اگه سیستم ضعیفه به حالت پیش‌فرض برگردون.",
                preset_name_fa(project.settings.preset),
                a.max_lights,
                budget.max_lights,
                a.texture_max,
                budget.max_texture
            ),
            format!(
                "Advanced settings exceed the {} preset budget (lights {} of {}, texture {} of {}). Reset to preset on weaker systems.",
                preset_name_en(project.settings.preset),
                a.max_lights,
                budget.max_lights,
                a.texture_max,
                budget.max_texture
            ),
        ));
    }
}

fn validate_lighting(
    scene: &Scene,
    scene_path: &str,
    preset: crate::types::Preset,
    issues: &mut Vec<ValidationIssue>,
) {
    let env = &scene.environment;
    let path = format!("{scene_path}.environment");
    let day_night_ok = env.day_night.as_ref().is_none_or(|d| {
        d.enabled
            && d.duration_secs.is_finite()
            && d.duration_secs >= 1.0
            && d.duration_secs <= 86_400.0
            && d.start_hour.is_finite()
            && (0.0..=24.0).contains(&d.start_hour)
            && d.dawn_hour.is_finite()
            && (0.0..=24.0).contains(&d.dawn_hour)
            && d.dusk_hour.is_finite()
            && (0.0..=24.0).contains(&d.dusk_hour)
    });
    if !env.time_of_day.is_finite()
        || !(0.0..=24.0).contains(&env.time_of_day)
        || !env.exposure.is_finite()
        || !(0.1..=8.0).contains(&env.exposure)
        || !crate::lighting::TONEMAPS.contains(&env.tonemap.as_str())
        || !env.glow_strength.is_finite()
        || !(0.0..=4.0).contains(&env.glow_strength)
        || !env.fog_height.is_finite()
        || (env.fog_height.abs() > 100.0)
        || !["", "voxelgi", "lightmapgi"].contains(&env.lightmap_mode.as_str())
        || !day_night_ok
    {
        issues.push(issue(
            IssueSeverity::Error,
            "LIGHTING_RANGE",
            None,
            path.clone(),
            "یکی از تنظیمات نور، آسمان یا چرخهٔ شبانه‌روز معتبر نیست.".into(),
            "A lighting, sky or day/night setting is invalid.".into(),
        ));
    }
    let mut probe_ids = BTreeSet::new();
    for probe in &env.probes {
        if probe.id.trim().is_empty()
            || !probe_ids.insert(probe.id.as_str())
            || !probe.position.iter().all(|v| v.is_finite())
            || !probe.range.is_finite()
            || probe.range <= 0.0
            || !["omni", "reflection"].contains(&probe.kind.as_str())
        {
            issues.push(issue(
                IssueSeverity::Error,
                "LIGHT_PROBE_INVALID",
                None,
                format!("{path}.probes[{}]", probe.id),
                format!("پروب نور «{}» معتبر نیست.", probe.id),
                format!("Light probe \"{}\" is invalid.", probe.id),
            ));
        }
    }
    let shadow_lights = scene
        .nodes
        .iter()
        .filter(|n| {
            n.components.iter().any(
                |c| matches!(c, Component::Light { shadows: true, light_type, .. } if light_type != "ambient"),
            )
        })
        .count() as u32;
    let budget = crate::lighting::shadow_light_budget(preset);
    if shadow_lights > budget {
        issues.push(issue(
            IssueSeverity::Warning,
            "OVER_BUDGET_SHADOW_LIGHTS",
            None,
            format!("{scene_path}.shadowLights"),
            format!(
                "{} نور سایه‌دار داری ولی حالت {} حداکثر {} تا اجازه می‌ده؛ سایه‌ها رو کم کن یا حالت سبک‌تر رو انتخاب کن.",
                shadow_lights,
                preset_name_fa(preset),
                budget
            ),
            format!(
                "{} shadow-casting light(s) used but {} mode allows {}; reduce shadows or pick a lighter preset.",
                shadow_lights,
                preset_name_en(preset),
                budget
            ),
        ));
    }
}

fn validate_material_defs(project: &Project, issues: &mut Vec<ValidationIssue>) {
    let asset_ids: BTreeSet<&str> = project.assets.iter().map(|a| a.id.as_str()).collect();
    let mut ids = BTreeSet::new();
    for def in &project.materials {
        if def.id.trim().is_empty() || !ids.insert(def.id.as_str()) {
            issues.push(issue(
                IssueSeverity::Error,
                "MATERIAL_ID",
                None,
                format!("materials[{}].id", def.id),
                "شناسهٔ متریال خالی یا تکراریه.".into(),
                "Material id is empty or duplicated.".into(),
            ));
        }
        if def.name_fa.trim().is_empty() || def.name_en.trim().is_empty() {
            issues.push(issue(
                IssueSeverity::Error,
                "MATERIAL_NAME",
                None,
                format!("materials[{}]", def.id),
                "نام فارسی و انگلیسی متریال لازمه.".into(),
                "A material needs both Persian and English names.".into(),
            ));
        }
        let p = &def.params;
        for (label, opt) in [
            ("textureAssetId", &p.texture_asset_id),
            ("normalTextureAssetId", &p.normal_texture_asset_id),
            ("roughnessTextureAssetId", &p.roughness_texture_asset_id),
            ("metallicTextureAssetId", &p.metallic_texture_asset_id),
            ("aoTextureAssetId", &p.ao_texture_asset_id),
            ("heightTextureAssetId", &p.height_texture_asset_id),
        ] {
            if let Some(id) = opt {
                if !asset_ids.contains(id.as_str()) {
                    issues.push(issue(
                        IssueSeverity::Error,
                        "DANGLING_ASSET_REF",
                        None,
                        format!("materials[{}].params.{label}", def.id),
                        format!("بافت «{id}» در متریال «{}» در کتابخانه نیست.", def.name_fa),
                        format!(
                            "Texture \"{id}\" on material \"{}\" is not in the library.",
                            def.name_en
                        ),
                    ));
                }
            }
        }
        if !p.roughness.is_finite()
            || !p.metalness.is_finite()
            || !(0.0..=1.0).contains(&p.roughness)
            || !(0.0..=1.0).contains(&p.metalness)
            || !(0.0..=1.0).contains(&p.transparency)
            || !p.emissive_strength.is_finite()
            || p.emissive_strength < 0.0
            || !valid_hex_color(&p.color)
            || !valid_hex_color(&p.emissive)
            || !valid_hex_color(&p.outline_color)
            || !p.uv_scale.is_finite()
            || p.uv_scale <= 0.0
            || !(0.0..=0.1).contains(&p.parallax_depth)
            || !p.uv_offset.iter().all(|v| v.is_finite())
        {
            issues.push(issue(
                IssueSeverity::Error,
                "MATERIAL_PARAMS",
                None,
                format!("materials[{}].params", def.id),
                format!("مقدارهای متریال «{}» معتبر نیست.", def.name_fa),
                format!(
                    "Parameter values on material \"{}\" are invalid.",
                    def.name_en
                ),
            ));
        }
        let mut variant_ids = BTreeSet::new();
        for v in &def.variants {
            if v.id.trim().is_empty() || !variant_ids.insert(v.id.as_str()) {
                issues.push(issue(
                    IssueSeverity::Error,
                    "MATERIAL_VARIANT_ID",
                    None,
                    format!("materials[{}].variants[{}]", def.id, v.id),
                    "شناسهٔ نسخهٔ متریال خالی یا تکراریه.".into(),
                    "Material variant id is empty or duplicated.".into(),
                ));
            }
            if let Err(e) = crate::materials::apply_param_overrides(&def.params, &v.overrides) {
                issues.push(issue(
                    IssueSeverity::Error,
                    "MATERIAL_VARIANT_VALUE",
                    None,
                    format!("materials[{}].variants[{}]", def.id, v.id),
                    format!("بازنویسی نسخهٔ «{}» معتبر نیست: {e}", v.name_fa),
                    format!("Variant \"{}\" override is invalid: {e}", v.name_en),
                ));
            }
        }
    }
}

fn validate_prefab_defs(project: &Project, issues: &mut Vec<ValidationIssue>) {
    let mut ids = BTreeSet::new();
    for prefab in &project.prefabs {
        if prefab.id.trim().is_empty() || !ids.insert(prefab.id.as_str()) {
            issues.push(issue(
                IssueSeverity::Error,
                "PREFAB_ID",
                None,
                format!("prefabs[{}].id", prefab.id),
                "شناسهٔ پیش‌ساز خالی یا تکراریه.".into(),
                "Prefab id is empty or duplicated.".into(),
            ));
        }
        if prefab.name_fa.trim().is_empty() || prefab.name_en.trim().is_empty() {
            issues.push(issue(
                IssueSeverity::Error,
                "PREFAB_NAME",
                None,
                format!("prefabs[{}].name", prefab.id),
                "نام فارسی و انگلیسی پیش‌ساز لازمه.".into(),
                "A prefab needs both a Persian and an English name.".into(),
            ));
        }
        if prefab.nodes.is_empty() {
            issues.push(issue(
                IssueSeverity::Error,
                "PREFAB_EMPTY",
                None,
                format!("prefabs[{}].nodes", prefab.id),
                "پیش‌ساز باید حداقل یک جسم داشته باشه.".into(),
                "A prefab must contain at least one entity.".into(),
            ));
        }
        let mut node_ids = BTreeSet::new();
        for node in &prefab.nodes {
            if !node_ids.insert(node.id.as_str()) {
                issues.push(issue(
                    IssueSeverity::Error,
                    "PREFAB_NODE_ID",
                    None,
                    format!("prefabs[{}].nodes[{}]", prefab.id, node.id),
                    format!("شناسهٔ جسم «{}» در پیش‌ساز تکراریه.", node.id),
                    format!("Entity id \"{}\" is duplicated inside prefab.", node.id),
                ));
            }
        }
        for node in &prefab.nodes {
            if let Some(pid) = &node.parent_id {
                if !node_ids.contains(pid.as_str()) {
                    issues.push(issue(
                        IssueSeverity::Error,
                        "PREFAB_PARENT",
                        None,
                        format!("prefabs[{}].nodes[{}].parentId", prefab.id, node.id),
                        format!("والد «{}» در پیش‌ساز پیدا نشد.", node.name),
                        format!("Parent of \"{}\" is missing inside the prefab.", node.name),
                    ));
                }
            }
            for comp in &node.components {
                if let Component::PrefabInstance { prefab_id, .. } = comp {
                    if !ids.contains(prefab_id.as_str()) {
                        issues.push(issue(
                            IssueSeverity::Error,
                            "PREFAB_NOT_FOUND",
                            None,
                            format!("prefabs[{}].nodes[{}]", prefab.id, node.id),
                            format!("پیش‌ساز تودرتوی «{prefab_id}» وجود نداره."),
                            format!("Nested prefab \"{prefab_id}\" does not exist."),
                        ));
                    }
                }
            }
        }
    }
    // Nested prefab cycle detection.
    let mut visiting = BTreeSet::new();
    let mut done = BTreeSet::new();
    fn visit(
        id: &str,
        project: &Project,
        visiting: &mut BTreeSet<String>,
        done: &mut BTreeSet<String>,
        depth: u32,
    ) -> bool {
        if done.contains(id) {
            return true;
        }
        if depth > crate::level::PREFAB_MAX_DEPTH || !visiting.insert(id.to_string()) {
            return false;
        }
        let Some(prefab) = project.prefabs.iter().find(|p| p.id == id) else {
            return true;
        };
        for node in &prefab.nodes {
            for comp in &node.components {
                if let Component::PrefabInstance { prefab_id, .. } = comp {
                    if !visit(prefab_id, project, visiting, done, depth + 1) {
                        return false;
                    }
                }
            }
        }
        visiting.remove(id);
        done.insert(id.to_string());
        true
    }
    for prefab in &project.prefabs {
        if !visit(&prefab.id, project, &mut visiting, &mut done, 0) {
            issues.push(issue(
                IssueSeverity::Error,
                "PREFAB_CYCLE",
                None,
                format!("prefabs[{}]", prefab.id),
                format!("پیش‌ساز «{}» داخل خودش یا حلقه تکرار شده.", prefab.name_fa),
                format!(
                    "Prefab \"{}\" references itself or forms a cycle.",
                    prefab.name_en
                ),
            ));
            break;
        }
    }
}

fn has_solid_collider(node: &Node) -> bool {
    node.components
        .iter()
        .any(|c| matches!(c, Component::Collider { trigger: false, .. }))
}

fn validate_level_layout(
    scene: &Scene,
    scene_path: &str,
    expanded: &[Node],
    preset: crate::types::Preset,
    issues: &mut Vec<ValidationIssue>,
) {
    let scale = match preset {
        crate::types::Preset::Weak => 0.6,
        crate::types::Preset::Balanced => 1.0,
        crate::types::Preset::Ultra => 1.5,
    };
    let max_node_tris = match preset {
        crate::types::Preset::Weak => 8000,
        crate::types::Preset::Balanced => 20000,
        crate::types::Preset::Ultra => 50000,
    };
    let instance_count = expanded
        .iter()
        .filter(|n| {
            n.components
                .iter()
                .any(|c| matches!(c, Component::PrefabInstance { .. }))
        })
        .count();
    if instance_count > 5000 && preset == crate::types::Preset::Weak {
        issues.push(issue(
            IssueSeverity::Warning,
            "PREFAB_INSTANCE_BUDGET",
            None,
            format!("{scene_path}.prefabInstances"),
            format!(
                "{} نمونهٔ پیش‌ساز روی دستگاه ضعیف ممکنه کند بشه؛ تعدادش رو کم کن یا پیش‌ساز سبک‌تر بساز.",
                instance_count
            ),
            format!(
                "{} prefab instances may be slow on weak devices; reduce them or simplify the prefab.",
                instance_count
            ),
        ));
    }
    let _ = (scale, max_node_tris);
    let mut colliders: Vec<(String, String, crate::level::Aabb)> = Vec::new();
    for node in expanded {
        if !has_solid_collider(node) {
            continue;
        }
        if let Some(b) = crate::level::node_world_bounds(expanded, &node.id) {
            colliders.push((node.id.clone(), node.name.clone(), b));
        }
    }
    colliders.sort_by(|a, b| a.2.min[0].total_cmp(&b.2.min[0]));
    let mut overlap_count = 0usize;
    for i in 0..colliders.len() {
        for j in i + 1..colliders.len() {
            let (id_a, name_a, a) = &colliders[i];
            let (_, name_b, b) = &colliders[j];
            if b.min[0] >= a.max[0] - 0.05 {
                break;
            }
            if a.overlaps(b, 0.05) {
                overlap_count += 1;
                if overlap_count <= 8 {
                    issues.push(issue(
                        IssueSeverity::Warning,
                        "OVERLAPPING_COLLIDERS",
                        Some(id_a.clone()),
                        format!("{scene_path}.colliders[{id_a}]"),
                        format!("برخورد «{name_a}» و «{name_b}» روی هم افتاده؛ ممکنه بازیکن گیر کنه."),
                        format!("Colliders on \"{name_a}\" and \"{name_b}\" overlap; characters may get stuck."),
                    ));
                }
            }
        }
    }
    if let Some(terrain) = &scene.terrain {
        let mut floating = 0usize;
        let mut out_of_bounds = 0usize;
        let half = [terrain.size[0] * 0.5, terrain.size[1] * 0.5];
        for (id, name, b) in &colliders {
            let c = b.center();
            let ground = terrain.height_at(c[0], c[2]);
            if b.min[1] > ground + 4.0 && floating < 8 {
                floating += 1;
                issues.push(issue(
                    IssueSeverity::Warning,
                    "FLOATING_OBJECT",
                    Some(id.clone()),
                    format!("{scene_path}.floating[{id}]"),
                    format!(
                        "«{name}» حدود {:.1} متر بالای زمین معلقه.",
                        b.min[1] - ground
                    ),
                    format!(
                        "\"{name}\" floats about {:.1} m above the terrain.",
                        b.min[1] - ground
                    ),
                ));
            }
            if (c[0].abs() > half[0] + 2.0 || c[2].abs() > half[1] + 2.0) && out_of_bounds < 8 {
                out_of_bounds += 1;
                issues.push(issue(
                    IssueSeverity::Warning,
                    "OUT_OF_BOUNDS",
                    Some(id.clone()),
                    format!("{scene_path}.outOfBounds[{id}]"),
                    format!("«{name}» بیرون محدودهٔ زمین قرار گرفته."),
                    format!("\"{name}\" sits outside the terrain bounds."),
                ));
            }
        }
    }
}

fn valid_hex_color(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.len() == 7 && bytes[0] == b'#' && bytes[1..].iter().all(|b| b.is_ascii_hexdigit())
}

pub fn preset_name_fa(preset: crate::types::Preset) -> &'static str {
    match preset {
        crate::types::Preset::Weak => "سبک",
        crate::types::Preset::Balanced => "متعادل",
        crate::types::Preset::Ultra => "فوق‌العاده",
    }
}

pub fn preset_name_en(preset: crate::types::Preset) -> &'static str {
    match preset {
        crate::types::Preset::Weak => "weak",
        crate::types::Preset::Balanced => "balanced",
        crate::types::Preset::Ultra => "ultra",
    }
}

pub fn has_errors(issues: &[ValidationIssue]) -> bool {
    issues.iter().any(|i| i.severity == IssueSeverity::Error)
}

pub trait IfEmpty {
    fn if_empty<'a>(&'a self, fallback: &'a str) -> &'a str;
}

impl IfEmpty for String {
    fn if_empty<'a>(&'a self, fallback: &'a str) -> &'a str {
        if self.trim().is_empty() {
            fallback
        } else {
            self.as_str()
        }
    }
}

/// Convenience: first scene or a default empty scene description for messages.
pub fn primary_scene(project: &Project) -> Option<&Scene> {
    project.scenes.first()
}
