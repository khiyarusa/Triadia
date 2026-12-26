use ir::types::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// Closed command set. Every IR mutation goes through one of these commands
/// on the Command Bus; no direct IR write API is exposed outside the bus.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Command {
    CreateNode {
        #[serde(default)]
        scene_id: Option<String>,
        node: Node,
    },
    DeleteNodes {
        #[serde(default)]
        scene_id: Option<String>,
        node_ids: Vec<String>,
    },
    /// Internal restore command used as the inverse of DeleteNodes.
    RestoreNodes {
        #[serde(default)]
        scene_id: Option<String>,
        nodes: Vec<Node>,
        #[serde(default)]
        behaviors: Vec<BehaviorDef>,
        #[serde(default)]
        spawn_points: Vec<SpawnPoint>,
        /// Restore behavior components removed from surviving nodes: (node_id, index, component).
        #[serde(default)]
        restore_components: Vec<(String, usize, Component)>,
    },
    DuplicateNodes {
        #[serde(default)]
        scene_id: Option<String>,
        node_ids: Vec<String>,
        /// Deterministic namespace used to derive new ids for copies.
        id_namespace: String,
    },
    ReparentNode {
        node_id: String,
        #[serde(default)]
        new_parent_id: Option<String>,
    },
    RenameNode {
        node_id: String,
        name: String,
    },
    SetTransform {
        node_id: String,
        transform: Transform,
    },
    SetVisible {
        node_id: String,
        visible: bool,
    },
    SetLocked {
        node_id: String,
        locked: bool,
    },
    SetTags {
        node_id: String,
        tags: Vec<String>,
    },
    AddComponent {
        node_id: String,
        component: Component,
        /// Insertion index; omitted appends. Set on inverse of RemoveComponent.
        #[serde(default)]
        index: Option<usize>,
    },
    RemoveComponent {
        node_id: String,
        component_type: String,
    },
    /// Internal inverse of AddComponent: removes the component at exact index.
    RemoveComponentAt {
        node_id: String,
        index: usize,
    },
    SetComponentField {
        node_id: String,
        component_type: String,
        field: String,
        value: Value,
    },
    AddBehaviorCard {
        behavior: BehaviorDef,
    },
    RemoveBehaviorCard {
        behavior_id: String,
    },
    SetBehaviorCard {
        behavior: BehaviorDef,
    },
    InstallAsset {
        asset: AssetRef,
    },
    RemoveAsset {
        asset_id: String,
    },
    SetTexture {
        node_id: String,
        #[serde(default)]
        texture_asset_id: Option<String>,
    },
    SetEnvironment {
        #[serde(default)]
        scene_id: Option<String>,
        environment: Environment,
    },
    SetPreset {
        preset: Preset,
    },
    SetAdvancedGraphics {
        advanced: AdvancedGraphics,
    },
    SetProjectName {
        name_fa: String,
        name_en: String,
    },
    SetStrings {
        locale: String,
        entries: BTreeMap<String, String>,
    },
    SetExportSettings {
        export: ExportSettings,
    },
    // ---- Stage 02 additions: full IR coverage ----
    SetSceneName {
        scene_id: String,
        name_fa: String,
        name_en: String,
    },
    SetSpawnPoints {
        #[serde(default)]
        scene_id: Option<String>,
        spawn_points: Vec<SpawnPoint>,
    },
    SetInputMap {
        input: BTreeMap<String, Vec<String>>,
    },
    SetAudioSettings {
        audio: AudioSettings,
    },
    /// Broad/destructive: replaces a whole scene. Requires confirmation.
    ReplaceScene {
        scene_id: String,
        scene: Scene,
    },
    /// Broad: bulk re-material of several nodes in one transaction. Requires confirmation.
    BulkRematerial {
        #[serde(default)]
        scene_id: Option<String>,
        node_ids: Vec<String>,
        #[serde(default)]
        color: Option<String>,
        #[serde(default)]
        roughness: Option<f64>,
        #[serde(default)]
        metalness: Option<f64>,
    },
    // ---- Internal inverse helpers (never accepted from UI/agent) ----
    RestoreComponents {
        entries: Vec<(String, usize, Component)>,
    },
    SetComponentAtIndex {
        node_id: String,
        index: usize,
        component: Component,
    },
    RemoveLocale {
        locale: String,
    },
}

