//! Stage 53 creator corner, automatic credits and licence reports: generated
//! from project asset records + pinned tool notices; fa/en + RTL HTML credits
//! screen for exported games; obligations surfaced before export.

use crate::types::Project;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub const CREATOR_NAME: &str = "Amin";
pub const PRODUCT_NAME: &str = "Triadia";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CreditAsset {
    pub id: String,
    pub kind: String,
    pub source: String,
    pub licence: String,
    pub sha256: String,
    pub author: String,
    pub attribution_required: bool,
    pub obligation_fa: String,
    pub obligation_en: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ToolNotice {
    pub name: String,
    pub version: String,
    pub licence: String,
    pub url: String,
    pub role_fa: String,
    pub role_en: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CreditsReport {
    pub project_id: String,
    pub title_fa: String,
    pub title_en: String,
    pub creator: String,
    pub assets: Vec<CreditAsset>,
    pub tools: Vec<ToolNotice>,
    pub obligations_fa: Vec<String>,
    pub obligations_en: Vec<String>,
    pub missing_licence: Vec<String>,
    pub ok: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CreditsError {
    pub code: String,
    pub message_fa: String,
    pub message_en: String,
}

pub fn creator_corner() -> Value {
    json!({
        "name": CREATOR_NAME,
        "product": PRODUCT_NAME,
        "tentativeName": true,
        "bioFa": "آمین این بازی‌ساز سه‌بعدی رو می‌سازه تا روی سیستم‌های ضعیف هم سبک بمونه و از روز اول فارسی و انگلیسی رو درست پشتیبانی کنه.",
        "bioEn": "Amin is building this 3D game maker to stay light on weak computers and support Persian and English properly from day one.",
        "links": [],
        "linksNoteFa": "لینک‌ها فقط بعد از تأیید آمین اضافه می‌شن؛ هیچ لینک حدسی اینجا نیست.",
        "linksNoteEn": "Links are added only after Amin approves them; no guessed links appear here.",
        "noInventedBio": true,
    })
}

pub fn tool_notices() -> Vec<ToolNotice> {
    let t = |name: &str, ver: &str, lic: &str, url: &str, fa: &str, en: &str| ToolNotice {
        name: name.into(),
        version: ver.into(),
        licence: lic.into(),
        url: url.into(),
        role_fa: fa.into(),
        role_en: en.into(),
    };
    vec![
        t(
            "Godot Engine",
            "4.8-stable",
            "MIT",
            "https://godotengine.org/license",
            "موتور اجرای بازی و خروجی",
            "Game runtime, Play and export engine",
        ),
        t(
            "Three.js",
            "0.188.0",
            "MIT",
            "https://github.com/mrdoob/three.js/blob/r188/LICENSE",
            "پیش‌نمایش سه‌بعدی در سازنده",
            "3D editing preview",
        ),
        t(
            "Vazirmatn",
            "33.003",
            "OFL-1.1",
            "https://github.com/rastikerdar/vazirmatn/blob/master/OFL.txt",
            "فونت فارسی رابط و بازی",
            "Persian UI and game font",
        ),
        t(
            "Svelte",
            "5.63.0",
            "MIT",
            "https://github.com/sveltejs/svelte/blob/main/LICENSE.md",
            "رابط کاربری",
            "Maker UI framework",
        ),
        t(
            "Rust workspace crates",
            "locked",
            "MIT / Apache-2.0 / BSD / ISC / MPL-2.0 (see LICENSES.md)",
            "SOURCES.md",
            "هستهٔ سنگین و ابزارها",
            "Heavy core and tools",
        ),
    ]
}

fn attribution_required(licence: &str) -> bool {
    let l = licence.to_ascii_uppercase();
    l.contains("CC-BY")
        || l.contains("CC BY")
        || l.starts_with("CC-BY")
        || l.contains("ATTRIBUTION")
}

/// Build credits + licence report for a project; catches missing/unknown
/// licence/source/hash records explicitly for pre-export obligations UI.
pub fn build_credits_report(project: &Project) -> CreditsReport {
    let mut assets = Vec::new();
    let mut obligations_fa = Vec::new();
    let mut obligations_en = Vec::new();
    let mut missing = Vec::new();
    for a in &project.assets {
        let licence = if a.licence.trim().is_empty()
            || a.licence.eq_ignore_ascii_case("unknown")
            || a.licence.eq_ignore_ascii_case("NOASSERTION")
        {
            missing.push(format!("{}: licence missing/unknown", a.id));
            "UNKNOWN".to_string()
        } else {
            a.licence.clone()
        };
        if a.source_url.trim().is_empty() {
            missing.push(format!("{}: source missing", a.id));
        }
        if a.hash.trim().len() < 16 {
            missing.push(format!("{}: hash missing/short", a.id));
        }
        let attr = attribution_required(&licence);
        let obl_fa = if attr {
            format!(
                "برای «{}» ({}) باید نام پدیدآور «{}» و مجوز {} ذکر بشه.",
                a.id,
                a.kind_label_fa(),
                a.author,
                licence
            )
        } else {
            String::new()
        };
        let obl_en = if attr {
            format!(
                "For \"{}\" ({}) credit author \"{}\" and licence {}.",
                a.id,
                a.kind_label_en(),
                a.author,
                licence
            )
        } else {
            String::new()
        };
        if attr {
            obligations_fa.push(obl_fa.clone());
            obligations_en.push(obl_en.clone());
        }
        assets.push(CreditAsset {
            id: a.id.clone(),
            kind: format!("{:?}", a.kind).to_lowercase(),
            source: a.source_url.clone(),
            licence,
            sha256: a.hash.clone(),
            author: a.author.clone(),
            attribution_required: attr,
            obligation_fa: obl_fa,
            obligation_en: obl_en,
        });
    }
    let ok = missing.is_empty();
    CreditsReport {
        project_id: project.id.clone(),
        title_fa: project.name_fa.clone(),
        title_en: project.name_en.clone(),
        creator: project
            .meta
            .creator_corner
            .get("name")
            .cloned()
            .unwrap_or_else(|| CREATOR_NAME.into()),
        assets,
        tools: tool_notices(),
        obligations_fa,
        obligations_en,
        missing_licence: missing,
        ok,
    }
}

fn kind_label(kind: crate::types::AssetKind) -> (&'static str, &'static str) {
    use crate::types::AssetKind::*;
    match kind {
        Model => ("مدل سه‌بعدی", "3D model"),
        Texture => ("بافت", "texture"),
        Material => ("متریال", "material"),
        Rig => ("ریگ", "rig"),
        Animation => ("انیمیشن", "animation"),
        Audio => ("صدا", "audio"),
        Font => ("فونت", "font"),
    }
}

trait AssetKindLabelExt {
    fn kind_label_fa(&self) -> &'static str;
    fn kind_label_en(&self) -> &'static str;
}
impl AssetKindLabelExt for crate::types::AssetRef {
    fn kind_label_fa(&self) -> &'static str {
        kind_label(self.kind).0
    }
    fn kind_label_en(&self) -> &'static str {
        kind_label(self.kind).1
    }
}

pub fn validate_credits(project: &Project) -> Result<(), CreditsError> {
    let r = build_credits_report(project);
    if r.ok {
        Ok(())
    } else {
        Err(CreditsError {
            code: "CREDITS_MISSING_LICENCE".into(),
            message_fa: format!(
                "برای خروجی گرفتن، منبع/مجوز/هش همهٔ دارایی‌ها لازمه: {}",
                r.missing_licence.join(" · ")
            ),
            message_en: format!(
                "Before exporting, every asset needs a source, licence and hash: {}",
                r.missing_licence.join(" · ")
            ),
        })
    }
}

pub fn credits_text(report: &CreditsReport, fa: bool) -> String {
    let mut out = String::new();
    if fa {
        out.push_str(&format!(
            "{} — {} {}\n",
            report.title_fa,
            PRODUCT_NAME,
            if report.title_fa.contains("Triadia") {
                ""
            } else {
                "(نام موقت)"
            }
        ));
        out.push_str(&format!(
            "سازنده: {}\n\nاعتبارنامهٔ دارایی‌ها:\n",
            report.creator
        ));
        if report.assets.is_empty() {
            out.push_str("  (دارایی خارجی ندارد — همه‌چیز رویه‌ای است)\n");
        }
        for a in &report.assets {
            out.push_str(&format!(
                "  - {} [{}] منبع: {} · مجوز: {} · هش: {}\n",
                a.id, a.kind, a.source, a.licence, a.sha256
            ));
            if a.attribution_required {
                out.push_str(&format!("    تعهد: {}\n", a.obligation_fa));
            }
        }
        out.push_str("\nابزارها:\n");
        for t in &report.tools {
            out.push_str(&format!(
                "  - {} {} ({}) — {}\n",
                t.name, t.version, t.licence, t.role_fa
            ));
        }
    } else {
        out.push_str(&format!(
            "{} — {} {}\n",
            report.title_en,
            PRODUCT_NAME,
            if report.title_en.contains("Triadia") {
                ""
            } else {
                "(tentative name)"
            }
        ));
        out.push_str(&format!("Creator: {}\n\nAsset credits:\n", report.creator));
        if report.assets.is_empty() {
            out.push_str("  (no third-party assets — everything is procedural)\n");
        }
        for a in &report.assets {
            out.push_str(&format!(
                "  - {} [{}] source: {} · licence: {} · hash: {}\n",
                a.id, a.kind, a.source, a.licence, a.sha256
            ));
            if a.attribution_required {
                out.push_str(&format!("    obligation: {}\n", a.obligation_en));
            }
        }
        out.push_str("\nTools:\n");
        for t in &report.tools {
            out.push_str(&format!(
                "  - {} {} ({}) — {}\n",
                t.name, t.version, t.licence, t.role_en
            ));
        }
    }
    out
}

pub fn credits_html(report: &CreditsReport) -> String {
    let esc = |s: &str| {
        s.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
    };
    let mut out = String::new();
    out.push_str(
        "<!doctype html><html lang=\"fa\" dir=\"rtl\"><head><meta charset=\"utf-8\"><title>",
    );
    out.push_str(&esc(&report.title_en));
    out.push_str(" — Credits</title><style>body{margin:0;font-family:Vazirmatn,Tahoma,system-ui,sans-serif;background:#0d1117;color:#eef2f8;line-height:1.7}.wrap{max-width:860px;margin:0 auto;padding:32px 22px}.card{background:#161c26;border:1px solid #2a3344;border-radius:12px;padding:20px;margin-bottom:14px}h1{margin:0 0 4px;font-size:24px}h2{font-size:16px;margin:0 0 8px}.row{padding:6px 0;border-bottom:1px solid #232c3b}.muted{color:#98a4b8;font-size:13px}.badge{display:inline-block;border:1px solid #3a7bd5;border-radius:99px;padding:1px 9px;font-size:12px}.en{direction:ltr;text-align:left}[dir=rtl] .en{direction:ltr;text-align:right}</style></head><body><div class=\"wrap\" data-credits-screen>");
    // Persian card
    out.push_str("<section class=\"card\" dir=\"rtl\" lang=\"fa\" data-credits-fa><span class=\"badge\">فارسی · RTL</span><h1>");
    out.push_str(&esc(&report.title_fa));
    out.push_str("</h1><p class=\"muted\">ساخته‌شده با Triadia (نام موقت) · سازنده: ");
    out.push_str(&esc(&report.creator));
    out.push_str("</p><h2>اعتبارنامه‌ها</h2>");
    if report.assets.is_empty() {
        out.push_str("<p class=\"muted\">دارایی خارجی ندارد؛ همه‌چیز رویه‌ای است.</p>");
    }
    for a in &report.assets {
        out.push_str(&format!(
            "<div class=\"row\">{} · منبع: {} · مجوز: {} · هش: {}</div>",
            esc(&a.id),
            esc(&a.source),
            esc(&a.licence),
            esc(a.sha256.get(..16).unwrap_or(&a.sha256))
        ));
        if a.attribution_required {
            out.push_str(&format!(
                "<div class=\"muted\">{}</div>",
                esc(&a.obligation_fa)
            ));
        }
    }
    out.push_str("<h2>ابزارها</h2>");
    for t in &report.tools {
        out.push_str(&format!(
            "<div class=\"row\">{} {} · {}</div>",
            esc(&t.name),
            esc(&t.version),
            esc(&t.licence)
        ));
    }
    out.push_str("</section>");
    // English card
    out.push_str("<section class=\"card\" dir=\"ltr\" lang=\"en\" data-credits-en><span class=\"badge\">English · LTR</span><h1>");
    out.push_str(&esc(&report.title_en));
    out.push_str("</h1><p class=\"muted\">Made with Triadia (tentative name) · Creator: ");
    out.push_str(&esc(&report.creator));
    out.push_str("</p><h2>Credits</h2>");
    if report.assets.is_empty() {
        out.push_str("<p class=\"muted\">No third-party assets; everything is procedural.</p>");
    }
    for a in &report.assets {
        out.push_str(&format!(
            "<div class=\"row\">{} · source: {} · licence: {} · hash: {}</div>",
            esc(&a.id),
            esc(&a.source),
            esc(&a.licence),
            esc(a.sha256.get(..16).unwrap_or(&a.sha256))
        ));
        if a.attribution_required {
            out.push_str(&format!(
                "<div class=\"muted\">{}</div>",
                esc(&a.obligation_en)
            ));
        }
    }
    out.push_str("<h2>Tools</h2>");
    for t in &report.tools {
        out.push_str(&format!(
            "<div class=\"row\">{} {} · {}</div>",
            esc(&t.name),
            esc(&t.version),
            esc(&t.licence)
        ));
    }
    out.push_str("</section></div></body></html>\n");
    out
}

pub fn credits_report_json(report: &CreditsReport) -> Value {
    serde_json::to_value(report).unwrap_or(Value::Null)
}

/// Diff two reports by asset id: additions/removals exact, tools fixed.
pub fn credits_diff(old: &CreditsReport, new: &CreditsReport) -> Value {
    let old_ids: std::collections::BTreeSet<&str> =
        old.assets.iter().map(|a| a.id.as_str()).collect();
    let new_ids: std::collections::BTreeSet<&str> =
        new.assets.iter().map(|a| a.id.as_str()).collect();
    let added: Vec<&str> = new_ids.difference(&old_ids).copied().collect();
    let removed: Vec<&str> = old_ids.difference(&new_ids).copied().collect();
    let changed: Vec<&str> = new
        .assets
        .iter()
        .filter(|a| old.assets.iter().any(|o| o.id == a.id && o != *a))
        .map(|a| a.id.as_str())
        .collect();
    json!({"added": added, "removed": removed, "changed": changed})
}

pub fn third_party_notices() -> String {
    let mut out = String::new();
    out.push_str("Triadia (tentative name) — third-party notices\n==============================================\n\n");
    out.push_str("Creator corner: Amin. Product name is tentative, no suffix.\n\n");
    for t in tool_notices() {
        out.push_str(&format!(
            "{} {} — {}\n  {}\n  {}\n\n",
            t.name, t.version, t.licence, t.url, t.role_en
        ));
    }
    out.push_str("Full pinned versions/hashes: SOURCES.md, docs/pins.json, LICENSES.md.\n");
    out
}
