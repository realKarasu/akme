//! Reads a pointer pack someone downloaded: which file goes to which Windows pointer.
//!
//! In order, from the pack's theme.json (Cursori and similar tools), from its install .inf,
//! then from the file names (Normal.ani, Link.cur and so on).

/// Every pointer Windows has, by its name in the registry, in the order of a scheme line.
pub const ALL_ROLES: [&str; 17] = [
    "Arrow",
    "Help",
    "AppStarting",
    "Wait",
    "Crosshair",
    "IBeam",
    "NWPen",
    "No",
    "SizeNS",
    "SizeWE",
    "SizeNWSE",
    "SizeNESW",
    "SizeAll",
    "UpArrow",
    "Hand",
    "Pin",
    "Person",
];

/// The names packs give each pointer file, as lowercase letters and digits.
const ALIASES: [(&str, &[&str]); 17] = [
    ("Arrow", &["normal", "arrow", "pointer", "normalselect", "default"]),
    ("Help", &["help", "helpselect"]),
    ("AppStarting", &["working", "appstarting", "workinginbackground", "background"]),
    ("Wait", &["busy", "wait"]),
    ("Crosshair", &["precision", "crosshair", "cross", "precisionselect"]),
    ("IBeam", &["text", "ibeam", "textselect", "beam"]),
    ("NWPen", &["handwriting", "pen", "nwpen"]),
    ("No", &["unavailable", "unavailiable", "no", "notallowed"]),
    ("SizeNS", &["vertical", "sizens", "vert", "ns"]),
    ("SizeWE", &["horizontal", "sizewe", "horz", "horiz", "we"]),
    ("SizeNWSE", &["diagonal1", "sizenwse", "dgn1", "nwse"]),
    ("SizeNESW", &["diagonal2", "sizenesw", "dgn2", "nesw"]),
    ("SizeAll", &["move", "sizeall"]),
    ("UpArrow", &["alternate", "uparrow"]),
    ("Hand", &["link", "hand", "linkselect"]),
    ("Pin", &["location", "pin", "locationselect"]),
    ("Person", &["person", "personselect"]),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Cur,
    Ani,
}

impl Kind {
    pub fn ext(self) -> &'static str {
        match self {
            Kind::Cur => "cur",
            Kind::Ani => "ani",
        }
    }
}

/// What the bytes really are, whatever the file is called.
pub fn kind(data: &[u8]) -> Option<Kind> {
    if data.len() > 6 && data[..4] == [0, 0, 2, 0] && data[4..6] != [0, 0] {
        return Some(Kind::Cur);
    }
    if data.len() > 12 && &data[..4] == b"RIFF" && &data[8..12] == b"ACON" {
        return Some(Kind::Ani);
    }
    None
}

/// A file of the pack: its path inside the folder, with forward slashes.
pub struct PackEntry<'a> {
    pub path: &'a str,
    pub data: &'a [u8],
}

