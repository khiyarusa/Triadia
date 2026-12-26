//! Licence policy for installed assets. Unknown or restrictive licences are
//! blocked by default; CC0 is preferred; permissive attribution licences are
//! allowed but flagged in the export report and validation warnings.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LicenceVerdict {
    /// CC0 / public-domain dedication — preferred, no attribution required.
    Cc0,
    /// CC BY / MIT / Apache / BSD / OFL — allowed with attribution recorded.
    Attribution,
    /// User-supplied file with rights asserted by the user.
    UserSupplied,
    /// Unknown, non-commercial, no-derivatives, share-alike or vague wording.
    Blocked,
}

pub fn classify_licence(raw: &str) -> LicenceVerdict {
    let lic = raw.trim().to_ascii_lowercase();
    if lic.is_empty() {
        return LicenceVerdict::Blocked;
    }
    let compact = lic.replace(['_', '-'], " ");
    let blocked_markers = [
        "unknown",
        "unlicensed",
        "all rights reserved",
        "non commercial",
        "noncommercial",
        "no derivatives",
        "noderivatives",
        "share alike",
        "sharealike",
        "personal use",
        "editorial",
        "cc by nc",
        "cc by nd",
        "cc by sa",
        "gpl",
        "proprietary",
        "watermark",
    ];
    if blocked_markers.iter().any(|m| compact.contains(m)) {
        return LicenceVerdict::Blocked;
    }
    if compact.contains("cc0") || compact.contains("public domain") || compact == "pd" {
        return LicenceVerdict::Cc0;
    }
    if compact.contains("user supplied")
        || compact.contains("user-supplied")
        || compact.contains("rights asserted")
        || compact.contains("procedural")
    {
        return LicenceVerdict::UserSupplied;
    }
    if compact.contains("cc by")
        || compact.contains("mit")
        || compact.contains("apache")
        || compact.contains("bsd")
        || compact.contains("ofl")
        || compact.contains("open font")
    {
        return LicenceVerdict::Attribution;
    }
    LicenceVerdict::Blocked
}

pub fn is_blocked_licence(raw: &str) -> bool {
    classify_licence(raw) == LicenceVerdict::Blocked
}
