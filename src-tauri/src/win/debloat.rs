//! Windows debloat: switches that quiet Windows down (tracking, ads, AI helpers, preinstalled
//! apps, a few services). The list is gathered from what the open-source tools Win11Debloat,
//! Chris Titus Tech's WinUtil and Sophia Script change, written again here: every switch is
//! a registry value, a service start type or an app removal, read live from Windows.
//!
//! Before a registry value or a service changes, the old value goes to
//! %APPDATA%\Akmē\debloat-backup.json, so it can be put back. Removed apps are the only thing
//! Akmē cannot put back: they install again from the Microsoft Store.

use super::optimizer::RegData;
use crate::settings::{data_dir, write_json_atomic};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::os::windows::process::CommandExt;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::Shell::IsUserAnAdmin;
use windows::Win32::UI::WindowsAndMessaging::{SendMessageTimeoutW, HWND_BROADCAST, SMTO_ABORTIFHUNG, WM_SETTINGCHANGE};
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ};
use winreg::RegKey;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// A registry value: a number, a text, or no value at all.
#[derive(Clone, Copy, Debug, PartialEq)]
enum V {
    D(u32),
    S(&'static str),
    Gone,
}

/// One registry value of a switch. `off` is what Windows has out of the box.
struct Reg {
    /// HKEY_LOCAL_MACHINE (needs administrator), else HKEY_CURRENT_USER.
    machine: bool,
    path: &'static str,
    name: &'static str,
    on: V,
    off: V,
}

enum Kind {
    Reg(&'static [Reg]),
    /// Services set to disabled, with their start type out of the box.
    Services(&'static [(&'static str, u32)]),
    /// Store apps removed for this user, by package name (`*` matches anything).
    Apps(&'static [&'static str]),
    /// A key under HKEY_CURRENT_USER that only has to exist: `key` is made with an empty
    /// default value, and undoing deletes `root` with everything under it.
    Key {
        root: &'static str,
        key: &'static str,
    },
}

struct Item {
    id: &'static str,
    category: &'static str,
    title: &'static str,
    desc: &'static str,
    /// 1 minimal, 2 recommended, 3 advanced, 4 only when ticked by hand.
    level: u8,
    /// When the change shows: "" at once, "explorer", "signout" or "restart".
    after: &'static str,
    kind: Kind,
}

macro_rules! u {
    ($path:expr, $name:expr, $on:expr, $off:expr) => {
        Reg { machine: false, path: $path, name: $name, on: $on, off: $off }
    };
}
macro_rules! m {
    ($path:expr, $name:expr, $on:expr, $off:expr) => {
        Reg { machine: true, path: $path, name: $name, on: $on, off: $off }
    };
}
macro_rules! item {
    ($id:expr, $cat:expr, $level:expr, $after:expr, $title:expr, $desc:expr, $kind:expr) => {
        Item { id: $id, category: $cat, title: $title, desc: $desc, level: $level, after: $after, kind: $kind }
    };
}

use Kind::{Apps, Services};
use V::{Gone, D, S};

const CDM: &str = r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager";
const ADVANCED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";
const SEARCH: &str = r"Software\Microsoft\Windows\CurrentVersion\Search";
const EDGE: &str = r"Software\Policies\Microsoft\Edge";
const WINDOWS_AI: &str = r"Software\Policies\Microsoft\Windows\WindowsAI";
const PAINT: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\Paint";
const INPUT: &str = r"Software\Microsoft\InputPersonalization";

