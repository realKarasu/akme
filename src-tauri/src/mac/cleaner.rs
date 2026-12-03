//! The Clean page on macOS: caches, temporary files, logs and crash reports in the home folder,
//! plus the Trash. Everything here belongs to the person, so nothing needs administrator.
//!
//! Folders of other apps' sandboxes (~/Library/Containers, Group Containers) are never read:
//! macOS would ask "Akmē would like to access data from other apps" for each of them. Apple's
//! own caches (com.apple.*) stay too, iCloud and system services keep state there.

use crate::sweep::{self, children, chromium, chromium_profile, CleanReport, CleanResult, Spot, Target, DAY};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// Folders of ~/Library/Caches that a line of their own already covers.
const CLAIMED: [&str; 18] = [
    "Google",
    "BraveSoftware",
    "Microsoft Edge",
    "Vivaldi",
    "com.operasoftware.Opera",
    "com.operasoftware.OperaGX",
    "Firefox",
    "Arc",
    "company.thebrowser.Browser",
    "com.spotify.client",
    "Homebrew",
    "pip",
    "Yarn",
    "go-build",
    "CocoaPods",
    "com.valvesoftware.steam",
    "node-gyp",
    "ms-playwright",
];

fn home() -> Option<PathBuf> {
    std::env::var_os("HOME").filter(|h| !h.is_empty()).map(PathBuf::from)
}

fn all(dirs: impl IntoIterator<Item = Option<PathBuf>>) -> Vec<Spot> {
    dirs.into_iter().flatten().map(Spot::all).collect()
}

/// Spots are not Clone, so lists are joined by moving them.
fn cat<const N: usize>(parts: [Vec<Spot>; N]) -> Vec<Spot> {
    parts.into_iter().flatten().collect()
}

fn any(_: &str) -> bool {
    true
}

/// The caches of every app that has no line of its own. Files used in the last day stay, so an
/// app that is open keeps what it is working with.
fn app_caches(caches: &Path) -> Vec<Spot> {
    let mut dirs = children(caches, |n| !n.starts_with("com.apple.") && !CLAIMED.contains(&n));
    // Google keeps other apps' caches next to Chrome's.
    dirs.extend(children(&caches.join("Google"), |n| n != "Chrome"));
    dirs.into_iter().map(|d| Spot::older(d, DAY)).collect()
}

