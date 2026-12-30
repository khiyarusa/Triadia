use crate::canonical::canonical_json;
use crate::types::{
    Component, MeshShape, Node, NodeKind, Preset, Project, Scene, Settings, Transform,
};
use crate::validate::{validate_project, IssueSeverity, ValidationIssue};
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Migration {
    pub from: u32,
    pub to: u32,
    pub note_fa: String,
    pub note_en: String,
}

/// Known migration chain (oldest to newest) for UI/reporting and tests.
pub fn migration_chain() -> Vec<Migration> {
    vec![Migration {
        from: 0,
        to: 1,
        note_fa: "پروژه از قالب قدیمی نسخهٔ ۰ به نسخهٔ ۱ منتقل شد.".into(),
        note_en: "Project migrated from legacy schema v0 to v1.".into(),
    }]
}

/// Normalise raw JSON to the current IR version. Every bump must add a
/// migrator arm here and before/after golden fixtures under fixtures/.
pub fn migrate_value(mut value: Value) -> Result<(Value, Vec<Migration>), String> {
    let mut migrations = Vec::new();
    loop {
        let version = value
            .get("irVersion")
            .and_then(|v| v.as_u64())
            .map(|v| v as u32)
            .or_else(|| {
                value
                    .get("version")
                    .and_then(|v| v.as_u64())
                    .map(|v| v as u32)
            })
            .unwrap_or(0);
        if version == crate::IR_SCHEMA_VERSION {
            return Ok((value, migrations));
        }
        if version > crate::IR_SCHEMA_VERSION {
            return Err(format!(
                "IR version {version} is newer than supported version {}; open read-only",
                crate::IR_SCHEMA_VERSION
            ));
        }
        match version {
            0 => {
                value = migrate_v0_to_v1(value)?;
                migrations.push(Migration {
                    from: 0,
                    to: 1,
                    note_fa: "پروژه از قالب قدیمی نسخهٔ ۰ به نسخهٔ ۱ منتقل شد.".into(),
                    note_en: "Project migrated from legacy schema v0 to v1.".into(),
                });
            }
            other => {
                return Err(format!("no migration defined from IR version {other}"));
            }
        }
    }
}

/// v0 was a pre-IR shape: `{version:0,id,name,objects:[{id,name,type,position}]}`.
fn migrate_v0_to_v1(value: Value) -> Result<Value, String> {
    let id = value
        .get("id")
        .and_then(|v| v.as_str())
        .unwrap_or("proj-legacy")
        .to_string();
    let name = value
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or("Legacy project")
        .to_string();
    let scene_id = format!("{id}-scene");
    let mut nodes = Vec::new();
    if let Some(objects) = value.get("objects").and_then(|v| v.as_array()) {
        for obj in objects {
            let node_id = obj
                .get("id")
                .and_then(|v| v.as_str())
                .unwrap_or("legacy-node")
                .to_string();
            let node_name = obj
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("Object")
                .to_string();
            let kind_text = obj.get("type").and_then(|v| v.as_str()).unwrap_or("box");
            let position: [f64; 3] = obj
                .get("position")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    let get = |i: usize| arr.get(i).and_then(|x| x.as_f64()).unwrap_or(0.0);
                    [get(0), get(1), get(2)]
                })
                .unwrap_or([0.0, 0.0, 0.0]);
            let shape = match kind_text {
                "sphere" => MeshShape::Sphere { radius: 0.5 },
                "cylinder" => MeshShape::Cylinder {
                    radius: 0.5,
                    height: 2.0,
                },
                _ => MeshShape::Box {
                    size: [1.0, 1.0, 1.0],
                },
            };
            nodes.push(Node {
                id: node_id,
                parent_id: None,
                name: node_name,
                transform: Transform {
                    position,
                    ..Transform::default()
                },
                kind: NodeKind::Mesh,
                components: vec![Component::Mesh { shape }],
                visible: true,
                locked: false,
                tags: vec!["migrated".into()],
            });
        }
    }
    let root_node_ids = nodes.iter().map(|n| n.id.clone()).collect::<Vec<_>>();
    let mut created_with = crate::PRODUCT_NAME.to_string();
    created_with.push_str(" migration v0->v1");
    let project = Project {
        ir_version: 1,
        id: id.clone(),
        name_fa: name.clone(),
        name_en: name,
        template_origin: "migrated-v0".into(),
        created_with,
        settings: Settings {
            preset: Preset::Balanced,
            ..Settings::default()
        },
        scenes: vec![Scene {
            id: scene_id,
            name_fa: "صحنهٔ اصلی".into(),
            name_en: "Main scene".into(),
            root_node_ids,
            nodes,
            environment: Default::default(),
            spawn_points: Vec::new(),
            terrain: None,
        }],
        assets: Vec::new(),
        behaviors: Vec::new(),
        prefabs: Vec::new(),
        materials: Vec::new(),
        strings: Default::default(),
        meta: Default::default(),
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
    };
    serde_json::to_value(&project).map_err(|e| e.to_string())
}

