use crate::error::AssetError;
use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AssetWarning {
    pub code: String,
    pub message_fa: String,
    pub message_en: String,
}

impl AssetWarning {
    pub fn new(code: &str, fa: impl Into<String>, en: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message_fa: fa.into(),
            message_en: en.into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AnimationInfo {
    pub name: String,
    pub duration_secs: f64,
    pub channels: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MaterialInfo {
    pub name: String,
    pub base_color: [f64; 4],
    pub metallic: f64,
    pub roughness: f64,
    pub emissive: [f64; 3],
    pub alpha_mode: String,
    pub texture_indices: Vec<usize>,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct GltfInspection {
    pub format: String,
    pub version: String,
    pub generator: String,
    pub node_count: u32,
    pub mesh_count: u32,
    pub primitive_count: u32,
    pub vertices: u64,
    pub triangles: u64,
    pub morph_targets: u32,
    pub materials: Vec<MaterialInfo>,
    pub texture_count: u32,
    pub image_count: u32,
    pub skin_count: u32,
    pub bones: u32,
    pub animations: Vec<AnimationInfo>,
    pub bounds_min: Option<[f64; 3]>,
    pub bounds_max: Option<[f64; 3]>,
    pub dimensions: [f64; 3],
    pub unit_guess: String,
    pub warnings: Vec<AssetWarning>,
    #[serde(default = "default_true")]
    pub weights_normalized: bool,
    #[serde(default)]
    pub weighted_vertices: u64,
}

impl GltfInspection {
    pub fn has_rig(&self) -> bool {
        self.bones > 0
    }
    pub fn has_animation(&self) -> bool {
        !self.animations.is_empty()
    }
}

fn err(code: &str, fa: &str, en: &str) -> AssetError {
    AssetError::new(
        code,
        fa,
        en,
        "یه فایل glTF/GLB سالم و نسخهٔ ۲ وارد کن؛ فایل‌های خارجی رو اول داخل GLB جمع کن.",
        "Import a valid glTF 2.0/GLB file; pack external buffers/textures into the GLB first.",
    )
}

fn decode_data_uri(uri: &str) -> Option<Vec<u8>> {
    let (_, b64) = uri.split_once(";base64,")?;
    base64::engine::general_purpose::STANDARD
        .decode(b64.trim())
        .ok()
}

fn json_u64(value: Option<&Value>) -> Option<u64> {
    value.and_then(|v| v.as_u64())
}

fn parse_glb(bytes: &[u8]) -> Result<(Value, Option<Vec<u8>>), AssetError> {
    if bytes.len() < 20 {
        return Err(err(
            "GLB_TRUNCATED",
            "فایل GLB کوتاه‌تر از حد لازمه و خرابه.",
            "The GLB file is truncated and cannot be read.",
        ));
    }
    if &bytes[0..4] != b"glTF" {
        return Err(err(
            "GLB_BAD_MAGIC",
            "هدر فایل GLB درست نیست.",
            "The GLB header magic is invalid.",
        ));
    }
    let version = u32::from_le_bytes(bytes[4..8].try_into().unwrap());
    if version != 2 {
        return Err(err(
            "GLB_VERSION_UNSUPPORTED",
            "فقط glTF نسخهٔ ۲ پشتیبانی می‌شه.",
            "Only glTF version 2 is supported.",
        ));
    }
    let total = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
    if total > bytes.len() {
        return Err(err(
            "GLB_LENGTH_MISMATCH",
            "طول اعلام‌شدهٔ فایل GLB با حجم واقعی نمی‌خونه.",
            "The declared GLB length does not match the file size.",
        ));
    }
    let mut offset = 12usize;
    let mut json_bytes: Option<&[u8]> = None;
    let mut bin: Option<Vec<u8>> = None;
    while offset + 8 <= total {
        let chunk_len = u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap()) as usize;
        let chunk_type = u32::from_le_bytes(bytes[offset + 4..offset + 8].try_into().unwrap());
        offset += 8;
        if offset + chunk_len > total {
            return Err(err(
                "GLB_CHUNK_TRUNCATED",
                "یکی از بخش‌های فایل GLB ناقصه.",
                "A GLB chunk extends past the end of the file.",
            ));
        }
        let chunk = &bytes[offset..offset + chunk_len];
        if json_bytes.is_none() && chunk_type == 0x4E4F534A {
            json_bytes = Some(chunk);
        } else if bin.is_none() && chunk_type == 0x004E4942 {
            bin = Some(chunk.to_vec());
        }
        offset += chunk_len;
    }
    let raw_json = json_bytes.ok_or_else(|| {
        err(
            "GLB_NO_JSON",
            "بخش JSON توی فایل GLB پیدا نشد.",
            "The GLB file has no JSON chunk.",
        )
    })?;
    let trimmed = raw_json
        .iter()
        .copied()
        .skip_while(|b| *b == b' ' || *b == 0 || *b == b'\n' || *b == b'\r')
        .collect::<Vec<u8>>();
    let value: Value = serde_json::from_slice(&trimmed).map_err(|_| {
        err(
            "GLB_BAD_JSON",
            "بخش JSON فایل GLB قابل خوندن نیست.",
            "The GLB JSON chunk could not be parsed.",
        )
    })?;
    Ok((value, bin))
}

fn accessor_info(json: &Value, index: usize) -> Option<&Value> {
    json.get("accessors")?.as_array()?.get(index)
}

fn accessor_count(json: &Value, index: usize) -> Option<u64> {
    json_u64(accessor_info(json, index)?.get("count"))
}

fn component_size(component_type: u64) -> usize {
    match component_type {
        5120 | 5121 => 1,
        5122 | 5123 => 2,
        5125 | 5126 => 4,
        _ => 0,
    }
}

fn type_components(ty: &str) -> usize {
    match ty {
        "SCALAR" => 1,
        "VEC2" => 2,
        "VEC3" => 3,
        "VEC4" | "MAT2" => 4,
        "MAT3" => 9,
        "MAT4" => 16,
        _ => 0,
    }
}

fn buffer_bytes(
    json: &Value,
    embedded_bin: &Option<Vec<u8>>,
    buffer_index: usize,
) -> Option<Vec<u8>> {
    let buffer = json.get("buffers")?.as_array()?.get(buffer_index)?;
    let uri = buffer.get("uri").and_then(|v| v.as_str());
    match uri {
        Some(u) if u.starts_with("data:") => decode_data_uri(u),
        None if buffer_index == 0 => embedded_bin.clone(),
        None => embedded_bin.clone(),
        Some(_) => None,
    }
}

fn read_accessor_values(
    json: &Value,
    embedded_bin: &Option<Vec<u8>>,
    index: usize,
) -> Option<(Vec<f64>, &'static str)> {
    let acc = accessor_info(json, index)?;
    let view_index = acc.get("bufferView")?.as_u64()? as usize;
    let view = json.get("bufferViews")?.as_array()?.get(view_index)?;
    let buffer_index = view.get("buffer")?.as_u64()? as usize;
    let buf = buffer_bytes(json, embedded_bin, buffer_index)?;
    let view_offset = view.get("byteOffset").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
    let acc_offset = acc.get("byteOffset").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
    let count = acc.get("count")?.as_u64()? as usize;
    let comp_type = acc.get("componentType")?.as_u64()?;
    let ty = acc.get("type")?.as_str()?;
    let comps = type_components(ty);
    let csize = component_size(comp_type);
    if comps == 0 || csize == 0 {
        return None;
    }
    let stride = view
        .get("byteStride")
        .and_then(|v| v.as_u64())
        .map(|s| s as usize)
        .unwrap_or(comps * csize);
    let start = view_offset + acc_offset;
    let mut out = Vec::with_capacity(count * comps);
    for i in 0..count {
        let base = start + i * stride;
        if base + comps * csize > buf.len() {
            return None;
        }
        for c in 0..comps {
            let at = base + c * csize;
            let v = match comp_type {
                5126 => f64::from(f32::from_le_bytes(buf[at..at + 4].try_into().ok()?)),
                5123 => u16::from_le_bytes(buf[at..at + 2].try_into().ok()?) as f64,
                5121 => buf[at] as f64,
                5125 => u32::from_le_bytes(buf[at..at + 4].try_into().ok()?) as f64,
                5122 => i16::from_le_bytes(buf[at..at + 2].try_into().ok()?) as f64,
                5120 => (buf[at] as i8) as f64,
                _ => return None,
            };
            out.push(v);
        }
    }
    let label = match comp_type {
        5121 => "u8",
        5123 => "u16",
        _ => "u32",
    };
    Some((out, label))
}

fn validate_uri(
    uri: &str,
    warnings: &mut Vec<AssetWarning>,
    kind: &str,
    en: &mut String,
) -> Result<(), AssetError> {
    if uri.starts_with("data:") {
        return Ok(());
    }
    if uri.contains("..") || uri.starts_with('/') || uri.starts_with('\\') {
        return Err(err(
            "UNSAFE_URI",
            "مسیر فایل داخل glTF ناامنه (خارج از پوشه یا مسیر مطلق).",
            "The glTF references an unsafe path (absolute or parent traversal).",
        ));
    }
    if uri.starts_with("https://") || uri.starts_with("http://") {
        if uri.starts_with("http://") {
            return Err(err(
                "UNSAFE_URI",
                "لینک خارجی غیر HTTPS داخل فایل glTF قبول نیست.",
                "Plain HTTP external references are not accepted in glTF files.",
            ));
        }
        warnings.push(AssetWarning::new(
            "EXTERNAL_REFERENCE",
            format!(
                "فایل glTF به {kind} آنلاین اشاره می‌کنه؛ برای import آفلاین باید داخل GLB پک بشه."
            ),
            format!(
                "The glTF references an online {kind}; pack it inside a GLB for offline import."
            ),
        ));
        *en = uri.to_string();
        return Ok(());
    }
    warnings.push(AssetWarning::new(
        "MISSING_EXTERNAL_FILE",
        format!("فایل خارجی «{uri}» همراه glTF نیست؛ بافت/دادهٔ {kind} پیدا نشد."),
        format!("External {kind} file \"{uri}\" is not bundled with the glTF and is missing."),
    ));
    Ok(())
}

/// Inspect a glTF 2.0 JSON or GLB file: meshes, PBR materials, skeletons,
/// animations, morph targets, bounds and validation warnings.
pub fn inspect_gltf(bytes: &[u8], filename: &str) -> Result<GltfInspection, AssetError> {
    if bytes.is_empty() {
        return Err(err("EMPTY_FILE", "فایل خالیه.", "The file is empty."));
    }
    let (json, embedded_bin, format) = if bytes.starts_with(b"glTF") {
        let (json, bin) = parse_glb(bytes)?;
        (json, bin, "glb".to_string())
    } else {
        let text = std::str::from_utf8(bytes).map_err(|_| {
            err(
                "NOT_GLTF",
                "این فایل نه glTF متنی معتبره و نه GLB.",
                "The file is neither valid glTF JSON nor a GLB.",
            )
        })?;
        let value: Value = serde_json::from_str(text).map_err(|_| {
            err(
                "BAD_GLTF_JSON",
                "فایل glTF متن معتبر نیست.",
                "The glTF file is not valid JSON.",
            )
        })?;
        let ext = filename
            .rsplit('.')
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        (
            value,
            None,
            if ext == "glb" {
                "glb".into()
            } else {
                "gltf".into()
            },
        )
    };

    let asset = json.get("asset").ok_or_else(|| {
        err(
            "GLTF_NO_ASSET",
            "بخش asset توی glTF نیست.",
            "The glTF file has no asset block.",
        )
    })?;
    let version = asset
        .get("version")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    if !version.starts_with('2') {
        return Err(err(
            "GLTF_VERSION_UNSUPPORTED",
            "فقط glTF نسخهٔ ۲ پشتیبانی می‌شه.",
            "Only glTF version 2 is supported.",
        ));
    }
    let generator = asset
        .get("generator")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    let mut warnings: Vec<AssetWarning> = Vec::new();

    // Buffers: validate declared sizes and external buffer policy.
    if let Some(buffers) = json.get("buffers").and_then(|v| v.as_array()) {
        for (i, buf) in buffers.iter().enumerate() {
            let declared = buf
                .get("byteLength")
                .and_then(|v| v.as_u64())
                .ok_or_else(|| {
                    err(
                        "GLTF_BUFFER_INVALID",
                        "یکی از بافرهای glTF طول معتبر نداره.",
                        "A glTF buffer has no valid byteLength.",
                    )
                })?;
            if let Some(uri) = buf.get("uri").and_then(|v| v.as_str()) {
                let mut dummy = String::new();
                validate_uri(uri, &mut warnings, "buffer", &mut dummy)?;
                if uri.starts_with("data:") {
                    let decoded = decode_data_uri(uri).ok_or_else(|| {
                        err(
                            "GLTF_BUFFER_BASE64",
                            "دادهٔ base64 بافر glTF خرابه.",
                            "A glTF buffer has invalid base64 data.",
                        )
                    })?;
                    if decoded.len() < declared as usize {
                        return Err(err(
                            "GLTF_BUFFER_SHORT",
                            "طول واقعی بافر glTF کمتر از مقدار اعلام‌شده‌ست.",
                            "A glTF buffer is shorter than its declared byteLength.",
                        ));
                    }
                } else if !uri.starts_with("https://") {
                    return Err(err(
                        "GLTF_EXTERNAL_BUFFER",
                        "بافر خارجی glTF باید داخل GLB یا data URI باشه.",
                        "External glTF buffers must be packed into a GLB or embedded as a data URI.",
                    ));
                }
            } else if i != 0 || embedded_bin.is_none() {
                return Err(err(
                    "GLTF_MISSING_BUFFER",
                    "بافر glTF بدون داده‌ست.",
                    "A glTF buffer has no embedded data.",
                ));
            }
        }
    }

    let node_count = json
        .get("nodes")
        .and_then(|v| v.as_array())
        .map(|a| a.len())
        .unwrap_or(0);
    let accessor_array = json.get("accessors").and_then(|v| v.as_array());
    let array_len = |key: &str| {
        json.get(key)
            .and_then(|v| v.as_array())
            .map(|a| a.len())
            .unwrap_or(0)
    };

    // Materials.
    let mut materials: Vec<MaterialInfo> = Vec::new();
    let textures_len = array_len("textures");
    let mut referenced_textures: Vec<usize> = Vec::new();
    if let Some(arr) = json.get("materials").and_then(|v| v.as_array()) {
        for (i, mat) in arr.iter().enumerate() {
            let pbr = mat.get("pbrMetallicRoughness");
            let base = pbr
                .and_then(|p| p.get("baseColorFactor"))
                .and_then(|v| v.as_array())
                .map(|a| {
                    let mut out = [1.0, 1.0, 1.0, 1.0];
                    for (k, slot) in out.iter_mut().enumerate() {
                        *slot = a.get(k).and_then(|x| x.as_f64()).unwrap_or(1.0);
                    }
                    out
                })
                .unwrap_or([1.0, 1.0, 1.0, 1.0]);
            let metallic = pbr
                .and_then(|p| p.get("metallicFactor"))
                .and_then(|v| v.as_f64())
                .unwrap_or(1.0);
            let roughness = pbr
                .and_then(|p| p.get("roughnessFactor"))
                .and_then(|v| v.as_f64())
                .unwrap_or(1.0);
            let emissive = mat
                .get("emissiveFactor")
                .and_then(|v| v.as_array())
                .map(|a| {
                    let mut out = [0.0, 0.0, 0.0];
                    for (k, slot) in out.iter_mut().enumerate() {
                        *slot = a.get(k).and_then(|x| x.as_f64()).unwrap_or(0.0);
                    }
                    out
                })
                .unwrap_or([0.0, 0.0, 0.0]);
            let alpha_mode = mat
                .get("alphaMode")
                .and_then(|v| v.as_str())
                .unwrap_or("OPAQUE")
                .to_string();
            let mut texture_indices = Vec::new();
            if let Some(p) = pbr {
                for key in ["baseColorTexture", "metallicRoughnessTexture"] {
                    if let Some(idx) = p
                        .get(key)
                        .and_then(|t| t.get("index"))
                        .and_then(|v| v.as_u64())
                    {
                        let idx = idx as usize;
                        if idx >= textures_len {
                            return Err(err(
                                "GLTF_MATERIAL_TEXTURE_INDEX",
                                "یکی از متریال‌ها به بافت ناموجود اشاره می‌کنه.",
                                "A material references a texture index that does not exist.",
                            ));
                        }
                        texture_indices.push(idx);
                        referenced_textures.push(idx);
                    }
                }
            }
            for key in ["normalTexture", "occlusionTexture", "emissiveTexture"] {
                if let Some(idx) = mat
                    .get(key)
                    .and_then(|t| t.get("index"))
                    .and_then(|v| v.as_u64())
                {
                    let idx = idx as usize;
                    if idx >= textures_len {
                        return Err(err(
                            "GLTF_MATERIAL_TEXTURE_INDEX",
                            "یکی از متریال‌ها به بافت ناموجود اشاره می‌کنه.",
                            "A material references a texture index that does not exist.",
                        ));
                    }
                    texture_indices.push(idx);
                    referenced_textures.push(idx);
                }
            }
            materials.push(MaterialInfo {
                name: mat
                    .get("name")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| format!("Material {}", i + 1)),
                base_color: base,
                metallic,
                roughness,
                emissive,
                alpha_mode,
                texture_indices,
            });
        }
    }

    // Images + missing texture checks.
    let images = json.get("images").and_then(|v| v.as_array());
    if let Some(imgs) = images {
        for img in imgs {
            let uri = img.get("uri").and_then(|v| v.as_str());
            match uri {
                Some(u) => {
                    let mut dummy = String::new();
                    validate_uri(u, &mut warnings, "texture", &mut dummy)?;
                    if u.starts_with("data:") && decode_data_uri(u).is_none() {
                        warnings.push(AssetWarning::new(
                            "MISSING_TEXTURE_DATA",
                            "دادهٔ بافت داخل glTF خرابه یا خالی‌ست.",
                            "An embedded glTF texture has invalid or empty data.",
                        ));
                    }
                }
                None => {
                    if img.get("bufferView").and_then(|v| v.as_u64()).is_none() {
                        warnings.push(AssetWarning::new(
                            "MISSING_TEXTURE",
                            "یکی از بافت‌ها نه آدرس داره نه دادهٔ داخلی.",
                            "An image entry has neither a URI nor an embedded bufferView.",
                        ));
                    }
                }
            }
        }
    }
    if let Some(textures) = json.get("textures").and_then(|v| v.as_array()) {
        for (ti, tex) in textures.iter().enumerate() {
            let src = tex.get("source").and_then(|v| v.as_u64());
            match src {
                Some(s) if (s as usize) < array_len("images") => {}
                _ => warnings.push(AssetWarning::new(
                    "MISSING_TEXTURE",
                    format!("بافت شمارهٔ {} منبع تصویر معتبر نداره.", ti + 1),
                    format!("Texture {} has no valid image source.", ti + 1),
                )),
            }
        }
    }
    referenced_textures.sort_unstable();
    referenced_textures.dedup();

    // Meshes / primitives.
    let mut mesh_count = 0u32;
    let mut primitive_count = 0u32;
    let mut vertices = 0u64;
    let mut triangles = 0u64;
    let mut morph_targets = 0u32;
    let mut weighted_vertices = 0u64;
    let mut any_weights = false;
    let mut weights_ok = true;
    let mut global_min: Option<[f64; 3]> = None;
    let mut global_max: Option<[f64; 3]> = None;
    if let Some(meshes) = json.get("meshes").and_then(|v| v.as_array()) {
        mesh_count = meshes.len() as u32;
        for mesh in meshes {
            let Some(prims) = mesh.get("primitives").and_then(|v| v.as_array()) else {
                return Err(err(
                    "GLTF_MESH_INVALID",
                    "یکی از مش‌ها primitive معتبر نداره.",
                    "A mesh has no primitives array.",
                ));
            };
            for prim in prims {
                primitive_count += 1;
                let attrs = prim.get("attributes").and_then(|v| v.as_object());
                let pos_idx = attrs
                    .and_then(|a| a.get("POSITION"))
                    .and_then(|v| v.as_u64())
                    .ok_or_else(|| {
                        err(
                            "GLTF_NO_POSITION",
                            "یکی از primitiveها صفت POSITION نداره.",
                            "A primitive is missing its POSITION attribute.",
                        )
                    })? as usize;
                if pos_idx >= accessor_array.map(|a| a.len()).unwrap_or(0) {
                    return Err(err(
                        "GLTF_BAD_ACCESSOR",
                        "یکی از primitiveها به accessor ناموجود اشاره می‌کنه.",
                        "A primitive references a POSITION accessor that does not exist.",
                    ));
                }
                let pos_count = accessor_count(&json, pos_idx).ok_or_else(|| {
                    err(
                        "GLTF_BAD_ACCESSOR",
                        "accessor موقعیت معتبر نیست.",
                        "The POSITION accessor is invalid.",
                    )
                })?;
                vertices += pos_count;
                if let Some(acc) = accessor_info(&json, pos_idx) {
                    let min = acc.get("min").and_then(|v| v.as_array());
                    let max = acc.get("max").and_then(|v| v.as_array());
                    if let (Some(min), Some(max)) = (min, max) {
                        let mut lo = [0.0; 3];
                        let mut hi = [0.0; 3];
                        for i in 0..3 {
                            lo[i] = min.get(i).and_then(|v| v.as_f64()).unwrap_or(0.0);
                            hi[i] = max.get(i).and_then(|v| v.as_f64()).unwrap_or(0.0);
                        }
                        match &mut global_min {
                            Some(cur) => {
                                for i in 0..3 {
                                    cur[i] = cur[i].min(lo[i]);
                                }
                            }
                            None => global_min = Some(lo),
                        }
                        match &mut global_max {
                            Some(cur) => {
                                for i in 0..3 {
                                    cur[i] = cur[i].max(hi[i]);
                                }
                            }
                            None => global_max = Some(hi),
                        }
                    }
                }
                let mode = prim.get("mode").and_then(|v| v.as_u64()).unwrap_or(4);
                if mode != 4 {
                    warnings.push(AssetWarning::new(
                        "UNSUPPORTED_PRIMITIVE_MODE",
                        format!("حالت primitive شمارهٔ {mode} خط/نقطه‌ست و مثلث حساب نشد."),
                        format!("Primitive mode {mode} is not triangles; it was counted as 0 triangles."),
                    ));
                }
                let index_accessor = prim.get("indices").and_then(|v| v.as_u64());
                if let Some(idx_acc) = index_accessor {
                    let idx = idx_acc as usize;
                    let idx_count = accessor_count(&json, idx).ok_or_else(|| {
                        err(
                            "GLTF_BAD_ACCESSOR",
                            "accessor ایندکس‌ها معتبر نیست.",
                            "The primitive indices accessor is invalid.",
                        )
                    })?;
                    if mode == 4 {
                        triangles += idx_count / 3;
                    }
                    // Manifold / topology check on embedded index data.
                    if let Some((vals, _)) = read_accessor_values(&json, &embedded_bin, idx) {
                        let mut edges: BTreeMap<(u64, u64), u32> = BTreeMap::new();
                        let mut degenerate = 0u64;
                        for tri in vals.chunks_exact(3) {
                            let a = tri[0] as u64;
                            let b = tri[1] as u64;
                            let c = tri[2] as u64;
                            if a == b || b == c || a == c {
                                degenerate += 1;
                                continue;
                            }
                            for (u, v) in [(a, b), (b, c), (c, a)] {
                                let key = if u < v { (u, v) } else { (v, u) };
                                *edges.entry(key).or_insert(0) += 1;
                            }
                        }
                        let non_manifold = edges.values().filter(|c| **c > 2).count();
                        if non_manifold > 0 {
                            warnings.push(AssetWarning::new(
                                "NON_MANIFOLD",
                                format!("{non_manifold} یال بیش از دو مثلث داره (مش غیرمنیفولد)."),
                                format!("{non_manifold} edges are shared by more than two triangles (non-manifold mesh)."),
                            ));
                        }
                        if degenerate > 0 {
                            warnings.push(AssetWarning::new(
                                "DEGENERATE_TRIANGLES",
                                format!("{degenerate} مثلث تباه (با رأس تکراری) پیدا شد."),
                                format!("{degenerate} degenerate triangles (repeated vertex index) found."),
                            ));
                        }
                    }
                } else if mode == 4 {
                    triangles += pos_count / 3;
                }
                if let Some(targets) = prim.get("targets").and_then(|v| v.as_array()) {
                    morph_targets += targets.len() as u32;
                    for target in targets {
                        if let Some(obj) = target.as_object() {
                            for (name, value) in obj {
                                let idx = value.as_u64().unwrap_or(u64::MAX) as usize;
                                if accessor_array.map(|a| idx >= a.len()).unwrap_or(true) {
                                    let fa = format!(
                                        "هدف morph صفت {name} به accessor ناموجود اشاره می‌کنه."
                                    );
                                    let en = format!(
                                        "Morph target {name} references a missing accessor."
                                    );
                                    return Err(err("GLTF_BAD_ACCESSOR", &fa, &en));
                                }
                            }
                        }
                    }
                }
                if attrs.and_then(|a| a.get("NORMAL")).is_none() && mode == 4 {
                    warnings.push(AssetWarning::new(
                        "NORMALS_MISSING",
                        "بعضی مش‌ها نرمال ندارن؛ نورپردازی ممکنه تخت به نظر برسه.",
                        "Some meshes have no NORMAL attribute; lighting may look flat.",
                    ));
                }
                if let Some(weights_idx) = attrs
                    .and_then(|a| a.get("WEIGHTS_0"))
                    .and_then(|v| v.as_u64())
                {
                    any_weights = true;
                    if attrs
                        .and_then(|a| a.get("JOINTS_0"))
                        .and_then(|v| v.as_u64())
                        .is_none()
                    {
                        weights_ok = false;
                    }
                    let w_acc = accessor_info(&json, weights_idx as usize);
                    let normalized = w_acc
                        .and_then(|a| a.get("normalized"))
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);
                    let comp_type = w_acc
                        .and_then(|a| a.get("componentType"))
                        .and_then(|v| v.as_u64())
                        .unwrap_or(0);
                    let w_count = accessor_count(&json, weights_idx as usize).unwrap_or(0);
                    weighted_vertices += w_count;
                    if let Some((vals, _)) =
                        read_accessor_values(&json, &embedded_bin, weights_idx as usize)
                    {
                        let denom = if normalized {
                            match comp_type {
                                5121 => 255.0,
                                5123 => 65535.0,
                                _ => 1.0,
                            }
                        } else {
                            1.0
                        };
                        if vals.len() < w_count as usize * 4 {
                            weights_ok = false;
                        } else {
                            for chunk in vals.chunks_exact(4) {
                                let sum: f64 = chunk.iter().map(|v| *v / denom).sum();
                                if !sum.is_finite() || (sum - 1.0).abs() > 0.05 {
                                    weights_ok = false;
                                    break;
                                }
                            }
                        }
                    } else {
                        weights_ok = false;
                    }
                }
            }
        }
    }

    // Skins.
    let mut skin_count = 0u32;
    let mut bones = 0u32;
    if let Some(skins) = json.get("skins").and_then(|v| v.as_array()) {
        skin_count = skins.len() as u32;
        for skin in skins {
            let joints = skin
                .get("joints")
                .and_then(|v| v.as_array())
                .ok_or_else(|| {
                    err(
                        "GLTF_SKIN_INVALID",
                        "اسکلت (skin) فهرست مفصل‌ها رو نداره.",
                        "A skin has no joints array.",
                    )
                })?;
            for j in joints {
                let idx = j.as_u64().unwrap_or(u64::MAX) as usize;
                if idx >= node_count {
                    return Err(err(
                        "GLTF_SKIN_JOINT_INVALID",
                        "یکی از مفصل‌های اسکلت به گره ناموجود اشاره می‌کنه.",
                        "A skin joint references a node that does not exist.",
                    ));
                }
            }
            bones += joints.len() as u32;
        }
    }

    // Animations.
    let mut animations: Vec<AnimationInfo> = Vec::new();
    if let Some(anims) = json.get("animations").and_then(|v| v.as_array()) {
        for (i, anim) in anims.iter().enumerate() {
            let name = anim
                .get("name")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string())
                .unwrap_or_else(|| format!("Animation {}", i + 1));
            let samplers = anim
                .get("samplers")
                .and_then(|v| v.as_array())
                .cloned()
                .unwrap_or_default();
            let channels = anim
                .get("channels")
                .and_then(|v| v.as_array())
                .cloned()
                .unwrap_or_default();
            for ch in &channels {
                if let Some(si) = ch.get("sampler").and_then(|v| v.as_u64()) {
                    if si as usize >= samplers.len() {
                        return Err(err(
                            "GLTF_ANIMATION_INVALID",
                            "کانال انیمیشن به sampler ناموجود اشاره می‌کنه.",
                            "An animation channel references a missing sampler.",
                        ));
                    }
                }
            }
            let mut duration = 0.0f64;
            for s in &samplers {
                if let Some(input) = s.get("input").and_then(|v| v.as_u64()) {
                    if let Some(acc) = accessor_info(&json, input as usize) {
                        if let Some(max) = acc.get("max").and_then(|v| v.as_array()) {
                            if let Some(v) = max.first().and_then(|x| x.as_f64()) {
                                duration = duration.max(v);
                            }
                        }
                    }
                }
            }
            animations.push(AnimationInfo {
                name,
                duration_secs: (duration * 1000.0).round() / 1000.0,
                channels: channels.len() as u32,
            });
        }
    }