fn targets() -> Vec<Target> {
    let Some(h) = home() else { return Vec::new() };
    let lib = h.join("Library");
    let caches = lib.join("Caches");
    let support = lib.join("Application Support");
    let c = |p: &str| Some(caches.join(p));
    let s = |p: &str| Some(support.join(p));

    let mut list = vec![
        Target {
            id: "appCaches",
            group: "system",
            title: "App caches",
            desc: "Files apps keep to open and load faster. Only those unused for a day go, apps make them again.",
            suggested: true,
            admin: false,
            app: None,
            spots: app_caches(&caches),
        },
        Target {
            id: "temp",
            group: "system",
            title: "Temporary files",
            desc: "Files apps leave in your temporary folder. Only those older than a day go.",
            suggested: true,
            admin: false,
            app: None,
            spots: vec![Spot::older(std::env::temp_dir(), DAY)],
        },
        Target {
            id: "logs",
            group: "system",
            title: "Logs",
            desc: "Activity logs apps write in your Library. Only those older than a week go.",
            suggested: true,
            admin: false,
            app: None,
            spots: {
                let logs = lib.join("Logs");
                let mut v: Vec<Spot> = children(&logs, |n| n != "DiagnosticReports").into_iter().map(|d| Spot::older(d, 7 * DAY)).collect();
                v.push(Spot { dir: logs, min_age: 7 * DAY, deep: false, only: any });
                v
            },
        },
        Target {
            id: "crashReports",
            group: "system",
            title: "Crash reports",
            desc: "Reports macOS keeps after an app or a game crashed.",
            suggested: true,
            admin: false,
            app: None,
            spots: all([Some(lib.join("Logs").join("DiagnosticReports"))]),
        },
        Target {
            id: "deviceUpdates",
            group: "system",
            title: "iPhone and iPad updates",
            desc: "System updates Finder downloaded for a phone or tablet. It downloads them again when needed.",
            suggested: true,
            admin: false,
            app: None,
            spots: all([Some(lib.join("iTunes").join("iPhone Software Updates")), Some(lib.join("iTunes").join("iPad Software Updates"))]),
        },
        Target {
            id: "trash",
            group: "system",
            title: "Trash",
            desc: "Everything you moved to the Trash. It cannot be brought back after this.",
            suggested: false,
            admin: false,
            app: None,
            spots: all([Some(h.join(".Trash"))]),
        },
    ];

    let firefox: Vec<Spot> = all([c("Firefox")]);
    let browsers: [(&str, &str, &[&str], Vec<Spot>); 8] = [
        ("chrome", "Chrome", &["Google Chrome"], cat([all([c("Google/Chrome")]), chromium(s("Google/Chrome"))])),
        ("edge", "Edge", &["Microsoft Edge"], cat([all([c("Microsoft Edge")]), chromium(s("Microsoft Edge"))])),
        ("brave", "Brave", &["Brave Browser"], cat([all([c("BraveSoftware/Brave-Browser")]), chromium(s("BraveSoftware/Brave-Browser"))])),
        ("vivaldi", "Vivaldi", &["Vivaldi"], cat([all([c("Vivaldi")]), chromium(s("Vivaldi"))])),
        (
            "opera",
            "Opera",
            &["Opera", "Opera GX"],
            cat([
                all([c("com.operasoftware.Opera"), c("com.operasoftware.OperaGX")]),
                chromium(s("com.operasoftware.Opera")),
                chromium(s("com.operasoftware.OperaGX")),
            ]),
        ),
        ("arc", "Arc", &["Arc"], cat([all([c("Arc"), c("company.thebrowser.Browser")]), chromium(s("Arc/User Data"))])),
        ("firefox", "Firefox", &["firefox"], firefox),
        // Safari's cache only opens with Full Disk Access.
        ("safari", "Safari", &["Safari"], all([c("com.apple.Safari")])),
    ];
    for (id, name, procs, spots) in browsers {
        list.push(Target {
            id,
            group: "browsers",
            title: name,
            desc: "Cached pages and pictures. History, passwords and cookies stay.",
            suggested: true,
            admin: false,
            app: Some((name, procs)),
            spots,
        });
    }

    let steam = support.join("Steam");
    list.extend([
        Target {
            id: "discord",
            group: "apps",
            title: "Discord",
            desc: "Cached pictures, emojis and videos from your chats.",
            suggested: true,
            admin: false,
            app: Some(("Discord", &["Discord", "Discord PTB", "Discord Canary"])),
            spots: ["discord", "discordptb", "discordcanary"].iter().flat_map(|d| chromium_profile(&support.join(d))).collect(),
        },
        Target {
            id: "steam",
            group: "apps",
            title: "Steam",
            desc: "Store and library page cache, old logs and crash dumps. Games and saves stay.",
            suggested: true,
            admin: false,
            app: Some(("Steam", &["steam_osx", "Steam Helper"])),
            spots: {
                let mut v = all([
                    Some(steam.join("appcache").join("httpcache")),
                    Some(steam.join("config").join("htmlcache")),
                    Some(steam.join("dumps")),
                    c("com.valvesoftware.steam"),
                ]);
                v.push(Spot::older(steam.join("logs"), DAY));
                v
            },
        },
        Target {
            id: "spotify",
            group: "apps",
            title: "Spotify",
            desc: "Songs kept to play them faster. Downloads for offline listening stay.",
            suggested: true,
            admin: false,
            app: Some(("Spotify", &["Spotify"])),
            spots: all([c("com.spotify.client"), s("Spotify/PersistentCache")]),
        },
        Target {
            id: "chatApps",
            group: "apps",
            title: "Teams and Slack",
            desc: "Cached pictures and pages from your chats.",
            suggested: true,
            admin: false,
            app: Some(("Teams or Slack", &["Microsoft Teams", "MSTeams", "Slack"])),
            spots: [support.join("Microsoft/Teams"), support.join("Slack")].iter().flat_map(|d| chromium_profile(d)).collect(),
        },
        Target {
            id: "xcode",
            group: "dev",
            title: "Xcode build files",
            desc: "Derived data and simulator caches. Xcode builds them again, the next build takes longer.",
            suggested: false,
            admin: false,
            app: Some(("Xcode", &["Xcode"])),
            spots: all([Some(lib.join("Developer/Xcode/DerivedData")), Some(lib.join("Developer/CoreSimulator/Caches"))]),
        },
        Target {
            id: "deviceSupport",
            group: "dev",
            title: "Xcode device support",
            desc: "Debug files Xcode copied from each iPhone or iPad it saw. It copies them again the next time one is plugged in.",
            suggested: false,
            admin: false,
            app: Some(("Xcode", &["Xcode"])),
            spots: all([
                Some(lib.join("Developer/Xcode/iOS DeviceSupport")),
                Some(lib.join("Developer/Xcode/watchOS DeviceSupport")),
                Some(lib.join("Developer/Xcode/tvOS DeviceSupport")),
            ]),
        },
        Target {
            id: "devCaches",
            group: "dev",
            title: "Package caches",
            desc: "Downloads kept by Homebrew, npm, Yarn, pip, CocoaPods, Cargo and Go. Projects keep working, the next install downloads again.",
            suggested: false,
            admin: false,
            app: None,
            spots: all([
                c("Homebrew"),
                c("Yarn"),
                c("pip"),
                c("go-build"),
                c("CocoaPods"),
                c("node-gyp"),
                Some(h.join(".npm/_cacache")),
                Some(h.join(".cargo/registry/cache")),
            ]),
        },
    ]);
    list
}