pub struct Mapping {
    /// The pack's own name, when it gives one.
    pub name: Option<String>,
    /// Registry name and index of the pointer file in the entries.
    pub roles: Vec<(&'static str, usize)>,
}

fn dir_of(path: &str) -> &str {
    path.rfind('/').map_or("", |i| &path[..i])
}

fn base_of(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

fn stem(path: &str) -> String {
    let base = base_of(path);
    let base = base.rfind('.').map_or(base, |i| &base[..i]);
    base.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_ascii_lowercase()
}

fn role_named(name: &str) -> Option<&'static str> {
    ALL_ROLES.into_iter().find(|r| r.eq_ignore_ascii_case(name.trim()))
}

/// The pointer file called `file`, the one next to the description first.
fn find(entries: &[PackEntry], cursors: &[usize], near: &str, file: &str) -> Option<usize> {
    let file = base_of(file.trim());
    let same = |i: &&usize| base_of(entries[**i].path).eq_ignore_ascii_case(file);
    cursors
        .iter()
        .filter(same)
        .find(|i| dir_of(entries[**i].path).eq_ignore_ascii_case(near))
        .or_else(|| cursors.iter().find(same))
        .copied()
}

/// A pack's name, if it gives one, and its (role, file) pairs.
type Described = (Option<String>, Vec<(String, String)>);

fn from_theme_json(text: &str) -> Option<Described> {
    let v: serde_json::Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
    let name = ["displayName", "themeName", "name"].iter().find_map(|k| v.get(k)?.as_str()).map(str::to_string);
    let pairs = v
        .get("cursors")?
        .as_array()?
        .iter()
        .filter_map(|c| Some((c.get("role")?.as_str()?.to_string(), c.get("fileName")?.as_str()?.to_string())))
        .collect();
    Some((name, pairs))
}

/// Replaces %name% with the value from the [Strings] section.
fn expand(text: &str, strings: &[(String, String)]) -> String {
    let mut out = String::new();
    let mut parts = text.split('%');
    out.push_str(parts.next().unwrap_or(""));
    let mut inside = true;
    for part in parts {
        if inside {
            match strings.iter().find(|(k, _)| k.eq_ignore_ascii_case(part)) {
                Some((_, v)) => out.push_str(v),
                None => {
                    out.push('%');
                    out.push_str(part);
                    out.push('%');
                }
            }
        } else {
            out.push_str(part);
        }
        inside = !inside;
    }
    out
}

/// The quoted and bare fields of one .inf line, split on commas outside quotes.
fn fields(line: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut quoted = false;
    for c in line.chars() {
        match c {
            '"' => quoted = !quoted,
            ',' if !quoted => out.push(String::new()),
            _ => out.last_mut().unwrap().push(c),
        }
    }
    out.iter().map(|f| f.trim().to_string()).collect()
}

fn from_inf(text: &str) -> Described {
    let lines: Vec<&str> = text.lines().map(|l| l.split(';').next().unwrap_or("").trim()).collect();
    let mut strings = Vec::new();
    let mut section = String::new();
    for line in &lines {
        if line.starts_with('[') {
            section = line.trim_matches(['[', ']']).to_ascii_lowercase();
        } else if section == "strings" {
            if let Some((k, v)) = line.split_once('=') {
                strings.push((k.trim().to_string(), v.trim().trim_matches('"').to_string()));
            }
        }
    }
    let mut name = None;
    let mut pairs = Vec::new();
    for line in &lines {
        if !line.to_ascii_uppercase().starts_with("HKCU") {
            continue;
        }
        let f = fields(line);
        let Some(key) = f.get(1) else { continue };
        let key = key.to_ascii_lowercase().replace('/', "\\");
        if key.ends_with("control panel\\cursors\\schemes") {
            name = f.get(2).map(|n| expand(n, &strings)).filter(|n| !n.is_empty());
            // The value has every pointer, comma separated, inside one pair of quotes.
            let raw = line.rsplit_once(",\"").map(|(_, v)| v.trim_end_matches('"')).unwrap_or("");
            for (role, file) in ALL_ROLES.iter().zip(raw.split(',')) {
                let file = expand(file, &strings);
                if !file.trim().is_empty() {
                    pairs.push((role.to_string(), file));
                }
            }
        } else if key.ends_with("control panel\\cursors") {
            if let (Some(role), Some(file)) = (f.get(2), f.last()) {
                pairs.push((role.clone(), expand(file, &strings)));
            }
        }
    }
    (name, pairs)
}

/// Gives `role` the file, unless an earlier source already gave it one.
fn take(role: &str, file: Option<usize>, roles: &mut Vec<(&'static str, usize)>) {
    if let (Some(role), Some(file)) = (role_named(role), file) {
        if !roles.iter().any(|(r, _)| *r == role) {
            roles.push((role, file));
        }
    }
}

/// Decides which file of the pack each Windows pointer gets.
pub fn map(entries: &[PackEntry]) -> Mapping {
    let cursors: Vec<usize> = (0..entries.len()).filter(|i| kind(entries[*i].data).is_some()).collect();
    let mut name = None;
    let mut roles: Vec<(&'static str, usize)> = Vec::new();

    for e in entries.iter().filter(|e| base_of(e.path).eq_ignore_ascii_case("theme.json")) {
        let Some((n, pairs)) = std::str::from_utf8(e.data).ok().and_then(from_theme_json) else { continue };
        name = name.or(n);
        for (role, file) in pairs {
            take(&role, find(entries, &cursors, dir_of(e.path), &file), &mut roles);
        }
    }
    for e in entries.iter().filter(|e| base_of(e.path).to_ascii_lowercase().ends_with(".inf")) {
        let text = String::from_utf8_lossy(e.data);
        let (n, pairs) = from_inf(&text);
        name = name.or(n);
        for (role, file) in pairs {
            take(&role, find(entries, &cursors, dir_of(e.path), &file), &mut roles);
        }
    }

    // Then the names: the exact name first, then a name that contains it.
    for exact in [true, false] {
        for (role, aliases) in ALIASES {
            if roles.iter().any(|(r, _)| *r == role) {
                continue;
            }
            let hit = cursors.iter().copied().find(|i| {
                let s = stem(entries[*i].path);
                !roles.iter().any(|(_, f)| f == i) && aliases.iter().any(|a| if exact { s == *a } else { a.len() >= 4 && s.contains(a) })
            });
            take(role, hit, &mut roles);
        }
    }

    roles.sort_by_key(|(r, _)| ALL_ROLES.iter().position(|x| x == r));
    Mapping { name, roles }
}

/// A pack name fit for the registry and the page: one line, 64 characters at most.
pub fn clean_name(name: &str) -> String {
    let name: String = name.chars().filter(|c| !c.is_control()).collect::<String>().trim().chars().take(64).collect();
    if name.is_empty() {
        "Imported pointer".into()
    } else {
        name
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ANI: &[u8] = b"RIFF\x10\0\0\0ACONanih....";
    const CUR: &[u8] = &[0, 0, 2, 0, 1, 0, 32, 32];

    fn roles(m: &Mapping, entries: &[PackEntry]) -> Vec<(String, String)> {
        m.roles.iter().map(|(r, i)| (r.to_string(), entries[*i].path.to_string())).collect()
    }

    #[test]
    fn kind_reads_the_bytes() {
        assert_eq!(kind(ANI), Some(Kind::Ani));
        assert_eq!(kind(CUR), Some(Kind::Cur));
        assert_eq!(kind(b"MZ\x90\0\x03\0\0\0\x04\0\0\0"), None);
        assert_eq!(kind(&[0, 0, 1, 0, 1, 0, 32]), None, "an .ico is not a pointer");
        assert_eq!(kind(&[0, 0, 2, 0, 0, 0, 0]), None, "no pictures");
    }

    #[test]
    fn theme_json_like_cursori() {
        let theme = br#"{"version":1,"themeName":"demonwing","displayName":"Demonwing Charm","cursors":[
            {"role":"Arrow","fileName":"Normal.ani","byteLength":18},
            {"role":"Hand","fileName":"Link.ani","byteLength":18},
            {"role":"Pin","fileName":"Location.ani","byteLength":18},
            {"role":"Bogus","fileName":"Normal.ani","byteLength":18}]}"#;
        let entries = [
            PackEntry { path: "Curseur/Linux/data/cursors/Normal.ani", data: ANI },
            PackEntry { path: "Curseur/Windows/data/theme.json", data: theme },
            PackEntry { path: "Curseur/Windows/data/Normal.ani", data: ANI },
            PackEntry { path: "Curseur/Windows/data/link.ani", data: ANI },
            PackEntry { path: "Curseur/Windows/data/Location.ani", data: ANI },
            PackEntry { path: "Curseur/Windows/data/Text.ani", data: ANI },
        ];
        let m = map(&entries);
        assert_eq!(m.name.as_deref(), Some("Demonwing Charm"));
        assert_eq!(
            roles(&m, &entries),
            [
                ("Arrow".into(), "Curseur/Windows/data/Normal.ani".into()),
                ("IBeam".into(), "Curseur/Windows/data/Text.ani".into()),
                ("Hand".into(), "Curseur/Windows/data/link.ani".into()),
                ("Pin".into(), "Curseur/Windows/data/Location.ani".into()),
            ]
        );
    }

    #[test]
    fn inf_scheme_line_and_strings() {
        let inf = br#"[Version]
signature="$CHICAGO$"
[Scheme.Reg]
HKCU,"Control Panel\Cursors\Schemes","%SCHEME_NAME%",,"%10%\%CUR_DIR%\%pointer%,%10%\%CUR_DIR%\%help%,,,,,,,,,,,,,%10%\%CUR_DIR%\%link%"
[Strings]
CUR_DIR = "Cursors\Glass"
SCHEME_NAME = "Glass pointers"
pointer = "glass arrow.cur" ; the main one
help = "glass help.cur"
link = "glass hand.ani"
"#;
        let entries = [
            PackEntry { path: "Glass/install.inf", data: inf },
            PackEntry { path: "Glass/glass arrow.cur", data: CUR },
            PackEntry { path: "Glass/glass help.cur", data: CUR },
            PackEntry { path: "Glass/glass hand.ani", data: ANI },
        ];
        let m = map(&entries);
        assert_eq!(m.name.as_deref(), Some("Glass pointers"));
        assert_eq!(
            roles(&m, &entries),
            [
                ("Arrow".into(), "Glass/glass arrow.cur".into()),
                ("Help".into(), "Glass/glass help.cur".into()),
                ("Hand".into(), "Glass/glass hand.ani".into()),
            ]
        );
    }

    #[test]
    fn inf_lines_per_pointer() {
        let inf = b"[Wreg]\r\nHKCU,\"Control Panel\\Cursors\",Arrow,0x00020000,\"%10%\\Cursors\\%a%\"\r\nHKCU,\"Control Panel\\Cursors\",Wait,0x00020000,\"%10%\\Cursors\\spin.ani\"\r\n[Strings]\r\na=\"main.cur\"\r\n";
        let entries = [
            PackEntry { path: "P/x.inf", data: inf },
            PackEntry { path: "P/main.cur", data: CUR },
            PackEntry { path: "P/spin.ani", data: ANI },
        ];
        let m = map(&entries);
        assert_eq!(roles(&m, &entries), [("Arrow".into(), "P/main.cur".into()), ("Wait".into(), "P/spin.ani".into())]);
    }

    #[test]
    fn names_alone() {
        let entries = [
            PackEntry { path: "p/Normal Select.cur", data: CUR },
            PackEntry { path: "p/Diagonal2.cur", data: CUR },
            PackEntry { path: "p/Diagonal1.cur", data: CUR },
            PackEntry { path: "p/03-Busy.ani", data: ANI },
            PackEntry { path: "p/Unavailable.cur", data: CUR },
            PackEntry { path: "p/notes.cur", data: b"not a pointer" },
            PackEntry { path: "p/readme.txt", data: b"hi" },
        ];
        let m = map(&entries);
        assert_eq!(m.name, None);
        assert_eq!(
            roles(&m, &entries),
            [
                ("Arrow".into(), "p/Normal Select.cur".into()),
                ("Wait".into(), "p/03-Busy.ani".into()),
                ("No".into(), "p/Unavailable.cur".into()),
                ("SizeNWSE".into(), "p/Diagonal1.cur".into()),
                ("SizeNESW".into(), "p/Diagonal2.cur".into()),
            ]
        );
    }

    #[test]
    fn names_are_cleaned() {
        assert_eq!(clean_name("  Glass\n"), "Glass");
        assert_eq!(clean_name("\u{7}"), "Imported pointer");
        assert_eq!(clean_name(&"x".repeat(100)).len(), 64);
    }
}
