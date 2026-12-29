//! Stage 35: dialogue localisation, string table import/export, RTL shaping
//! checks, overflow detection and translation completeness reports.

use crate::adventure::{AdventureConfig, DialogueTree};
use crate::types::Project;
use crate::validate::{IssueSeverity, ValidationIssue};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const TRANSLATION_FORMAT: &str = "triadia-translations-v1";
pub const LOCALES: [&str; 2] = ["fa", "en"];
pub const DEFAULT_BOX_WIDTH_CHARS: u32 = 42;
pub const DEFAULT_BOX_LINES: u32 = 3;
pub const DEFAULT_CHOICE_WIDTH_CHARS: u32 = 26;
pub const DEFAULT_CHOICE_LINES: u32 = 2;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TranslationEntry {
    pub key: String,
    #[serde(default)]
    pub fa: String,
    #[serde(default)]
    pub en: String,
    #[serde(default)]
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MissingEntry {
    pub key: String,
    /// "fa" or "en" or "both"
    pub locale: String,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MissingReport {
    pub checked: usize,
    pub complete: usize,
    pub missing: Vec<MissingEntry>,
    pub ok: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ShapingCheck {
    pub code: String,
    /// "error" | "warning" | "ok"
    pub severity: String,
    pub message_fa: String,
    pub message_en: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ShapingReport {
    pub locale: String,
    pub text: String,
    pub base_direction: String,
    pub arabic_chars: u32,
    pub latin_chars: u32,
    pub digits: u32,
    pub ok: bool,
    pub checks: Vec<ShapingCheck>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BoxSpec {
    pub width_chars: u32,
    pub max_lines: u32,
    #[serde(default)]
    pub max_chars: u32,
}

impl Default for BoxSpec {
    fn default() -> Self {
        Self {
            width_chars: DEFAULT_BOX_WIDTH_CHARS,
            max_lines: DEFAULT_BOX_LINES,
            max_chars: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OverflowReport {
    pub chars: u32,
    pub estimated_lines: u32,
    pub max_lines: u32,
    pub overflow: bool,
    pub overflow_chars: bool,
    pub long_word: bool,
    pub message_fa: String,
    pub message_en: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DialogueGraphNode {
    pub id: String,
    pub kind: String,
    pub speaker_fa: String,
    pub speaker_en: String,
    pub text_fa: String,
    pub text_en: String,
    pub portrait_asset_id: Option<String>,
    pub ending: bool,
    pub start: bool,
    pub unreachable: bool,
    pub next_line_id: Option<String>,
    pub choice_ids: Vec<String>,
    pub conditions: Vec<crate::adventure::DialogueCondition>,
    pub effects: Vec<crate::adventure::StoryEffect>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DialogueGraphEdge {
    pub from: String,
    pub to: String,
    pub label_fa: String,
    pub label_en: String,
    pub kind: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DialogueGraphView {
    pub tree_id: String,
    pub name_fa: String,
    pub name_en: String,
    pub start_line_id: String,
    pub nodes: Vec<DialogueGraphNode>,
    pub edges: Vec<DialogueGraphEdge>,
}

pub fn export_translations(project: &Project) -> Vec<TranslationEntry> {
    let mut entries: Vec<TranslationEntry> = Vec::new();
    let mut push = |key: String, fa: &str, en: &str, source: &str| {
        entries.push(TranslationEntry {
            key,
            fa: fa.to_string(),
            en: en.to_string(),
            source: source.into(),
        });
    };
    let mut ui_keys: BTreeSet<String> = BTreeSet::new();
    for locale in LOCALES {
        if let Some(map) = project.strings.get(locale) {
            ui_keys.extend(map.keys().cloned());
        }
    }
    for locale in project.strings.keys() {
        if !LOCALES.contains(&locale.as_str()) {
            if let Some(map) = project.strings.get(locale) {
                ui_keys.extend(map.keys().cloned());
            }
        }
    }
    for key in ui_keys {
        let fa = project
            .strings
            .get("fa")
            .and_then(|m| m.get(&key))
            .cloned()
            .unwrap_or_default();
        let en = project
            .strings
            .get("en")
            .and_then(|m| m.get(&key))
            .cloned()
            .unwrap_or_default();
        push(format!("strings.{key}"), &fa, &en, "strings");
    }
    let adv = &project.adventure;
    for t in &adv.dialogues {
        push(
            format!("dialogue.{}.name", t.id),
            &t.name_fa,
            &t.name_en,
            "dialogue",
        );
        for l in &t.lines {
            push(
                format!("dialogue.{}.{}.speaker", t.id, l.id),
                &l.speaker_fa,
                &l.speaker_en,
                "dialogue",
            );
            push(
                format!("dialogue.{}.{}.text", t.id, l.id),
                &l.text_fa,
                &l.text_en,
                "dialogue",
            );
            for c in &l.choices {
                push(
                    format!("dialogue.{}.{}.choice.{}.text", t.id, l.id, c.id),
                    &c.text_fa,
                    &c.text_en,
                    "dialogue",
                );
            }
        }
    }
    for q in &adv.quests {
        push(
            format!("quest.{}.name", q.id),
            &q.name_fa,
            &q.name_en,
            "quest",
        );
        push(
            format!("quest.{}.description", q.id),
            &q.description_fa,
            &q.description_en,
            "quest",
        );
        for s in &q.stages {
            push(
                format!("quest.{}.stage.{}.name", q.id, s.id),
                &s.name_fa,
                &s.name_en,
                "quest",
            );
            for o in &s.objectives {
                push(
                    format!("quest.{}.stage.{}.objective.{}.text", q.id, s.id, o.id),
                    &o.text_fa,
                    &o.text_en,
                    "quest",
                );
            }
        }
    }
    for it in &adv.items {
        push(
            format!("item.{}.name", it.id),
            &it.name_fa,
            &it.name_en,
            "item",
        );
        push(
            format!("item.{}.description", it.id),
            &it.description_fa,
            &it.description_en,
            "item",
        );
    }
    for n in &adv.npcs {
        push(
            format!("npc.{}.prompt", n.id),
            &n.prompt_fa,
            &n.prompt_en,
            "npc",
        );
    }
    entries
}

fn csv_escape(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') || s.contains('\r') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

pub fn export_translations_csv(project: &Project) -> String {
    let mut out = String::from("key,fa,en,source\n");
    for e in export_translations(project) {
        out.push_str(&format!(
            "{},{},{},{}\n",
            csv_escape(&e.key),
            csv_escape(&e.fa),
            csv_escape(&e.en),
            csv_escape(&e.source)
        ));
    }
    out
}

pub fn export_translations_json(project: &Project) -> String {
    let body = serde_json::json!({
        "format": TRANSLATION_FORMAT,
        "locales": LOCALES,
        "entries": export_translations(project),
    });
    format!(
        "{}\n",
        serde_json::to_string_pretty(&body).unwrap_or_else(|_| "{}".into())
    )
}

fn parse_csv_rows(input: &str) -> Result<Vec<Vec<String>>, String> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        if in_quotes {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    field.push('"');
                } else {
                    in_quotes = false;
                }
            } else {
                field.push(c);
            }
        } else {
            match c {
                '"' => in_quotes = true,
                ',' => {
                    row.push(std::mem::take(&mut field));
                }
                '\r' => {}
                '\n' => {
                    row.push(std::mem::take(&mut field));
                    if row.iter().any(|f| !f.is_empty()) {
                        rows.push(std::mem::take(&mut row));
                    } else {
                        row.clear();
                    }
                }
                _ => field.push(c),
            }
        }
    }
    if in_quotes {
        return Err("unterminated quoted field in CSV".into());
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }
    Ok(rows)
}

pub fn parse_translations(format: &str, content: &str) -> Result<Vec<TranslationEntry>, String> {
    match format.to_ascii_lowercase().as_str() {
        "json" => {
            let value: serde_json::Value =
                serde_json::from_str(content).map_err(|e| format!("invalid JSON: {e}"))?;
            if let Some(fmt) = value.get("format").and_then(|v| v.as_str()) {
                if fmt != TRANSLATION_FORMAT {
                    return Err(format!(
                        "unsupported translation format \"{fmt}\"; expected {TRANSLATION_FORMAT}"
                    ));
                }
            }
            let arr = value
                .get("entries")
                .and_then(|v| v.as_array())
                .ok_or_else(|| "JSON translations need an entries array".to_string())?;
            let mut out = Vec::new();
            for item in arr {
                let key = item
                    .get("key")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim()
                    .to_string();
                if key.is_empty() {
                    return Err("translation entry has an empty key".into());
                }
                out.push(TranslationEntry {
                    key,
                    fa: item
                        .get("fa")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string(),
                    en: item
                        .get("en")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string(),
                    source: item
                        .get("source")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string(),
                });
            }
            Ok(out)
        }
        "csv" => {
            let rows = parse_csv_rows(content)?;
            if rows.is_empty() {
                return Err("CSV is empty".into());
            }
            let header: Vec<String> = rows[0]
                .iter()
                .map(|h| h.trim().to_ascii_lowercase())
                .collect();
            let ki = header
                .iter()
                .position(|h| h == "key")
                .ok_or_else(|| "CSV needs a key column".to_string())?;
            let fi = header
                .iter()
                .position(|h| h == "fa")
                .ok_or_else(|| "CSV needs an fa column".to_string())?;
            let ei = header
                .iter()
                .position(|h| h == "en")
                .ok_or_else(|| "CSV needs an en column".to_string())?;
            let si = header.iter().position(|h| h == "source");
            let mut out = Vec::new();
            let mut seen = BTreeSet::new();
            for (ri, row) in rows.into_iter().skip(1).enumerate() {
                let need = ki.max(fi).max(ei) + 1;
                if row.len() < need {
                    return Err(format!("CSV row {} has too few columns", ri + 2));
                }
                let key = row.get(ki).cloned().unwrap_or_default().trim().to_string();
                if key.is_empty() {
                    continue;
                }
                if !seen.insert(key.clone()) {
                    return Err(format!("duplicate translation key \"{key}\""));
                }
                out.push(TranslationEntry {
                    key,
                    fa: row.get(fi).cloned().unwrap_or_default(),
                    en: row.get(ei).cloned().unwrap_or_default(),
                    source: si.and_then(|i| row.get(i).cloned()).unwrap_or_default(),
                });
            }
            Ok(out)
        }
        other => Err(format!("unsupported translation format \"{other}\"")),
    }
}

pub fn apply_translations(
    project: &mut Project,
    entries: &[TranslationEntry],
) -> Result<(), String> {
    let mut fa = project.strings.get("fa").cloned().unwrap_or_default();
    let mut en = project.strings.get("en").cloned().unwrap_or_default();
    for e in entries {
        if let Some(key) = e.key.strip_prefix("strings.") {
            if key.trim().is_empty() {
                return Err("translation key after strings. is empty".into());
            }
            fa.insert(key.to_string(), e.fa.clone());
            en.insert(key.to_string(), e.en.clone());
        }
    }
    project.strings.insert("fa".into(), fa);
    project.strings.insert("en".into(), en);
    for e in entries {
        if e.key.starts_with("strings.") {
            continue;
        }
        apply_adventure_entry(&mut project.adventure, e)?;
    }
    Ok(())
}

fn apply_adventure_entry(adv: &mut AdventureConfig, e: &TranslationEntry) -> Result<(), String> {
    let parts: Vec<&str> = e.key.split('.').collect();
    let unknown = || format!("unknown translation key \"{}\"", e.key);
    match parts.as_slice() {
        ["dialogue", tid, "name"] => {
            let t = adv
                .dialogues
                .iter_mut()
                .find(|t| t.id == *tid)
                .ok_or_else(unknown)?;
            t.name_fa = e.fa.clone();
            t.name_en = e.en.clone();
        }
        ["dialogue", tid, lid, "speaker"] | ["dialogue", tid, lid, "text"] => {
            let t = adv
                .dialogues
                .iter_mut()
                .find(|t| t.id == *tid)
                .ok_or_else(unknown)?;
            let l = t
                .lines
                .iter_mut()
                .find(|l| l.id == *lid)
                .ok_or_else(unknown)?;
            if parts[3] == "speaker" {
                l.speaker_fa = e.fa.clone();
                l.speaker_en = e.en.clone();
            } else {
                l.text_fa = e.fa.clone();
                l.text_en = e.en.clone();
            }
        }
        ["dialogue", tid, lid, "choice", cid, "text"] => {
            let t = adv
                .dialogues
                .iter_mut()
                .find(|t| t.id == *tid)
                .ok_or_else(unknown)?;
            let l = t
                .lines
                .iter_mut()
                .find(|l| l.id == *lid)
                .ok_or_else(unknown)?;
            let c = l
                .choices
                .iter_mut()
                .find(|c| c.id == *cid)
                .ok_or_else(unknown)?;
            c.text_fa = e.fa.clone();
            c.text_en = e.en.clone();
        }
        ["quest", qid, "name"] | ["quest", qid, "description"] => {
            let q = adv
                .quests
                .iter_mut()
                .find(|q| q.id == *qid)
                .ok_or_else(unknown)?;
            if parts[2] == "name" {
                q.name_fa = e.fa.clone();
                q.name_en = e.en.clone();
            } else {
                q.description_fa = e.fa.clone();
                q.description_en = e.en.clone();
            }
        }
        ["quest", qid, "stage", sid, "name"] => {
            let q = adv
                .quests
                .iter_mut()
                .find(|q| q.id == *qid)
                .ok_or_else(unknown)?;
            let s = q
                .stages
                .iter_mut()
                .find(|s| s.id == *sid)
                .ok_or_else(unknown)?;
            s.name_fa = e.fa.clone();
            s.name_en = e.en.clone();
        }
        ["quest", qid, "stage", sid, "objective", oid, "text"] => {
            let q = adv
                .quests
                .iter_mut()
                .find(|q| q.id == *qid)
                .ok_or_else(unknown)?;
            let s = q
                .stages
                .iter_mut()
                .find(|s| s.id == *sid)
                .ok_or_else(unknown)?;
            let o = s
                .objectives
                .iter_mut()
                .find(|o| o.id == *oid)
                .ok_or_else(unknown)?;
            o.text_fa = e.fa.clone();
            o.text_en = e.en.clone();
        }
        ["item", iid, "name"] | ["item", iid, "description"] => {
            let it = adv
                .items
                .iter_mut()
                .find(|it| it.id == *iid)
                .ok_or_else(unknown)?;
            if parts[2] == "name" {
                it.name_fa = e.fa.clone();
                it.name_en = e.en.clone();
            } else {
                it.description_fa = e.fa.clone();
                it.description_en = e.en.clone();
            }
        }
        ["npc", nid, "prompt"] => {
            let n = adv
                .npcs
                .iter_mut()
                .find(|n| n.id == *nid)
                .ok_or_else(unknown)?;
            n.prompt_fa = e.fa.clone();
            n.prompt_en = e.en.clone();
        }
        _ => return Err(unknown()),
    }
    Ok(())
}

pub fn missing_translations_report(project: &Project) -> MissingReport {
    let entries = export_translations(project);
    let mut missing = Vec::new();
    for e in &entries {
        let fa_missing = e.fa.trim().is_empty();
        let en_missing = e.en.trim().is_empty();
        if fa_missing || en_missing {
            let locale = if fa_missing && en_missing {
                "both"
            } else if fa_missing {
                "fa"
            } else {
                "en"
            };
            missing.push(MissingEntry {
                key: e.key.clone(),
                locale: locale.into(),
                source: e.source.clone(),
            });
        }
    }
    let checked = entries.len();
    let complete = checked.saturating_sub(missing.len());
    MissingReport {
        checked,
        complete,
        ok: missing.is_empty(),
        missing,
    }
}

fn is_arabic_letter(c: char) -> bool {
    matches!(c as u32, 0x0621..=0x064A | 0x066E..=0x06D3 | 0x06FA..=0x06FF | 0x0750..=0x077F)
}
fn is_presentation_form(c: char) -> bool {
    matches!(c as u32, 0xFB50..=0xFDFF | 0xFE70..=0xFEFF)
}
fn is_persian_digit(c: char) -> bool {
    matches!(c as u32, 0x06F0..=0x06F9)
}
fn is_arabic_digit(c: char) -> bool {
    matches!(c as u32, 0x0660..=0x0669)
}
fn is_latin_letter(c: char) -> bool {
    c.is_ascii_alphabetic()
}

/// Logical-unicode RTL shaping checks. The bundled Vazirmatn font performs
/// glyph joining at render time; these checks ensure stored text is shaped
/// correctly rather than carrying pre-shaped presentation forms, broken
/// bidi controls, unsafe ZWNJ or wrong numeral systems.
pub fn analyze_shaping(text: &str, locale: &str) -> ShapingReport {
    let mut checks = Vec::new();
    let mut arabic_chars = 0u32;
    let mut latin_chars = 0u32;
    let mut digits = 0u32;
    let mut presentation = false;
    let mut ascii_digits = 0u32;
    let mut persian_digits = 0u32;
    let mut arabic_digits = 0u32;
    let mut bidi_controls = 0u32;
    let mut bad_zwnj = false;
    let mut prev: Option<char> = None;
    for c in text.chars() {
        if is_arabic_letter(c) {
            arabic_chars += 1;
        }
        if is_latin_letter(c) {
            latin_chars += 1;
        }
        if is_presentation_form(c) {
            presentation = true;
        }
        if c.is_ascii_digit() {
            ascii_digits += 1;
            digits += 1;
        } else if is_persian_digit(c) {
            persian_digits += 1;
            digits += 1;
        } else if is_arabic_digit(c) {
            arabic_digits += 1;
            digits += 1;
        }
        if matches!(
            c as u32,
            0x200E | 0x200F | 0x202A..=0x202E | 0x2066..=0x2069
        ) {
            bidi_controls += 1;
        }
        if c == '\u{200C}' {
            let prev_ok = prev.map(is_arabic_letter).unwrap_or(false);
            if !prev_ok {
                bad_zwnj = true;
            }
        }
        if let Some(p) = prev {
            if p == '\u{200C}' && !is_arabic_letter(c) {
                bad_zwnj = true;
            }
        }
        prev = Some(c);
    }
    if prev == Some('\u{200C}') {
        bad_zwnj = true;
    }
    let is_fa = locale.starts_with("fa");
    let base_direction = if is_fa || arabic_chars > 0 {
        "rtl"
    } else {
        "ltr"
    };
    if presentation {
        checks.push(ShapingCheck {
            code: "SHAPING_PRESENTATION_FORM".into(),
            severity: "error".into(),
            message_fa: "متن حرف‌های آمادهٔ شکل‌گرفته (Presentation Forms) داره؛ باید حرف‌های منطقی یونیکد ذخیره بشن تا فونت خودش بچسبونه.".into(),
            message_en: "Text contains pre-shaped presentation forms; store logical Unicode letters and let the font join them.".into(),
        });
    }
    if bad_zwnj {
        checks.push(ShapingCheck {
            code: "SHAPING_ZWNJ".into(),
            severity: "error".into(),
            message_fa: "نیم‌فاصله (ZWNJ) جای درستی نیست؛ باید بین دو حرف فارسی باشه.".into(),
            message_en: "A zero-width non-joiner (ZWNJ) is misplaced; it must sit between two Persian letters.".into(),
        });
    }
    if is_fa && !text.trim().is_empty() && arabic_chars == 0 {
        checks.push(ShapingCheck {
            code: "SHAPING_NO_FA_LETTERS".into(),
            severity: "warning".into(),
            message_fa: "متن فارسی هیچ حرف فارسی‌ای نداره؛ شاید انگلیسی توی ستون فارسی جا افتاده."
                .into(),
            message_en:
                "Persian text has no Persian letters; an English string may be in the fa column."
                    .into(),
        });
    }
    if is_fa && ascii_digits > 0 {
        checks.push(ShapingCheck {
            code: "SHAPING_FA_DIGITS".into(),
            severity: "warning".into(),
            message_fa: "متن فارسی رقم انگلیسی داره؛ بهتره از رقم‌های فارسی (۰۱۲۳۴۵۶۷۸۹) استفاده بشه.".into(),
            message_en: "Persian text uses ASCII digits; prefer Persian digits (۰۱۲۳۴۵۶۷۸۹).".into(),
        });
    }
    if !is_fa && (persian_digits > 0 || arabic_digits > 0) {
        checks.push(ShapingCheck {
            code: "SHAPING_EN_DIGITS".into(),
            severity: "warning".into(),
            message_fa: "متن انگلیسی رقم فارسی/عربی داره.".into(),
            message_en: "English text contains Persian/Arabic digits.".into(),
        });
    }
    if bidi_controls > 0 {
        checks.push(ShapingCheck {
            code: "SHAPING_BIDI_CONTROLS".into(),
            severity: "warning".into(),
            message_fa: "متن کاراکتر کنترل دوجهته (LRM/RLM/Isolate) داره؛ مطمئن شو جهت متن درست بمونه.".into(),
            message_en: "Text contains bidi control characters (LRM/RLM/isolates); verify direction stays correct.".into(),
        });
    }
    if arabic_chars > 0 && latin_chars > 0 {
        checks.push(ShapingCheck {
            code: "SHAPING_MIXED_RUNS".into(),
            severity: "warning".into(),
            message_fa: "متن فارسی و انگلیسی قاطیه؛ در پیش‌نمایش جهت و ترتیبش رو چک کن.".into(),
            message_en: "Text mixes Persian and Latin runs; check bidi order in the preview."
                .into(),
        });
    }
    let has_error = checks.iter().any(|c| c.severity == "error");
    if !has_error {
        checks.push(ShapingCheck {
            code: "SHAPING_OK".into(),
            severity: "ok".into(),
            message_fa: "حرف‌ها منطقی و آمادهٔ شکل‌گرفتن با فونت وزیرمتن هستن.".into(),
            message_en: "Letters are logical Unicode and ready for Vazirmatn shaping.".into(),
        });
    }
    ShapingReport {
        locale: locale.into(),
        text: text.into(),
        base_direction: base_direction.into(),
        arabic_chars,
        latin_chars,
        digits,
        ok: !has_error,
        checks,
    }
}

fn char_width(c: char) -> f64 {
    if is_arabic_letter(c) || is_persian_digit(c) || is_arabic_digit(c) {
        1.0
    } else if c.is_ascii_uppercase() || c == 'm' || c == 'w' {
        0.68
    } else if c.is_ascii_lowercase() || c.is_ascii_digit() {
        0.55
    } else {
        0.5
    }
}

/// Estimate wrapped text lines inside a fixed box. Uses deterministic
/// character widths (Arabic 1.0, Latin 0.55–0.68) so long translations in a
/// tiny box are flagged before export.
pub fn check_overflow(text: &str, box_spec: &BoxSpec) -> OverflowReport {
    let chars = text.chars().count() as u32;
    let width = box_spec.width_chars.max(1) as f64;
    let max_lines = box_spec.max_lines.max(1);
    let mut lines = 0u32;
    let mut long_word = false;
    let mut overflow_chars = box_spec.max_chars > 0 && chars > box_spec.max_chars;
    for raw_line in text.lines() {
        let mut current = 0.0;
        let mut line_used = 0u32;
        for word in raw_line.split_whitespace() {
            let w: f64 = word.chars().map(char_width).sum();
            if w > width {
                long_word = true;
                overflow_chars = true;
            }
            let space = if line_used > 0 { 0.5 } else { 0.0 };
            if line_used > 0 && current + space + w > width {
                lines += 1;
                current = w;
                line_used = 1;
            } else {
                current += space + w;
                line_used += 1;
            }
        }
        lines += 1;
    }
    if text.is_empty() {
        lines = 0;
    }
    let overflow = lines > max_lines || overflow_chars || long_word;
    let (message_fa, message_en) = if overflow {
        (
            format!(
                "متن در کادر کوچک جا نمی‌شه ({} کاراکتر، حدود {} خط از {} خط).",
                chars, lines, max_lines
            ),
            format!(
                "Text overflows the box ({} chars, about {} lines of {}).",
                chars, lines, max_lines
            ),
        )
    } else {
        (
            format!(
                "متن در کادر جا می‌شه ({} کاراکتر، حدود {} خط).",
                chars, lines
            ),
            format!(
                "Text fits the box ({} chars, about {} lines).",
                chars, lines
            ),
        )
    };
    OverflowReport {
        chars,
        estimated_lines: lines,
        max_lines,
        overflow,
        overflow_chars,
        long_word,
        message_fa,
        message_en,
    }
}

pub fn unreachable_lines(tree: &DialogueTree) -> Vec<String> {
    let mut edges: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for l in &tree.lines {
        let mut nexts = Vec::new();
        if let Some(n) = &l.next_line_id {
            if tree.lines.iter().any(|x| &x.id == n) {
                nexts.push(n.clone());
            }
        }
        for c in &l.choices {
            if let Some(n) = &c.next_line_id {
                if tree.lines.iter().any(|x| &x.id == n) {
                    nexts.push(n.clone());
                }
            }
        }
        edges.insert(l.id.clone(), nexts);
    }
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut stack = vec![tree.start_line_id.clone()];
    if !tree.lines.iter().any(|l| l.id == tree.start_line_id) {
        return tree.lines.iter().map(|l| l.id.clone()).collect();
    }
    while let Some(cur) = stack.pop() {
        if !seen.insert(cur.clone()) {
            continue;
        }
        if let Some(ns) = edges.get(&cur) {
            for n in ns {
                if !seen.contains(n) {
                    stack.push(n.clone());
                }
            }
        }
    }
    tree.lines
        .iter()
        .filter(|l| !seen.contains(&l.id))
        .map(|l| l.id.clone())
        .collect()
}

pub fn dialogue_graph_view(tree: &DialogueTree) -> DialogueGraphView {
    let unreachable: BTreeSet<String> = unreachable_lines(tree).into_iter().collect();
    let mut nodes = Vec::new();
    let mut edges = Vec::new();
    for l in &tree.lines {
        nodes.push(DialogueGraphNode {
            id: l.id.clone(),
            kind: if l.ending {
                "ending".into()
            } else {
                "line".into()
            },
            speaker_fa: l.speaker_fa.clone(),
            speaker_en: l.speaker_en.clone(),
            text_fa: l.text_fa.clone(),
            text_en: l.text_en.clone(),
            portrait_asset_id: l.portrait_asset_id.clone(),
            ending: l.ending,
            start: l.id == tree.start_line_id,
            unreachable: unreachable.contains(&l.id),
            next_line_id: l.next_line_id.clone(),
            choice_ids: l.choices.iter().map(|c| c.id.clone()).collect(),
            conditions: l.conditions.clone(),
            effects: l.effects.clone(),
        });
        if let Some(n) = &l.next_line_id {
            edges.push(DialogueGraphEdge {
                from: l.id.clone(),
                to: n.clone(),
                label_fa: "ادامه".into(),
                label_en: "continue".into(),
                kind: "next".into(),
            });
        }
        for c in &l.choices {
            if let Some(n) = &c.next_line_id {
                edges.push(DialogueGraphEdge {
                    from: l.id.clone(),
                    to: n.clone(),
                    label_fa: c.text_fa.clone(),
                    label_en: c.text_en.clone(),
                    kind: "choice".into(),
                });
            }
        }
    }
    DialogueGraphView {
        tree_id: tree.id.clone(),
        name_fa: tree.name_fa.clone(),
        name_en: tree.name_en.clone(),
        start_line_id: tree.start_line_id.clone(),
        nodes,
        edges,
    }
}

fn loc_issue(
    severity: IssueSeverity,
    code: &str,
    path: String,
    fa: String,
    en: String,
) -> ValidationIssue {
    ValidationIssue {
        severity,
        code: code.into(),
        node_id: None,
        path,
        message_fa: fa,
        message_en: en,
    }
}

/// Localisation validation: missing translations, shaping errors/warnings and
/// overflow guesses for dialogue lines, choices and UI string table rows.
pub fn validate_localisation(project: &Project) -> Vec<ValidationIssue> {
    let mut out = Vec::new();
    let report = missing_translations_report(project);
    for m in &report.missing {
        out.push(loc_issue(
            IssueSeverity::Warning,
            "LOC_MISSING_TRANSLATION",
            format!("localisation.{}", m.key),
            format!("ترجمهٔ «{}» برای زبان {} جا افتاده.", m.key, m.locale),
            format!("Translation for \"{}\" is missing for {}.", m.key, m.locale),
        ));
    }
    let line_box = BoxSpec::default();
    let choice_box = BoxSpec {
        width_chars: DEFAULT_CHOICE_WIDTH_CHARS,
        max_lines: DEFAULT_CHOICE_LINES,
        max_chars: 0,
    };
    let string_box = BoxSpec {
        width_chars: 28,
        max_lines: 2,
        max_chars: 90,
    };
    for (ti, tree) in project.adventure.dialogues.iter().enumerate() {
        for l in &tree.lines {
            let base = format!("adventure.dialogues[{ti}].lines[{}]", l.id);
            for (locale, text) in [("fa", &l.text_fa), ("en", &l.text_en)] {
                if text.trim().is_empty() {
                    continue;
                }
                let shaping = analyze_shaping(text, locale);
                for c in shaping.checks.iter().filter(|c| c.severity == "error") {
                    out.push(loc_issue(
                        IssueSeverity::Error,
                        "LOC_SHAPING_ERROR",
                        format!("{base}.text_{locale}"),
                        c.message_fa.clone(),
                        c.message_en.clone(),
                    ));
                }
                let ov = check_overflow(text, &line_box);
                if ov.overflow {
                    out.push(loc_issue(
                        IssueSeverity::Warning,
                        "LOC_OVERFLOW",
                        format!("{base}.text_{locale}"),
                        format!("{} ({})", ov.message_fa, locale),
                        format!("{} ({})", ov.message_en, locale),
                    ));
                }
            }
            for c in &l.choices {
                for (locale, text) in [("fa", &c.text_fa), ("en", &c.text_en)] {
                    if text.trim().is_empty() {
                        continue;
                    }
                    let ov = check_overflow(text, &choice_box);
                    if ov.overflow {
                        out.push(loc_issue(
                            IssueSeverity::Warning,
                            "LOC_OVERFLOW",
                            format!("{base}.choices[{}].text_{locale}", c.id),
                            format!("{} ({})", ov.message_fa, locale),
                            format!("{} ({})", ov.message_en, locale),
                        ));
                    }
                    let shaping = analyze_shaping(text, locale);
                    for ch in shaping.checks.iter().filter(|ch| ch.severity == "error") {
                        out.push(loc_issue(
                            IssueSeverity::Error,
                            "LOC_SHAPING_ERROR",
                            format!("{base}.choices[{}].text_{locale}", c.id),
                            ch.message_fa.clone(),
                            ch.message_en.clone(),
                        ));
                    }
                }
            }
        }
    }
    for entry in export_translations(project)
        .into_iter()
        .filter(|e| e.source == "strings")
    {
        for (locale, text) in [("fa", &entry.fa), ("en", &entry.en)] {
            if text.trim().is_empty() {
                continue;
            }
            let shaping = analyze_shaping(text, locale);
            for c in shaping.checks.iter().filter(|c| c.severity == "error") {
                out.push(loc_issue(
                    IssueSeverity::Error,
                    "LOC_SHAPING_ERROR",
                    format!("strings.{locale}.{}", entry.key),
                    c.message_fa.clone(),
                    c.message_en.clone(),
                ));
            }
            let ov = check_overflow(text, &string_box);
            if ov.overflow {
                out.push(loc_issue(
                    IssueSeverity::Warning,
                    "LOC_OVERFLOW",
                    format!("strings.{locale}.{}", entry.key),
                    format!("{} ({})", ov.message_fa, locale),
                    format!("{} ({})", ov.message_en, locale),
                ));
            }
        }
    }
    out
}