/// Lower-case names of every running program, from `ps`.
fn running() -> HashSet<String> {
    let Ok(out) = std::process::Command::new("/bin/ps").args(["-axo", "comm="]).output() else { return HashSet::new() };
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| Path::new(l.trim()).file_name().map(|n| n.to_string_lossy().to_lowercase()))
        .collect()
}

/// Whether Akmē may read what macOS keeps behind Full Disk Access. The privacy database only
/// opens with it.
pub fn full_disk_access() -> bool {
    std::fs::File::open("/Library/Application Support/com.apple.TCC/TCC.db").is_ok()
}

/// Everything the page can clean, with its size today. Empty items are left out.
pub fn scan() -> CleanReport {
    CleanReport { items: sweep::report(targets(), &running(), false), admin: false, full_disk_access: Some(full_disk_access()) }
}

/// Cleans the items with these ids.
pub fn run(ids: &[String]) -> CleanResult {
    let mut res = CleanResult::default();
    sweep::clean(targets(), ids, false, &mut res);
    res
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_caches_leave_apple_and_claimed_folders() {
        let root = std::env::temp_dir().join(format!("akme-mac-caches-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for d in ["com.apple.bird", "Homebrew", "Google/Chrome", "Google/DriveFS", "com.example.app"] {
            std::fs::create_dir_all(root.join(d)).unwrap();
        }
        let mut got: Vec<String> =
            app_caches(&root).iter().map(|s| s.dir.strip_prefix(&root).unwrap().display().to_string().replace('\\', "/")).collect();
        let _ = std::fs::remove_dir_all(&root);
        got.sort();
        assert_eq!(got, ["Google/DriveFS", "com.example.app"]);
    }

    /// Prints what the page would show on this Mac. Run with `cargo test scan_here -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn scan_here() {
        let r = scan();
        for i in &r.items {
            println!("{:<10} {:<28} {:>9.1} MB {:>7} files open:{:?}", i.group, i.title, i.bytes as f64 / 1e6, i.files, i.open);
        }
        println!("full disk access {:?}", r.full_disk_access);
    }
}