impl Command {
    pub fn kind(&self) -> &'static str {
        match self {
            Command::CreateNode { .. } => "createNode",
            Command::DeleteNodes { .. } => "deleteNodes",
            Command::RestoreNodes { .. } => "restoreNodes",
            Command::DuplicateNodes { .. } => "duplicateNodes",
            Command::ReparentNode { .. } => "reparentNode",
            Command::RenameNode { .. } => "renameNode",
            Command::SetTransform { .. } => "setTransform",
            Command::SetVisible { .. } => "setVisible",
            Command::SetLocked { .. } => "setLocked",
            Command::SetTags { .. } => "setTags",
            Command::AddComponent { .. } => "addComponent",
            Command::RemoveComponent { .. } => "removeComponent",
            Command::RemoveComponentAt { .. } => "removeComponentAt",
            Command::SetComponentField { .. } => "setComponentField",
            Command::AddBehaviorCard { .. } => "addBehaviorCard",
            Command::RemoveBehaviorCard { .. } => "removeBehaviorCard",
            Command::SetBehaviorCard { .. } => "setBehaviorCard",
            Command::InstallAsset { .. } => "installAsset",
            Command::RemoveAsset { .. } => "removeAsset",
            Command::SetTexture { .. } => "setTexture",
            Command::SetEnvironment { .. } => "setEnvironment",
            Command::SetPreset { .. } => "setPreset",
            Command::SetAdvancedGraphics { .. } => "setAdvancedGraphics",
            Command::SetProjectName { .. } => "setProjectName",
            Command::SetStrings { .. } => "setStrings",
            Command::SetExportSettings { .. } => "setExportSettings",
            Command::SetSceneName { .. } => "setSceneName",
            Command::SetSpawnPoints { .. } => "setSpawnPoints",
            Command::SetInputMap { .. } => "setInputMap",
            Command::SetAudioSettings { .. } => "setAudioSettings",
            Command::ReplaceScene { .. } => "replaceScene",
            Command::BulkRematerial { .. } => "bulkRematerial",
            Command::RestoreComponents { .. } => "restoreComponents",
            Command::SetComponentAtIndex { .. } => "setComponentAtIndex",
            Command::RemoveLocale { .. } => "removeLocale",
        }
    }

    /// Commands that are internal inverse helpers are not accepted from users
    /// or agents directly.
    pub fn is_internal(&self) -> bool {
        matches!(
            self,
            Command::RestoreNodes { .. }
                | Command::RemoveComponentAt { .. }
                | Command::RestoreComponents { .. }
                | Command::SetComponentAtIndex { .. }
                | Command::RemoveLocale { .. }
        )
    }

    pub fn is_confirmation_worthy(&self, project: &Project) -> bool {
        match self {
            Command::DeleteNodes { scene_id, node_ids } => {
                if node_ids.len() >= 3 {
                    return true;
                }
                let scenes: Vec<&Scene> = match scene_id {
                    Some(id) => project.scenes.iter().filter(|s| &s.id == id).collect(),
                    None => project.scenes.iter().collect(),
                };
                let mut subtree = 0usize;
                for scene in scenes {
                    for node in &scene.nodes {
                        if node_ids.contains(&node.id) {
                            if matches!(
                                node.kind,
                                NodeKind::Character
                                    | NodeKind::Spawn
                                    | NodeKind::Checkpoint
                                    | NodeKind::Camera
                            ) {
                                return true;
                            }
                            subtree += count_subtree(scene, &node.id);
                        }
                    }
                }
                subtree >= 3
            }
            Command::ReplaceScene { .. } | Command::BulkRematerial { .. } => true,
            _ => false,
        }
    }

    pub fn confirmation_text(&self) -> Option<(String, String)> {
        match self {
            Command::DeleteNodes { node_ids, .. } => Some((
                format!(
                    "قراره {} تا جسم (با زیرمجموعه‌هاشون) حذف بشن. مطمئنی؟",
                    fa_number(node_ids.len())
                ),
                format!(
                    "This will delete {} entities (with their children). Are you sure?",
                    node_ids.len()
                ),
            )),
            Command::ReplaceScene { .. } => Some((
                "قراره کل صحنه با نسخهٔ تازه جایگزین بشه. مطمئنی؟".into(),
                "This will replace the whole scene with a new version. Are you sure?".into(),
            )),
            Command::BulkRematerial { node_ids, .. } => Some((
                format!(
                    "قراره متریال {} تا جسم با هم عوض بشه. مطمئنی؟",
                    fa_number(node_ids.len())
                ),
                format!(
                    "This will change the material of {} entities at once. Are you sure?",
                    node_ids.len()
                ),
            )),
            _ => None,
        }
    }
}

pub fn count_subtree(scene: &Scene, root_id: &str) -> usize {
    let mut count = 0usize;
    let mut stack = vec![root_id.to_string()];
    while let Some(id) = stack.pop() {
        count += 1;
        for node in &scene.nodes {
            if node.parent_id.as_deref() == Some(id.as_str()) {
                stack.push(node.id.clone());
            }
        }
    }
    count
}

pub fn fa_number(n: impl ToString) -> String {
    n.to_string()
        .chars()
        .map(|c| match c {
            '0' => '۰',
            '1' => '۱',
            '2' => '۲',
            '3' => '۳',
            '4' => '۴',
            '5' => '۵',
            '6' => '۶',
            '7' => '۷',
            '8' => '۸',
            '9' => '۹',
            c => c,
        })
        .collect()
}

pub fn component_type_name(component: &Component) -> &'static str {
    match component {
        Component::Mesh { .. } => "mesh",
        Component::Material { .. } => "material",
        Component::Light { .. } => "light",
        Component::Camera { .. } => "camera",
        Component::Collider { .. } => "collider",
        Component::RigidBody { .. } => "rigidBody",
        Component::Character { .. } => "character",
        Component::Behavior { .. } => "behavior",
        Component::Audio { .. } => "audio",
        Component::Particle { .. } => "particle",
    }
}

pub fn component_label_fa(component_type: &str) -> &'static str {
    match component_type {
        "mesh" => "شکل سه‌بعدی",
        "material" => "متریال",
        "light" => "نور",
        "camera" => "دوربین",
        "collider" => "برخورد",
        "rigidBody" => "جسم فیزیکی",
        "character" => "کنترل بازیکن",
        "behavior" => "رفتار",
        "audio" => "صدا",
        "particle" => "ذره‌ها",
        _ => "قطعه",
    }
}

pub fn component_label_en(component_type: &str) -> &'static str {
    match component_type {
        "mesh" => "Mesh shape",
        "material" => "Material",
        "light" => "Light",
        "camera" => "Camera",
        "collider" => "Collider",
        "rigidBody" => "Rigid body",
        "character" => "Player controller",
        "behavior" => "Behavior",
        "audio" => "Audio",
        "particle" => "Particles",
        _ => "Component",
    }
}
