//! The performance diagnostic: what makes one PC slower than an identical one. The facts and
//! load tests come from `win::checkup::perf`; the rules here read them. Two reports from two
//! PCs are compared side by side on the page.

use super::{Finding, Severity};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PerfMode {
    /// Settings and wiring only, about 10 seconds.
    Quick,
    /// Plus load tests of the processor, memory and graphics card, about 3 minutes.
    Standard,
    /// Plus a memory test and a long stress that checks every result, about 30 minutes.
    Full,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PerfGpu {
    pub name: String,
    pub integrated: bool,
    pub vram_mb: u64,
    pub driver: Option<String>,
    /// Such as "PCIe 4.0 x16", at rest: cards slow the link down when idle.
    pub link: Option<String>,
    pub max_link: Option<String>,
    /// The link read while the graphics test ran.
    pub load_link: Option<String>,
    pub luid: String,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PerfScreen {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub hz: u32,
    /// Highest refresh rate offered at this resolution.
    pub max_hz: u32,
    /// The graphics adapter that drives it.
    pub gpu: String,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PerfRam {
    pub slot: String,
    pub size_mb: u64,
    /// MT/s.
    pub rated: Option<u32>,
    pub configured: Option<u32>,
    pub part: String,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Busy {
    pub name: String,
    /// Share of the whole processor, percent.
    pub cpu: f32,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PerfMachine {
    pub cpu: String,
    pub cores: u32,
    pub threads: u32,
    pub base_mhz: Option<u32>,
    pub board: String,
    pub bios: String,
    pub windows: String,
    pub ram_mb: u64,
    pub ram: Vec<PerfRam>,
    pub ram_slots: Option<u32>,
    pub gpus: Vec<PerfGpu>,
    pub screens: Vec<PerfScreen>,
    pub laptop: bool,
    pub on_battery: bool,
    pub power_plan: String,
    /// "saver", "balanced", "high", "ultimate" or "other".
    pub power_kind: String,
    /// Maximum and minimum processor state of the plan in use, percent.
    pub cpu_max_percent: Option<u32>,
    pub cpu_min_percent: Option<u32>,
    pub vbs: Option<bool>,
    /// Memory integrity (HVCI).
    pub hvci: Option<bool>,
    pub game_mode: bool,
    pub background_recording: bool,
    /// Hardware-accelerated GPU scheduling.
    pub hags: Option<bool>,
    /// Whole processor used at rest, percent, and the programs that used it.
    pub idle_cpu: f32,
    pub busy: Vec<Busy>,
    /// Hardware errors Windows corrected in the last 30 days (WHEA).
    pub whea_month: Option<u32>,
}

/// What a part did during one load test.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadRun {
    pub seconds: u32,
    /// Average clock over the first and last quarter of the test.
    pub start_mhz: Option<f32>,
    pub end_mhz: Option<f32>,
    pub max_temp: Option<f32>,
    pub max_hotspot: Option<f32>,
    pub max_watts: Option<f32>,
    pub avg_load: Option<f32>,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PerfScores {
    /// Pieces of fixed work per second. Only comparable between runs of the same Akmē version.
    pub cpu_single: Option<f64>,
    pub cpu_multi: Option<f64>,
    pub memory_read_gbps: Option<f64>,
    pub memory_latency_ns: Option<f64>,
    pub gpu_gflops: Option<f64>,
    pub gpu_name: Option<String>,
    pub cpu_load: Option<LoadRun>,
    pub gpu_load: Option<LoadRun>,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Stability {
    pub minutes: u32,
    pub cpu_errors: u64,
    pub ram_errors: u64,
    pub ram_tested_mb: u64,
    pub ram_passes: u32,
    pub gpu_errors: u64,
    /// Hardware errors Windows logged while the test ran.
    pub whea_new: Option<u32>,
    pub cpu_load: Option<LoadRun>,
    pub gpu_load: Option<LoadRun>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PerfReport {
    pub mode: PerfMode,
    /// Seconds since 1970.
    pub at: i64,
    pub admin: bool,
    /// The Akmē version: scores only compare between the same version.
    pub version: String,
    pub machine: PerfMachine,
    pub scores: Option<PerfScores>,
    pub stability: Option<Stability>,
    pub findings: Vec<Finding>,
    /// Parts that could not be read or run, in plain words.
    pub gaps: Vec<String>,
}

fn finding(id: &str, severity: Severity, title: impl Into<String>, detail: impl Into<String>, action: impl Into<String>) -> Finding {
    Finding { id: id.into(), severity, title: title.into(), detail: detail.into(), action: action.into() }
}

fn fine(id: &str, title: impl Into<String>, detail: impl Into<String>) -> Finding {
    finding(id, Severity::Fine, title, detail, "")
}

/// ("4.0", 16) from "PCIe 4.0 x16".
pub fn parse_link(link: &str) -> Option<(f32, u32)> {
    let mut words = link.split_whitespace().skip(1);
    let generation = words.next()?.parse().ok()?;
    let width = words.next()?.strip_prefix('x')?.parse().ok()?;
    Some((generation, width))
}

fn mean(v: &[f32]) -> Option<f32> {
    (!v.is_empty()).then(|| v.iter().sum::<f32>() / v.len() as f32)
}

fn max(v: &[f32]) -> Option<f32> {
    v.iter().copied().reduce(f32::max)
}

/// Sums up one load test from readings taken about once a second. The first two readings are
/// left out of the start: clocks and counters settle when the load begins.
pub fn load_run(seconds: u32, mhz: &[f32], temp: &[f32], hotspot: &[f32], watts: &[f32], load: &[f32]) -> LoadRun {
    let settled = if mhz.len() > 6 { &mhz[2..] } else { mhz };
    let quarter = (settled.len() / 4).max(1).min(settled.len());
    LoadRun {
        seconds,
        start_mhz: mean(&settled[..quarter]),
        end_mhz: mean(&settled[settled.len() - quarter..]),
        max_temp: max(temp),
        max_hotspot: max(hotspot),
        max_watts: max(watts),
        avg_load: mean(load),
    }
}

/// Every rule, worst first.
pub fn diagnose(r: &PerfReport) -> Vec<Finding> {
    let m = &r.machine;
    let mut out = Vec::new();
    out.extend(pcie(m));
    out.extend(screens(m));
    out.extend(memory(m));
    out.extend(power(m));
    out.extend(windows_settings(m));
    out.extend(background(m));
    out.extend(whea(m));
    if let Some(s) = &r.scores {
        out.extend(cpu_under_load(m, s.cpu_load.as_ref()));
        out.extend(gpu_under_load(s.gpu_name.as_deref().unwrap_or("The graphics card"), s.gpu_load.as_ref()));
    }
    if let Some(s) = &r.stability {
        out.extend(stability(s));
    }
    out.sort_by_key(|f| f.severity);
    out
}

pub fn pcie(m: &PerfMachine) -> Vec<Finding> {
    let mut out = Vec::new();
    for g in m.gpus.iter().filter(|g| !g.integrated) {
        let now = g.load_link.as_deref().or(g.link.as_deref()).and_then(parse_link);
        let (Some((gen, width)), Some((max_gen, max_width))) = (now, g.max_link.as_deref().and_then(parse_link)) else { continue };
        let shown = g.load_link.as_deref().or(g.link.as_deref()).unwrap_or_default();
        let best = g.max_link.as_deref().unwrap_or_default();
        if width < max_width {
            out.push(finding(
                "pcie-width",
                Severity::Problem,
                format!("{} uses {width} PCIe lanes out of {max_width}", g.name),
                format!("The card runs on {shown} where it can use {best}. Games lose frames, more so when video memory fills up."),
                "Put the card in the top long slot and check it sits fully in. Some motherboards split that slot to x8 when certain M.2 slots or a second card are used: see the motherboard manual.",
            ));
        } else if g.load_link.is_some() && gen < max_gen {
            out.push(finding(
                "pcie-speed",
                Severity::Warning,
                format!("{} runs at PCIe {gen} instead of {max_gen}", g.name),
                format!("Read during the graphics test: {shown}, the card can do {best}. The slot, a riser cable or a BIOS setting holds it back, unless the motherboard only supports PCIe {gen}."),
                "In the BIOS, set the slot's PCIe speed to Auto. A riser cable for a vertical mount often only handles a lower speed.",
            ));
        } else {
            let when = if g.load_link.is_some() { "under load" } else { "at rest (the speed is only checked under load)" };
            out.push(fine("pcie", format!("{} link", g.name), format!("{shown} {when}, the card can do {best}.")));
        }
    }
    out
}

pub fn screens(m: &PerfMachine) -> Vec<Finding> {
    let mut out = Vec::new();
    let has_card = m.gpus.iter().any(|g| !g.integrated);
    for s in &m.screens {
        let on_cpu = m.gpus.iter().any(|g| g.integrated && !s.gpu.is_empty() && g.name.eq_ignore_ascii_case(&s.gpu));
        // A laptop draws its own screen with the processor's graphics on purpose.
        if on_cpu && has_card && !m.laptop {
            out.push(finding(
                "screen-igpu",
                Severity::Problem,
                format!("{} is plugged into the motherboard", s.name),
                format!("The processor's graphics ({}) draw it, so games run on them or send every frame through them.", s.gpu),
                "Plug the screen cable into the graphics card's outputs, lower down at the back of the PC.",
            ));
        }
        if s.max_hz > s.hz + 2 {
            out.push(finding(
                "screen-hz",
                Severity::Warning,
                format!("{} runs at {} Hz out of {} Hz", s.name, s.hz, s.max_hz),
                format!("Windows sends it {} images a second: above that, extra frames are never shown.", s.hz),
                format!("Settings > System > Display > Advanced display: choose {} Hz. Use DisplayPort, or an HDMI cable rated for it.", s.max_hz),
            ));
        } else if !on_cpu || m.laptop {
            out.push(fine("screen", s.name.clone(), format!("{}x{} at {} Hz, on {}.", s.width, s.height, s.hz, s.gpu)));
        }
    }
    out
}

pub fn memory(m: &PerfMachine) -> Vec<Finding> {
    let mut out = Vec::new();
    if m.ram.len() == 1 {
        out.push(finding(
            "ram-single",
            Severity::Problem,
            "Memory runs on one channel",
            format!("A single module of {} GB: the processor gets half the memory speed it could. Games lose 10 to 30 percent where the processor limits them.", m.ram[0].size_mb / 1024),
            "Add a second identical module, in the slots the motherboard manual names first (often A2 and B2).",
        ));
    }
    let slow: Vec<&PerfRam> = m.ram.iter().filter(|r| matches!((r.rated, r.configured), (Some(a), Some(c)) if (c as f32) < a as f32 * 0.92)).collect();
    if let Some(r) = slow.first() {
        out.push(finding(
            "ram-speed",
            Severity::Warning,
            format!("Memory runs at {} MT/s, rated {}", r.configured.unwrap_or(0), r.rated.unwrap_or(0)),
            "The memory runs slower than it is sold for: its profile is off in the BIOS.",
            "In the BIOS, turn on XMP (Intel) or EXPO/DOCP (AMD).",
        ));
    }
    if out.is_empty() && !m.ram.is_empty() {
        let speed = m.ram.iter().filter_map(|r| r.configured).min().unwrap_or(0);
        out.push(fine("ram", "Memory", format!("{} modules, {} GB in all, at {speed} MT/s. Compare that speed with the other PC: the profile (XMP or EXPO) can be the gap.", m.ram.len(), m.ram_mb / 1024)));
    }
    out
}

pub fn power(m: &PerfMachine) -> Vec<Finding> {
    let mut out = Vec::new();
    if m.on_battery {
        out.push(finding("battery", Severity::Problem, "The laptop runs on battery", "On battery, the processor and graphics card are held back.", "Plug in the charger."));
    }
    if m.power_kind == "saver" {
        out.push(finding(
            "power-saver",
            Severity::Problem,
            format!("Power plan: {}", m.power_plan),
            "It holds the processor at low speed.",
            "Settings > System > Power: choose Balanced or Best performance.",
        ));
    }
    match m.cpu_max_percent {
        Some(p) if p < 100 => out.push(finding(
            "cpu-cap",
            Severity::Problem,
            format!("The power plan caps the processor at {p}%"),
            "The maximum processor state is below 100%, which turns off boost on most processors.",
            "Control Panel > Power Options > Change plan settings > Advanced > Processor power management > Maximum processor state: 100%.",
        )),
        _ if out.is_empty() => out.push(fine("power", "Power", format!("{}, processor not capped.", m.power_plan))),
        _ => {}
    }
    out
}

pub fn windows_settings(m: &PerfMachine) -> Vec<Finding> {
    let mut out = Vec::new();
    if m.hvci == Some(true) {
        out.push(finding(
            "hvci",
            Severity::Warning,
            "Memory integrity is on",
            "Windows checks drivers in a separate virtual space. It costs around 5 percent in many games, more on older processors. It also protects against malicious drivers.",
            "To compare: Windows Security > Device security > Core isolation > Memory integrity, then restart. Your call whether to keep it off.",
        ));
    }
    if !m.game_mode {
        out.push(finding("game-mode", Severity::Warning, "Game Mode is off", "Windows gives games no priority over background work.", "Settings > Gaming > Game Mode: on."));
    }
    if m.background_recording {
        out.push(finding(
            "recording",
            Severity::Warning,
            "Game Bar records in the background",
            "It keeps recording the last minutes of play, which costs some frames.",
            "Settings > Gaming > Captures: turn off Record what happened.",
        ));
    }
    if out.is_empty() {
        out.push(fine("windows-settings", "Windows settings", "Game Mode on, no background recording, memory integrity off."));
    }
    out
}

pub fn background(m: &PerfMachine) -> Vec<Finding> {
    let names = m.busy.iter().take(3).map(|b| format!("{} {:.0}%", b.name, b.cpu)).collect::<Vec<_>>().join(", ");
    let severity = match m.idle_cpu {
        c if c >= 30.0 => Severity::Problem,
        c if c >= 12.0 => Severity::Warning,
        _ => return vec![fine("background", "Background programs", format!("The processor is {:.0}% busy at rest.", m.idle_cpu))],
    };
    vec![finding(
        "background",
        severity,
        format!("Programs use {:.0}% of the processor at rest", m.idle_cpu),
        if names.is_empty() { "Something keeps the processor busy while nothing should run.".to_string() } else { format!("Busiest: {names}.") },
        "Close them before playing, or stop them from starting with Windows (Settings > Apps > Startup).",
    )]
}

pub fn whea(m: &PerfMachine) -> Vec<Finding> {
    match m.whea_month {
        Some(0) => vec![fine("whea", "Hardware errors", "Windows logged none in the last 30 days.")],
        Some(n) => vec![finding(
            "whea",
            Severity::Warning,
            format!("Windows logged {n} hardware errors in 30 days"),
            "Errors the processor, memory or PCIe bus reported and Windows corrected (WHEA). They often come from an unstable overclock, undervolt or memory profile, or a riser cable.",
            "Run the full diagnostic. If it finds errors, put the BIOS back to its defaults and test again.",
        )],
        None => Vec::new(),
    }
}

pub fn cpu_under_load(m: &PerfMachine, run: Option<&LoadRun>) -> Vec<Finding> {
    let Some(run) = run else { return Vec::new() };
    let temp = run.max_temp.map(|t| format!(", up to {t:.0} °C")).unwrap_or_default();
    let mut out = Vec::new();
    if let (Some(a), Some(b)) = (run.start_mhz, run.end_mhz) {
        if b < a * 0.9 {
            out.push(finding(
                "cpu-throttle",
                Severity::Problem,
                "The processor slows down under load",
                format!("{a:.0} MHz at first, {b:.0} MHz after {} seconds{temp}.", run.seconds),
                "Check the cooler: mounted firmly, fan spinning, thermal paste not dried out, no dust. In the BIOS, check the power limits.",
            ));
        } else if let Some(base) = m.base_mhz.filter(|&base| b < base as f32 * 0.95) {
            out.push(finding(
                "cpu-slow",
                Severity::Problem,
                "The processor runs below its base clock under load",
                format!("{b:.0} MHz on all cores where its base clock is {base} MHz{temp}."),
                "Check the power plan, the BIOS power limits and the cooling.",
            ));
        }
    }
    if out.is_empty() {
        if let Some(t) = run.max_temp.filter(|&t| t >= 95.0) {
            out.push(finding(
                "cpu-hot",
                Severity::Warning,
                format!("The processor reaches {t:.0} °C"),
                "At this heat most processors start to hold back their clocks.",
                "Check the cooler and the airflow in the case.",
            ));
        } else if let Some(b) = run.end_mhz {
            out.push(fine("cpu-load", "Processor under load", format!("Steady at {b:.0} MHz on all cores{temp}.")));
        }
    }
    out
}

pub fn gpu_under_load(name: &str, run: Option<&LoadRun>) -> Vec<Finding> {
    let Some(run) = run else { return Vec::new() };
    let temp = run.max_temp.map(|t| format!(", up to {t:.0} °C")).unwrap_or_default();
    let watts = run.max_watts.map(|w| format!(", {w:.0} W")).unwrap_or_default();
    if let (Some(a), Some(b)) = (run.start_mhz, run.end_mhz) {
        if b < a * 0.9 {
            return vec![finding(
                "gpu-throttle",
                Severity::Problem,
                format!("{name} slows down under load"),
                format!("{a:.0} MHz at first, {b:.0} MHz after {} seconds{temp}{watts}.", run.seconds),
                "Check its fans and dust, the case airflow, and that no tool (MSI Afterburner, Adrenalin) lowered its power limit.",
            )];
        }
    }
    let hot = run.max_temp.is_some_and(|t| t >= 85.0) || run.max_hotspot.is_some_and(|t| t >= 105.0);
    if hot {
        let spot = run.max_hotspot.map(|t| format!(", hotspot {t:.0} °C")).unwrap_or_default();
        return vec![finding(
            "gpu-hot",
            Severity::Warning,
            format!("{name} runs hot"),
            format!("Up to {:.0} °C{spot}. Past this, cards hold back their clocks.", run.max_temp.unwrap_or(0.0)),
            "Clean its fans, improve case airflow, and check the fan curve.",
        )];
    }
    match run.end_mhz {
        Some(b) => vec![fine("gpu-load", format!("{name} under load"), format!("Steady at {b:.0} MHz{temp}{watts}."))],
        None => Vec::new(),
    }
}

pub fn stability(s: &Stability) -> Vec<Finding> {
    let mut out = Vec::new();
    if s.cpu_errors > 0 {
        out.push(finding(
            "cpu-errors",
            Severity::Problem,
            format!("The processor made {} calculation errors", s.cpu_errors),
            "The same calculation gave a different result: the processor is unstable. Usually an overclock, an undervolt (Curve Optimizer) or too little voltage.",
            "Put the BIOS back to its defaults, or remove the overclock or undervolt, and run the full diagnostic again.",
        ));
    }
    if s.ram_errors > 0 {
        out.push(finding(
            "ram-errors",
            Severity::Problem,
            format!("{} memory errors", s.ram_errors),
            "What was written to memory did not read back the same.",
            "Turn off XMP or EXPO and test again. If errors remain, test each module alone with MemTest86.",
        ));
    }
    if s.gpu_errors > 0 {
        out.push(finding(
            "gpu-errors",
            Severity::Problem,
            format!("The graphics card gave {} wrong results", s.gpu_errors),
            "The same calculation gave a different result: the card is unstable.",
            "Remove any graphics card overclock or undervolt (MSI Afterburner, Adrenalin tuning) and test again.",
        ));
    }
    if let Some(n) = s.whea_new.filter(|&n| n > 0) {
        out.push(finding(
            "whea-test",
            Severity::Problem,
            format!("Windows logged {n} hardware errors during the test"),
            "The processor, memory or PCIe bus reported errors under load.",
            "Put the BIOS back to its defaults and test again. With a riser cable, try without it.",
        ));
    }
    if out.is_empty() {
        out.push(fine(
            "stable",
            "No errors under load",
            format!("{} minutes of stress, {} GB of memory checked {} times: every result was right.", s.minutes, s.ram_tested_mb / 1024, s.ram_passes),
        ));
    }
    out.extend(cpu_under_load(&PerfMachine::default(), s.cpu_load.as_ref()).into_iter().filter(|f| f.severity != Severity::Fine).map(|mut f| {
        f.id = format!("long-{}", f.id);
        f.title = format!("{} (long test)", f.title);
        f
    }));
    out.extend(gpu_under_load("The graphics card", s.gpu_load.as_ref()).into_iter().filter(|f| f.severity != Severity::Fine).map(|mut f| {
        f.id = format!("long-{}", f.id);
        f.title = format!("{} (long test)", f.title);
        f
    }));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sev(list: &[Finding], id: &str) -> Option<Severity> {
        list.iter().find(|f| f.id == id).map(|f| f.severity)
    }

    fn gpu(link: &str, max: &str, load: Option<&str>) -> PerfGpu {
        PerfGpu { name: "RTX 3060".into(), link: Some(link.into()), max_link: Some(max.into()), load_link: load.map(String::from), ..Default::default() }
    }

    #[test]
    fn links() {
        assert_eq!(parse_link("PCIe 4.0 x16"), Some((4.0, 16)));
        assert_eq!(parse_link("PCIe 1.1 x8"), Some((1.1, 8)));
        assert_eq!(parse_link("PCIe"), None);
        let m = |g| PerfMachine { gpus: vec![g], ..Default::default() };
        assert_eq!(sev(&pcie(&m(gpu("PCIe 1.1 x8", "PCIe 4.0 x16", None))), "pcie-width"), Some(Severity::Problem));
        // The speed drops at rest on purpose: only a reading under load counts.
        assert_eq!(sev(&pcie(&m(gpu("PCIe 1.1 x16", "PCIe 4.0 x16", None))), "pcie"), Some(Severity::Fine));
        assert_eq!(sev(&pcie(&m(gpu("PCIe 1.1 x16", "PCIe 4.0 x16", Some("PCIe 3.0 x16")))), "pcie-speed"), Some(Severity::Warning));
        assert_eq!(sev(&pcie(&m(gpu("PCIe 1.1 x16", "PCIe 4.0 x16", Some("PCIe 4.0 x16")))), "pcie"), Some(Severity::Fine));
        let mut igpu = gpu("PCIe 1.1 x1", "PCIe 4.0 x16", None);
        igpu.integrated = true;
        assert!(pcie(&m(igpu)).is_empty());
    }

    #[test]
    fn screen_rules() {
        let card = PerfGpu { name: "NVIDIA GeForce RTX 3060".into(), ..Default::default() };
        let igpu = PerfGpu { name: "Intel(R) UHD Graphics 770".into(), integrated: true, ..Default::default() };
        let screen = |gpu: &str, hz, max_hz| PerfScreen { name: "LG".into(), width: 1920, height: 1080, hz, max_hz, gpu: gpu.into() };
        let mut m = PerfMachine { gpus: vec![card, igpu], screens: vec![screen("Intel(R) UHD Graphics 770", 144, 144)], ..Default::default() };
        assert_eq!(sev(&screens(&m), "screen-igpu"), Some(Severity::Problem));
        m.laptop = true;
        assert_eq!(sev(&screens(&m), "screen-igpu"), None);
        m.screens = vec![screen("NVIDIA GeForce RTX 3060", 60, 144)];
        assert_eq!(sev(&screens(&m), "screen-hz"), Some(Severity::Warning));
        m.screens = vec![screen("NVIDIA GeForce RTX 3060", 59, 60)];
        assert_eq!(sev(&screens(&m), "screen"), Some(Severity::Fine));
    }

    #[test]
    fn memory_power_and_settings() {
        let module = |c| PerfRam { size_mb: 16384, rated: Some(3200), configured: Some(c), ..Default::default() };
        let mut m = PerfMachine { ram: vec![module(3200)], ..Default::default() };
        assert_eq!(sev(&memory(&m), "ram-single"), Some(Severity::Problem));
        m.ram = vec![module(2133), module(2133)];
        assert_eq!(sev(&memory(&m), "ram-speed"), Some(Severity::Warning));
        m.ram = vec![module(3200), module(3200)];
        assert_eq!(sev(&memory(&m), "ram"), Some(Severity::Fine));

        m.power_kind = "balanced".into();
        m.cpu_max_percent = Some(99);
        assert_eq!(sev(&power(&m), "cpu-cap"), Some(Severity::Problem));
        m.cpu_max_percent = Some(100);
        assert_eq!(sev(&power(&m), "power"), Some(Severity::Fine));
        m.on_battery = true;
        assert_eq!(sev(&power(&m), "battery"), Some(Severity::Problem));

        m.game_mode = true;
        assert_eq!(sev(&windows_settings(&m), "windows-settings"), Some(Severity::Fine));
        m.hvci = Some(true);
        assert_eq!(sev(&windows_settings(&m), "hvci"), Some(Severity::Warning));

        m.idle_cpu = 35.0;
        assert_eq!(sev(&background(&m), "background"), Some(Severity::Problem));
        m.idle_cpu = 3.0;
        assert_eq!(sev(&background(&m), "background"), Some(Severity::Fine));
    }

    #[test]
    fn load_rules() {
        let steady = load_run(30, &[3000.0, 4000.0, 4800.0, 4800.0, 4790.0, 4800.0, 4810.0, 4800.0], &[70.0, 80.0], &[], &[], &[]);
        assert_eq!(steady.start_mhz, Some(4800.0));
        assert_eq!(steady.max_temp, Some(80.0));
        let m = PerfMachine { base_mhz: Some(3600), ..Default::default() };
        assert_eq!(sev(&cpu_under_load(&m, Some(&steady)), "cpu-load"), Some(Severity::Fine));
        let falling = load_run(30, &[4800.0, 4800.0, 4800.0, 4800.0, 4000.0, 3900.0, 3800.0, 3800.0], &[100.0], &[], &[], &[]);
        assert_eq!(sev(&cpu_under_load(&m, Some(&falling)), "cpu-throttle"), Some(Severity::Problem));
        let low = load_run(30, &[2000.0; 8], &[60.0], &[], &[], &[]);
        assert_eq!(sev(&cpu_under_load(&m, Some(&low)), "cpu-slow"), Some(Severity::Problem));
        assert_eq!(sev(&gpu_under_load("X", Some(&falling)), "gpu-throttle"), Some(Severity::Problem));
        assert_eq!(load_run(5, &[], &[], &[], &[], &[]).start_mhz, None);
    }

    #[test]
    fn stability_rules() {
        let clean = Stability { minutes: 20, ram_tested_mb: 8192, ram_passes: 3, ..Default::default() };
        assert_eq!(sev(&stability(&clean), "stable"), Some(Severity::Fine));
        let bad = Stability { cpu_errors: 2, whea_new: Some(1), ..clean };
        assert_eq!(sev(&stability(&bad), "cpu-errors"), Some(Severity::Problem));
        assert_eq!(sev(&stability(&bad), "whea-test"), Some(Severity::Problem));
        assert_eq!(sev(&stability(&bad), "stable"), None);
    }

    #[test]
    fn no_em_dash() {
        let m = PerfMachine {
            gpus: vec![gpu("PCIe 1.1 x8", "PCIe 4.0 x16", None)],
            ram: vec![PerfRam { size_mb: 8192, rated: Some(3200), configured: Some(2133), ..Default::default() }],
            on_battery: true,
            power_kind: "saver".into(),
            cpu_max_percent: Some(50),
            hvci: Some(true),
            background_recording: true,
            idle_cpu: 40.0,
            whea_month: Some(3),
            ..Default::default()
        };
        let r = PerfReport {
            mode: PerfMode::Full,
            at: 0,
            admin: false,
            version: String::new(),
            machine: m,
            scores: None,
            stability: Some(Stability { cpu_errors: 1, ram_errors: 1, gpu_errors: 1, whea_new: Some(1), ..Default::default() }),
            findings: Vec::new(),
            gaps: Vec::new(),
        };
        let all = diagnose(&r);
        assert!(all.len() > 10);
        assert!(all.windows(2).all(|w| w[0].severity <= w[1].severity));
        for f in &all {
            for text in [&f.title, &f.detail, &f.action] {
                assert!(!text.contains('\u{2014}'), "{text}");
            }
        }
    }
}
