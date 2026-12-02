//! The Uninstaller, the part every system shares: what the page lists, and the rules that
//! decide whether a folder, a registry key or a shortcut left behind belongs to a program.
//!
//! The rules are deliberately strict. A leftover is only offered when its name is the name of
//! the program (give or take a version number), or a publisher folder that holds nothing else.
//! Windows folders, Microsoft folders and shared folders such as Common Files are never offered,
//! and every path must sit strictly inside one of the folders Akmē knows.

// The matching rules are only called by the Windows side, but they are tested everywhere.
#![cfg_attr(not(windows), allow(dead_code))]

use serde::Serialize;

/// One installed program, as the Uninstaller page lists it.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Program {
    /// Where it comes from: "hklm64|<key>", "hklm32|<key>", "hkcu|<key>" or "appx|<package>".
    pub id: String,
    pub name: String,
    pub publisher: String,
    pub version: String,
    /// "YYYY-MM-DD", when the program says.
    pub install_date: Option<String>,
    pub size: u64,
    pub location: String,
    /// The icon path the program gives, as it gives it.
    pub icon: String,
    /// "program" (a classic installer) or "store" (a Microsoft Store app).
    pub source: String,
    /// "machine" (every account) or "user" (this account only).
    pub scope: String,
    /// The program has its own uninstaller.
    pub has_uninstaller: bool,
    /// The program can uninstall itself without asking questions.
    pub quiet: bool,
    /// Removing it or its leftovers needs Akmē as administrator, and Akmē is not.
    pub needs_admin: bool,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgramList {
    pub programs: Vec<Program>,
    /// Akmē runs as administrator.
    pub admin: bool,
    /// Store apps could not be listed (PowerShell refused or is missing).
    pub store_error: Option<String>,
}

/// Something a program left behind.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Leftover {
    pub id: String,
    /// "folder", "registry" or "shortcut".
    pub kind: String,
    pub path: String,
    pub bytes: u64,
    pub needs_admin: bool,
    /// Why it was matched, in a few words.
    pub reason: String,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UninstallOutcome {
    pub name: String,
    /// The program's own uninstaller ran.
    pub ran: bool,
    pub exit_code: Option<i32>,
    /// The program is still in the list of installed programs after its uninstaller closed.
    pub still_installed: bool,
    pub leftovers: Vec<Leftover>,
    pub errors: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UninstallProgress {
    /// "restore", "uninstall", "scan" or "remove".
    pub stage: String,
    pub label: String,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoveResult {
    pub removed: u32,
    pub freed_bytes: u64,
    pub errors: Vec<String>,
}

// ---------------- names ----------------

/// Lower case letters and digits only, so "Foo Bar-2" and "foobar2" compare equal.
pub fn normalize(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(|c| c.to_lowercase()).collect()
}

fn version_like(token: &str) -> bool {
    let t = token.trim_start_matches(['v', 'V']);
    !t.is_empty() && t.chars().any(|c| c.is_ascii_digit()) && t.chars().all(|c| c.is_ascii_digit() || c == '.' || c == '-' || c == '_')
}

fn arch_like(token: &str) -> bool {
    matches!(
        token.to_lowercase().as_str(),
        "x64" | "x86" | "x86_64" | "amd64" | "arm64" | "64-bit" | "32-bit" | "64bit" | "32bit" | "win64" | "win32" | "-" | "64" | "32"
    )
}

/// "7-Zip 23.01 (x64)" gives "7-Zip": brackets, versions and architectures at the end go.
pub fn strip_version(name: &str) -> String {
    let mut out = String::new();
    let mut depth = 0u32;
    for c in name.chars() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            _ if depth == 0 => out.push(c),
            _ => {}
        }
    }
    let mut words: Vec<&str> = out.split_whitespace().collect();
    while words.len() > 1 && words.last().is_some_and(|w| version_like(w) || arch_like(w)) {
        words.pop();
    }
    words.join(" ")
}

const COMPANY_WORDS: [&str; 14] =
    ["inc", "inc.", "llc", "ltd", "ltd.", "limited", "corporation", "corp", "corp.", "gmbh", "co.", "s.a.", "sa", "ag"];

