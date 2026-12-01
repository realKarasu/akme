//! Reading what MpCmdRun.exe (Microsoft Defender's command line) prints after a file scan.

use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DefenderResult {
    /// "clean", "threat", "notActive", "missing" or "failed".
    pub state: String,
    /// Names of what Defender found, like "Trojan:Win32/Example".
    pub threats: Vec<String>,
    /// A sentence for the page when the scan did not give an answer.
    pub detail: Option<String>,
}

impl DefenderResult {
    pub fn new(state: &str, detail: Option<String>) -> Self {
        DefenderResult { state: state.into(), threats: Vec::new(), detail }
    }
}

/// Defender's service is not running: another antivirus is the active one, or Defender is off.
const NOT_RUNNING: [&str; 3] = ["0x800106ba", "0x80070422", "0x8050800c"];

/// What the page says when Defender's service is not running.
pub fn not_active() -> DefenderResult {
    DefenderResult::new(
        "notActive",
        Some(
            "Microsoft Defender is not the active antivirus on this PC, so it cannot scan files. Your other antivirus still protects you."
                .into(),
        ),
    )
}

/// Turns MpCmdRun's exit code and output into a result.
pub fn parse(exit: Option<i32>, out: &str) -> DefenderResult {
    let lower = out.to_ascii_lowercase();
    // MpCmdRun also exits with 2 when it fails, so its own error line comes first.
    if NOT_RUNNING.iter().any(|code| lower.contains(code)) {
        return not_active();
    }
    let failed = lower.contains("failed with hr");
    let threats: Vec<String> = out
        .lines()
        .filter_map(|l| {
            let (key, value) = l.split_once(':')?;
            (key.trim().eq_ignore_ascii_case("threat") && !value.trim().is_empty()).then(|| value.trim().to_string())
        })
        .collect();
    if !threats.is_empty() || lower.contains("list of detected threats") || (exit == Some(2) && !failed && lower.contains("scan finished"))
    {
        return DefenderResult { state: "threat".into(), threats, detail: None };
    }
    if !failed && (lower.contains("found no threats") || (exit == Some(0) && lower.contains("scan finished"))) {
        return DefenderResult::new("clean", None);
    }
    let code =
        lower.split("hr = ").nth(1).and_then(|r| r.split(|c: char| !c.is_ascii_hexdigit() && c != 'x').next()).filter(|c| !c.is_empty());
    let detail = match code {
        Some(c) => format!("Microsoft Defender could not scan this file (error {c})."),
        None if out.trim().is_empty() => "Microsoft Defender gave no answer for this file.".to_string(),
        None => "Microsoft Defender could not scan this file.".to_string(),
    };
    DefenderResult::new("failed", Some(detail))
}

/// Numbers of a platform folder name like "4.18.25070.5-0", for comparing versions.
pub fn version_key(name: &str) -> Vec<u64> {
    name.split(|c: char| !c.is_ascii_digit()).filter(|p| !p.is_empty()).map(|p| p.parse().unwrap_or(0)).collect()
}

/// MpCmdRun.exe of the newest Defender platform, else the one shipped with Windows.
pub fn find(program_data: Option<&Path>, program_files: Option<&Path>) -> Option<PathBuf> {
    if let Some(root) = program_data.map(|p| p.join(r"Microsoft\Windows Defender\Platform")) {
        let mut found: Vec<(Vec<u64>, PathBuf)> = std::fs::read_dir(root)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| (version_key(&e.file_name().to_string_lossy()), e.path().join("MpCmdRun.exe")))
            .filter(|(_, exe)| exe.is_file())
            .collect();
        found.sort();
        if let Some((_, exe)) = found.pop() {
            return Some(exe);
        }
    }
    program_files.map(|p| p.join(r"Windows Defender\MpCmdRun.exe")).filter(|p| p.is_file())
}

/// MpCmdRun writes ANSI on most systems and UTF-16 on some.
pub fn decode(bytes: &[u8]) -> String {
    if bytes.len() >= 2 && bytes.len() % 2 == 0 && bytes.iter().skip(1).step_by(2).filter(|&&b| b == 0).count() * 2 > bytes.len() / 2 {
        let words: Vec<u16> = bytes.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        return String::from_utf16_lossy(&words).trim_start_matches('\u{feff}').to_string();
    }
    String::from_utf8_lossy(bytes).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLEAN: &str = "Scan starting...\r\nScan finished.\r\nScanning C:\\Temp\\copy\\notepad.exe found no threats.\r\n";
    const FOUND: &str = "Scan starting...\nScan finished.\nScanning C:\\Temp\\sample.bin found 1 threats.\n\n\
<===========================LIST OF DETECTED THREATS==========================>\n\
----------------------------- Threat information ------------------------------\n\
Threat                  : Trojan:Win32/Example.A!ml\n\
Resources               : 1 total\n\
    file                : C:\\Temp\\sample.bin\n\
-------------------------------------------------------------------------------\n";
    const STOPPED: &str =
        "CmdTool: Failed with hr = 0x800106BA. Check C:\\Users\\x\\AppData\\Local\\Temp\\MpCmdRun.log for more information\n";
    const OTHER: &str = "CmdTool: Failed with hr = 0x80508023. Check the log for more information\n";

    #[test]
    fn clean_file() {
        assert_eq!(parse(Some(0), CLEAN), DefenderResult::new("clean", None));
    }

    #[test]
    fn threat_found() {
        let r = parse(Some(2), FOUND);
        assert_eq!(r.state, "threat");
        assert_eq!(r.threats, vec!["Trojan:Win32/Example.A!ml".to_string()]);
    }

    #[test]
    fn defender_not_running() {
        let r = parse(Some(2), STOPPED);
        assert_eq!(r.state, "notActive");
        assert!(r.detail.unwrap().contains("not the active antivirus"));
    }

    #[test]
    fn silent_run_is_not_clean() {
        assert_eq!(parse(Some(0), "").state, "failed");
    }

    #[test]
    fn other_failure() {
        let r = parse(Some(2), OTHER);
        assert_eq!(r.state, "failed");
        assert!(r.detail.unwrap().contains("0x80508023"));
    }

    #[test]
    fn versions_sort_by_number() {
        let mut v = [version_key("4.18.9.0-0"), version_key("4.18.25070.5-0"), version_key("4.18.2001.10")];
        v.sort();
        assert_eq!(v.last().unwrap(), &vec![4, 18, 25070, 5, 0]);
    }

    #[test]
    fn utf16_output() {
        let wide: Vec<u8> = CLEAN.encode_utf16().flat_map(|w| w.to_le_bytes()).collect();
        assert_eq!(decode(&wide), CLEAN);
        assert_eq!(decode(CLEAN.as_bytes()), CLEAN);
    }
}