static ITEMS: &[Item] = &[
    // ---------------- privacy ----------------
    item!(
        "telemetry", "privacy", 1, "",
        "Send only required diagnostic data",
        "Windows stops sending optional data about how you use apps and websites. The required part cannot be turned off on Home and Pro.",
        Kind::Reg(&[m!(r"SOFTWARE\Policies\Microsoft\Windows\DataCollection", "AllowTelemetry", D(0), Gone)])
    ),
    item!(
        "advertisingId", "privacy", 1, "",
        "Advertising ID off",
        "Apps can no longer use your advertising ID to show ads based on what you do.",
        Kind::Reg(&[u!(r"Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo", "Enabled", D(0), D(1))])
    ),
    item!(
        "tailored", "privacy", 1, "",
        "No tailored experiences",
        "Microsoft stops using your diagnostic data for tips, ads and recommendations made for you.",
        Kind::Reg(&[u!(r"Software\Microsoft\Windows\CurrentVersion\Privacy", "TailoredExperiencesWithDiagnosticDataEnabled", D(0), D(1))])
    ),
    item!(
        "feedback", "privacy", 1, "",
        "No feedback requests",
        "Windows stops asking what you think of it.",
        Kind::Reg(&[u!(r"Software\Microsoft\Siuf\Rules", "NumberOfSIUFInPeriod", D(0), Gone)])
    ),
    item!(
        "inking", "privacy", 1, "",
        "No typing and handwriting collection",
        "What you type and write is no longer collected to build a personal dictionary.",
        Kind::Reg(&[
            u!(INPUT, "RestrictImplicitInkCollection", D(1), D(0)),
            u!(INPUT, "RestrictImplicitTextCollection", D(1), D(0)),
            u!(r"Software\Microsoft\InputPersonalization\TrainedDataStore", "HarvestContacts", D(0), D(1)),
            u!(r"Software\Microsoft\Personalization\Settings", "AcceptedPrivacyPolicy", D(0), D(1)),
        ])
    ),
    item!(
        "languageList", "privacy", 1, "",
        "Websites do not see your language list",
        "Websites no longer read the languages installed on this PC to pick their content.",
        Kind::Reg(&[u!(r"Control Panel\International\User Profile", "HttpAcceptLanguageOptOut", D(1), Gone)])
    ),
    item!(
        "activityHistory", "privacy", 2, "restart",
        "No activity history",
        "Windows stops keeping the list of apps and files you opened, and stops sending it to Microsoft.",
        Kind::Reg(&[
            m!(r"SOFTWARE\Policies\Microsoft\Windows\System", "PublishUserActivities", D(0), Gone),
            m!(r"SOFTWARE\Policies\Microsoft\Windows\System", "UploadUserActivities", D(0), Gone),
        ])
    ),
    item!(
        "appLaunches", "privacy", 2, "",
        "No app launch tracking",
        "Windows stops counting which apps you start. The most used list in Start stays empty.",
        Kind::Reg(&[u!(ADVANCED, "Start_TrackProgs", D(0), D(1))])
    ),
    item!(
        "errorReports", "privacy", 3, "",
        "No error reports",
        "Crash reports are no longer sent to Microsoft. Windows also stops looking for a fix after a crash.",
        Kind::Reg(&[u!(r"Software\Microsoft\Windows\Windows Error Reporting", "Disabled", D(1), Gone)])
    ),
    item!(
        "location", "privacy", 4, "",
        "Location off for the whole PC",
        "No app can ask where the PC is. Weather, maps and Find my device stop working.",
        Kind::Reg(&[m!(
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\location",
            "Value",
            S("Deny"),
            S("Allow")
        )])
    ),
    // ---------------- ads and suggestions ----------------
    item!(
        "startSuggestions", "ads", 1, "",
        "No suggested apps in Start",
        "Start stops showing apps from the Store you never installed.",
        Kind::Reg(&[u!(CDM, "SystemPaneSuggestionsEnabled", D(0), D(1)), u!(CDM, "SubscribedContent-338388Enabled", D(0), D(1))])
    ),
    item!(
        "silentApps", "ads", 1, "",
        "No apps installed behind your back",
        "Windows stops installing promoted apps and games by itself.",
        Kind::Reg(&[
            u!(CDM, "SilentInstalledAppsEnabled", D(0), D(1)),
            u!(CDM, "PreInstalledAppsEnabled", D(0), D(1)),
            u!(CDM, "PreInstalledAppsEverEnabled", D(0), D(1)),
            u!(CDM, "OemPreInstalledAppsEnabled", D(0), D(1)),
        ])
    ),
    item!(
        "tips", "ads", 1, "",
        "No tips and suggestions",
        "No more notifications with tips, tricks and things to try in Windows.",
        Kind::Reg(&[u!(CDM, "SoftLandingEnabled", D(0), D(1)), u!(CDM, "SubscribedContent-338389Enabled", D(0), D(1))])
    ),
    item!(
        "welcome", "ads", 1, "",
        "No welcome screen after updates",
        "The full screen tour of new features after an update no longer shows.",
        Kind::Reg(&[u!(CDM, "SubscribedContent-310093Enabled", D(0), D(1))])
    ),
    item!(
        "lockTips", "ads", 1, "",
        "No tips on the lock screen",
        "The lock screen shows your picture without fun facts and tips on top.",
        Kind::Reg(&[u!(CDM, "RotatingLockScreenOverlayEnabled", D(0), D(1)), u!(CDM, "SubscribedContent-338387Enabled", D(0), D(1))])
    ),
    item!(
        "settingsSuggestions", "ads", 1, "",
        "No suggestions in Settings",
        "The Settings app stops showing suggested content and offers.",
        Kind::Reg(&[
            u!(CDM, "SubscribedContent-338393Enabled", D(0), D(1)),
            u!(CDM, "SubscribedContent-353694Enabled", D(0), D(1)),
            u!(CDM, "SubscribedContent-353696Enabled", D(0), D(1)),
        ])
    ),
    item!(
        "explorerAds", "ads", 1, "explorer",
        "No ads in File Explorer",
        "File Explorer stops showing offers from OneDrive and Microsoft 365.",
        Kind::Reg(&[u!(ADVANCED, "ShowSyncProviderNotifications", D(0), D(1))])
    ),
    item!(
        "finishSetup", "ads", 1, "",
        "No \"finish setting up\" screen",
        "Windows stops asking after sign in to finish setting up the PC with Microsoft services.",
        Kind::Reg(&[u!(r"Software\Microsoft\Windows\CurrentVersion\UserProfileEngagement", "ScoobeSystemSettingEnabled", D(0), D(1))])
    ),
    item!(
        "bingSearch", "ads", 1, "explorer",
        "No web results in Start search",
        "Searching in Start only looks at this PC: apps, files and settings, no Bing results.",
        Kind::Reg(&[
            u!(r"Software\Policies\Microsoft\Windows\Explorer", "DisableSearchBoxSuggestions", D(1), Gone),
            u!(SEARCH, "BingSearchEnabled", D(0), Gone),
        ])
    ),
    item!(
        "startRecommendations", "ads", 2, "explorer",
        "No recommendations in Start",
        "Start stops recommending tips, shortcuts and new apps.",
        Kind::Reg(&[u!(ADVANCED, "Start_IrisRecommendations", D(0), D(1))])
    ),
    item!(
        "accountNotifications", "ads", 2, "explorer",
        "No account notifications in Start",
        "Start stops reminding you to back up to OneDrive or sign in to a Microsoft account.",
        Kind::Reg(&[u!(ADVANCED, "Start_AccountNotifications", D(0), D(1))])
    ),
    item!(
        "searchHighlights", "ads", 2, "",
        "No search highlights",
        "The search box loses its picture of the day and trending searches.",
        Kind::Reg(&[u!(r"Software\Microsoft\Windows\CurrentVersion\SearchSettings", "IsDynamicSearchBoxEnabled", D(0), D(1))])
    ),
    item!(
        "consumerFeatures", "ads", 2, "restart",
        "No promoted apps for new accounts",
        "Windows stops pinning and downloading promoted apps when an account is set up.",
        Kind::Reg(&[m!(r"SOFTWARE\Policies\Microsoft\Windows\CloudContent", "DisableWindowsConsumerFeatures", D(1), Gone)])
    ),
    // ---------------- AI ----------------
    item!(
        "recall", "ai", 1, "restart",
        "Recall off",
        "Windows does not take snapshots of your screen to search them later.",
        Kind::Reg(&[u!(WINDOWS_AI, "DisableAIDataAnalysis", D(1), Gone)])
    ),
    item!(
        "copilot", "ai", 2, "explorer",
        "Copilot off",
        "Turns Windows Copilot off and takes its button off the taskbar.",
        Kind::Reg(&[
            u!(r"Software\Policies\Microsoft\Windows\WindowsCopilot", "TurnOffWindowsCopilot", D(1), Gone),
            u!(ADVANCED, "ShowCopilotButton", D(0), D(1)),
        ])
    ),
    item!(
        "clickToDo", "ai", 2, "restart",
        "Click to Do off",
        "Windows stops reading what is on screen to offer AI actions on it.",
        Kind::Reg(&[u!(WINDOWS_AI, "DisableClickToDo", D(1), Gone)])
    ),
    item!(
        "edgeCopilot", "ai", 2, "",
        "No Copilot sidebar in Edge",
        "Edge loses its sidebar and the Copilot button. Edge then says it is managed by your organization.",
        Kind::Reg(&[u!(EDGE, "HubsSidebarEnabled", D(0), Gone)])
    ),
    item!(
        "paintAi", "ai", 3, "",
        "No AI in Paint",
        "Takes Cocreator, generative fill and Image Creator out of Paint.",
        Kind::Reg(&[
            m!(PAINT, "DisableCocreator", D(1), Gone),
            m!(PAINT, "DisableGenerativeFill", D(1), Gone),
            m!(PAINT, "DisableImageCreator", D(1), Gone),
        ])
    ),
    item!(
        "notepadAi", "ai", 3, "",
        "No AI in Notepad",
        "Takes the Copilot rewrite tools out of Notepad.",
        Kind::Reg(&[m!(r"SOFTWARE\Policies\WindowsNotepad", "DisableAIFeatures", D(1), Gone)])
    ),
    // ---------------- taskbar and Start ----------------
    item!(
        "widgets", "taskbar", 2, "restart",
        "Widgets off",
        "Takes the weather and news board off the taskbar and stops it from running.",
        Kind::Reg(&[m!(r"SOFTWARE\Policies\Microsoft\Dsh", "AllowNewsAndInterests", D(0), Gone)])
    ),
    item!(
        "endTask", "taskbar", 2, "",
        "End task in the taskbar menu",
        "Right click a program on the taskbar to close it when it hangs.",
        Kind::Reg(&[u!(
            r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced\TaskbarDeveloperSettings",
            "TaskbarEndTask",
            D(1),
            D(0)
        )])
    ),
    item!(
        "taskView", "taskbar", 3, "",
        "Hide the Task View button",
        "The button goes away. Win + Tab still opens Task View.",
        Kind::Reg(&[u!(ADVANCED, "ShowTaskViewButton", D(0), D(1))])
    ),
    item!(
        "searchBox", "taskbar", 4, "",
        "Hide the search box",
        "Takes the search box off the taskbar. The Windows key then typing still searches.",
        Kind::Reg(&[u!(SEARCH, "SearchboxTaskbarMode", D(0), D(2))])
    ),
    item!(
        "taskbarLeft", "taskbar", 4, "",
        "Start button on the left",
        "Puts Start and the taskbar icons on the left, like before Windows 11.",
        Kind::Reg(&[u!(ADVANCED, "TaskbarAl", D(0), D(1))])
    ),
    // ---------------- File Explorer ----------------
    item!(
        "fileExtensions", "explorer", 2, "explorer",
        "Show file extensions",
        "File names show their ending, like .exe or .jpg, so a program cannot pass for a picture.",
        Kind::Reg(&[u!(ADVANCED, "HideFileExt", D(0), D(1))])
    ),
    item!(
        "classicMenu", "explorer", 3, "explorer",
        "Full right click menu",
        "Right click shows the complete menu at once, without \"Show more options\".",
        Kind::Key {
            root: r"Software\Classes\CLSID\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}",
            key: r"Software\Classes\CLSID\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}\InprocServer32",
        }
    ),
    item!(
        "thisPc", "explorer", 3, "",
        "File Explorer opens on This PC",
        "New File Explorer windows open on your drives, not on Home.",
        Kind::Reg(&[u!(ADVANCED, "LaunchTo", D(1), Gone)])
    ),
    item!(
        "gallery", "explorer", 3, "explorer",
        "Hide Gallery in File Explorer",
        "Takes the Gallery entry out of the left side of File Explorer.",
        Kind::Reg(&[u!(
            r"Software\Classes\CLSID\{e88865ea-0e1c-4e20-9aa6-edcd0212c87c}",
            "System.IsPinnedToNameSpaceTree",
            D(0),
            Gone
        )])
    ),
    item!(
        "hiddenFiles", "explorer", 4, "explorer",
        "Show hidden files",
        "File Explorer shows hidden files and folders, like AppData.",
        Kind::Reg(&[u!(ADVANCED, "Hidden", D(1), D(2))])
    ),
    item!(
        "recentFiles", "explorer", 4, "explorer",
        "No recent files in File Explorer",
        "Home stops listing the files and folders you opened last.",
        Kind::Reg(&[
            u!(r"Software\Microsoft\Windows\CurrentVersion\Explorer", "ShowRecent", D(0), D(1)),
            u!(r"Software\Microsoft\Windows\CurrentVersion\Explorer", "ShowFrequent", D(0), D(1)),
        ])
    ),
    // ---------------- system ----------------
    item!(
        "deliveryOptimization", "system", 2, "",
        "Do not share updates with other PCs",
        "Windows stops using your connection to send updates to other PCs. Your own updates still come from Microsoft.",
        Kind::Reg(&[m!(r"SOFTWARE\Policies\Microsoft\Windows\DeliveryOptimization", "DODownloadMode", D(0), Gone)])
    ),
    item!(
        "edgeBackground", "system", 2, "",
        "Edge does not run in the background",
        "Edge stops starting with Windows and closes fully when you close it. Edge then says it is managed by your organization.",
        Kind::Reg(&[u!(EDGE, "StartupBoostEnabled", D(0), Gone), u!(EDGE, "BackgroundModeEnabled", D(0), Gone)])
    ),
    item!(
        "edgeShopping", "system", 2, "",
        "Edge without shopping and data sharing",
        "No coupons and price comparisons, no ads based on your browsing, no optional diagnostic data. Edge then says it is managed by your organization.",
        Kind::Reg(&[
            u!(EDGE, "EdgeShoppingAssistantEnabled", D(0), Gone),
            u!(EDGE, "ShowRecommendationsEnabled", D(0), Gone),
            u!(EDGE, "PersonalizationReportingEnabled", D(0), Gone),
            u!(EDGE, "DiagnosticData", D(0), Gone),
        ])
    ),
    item!(
        "longPaths", "system", 3, "",
        "Long file paths",
        "Programs that support it can use paths longer than 260 characters.",
        Kind::Reg(&[m!(r"SYSTEM\CurrentControlSet\Control\FileSystem", "LongPathsEnabled", D(1), D(0))])
    ),
    item!(
        "fastStartup", "system", 3, "",
        "Fast startup off",
        "Shut down really shuts down. Starting takes a little longer, and updates and drivers finish installing cleanly.",
        Kind::Reg(&[m!(r"SYSTEM\CurrentControlSet\Control\Session Manager\Power", "HiberbootEnabled", D(0), D(1))])
    ),
    item!(
        "driverUpdates", "system", 4, "",
        "No drivers from Windows Update",
        "Windows Update stops replacing your drivers. You install graphics and device drivers yourself.",
        Kind::Reg(&[m!(r"SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate", "ExcludeWUDriversInQualityUpdate", D(1), Gone)])
    ),
    // ---------------- services ----------------
    item!(
        "svcTelemetry", "services", 2, "restart",
        "Telemetry services",
        "Stops the two services that collect diagnostic data and send it to Microsoft.",
        Services(&[("DiagTrack", 2), ("dmwappushservice", 3)])
    ),
    item!(
        "svcMaps", "services", 3, "restart",
        "Offline maps service",
        "Stops the service that downloads maps for the Maps app.",
        Services(&[("MapsBroker", 2)])
    ),
    item!(
        "svcFax", "services", 3, "restart",
        "Fax service",
        "Stops the service for sending and receiving faxes.",
        Services(&[("Fax", 3)])
    ),
    item!(
        "svcRetailDemo", "services", 3, "restart",
        "Store demo service",
        "Stops the service made for PCs on display in shops.",
        Services(&[("RetailDemo", 3)])
    ),
    item!(
        "svcMediaSharing", "services", 3, "restart",
        "Media sharing service",
        "Stops Windows Media Player from sharing your music and videos on the network.",
        Services(&[("WMPNetworkSvc", 3)])
    ),
    item!(
        "svcXbox", "services", 4, "restart",
        "Xbox services",
        "Stops the Xbox sign in, cloud save and networking services. The Xbox app and Game Pass games stop working.",
        Services(&[("XblAuthManager", 3), ("XblGameSave", 3), ("XboxNetApiSvc", 3), ("XboxGipSvc", 3)])
    ),
    item!(
        "svcSysMain", "services", 4, "restart",
        "SysMain (Superfetch)",
        "Stops Windows from loading the programs you use often into memory ahead of time. Only worth it on a hard disk that stays busy.",
        Services(&[("SysMain", 2)])
    ),
    item!(
        "svcSearch", "services", 4, "restart",
        "Search indexing",
        "Stops Windows from indexing your files. Searching in Start and File Explorer gets much slower.",
        Services(&[("WSearch", 2)])
    ),
    // ---------------- apps ----------------
    item!("appNews", "apps", 1, "", "News, Money and Sports", "Microsoft's news apps.", Apps(&["Microsoft.BingNews", "Microsoft.BingFinance", "Microsoft.BingSports"])),
    item!("appSolitaire", "apps", 1, "", "Solitaire Collection", "Card games with ads.", Apps(&["Microsoft.MicrosoftSolitaireCollection"])),
    item!("appOfficeHub", "apps", 1, "", "Microsoft 365 app", "The shortcut app to Office on the web. Installed Office programs stay.", Apps(&["Microsoft.MicrosoftOfficeHub"])),
    item!("appTips", "apps", 1, "", "Tips", "The Get Started tour of Windows.", Apps(&["Microsoft.Getstarted"])),
    item!("appFeedback", "apps", 1, "", "Feedback Hub", "The app for sending feedback to Microsoft.", Apps(&["Microsoft.WindowsFeedbackHub"])),
    item!("appCortana", "apps", 1, "", "Cortana", "The old voice assistant, no longer supported.", Apps(&["Microsoft.549981C3F5F10"])),
    item!("appSkype", "apps", 1, "", "Skype", "The preinstalled Skype app.", Apps(&["Microsoft.SkypeApp"])),
    item!(
        "app3d", "apps", 1, "",
        "3D Viewer, Print 3D and Mixed Reality",
        "Old 3D and headset apps.",
        Apps(&["Microsoft.Microsoft3DViewer", "Microsoft.Print3D", "Microsoft.MixedReality.Portal"])
    ),
    item!(
        "appPromoted", "apps", 1, "",
        "Promoted games and LinkedIn",
        "Candy Crush and the other games Windows adds to Start, and the LinkedIn app.",
        Apps(&["king.com.*", "*.LinkedInforWindows", "*BubbleWitch*", "*FarmVille*", "*MarchofEmpires*", "*RoyalRevolt*", "*HiddenCity*"])
    ),
    item!("appCopilot", "apps", 2, "", "Copilot app", "Microsoft's AI chat app.", Apps(&["Microsoft.Copilot", "Microsoft.Windows.Ai.Copilot.Provider"])),
    item!("appBingSearch", "apps", 2, "", "Bing Search", "The app behind web results in Start search.", Apps(&["Microsoft.BingSearch"])),
    item!("appWeather", "apps", 2, "", "Weather", "The Weather app.", Apps(&["Microsoft.BingWeather"])),
    item!("appGetHelp", "apps", 2, "", "Get Help", "Microsoft's support chat app.", Apps(&["Microsoft.GetHelp"])),
    item!("appPeople", "apps", 2, "", "People", "The old contacts app.", Apps(&["Microsoft.People"])),
    item!("appClipchamp", "apps", 2, "", "Clipchamp", "Microsoft's video editor.", Apps(&["Clipchamp.Clipchamp"])),
    item!("appTodo", "apps", 2, "", "To Do", "Microsoft's task list app.", Apps(&["Microsoft.Todos"])),
    item!("appPowerAutomate", "apps", 2, "", "Power Automate", "The app for recording and running office automations.", Apps(&["Microsoft.PowerAutomateDesktop"])),
    item!("appMaps", "apps", 2, "", "Maps", "The Windows Maps app.", Apps(&["Microsoft.WindowsMaps"])),
    item!("appTeams", "apps", 2, "", "Teams", "The personal Microsoft Teams app.", Apps(&["MicrosoftTeams", "MSTeams"])),
    item!("appOneNote", "apps", 2, "", "OneNote for Windows 10", "The old Store version of OneNote.", Apps(&["Microsoft.Office.OneNote"])),
    item!("appDevHome", "apps", 2, "", "Dev Home", "Microsoft's dashboard for developers.", Apps(&["Microsoft.Windows.DevHome"])),
    item!("appFamily", "apps", 2, "", "Family", "The Microsoft Family Safety app.", Apps(&["MicrosoftCorporationII.MicrosoftFamily"])),
    item!("appQuickAssist", "apps", 3, "", "Quick Assist", "The app for getting or giving help over a remote connection.", Apps(&["MicrosoftCorporationII.QuickAssist"])),
    item!("appMovies", "apps", 3, "", "Movies and TV", "Microsoft's video shop and player.", Apps(&["Microsoft.ZuneVideo"])),
    item!("appPhoneLink", "apps", 3, "", "Phone Link", "The app that links your phone to the PC.", Apps(&["Microsoft.YourPhone"])),
    item!("appOutlook", "apps", 3, "", "Outlook (new)", "The new Outlook app that replaces Mail.", Apps(&["Microsoft.OutlookForWindows"])),
    item!("appMail", "apps", 3, "", "Mail and Calendar", "The old Mail and Calendar apps.", Apps(&["microsoft.windowscommunicationsapps"])),
    item!("appWidgets", "apps", 3, "", "Widgets platform", "The program behind the Widgets board.", Apps(&["MicrosoftWindows.Client.WebExperience"])),
    item!("appMediaPlayer", "apps", 4, "", "Media Player", "The Windows music and video player.", Apps(&["Microsoft.ZuneMusic"])),
    item!("appStickyNotes", "apps", 4, "", "Sticky Notes", "Notes on the desktop.", Apps(&["Microsoft.MicrosoftStickyNotes"])),
    item!("appRecorder", "apps", 4, "", "Sound Recorder", "The voice recording app.", Apps(&["Microsoft.WindowsSoundRecorder"])),
    item!("appClock", "apps", 4, "", "Clock", "Alarms, timers and focus sessions.", Apps(&["Microsoft.WindowsAlarms"])),
    item!("appCamera", "apps", 4, "", "Camera", "The webcam app.", Apps(&["Microsoft.WindowsCamera"])),
    item!("appPhotos", "apps", 4, "", "Photos", "The picture viewer. Pictures then need another program to open.", Apps(&["Microsoft.Windows.Photos"])),
    item!("appCalculator", "apps", 4, "", "Calculator", "The Windows calculator.", Apps(&["Microsoft.WindowsCalculator"])),
    item!("appPaint", "apps", 4, "", "Paint", "The Paint app.", Apps(&["Microsoft.Paint"])),
    item!("appSnipping", "apps", 4, "", "Snipping Tool", "Screenshots with Win + Shift + S stop working.", Apps(&["Microsoft.ScreenSketch"])),
    item!("appNotepad", "apps", 4, "", "Notepad", "The Store version of Notepad.", Apps(&["Microsoft.WindowsNotepad"])),
    item!(
        "appXbox", "apps", 4, "",
        "Xbox app",
        "The Xbox app and its sign in parts. Game Pass games stop working.",
        Apps(&["Microsoft.GamingApp", "Microsoft.XboxApp", "Microsoft.Xbox.TCUI", "Microsoft.XboxIdentityProvider", "Microsoft.XboxSpeechToTextOverlay"])
    ),
    item!(
        "appGameBar", "apps", 4, "",
        "Game Bar",
        "The Win + G overlay. Windows may show an error when a game asks for it.",
        Apps(&["Microsoft.XboxGamingOverlay", "Microsoft.XboxGameOverlay"])
    ),
];