/// "Valve Corporation" gives "Valve", "Mozilla" stays "Mozilla".
pub fn strip_company(publisher: &str) -> String {
    let cleaned = publisher.replace(',', " ");
    let mut words: Vec<&str> = cleaned.split_whitespace().collect();
    while words.len() > 1 && words.last().is_some_and(|w| COMPANY_WORDS.contains(&w.to_lowercase().as_str())) {
        words.pop();
    }
    words.join(" ")
}

pub fn is_microsoft(publisher: &str) -> bool {
    normalize(publisher).starts_with("microsoft")
}

/// Folder and key names that are never offered, whatever the program is called: Windows itself,
/// Microsoft and folders that many programs share.
const PROTECTED: [&str; 40] = [
    "windows",
    "microsoft",
    "microsoftshared",
    "commonfiles",
    "system32",
    "syswow64",
    "windowsapps",
    "modifiablewindowsapps",
    "windowsnt",
    "windowsdefender",
    "windowsdefenderadvancedthreatprotection",
    "windowsmail",
    "windowsmediaplayer",
    "windowsphotoviewer",
    "windowspowershell",
    "windowssidebar",
    "internetexplorer",
    "packages",
    "programs",
    "temp",
    "tmp",
    "startmenu",
    "desktop",
    "installer",
    "packagecache",
    "referenceassemblies",
    "msbuild",
    "dotnet",
    "uninstallinformation",
    "classes",
    "policies",
    "wow6432node",
    "clients",
    "registeredapplications",
    "software",
    "users",
    "default",
    "public",
    "application data",
    "crashdumps",
];

/// The folder or key name belongs to Windows or is shared: never offered.
pub fn is_protected(name: &str) -> bool {
    let n = normalize(name);
    n.is_empty() || PROTECTED.iter().any(|p| normalize(p) == n)
}

/// The names a leftover may carry, normalized. The first is always the full name. A Microsoft
/// program only gets its exact full name: their folders sit next to Windows parts.
pub fn name_keys(name: &str, publisher: &str) -> Vec<String> {
    let mut keys: Vec<String> = Vec::new();
    let mut add = |k: String| {
        if k.chars().count() >= 4 && !is_protected(&k) && !keys.contains(&k) {
            keys.push(k);
        }
    };
    add(normalize(name));
    if is_microsoft(publisher) {
        return keys;
    }
    let short = strip_version(name);
    add(normalize(&short));
    // "Mozilla Firefox" by Mozilla also leaves folders called "Firefox".
    let company = strip_company(publisher);
    for prefix in [publisher.trim(), company.as_str()] {
        if prefix.is_empty() {
            continue;
        }
        let n = prefix.len();
        if short.len() > n && short.is_char_boundary(n) && short[..n].eq_ignore_ascii_case(prefix) {
            let rest = &short[n..];
            if rest.starts_with([' ', '-', '_']) {
                add(normalize(rest));
            }
        }
    }
    keys
}

/// Publisher folder names, normalized. Empty for Microsoft and for names that are too short.
pub fn publisher_keys(publisher: &str) -> Vec<String> {
    if is_microsoft(publisher) {
        return Vec::new();
    }
    let mut keys = Vec::new();
    for k in [normalize(publisher), normalize(&strip_company(publisher))] {
        if k.chars().count() >= 3 && !is_protected(&k) && !keys.contains(&k) {
            keys.push(k);
        }
    }
    keys
}

/// A folder, key or shortcut name that belongs to the program.
pub fn matches_name(candidate: &str, keys: &[String]) -> bool {
    if is_protected(candidate) {
        return false;
    }
    let full = normalize(candidate);
    let short = normalize(&strip_version(candidate));
    keys.iter().any(|k| *k == full || *k == short)
}

/// A publisher folder may go whole only when everything in it belongs to the program.
pub fn container_only_holds(children: &[String], keys: &[String]) -> bool {
    !children.is_empty() && children.iter().all(|c| matches_name(c, keys))
}

// ---------------- paths ----------------

fn parts(path: &str) -> Vec<String> {
    path.split(['\\', '/']).filter(|p| !p.is_empty()).map(|p| p.to_lowercase()).collect()
}

/// The path sits strictly inside one of the roots (not on a root itself), with no "." or ".."
/// along the way. Compared without regard to case, as Windows does.
pub fn strictly_under(path: &str, roots: &[String]) -> bool {
    let p = parts(path);
    if p.iter().any(|c| c == "." || c == "..") || path.starts_with(r"\\") {
        return false;
    }
    roots.iter().any(|root| {
        let r = parts(root);
        !r.is_empty() && p.len() > r.len() && p[..r.len()] == r[..]
    })
}

