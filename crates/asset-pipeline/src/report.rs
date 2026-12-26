use crate::budget::budget_issues;
use crate::store::ProvenanceRecord;
use ir::types::Project;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ReportAssetLine {
    pub asset_id: String,
    pub name: String,
    pub kind: String,
    pub source: String,
    pub source_url: String,
    pub author: String,
    pub licence: String,
    pub licence_url: String,
    pub licence_evidence: String,
    pub retrieved_at: String,
    pub sha256: String,
    pub size_bytes: u64,
    pub triangles: u64,
    pub optimized_variants: Vec<String>,
    pub attribution: String,
    pub verification: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LicenceReport {
    pub product: String,
    pub project_name_fa: String,
    pub project_name_en: String,
    pub ir_version: u32,
    pub engine: String,
    pub fonts: String,
    pub assets: Vec<ReportAssetLine>,
    pub warnings: Vec<String>,
    pub blocked: bool,
}

pub fn build_licence_report(
    project: &Project,
    records: &BTreeMap<String, ProvenanceRecord>,
) -> LicenceReport {
    let mut assets = Vec::new();
    let mut warnings = Vec::new();
    let mut blocked = false;
    for asset in &project.assets {
        let rec = records.get(&asset.id);
        if rec.is_none() {
            blocked = true;
            warnings.push(format!(
                "missing provenance record: {} ({})",
                asset.id, asset.original_name
            ));
        }
        if asset.licence.trim().is_empty() || asset.source_url.trim().is_empty() {
            blocked = true;
            warnings.push(format!("missing licence/source: {}", asset.id));
        }
        if let Some(line) = rec {
            if line.verification != "verified" {
                blocked = true;
                warnings.push(format!(
                    "sat verification={} for {}",
                    line.verification, asset.id
                ));
            }
            assets.push(ReportAssetLine {
                asset_id: asset.id.clone(),
                name: line.display_name.clone(),
                kind: line.kind.clone(),
                source: line.source.clone(),
                source_url: line.source_url.clone(),
                author: line.author.clone(),
                licence: line.licence.clone(),
                licence_url: line.licence_url.clone(),
                licence_evidence: line.licence_evidence.clone(),
                retrieved_at: line.retrieved_at.clone(),
                sha256: asset.hash.clone(),
                size_bytes: line.size_bytes,
                triangles: line.triangles,
                optimized_variants: line.optimized_variants.clone(),
                attribution: line.attribution_text(),
                verification: line.verification.clone(),
            });
        } else {
            assets.push(ReportAssetLine {
                asset_id: asset.id.clone(),
                name: asset.original_name.clone(),
                kind: format!("{:?}", asset.kind).to_ascii_lowercase(),
                source: "unknown".into(),
                source_url: asset.source_url.clone(),
                author: asset.author.clone(),
                licence: asset.licence.clone(),
                licence_url: asset.licence_url.clone(),
                licence_evidence: String::new(),
                retrieved_at: asset.retrieved_at.clone(),
                sha256: asset.hash.clone(),
                size_bytes: 0,
                triangles: 0,
                optimized_variants: asset.optimized_variants.clone(),
                attribution: "none required".into(),
                verification: "missing".into(),
            });
        }
    }
    for issue in budget_issues(project, records, "balanced") {
        warnings.push(format!("{}: {}", issue.code, issue.message_en));
    }
    LicenceReport {
        product: ir::PRODUCT_NAME.to_string(),
        project_name_fa: project.name_fa.clone(),
        project_name_en: project.name_en.clone(),
        ir_version: project.ir_version,
        engine: "Godot Engine 4.8-stable — MIT licence (engine, Play and export runtime)".into(),
        fonts: "Vazirmatn v33.003 — SIL Open Font License 1.1 (bundled fa/en font)".into(),
        assets,
        warnings,
        blocked,
    }
}

/// Deterministic plain-text licence report shipped beside every export.
pub fn licence_report_text(report: &LicenceReport) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "{} — Licence and provenance report\n",
        report.product
    ));
    out.push_str(&format!(
        "Project: {} / {}\nIR version: {}\n",
        report.project_name_en, report.project_name_fa, report.ir_version
    ));
    out.push_str(&format!("Engine: {}\n", report.engine));
    out.push_str(&format!("Fonts: {}\n", report.fonts));
    out.push_str(&format!("Assets: {}\n\n", report.assets.len()));
    for (i, a) in report.assets.iter().enumerate() {
        out.push_str(&format!("{}. {} ({})\n", i + 1, a.name, a.asset_id));
        out.push_str(&format!("   kind: {}\n", a.kind));
        out.push_str(&format!("   source: {}\n", a.source));
        out.push_str(&format!("   source URL: {}\n", a.source_url));
        out.push_str(&format!("   author: {}\n", a.author));
        out.push_str(&format!("   licence: {}\n", a.licence));
        out.push_str(&format!("   licence URL: {}\n", a.licence_url));
        out.push_str(&format!("   licence evidence: {}\n", a.licence_evidence));
        out.push_str(&format!("   downloaded/imported: {}\n", a.retrieved_at));
        out.push_str(&format!("   SHA-256: {}\n", a.sha256));
        out.push_str(&format!("   size: {} bytes\n", a.size_bytes));
        out.push_str(&format!("   triangles: {}\n", a.triangles));
        if !a.optimized_variants.is_empty() {
            out.push_str(&format!(
                "   optimized variants: {}\n",
                a.optimized_variants.join(", ")
            ));
        }
        out.push_str(&format!("   attribution: {}\n", a.attribution));
        out.push_str(&format!("   verification: {}\n\n", a.verification));
    }
    if report.warnings.is_empty() {
        out.push_str("Warnings: none\n");
    } else {
        out.push_str("Warnings:\n");
        for w in &report.warnings {
            out.push_str(&format!("- {w}\n"));
        }
    }
    out.push_str(&format!(
        "\nExport gate: {}\n",
        if report.blocked {
            "BLOCKED — fix the assets above before shipping"
        } else {
            "clear"
        }
    ));
    out
}

pub fn licence_report_json(report: &LicenceReport) -> String {
    serde_json::to_string_pretty(report).unwrap_or_else(|_| "{}".into())
}