/// Parse arbitrary bytes: corrupt input must return a human fa/en error and
/// never panic or hang. Unknown fields are tolerated by serde.
pub fn parse_project_bytes(bytes: &[u8]) -> Result<Project, IrError> {
    let value: Value = serde_json::from_slice(bytes).map_err(|e| IrError::Parse(e.to_string()))?;
    migrate_and_parse_value(value)
}

pub fn migrate_and_parse_value(value: Value) -> Result<Project, IrError> {
    let (migrated, _notes) = migrate_value(value).map_err(IrError::Migration)?;
    let project: Project =
        serde_json::from_value(migrated).map_err(|e| IrError::Parse(e.to_string()))?;
    Ok(project)
}

pub fn parse_and_validate(bytes: &[u8]) -> Result<Project, Vec<ValidationIssue>> {
    let project = parse_project_bytes(bytes).map_err(|e| e.to_validation_issues())?;
    let issues = validate_project(&project);
    if issues.iter().any(|i| i.severity == IssueSeverity::Error) {
        Err(issues)
    } else {
        Ok(project)
    }
}

#[derive(Debug, Clone, thiserror::Error)]
pub enum IrError {
    #[error("parse error: {0}")]
    Parse(String),
    #[error("migration error: {0}")]
    Migration(String),
    #[error("canonical error: {0}")]
    Canonical(String),
    #[error("validation error: {0}")]
    Validation(String),
}

impl IrError {
    pub fn message_fa(&self) -> String {
        match self {
            IrError::Parse(_) => "فایل پروژهٔ Triadia خوانده نشد؛ ممکنه خراب یا ناقص باشه.".into(),
            IrError::Migration(m) => {
                format!("این فایل پروژه با نسخهٔ فعلی هم‌خوانی نداره: {}", m)
            }
            IrError::Canonical(_) => "نوشتن پروژه به شکل استاندارد ممکن نشد.".into(),
            IrError::Validation(m) => format!("محتوای پروژه ایراد داره: {m}"),
        }
    }

    pub fn message_en(&self) -> String {
        match self {
            IrError::Parse(_) => {
                "The Triadia project file could not be read; it may be corrupt or incomplete."
                    .into()
            }
            IrError::Migration(m) => {
                format!("This project file does not match this app version: {m}")
            }
            IrError::Canonical(_) => "The project could not be written in canonical form.".into(),
            IrError::Validation(m) => format!("The project content is invalid: {m}"),
        }
    }

    pub fn to_validation_issues(&self) -> Vec<ValidationIssue> {
        vec![ValidationIssue {
            severity: IssueSeverity::Error,
            code: "IR_READ_ERROR".into(),
            node_id: None,
            path: "project".into(),
            message_fa: self.message_fa(),
            message_en: self.message_en(),
        }]
    }
}

pub fn save_canonical(project: &Project) -> Result<String, IrError> {
    canonical_json(project).map_err(IrError::Canonical)
}
