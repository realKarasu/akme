//! Reading a startup command line: which file it runs.

/// The program a command line starts. `env` gives the value of a `%NAME%` variable.
pub fn exe_of(command: &str, env: impl Fn(&str) -> Option<String>) -> Option<String> {
    let expanded = expand(command.trim(), env);
    let s = expanded.trim();
    if s.is_empty() {
        return None;
    }
    if let Some(rest) = s.strip_prefix('"') {
        let end = rest.find('"')?;
        let path = rest[..end].trim();
        return (!path.is_empty()).then(|| path.to_string());
    }
    // Unquoted: a path with spaces still ends at ".exe".
    let lower = s.to_lowercase();
    for ext in [".exe", ".com", ".bat", ".cmd", ".scr"] {
        if let Some(i) = lower.find(ext) {
            let end = i + ext.len();
            if lower[end..].is_empty() || lower[end..].starts_with(' ') || lower[end..].starts_with(',') {
                return Some(s[..end].to_string());
            }
        }
    }
    s.split_whitespace().next().map(str::to_string)
}

/// Replaces `%NAME%` with its value, leaving unknown names as they are.
pub fn expand(s: &str, env: impl Fn(&str) -> Option<String>) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        match after.find('%') {
            Some(end) if end > 0 && !after[..end].contains(' ') => {
                let name = &after[..end];
                match env(name) {
                    Some(v) => out.push_str(&v),
                    None => {
                        out.push('%');
                        out.push_str(name);
                        out.push('%');
                    }
                }
                rest = &after[end + 1..];
            }
            _ => {
                out.push('%');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(name: &str) -> Option<String> {
        match name.to_uppercase().as_str() {
            "PROGRAMFILES" => Some(r"C:\Program Files".into()),
            "LOCALAPPDATA" => Some(r"C:\Users\a\AppData\Local".into()),
            _ => None,
        }
    }

    #[test]
    fn quoted() {
        assert_eq!(exe_of(r#""C:\Program Files\Steam\steam.exe" -silent"#, env).as_deref(), Some(r"C:\Program Files\Steam\steam.exe"));
    }

    #[test]
    fn unquoted_with_spaces() {
        assert_eq!(exe_of(r"C:\Program Files\Foo Bar\foo.exe /min", env).as_deref(), Some(r"C:\Program Files\Foo Bar\foo.exe"));
    }

    #[test]
    fn variables() {
        assert_eq!(
            exe_of(r"%LOCALAPPDATA%\Discord\Update.exe --processStart Discord.exe", env).as_deref(),
            Some(r"C:\Users\a\AppData\Local\Discord\Update.exe")
        );
        assert_eq!(expand("%NOPE%\\x", env), "%NOPE%\\x");
        assert_eq!(expand("100% sure", env), "100% sure");
    }

    #[test]
    fn rundll_and_empty() {
        assert_eq!(exe_of(r"rundll32.exe shell32.dll,Control_RunDLL", env).as_deref(), Some("rundll32.exe"));
        assert_eq!(exe_of("  ", env), None);
        assert_eq!(exe_of(r#""""#, env), None);
    }
}
