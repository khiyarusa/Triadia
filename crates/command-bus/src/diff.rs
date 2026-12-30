use crate::command::{component_label_en, component_label_fa, fa_number};
use ir::terrain::Terrain;
use ir::types::*;
use ir::validate::ValidationIssue;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DiffEntity {
    pub id: String,
    pub name: String,
    pub kind: NodeKind,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FieldChange {
    pub target_id: String,
    pub target_name: String,
    pub field: String,
    pub old: Value,
    pub new: Value,
    pub label_fa: String,
    pub label_en: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct BudgetCounts {
    pub nodes: u32,
    pub lights: u32,
    pub triangles: u32,
    pub particles: u32,
    #[serde(default)]
    pub terrain_triangles: u32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct BudgetDelta {
    pub old: BudgetCounts,
    pub new: BudgetCounts,
    pub nodes_delta: i64,
    pub lights_delta: i64,
    pub triangles_delta: i64,
    pub particles_delta: i64,
    #[serde(default)]
    pub terrain_triangles_delta: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Diff {
    pub before_hash: String,
    pub after_hash: String,
    pub changed: bool,
    pub added_nodes: Vec<DiffEntity>,
    pub removed_nodes: Vec<DiffEntity>,
    pub changed_fields: Vec<FieldChange>,
    pub added_behaviors: Vec<String>,
    pub removed_behaviors: Vec<String>,
    pub added_assets: Vec<String>,
    pub removed_assets: Vec<String>,
    pub budget_delta: BudgetDelta,
    pub warnings: Vec<ValidationIssue>,
    pub human_fa: Vec<String>,
    pub human_en: Vec<String>,
    pub summary_fa: String,
    pub summary_en: String,
}

pub fn budget_counts(project: &Project) -> BudgetCounts {
    let mut counts = BudgetCounts::default();
    for scene in &project.scenes {
        if let Some(terrain) = &scene.terrain {
            counts.terrain_triangles += terrain.triangle_count(project.settings.preset);
        }
        let expanded =
            ir::level::expand_scene_nodes(project, scene).unwrap_or_else(|_| scene.nodes.clone());
        for node in &expanded {
            counts.nodes += 1;
            for component in &node.components {
                match component {
                    Component::Light { light_type, .. } if light_type != "ambient" => {
                        counts.lights += 1
                    }
                    Component::Mesh { shape } => {
                        counts.triangles += ir::types::estimate_triangles(shape)
                    }
                    Component::Particle {
                        amount, emitting, ..
                    } if *emitting => counts.particles += *amount,
                    _ => {}
                }
            }
        }
    }
    counts
}

fn terrain_summary(terrain: &Option<Terrain>) -> Value {
    match terrain {
        None => Value::Null,
        Some(t) => serde_json::json!({
            "resolution": t.resolution,
            "size": t.size,
            "heightScale": t.height_scale,
            "seed": t.seed,
            "layers": t.layers.len(),
            "heightHash": t.heightmap.hash,
            "splatHash": t.splat.hash,
            "holesHash": t.holes.hash,
            "scatter": t.scatter,
        }),
    }
}

fn node_field_label(field: &str) -> (String, String) {
    match field {
        "name" => ("نام".into(), "Name".into()),
        "position" => ("مکان".into(), "Position".into()),
        "rotation" => ("چرخش".into(), "Rotation".into()),
        "scale" => ("اندازه".into(), "Scale".into()),
        "visible" => ("نمایش".into(), "Visibility".into()),
        "locked" => ("قفل".into(), "Lock".into()),
        "parentId" => ("والد".into(), "Parent".into()),
        "tags" => ("برچسب‌ها".into(), "Tags".into()),
        "components" => ("قطعه‌ها".into(), "Components".into()),
        other => (other.to_string(), other.to_string()),
    }
}

pub fn preset_name_fa(preset: Preset) -> &'static str {
    match preset {
        Preset::Weak => "سبک",
        Preset::Balanced => "متعادل",
        Preset::Ultra => "فوق‌العاده",
    }
}

pub fn preset_name_en(preset: Preset) -> &'static str {
    match preset {
        Preset::Weak => "weak",
        Preset::Balanced => "balanced",
        Preset::Ultra => "ultra",
    }
}

fn node_map(project: &Project) -> BTreeMap<&str, &Node> {
    let mut map = BTreeMap::new();
    for scene in &project.scenes {
        for node in &scene.nodes {
            map.insert(node.id.as_str(), node);
        }
    }
    map
}

fn scene_map(project: &Project) -> BTreeMap<&str, &Scene> {
    project.scenes.iter().map(|s| (s.id.as_str(), s)).collect()
}

fn json_val<T: Serialize>(value: &T) -> Value {
    serde_json::to_value(value).unwrap_or(Value::Null)
}

pub fn compute_diff(old: &Project, new: &Project, warnings: Vec<ValidationIssue>) -> Diff {
    let before_hash = ir::content_hash(old).unwrap_or_default();
    let after_hash = ir::content_hash(new).unwrap_or_default();
    let old_nodes = node_map(old);
    let new_nodes = node_map(new);

    let mut added_nodes = Vec::new();
    for (id, node) in &new_nodes {
        if !old_nodes.contains_key(id) {
            added_nodes.push(DiffEntity {
                id: node.id.clone(),
                name: node.name.clone(),
                kind: node.kind,
            });
        }
    }
    let mut removed_nodes = Vec::new();
    for (id, node) in &old_nodes {
        if !new_nodes.contains_key(id) {
            removed_nodes.push(DiffEntity {
                id: node.id.clone(),
                name: node.name.clone(),
                kind: node.kind,
            });
        }
    }

    let mut changed_fields = Vec::new();
    let mut human_fa = Vec::new();
    let mut human_en = Vec::new();

    if !added_nodes.is_empty() {
        let names_fa = added_nodes
            .iter()
            .map(|n| n.name.clone())
            .collect::<Vec<_>>()
            .join("، ");
        let names_en = added_nodes
            .iter()
            .map(|n| n.name.clone())
            .collect::<Vec<_>>()
            .join(", ");
        human_fa.push(format!(
            "{} جسم اضافه می‌شه: {}",
            fa_number(added_nodes.len()),
            names_fa
        ));
        human_en.push(format!(
            "{} {} added: {}",
            added_nodes.len(),
            if added_nodes.len() == 1 {
                "entity"
            } else {
                "entities"
            },
            names_en
        ));
    }
    if !removed_nodes.is_empty() {
        let names_fa = removed_nodes
            .iter()
            .map(|n| n.name.clone())
            .collect::<Vec<_>>()
            .join("، ");
        let names_en = removed_nodes
            .iter()
            .map(|n| n.name.clone())
            .collect::<Vec<_>>()
            .join(", ");
        human_fa.push(format!(
            "{} جسم حذف می‌شه: {}",
            fa_number(removed_nodes.len()),
            names_fa
        ));
        human_en.push(format!(
            "{} {} removed: {}",
            removed_nodes.len(),
            if removed_nodes.len() == 1 {
                "entity"
            } else {
                "entities"
            },
            names_en
        ));
    }

    if old.material_graph != new.material_graph {
        let old_g: BTreeMap<&str, &ir::shader_graph::MaterialGraph> = old
            .material_graph
            .graphs
            .iter()
            .map(|g| (g.id.as_str(), g))
            .collect();
        let new_g: BTreeMap<&str, &ir::shader_graph::MaterialGraph> = new
            .material_graph
            .graphs
            .iter()
            .map(|g| (g.id.as_str(), g))
            .collect();
        let added: Vec<&&ir::shader_graph::MaterialGraph> = new_g
            .iter()
            .filter(|(id, _)| !old_g.contains_key(*id))
            .map(|(_, g)| g)
            .collect();
        let removed: Vec<&&ir::shader_graph::MaterialGraph> = old_g
            .iter()
            .filter(|(id, _)| !new_g.contains_key(*id))
            .map(|(_, g)| g)
            .collect();
        let changed: Vec<&&ir::shader_graph::MaterialGraph> = new_g
            .iter()
            .filter(|(id, g)| old_g.get(*id).map(|o| o != *g).unwrap_or(false))
            .map(|(_, g)| g)
            .collect();
        if !added.is_empty() {
            human_fa.push(format!(
                "{} گراف متریال اضافه شد: {}",
                fa_number(added.len()),
                added
                    .iter()
                    .map(|g| g.name_fa.clone())
                    .collect::<Vec<_>>()
                    .join("، ")
            ));
            human_en.push(format!(
                "{} material graph(s) added: {}",
                added.len(),
                added
                    .iter()
                    .map(|g| g.name_en.clone())
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        if !removed.is_empty() {
            human_fa.push(format!(
                "{} گراف متریال حذف شد: {}",
                fa_number(removed.len()),
                removed
                    .iter()
                    .map(|g| g.name_fa.clone())
                    .collect::<Vec<_>>()
                    .join("، ")
            ));
            human_en.push(format!(
                "{} material graph(s) removed: {}",
                removed.len(),
                removed
                    .iter()
                    .map(|g| g.name_en.clone())
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        for g in changed {
            human_fa.push(format!(
                "گراف متریال «{}» عوض شد ({} گره، {} اتصال)",
                g.name_fa,
                fa_number(g.nodes.len()),
                fa_number(g.edges.len())
            ));
            human_en.push(format!(
                "Material graph \"{}\" changed ({} node(s), {} connection(s))",
                g.name_en,
                g.nodes.len(),
                g.edges.len()
            ));
            changed_fields.push(FieldChange {
                target_id: g.id.clone(),
                target_name: g.name_en.clone(),
                field: "materialGraph".into(),
                old: json_val(&old_g.get(g.id.as_str()).map(|x| x.nodes.len())),
                new: json_val(&Some(g.nodes.len())),
                label_fa: "گره‌های متریال".into(),
                label_en: "Material nodes".into(),
            });
        }
        if old.material_graph.assignments != new.material_graph.assignments {
            human_fa.push(format!(
                "اختصاص متریال به {} جسم عوض شد",
                fa_number(new.material_graph.assignments.len())
            ));
            human_en.push(format!(
                "Material assignment changed for {} node(s)",
                new.material_graph.assignments.len()
            ));
        }
    }

    if old.environment_dynamics != new.environment_dynamics {
        let ow = &old.environment_dynamics.water;
        let nw = &new.environment_dynamics.water;
        if ow != nw {
            if !ow.enabled && nw.enabled {
                human_fa.push(format!(
                    "آب «{}» اضافه شد (موج {}، بازتاب {})",
                    nw.preset, nw.wave_height, nw.reflection
                ));
                human_en.push(format!(
                    "Water \"{}\" added (wave {}, {} reflections)",
                    nw.preset, nw.wave_height, nw.reflection
                ));
            } else if ow.enabled && !nw.enabled {
                human_fa.push("آب از صحنه برداشته شد".into());
                human_en.push("Water removed from the scene".into());
            } else {
                human_fa.push(format!(
                    "تنظیمات آب عوض شد (موج {}، بازتاب {})",
                    nw.wave_height, nw.reflection
                ));
                human_en.push(format!(
                    "Water settings changed (wave {}, {} reflections)",
                    nw.wave_height, nw.reflection
                ));
            }
            changed_fields.push(FieldChange {
                target_id: "water".into(),
                target_name: "Water".into(),
                field: "water".into(),
                old: json_val(&ow.enabled),
                new: json_val(&nw.enabled),
                label_fa: "آب".into(),
                label_en: "Water".into(),
            });
        }
        let os = &old.environment_dynamics.schedule;
        let ns = &new.environment_dynamics.schedule;
        if os.phases != ns.phases || os.looped != ns.looped {
            if os.phases.is_empty() && !ns.phases.is_empty() {
                human_fa.push(format!(
                    "برنامهٔ آب‌وهوا با {} مرحله اضافه شد",
                    fa_number(ns.phases.len())
                ));
                human_en.push(format!(
                    "Weather schedule added with {} phase(s)",
                    ns.phases.len()
                ));
            } else if !os.phases.is_empty() && ns.phases.is_empty() {
                human_fa.push("برنامهٔ آب‌وهوا پاک شد".into());
                human_en.push("Weather schedule cleared".into());
            } else {
                human_fa.push(format!(
                    "برنامهٔ آب‌وهوا عوض شد ({} مرحله)",
                    fa_number(ns.phases.len())
                ));
                human_en.push(format!(
                    "Weather schedule changed ({} phase(s))",
                    ns.phases.len()
                ));
            }
            changed_fields.push(FieldChange {
                target_id: "weatherSchedule".into(),
                target_name: "Weather schedule".into(),
                field: "weatherSchedule".into(),
                old: json_val(&os.phases.len()),
                new: json_val(&ns.phases.len()),
                label_fa: "مرحله‌های آب‌وهوا".into(),
                label_en: "Weather phases".into(),
            });
        }
        if os.lightning != ns.lightning {
            human_fa.push(if ns.lightning {
                "آذرخش روشن شد".into()
            } else {
                "آذرخش خاموش شد".into()
            });
            human_en.push(if ns.lightning {
                "Lightning turned on".into()
            } else {
                "Lightning turned off".into()
            });
        }
    }

    if old.physics_fun != new.physics_fun {
        let od = &old.physics_fun;
        let nd = &new.physics_fun;
        if od.destructibles.len() != nd.destructibles.len() {
            human_fa.push(format!(
                "تعداد اجسام شکستنی از {} به {} تغییر کرد",
                fa_number(od.destructibles.len()),
                fa_number(nd.destructibles.len())
            ));
            human_en.push(format!(
                "Destructibles changed from {} to {}",
                od.destructibles.len(),
                nd.destructibles.len()
            ));
        } else if od.destructibles != nd.destructibles {
            human_fa.push(format!(
                "تنظیمات {} جسم شکستنی عوض شد",
                fa_number(nd.destructibles.len())
            ));
            human_en.push(format!(
                "Settings of {} destructible(s) changed",
                nd.destructibles.len()
            ));
        }
        if od.joints != nd.joints {
            human_fa.push(format!(
                "مفصل‌ها عوض شدن ({} مفصل)",
                fa_number(nd.joints.len())
            ));
            human_en.push(format!("Joints changed ({} joint(s))", nd.joints.len()));
        }
        if od.ragdolls != nd.ragdolls {
            human_fa.push(format!(
                "راگدال‌ها عوض شدن ({} راگدال)",
                fa_number(nd.ragdolls.len())
            ));
            human_en.push(format!(
                "Ragdolls changed ({} ragdoll(s))",
                nd.ragdolls.len()
            ));
        }
        changed_fields.push(FieldChange {
            target_id: "physicsFun".into(),
            target_name: "Physics".into(),
            field: "physicsFun".into(),
            old: json_val(&(od.destructibles.len() + od.joints.len() + od.ragdolls.len())),
            new: json_val(&(nd.destructibles.len() + nd.joints.len() + nd.ragdolls.len())),
            label_fa: "اجسام فیزیک".into(),
            label_en: "Physics objects".into(),
        });
    }

    if old.profile_save != new.profile_save {
        let op = &old.profile_save;
        let np = &new.profile_save;
        if op.profiles.len() != np.profiles.len() {
            human_fa.push(format!(
                "تعداد پروفایل‌ها از {} به {} تغییر کرد",
                fa_number(op.profiles.len()),
                fa_number(np.profiles.len())
            ));
            human_en.push(format!(
                "Profiles changed from {} to {}",
                op.profiles.len(),
                np.profiles.len()
            ));
        } else if op.profiles != np.profiles {
            human_fa.push("تنظیمات پروفایل‌ها عوض شد".into());
            human_en.push("Profile settings changed".into());
        }
        if op.achievements != np.achievements {
            human_fa.push(format!(
                "دستاوردها عوض شدن ({} دستاورد)",
                fa_number(np.achievements.len())
            ));
            human_en.push(format!(
                "Achievements changed ({} achievement(s))",
                np.achievements.len()
            ));
        }
        if op.save != np.save {
            human_fa.push("تنظیمات جایگاه‌های ذخیره و پشتیبان عوض شد".into());
            human_en.push("Save slot and backup settings changed".into());
        }
        changed_fields.push(FieldChange {
            target_id: "profileSave".into(),
            target_name: "Profiles and saves".into(),
            field: "profileSave".into(),
            old: json_val(&(op.profiles.len() + op.achievements.len())),
            new: json_val(&(np.profiles.len() + np.achievements.len())),
            label_fa: "پروفایل‌ها و دستاوردها".into(),
            label_en: "Profiles and achievements".into(),
        });
    }

    if old.accessibility != new.accessibility {
        let oa = &old.accessibility;
        let na = &new.accessibility;
        if oa.ui_scale != na.ui_scale || oa.high_contrast != na.high_contrast {
            human_fa.push(format!(
                "بزرگ‌نمایی رابط ×{} و کنتراست بالا {} شد",
                na.ui_scale,
                if na.high_contrast {
                    "روشن"
                } else {
                    "خاموش"
                }
            ));
            human_en.push(format!(
                "UI scale ×{} and high contrast {}",
                na.ui_scale,
                if na.high_contrast { "on" } else { "off" }
            ));
        }
        if oa.color_filter != na.color_filter
            || oa.reduce_motion != na.reduce_motion
            || oa.flash_rate_hz != na.flash_rate_hz
        {
            human_fa.push(format!(
                "فیلتر رنگ {}، کاهش حرکت {} و سقف چشمک {} در ثانیه شد",
                na.color_filter,
                if na.reduce_motion {
                    "روشن"
                } else {
                    "خاموش"
                },
                na.flash_rate_hz
            ));
            human_en.push(format!(
                "Colour filter {}, reduced motion {}, flash cap {} per second",
                na.color_filter,
                if na.reduce_motion { "on" } else { "off" },
                na.flash_rate_hz
            ));
        }
        if oa.subtitles != na.subtitles || oa.subtitle_size != na.subtitle_size {
            human_fa.push(format!(
                "زیرنویس {} با اندازهٔ {}",
                if na.subtitles {
                    "روشن"
                } else {
                    "خاموش"
                },
                na.subtitle_size
            ));
            human_en.push(format!(
                "Subtitles {} at {} size",
                if na.subtitles { "on" } else { "off" },
                na.subtitle_size
            ));
        }
        if oa.keyboard_remaps != na.keyboard_remaps {
            human_fa.push(format!(
                "{} کلید جایگزین عوض شد",
                fa_number(na.keyboard_remaps.len())
            ));
            human_en.push(format!("{} key remap(s) changed", na.keyboard_remaps.len()));
        }
        if oa.touch_alternatives != na.touch_alternatives {
            human_fa.push("جایگزین‌های لمسی عوض شدن".into());
            human_en.push("Touch alternatives changed".into());
        }
        if oa.subtitle_cues != na.subtitle_cues {
            human_fa.push(format!(
                "پیام‌های زیرنویس عوض شدن ({} پیام)",
                fa_number(na.subtitle_cues.len())
            ));
            human_en.push(format!(
                "Subtitle cues changed ({} cue(s))",
                na.subtitle_cues.len()
            ));
        }
        changed_fields.push(FieldChange {
            target_id: "accessibility".into(),
            target_name: "Accessibility".into(),
            field: "accessibility".into(),
            old: json_val(&oa.color_filter),
            new: json_val(&na.color_filter),
            label_fa: "دسترس‌پذیری".into(),
            label_en: "Accessibility".into(),
        });
    }

    if old.bot != new.bot {
        if old.bot.runs.len() != new.bot.runs.len() {
            human_fa.push(format!(
                "تعداد اجراهای ربات از {} به {} تغییر کرد",
                fa_number(old.bot.runs.len()),
                fa_number(new.bot.runs.len())
            ));
            human_en.push(format!(
                "Bot runs changed from {} to {}",
                old.bot.runs.len(),
                new.bot.runs.len()
            ));
        } else if old.bot != new.bot {
            human_fa.push(format!(
                "تنظیمات {} اجرای ربات عوض شد",
                fa_number(new.bot.runs.len())
            ));
            human_en.push(format!(
                "Settings of {} bot run(s) changed",
                new.bot.runs.len()
            ));
        }
        changed_fields.push(FieldChange {
            target_id: "bot".into(),
            target_name: "Playtest bots".into(),
            field: "bot".into(),
            old: json_val(&old.bot.runs.len()),
            new: json_val(&new.bot.runs.len()),
            label_fa: "اجراهای ربات".into(),
            label_en: "Bot runs".into(),
        });
    }

    if old.code != new.code {
        let old_ids: BTreeMap<&str, &ir::code::CodeModule> = old
            .code
            .modules
            .iter()
            .map(|m| (m.id.as_str(), m))
            .collect();
        let new_ids: BTreeMap<&str, &ir::code::CodeModule> = new
            .code
            .modules
            .iter()
            .map(|m| (m.id.as_str(), m))
            .collect();
        let added: Vec<&ir::code::CodeModule> = new_ids
            .iter()
            .filter(|(id, _)| !old_ids.contains_key(*id))
            .map(|(_, m)| *m)
            .collect();
        let removed: Vec<&ir::code::CodeModule> = old_ids
            .iter()
            .filter(|(id, _)| !new_ids.contains_key(*id))
            .map(|(_, m)| *m)
            .collect();
        let changed: Vec<&ir::code::CodeModule> = new_ids
            .iter()
            .filter(|(id, m)| old_ids.get(*id).map(|o| o != *m).unwrap_or(false))
            .map(|(_, m)| *m)
            .collect();
        if !added.is_empty() {
            human_fa.push(format!(
                "{} ماژول کد اضافه شد: {}",
                fa_number(added.len()),
                added
                    .iter()
                    .map(|m| m.name_fa.clone())
                    .collect::<Vec<_>>()
                    .join("، ")
            ));
            human_en.push(format!(
                "{} code module(s) added: {}",
                added.len(),
                added
                    .iter()
                    .map(|m| m.name_en.clone())
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        if !removed.is_empty() {
            human_fa.push(format!(
                "{} ماژول کد حذف شد: {}",
                fa_number(removed.len()),
                removed
                    .iter()
                    .map(|m| m.name_fa.clone())
                    .collect::<Vec<_>>()
                    .join("، ")
            ));
            human_en.push(format!(
                "{} code module(s) removed: {}",
                removed.len(),
                removed
                    .iter()
                    .map(|m| m.name_en.clone())
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        for m in &changed {
            let prev = old_ids.get(m.id.as_str()).unwrap();
            let old_lines = prev.source.lines().count();
            let new_lines = m.source.lines().count();
            human_fa.push(format!(
                "کد ماژول «{}» عوض شد ({} خط به {} خط، تاریخچه {} نسخه)",
                m.name_fa,
                fa_number(old_lines),
                fa_number(new_lines),
                fa_number(m.history.len())
            ));
            human_en.push(format!(
                "Code module \"{}\" changed ({old_lines} → {new_lines} lines, history {} revision(s))",
                m.name_en,
                m.history.len()
            ));
            changed_fields.push(FieldChange {
                target_id: m.id.clone(),
                target_name: m.name_en.clone(),
                field: "code".into(),
                old: json_val(&Some(old_lines)),
                new: json_val(&Some(new_lines)),
                label_fa: "خطوط کد".into(),
                label_en: "Code lines".into(),
            });
        }
        if old.code.schema_version != new.code.schema_version {
            human_en.push("Code schema version changed".into());
            human_fa.push("نسخهٔ ساختار کد عوض شد".into());
        }
    }

    if old.graph != new.graph {
        let old_g = old.graph.active();
        let new_g = new.graph.active();
        let new_title_fa = new_g
            .map(|g| g.name_fa.clone())
            .unwrap_or_else(|| "بدون گراف".into());
        let new_title_en = new_g
            .map(|g| g.name_en.clone())
            .unwrap_or_else(|| "no graph".into());
        let old_title_fa = old_g
            .map(|g| g.name_fa.clone())
            .unwrap_or_else(|| "بدون گراف".into());
        let old_title_en = old_g
            .map(|g| g.name_en.clone())
            .unwrap_or_else(|| "no graph".into());
        if old_g.map(|g| g.id.clone()) != new_g.map(|g| g.id.clone()) {
            human_fa.push(format!(
                "گراف فعال از «{}» به «{}» عوض شد",
                old_title_fa, new_title_fa
            ));
            human_en.push(format!(
                "Active graph changed from \"{}\" to \"{}\"",
                old_title_en, new_title_en
            ));
        }
        let (on, en) = (
            new_g
                .map(|g| (g.nodes.len(), g.edges.len()))
                .unwrap_or((0, 0)),
            old_g
                .map(|g| (g.nodes.len(), g.edges.len()))
                .unwrap_or((0, 0)),
        );
        if on.0 != en.0 {
            human_fa.push(format!(
                "تعداد گره‌های گراف از {} به {} رسید",
                fa_number(en.0),
                fa_number(on.0)
            ));
            human_en.push(format!("Graph nodes changed from {} to {}", en.0, on.0));
        }
        if on.1 != en.1 {
            human_fa.push(format!(
                "تعداد اتصال‌های گراف از {} به {} رسید",
                fa_number(en.1),
                fa_number(on.1)
            ));
            human_en.push(format!("Graph edges changed from {} to {}", en.1, on.1));
        }
        if old.graph.layout_rtl != new.graph.layout_rtl {
            human_fa.push(if new.graph.layout_rtl {
                "چیدمان گراف راست‌به‌چپ شد".into()
            } else {
                "چیدمان گراف چپ‌به‌راست شد".into()
            });
            human_en.push(if new.graph.layout_rtl {
                "Graph layout switched to right-to-left".into()
            } else {
                "Graph layout switched to left-to-right".into()
            });
        }
        if let (Some(ng), Some(og)) = (new_g, old_g) {
            if ng.nodes != og.nodes
                || ng.edges != og.edges
                || ng.variables != og.variables
                || ng.timers != og.timers
            {
                changed_fields.push(FieldChange {
                    target_id: ng.id.clone(),
                    target_name: ng.name_en.clone(),
                    field: "graph".into(),
                    old: json_val(&Some(og.nodes.len())),
                    new: json_val(&Some(ng.nodes.len())),
                    label_fa: "گره‌های گراف".into(),
                    label_en: "Graph nodes".into(),
                });
            }
        }
    }

    if old.plugins != new.plugins {
        let old_records: BTreeMap<&str, &ir::plugin::PluginRecord> = old
            .plugins
            .installed
            .iter()
            .map(|p| (p.manifest.id.as_str(), p))
            .collect();
        let new_records: BTreeMap<&str, &ir::plugin::PluginRecord> = new
            .plugins
            .installed
            .iter()
            .map(|p| (p.manifest.id.as_str(), p))
            .collect();
        let mut installed: Vec<&ir::plugin::PluginRecord> = Vec::new();
        let mut removed: Vec<&ir::plugin::PluginRecord> = Vec::new();
        let mut changed: Vec<&ir::plugin::PluginRecord> = Vec::new();
        for (id, rec) in &new_records {
            match old_records.get(id) {
                None => installed.push(rec),
                Some(prev) if prev != rec => changed.push(rec),
                _ => {}
            }
        }
        for (id, rec) in &old_records {
            if !new_records.contains_key(id) {
                removed.push(rec);
            }
        }
        if !installed.is_empty() {
            human_fa.push(format!(
                "{} افزونه نصب می‌شه: {}",
                fa_number(installed.len()),
                installed
                    .iter()
                    .map(|p| p.manifest.name_fa.clone())
                    .collect::<Vec<_>>()
                    .join("، ")
            ));
            human_en.push(format!(
                "{} plugin(s) installed: {}",
                installed.len(),
                installed
                    .iter()
                    .map(|p| p.manifest.name_en.clone())
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        if !removed.is_empty() {
            human_fa.push(format!(
                "{} افزونه حذف می‌شه: {}",
                fa_number(removed.len()),
                removed
                    .iter()
                    .map(|p| p.manifest.name_fa.clone())
                    .collect::<Vec<_>>()
                    .join("، ")
            ));
            human_en.push(format!(
                "{} plugin(s) removed: {}",
                removed.len(),
                removed
                    .iter()
                    .map(|p| p.manifest.name_en.clone())
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        if !changed.is_empty() {
            let revoked = changed.iter().filter(|p| !p.enabled).count();
            human_fa.push(if revoked == changed.len() {
                format!(
                    "اجازهٔ {} افزونه لغو و غیرفعال می‌شه: {}",
                    fa_number(revoked),
                    changed
                        .iter()
                        .map(|p| p.manifest.name_fa.clone())
                        .collect::<Vec<_>>()
                        .join("، ")
                )
            } else {
                format!(
                    "{} افزونه به‌روز یا تنظیم می‌شه: {}",
                    fa_number(changed.len()),
                    changed
                        .iter()
                        .map(|p| p.manifest.name_fa.clone())
                        .collect::<Vec<_>>()
                        .join("، ")
                )
            });
            human_en.push(if revoked == changed.len() {
                format!(
                    "Permissions revoked and {} plugin(s) disabled: {}",
                    revoked,
                    changed
                        .iter()
                        .map(|p| p.manifest.name_en.clone())
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            } else {
                format!(
                    "{} plugin(s) updated or reconfigured: {}",
                    changed.len(),
                    changed
                        .iter()
                        .map(|p| p.manifest.name_en.clone())
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            });
            for rec in changed {
                changed_fields.push(FieldChange {
                    target_id: rec.manifest.id.clone(),
                    target_name: rec.manifest.name_en.clone(),
                    field: "plugin".into(),
                    old: json_val(&old_records.get(rec.manifest.id.as_str()).map(|p| p.enabled)),
                    new: json_val(&Some(rec.enabled)),
                    label_fa: "وضعیت افزونه".into(),
                    label_en: "Plugin state".into(),
                });
            }
        }
    }

    for (id, new_node) in &new_nodes {
        let Some(old_node) = old_nodes.get(id) else {
            continue;
        };
        if old_node.name != new_node.name {
            changed_fields.push(FieldChange {
                target_id: new_node.id.clone(),
                target_name: new_node.name.clone(),
                field: "name".into(),
                old: json_val(&old_node.name),
                new: json_val(&new_node.name),
                label_fa: "نام".into(),
                label_en: "Name".into(),
            });
            human_fa.push(format!(
                "اسم «{}» به «{}» عوض می‌شه",
                old_node.name, new_node.name
            ));
            human_en.push(format!(
                "\"{}\" is renamed to \"{}\"",
                old_node.name, new_node.name
            ));
        }
        if old_node.transform.position != new_node.transform.position {
            push_field(
                &mut changed_fields,
                &mut human_fa,
                &mut human_en,
                new_node,
                "position",
                json_val(&old_node.transform.position),
                json_val(&new_node.transform.position),
            );
        }
        if old_node.transform.rotation_euler_deg != new_node.transform.rotation_euler_deg {
            push_field(
                &mut changed_fields,
                &mut human_fa,
                &mut human_en,
                new_node,
                "rotation",
                json_val(&old_node.transform.rotation_euler_deg),
                json_val(&new_node.transform.rotation_euler_deg),
            );
        }
        if old_node.transform.scale != new_node.transform.scale {
            push_field(
                &mut changed_fields,
                &mut human_fa,
                &mut human_en,
                new_node,
                "scale",
                json_val(&old_node.transform.scale),
                json_val(&new_node.transform.scale),
            );
        }
        if old_node.visible != new_node.visible {
            push_field(
                &mut changed_fields,
                &mut human_fa,
                &mut human_en,
                new_node,
                "visible",
                json_val(&old_node.visible),
                json_val(&new_node.visible),
            );
        }
        if old_node.locked != new_node.locked {
            push_field(
                &mut changed_fields,
                &mut human_fa,
                &mut human_en,
                new_node,
                "locked",
                json_val(&old_node.locked),
                json_val(&new_node.locked),
            );
        }
        if old_node.parent_id != new_node.parent_id {
            push_field(
                &mut changed_fields,
                &mut human_fa,
                &mut human_en,
                new_node,
                "parentId",
                json_val(&old_node.parent_id),
                json_val(&new_node.parent_id),
            );
        }
        if old_node.tags != new_node.tags {
            push_field(
                &mut changed_fields,
                &mut human_fa,
                &mut human_en,
                new_node,
                "tags",
                json_val(&old_node.tags),
                json_val(&new_node.tags),
            );
        }
        if old_node.kind != new_node.kind {
            changed_fields.push(FieldChange {
                target_id: new_node.id.clone(),
                target_name: new_node.name.clone(),
                field: "kind".into(),
                old: json_val(&old_node.kind),
                new: json_val(&new_node.kind),
                label_fa: "نوع".into(),
                label_en: "Kind".into(),
            });
        }
        // Components compared by type in sorted order so order changes on
        // same-type components are still reported.
        let old_components = components_by_type(old_node);
        let new_components = components_by_type(new_node);
        let mut types: BTreeSet<&str> = BTreeSet::new();
        types.extend(old_components.keys().copied());
        types.extend(new_components.keys().copied());
        for comp_type in types {
            let old_value = old_components.get(comp_type).copied();
            let new_value = new_components.get(comp_type).copied();
            if comp_type == "prefabInstance" && old_value != new_value {
                let parts = |c: Option<&Component>| -> (String, BTreeMap<(String, String), Value>) {
                    let mut map = BTreeMap::new();
                    let mut prefab_id = String::new();
                    if let Some(Component::PrefabInstance {
                        prefab_id: pid,
                        overrides,
                    }) = c
                    {
                        prefab_id = pid.clone();
                        for o in overrides {
                            map.insert((o.node_id.clone(), o.field.clone()), o.value.clone());
                        }
                    }
                    (prefab_id, map)
                };
                let (old_pid, old_ovs) = parts(old_value);
                let (new_pid, new_ovs) = parts(new_value);
                if old_pid == new_pid {
                    let mut keys: BTreeSet<(String, String)> = BTreeSet::new();
                    keys.extend(old_ovs.keys().cloned());
                    keys.extend(new_ovs.keys().cloned());
                    for (prefab_node, field) in keys {
                        let old_v = old_ovs
                            .get(&(prefab_node.clone(), field.clone()))
                            .cloned()
                            .unwrap_or(Value::Null);
                        let new_v = new_ovs
                            .get(&(prefab_node.clone(), field.clone()))
                            .cloned()
                            .unwrap_or(Value::Null);
                        if old_v != new_v {
                            changed_fields.push(FieldChange {
                                target_id: new_node.id.clone(),
                                target_name: new_node.name.clone(),
                                field: format!("prefabOverride:{prefab_node}:{field}"),
                                old: old_v,
                                new: new_v.clone(),
                                label_fa: "بازنویسی پیش‌ساز".into(),
                                label_en: "Prefab override".into(),
                            });
                            if new_v.is_null() {
                                human_fa.push(format!(
                                    "بازنویسی «{}» روی نمونهٔ «{}» برمی‌گرده به پیش‌ساز",
                                    field, new_node.name
                                ));
                                human_en.push(format!(
                                    "Override \"{}\" on instance \"{}\" resets to the prefab",
                                    field, new_node.name
                                ));
                            } else {
                                human_fa.push(format!(
                                    "بازنویسی «{}» روی نمونهٔ «{}» عوض می‌شه",
                                    field, new_node.name
                                ));
                                human_en.push(format!(
                                    "Prefab override \"{}\" on instance \"{}\" changes",
                                    field, new_node.name
                                ));
                            }
                        }
                    }
                    continue;
                }
            }
            if old_value != new_value {
                let label_fa = component_label_fa(comp_type);
                let label_en = component_label_en(comp_type);
                changed_fields.push(FieldChange {
                    target_id: new_node.id.clone(),
                    target_name: new_node.name.clone(),
                    field: format!("component:{comp_type}"),
                    old: old_value.map(json_val).unwrap_or(Value::Null),
                    new: new_value.map(json_val).unwrap_or(Value::Null),
                    label_fa: label_fa.to_string(),
                    label_en: label_en.to_string(),
                });
                human_fa.push(format!("«{}» روی «{}» عوض می‌شه", label_fa, new_node.name));
                human_en.push(format!("{} on \"{}\" changes", label_en, new_node.name));
            }
        }
        // Preservation of lock: validation handles references; fields above
        // cover every visible node difference.
    }

    // Environment changes per scene.
    let old_scenes = scene_map(old);
    let new_scenes = scene_map(new);
    for (scene_id, old_scene) in &old_scenes {
        if let Some(new_scene) = new_scenes.get(scene_id) {
            if old_scene.environment != new_scene.environment {
                changed_fields.push(FieldChange {
                    target_id: new_scene.id.clone(),
                    target_name: new_scene.name_en.clone(),
                    field: "environment".into(),
                    old: json_val(&old_scene.environment),
                    new: json_val(&new_scene.environment),
                    label_fa: "محیط صحنه".into(),
                    label_en: "Scene environment".into(),
                });
                human_fa.push("محیط صحنه عوض می‌شه".into());
                human_en.push("Scene environment changes".into());
            }
            if old_scene.name_fa != new_scene.name_fa || old_scene.name_en != new_scene.name_en {
                changed_fields.push(FieldChange {
                    target_id: new_scene.id.clone(),
                    target_name: new_scene.name_en.clone(),
                    field: "sceneName".into(),
                    old: json_val(&(&old_scene.name_fa, &old_scene.name_en)),
                    new: json_val(&(&new_scene.name_fa, &new_scene.name_en)),
                    label_fa: "اسم صحنه".into(),
                    label_en: "Scene name".into(),
                });
            }
            if old_scene.terrain != new_scene.terrain {
                changed_fields.push(FieldChange {
                    target_id: new_scene.id.clone(),
                    target_name: new_scene.name_en.clone(),
                    field: "terrain".into(),
                    old: terrain_summary(&old_scene.terrain),
                    new: terrain_summary(&new_scene.terrain),
                    label_fa: "زمین".into(),
                    label_en: "Terrain".into(),
                });
                let humans_before = human_en.len();
                match (&old_scene.terrain, &new_scene.terrain) {
                    (None, Some(t)) => {
                        human_fa.push(format!("زمین با رزولوشن {} اضافه می‌شه", t.resolution));
                        human_en.push(format!("Terrain added at resolution {}", t.resolution));
                    }
                    (Some(_), None) => {
                        human_fa.push("زمین صحنه حذف می‌شه".into());
                        human_en.push("Scene terrain is removed".into());
                    }
                    (Some(a), Some(b)) => {
                        if a.heightmap.hash != b.heightmap.hash {
                            human_fa.push("ارتفاع‌های زمین تغییر می‌کنه".into());
                            human_en.push("Terrain heights change".into());
                        }
                        if a.splat.hash != b.splat.hash || a.layers != b.layers {
                            human_fa.push("رنگ و لایه‌های زمین تغییر می‌کنن".into());
                            human_en.push("Terrain paint and layers change".into());
                        }
                        if a.holes.hash != b.holes.hash {
                            human_fa.push("سوراخ‌های زمین تغییر می‌کنن".into());
                            human_en.push("Terrain holes change".into());
                        }
                        if a.resolution != b.resolution {
                            human_fa.push(format!(
                                "رزولوشن زمین از {} به {} تغییر می‌کنه",
                                a.resolution, b.resolution
                            ));
                            human_en.push(format!(
                                "Terrain resolution changes from {} to {}",
                                a.resolution, b.resolution
                            ));
                        }
                        if a.scatter != b.scatter {
                            human_fa.push("پراکندگی گیاه و سنگ زمین تغییر می‌کنه".into());
                            human_en.push("Terrain scatter settings change".into());
                        }
                    }
                    _ => {}
                }
                if human_en.len() == humans_before {
                    human_fa.push("تنظیمات زمین تغییر می‌کنه".into());
                    human_en.push("Terrain settings change".into());
                }
            }
        }
    }

    // Material library definitions (stage 12): linked instances update live.
    let old_mats: BTreeMap<&str, &MaterialDef> =
        old.materials.iter().map(|m| (m.id.as_str(), m)).collect();
    let new_mats: BTreeMap<&str, &MaterialDef> =
        new.materials.iter().map(|m| (m.id.as_str(), m)).collect();
    let linked_count = |project: &Project, mat_id: &str| -> usize {
        project
            .scenes
            .iter()
            .flat_map(|s| s.nodes.iter())
            .filter(|n| {
                n.components.iter().any(|c| {
                    matches!(c, Component::MaterialExt { material_id: Some(id), .. } if id == mat_id)
                })
            })
            .count()
    };
    for (id, def) in &new_mats {
        if !old_mats.contains_key(id) {
            changed_fields.push(FieldChange {
                target_id: def.id.clone(),
                target_name: def.name_en.clone(),
                field: "material".into(),
                old: Value::Null,
                new: json_val(*def),
                label_fa: "متریال".into(),
                label_en: "Material".into(),
            });
            human_fa.push(format!("متریال کتابخانه «{}» ساخته می‌شه", def.name_fa));
            human_en.push(format!("Library material \"{}\" is created", def.name_en));
        } else if let Some(old_m) = old_mats.get(id) {
            if old_m != def {
                let n = linked_count(new, id);
                changed_fields.push(FieldChange {
                    target_id: def.id.clone(),
                    target_name: def.name_en.clone(),
                    field: "material".into(),
                    old: json_val(*old_m),
                    new: json_val(*def),
                    label_fa: "متریال".into(),
                    label_en: "Material".into(),
                });
                human_fa.push(format!(
                    "متریال «{}» عوض می‌شه و {} جسم وابسته به‌روز می‌شن (بازنویسی‌ها می‌مونن)",
                    def.name_fa, n
                ));
                human_en.push(format!(
                    "Material \"{}\" changes and updates {} linked entity/entities (overrides kept)",
                    def.name_en, n
                ));
            }
        }
    }
    for (id, def) in &old_mats {
        if !new_mats.contains_key(id) {
            changed_fields.push(FieldChange {
                target_id: def.id.clone(),
                target_name: def.name_en.clone(),
                field: "material".into(),
                old: json_val(*def),
                new: Value::Null,
                label_fa: "متریال".into(),
                label_en: "Material".into(),
            });
            human_fa.push(format!("متریال کتابخانه «{}» حذف می‌شه", def.name_fa));
            human_en.push(format!("Library material \"{}\" is deleted", def.name_en));
        }
    }

    // Prefab definitions (stage 11): instances update unless overridden.
    let old_prefabs: BTreeMap<&str, &PrefabDef> =
        old.prefabs.iter().map(|p| (p.id.as_str(), p)).collect();
    let new_prefabs: BTreeMap<&str, &PrefabDef> =
        new.prefabs.iter().map(|p| (p.id.as_str(), p)).collect();
    let count_instances = |project: &Project, prefab_id: &str| -> usize {
        project
            .scenes
            .iter()
            .flat_map(|s| s.nodes.iter())
            .filter(|n| {
                n.components.iter().any(|c| {
                    matches!(c, Component::PrefabInstance { prefab_id: pid, .. } if pid == prefab_id)
                })
            })
            .count()
    };
    for (id, prefab) in &new_prefabs {
        if !old_prefabs.contains_key(id) {
            changed_fields.push(FieldChange {
                target_id: prefab.id.clone(),
                target_name: prefab.name_en.clone(),
                field: "prefab".into(),
                old: Value::Null,
                new: json_val(*prefab),
                label_fa: "پیش‌ساز".into(),
                label_en: "Prefab".into(),
            });
            human_fa.push(format!("پیش‌ساز «{}» ساخته می‌شه", prefab.name_fa));
            human_en.push(format!("Prefab \"{}\" is created", prefab.name_en));
        } else if let Some(old_p) = old_prefabs.get(id) {
            if old_p != prefab {
                let n = count_instances(new, id);
                changed_fields.push(FieldChange {
                    target_id: prefab.id.clone(),
                    target_name: prefab.name_en.clone(),
                    field: "prefab".into(),
                    old: json_val(*old_p),
                    new: json_val(*prefab),
                    label_fa: "پیش‌ساز".into(),
                    label_en: "Prefab".into(),
                });
                human_fa.push(format!(
                    "پیش‌ساز «{}» عوض می‌شه و {} نمونه‌اش به‌روز می‌شن (بازنویسی‌ها می‌مونن)",
                    prefab.name_fa, n
                ));
                human_en.push(format!(
                    "Prefab \"{}\" changes and updates {} instance(s) (overrides kept)",
                    prefab.name_en, n
                ));
            }
        }
    }
    for (id, prefab) in &old_prefabs {
        if !new_prefabs.contains_key(id) {
            changed_fields.push(FieldChange {
                target_id: prefab.id.clone(),
                target_name: prefab.name_en.clone(),
                field: "prefab".into(),
                old: json_val(*prefab),
                new: Value::Null,
                label_fa: "پیش‌ساز".into(),
                label_en: "Prefab".into(),
            });
            human_fa.push(format!("پیش‌ساز «{}» حذف می‌شه", prefab.name_fa));
            human_en.push(format!("Prefab \"{}\" is deleted", prefab.name_en));
        }
    }

    // Behaviors.
    let old_beh: BTreeMap<&str, &BehaviorDef> =
        old.behaviors.iter().map(|b| (b.id.as_str(), b)).collect();
    let new_beh: BTreeMap<&str, &BehaviorDef> =
        new.behaviors.iter().map(|b| (b.id.as_str(), b)).collect();
    let mut added_behaviors = Vec::new();
    let mut removed_behaviors = Vec::new();
    for (id, b) in &new_beh {
        if !old_beh.contains_key(id) {
            added_behaviors.push(b.card_kind.clone());
        }
    }
    for (id, b) in &old_beh {
        if !new_beh.contains_key(id) {
            removed_behaviors.push(b.card_kind.clone());
        }
    }
    for (id, old_b) in &old_beh {
        if let Some(new_b) = new_beh.get(id) {
            if old_b != new_b {
                let is_cards = !new_b.cards.is_empty() || !old_b.cards.is_empty();
                changed_fields.push(FieldChange {
                    target_id: new_b.target_node_id.clone(),
                    target_name: if is_cards {
                        new_b.sentence_en.clone().if_empty("card stack").to_string()
                    } else {
                        new_b.card_kind.clone()
                    },
                    field: format!("behavior:{id}"),
                    old: json_val(*old_b),
                    new: json_val(*new_b),
                    label_fa: if is_cards {
                        "کارت‌های رفتاری".into()
                    } else {
                        "تنظیمات رفتار".into()
                    },
                    label_en: if is_cards {
                        "Behavior cards".into()
                    } else {
                        "Behavior settings".into()
                    },
                });
                if is_cards {
                    human_fa.push(format!(
                        "پشتهٔ کارت «{}» عوض می‌شه ({} کارت)",
                        new_b.sentence_fa.if_empty(&new_b.id),
                        fa_number(new_b.cards.len())
                    ));
                    human_en.push(format!(
                        "Card stack \"{}\" changes ({} cards)",
                        new_b.sentence_en.if_empty(&new_b.id),
                        new_b.cards.len()
                    ));
                } else {
                    human_fa.push(format!(
                        "رفتار «{}» عوض می‌شه",
                        card_kind_fa(&new_b.card_kind)
                    ));
                    human_en.push(format!("Behavior \"{}\" changes", new_b.card_kind));
                }
            }
        }
    }
    if !added_behaviors.is_empty() {
        let stack_names: Vec<String> = new_beh
            .values()
            .filter(|b| added_behaviors.contains(&b.card_kind) && !b.cards.is_empty())
            .map(|b| b.sentence_en.if_empty(&b.id).to_string())
            .collect();
        human_fa.push(format!(
            "{} رفتار اضافه می‌شه: {}",
            fa_number(added_behaviors.len()),
            added_behaviors
                .iter()
                .map(|c| card_kind_fa(c))
                .collect::<Vec<_>>()
                .join("، ")
        ));
        human_en.push(format!(
            "{} behavior(s) added: {}",
            added_behaviors.len(),
            if stack_names.is_empty() {
                added_behaviors.join(", ")
            } else {
                stack_names.join(", ")
            }
        ));
    }
    if !removed_behaviors.is_empty() {
        human_fa.push(format!(
            "{} رفتار حذف می‌شه: {}",
            fa_number(removed_behaviors.len()),
            removed_behaviors
                .iter()
                .map(|c| card_kind_fa(c))
                .collect::<Vec<_>>()
                .join("، ")
        ));
        human_en.push(format!(
            "{} behavior(s) removed: {}",
            removed_behaviors.len(),
            removed_behaviors.join(", ")
        ));
    }

    // Assets.
    let old_assets: BTreeMap<&str, &AssetRef> =
        old.assets.iter().map(|a| (a.id.as_str(), a)).collect();
    let new_assets: BTreeMap<&str, &AssetRef> =
        new.assets.iter().map(|a| (a.id.as_str(), a)).collect();
    let mut added_assets = Vec::new();
    let mut removed_assets = Vec::new();
    for (id, a) in &new_assets {
        if !old_assets.contains_key(id) {
            added_assets.push(a.original_name.clone().if_empty(&a.id).to_string());
            human_fa.push(format!(
                "دارایی «{}» با مجوز {} اضافه می‌شه",
                a.original_name.clone().if_empty(&a.id),
                a.licence
            ));
            human_en.push(format!(
                "Asset \"{}\" installs with licence {}",
                a.original_name.clone().if_empty(&a.id),
                a.licence
            ));
        }
    }
    for (id, a) in &old_assets {
        if !new_assets.contains_key(id) {
            removed_assets.push(a.original_name.clone().if_empty(&a.id).to_string());
            human_fa.push(format!(
                "دارایی «{}» برداشته می‌شه",
                a.original_name.clone().if_empty(&a.id)
            ));
            human_en.push(format!(
                "Asset \"{}\" is removed",
                a.original_name.clone().if_empty(&a.id)
            ));
        }
    }

    // Settings.
    if old.settings.preset != new.settings.preset {
        changed_fields.push(FieldChange {
            target_id: "settings".into(),
            target_name: "preset".into(),
            field: "preset".into(),
            old: json_val(&old.settings.preset),
            new: json_val(&new.settings.preset),
            label_fa: "کیفیت گرافیک".into(),
            label_en: "Graphics preset".into(),
        });
        human_fa.push(format!(
            "کیفیت گرافیک از {} به {} عوض می‌شه؛ نور، سایه، بافت و فیزیک هم با این حالت هماهنگ می‌شن",
            preset_name_fa(old.settings.preset),
            preset_name_fa(new.settings.preset)
        ));
        human_en.push(format!(
            "Graphics preset changes from {} to {}; lights, shadows, textures and physics follow the preset",
            preset_name_en(old.settings.preset),
            preset_name_en(new.settings.preset)
        ));
    }
    if old.settings.advanced != new.settings.advanced {
        changed_fields.push(FieldChange {
            target_id: "settings".into(),
            target_name: "advanced".into(),
            field: "advanced".into(),
            old: json_val(&old.settings.advanced),
            new: json_val(&new.settings.advanced),
            label_fa: "تنظیمات پیشرفته".into(),
            label_en: "Advanced graphics".into(),
        });
        human_fa.push("تنظیمات پیشرفتهٔ گرافیک عوض می‌شه".into());
        human_en.push("Advanced graphics settings change".into());
    }
    if old.settings.export != new.settings.export {
        changed_fields.push(FieldChange {
            target_id: "settings".into(),
            target_name: "export".into(),
            field: "export".into(),
            old: json_val(&old.settings.export),
            new: json_val(&new.settings.export),
            label_fa: "تنظیمات خروجی".into(),
            label_en: "Export settings".into(),
        });
        human_fa.push("تنظیمات خروجی عوض می‌شه".into());
        human_en.push("Export settings change".into());
    }
    if old.state_ui.variables != new.state_ui.variables {
        changed_fields.push(FieldChange {
            target_id: "state".into(),
            target_name: "variables".into(),
            field: "variables".into(),
            old: json_val(&old.state_ui.variables),
            new: json_val(&new.state_ui.variables),
            label_fa: "متغیرهای بازی".into(),
            label_en: "Game variables".into(),
        });
        human_fa.push(format!(
            "متغیرهای بازی عوض می‌شن ({} متغیر)",
            fa_number(new.state_ui.variables.len())
        ));
        human_en.push(format!(
            "Game variables change ({} variable(s))",
            new.state_ui.variables.len()
        ));
    }
    if old.state_ui.hud != new.state_ui.hud {
        changed_fields.push(FieldChange {
            target_id: "state".into(),
            target_name: "hud".into(),
            field: "hud".into(),
            old: json_val(&old.state_ui.hud),
            new: json_val(&new.state_ui.hud),
            label_fa: "چیدمان HUD".into(),
            label_en: "HUD layout".into(),
        });
        human_fa.push(format!(
            "چیدمان HUD عوض می‌شه ({} ویجت)",
            fa_number(new.state_ui.hud.widgets.len())
        ));
        human_en.push(format!(
            "HUD layout changes ({} widget(s))",
            new.state_ui.hud.widgets.len()
        ));
    }
    if old.state_ui.menus != new.state_ui.menus {
        changed_fields.push(FieldChange {
            target_id: "state".into(),
            target_name: "menus".into(),
            field: "menus".into(),
            old: json_val(&old.state_ui.menus),
            new: json_val(&new.state_ui.menus),
            label_fa: "منوهای بازی".into(),
            label_en: "Game menus".into(),
        });
        human_fa.push(format!(
            "منوهای بازی عوض می‌شن ({} صفحه)",
            fa_number(new.state_ui.menus.screens.len())
        ));
        human_en.push(format!(
            "Game menus change ({} screen(s))",
            new.state_ui.menus.screens.len()
        ));
    }
    if old.state_ui.save != new.state_ui.save {
        changed_fields.push(FieldChange {
            target_id: "state".into(),
            target_name: "save".into(),
            field: "save".into(),
            old: json_val(&old.state_ui.save),
            new: json_val(&new.state_ui.save),
            label_fa: "تنظیمات ذخیره".into(),
            label_en: "Save settings".into(),
        });
        human_fa.push("تنظیمات ذخیره و بارگذاری عوض می‌شه".into());
        human_en.push("Save/load settings change".into());
    }

    if old.ai.enemies != new.ai.enemies {
        changed_fields.push(FieldChange {
            target_id: "ai".into(),
            target_name: "enemies".into(),
            field: "ai.enemies".into(),
            old: json_val(&old.ai.enemies),
            new: json_val(&new.ai.enemies),
            label_fa: "دشمن‌های بازی".into(),
            label_en: "Enemy AI".into(),
        });
        human_fa.push(format!(
            "دشمن‌های بازی عوض می‌شن ({} دشمن)",
            fa_number(new.ai.enemies.len())
        ));
        human_en.push(format!(
            "Enemy AI changes ({} enemies)",
            new.ai.enemies.len()
        ));
    }
    if old.ai.difficulty != new.ai.difficulty {
        changed_fields.push(FieldChange {
            target_id: "ai".into(),
            target_name: "difficulty".into(),
            field: "ai.difficulty".into(),
            old: json_val(&old.ai.difficulty),
            new: json_val(&new.ai.difficulty),
            label_fa: "سختی هوش مصنوعی".into(),
            label_en: "AI difficulty".into(),
        });
        human_fa.push("سختی هوش مصنوعی (زمان واکنش، دقت و آسیب) عوض می‌شه".into());
        human_en.push("AI difficulty (reaction time, accuracy and damage) changes".into());
    }
    if old.ai.nav != new.ai.nav {
        changed_fields.push(FieldChange {
            target_id: "ai".into(),
            target_name: "navmesh".into(),
            field: "ai.nav".into(),
            old: json_val(&old.ai.nav),
            new: json_val(&new.ai.nav),
            label_fa: "نقشهٔ مسیر".into(),
            label_en: "Navigation mesh".into(),
        });
        human_fa.push("نقشهٔ مسیر و ناوبری عوض می‌شه".into());
        human_en.push("Navigation mesh and AI sensing settings change".into());
    }
    if old.combat != new.combat {
        changed_fields.push(FieldChange {
            target_id: "combat".into(),
            target_name: "combat".into(),
            field: "combat".into(),
            old: json_val(&old.combat),
            new: json_val(&new.combat),
            label_fa: "تنظیمات رزم".into(),
            label_en: "Combat settings".into(),
        });
        human_fa.push(format!(
            "تنظیمات رزم عوض می‌شن ({} سلاح، {} برداشتنی، جان {}، زره {})",
            fa_number(new.combat.weapons.len()),
            fa_number(new.combat.pickups.len()),
            fa_number(new.combat.health.max_hp),
            fa_number(new.combat.health.armor)
        ));
        human_en.push(format!(
            "Combat settings change ({} weapon(s), {} pickup(s), health {}, armor {})",
            new.combat.weapons.len(),
            new.combat.pickups.len(),
            new.combat.health.max_hp,
            new.combat.health.armor
        ));
    }
    if old.anim != new.anim {
        changed_fields.push(FieldChange {
            target_id: "anim".into(),
            target_name: "animation".into(),
            field: "anim".into(),
            old: json_val(&old.anim),
            new: json_val(&new.anim),
            label_fa: "انیمیشن".into(),
            label_en: "Animation".into(),
        });
        human_fa.push(format!(
            "تنظیمات انیمیشن عوض می‌شن ({} گراف، {} کلیپ، {} پروفایل ری‌تارگت)",
            fa_number(new.anim.graphs.len()),
            fa_number(new.anim.clips.len()),
            fa_number(new.anim.retarget_profiles.len())
        ));
        human_en.push(format!(
            "Animation settings change ({} graph(s), {} clip(s), {} retarget profile(s))",
            new.anim.graphs.len(),
            new.anim.clips.len(),
            new.anim.retarget_profiles.len()
        ));
    }
    if old.characters != new.characters {
        changed_fields.push(FieldChange {
            target_id: "characters".into(),
            target_name: "characters".into(),
            field: "characters".into(),
            old: json_val(&old.characters),
            new: json_val(&new.characters),
            label_fa: "شخصیت‌ها".into(),
            label_en: "Characters".into(),
        });
        human_fa.push(format!(
            "تنظیمات شخصیت‌ها عوض می‌شن ({} شخصیت، {} پروفایل اسکلت)",
            fa_number(new.characters.characters.len()),
            fa_number(new.characters.rig_profiles.len())
        ));
        human_en.push(format!(
            "Character settings change ({} character(s), {} rig profile(s))",
            new.characters.characters.len(),
            new.characters.rig_profiles.len()
        ));
    }
    if old.fps != new.fps {
        changed_fields.push(FieldChange {
            target_id: "fps".into(),
            target_name: "fps".into(),
            field: "fps".into(),
            old: json_val(&old.fps),
            new: json_val(&new.fps),
            label_fa: "قالب اول‌شخص".into(),
            label_en: "FPS template".into(),
        });
        human_fa.push(format!(
            "تنظیمات اول‌شخص عوض می‌شن (نسخهٔ {}، حالت {}، حساسیت {}، FOV {})",
            fa_number(new.fps.template_version),
            if new.fps.variant.is_empty() {
                "—".to_string()
            } else {
                new.fps.variant.clone()
            },
            fa_number(new.fps.controller.mouse_sensitivity),
            fa_number(new.fps.controller.fov)
        ));
        human_en.push(format!(
            "FPS settings change (version {}, variant {}, sensitivity {}, FOV {})",
            new.fps.template_version,
            if new.fps.variant.is_empty() {
                "—".to_string()
            } else {
                new.fps.variant.clone()
            },
            new.fps.controller.mouse_sensitivity,
            new.fps.controller.fov
        ));
    }
    if old.racing != new.racing {
        changed_fields.push(FieldChange {
            target_id: "racing".into(),
            target_name: "racing".into(),
            field: "racing".into(),
            old: json_val(&old.racing),
            new: json_val(&new.racing),
            label_fa: "قالب مسابقه".into(),
            label_en: "Racing template".into(),
        });
        human_fa.push(format!(
            "تنظیمات مسابقه عوض می‌شن (نسخهٔ {}، پیست seed={}، {} رقیب، حداکثر سرعت {})",
            fa_number(new.racing.template_version),
            fa_number(new.racing.track.seed as u32),
            fa_number(new.racing.ai_racers.len()),
            fa_number(new.racing.vehicle.max_speed)
        ));
        human_en.push(format!(
            "Racing settings change (version {}, track seed {}, {} AI racer(s), max speed {})",
            new.racing.template_version,
            new.racing.track.seed,
            new.racing.ai_racers.len(),
            new.racing.vehicle.max_speed
        ));
    }
    if old.adventure != new.adventure {
        changed_fields.push(FieldChange {
            target_id: "adventure".into(),
            target_name: "adventure".into(),
            field: "adventure".into(),
            old: json_val(&old.adventure),
            new: json_val(&new.adventure),
            label_fa: "ماجراجویی".into(),
            label_en: "Adventure".into(),
        });
        human_fa.push(format!(
            "تنظیمات ماجراجویی عوض می‌شن (نسخهٔ {}، {} گفت‌وگو، {} مأموریت، {} آیتم، {} NPC)",
            fa_number(new.adventure.template_version),
            fa_number(new.adventure.dialogues.len()),
            fa_number(new.adventure.quests.len()),
            fa_number(new.adventure.items.len()),
            fa_number(new.adventure.npcs.len())
        ));
        human_en.push(format!(
            "Adventure settings change (version {}, {} dialogue(s), {} quest(s), {} item(s), {} NPC(s))",
            new.adventure.template_version,
            new.adventure.dialogues.len(),
            new.adventure.quests.len(),
            new.adventure.items.len(),
            new.adventure.npcs.len()
        ));
    }
    if old.platformer != new.platformer {
        changed_fields.push(FieldChange {
            target_id: "platformer".into(),
            target_name: "platformer".into(),
            field: "platformer".into(),
            old: json_val(&old.platformer),
            new: json_val(&new.platformer),
            label_fa: "پلتفرمر".into(),
            label_en: "Platformer".into(),
        });
        human_fa.push(format!(
            "تنظیمات پلتفرمر عوض می‌شن (نسخهٔ {}، {} مرحله، حرکت {}، پرش {} متر)",
            fa_number(new.platformer.template_version),
            fa_number(new.platformer.levels.len() as u32),
            match new.platformer.movement.preset.as_str() {
                "floaty" => "شناور",
                "classic" => "کلاسیک",
                _ => "دقیق",
            },
            fa_number(new.platformer.movement.jump_height)
        ));
        human_en.push(format!(
            "Platformer settings change (version {}, {} level(s), {} feel, jump {} m)",
            new.platformer.template_version,
            new.platformer.levels.len(),
            new.platformer.movement.preset,
            new.platformer.movement.jump_height
        ));
    }
    if old.vfx != new.vfx {
        changed_fields.push(FieldChange {
            target_id: "vfx".into(),
            target_name: "vfx".into(),
            field: "vfx".into(),
            old: json_val(&old.vfx),
            new: json_val(&new.vfx),
            label_fa: "جلوه‌ها".into(),
            label_en: "VFX".into(),
        });
        human_fa.push(format!(
            "تنظیمات VFX عوض می‌شن (نسخهٔ {}، {} امیتر، {} ذره، آب‌وهوا {})",
            fa_number(new.vfx.template_version),
            fa_number(new.vfx.emitters.len() as u32),
            fa_number(new.vfx.emitters.iter().map(|e| e.amount).sum::<u32>()),
            if new.vfx.weather.enabled {
                new.vfx.weather.kind.clone()
            } else {
                "خاموش".to_string()
            }
        ));
        human_en.push(format!(
            "VFX settings change (version {}, {} emitter(s), {} particles, weather {})",
            new.vfx.template_version,
            new.vfx.emitters.len(),
            new.vfx.emitters.iter().map(|e| e.amount).sum::<u32>(),
            if new.vfx.weather.enabled {
                new.vfx.weather.kind.clone()
            } else {
                "off".to_string()
            }
        ));
    }
    if old.audio != new.audio {
        changed_fields.push(FieldChange {
            target_id: "audio".into(),
            target_name: "audio".into(),
            field: "audio".into(),
            old: json_val(&old.audio),
            new: json_val(&new.audio),
            label_fa: "صدا".into(),
            label_en: "Audio".into(),
        });
        human_fa.push(format!(
            "تنظیمات صدا عوض می‌شن (نسخهٔ {}، {} کلیپ، {} امیتر، {} حالت موسیقی، {} گذرگاه)",
            fa_number(new.audio.template_version),
            fa_number(new.audio.clips.len() as u32),
            fa_number(new.audio.emitters.len() as u32),
            fa_number(new.audio.music.states.len() as u32),
            fa_number(new.audio.buses.len() as u32)
        ));
        human_en.push(format!(
            "Audio settings change (version {}, {} clip(s), {} emitter(s), {} music state(s), {} bus(es))",
            new.audio.template_version,
            new.audio.clips.len(),
            new.audio.emitters.len(),
            new.audio.music.states.len(),
            new.audio.buses.len()
        ));
    }
    if old.agent != new.agent {
        let active = new.agent.active();
        let steps = active.map(|p| p.steps.len()).unwrap_or(0);
        let done = active.map(|p| p.done_steps()).unwrap_or(0);
        changed_fields.push(FieldChange {
            target_id: "agent".into(),
            target_name: "agent".into(),
            field: "agent".into(),
            old: json_val(&old.agent),
            new: json_val(&new.agent),
            label_fa: "دستیار".into(),
            label_en: "Assistant".into(),
        });
        human_fa.push(format!(
            "برنامه‌های دستیار عوض می‌شن ({} برنامه، برنامهٔ فعال با {} مرحله، {} انجام‌شده)",
            fa_number(new.agent.plans.len() as u32),
            fa_number(steps as u32),
            fa_number(done as u32)
        ));
        human_en.push(format!(
            "Assistant plans change ({} plan(s), active plan with {} step(s), {} done)",
            new.agent.plans.len(),
            steps,
            done
        ));
    }
    if old.coop != new.coop {
        let slots = new.coop.slots.len();
        let devices: Vec<String> = new
            .coop
            .slots
            .iter()
            .map(|s| format!("{}:{}", s.id, s.input.device))
            .collect();
        changed_fields.push(FieldChange {
            target_id: "coop".into(),
            target_name: "coop".into(),
            field: "coop".into(),
            old: json_val(&old.coop),
            new: json_val(&new.coop),
            label_fa: "دونفره".into(),
            label_en: "Co-op".into(),
        });
        human_fa.push(format!(
            "تنظیمات دونفره عوض می‌شن (نسخهٔ {}، {} جای بازیکن، حالت {}، دوربین {})",
            fa_number(new.coop.template_version),
            fa_number(slots as u32),
            if new.coop.mode.is_empty() {
                "shared"
            } else {
                new.coop.mode.as_str()
            },
            new.coop.camera.mode
        ));
        human_en.push(format!(
            "Co-op settings change (version {}, {} player slot(s), mode {}, camera {})",
            new.coop.template_version,
            slots,
            if new.coop.mode.is_empty() {
                "shared"
            } else {
                new.coop.mode.as_str()
            },
            new.coop.camera.mode
        ));
        let _ = devices;
    }
    if old.cutscene != new.cutscene {
        let shots: usize = new.cutscene.cutscenes.iter().map(|c| c.shots.len()).sum();
        let tracks: usize = new.cutscene.cutscenes.iter().map(|c| c.tracks.len()).sum();
        let keyframes: usize = new
            .cutscene
            .cutscenes
            .iter()
            .flat_map(|c| c.tracks.iter())
            .map(|t| t.keyframes.len())
            .sum();
        changed_fields.push(FieldChange {
            target_id: "cutscene".into(),
            target_name: "cutscene".into(),
            field: "cutscene".into(),
            old: json_val(&old.cutscene),
            new: json_val(&new.cutscene),
            label_fa: "صحنهٔ سینمایی".into(),
            label_en: "Cutscene".into(),
        });
        human_fa.push(format!(
            "تایم‌لاین سینمایی عوض می‌شه (نسخهٔ {}، {} صحنه، {} نما، {} ترک، {} کی‌فریم، زیرنویس {})",
            fa_number(new.cutscene.template_version),
            fa_number(new.cutscene.cutscenes.len() as u32),
            fa_number(shots as u32),
            fa_number(tracks as u32),
            fa_number(keyframes as u32),
            if new.cutscene.accessibility.letterbox {
                "نوار سیاه"
            } else {
                "بدون نوار سیاه"
            }
        ));
        human_en.push(format!(
            "Cutscene timeline change (version {}, {} cutscene(s), {} shot(s), {} track(s), {} keyframe(s), letterbox {})",
            new.cutscene.template_version,
            new.cutscene.cutscenes.len(),
            shots,
            tracks,
            keyframes,
            if new.cutscene.accessibility.letterbox { "on" } else { "off" }
        ));
    }
    if old.name_fa != new.name_fa || old.name_en != new.name_en {
        changed_fields.push(FieldChange {
            target_id: "project".into(),
            target_name: "project".into(),
            field: "projectName".into(),
            old: json_val(&(&old.name_fa, &old.name_en)),
            new: json_val(&(&new.name_fa, &new.name_en)),
            label_fa: "اسم پروژه".into(),
            label_en: "Project name".into(),
        });
        human_fa.push("اسم پروژه عوض می‌شه".into());
        human_en.push("Project name changes".into());
    }
    if old.strings != new.strings {
        changed_fields.push(FieldChange {
            target_id: "project".into(),
            target_name: "strings".into(),
            field: "strings".into(),
            old: json_val(&old.strings),
            new: json_val(&new.strings),
            label_fa: "متن‌های بازی".into(),
            label_en: "Game texts".into(),
        });
        human_fa.push("متن‌های بازی عوض می‌شن".into());
        human_en.push("Game texts change".into());
    }

    let old_budget = budget_counts(old);
    let new_budget = budget_counts(new);
    let budget_delta = BudgetDelta {
        old: old_budget,
        new: new_budget,
        nodes_delta: new_budget.nodes as i64 - old_budget.nodes as i64,
        lights_delta: new_budget.lights as i64 - old_budget.lights as i64,
        triangles_delta: new_budget.triangles as i64 - old_budget.triangles as i64,
        particles_delta: new_budget.particles as i64 - old_budget.particles as i64,
        terrain_triangles_delta: new_budget.terrain_triangles as i64
            - old_budget.terrain_triangles as i64,
    };

    let changed = before_hash != after_hash;
    if human_fa.is_empty() {
        human_fa.push("تغییری در پروژه نیست".into());
        human_en.push("No changes to the project".into());
    }
    let summary_fa = human_fa.join("؛ ");
    let summary_en = human_en.join("; ");

    Diff {
        before_hash,
        after_hash,
        changed,
        added_nodes,
        removed_nodes,
        changed_fields,
        added_behaviors,
        removed_behaviors,
        added_assets,
        removed_assets,
        budget_delta,
        warnings,
        human_fa,
        human_en,
        summary_fa,
        summary_en,
    }
}

fn push_field(
    changed_fields: &mut Vec<FieldChange>,
    human_fa: &mut Vec<String>,
    human_en: &mut Vec<String>,
    node: &Node,
    field: &str,
    old: Value,
    new: Value,
) {
    let (label_fa, label_en) = node_field_label(field);
    changed_fields.push(FieldChange {
        target_id: node.id.clone(),
        target_name: node.name.clone(),
        field: field.to_string(),
        old,
        new,
        label_fa: label_fa.clone(),
        label_en: label_en.clone(),
    });
    human_fa.push(format!("{} «{}» عوض می‌شه", label_fa, node.name));
    human_en.push(format!("{} of \"{}\" changes", label_en, node.name));
}

fn components_by_type(node: &Node) -> BTreeMap<&'static str, &Component> {
    let mut map = BTreeMap::new();
    for c in &node.components {
        map.insert(crate::command::component_type_name(c), c);
    }
    map
}

pub fn card_kind_fa(kind: &str) -> String {
    match kind {
        "player_move" => "حرکت بازیکن".into(),
        "collectible" => "جمع‌کردنی".into(),
        "patrol_enemy" => "دشمن گشتی".into(),
        "moving_platform" => "سکوی متحرک".into(),
        "goal_win" => "برد مرحله".into(),
        "respawn_fall" => "شروع دوباره بعد از افتادن".into(),
        "checkpoint" => "چک‌پوینت".into(),
        "card_stack" => "پشتهٔ کارت رفتاری".into(),
        other => other.to_string(),
    }
}

trait IfEmpty {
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