    if skin_count > 0 && !any_weights {
        weights_ok = false;
        warnings.push(AssetWarning::new(
            "WEIGHTS_MISSING",
            "اسکلت (skin) داره ولی هیچ وزن اسکینینگی (WEIGHTS_0) روی مش‌ها نیست؛ ممکنه مدل با اسکلت حرکت نکنه.",
            "The file has a skin but no skinning weights (WEIGHTS_0) on its meshes; it may not deform with the rig.",
        ));
    } else if !weights_ok {
        warnings.push(AssetWarning::new(
            "WEIGHTS_NOT_NORMALIZED",
            "وزن‌های اسکینینگ هر رأس به ۱ جمع نمی‌شن؛ قبل از انیمیشن وزن‌ها رو نرمال کن.",
            "Skinning weights do not sum to 1 on every vertex; normalize weights before animating.",
        ));
    }

    let dimensions = match (global_min, global_max) {
        (Some(lo), Some(hi)) => [
            (hi[0] - lo[0]).abs(),
            (hi[1] - lo[1]).abs(),
            (hi[2] - lo[2]).abs(),
        ],
        _ => [0.0, 0.0, 0.0],
    };
    let max_dim = dimensions.iter().cloned().fold(0.0f64, f64::max);
    let unit_guess = if max_dim > 100.0 {
        warnings.push(AssetWarning::new(
            "SCALE_CM_SUSPECTED",
            "ابعاد مدل خیلی بزرگه (بیشتر از ۱۰۰ متر)؛ احتمالاً واحدش سانتی‌متره. با ضریب ۰٫۰۱ مقیاس کن.",
            "The model is very large (over 100 m); it is probably in centimetres. Scale by 0.01 on import.",
        ));
        "centimetres".to_string()
    } else if max_dim > 0.0 && max_dim < 0.01 {
        warnings.push(AssetWarning::new(
            "SCALE_TINY",
            "ابعاد مدل خیلی کوچیکه (کمتر از ۱ سانتی‌متر).",
            "The model is extremely small (under 1 cm).",
        ));
        "tiny".to_string()
    } else {
        "metres".to_string()
    };

    Ok(GltfInspection {
        format,
        version,
        generator,
        node_count: node_count as u32,
        mesh_count,
        primitive_count,
        vertices,
        triangles,
        morph_targets,
        materials,
        texture_count: textures_len as u32,
        image_count: array_len("images") as u32,
        skin_count,
        bones,
        animations,
        bounds_min: global_min,
        bounds_max: global_max,
        dimensions: [
            (dimensions[0] * 1000.0).round() / 1000.0,
            (dimensions[1] * 1000.0).round() / 1000.0,
            (dimensions[2] * 1000.0).round() / 1000.0,
        ],
        unit_guess,
        warnings,
        weights_normalized: weights_ok,
        weighted_vertices,
    })
}
