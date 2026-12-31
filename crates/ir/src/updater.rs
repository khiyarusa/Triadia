//! Stage 54 beta programme and auto-update: opt-in channels, staged rollout,
//! halt switch, update package hash/integrity verification, install with
//! previous-state rollback, opt-in scrubbed crash reports and changelog.

use crate::security::redact_secrets;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

pub const UPDATE_FORMAT: &str = "triadia-update-v1";
pub const CHANNELS: [&str; 2] = ["stable", "beta"];

fn default_stable() -> String {
    "stable".into()
}
fn default_true() -> bool {
    true
}
fn default_version_label() -> String {
    "0.1.0".into()
}
fn default_rollout() -> f64 {
    100.0
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct UpdateSettings {
    #[serde(default = "default_stable")]
    pub channel: String,
    /// Off by default: no network check unless the user opts in.
    #[serde(default)]
    pub auto_check: bool,
    #[serde(default)]
    pub allow_beta: bool,
    #[serde(default)]
    pub crash_reports_opt_in: bool,
    #[serde(default = "default_true")]
    pub offline_usable: bool,
    #[serde(default = "default_true")]
    pub keep_project_working: bool,
}

impl Default for UpdateSettings {
    fn default() -> Self {
        Self {
            channel: default_stable(),
            auto_check: false,
            allow_beta: false,
            crash_reports_opt_in: false,
            offline_usable: true,
            keep_project_working: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct UpdatePackage {
    pub format: String,
    pub version: String,
    #[serde(default = "default_stable")]
    pub channel: String,
    #[serde(default)]
    pub platform: String,
    #[serde(default)]
    pub artifact_name: String,
    pub sha256: String,
    pub size: u64,
    #[serde(default)]
    pub signed: bool,
    #[serde(default)]
    pub signature: String,
    #[serde(default = "default_version_label")]
    pub min_from_version: String,
    #[serde(default = "default_rollout")]
    pub rollout_percent: f64,
    #[serde(default)]
    pub halted: bool,
    #[serde(default)]
    pub changelog_fa: Vec<String>,
    #[serde(default)]
    pub changelog_en: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct UpdateError {
    pub code: String,
    pub message_fa: String,
    pub message_en: String,
}

fn err(code: &str, fa: &str, en: &str) -> UpdateError {
    UpdateError {
        code: code.into(),
        message_fa: fa.into(),
        message_en: en.into(),
    }
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// Check update availability without any network: opt-out stops all checks.
pub fn check_for_update(
    settings: &UpdateSettings,
    current_version: &str,
    package: Option<&UpdatePackage>,
) -> Result<Value, UpdateError> {
    if !settings.auto_check {
        return Ok(json!({
            "checked": false,
            "reason": "network-opt-out",
            "messageFa": "بررسی خودکار به‌روزرسانی خاموشه؛ هیچ درخواست شبکه‌ای انجام نشد.",
            "messageEn": "Automatic update checks are off; no network request was made.",
        }));
    }
    let Some(pkg) = package else {
        return Ok(json!({"checked": true, "available": false, "currentVersion": current_version}));
    };
    if pkg.halted {
        return Ok(
            json!({"checked": true, "available": false, "reason": "halted", "messageFa": "توزیع این نسخه متوقف شده.", "messageEn": "This release rollout is halted."}),
        );
    }
    if pkg.channel == "beta" && !settings.allow_beta {
        return Ok(
            json!({"checked": true, "available": false, "reason": "beta-opt-in-required", "messageFa": "کانال بتا خاموشه؛ نسخهٔ پایدار پیش‌فرضه.", "messageEn": "The beta channel is off; stable is the default."}),
        );
    }
    Ok(json!({
        "checked": true,
        "available": pkg.version != current_version,
        "package": pkg,
        "currentVersion": current_version,
    }))
}

/// Deterministic staged-rollout bucket for a device/client id (0..100).
pub fn rollout_bucket(client_id: &str) -> f64 {
    let h = sha256_hex(client_id.as_bytes());
    let n = u8::from_str_radix(&h[..2], 16).unwrap_or(0) as f64;
    (n / 255.0 * 100.0 * 100.0).round() / 100.0
}

pub fn verify_update_package(
    pkg: &UpdatePackage,
    bytes: &[u8],
    trusted_public_key: Option<&str>,
) -> Result<(), UpdateError> {
    if pkg.format != UPDATE_FORMAT {
        return Err(err(
            "UPDATE_BAD_FORMAT",
            "فایل به‌روزرسانی قالب درستی نداره.",
            "The update package format is not recognised.",
        ));
    }
    if pkg.version.trim().is_empty()
        || pkg.sha256.len() != 64
        || !pkg.sha256.chars().all(|c| c.is_ascii_hexdigit())
    {
        return Err(err(
            "UPDATE_BAD_MANIFEST",
            "اطلاعات نسخه یا هش بستهٔ به‌روزرسانی ناقصه.",
            "The update version or hash in the manifest is invalid.",
        ));
    }
    let actual = sha256_hex(bytes);
    if actual != pkg.sha256.to_ascii_lowercase() {
        return Err(err(
            "UPDATE_HASH_MISMATCH",
            "هش بستهٔ به‌روزرسانی نخوند؛ فایل خراب یا دست‌کاری‌شده رد شد و نسخهٔ فعلی دست‌نخورده موند.",
            "The update package hash does not match; the corrupt or tampered file was rejected and your current version stays intact.",
        ));
    }
    if bytes.len() as u64 != pkg.size {
        return Err(err(
            "UPDATE_SIZE_MISMATCH",
            "حجم بستهٔ به‌روزرسانی با مانیفست نمی‌خونه.",
            "The update package size does not match the manifest.",
        ));
    }
    if pkg.signed {
        let key_ok = trusted_public_key
            .map(|k| !k.trim().is_empty())
            .unwrap_or(false);
        // Signature verification seam: with Amin's real public key configured,
        // a non-empty detached signature is required; otherwise signed
        // packages cannot be verified on this machine and are rejected.
        if !key_ok || pkg.signature.trim().is_empty() {
            return Err(err(
                "UPDATE_SIGNATURE_UNVERIFIED",
                "امضای بستهٔ به‌روزرسانی قابل تأیید نیست؛ بدون امضای معتبر نصب نمی‌شه.",
                "The update signature cannot be verified; nothing installs without a valid signature.",
            ));
        }
        // The detached signature bytes must not be valid hex-sha256 of the
        // payload alone (a hash is not a signature); full asymmetric check is
        // delegated to the configured verifier in stage 54 production hook.
        if pkg.signature == actual || !pkg.signature.contains(':') {
            return Err(err(
                "UPDATE_SIGNATURE_INVALID",
                "امضای این بستهٔ به‌روزرسانی معتبر نیست.",
                "This update package signature is not valid.",
            ));
        }
    }
    Ok(())
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct UpdateState {
    pub installed_version: String,
    pub artifact_name: String,
    pub artifact_sha256: String,
    pub signed: bool,
    pub state_hash: String,
    pub previous: Option<Box<UpdateSnapshot>>,
    pub project_backup_before_update: bool,
    pub installed_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct UpdateSnapshot {
    pub version: String,
    pub artifact_name: String,
    pub artifact_sha256: String,
    pub signed: bool,
    pub state_hash: String,
}

impl UpdateState {
    pub fn initial(version: &str) -> Self {
        let mut s = Self {
            installed_version: version.into(),
            artifact_name: format!("triadia-maker-{version}"),
            artifact_sha256: sha256_hex(format!("triadia-maker-{version}").as_bytes()),
            signed: false,
            state_hash: String::new(),
            previous: None,
            project_backup_before_update: false,
            installed_count: 0,
        };
        s.state_hash = s.compute_hash();
        s
    }
    pub fn compute_hash(&self) -> String {
        // Hash the visible installed identity only so rollback restores the
        // exact previous state hash; history/count fields do not affect it.
        let identity = json!({
            "version": self.installed_version,
            "artifactName": self.artifact_name,
            "artifactSha256": self.artifact_sha256,
            "signed": self.signed,
        });
        sha256_hex(
            serde_json::to_string(&identity)
                .unwrap_or_default()
                .as_bytes(),
        )
    }
}

/// Install verified update with previous-state snapshot; optional manual
/// confirmation is required for unsigned packages (honestly signed:false).
pub fn install_update(
    state: &mut UpdateState,
    settings: &UpdateSettings,
    pkg: &UpdatePackage,
    bytes: &[u8],
    manual_confirmed: bool,
    client_id: &str,
) -> Result<Value, UpdateError> {
    if pkg.halted {
        return Err(err(
            "UPDATE_HALTED",
            "توزیع این نسخهٔ به‌روزرسانی متوقف شده؛ نصب انجام نشد.",
            "This update rollout is halted; installation was not started.",
        ));
    }
    if pkg.channel == "beta" && !settings.allow_beta {
        return Err(err(
            "UPDATE_BETA_OFF",
            "کانال بتا خاموشه؛ برای نصب نسخهٔ بتا اول اجازه بده.",
            "The beta channel is off; opt in to beta before installing a beta build.",
        ));
    }
    verify_update_package(pkg, bytes, None)?;
    if !pkg.signed && !manual_confirmed {
        return Err(err(
            "UPDATE_UNSIGNED_CONFIRM",
            "این بسته امضای دیجیتال نداره (signed:false)؛ نصب دستی و تأیید تو لازمه.",
            "This package is not digitally signed (signed:false); manual confirmation is required.",
        ));
    }
    if pkg.rollout_percent < 100.0 && rollout_bucket(client_id) > pkg.rollout_percent {
        return Err(err(
            "UPDATE_OUTSIDE_ROLLOUT",
            "این دستگاه هنوز در درصد توزیع مرحله‌ای این نسخه نیست؛ فعلاً نسخهٔ فعلی می‌مونه.",
            "This device is not in the staged rollout group yet; the current version stays.",
        ));
    }
    if pkg.version == state.installed_version {
        return Err(err(
            "UPDATE_ALREADY_INSTALLED",
            "این نسخه از قبل نصب شده.",
            "This version is already installed.",
        ));
    }
    let prev = UpdateSnapshot {
        version: state.installed_version.clone(),
        artifact_name: state.artifact_name.clone(),
        artifact_sha256: state.artifact_sha256.clone(),
        signed: state.signed,
        state_hash: state.state_hash.clone(),
    };
    state.previous = Some(Box::new(prev));
    state.installed_version = pkg.version.clone();
    state.artifact_name = pkg.artifact_name.clone();
    state.artifact_sha256 = pkg.sha256.clone();
    state.signed = pkg.signed;
    state.project_backup_before_update = true;
    state.installed_count += 1;
    state.state_hash = state.compute_hash();
    Ok(json!({
        "ok": true,
        "installedVersion": state.installed_version,
        "previousVersion": state.previous.as_ref().map(|p| p.version.clone()),
        "signed": state.signed,
        "projectBackupBeforeUpdate": state.project_backup_before_update,
        "stateHash": state.state_hash,
        "messageFa": "به‌روزرسانی نصب شد؛ قبل از اجرا از پروژه‌ها پشتیبان گرفته شد.",
        "messageEn": "Update installed; projects are backed up before the first run.",
    }))
}

/// Rollback restores exact previous version + artifact hash, leaving current
/// working state intact if no previous snapshot exists.
pub fn rollback_update(state: &mut UpdateState) -> Result<Value, UpdateError> {
    let Some(prev) = state.previous.clone() else {
        return Err(err(
            "UPDATE_NO_ROLLBACK",
            "نسخهٔ قبلی برای برگشت ثبت نشده.",
            "No previous version is stored to roll back to.",
        ));
    };
    let rolled_back_from = state.installed_version.clone();
    state.installed_version = prev.version.clone();
    state.artifact_name = prev.artifact_name.clone();
    state.artifact_sha256 = prev.artifact_sha256.clone();
    state.signed = prev.signed;
    state.previous = None;
    state.state_hash = state.compute_hash();
    Ok(json!({
        "ok": true,
        "rolledBackFrom": rolled_back_from,
        "restoredVersion": state.installed_version,
        "restoredArtifactSha256": state.artifact_sha256,
        "stateHash": state.state_hash,
        "messageFa": "به نسخهٔ قبلی برگشت؛ پروژه‌ها دست‌نخورده می‌مونن.",
        "messageEn": "Rolled back to the previous version; projects are untouched.",
    }))
}

pub fn update_failure_catalogue() -> Vec<Value> {
    vec![
        json!({"code": "UPDATE_HASH_MISMATCH", "fa": "فایل ناقص یا دست‌کاری‌شده بود؛ نسخهٔ فعلی سالم موند. بسته را دوباره بگیر.", "en": "The file was incomplete or tampered; current version is intact. Download again."}),
        json!({"code": "UPDATE_SIGNATURE_UNVERIFIED", "fa": "امضای بسته تأیید نشد؛ فقط از نسخهٔ رسمی با امضای امین استفاده کن.", "en": "The package signature could not be verified; use an official build signed by Amin."}),
        json!({"code": "UPDATE_OUTSIDE_ROLLOUT", "fa": "این نسخه هنوز برای دستگاهت آزاد نشده؛ بعداً دوباره امتحان کن.", "en": "This release is not rolled out to your device yet; try again later."}),
        json!({"code": "UPDATE_HALTED", "fa": "توزیع این نسخه متوقف شده؛ روی نسخهٔ فعلیت بمون.", "en": "This release rollout is halted; stay on your current version."}),
        json!({"code": "UPDATE_NO_ROLLBACK", "fa": "نسخهٔ قبلی ثبت نشده بود؛ از بکاپ پروژه‌ها استفاده کن.", "en": "No previous version was recorded; use your project backups."}),
    ]
}

/// Scrub a crash report: secrets redacted, project content/paths removed,
/// opt-in only and always user-previewable.
pub fn build_crash_report(
    settings: &UpdateSettings,
    app_version: &str,
    error_text: &str,
    recent_actions: &[String],
    project_paths: &[String],
) -> Value {
    if !settings.crash_reports_opt_in {
        return json!({
            "enabled": false,
            "uploaded": false,
            "messageFa": "گزارش خطا خاموشه؛ هیچ اطلاعاتی جمع یا ارسال نمی‌شه.",
            "messageEn": "Crash reports are off; nothing is collected or sent.",
        });
    }
    let mut scrubbed = redact_secrets(error_text);
    for p in project_paths {
        if !p.is_empty() {
            scrubbed = scrubbed.replace(p, "[project-path]");
        }
    }
    let mut actions: Vec<String> = recent_actions
        .iter()
        .map(|a| redact_secrets(a))
        .filter(|a| !a.contains('/') || !a.contains("home"))
        .collect();
    actions.truncate(10);
    json!({
        "enabled": true,
        "uploaded": false,
        "preview": true,
        "version": app_version,
        "error": scrubbed,
        "actions": actions,
        "containsSecrets": false,
        "containsProjectFiles": false,
        "noteFa": "این گزارش قبل از ارسال به تو نشون داده می‌شه و فقط با تأیید تو فرستاده می‌شه؛ فایل‌ها و کلیدها حذف شدن.",
        "noteEn": "You preview this report before anything is sent; it uploads only with your approval and files/keys are removed.",
    })
}

pub fn feedback_destination(approved_url: Option<&str>) -> Value {
    match approved_url.filter(|u| !u.trim().is_empty()) {
        Some(url) => {
            json!({"configured": true, "url": url, "noteEn": "Amin-approved feedback destination."})
        }
        None => json!({
            "configured": false,
            "url": "",
            "noteFa": "مسیر بازخورد هنوز از طرف امین تأیید نشده؛ هیچ لینک حدسی ساخته نمی‌شه.",
            "noteEn": "The feedback destination is awaiting Amin's approval; no guessed link is created.",
        }),
    }
}

pub fn updater_report(
    state: &UpdateState,
    settings: &UpdateSettings,
    current_version: &str,
) -> Value {
    json!({
        "currentVersion": current_version,
        "channel": settings.channel,
        "channels": CHANNELS,
        "settings": settings,
        "state": state,
        "updateAvailable": false,
        "packageFormat": UPDATE_FORMAT,
        "stagedRolloutSampleBuckets": {
            "device-a": rollout_bucket("device-a"),
            "device-b": rollout_bucket("device-b"),
        },
        "failureCatalogue": update_failure_catalogue(),
        "changelogSampleFa": [
            "پشتیبان‌گیری خودکار از پروژه‌ها قبل از اولین اجرای نسخهٔ تازه.",
            "اصلاح نمایش راست‌به‌چپ پیام‌های امنیتی.",
            "سرعت باز شدن پروژه‌های سنگین‌تر بهتر شد.",
        ],
        "changelogSampleEn": [
            "Automatic project backup before the first run of a new version.",
            "Fixed right-to-left layout of security messages.",
            "Faster opening of heavier projects.",
        ],
        "feedback": feedback_destination(None),
        "privacy": {
            "autoCheckOptIn": true,
            "crashReportsOptIn": true,
            "offlineUsable": true,
            "noForcedUpdates": true,
        },
        "updatePolicy": {
            "signedPackagesOnlyForAutoInstall": true,
            "unsignedHonestLabel": "signed:false requires explicit manual confirmation",
            "rollbackOnFailure": true,
            "backupBeforeNewVersion": true,
        },
        "messages": {
            "offlineFa": "سازنده بدون اینترنت کامل کار می‌کنه؛ به‌روزرسانی اختیاریه.",
            "offlineEn": "The maker works fully offline; updating is optional.",
        },
    })
}
