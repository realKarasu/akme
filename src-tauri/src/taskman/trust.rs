//! Trust from facts only: who signed the file, where it lives, whether it is a service or starts
//! with Windows. Nothing here guesses from a name alone, except for the few system names a fake
//! would borrow.

use super::{is_pseudo, Trust, TrustLevel};

/// What Windows said about the file's signature.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Signature {
    Valid {
        signer: String,
    },
    Unsigned,
    /// Signed, but the signature does not hold: changed file, revoked or untrusted certificate.
    Invalid {
        why: String,
    },
    /// The file could not be opened to check.
    Unknown,
}

/// The kind of folder a file sits in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Windows,
    ProgramFiles,
    Temp,
    Downloads,
    AppData,
    Other,
}

/// Folders to compare with, in lower case. Filled from the environment on Windows.
#[derive(Clone, Debug, Default)]
pub struct Dirs {
    pub windows: Vec<String>,
    pub program_files: Vec<String>,
    pub temp: Vec<String>,
    pub downloads: Vec<String>,
    pub appdata: Vec<String>,
}

pub fn place_of(path: &str, dirs: &Dirs) -> Place {
    let p = path.to_lowercase().replace('/', "\\");
    let under = |list: &[String]| {
        list.iter().any(|d| {
            let d = d.trim_end_matches('\\');
            !d.is_empty() && p.len() > d.len() && p.starts_with(d) && p.as_bytes()[d.len()] == b'\\'
        })
    };
    // Temp sits inside AppData, so it goes first.
    if under(&dirs.temp) {
        Place::Temp
    } else if under(&dirs.downloads) {
        Place::Downloads
    } else if under(&dirs.windows) {
        Place::Windows
    } else if under(&dirs.program_files) {
        Place::ProgramFiles
    } else if under(&dirs.appdata) {
        Place::AppData
    } else {
        Place::Other
    }
}

pub struct Facts {
    /// File name in lower case, such as "svchost.exe".
    pub name: String,
    /// None when Windows does not say where the file is (Akmē lacks the rights).
    pub path: Option<String>,
    pub place: Place,
    pub signature: Signature,
    pub service: bool,
    pub autostart: bool,
}

/// Names of Windows' own programs. One of these outside the Windows folder is a disguise.
const SYSTEM_NAMES: &[&str] = &[
    "svchost.exe",
    "csrss.exe",
    "lsass.exe",
    "smss.exe",
    "wininit.exe",
    "winlogon.exe",
    "services.exe",
    "explorer.exe",
    "dwm.exe",
    "spoolsv.exe",
    "taskhostw.exe",
    "conhost.exe",
    "rundll32.exe",
    "dllhost.exe",
    "ctfmon.exe",
    "sihost.exe",
    "fontdrvhost.exe",
    "runtimebroker.exe",
];

/// Publishers people know. Only used to word the reason, never to raise the level.
const KNOWN: &[&str] = &[
    "microsoft",
    "nvidia",
    "advanced micro devices",
    "amd ",
    "intel",
    "google",
    "mozilla",
    "valve",
    "discord",
    "epic games",
    "riot games",
    "logitech",
    "razer",
    "steelseries",
    "corsair",
    "realtek",
    "adobe",
    "apple",
    "oracle",
    "spotify",
    "dropbox",
    "zoom",
    "electronic arts",
    "ubisoft",
    "blizzard",
    "battle.net",
    "obs project",
    "brave",
    "opera",
    "asus",
    "msi",
    "gigabyte",
    "dell",
    "lenovo",
    "hp inc",
    "hewlett",
    "github",
    "jetbrains",
    "docker",
    "anthropic",
    "openai",
];

pub fn known_publisher(signer: &str) -> bool {
    let s = format!("{} ", signer.to_lowercase());
    KNOWN.iter().any(|k| s.contains(k))
}

fn place_words(place: Place) -> &'static str {
    match place {
        Place::Windows => "It lives in the Windows folder.",
        Place::ProgramFiles => "It lives in Program Files, where installers put programs.",
        Place::Temp => "It runs from a temporary folder, where programs rarely live.",
        Place::Downloads => "It runs from the Downloads folder.",
        Place::AppData => "It lives in AppData, a user folder many apps use.",
        Place::Other => "It lives outside the usual program folders.",
    }
}