/// No part of the path below the root is a protected name.
pub fn safe_below(path: &str, roots: &[String]) -> bool {
    let p = parts(path);
    roots.iter().any(|root| {
        let r = parts(root);
        !r.is_empty() && p.len() > r.len() && p[..r.len()] == r[..] && !is_protected(&p[r.len()])
    })
}

// ---------------- registry values ----------------

/// "20240131" gives "2024-01-31".
pub fn install_date(raw: &str) -> Option<String> {
    let d = raw.trim();
    if d.len() != 8 || !d.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let (y, m, day) = (&d[0..4], &d[4..6], &d[6..8]);
    let (mi, di): (u32, u32) = (m.parse().ok()?, day.parse().ok()?);
    if !(1..=12).contains(&mi) || !(1..=31).contains(&di) || y < "1990" {
        return None;
    }
    Some(format!("{y}-{m}-{day}"))
}

/// The program and its arguments from an UninstallString. A quoted path is taken as is; an
/// unquoted one ends at the first ".exe". Windows Installer commands become "/x {product}", so
/// they remove instead of opening the repair screen.
pub fn split_command(cmd: &str) -> Option<(String, String)> {
    let cmd = cmd.trim();
    if cmd.is_empty() {
        return None;
    }
    let (exe, rest) = if let Some(stripped) = cmd.strip_prefix('"') {
        let end = stripped.find('"')?;
        (stripped[..end].to_string(), stripped[end + 1..].trim().to_string())
    } else {
        let lower = cmd.to_lowercase();
        match lower.find(".exe") {
            Some(at) => (cmd[..at + 4].to_string(), cmd[at + 4..].trim().to_string()),
            None => match cmd.split_once(' ') {
                Some((a, b)) => (a.to_string(), b.trim().to_string()),
                None => (cmd.to_string(), String::new()),
            },
        }
    };
    if exe.is_empty() {
        return None;
    }
    let file = exe.rsplit(['\\', '/']).next().unwrap_or(&exe).to_lowercase();
    if file == "msiexec.exe" || file == "msiexec" {
        let product = msi_product(&rest)?;
        return Some(("msiexec.exe".into(), format!("/x {product}")));
    }
    Some((exe, rest))
}

/// The product code ("{...}") in a Windows Installer command line.
fn msi_product(args: &str) -> Option<String> {
    let start = args.find('{')?;
    let end = start + args[start..].find('}')?;
    let code = &args[start..=end];
    let inner = &code[1..code.len() - 1];
    (inner.len() == 36 && inner.chars().all(|c| c.is_ascii_hexdigit() || c == '-')).then(|| code.to_uppercase())
}

/// A Store package name Akmē may hand to PowerShell: letters, digits and . _ - ~ only.
pub fn valid_package(name: &str) -> bool {
    !name.is_empty() && name.len() < 256 && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '~'))
}

/// "Name_Version_Arch_Resource_PublisherId" gives "Name_PublisherId", the name of the app's
/// folder in %LOCALAPPDATA%\Packages.
pub fn family_name(full: &str) -> Option<String> {
    let parts: Vec<&str> = full.split('_').collect();
    if parts.len() != 5 || parts[0].is_empty() || parts[4].is_empty() || !valid_package(full) {
        return None;
    }
    Some(format!("{}_{}", parts[0], parts[4]))
}

pub const UNINSTALL_KEY: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall";

