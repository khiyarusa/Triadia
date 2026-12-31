use crate::types::{Project, Scene};
use serde_json::{Map, Number, Value};

/// Fixed float precision used everywhere in canonical IR (6 decimal places).
pub const FLOAT_PRECISION: f64 = 1_000_000.0;

/// Sort collection order that has no semantic meaning, so shuffling input
/// insertion order produces the same canonical bytes.
pub fn canonicalize_project(project: &Project) -> Project {
    let mut out = project.clone();
    out.scenes.sort_by(|a, b| a.id.cmp(&b.id));
    for scene in &mut out.scenes {
        scene.nodes.sort_by(|a, b| a.id.cmp(&b.id));
        scene.root_node_ids.sort();
        scene.root_node_ids.dedup();
        scene.spawn_points.sort_by(|a, b| a.id.cmp(&b.id));
        for node in &mut scene.nodes {
            node.tags.sort();
            node.tags.dedup();
        }
    }
    out.assets.sort_by(|a, b| a.id.cmp(&b.id));
    out.behaviors.sort_by(|a, b| a.id.cmp(&b.id));
    out.prefabs.sort_by(|a, b| a.id.cmp(&b.id));
    out.meta.licence_summary.sort();
    out.meta.licence_summary.dedup();
    out.ai.enemies.sort_by(|a, b| a.id.cmp(&b.id));
    out.anim.clips.sort_by(|a, b| a.id.cmp(&b.id));
    out.anim.retarget_profiles.sort_by(|a, b| a.id.cmp(&b.id));
    out.anim.graphs.sort_by(|a, b| a.id.cmp(&b.id));
    out.characters.characters.sort_by(|a, b| a.id.cmp(&b.id));
    out.characters.rig_profiles.sort_by(|a, b| a.id.cmp(&b.id));
    out.fps.tutorial_cards.sort_by(|a, b| a.id.cmp(&b.id));
    out.racing.ai_racers.sort_by(|a, b| a.id.cmp(&b.id));
    out.adventure.dialogues.sort_by(|a, b| a.id.cmp(&b.id));
    out.adventure.quests.sort_by(|a, b| a.id.cmp(&b.id));
    out.adventure.items.sort_by(|a, b| a.id.cmp(&b.id));
    out.adventure.npcs.sort_by(|a, b| a.id.cmp(&b.id));
    out.adventure.cutscene_hooks.sort_by(|a, b| a.id.cmp(&b.id));
    out.platformer.levels.sort_by(|a, b| a.id.cmp(&b.id));
    out.vfx.emitters.sort_by(|a, b| a.id.cmp(&b.id));
    out.vfx.trails.sort_by(|a, b| a.id.cmp(&b.id));
    out.vfx.decals.sort_by(|a, b| a.id.cmp(&b.id));
    out.audio.clips.sort_by(|a, b| a.id.cmp(&b.id));
    out.audio.emitters.sort_by(|a, b| a.id.cmp(&b.id));
    out.audio.music.states.sort_by(|a, b| a.id.cmp(&b.id));
    out.audio.reverb_zones.sort_by(|a, b| a.id.cmp(&b.id));
    out.audio
        .footsteps
        .sort_by(|a, b| a.surface.cmp(&b.surface));
    out.audio.hooks.sort_by(|a, b| a.hook.cmp(&b.hook));
    out.coop.slots.sort_by(|a, b| a.id.cmp(&b.id));
    out.agent.plans.sort_by(|a, b| a.id.cmp(&b.id));
    out.agent.vision_runs.sort_by(|a, b| a.id.cmp(&b.id));
    out.cutscene.cutscenes.sort_by(|a, b| a.id.cmp(&b.id));
    out.procedural.batches.sort_by(|a, b| a.id.cmp(&b.id));
    for b in &mut out.procedural.batches {
        b.instance_groups.sort_by(|a, b| a.id.cmp(&b.id));
    }
    for c in &mut out.cutscene.cutscenes {
        c.shots.sort_by(|a, b| a.id.cmp(&b.id));
        c.tracks.sort_by(|a, b| a.id.cmp(&b.id));
        for t in &mut c.tracks {
            t.keyframes.sort_by(|a, b| a.id.cmp(&b.id));
        }
        c.triggers.sort_by(|a, b| a.id.cmp(&b.id));
    }
    for lv in &mut out.platformer.levels {
        lv.gaps.sort_by(|a, b| a.id.cmp(&b.id));
        lv.platforms.sort_by(|a, b| a.id.cmp(&b.id));
        lv.hazards.sort_by(|a, b| a.id.cmp(&b.id));
        lv.collectibles.sort_by(|a, b| a.id.cmp(&b.id));
        lv.checkpoint_node_ids.sort();
    }
    out
}

pub fn canonicalize_value(value: Value) -> Result<Value, String> {
    // serde_json's Map is already key-sorted (BTreeMap) by default, so avoid
    // rebuilding it through a second BTreeMap; only recurse and normalise
    // numbers. Arrays keep order; object keys stay canonical/sorted.
    match value {
        Value::Object(map) => {
            let mut out = Map::with_capacity(map.len());
            for (k, v) in map {
                out.insert(k, canonicalize_value(v)?);
            }
            Ok(Value::Object(out))
        }
        Value::Array(items) => {
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                out.push(canonicalize_value(item)?);
            }
            Ok(Value::Array(out))
        }
        Value::Number(num) => {
            if let Some(i) = num.as_i64() {
                return Ok(Value::Number(Number::from(i)));
            }
            if let Some(u) = num.as_u64() {
                return Ok(Value::Number(Number::from(u)));
            }
            let f = num.as_f64().unwrap_or(f64::NAN);
            if !f.is_finite() {
                return Err("non-finite number in canonical IR".into());
            }
            let rounded = (f * FLOAT_PRECISION).round() / FLOAT_PRECISION;
            let normalized = if rounded == 0.0 { 0.0 } else { rounded };
            Number::from_f64(normalized)
                .map(Value::Number)
                .ok_or_else(|| "number cannot be represented".to_string())
        }
        other => Ok(other),
    }
}

pub fn canonical_json(project: &Project) -> Result<String, String> {
    let canon = canonicalize_project(project);
    let value = serde_json::to_value(&canon).map_err(|e| e.to_string())?;
    let value = canonicalize_value(value)?;
    serde_json::to_string(&value).map_err(|e| e.to_string())
}

pub fn canonical_json_value(value: &Value) -> Result<String, String> {
    let canon = canonicalize_value(value.clone())?;
    serde_json::to_string(&canon).map_err(|e| e.to_string())
}

pub fn content_hash(project: &Project) -> Result<String, String> {
    let json = canonical_json(project)?;
    Ok(crate::hash_bytes(json.as_bytes()))
}

pub fn canonical_scene_json(scene: &Scene) -> Result<String, String> {
    let value = serde_json::to_value(scene).map_err(|e| e.to_string())?;
    let canon = canonicalize_value(value)?;
    serde_json::to_string(&canon).map_err(|e| e.to_string())
}

pub fn scene_hash(scene: &Scene) -> Result<String, String> {
    let json = canonical_scene_json(scene)?;
    Ok(crate::hash_bytes(json.as_bytes()))
}
