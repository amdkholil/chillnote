//! Release version parsing and comparison for update checks.

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
}

/// Parse a stable release tag such as `v0.1.0` (a leading `v` is optional).
/// Pre-release suffixes and malformed tags are rejected.
pub fn parse_version(tag: &str) -> Option<Version> {
    let tag = tag.trim();
    let digits = tag
        .strip_prefix('v')
        .or_else(|| tag.strip_prefix('V'))
        .unwrap_or(tag);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
        return None;
    }
    let mut parts = digits.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next()?.parse::<u64>().ok()?;
    let patch = parts.next()?.parse::<u64>().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some(Version {
        major,
        minor,
        patch,
    })
}

pub const RELEASES_URL: &str = "https://api.github.com/repos/amdkholil/chillnote/releases/latest";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpdateStatus {
    Idle,
    Checking,
    UpToDate,
    Available { version: String, url: String },
    Failed,
}

#[derive(serde::Deserialize)]
struct ReleaseResponse {
    tag_name: String,
    html_url: String,
    prerelease: bool,
    draft: bool,
}

/// Interpret a GitHub Releases API payload against the running version.
/// Only stable, HTTPS-linked releases with a parseable tag count.
pub fn parse_release_response(json: &str, current: &str) -> UpdateStatus {
    let release: ReleaseResponse = match serde_json::from_str(json) {
        Ok(r) => r,
        Err(_) => return UpdateStatus::Failed,
    };
    if release.prerelease || release.draft {
        return UpdateStatus::UpToDate;
    }
    if !release.html_url.starts_with("https://") {
        return UpdateStatus::Failed;
    }
    let (Some(latest), Some(current)) = (parse_version(&release.tag_name), parse_version(current))
    else {
        return UpdateStatus::Failed;
    };
    if latest > current {
        UpdateStatus::Available {
            version: release.tag_name,
            url: release.html_url,
        }
    } else {
        UpdateStatus::UpToDate
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_stable_tags() {
        assert_eq!(
            parse_version("v0.1.0"),
            Some(Version {
                major: 0,
                minor: 1,
                patch: 0
            })
        );
        assert_eq!(
            parse_version("1.2.3"),
            Some(Version {
                major: 1,
                minor: 2,
                patch: 3
            })
        );
        assert_eq!(
            parse_version(" v10.20.30 "),
            Some(Version {
                major: 10,
                minor: 20,
                patch: 30
            })
        );
    }

    #[test]
    fn rejects_prerelease_and_malformed_tags() {
        assert_eq!(parse_version("v0.2.0-beta.1"), None);
        assert_eq!(parse_version("latest"), None);
        assert_eq!(parse_version("v1.2"), None);
        assert_eq!(parse_version("v1.2.3.4"), None);
        assert_eq!(parse_version("v1.a.3"), None);
        assert_eq!(parse_version(""), None);
    }

    fn payload(tag: &str, url: &str, prerelease: bool) -> String {
        format!(
            r#"{{"tag_name":"{tag}","html_url":"{url}","prerelease":{prerelease},"draft":false,"name":"x"}}"#
        )
    }

    #[test]
    fn parses_release_response() {
        let json = payload(
            "v0.2.0",
            "https://github.com/amdkholil/chillnote/releases/tag/v0.2.0",
            false,
        );
        assert_eq!(
            parse_release_response(&json, "0.1.0"),
            UpdateStatus::Available {
                version: "v0.2.0".to_string(),
                url: "https://github.com/amdkholil/chillnote/releases/tag/v0.2.0".to_string(),
            }
        );
        assert_eq!(
            parse_release_response(
                &payload(
                    "v0.1.0",
                    "https://github.com/amdkholil/chillnote/releases/tag/v0.1.0",
                    false
                ),
                "0.1.0"
            ),
            UpdateStatus::UpToDate
        );
        assert_eq!(
            parse_release_response(
                &payload(
                    "v0.0.9",
                    "https://github.com/amdkholil/chillnote/releases/tag/v0.0.9",
                    false
                ),
                "0.1.0"
            ),
            UpdateStatus::UpToDate
        );
    }

    #[test]
    fn ignores_prerelease_and_rejects_bad_payloads() {
        assert_eq!(
            parse_release_response(
                &payload("v9.0.0", "https://github.com/x/releases/tag/v9.0.0", true),
                "0.1.0"
            ),
            UpdateStatus::UpToDate
        );
        assert_eq!(
            parse_release_response("not json", "0.1.0"),
            UpdateStatus::Failed
        );
        assert_eq!(
            parse_release_response(&payload("v9.0.0", "javascript:alert(1)", false), "0.1.0"),
            UpdateStatus::Failed
        );
        assert_eq!(
            parse_release_response(
                &payload(
                    "nightly",
                    "https://github.com/x/releases/tag/nightly",
                    false
                ),
                "0.1.0"
            ),
            UpdateStatus::Failed
        );
    }

    #[test]
    fn compares_versions_numerically() {
        let v010 = parse_version("v0.1.0").unwrap();
        let v020 = parse_version("v0.2.0").unwrap();
        let v011 = parse_version("v0.1.1").unwrap();
        let v100 = parse_version("v1.0.0").unwrap();
        assert!(v020 > v010);
        assert!(v011 > v010);
        assert!(v100 > v020);
        assert!(v010 == parse_version("v0.1.0").unwrap());
        assert!(v010 < v100);
    }
}