/// A registry key Akmē may delete as a leftover: "HKCU\SOFTWARE\X..." or "HKLM\SOFTWARE\X..."
/// (also under WOW6432Node) where X is not a protected name, or one entry of the Uninstall list.
pub fn registry_path_ok(path: &str) -> bool {
    let p: Vec<&str> = path.split('\\').collect();
    if p.iter().any(|c| c.is_empty() || *c == "." || *c == "..") {
        return false;
    }
    let hive = p[0].to_ascii_uppercase();
    if !matches!(hive.as_str(), "HKCU" | "HKLM") || p.len() < 3 || !p[1].eq_ignore_ascii_case("software") {
        return false;
    }
    let mut rest = &p[2..];
    if rest[0].eq_ignore_ascii_case("wow6432node") {
        if hive != "HKLM" {
            return false;
        }
        rest = &rest[1..];
    }
    if rest.is_empty() {
        return false;
    }
    // One entry of the list of installed programs, and nothing else under Microsoft.
    let uninstall: Vec<&str> = UNINSTALL_KEY.split('\\').skip(1).collect();
    if rest.len() == uninstall.len() + 1 && rest[..uninstall.len()].iter().zip(&uninstall).all(|(a, b)| a.eq_ignore_ascii_case(b)) {
        return true;
    }
    !is_protected(rest[0])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_paths_are_checked() {
        assert!(registry_path_ok(r"HKCU\SOFTWARE\Foo"));
        assert!(registry_path_ok(r"HKLM\SOFTWARE\Foo Labs\Foo Editor"));
        assert!(registry_path_ok(r"HKLM\SOFTWARE\WOW6432Node\Foo"));
        assert!(registry_path_ok(r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\{ABC}"));
        assert!(registry_path_ok(r"HKLM\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\Foo"));
        assert!(!registry_path_ok(r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"));
        assert!(!registry_path_ok(r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Run"));
        assert!(!registry_path_ok(r"HKLM\SOFTWARE\Microsoft"));
        assert!(!registry_path_ok(r"HKLM\SOFTWARE\Classes\Foo"));
        assert!(!registry_path_ok(r"HKLM\SOFTWARE\Policies\Foo"));
        assert!(!registry_path_ok(r"HKLM\SOFTWARE"));
        assert!(!registry_path_ok(r"HKLM\SYSTEM\CurrentControlSet"));
        assert!(!registry_path_ok(r"HKCU\SOFTWARE\WOW6432Node\Foo"));
        assert!(!registry_path_ok(r"HKLM\SOFTWARE\..\SYSTEM"));
        assert!(!registry_path_ok(r"HKCR\Foo"));
    }

    #[test]
    fn store_family_names() {
        assert_eq!(
            family_name("Microsoft.WindowsCalculator_11.2405.2.0_x64__8wekyb3d8bbwe").as_deref(),
            Some("Microsoft.WindowsCalculator_8wekyb3d8bbwe")
        );
        assert_eq!(family_name("nonsense"), None);
    }

    fn keys(name: &str, publisher: &str) -> Vec<String> {
        name_keys(name, publisher)
    }

    #[test]
    fn strips_versions_and_architectures() {
        assert_eq!(strip_version("7-Zip 23.01 (x64)"), "7-Zip");
        assert_eq!(strip_version("Mozilla Firefox (x64 en-US)"), "Mozilla Firefox");
        assert_eq!(strip_version("Notepad++ (64-bit x64)"), "Notepad++");
        assert_eq!(strip_version("VLC media player"), "VLC media player");
        assert_eq!(strip_version("Python 3.12.1 (64-bit)"), "Python");
        assert_eq!(strip_version("Foo v2.0 x64"), "Foo");
        assert_eq!(strip_version("2048"), "2048");
    }

    #[test]
    fn strips_company_words() {
        assert_eq!(strip_company("Valve Corporation"), "Valve");
        assert_eq!(strip_company("Google LLC"), "Google");
        assert_eq!(strip_company("Foo Software, Inc."), "Foo Software");
        assert_eq!(strip_company("Mozilla"), "Mozilla");
    }

    #[test]
    fn keys_cover_full_short_and_unprefixed_names() {
        let k = keys("Mozilla Firefox (x64 en-US)", "Mozilla");
        assert!(k.contains(&"mozillafirefoxx64enus".to_string()));
        assert!(k.contains(&"mozillafirefox".to_string()));
        assert!(k.contains(&"firefox".to_string()));
        let k = keys("Steam", "Valve Corporation");
        assert_eq!(k, vec!["steam".to_string()]);
    }

    #[test]
    fn microsoft_programs_only_match_their_exact_name() {
        let k = keys("Microsoft Teams 1.2", "Microsoft Corporation");
        assert_eq!(k, vec!["microsoftteams12".to_string()]);
        assert!(!matches_name("Teams", &k));
        assert!(publisher_keys("Microsoft Corporation").is_empty());
    }

    #[test]
    fn short_and_protected_names_never_become_keys() {
        assert!(keys("Go", "").is_empty());
        assert!(keys("Windows", "").is_empty());
        assert!(keys("Common Files", "Someone").is_empty());
        assert!(publisher_keys("HP").is_empty());
    }

    #[test]
    fn matches_folders_conservatively() {
        let k = keys("7-Zip 23.01 (x64)", "Igor Pavlov");
        assert!(matches_name("7-Zip", &k));
        assert!(matches_name("7zip", &k));
        assert!(!matches_name("7-Zip Tools", &k));
        assert!(!matches_name("Zip", &k));
        let k = keys("Discord", "Discord Inc.");
        assert!(matches_name("Discord", &k));
        assert!(matches_name("discord 1.0.9", &k));
        assert!(!matches_name("DiscordPTB", &k));
        assert!(!matches_name("BetterDiscord", &k));
    }

    #[test]
    fn protected_folders_never_match() {
        // Even a program literally named after one of them.
        let k = vec!["commonfiles".to_string(), "microsoft".to_string(), "packages".to_string()];
        assert!(!matches_name("Common Files", &k));
        assert!(!matches_name("Microsoft", &k));
        assert!(!matches_name("Packages", &k));
    }

    #[test]
    fn publisher_folder_goes_only_when_it_holds_nothing_else() {
        let k = keys("Foo Editor", "Foo Labs");
        assert!(container_only_holds(&["Foo Editor".into()], &k));
        assert!(!container_only_holds(&["Foo Editor".into(), "Foo Player".into()], &k));
        assert!(!container_only_holds(&[], &k));
    }

    #[test]
    fn paths_stay_strictly_under_the_roots() {
        let roots = vec![r"C:\Program Files".to_string(), r"C:\Users\me\AppData\Roaming".to_string()];
        assert!(strictly_under(r"C:\Program Files\Foo", &roots));
        assert!(strictly_under(r"c:\program files\foo\bar", &roots));
        assert!(!strictly_under(r"C:\Program Files", &roots));
        assert!(!strictly_under(r"C:\Program Files\", &roots));
        assert!(!strictly_under(r"C:\Program Files (x86)\Foo", &roots));
        assert!(!strictly_under(r"C:\Program Files\..\Windows", &roots));
        assert!(!strictly_under(r"C:\Program Files\.\Foo", &roots));
        assert!(!strictly_under(r"C:\Windows\System32", &roots));
        assert!(!strictly_under(r"\\server\share\Program Files\Foo", &roots));
        assert!(strictly_under(r"C:\Users\me\AppData\Roaming\Foo", &roots));
    }

    #[test]
    fn nothing_offered_inside_protected_first_folders() {
        let roots = vec![r"C:\Program Files".to_string()];
        assert!(safe_below(r"C:\Program Files\Foo", &roots));
        assert!(!safe_below(r"C:\Program Files\Common Files\Foo", &roots));
        assert!(!safe_below(r"C:\Program Files\WindowsApps\Foo", &roots));
        assert!(!safe_below(r"C:\Program Files\Microsoft\Foo", &roots));
    }

    #[test]
    fn reads_install_dates() {
        assert_eq!(install_date("20240131").as_deref(), Some("2024-01-31"));
        assert_eq!(install_date("2024131"), None);
        assert_eq!(install_date("20241341"), None);
        assert_eq!(install_date("abc"), None);
    }

    #[test]
    fn splits_uninstall_commands() {
        assert_eq!(
            split_command(r#""C:\Program Files\Foo\uninst.exe" /S"#),
            Some((r"C:\Program Files\Foo\uninst.exe".into(), "/S".into()))
        );
        assert_eq!(
            split_command(r"C:\Program Files\Foo\uninst.exe --remove now"),
            Some((r"C:\Program Files\Foo\uninst.exe".into(), "--remove now".into()))
        );
        assert_eq!(
            split_command("MsiExec.exe /I{12345678-1234-1234-1234-1234567890AB}"),
            Some(("msiexec.exe".into(), "/x {12345678-1234-1234-1234-1234567890AB}".into()))
        );
        assert_eq!(split_command("MsiExec.exe /I{oops}"), None);
        assert_eq!(split_command("   "), None);
        assert_eq!(split_command(r#""unterminated"#), None);
    }

    #[test]
    fn package_names_are_checked() {
        assert!(valid_package("Microsoft.WindowsCalculator_11.2405.2.0_x64__8wekyb3d8bbwe"));
        assert!(!valid_package("foo'; Remove-Item C:\\"));
        assert!(!valid_package(""));
    }
}