/// Turns facts into a level and the reasons behind it.
pub fn judge(f: &Facts) -> Trust {
    use TrustLevel::*;
    if f.path.is_none() && is_pseudo(&f.name) {
        return Trust { level: Trusted, signer: None, reasons: vec!["Part of Windows itself, not a program on disk.".into()] };
    }
    let mut reasons = Vec::new();
    let Some(_) = &f.path else {
        reasons.push("Windows does not say where this file is. Run Akmē as administrator to check it.".into());
        return Trust { level: Check, signer: None, reasons };
    };

    let mut signer = None;
    let mut level = match &f.signature {
        Signature::Valid { signer: s } => {
            signer = Some(s.clone());
            reasons.push(if s.eq_ignore_ascii_case("Microsoft Windows") || s.eq_ignore_ascii_case("Microsoft Windows Publisher") {
                "Signed by Microsoft Windows.".to_string()
            } else if known_publisher(s) {
                format!("Signed by {s}, a known publisher.")
            } else {
                format!("Signed by {s}. The signature is valid.")
            });
            Trusted
        }
        Signature::Unsigned => {
            reasons.push("Not signed: nothing proves who made it.".into());
            Check
        }
        Signature::Invalid { why } => {
            reasons.push(format!("The signature does not hold: {why}"));
            Suspicious
        }
        Signature::Unknown => {
            reasons.push("The file could not be opened to check its signature.".into());
            Check
        }
    };
    reasons.push(place_words(f.place).into());

    let signed = matches!(f.signature, Signature::Valid { .. });
    let unsigned = matches!(f.signature, Signature::Unsigned);
    match f.place {
        Place::Temp | Place::Downloads if signed => level = level.max_with(Check),
        Place::Temp | Place::Downloads if unsigned => level = Suspicious,
        Place::Windows if unsigned => {
            reasons.push("Files in the Windows folder are normally signed.".into());
            level = Suspicious;
        }
        Place::AppData if unsigned && f.autostart => {
            reasons.push("It starts with Windows from a user folder without a signature.".into());
            level = Suspicious;
        }
        _ => {}
    }
    if SYSTEM_NAMES.contains(&f.name.as_str()) && f.place != Place::Windows {
        reasons.push("It has the name of a Windows program but sits outside the Windows folder.".into());
        level = Suspicious;
    }
    if f.service {
        reasons.push("It runs as a Windows service.".into());
    }
    if f.autostart {
        reasons.push("It starts with Windows.".into());
    }
    Trust { level, signer, reasons }
}

impl TrustLevel {
    fn rank(self) -> u8 {
        match self {
            TrustLevel::Trusted => 0,
            TrustLevel::Pending => 1,
            TrustLevel::Check => 2,
            TrustLevel::Suspicious => 3,
        }
    }

