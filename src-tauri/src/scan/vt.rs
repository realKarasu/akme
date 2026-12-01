//! Reading VirusTotal's answers (API v3). Nothing here talks to the network.

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const GUI: &str = "https://www.virustotal.com/gui/file/";

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct VtStats {
    pub malicious: u32,
    pub suspicious: u32,
    pub harmless: u32,
    pub undetected: u32,
    /// Engines that timed out, failed or do not handle this type.
    pub other: u32,
}

impl VtStats {
    /// Engines that gave a verdict.
    pub fn total(&self) -> u32 {
        self.malicious + self.suspicious + self.harmless + self.undetected
    }
}

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct VtEngine {
    pub name: String,
    /// "malicious", "suspicious", "harmless", "undetected", "timeout", "type-unsupported", "failure".
    pub category: String,
    /// The engine's name for the threat, when it flagged the file.
    pub result: Option<String>,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct VtReport {
    pub sha256: String,
    pub name: Option<String>,
    pub type_description: Option<String>,
    pub stats: VtStats,
    /// Flagging engines first, then the others by name.
    pub engines: Vec<VtEngine>,
    pub threat_label: Option<String>,
    /// Unix seconds.
    pub first_seen: Option<i64>,
    pub last_analysis: Option<i64>,
    pub reputation: i64,
    pub times_submitted: u32,
    pub link: String,
}

pub fn valid_sha256(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

/// VirusTotal keys are 64 hexadecimal characters; this only rules out obvious paste mistakes.
pub fn valid_key(s: &str) -> bool {
    (32..=128).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric())
}

fn count(v: &Value, k: &str) -> u32 {
    v.get(k).and_then(Value::as_u64).unwrap_or(0) as u32
}

fn stats_of(v: &Value) -> VtStats {
    VtStats {
        malicious: count(v, "malicious"),
        suspicious: count(v, "suspicious"),
        harmless: count(v, "harmless"),
        undetected: count(v, "undetected"),
        other: count(v, "timeout") + count(v, "confirmed-timeout") + count(v, "failure") + count(v, "type-unsupported"),
    }
}

fn rank(category: &str) -> u8 {
    match category {
        "malicious" => 0,
        "suspicious" => 1,
        "harmless" => 2,
        "undetected" => 3,
        _ => 4,
    }
}

fn engines_of(v: &Value) -> Vec<VtEngine> {
    let mut list: Vec<VtEngine> = v
        .as_object()
        .map(|m| {
            m.iter()
                .map(|(key, e)| VtEngine {
                    name: e.get("engine_name").and_then(Value::as_str).unwrap_or(key).to_string(),
                    category: e.get("category").and_then(Value::as_str).unwrap_or("undetected").to_string(),
                    result: e.get("result").and_then(Value::as_str).filter(|r| !r.is_empty()).map(str::to_string),
                })
                .collect()
        })
        .unwrap_or_default();
    list.sort_by(|a, b| rank(&a.category).cmp(&rank(&b.category)).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    list
}

/// A file report from GET /files/{id}.
pub fn parse_file(body: &str) -> Result<VtReport, String> {
    let root: Value = serde_json::from_str(body).map_err(|_| "VirusTotal sent an answer Akmē cannot read.".to_string())?;
    let data = root.get("data").ok_or("VirusTotal sent an answer without a report.")?;
    let a = data.get("attributes").ok_or("VirusTotal sent a report without details.")?;
    let sha256 = a.get("sha256").or_else(|| data.get("id")).and_then(Value::as_str).unwrap_or_default().to_ascii_lowercase();
    let text = |k: &str| a.get(k).and_then(Value::as_str).filter(|s| !s.is_empty()).map(str::to_string);
    let threat_label =
        a.get("popular_threat_classification").and_then(|p| p.get("suggested_threat_label")).and_then(Value::as_str).map(str::to_string);
    Ok(VtReport {
        link: format!("{GUI}{sha256}"),
        sha256,
        name: text("meaningful_name"),
        type_description: text("type_description"),
        stats: a.get("last_analysis_stats").map(stats_of).unwrap_or_default(),
        engines: a.get("last_analysis_results").map(engines_of).unwrap_or_default(),
        threat_label,
        first_seen: a.get("first_submission_date").and_then(Value::as_i64),
        last_analysis: a.get("last_analysis_date").and_then(Value::as_i64),
        reputation: a.get("reputation").and_then(Value::as_i64).unwrap_or(0),
        times_submitted: count(a, "times_submitted"),
    })
}

/// The analysis id from an upload answer (POST /files).
pub fn parse_upload(body: &str) -> Result<String, String> {
    let v: Value = serde_json::from_str(body).map_err(|_| "VirusTotal sent an answer Akmē cannot read.".to_string())?;
    v.pointer("/data/id").and_then(Value::as_str).map(str::to_string).ok_or_else(|| "VirusTotal did not say where the upload went.".into())
}

/// The one-time address for files over 32 MB (GET /files/upload_url).
pub fn parse_upload_url(body: &str) -> Result<String, String> {
    let v: Value = serde_json::from_str(body).map_err(|_| "VirusTotal sent an answer Akmē cannot read.".to_string())?;
    v.get("data")
        .and_then(Value::as_str)
        .filter(|u| u.starts_with("https://"))
        .map(str::to_string)
        .ok_or_else(|| "VirusTotal gave no upload address.".into())
}

/// Where an analysis stands (GET /analyses/{id}): its status and the file's SHA-256 when known.
pub fn parse_analysis(body: &str) -> Result<(String, Option<String>), String> {
    let v: Value = serde_json::from_str(body).map_err(|_| "VirusTotal sent an answer Akmē cannot read.".to_string())?;
    let status = v.pointer("/data/attributes/status").and_then(Value::as_str).ok_or("VirusTotal sent an analysis without a status.")?;
    let sha = v.pointer("/meta/file_info/sha256").and_then(Value::as_str).map(str::to_ascii_lowercase);
    Ok((status.to_string(), sha))
}

/// VirusTotal's error code, like "QuotaExceededError".
pub fn error_code(body: &str) -> Option<String> {
    let v: Value = serde_json::from_str(body).ok()?;
    v.pointer("/error/code").and_then(Value::as_str).map(str::to_string)
}

/// A sentence for an answer that is not a success. 404 and 429 are handled by the caller first.
pub fn error_text(status: u16, body: &str) -> String {
    match (status, error_code(body).as_deref()) {
        (401, _) | (_, Some("WrongCredentialsError")) | (_, Some("AuthenticationRequiredError")) => {
            "VirusTotal refused the API key. Check it on your VirusTotal account page and save it again.".into()
        }
        (403, _) => "VirusTotal does not allow this with your key.".into(),
        (429, _) | (_, Some("QuotaExceededError")) => {
            "Your VirusTotal key reached its limit (4 lookups a minute, 500 a day). Try again later.".into()
        }
        (413, _) => "The file is too big for VirusTotal.".into(),
        (s, _) if s >= 500 => format!("VirusTotal is not answering properly right now (error {s}). Try again later."),
        (s, _) => format!("VirusTotal answered with error {s}."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHA: &str = "275a021bbfb6489e54d471899f7db9d1663fc695ec2fe2a2c4538aabf651fd0f";

    fn fixture() -> String {
        format!(
            r#"{{"data":{{"id":"{SHA}","type":"file","attributes":{{
                "sha256":"{SHA}","meaningful_name":"sample.exe","type_description":"Win32 EXE",
                "first_submission_date":1148301722,"last_analysis_date":1730000000,
                "reputation":-12,"times_submitted":42,
                "popular_threat_classification":{{"suggested_threat_label":"trojan.example/generic"}},
                "last_analysis_stats":{{"malicious":2,"suspicious":1,"undetected":3,"harmless":0,"timeout":1,"type-unsupported":2,"failure":0}},
                "last_analysis_results":{{
                    "Zeta":{{"category":"undetected","engine_name":"Zeta","result":null}},
                    "alpha":{{"category":"malicious","engine_name":"Alpha","result":"Trojan.Example"}},
                    "Beta":{{"category":"suspicious","engine_name":"Beta","result":"Heur.Suspicious"}},
                    "Gamma":{{"category":"malicious","engine_name":"Gamma","result":"Gen:Variant.1"}},
                    "Delta":{{"category":"timeout","engine_name":"Delta","result":null}},
                    "Eps":{{"category":"undetected","engine_name":"Eps","result":""}}
                }}
            }}}}}}"#
        )
    }

    #[test]
    fn file_report() {
        let r = parse_file(&fixture()).unwrap();
        assert_eq!(r.sha256, SHA);
        assert_eq!(r.name.as_deref(), Some("sample.exe"));
        assert_eq!(r.stats, VtStats { malicious: 2, suspicious: 1, harmless: 0, undetected: 3, other: 3 });
        assert_eq!(r.stats.total(), 6);
        assert_eq!(r.threat_label.as_deref(), Some("trojan.example/generic"));
        assert_eq!(r.first_seen, Some(1148301722));
        assert_eq!(r.reputation, -12);
        assert_eq!(r.times_submitted, 42);
        assert_eq!(r.link, format!("{GUI}{SHA}"));
        let names: Vec<&str> = r.engines.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["Alpha", "Gamma", "Beta", "Eps", "Zeta", "Delta"]);
        assert_eq!(r.engines[0].result.as_deref(), Some("Trojan.Example"));
        assert_eq!(r.engines[3].result, None);
    }

    #[test]
    fn sparse_report() {
        let r = parse_file(r#"{"data":{"id":"ABC","attributes":{}}}"#).unwrap();
        assert_eq!(r.sha256, "abc");
        assert_eq!(r.stats, VtStats::default());
        assert!(r.engines.is_empty() && r.threat_label.is_none());
        assert!(parse_file("not json").is_err());
        assert!(parse_file(r#"{"error":{"code":"NotFoundError"}}"#).is_err());
    }

    #[test]
    fn upload_and_analysis() {
        assert_eq!(
            parse_upload(r#"{"data":{"type":"analysis","id":"NjY0MjRlOTFjMDIyYTkyNWM0NjU2NWQzYWNlMzFmZmI6MTQ3NTA0ODI3Nw=="}}"#).unwrap(),
            "NjY0MjRlOTFjMDIyYTkyNWM0NjU2NWQzYWNlMzFmZmI6MTQ3NTA0ODI3Nw=="
        );
        assert_eq!(
            parse_upload_url(r#"{"data":"https://www.virustotal.com/_ah/upload/AMmfu6b/"}"#).unwrap(),
            "https://www.virustotal.com/_ah/upload/AMmfu6b/"
        );
        assert!(parse_upload_url(r#"{"data":"http://example.invalid/"}"#).is_err());
        let (status, sha) =
            parse_analysis(&format!(r#"{{"data":{{"attributes":{{"status":"queued"}}}},"meta":{{"file_info":{{"sha256":"{SHA}"}}}}}}"#))
                .unwrap();
        assert_eq!(status, "queued");
        assert_eq!(sha.as_deref(), Some(SHA));
    }

    #[test]
    fn errors() {
        let quota = r#"{"error":{"code":"QuotaExceededError","message":"Quota exceeded"}}"#;
        assert_eq!(error_code(quota).as_deref(), Some("QuotaExceededError"));
        assert!(error_text(429, quota).contains("limit"));
        assert!(error_text(401, r#"{"error":{"code":"WrongCredentialsError"}}"#).contains("refused the API key"));
        assert!(error_text(503, "").contains("503"));
    }

    #[test]
    fn checks() {
        assert!(valid_sha256(SHA));
        assert!(!valid_sha256("xyz"));
        assert!(valid_key(&"a1".repeat(32)));
        assert!(!valid_key("short"));
        assert!(!valid_key(&format!("{} ", "a".repeat(64))));
    }
}