// ---------------- what the page gets ----------------

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DebloatItem {
    pub id: String,
    pub category: String,
    pub title: String,
    pub desc: String,
    pub level: u8,
    /// Already the way the switch sets it.
    pub on: bool,
    /// False when this PC does not have what the switch changes.
    pub available: bool,
    /// Akmē has to run as administrator to change it, and it does not right now.
    pub needs_admin: bool,
    /// Akmē can put it back. False for removed apps.
    pub reversible: bool,
    /// "" at once, "explorer", "signout" or "restart".
    pub after: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DebloatReport {
    pub items: Vec<DebloatItem>,
    pub admin: bool,
    /// Switches Akmē has a saved old value for.
    pub changed: usize,
}

// ---------------- backup ----------------

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum Saved {
    Reg { machine: bool, path: String, name: String, prev: Option<RegData> },
    Service { name: String, start: u32 },
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct BackupFile {
    items: HashMap<String, Vec<Saved>>,
}

fn backup_path() -> std::path::PathBuf {
    data_dir().join("debloat-backup.json")
}

fn load_backup() -> BackupFile {
    std::fs::read_to_string(backup_path()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn save_backup(b: &BackupFile) {
    let _ = write_json_atomic(&backup_path(), b);
}

// ---------------- registry ----------------

fn hive(machine: bool) -> RegKey {
    RegKey::predef(if machine { HKEY_LOCAL_MACHINE } else { HKEY_CURRENT_USER })
}

fn reg_read(machine: bool, path: &str, name: &str) -> Option<RegData> {
    let key = hive(machine).open_subkey_with_flags(path, KEY_READ).ok()?;
    if let Ok(v) = key.get_value::<u32, _>(name) {
        return Some(RegData::Dword { value: v });
    }
    key.get_value::<String, _>(name).ok().map(|value| RegData::Sz { value })
}

fn reg_write(machine: bool, path: &str, name: &str, data: &RegData) -> Result<(), String> {
    let (key, _) = hive(machine).create_subkey(path).map_err(denied)?;
    match data {
        RegData::Dword { value } => key.set_value(name, value),
        RegData::Sz { value } => key.set_value(name, value),
    }
    .map_err(denied)
}

fn reg_delete(machine: bool, path: &str, name: &str) -> Result<(), String> {
    let key = match hive(machine).open_subkey_with_flags(path, winreg::enums::KEY_SET_VALUE) {
        Ok(k) => k,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(denied(e)),
    };
    match key.delete_value(name) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(denied(e)),
    }
}

fn denied(e: std::io::Error) -> String {
    if e.kind() == std::io::ErrorKind::PermissionDenied {
        "Windows refused the change. It needs Akmē as administrator, or Windows protects this setting.".into()
    } else {
        e.to_string()
    }
}

/// Does what is in the registry equal the wanted value?
fn matches(now: &Option<RegData>, want: V) -> bool {
    match (now, want) {
        (None, Gone) => true,
        (Some(RegData::Dword { value }), D(d)) => *value == d,
        (Some(RegData::Sz { value }), D(d)) => value.trim().parse() == Ok(d),
        (Some(RegData::Sz { value }), S(s)) => value.eq_ignore_ascii_case(s),
        _ => false,
    }
}

fn put(r: &Reg, v: V) -> Result<(), String> {
    match v {
        D(value) => reg_write(r.machine, r.path, r.name, &RegData::Dword { value }),
        S(value) => reg_write(r.machine, r.path, r.name, &RegData::Sz { value: value.into() }),
        Gone => reg_delete(r.machine, r.path, r.name),
    }
}

// ---------------- services ----------------

fn service_path(name: &str) -> String {
    format!(r"SYSTEM\CurrentControlSet\Services\{name}")
}

fn service_start(name: &str) -> Option<u32> {
    match reg_read(true, &service_path(name), "Start") {
        Some(RegData::Dword { value }) => Some(value),
        _ => None,
    }
}

fn set_service(name: &str, start: u32) -> Result<(), String> {
    reg_write(true, &service_path(name), "Start", &RegData::Dword { value: start })
}

// ---------------- apps ----------------

pub(crate) fn powershell(script: &str) -> Result<String, String> {
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    let exe = std::path::Path::new(&root).join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    let out = std::process::Command::new(exe)
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("PowerShell did not start: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        let err = String::from_utf8_lossy(&out.stderr);
        Err(err.lines().find(|l| !l.trim().is_empty()).unwrap_or("PowerShell reported an error.").trim().to_string())
    }
}

/// When the list below was asked for, and the list itself.
type AppList = Option<(Instant, HashSet<String>)>;

static APPS: LazyLock<Mutex<AppList>> = LazyLock::new(|| Mutex::new(None));

/// Lower-case package names of the Store apps this user has. Asked from Windows at most
/// twice a minute: the question takes about a second.
fn installed_apps() -> HashSet<String> {
    let mut cache = APPS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((at, set)) = cache.as_ref() {
        if at.elapsed() < Duration::from_secs(30) {
            return set.clone();
        }
    }
    let set: HashSet<String> = powershell("Get-AppxPackage | ForEach-Object { $_.Name }")
        .unwrap_or_default()
        .lines()
        .map(|l| l.trim().to_lowercase())
        .filter(|l| !l.is_empty())
        .collect();
    *cache = Some((Instant::now(), set.clone()));
    set
}

fn forget_apps() {
    *APPS.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// `*` matches any run of characters, the rest must match. Both sides in lower case.
pub fn glob(pattern: &str, name: &str) -> bool {
    let parts: Vec<&str> = pattern.split('*').collect();
    if parts.len() == 1 {
        return pattern == name;
    }
    let mut rest = name;
    for (i, part) in parts.iter().enumerate() {
        if i == 0 {
            match rest.strip_prefix(part) {
                Some(r) => rest = r,
                None => return false,
            }
        } else if i == parts.len() - 1 {
            return rest.ends_with(part);
        } else {
            match rest.find(part) {
                Some(at) => rest = &rest[at + part.len()..],
                None => return false,
            }
        }
    }
    true
}

fn has_app(installed: &HashSet<String>, patterns: &[&str]) -> bool {
    patterns.iter().any(|p| {
        let p = p.to_lowercase();
        installed.iter().any(|name| glob(&p, name))
    })
}

fn remove_apps(patterns: &[&str]) -> Result<(), String> {
    // The names come from the list above, never from outside.
    let list = patterns.iter().map(|p| format!("'{p}'")).collect::<Vec<_>>().join(",");
    let script = format!(
        "$ErrorActionPreference='Stop'; $ProgressPreference='SilentlyContinue'; foreach ($p in @({list})) {{ Get-AppxPackage -Name $p | Remove-AppxPackage }}"
    );
    let done = powershell(&script).map(|_| ());
    forget_apps();
    done.map_err(|e| format!("Windows did not remove it: {e}"))
}

// ---------------- state and changes ----------------

fn admin() -> bool {
    unsafe { IsUserAnAdmin().as_bool() }
}

fn find(id: &str) -> Option<&'static Item> {
    ITEMS.iter().find(|i| i.id == id)
}

fn machine_wide(item: &Item) -> bool {
    match &item.kind {
        Kind::Reg(values) => values.iter().any(|r| r.machine),
        Services(_) => true,
        Apps(_) | Kind::Key { .. } => false,
    }
}

/// (already the way the switch sets it, this PC has what it changes)
fn state(item: &Item, apps: &HashSet<String>) -> (bool, bool) {
    match &item.kind {
        Kind::Reg(values) => (values.iter().all(|r| matches(&reg_read(r.machine, r.path, r.name), r.on)), true),
        Services(list) => {
            let found: Vec<u32> = list.iter().filter_map(|(name, _)| service_start(name)).collect();
            (!found.is_empty() && found.iter().all(|s| *s == 4), !found.is_empty())
        }
        Apps(patterns) => (!has_app(apps, patterns), true),
        Kind::Key { key, .. } => (hive(false).open_subkey_with_flags(key, KEY_READ).is_ok(), true),
    }
}

fn uses_apps(ids: &[String]) -> bool {
    ids.iter().filter_map(|id| find(id)).any(|i| matches!(i.kind, Apps(_)))
}

pub fn status() -> DebloatReport {
    let admin = admin();
    let apps = installed_apps();
    let backup = load_backup();
    let items = ITEMS
        .iter()
        .map(|item| {
            let (on, available) = state(item, &apps);
            DebloatItem {
                id: item.id.into(),
                category: item.category.into(),
                title: item.title.into(),
                desc: item.desc.into(),
                level: item.level,
                on,
                available,
                needs_admin: !admin && machine_wide(item),
                reversible: !matches!(item.kind, Apps(_)),
                after: item.after.into(),
            }
        })
        .collect();
    DebloatReport { items, admin, changed: backup.items.len() }
}

fn turn_on(item: &Item, file: &mut BackupFile) -> Result<(), String> {
    let mut saved = Vec::new();
    let done = match &item.kind {
        Kind::Reg(values) => values.iter().try_for_each(|r| {
            let prev = reg_read(r.machine, r.path, r.name);
            if matches(&prev, r.on) {
                return Ok(());
            }
            put(r, r.on)?;
            saved.push(Saved::Reg { machine: r.machine, path: r.path.into(), name: r.name.into(), prev });
            Ok(())
        }),
        Services(list) => list.iter().try_for_each(|(name, _)| {
            let Some(start) = service_start(name) else { return Ok(()) };
            if start == 4 {
                return Ok(());
            }
            set_service(name, 4)?;
            saved.push(Saved::Service { name: name.to_string(), start });
            // Stops it now when Windows allows it; the start type does the rest at the next start.
            let _ = std::process::Command::new("sc.exe").args(["stop", name]).creation_flags(CREATE_NO_WINDOW).output();
            Ok(())
        }),
        Apps(patterns) => remove_apps(patterns),
        Kind::Key { key, .. } => hive(false).create_subkey(key).map_err(denied).and_then(|(k, _)| k.set_value("", &"").map_err(denied)),
    };
    // What did change is remembered even when a later value failed. The oldest backup
    // stays: it holds the values from before Akmē touched them.
    if !saved.is_empty() {
        file.items.entry(item.id.to_string()).or_insert(saved);
    }
    done
}

fn turn_off(item: &Item, file: &mut BackupFile) -> Result<(), String> {
    let saved = file.items.remove(item.id);
    match &item.kind {
        Apps(_) => Err("Akmē cannot put a removed app back. Install it again from the Microsoft Store.".into()),
        Kind::Key { root, .. } => match hive(false).delete_subkey_all(root) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(denied(e)),
        },
        Kind::Reg(values) => match saved {
            Some(list) => restore(&list),
            None => values.iter().try_for_each(|r| put(r, r.off)),
        },
        Services(defaults) => match saved {
            Some(list) => restore(&list),
            None => {
                defaults.iter().filter(|(name, _)| service_start(name).is_some()).try_for_each(|(name, start)| set_service(name, *start))
            }
        },
    }
}

fn restore(list: &[Saved]) -> Result<(), String> {
    list.iter().rev().try_for_each(|s| match s {
        Saved::Reg { machine, path, name, prev: Some(data) } => reg_write(*machine, path, name, data),
        Saved::Reg { machine, path, name, prev: None } => reg_delete(*machine, path, name),
        Saved::Service { name, start } => set_service(name, *start),
    })
}

fn broadcast() {
    for area in ["Policy", "ImmersiveColorSet", "TraySettings"] {
        let text: Vec<u16> = area.encode_utf16().chain(std::iter::once(0)).collect();
        unsafe {
            let _ = SendMessageTimeoutW(
                HWND_BROADCAST,
                WM_SETTINGCHANGE,
                WPARAM(0),
                LPARAM(PCWSTR(text.as_ptr()).0 as isize),
                SMTO_ABORTIFHUNG,
                300,
                None,
            );
        }
    }
}

/// Turns the switches in `on` on and the ones in `off` back. Returns what went wrong, one
/// line per switch.
pub fn apply(on: &[String], off: &[String]) -> Vec<String> {
    let mut file = load_backup();
    let mut errors = Vec::new();
    let apps = if uses_apps(on) { installed_apps() } else { HashSet::new() };
    for (ids, enable) in [(on, true), (off, false)] {
        for id in ids {
            let Some(item) = find(id) else { continue };
            let done = if enable {
                if state(item, &apps).0 {
                    continue;
                }
                turn_on(item, &mut file)
            } else {
                turn_off(item, &mut file)
            };
            if let Err(e) = done {
                errors.push(format!("{}: {e}", item.title));
            }
        }
    }
    save_backup(&file);
    broadcast();
    errors
}

/// Puts back every switch Akmē has an old value for.
pub fn undo_all() -> Vec<String> {
    let ids: Vec<String> = load_backup().items.keys().cloned().collect();
    apply(&[], &ids)
}

/// A Windows restore point, for going back with System Restore. Needs administrator.
pub fn restore_point() -> Result<(), String> {
    restore_point_named("Akme debloat")
}

/// A restore point with its own description. The description is Akmē's own text, never the
/// user's, and only letters and spaces are kept.
pub fn restore_point_named(description: &str) -> Result<(), String> {
    if !admin() {
        return Err("A restore point needs Akmē as administrator.".into());
    }
    let description: String = description.chars().filter(|c| c.is_ascii_alphanumeric() || *c == ' ').collect();
    powershell(&format!(
        "$ErrorActionPreference='Stop'; Checkpoint-Computer -Description '{description}' -RestorePointType MODIFY_SETTINGS -WarningAction Stop"
    ))
    .map(|_| ())
    .map_err(|e| {
        if e.contains("1440") || e.to_lowercase().contains("already been created") {
            "Windows already made a restore point in the last 24 hours and does not make a second one.".to_string()
        } else {
            format!("Windows did not make the restore point: {e}. System protection may be off for your drive.")
        }
    })
}

/// Closes and starts File Explorer again, so the taskbar and folders read their new settings.
pub fn restart_explorer() -> Result<(), String> {
    let _ = std::process::Command::new("taskkill.exe").args(["/f", "/im", "explorer.exe"]).creation_flags(CREATE_NO_WINDOW).output();
    std::process::Command::new("explorer.exe").spawn().map(|_| ()).map_err(|e| format!("File Explorer did not start again: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Prints what the page shows on this PC: `cargo test debloat_here -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn debloat_here() {
        let r = status();
        println!("admin {} changed {} items {}", r.admin, r.changed, r.items.len());
        for i in &r.items {
            println!("{:9} L{} on={:5} avail={:5} admin={:5} {}", i.category, i.level, i.on, i.available, i.needs_admin, i.title);
        }
    }

    /// Turns one harmless switch of this account on and back off:
    /// `cargo test debloat_round_trip_here -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn debloat_round_trip_here() {
        let before = status();
        let pick = before
            .items
            .iter()
            .find(|i| {
                i.category != "apps"
                    && i.category != "services"
                    && !i.on
                    && i.available
                    && !i.needs_admin
                    && i.reversible
                    && i.after.is_empty()
            })
            .expect("no free switch to try")
            .clone();
        println!("trying {} ({})", pick.title, pick.id);
        assert!(apply(std::slice::from_ref(&pick.id), &[]).is_empty());
        let mid = status();
        assert!(mid.items.iter().find(|i| i.id == pick.id).unwrap().on);
        assert_eq!(mid.changed, before.changed + 1);
        assert!(apply(&[], std::slice::from_ref(&pick.id)).is_empty());
        let after = status();
        assert!(!after.items.iter().find(|i| i.id == pick.id).unwrap().on);
        assert_eq!(after.changed, before.changed);
    }

    #[test]
    fn ids_are_unique_and_levels_valid() {
        let mut seen = HashSet::new();
        for item in ITEMS {
            assert!(seen.insert(item.id), "{} twice", item.id);
            assert!((1..=4).contains(&item.level), "{}", item.id);
            assert!(item.id.chars().all(|c| c.is_ascii_alphanumeric()), "{}", item.id);
            assert!(["", "explorer", "signout", "restart"].contains(&item.after), "{}", item.id);
            assert!(["privacy", "ads", "ai", "taskbar", "explorer", "system", "services", "apps"].contains(&item.category));
            assert!(!item.title.contains('\u{2014}') && !item.desc.contains('\u{2014}'));
        }
    }

    #[test]
    fn switches_change_something() {
        for item in ITEMS {
            match &item.kind {
                Kind::Reg(values) => {
                    assert!(!values.is_empty(), "{}", item.id);
                    for r in values.iter() {
                        assert_ne!(r.on, r.off, "{} {}", item.id, r.name);
                        assert!(!r.path.starts_with('\\') && !r.path.ends_with('\\'));
                    }
                }
                Services(list) => assert!(list.iter().all(|(_, start)| (2..=3).contains(start)), "{}", item.id),
                Apps(patterns) => {
                    assert!(!patterns.is_empty(), "{}", item.id);
                    // Nothing that could run as PowerShell.
                    assert!(patterns.iter().all(|p| p.chars().all(|c| c.is_ascii_alphanumeric() || ".*".contains(c))), "{}", item.id);
                }
                Kind::Key { root, key } => assert!(key.starts_with(root)),
            }
        }
    }

    #[test]
    fn apps_only_removed_by_hand_stay_out_of_presets() {
        for id in ["appPhotos", "appCalculator", "appXbox", "appGameBar", "appSnipping", "svcSearch", "svcXbox"] {
            assert_eq!(find(id).map(|i| i.level), Some(4), "{id}");
        }
    }

    #[test]
    fn glob_matches() {
        assert!(glob("microsoft.bingnews", "microsoft.bingnews"));
        assert!(!glob("microsoft.bingnews", "microsoft.bingnewsx"));
        assert!(glob("king.com.*", "king.com.candycrushsaga"));
        assert!(glob("*.linkedinforwindows", "7ee7776c.linkedinforwindows"));
        assert!(glob("*farmville*", "zynga.farmville2countryescape"));
        assert!(!glob("*farmville*", "microsoft.paint"));
        assert!(!glob("king.com.*", "microsoft.king.com"));
    }

    #[test]
    fn registry_values_compare() {
        assert!(matches(&None, Gone));
        assert!(!matches(&None, D(0)));
        assert!(matches(&Some(RegData::Dword { value: 1 }), D(1)));
        assert!(matches(&Some(RegData::Sz { value: "deny".into() }), S("Deny")));
        assert!(!matches(&Some(RegData::Dword { value: 1 }), Gone));
    }
}