    /// The worse of the two.
    fn max_with(self, other: TrustLevel) -> TrustLevel {
        if other.rank() > self.rank() {
            other
        } else {
            self
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dirs() -> Dirs {
        Dirs {
            windows: vec![r"c:\windows".into()],
            program_files: vec![r"c:\program files".into(), r"c:\program files (x86)".into()],
            temp: vec![r"c:\users\a\appdata\local\temp\".into()],
            downloads: vec![r"c:\users\a\downloads".into()],
            appdata: vec![r"c:\users\a\appdata".into()],
        }
    }

    fn facts(path: &str, signature: Signature) -> Facts {
        let name = path.rsplit('\\').next().unwrap().to_lowercase();
        Facts { name, path: Some(path.into()), place: place_of(path, &dirs()), signature, service: false, autostart: false }
    }

    fn ms() -> Signature {
        Signature::Valid { signer: "Microsoft Windows".into() }
    }

    #[test]
    fn places() {
        let d = dirs();
        assert_eq!(place_of(r"C:\Windows\System32\svchost.exe", &d), Place::Windows);
        assert_eq!(place_of(r"C:\WindowsApps\x.exe", &d), Place::Other);
        assert_eq!(place_of(r"C:\Program Files (x86)\Steam\steam.exe", &d), Place::ProgramFiles);
        assert_eq!(place_of(r"C:\Users\a\AppData\Local\Temp\x\setup.exe", &d), Place::Temp);
        assert_eq!(place_of(r"C:\Users\a\AppData\Roaming\x.exe", &d), Place::AppData);
        assert_eq!(place_of(r"C:\Users\a\Downloads\tool.exe", &d), Place::Downloads);
        assert_eq!(place_of(r"D:\Games\game.exe", &d), Place::Other);
    }

    #[test]
    fn windows_file_signed_is_trusted() {
        let t = judge(&facts(r"C:\Windows\System32\svchost.exe", ms()));
        assert_eq!(t.level, TrustLevel::Trusted);
        assert_eq!(t.signer.as_deref(), Some("Microsoft Windows"));
        assert!(t.reasons[0].contains("Microsoft Windows"));
    }

    #[test]
    fn known_publisher_wording() {
        let t = judge(&facts(r"C:\Program Files\NVIDIA\app.exe", Signature::Valid { signer: "NVIDIA Corporation".into() }));
        assert_eq!(t.level, TrustLevel::Trusted);
        assert!(t.reasons[0].contains("known publisher"));
        let t = judge(&facts(r"C:\Program Files\X\x.exe", Signature::Valid { signer: "Tiny Soft".into() }));
        assert_eq!(t.level, TrustLevel::Trusted);
        assert!(!t.reasons[0].contains("known publisher"));
    }

    #[test]
    fn signed_in_downloads_is_check() {
        let t = judge(&facts(r"C:\Users\a\Downloads\setup.exe", Signature::Valid { signer: "Valve Corp.".into() }));
        assert_eq!(t.level, TrustLevel::Check);
    }

    #[test]
    fn unsigned_cases() {
        assert_eq!(judge(&facts(r"D:\Games\game.exe", Signature::Unsigned)).level, TrustLevel::Check);
        assert_eq!(judge(&facts(r"C:\Users\a\AppData\Local\Temp\a.exe", Signature::Unsigned)).level, TrustLevel::Suspicious);
        assert_eq!(judge(&facts(r"C:\Windows\System32\odd.exe", Signature::Unsigned)).level, TrustLevel::Suspicious);
        let mut f = facts(r"C:\Users\a\AppData\Roaming\up.exe", Signature::Unsigned);
        assert_eq!(judge(&f).level, TrustLevel::Check);
        f.autostart = true;
        let t = judge(&f);
        assert_eq!(t.level, TrustLevel::Suspicious);
        assert!(t.reasons.iter().any(|r| r == "It starts with Windows."));
    }

    #[test]
    fn invalid_signature_is_suspicious() {
        let t = judge(&facts(r"C:\Program Files\X\x.exe", Signature::Invalid { why: "the file was changed after signing.".into() }));
        assert_eq!(t.level, TrustLevel::Suspicious);
    }

    #[test]
    fn disguised_system_name() {
        let t = judge(&facts(r"C:\Users\a\AppData\Roaming\svchost.exe", Signature::Valid { signer: "Someone".into() }));
        assert_eq!(t.level, TrustLevel::Suspicious);
    }

    #[test]
    fn pseudo_and_unreadable() {
        let f = Facts {
            name: "registry".into(),
            path: None,
            place: Place::Other,
            signature: Signature::Unknown,
            service: false,
            autostart: false,
        };
        assert_eq!(judge(&f).level, TrustLevel::Trusted);
        let f = Facts {
            name: "mystery.exe".into(),
            path: None,
            place: Place::Other,
            signature: Signature::Unknown,
            service: false,
            autostart: false,
        };
        let t = judge(&f);
        assert_eq!(t.level, TrustLevel::Check);
        assert!(t.reasons[0].contains("administrator"));
    }

    #[test]
    fn service_reason() {
        let mut f = facts(r"C:\Windows\System32\svchost.exe", ms());
        f.service = true;
        assert!(judge(&f).reasons.iter().any(|r| r.contains("service")));
    }
}
