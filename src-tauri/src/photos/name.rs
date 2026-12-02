//! Model names: cleaned for the search, and matched against what the web returns.

use serde::Deserialize;

/// Which part a photo is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Board,
    Cpu,
    Gpu,
    Ram,
}

impl Kind {
    pub fn id(self) -> &'static str {
        match self {
            Kind::Board => "board",
            Kind::Cpu => "cpu",
            Kind::Gpu => "gpu",
            Kind::Ram => "ram",
        }
    }

    /// Added to the search so the results are products, not news.
    pub fn noun(self) -> &'static str {
        match self {
            Kind::Board => "motherboard",
            Kind::Cpu => "processor",
            Kind::Gpu => "graphics card",
            Kind::Ram => "memory kit",
        }
    }
}

/// What the page asks a photo for. Only these names ever leave the PC.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Ask {
    pub kind: Kind,
    /// Brand, like "Gigabyte Technology Co., Ltd." or a card maker. Optional.
    #[serde(default)]
    pub maker: Option<String>,
    /// Model name or, for memory, the part number.
    pub model: String,
}

/// A cleaned name, ready for the search and the matching.
#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    pub kind: Kind,
    /// Short brand, like "Gigabyte". Empty when unknown.
    pub brand: String,
    /// Model without the brand, like "B550 GAMING X V2".
    pub model: String,
    /// The tokens every result must hold, in a row, like ["b550", "gaming", "x", "v2"].
    pub key: Vec<String>,
    /// The maker's own web site, when known.
    pub domain: Option<&'static str>,
}

impl Target {
    /// The text sent to the search engine.
    pub fn query(&self) -> String {
        let mut q = String::new();
        if !self.brand.is_empty() && !lower(&self.model).contains(&lower(&self.brand)) {
            q.push_str(&self.brand);
            q.push(' ');
        }
        q.push_str(&self.model);
        q
    }

    /// The cache key: kind and normalised name. Also the id the page hides a photo by.
    pub fn cache_key(&self) -> String {
        format!("{}:{}", self.kind.id(), tokens(&self.query()).join(" "))
    }
}

fn lower(s: &str) -> String {
    s.to_lowercase()
}

/// Lowercase alphanumeric runs. "(R)", "(TM)" and their symbols are dropped first.
pub fn tokens(s: &str) -> Vec<String> {
    let s = s.replace("(R)", " ").replace("(r)", " ").replace("(TM)", " ").replace("(tm)", " ").replace(['®', '™'], " ");
    s.split(|c: char| !c.is_ascii_alphanumeric()).filter(|t| !t.is_empty()).map(|t| t.to_ascii_lowercase()).collect()
}

/// Brands, from the long names firmware and drivers give, to the short name and web site.
const BRANDS: &[(&str, &str, Option<&str>)] = &[
    ("gigabyte", "Gigabyte", Some("gigabyte.com")),
    ("aorus", "Gigabyte", Some("gigabyte.com")),
    ("asustek", "ASUS", Some("asus.com")),
    ("asus", "ASUS", Some("asus.com")),
    ("micro-star", "MSI", Some("msi.com")),
    ("msi", "MSI", Some("msi.com")),
    ("asrock", "ASRock", Some("asrock.com")),
    ("biostar", "Biostar", Some("biostar.com.tw")),
    ("evga", "EVGA", Some("evga.com")),
    ("nzxt", "NZXT", Some("nzxt.com")),
    ("nvidia", "NVIDIA", Some("nvidia.com")),
    ("advanced micro devices", "AMD", Some("amd.com")),
    ("amd", "AMD", Some("amd.com")),
    ("intel", "Intel", Some("intel.com")),
    ("zotac", "Zotac", Some("zotac.com")),
    ("sapphire", "Sapphire", Some("sapphiretech.com")),
    ("powercolor", "PowerColor", Some("powercolor.com")),
    ("tul ", "PowerColor", Some("powercolor.com")),
    ("xfx", "XFX", Some("xfxforce.com")),
    ("pny", "PNY", Some("pny.com")),
    ("palit", "Palit", Some("palit.com")),
    ("gainward", "Gainward", Some("gainward.com")),
    ("galax", "Galax", Some("galax.com")),
    ("kfa2", "KFA2", Some("kfa2.com")),
    ("inno3d", "Inno3D", Some("inno3d.com")),
    ("colorful", "Colorful", Some("colorful.cn")),
    ("corsair", "Corsair", Some("corsair.com")),
    ("g.skill", "G.Skill", Some("gskill.com")),
    ("g skill", "G.Skill", Some("gskill.com")),
    ("gskill", "G.Skill", Some("gskill.com")),
    ("kingston", "Kingston", Some("kingston.com")),
    ("hyperx", "Kingston", Some("kingston.com")),
    ("crucial", "Crucial", Some("crucial.com")),
    ("micron", "Crucial", Some("crucial.com")),
    ("team", "TeamGroup", Some("teamgroupinc.com")),
    ("patriot", "Patriot", Some("patriotmemory.com")),
    ("adata", "ADATA", Some("adata.com")),
    ("xpg", "ADATA", Some("adata.com")),
    ("samsung", "Samsung", Some("samsung.com")),
    ("sk hynix", "SK hynix", Some("skhynix.com")),
    ("hynix", "SK hynix", Some("skhynix.com")),
    ("lexar", "Lexar", Some("lexar.com")),
    ("thermaltake", "Thermaltake", Some("thermaltake.com")),
    ("dell", "Dell", Some("dell.com")),
    ("hewlett", "HP", Some("hp.com")),
    ("hp", "HP", Some("hp.com")),
    ("lenovo", "Lenovo", Some("lenovo.com")),
    ("acer", "Acer", Some("acer.com")),
];

/// Short brand and web site for a maker string. Unknown makers keep their first word.
pub fn brand(maker: &str) -> (String, Option<&'static str>) {
    let m = format!("{} ", maker.trim().to_lowercase());
    for (needle, name, domain) in BRANDS {
        let hit = if needle.len() <= 4 && !needle.contains(' ') {
            // Short names only count as whole words ("msi", not "premsier").
            tokens(&m).iter().any(|t| t == needle)
        } else {
            m.starts_with(needle) || m.contains(&format!(" {needle}"))
        };
        if hit {
            return (name.to_string(), *domain);
        }
    }
    let first = maker.split(|c: char| c.is_whitespace() || c == ',').find(|w| !w.is_empty()).unwrap_or("");
    (first.to_string(), None)
}

/// Words that name a family or a brand rather than the model: left out of the key so a
/// shop title such as "RTX 5060 8GB" still counts as a match.
const SOFT: &[&str] = &["amd", "intel", "nvidia", "geforce", "radeon", "core", "the"];

/// Drops the extras Windows and the firmware add to processor and card names.
fn clean_model(kind: Kind, model: &str) -> String {
    let mut s = model.replace("(R)", "").replace("(TM)", "").replace("(tm)", "").replace(['®', '™'], "");
    // "CPU @ 3.60GHz" and everything after.
    if let Some(at) = s.find(" @ ") {
        s.truncate(at);
    }
    let mut words: Vec<&str> = s.split_whitespace().collect();
    match kind {
        Kind::Cpu => {
            // "8-Core Processor", "Six-Core Processor", "with Radeon Graphics", "13th Gen".
            if let Some(i) = words.iter().position(|w| w.eq_ignore_ascii_case("with") || w.eq_ignore_ascii_case("w/")) {
                words.truncate(i);
            }
            words.retain(|w| {
                let l = w.to_ascii_lowercase();
                !(l == "cpu" || l == "processor" || l.ends_with("-core") || l == "gen" || is_ordinal(&l))
            });
        }
        Kind::Gpu => {
            words.retain(|w| !w.eq_ignore_ascii_case("series"));
        }
        Kind::Board => {
            // MSI adds its internal number, like "(MS-7C91)".
            words.retain(|w| !w.to_ascii_uppercase().starts_with("(MS-"));
        }
        Kind::Ram => {}
    }
    words.join(" ")
}

fn is_ordinal(w: &str) -> bool {
    let digits = w.trim_end_matches(|c: char| c.is_ascii_alphabetic());
    !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()) && matches!(&w[digits.len()..], "st" | "nd" | "rd" | "th")
}

/// The search target for what the page asks, or None when the name is too vague to find
/// one product (no model number, like "AMD Radeon Graphics" or "Basic Display Adapter").
pub fn target(ask: &Ask) -> Option<Target> {
    let model = clean_model(ask.kind, ask.model.trim());
    if model.is_empty() || model.len() > 80 {
        return None;
    }
    // The processor and the chip on a card are named by their own brand, in the name.
    let maker = ask.maker.as_deref().map(str::trim).filter(|m| !m.is_empty());
    let (brand, domain) = match maker {
        Some(m) => brand(m),
        None => brand(&model),
    };
    let brand_tokens = tokens(&brand);
    let mut model_tokens = tokens(&model);
    // "Gigabyte B550 GAMING X V2" as a model: the brand is not part of the key.
    while model_tokens.first().is_some_and(|t| brand_tokens.contains(t)) {
        model_tokens.remove(0);
    }
    let key: Vec<String> = model_tokens.into_iter().filter(|t| !SOFT.contains(&t.as_str())).collect();
    if !key.iter().any(|t| t.chars().any(|c| c.is_ascii_digit())) {
        return None;
    }
    Some(Target { kind: ask.kind, brand, model, key, domain })
}

/// Words after a model name that make it another product: "RTX 5060 Ti", "RX 7900 XT",
/// "Ryzen 7 5700X3D", "B550 TOMAHAWK MAX", "B550 GAMING X V2".
const VARIANTS: &[&str] = &[
    "ti", "super", "xt", "xtx", "x3d", "3d", "gre", "le", "max", "plus", "pro", "ultra", "lite", "elite", "v2", "v3", "ii", "ax", "kf",
    "ks",
];

/// True when `text` names exactly the target's model: its key tokens in a row (spaces and
/// dashes may differ), not followed by a word that makes it a sibling product.
pub fn matches(key: &[String], text: &str) -> bool {
    let want: String = key.concat();
    if want.is_empty() {
        return false;
    }
    let t = tokens(text);
    for i in 0..t.len() {
        let mut run = String::new();
        for j in i..t.len() {
            run.push_str(&t[j]);
            if run == want {
                let next = t.get(j + 1).map(String::as_str);
                if next.is_some_and(|n| VARIANTS.contains(&n) && !key.iter().any(|k| k == n)) {
                    break;
                }
                return true;
            }
            if !want.starts_with(&run) {
                break;
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(kind: Kind, maker: Option<&str>, model: &str) -> Ask {
        Ask { kind, maker: maker.map(String::from), model: model.into() }
    }

    #[test]
    fn board_names_are_cleaned() {
        let t = target(&ask(Kind::Board, Some("Gigabyte Technology Co., Ltd."), "B550 GAMING X V2")).unwrap();
        assert_eq!(t.brand, "Gigabyte");
        assert_eq!(t.domain, Some("gigabyte.com"));
        assert_eq!(t.query(), "Gigabyte B550 GAMING X V2");
        assert_eq!(t.key, ["b550", "gaming", "x", "v2"]);
        assert_eq!(t.cache_key(), "board:gigabyte b550 gaming x v2");
        let msi = target(&ask(Kind::Board, Some("Micro-Star International Co., Ltd."), "MAG B550 TOMAHAWK (MS-7C91)")).unwrap();
        assert_eq!(msi.query(), "MSI MAG B550 TOMAHAWK");
    }

    #[test]
    fn processor_names_are_cleaned() {
        let amd = target(&ask(Kind::Cpu, None, "AMD Ryzen 7 5700X 8-Core Processor")).unwrap();
        assert_eq!(amd.query(), "AMD Ryzen 7 5700X");
        assert_eq!(amd.key, ["ryzen", "7", "5700x"]);
        let intel = target(&ask(Kind::Cpu, None, "13th Gen Intel(R) Core(TM) i7-13700K")).unwrap();
        assert_eq!(intel.query(), "Intel Core i7-13700K");
        assert_eq!(intel.key, ["i7", "13700k"]);
        let old = target(&ask(Kind::Cpu, None, "Intel(R) Core(TM) i5-9600K CPU @ 3.70GHz")).unwrap();
        assert_eq!(old.query(), "Intel Core i5-9600K");
        let apu = target(&ask(Kind::Cpu, None, "AMD Ryzen 5 5600G with Radeon Graphics")).unwrap();
        assert_eq!(apu.query(), "AMD Ryzen 5 5600G");
    }

    #[test]
    fn card_names_use_the_card_maker() {
        let t = target(&ask(Kind::Gpu, Some("Sapphire"), "AMD Radeon RX 7900 XTX")).unwrap();
        assert_eq!(t.query(), "Sapphire AMD Radeon RX 7900 XTX");
        assert_eq!(t.key, ["rx", "7900", "xtx"]);
        let nv = target(&ask(Kind::Gpu, None, "NVIDIA GeForce RTX 5060")).unwrap();
        assert_eq!(nv.brand, "NVIDIA");
        assert_eq!(nv.query(), "NVIDIA GeForce RTX 5060");
        assert_eq!(nv.key, ["rtx", "5060"]);
    }

    #[test]
    fn vague_names_get_no_search() {
        assert!(target(&ask(Kind::Gpu, None, "AMD Radeon(TM) Graphics")).is_none());
        assert!(target(&ask(Kind::Gpu, None, "Microsoft Basic Display Adapter")).is_none());
        assert!(target(&ask(Kind::Board, None, "")).is_none());
    }

    #[test]
    fn short_brands_need_a_whole_word() {
        assert_eq!(brand("MSI").0, "MSI");
        assert_eq!(brand("Premsier Boards").0, "Premsier");
        assert_eq!(brand("Team Group Inc.").0, "TeamGroup");
    }

    fn key(s: &[&str]) -> Vec<String> {
        s.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn matching_needs_the_exact_model() {
        let rtx = key(&["rtx", "5060"]);
        assert!(matches(&rtx, "PNY NVIDIA GeForce RTX 5060 Overclocked 8GB GDDR7"));
        assert!(matches(&rtx, "geforce-rtx5060-hero.jpg"));
        assert!(!matches(&rtx, "NVIDIA GeForce RTX 5060 Ti EAGLE MAX OC 16G"));
        assert!(!matches(&rtx, "RTX 5060Ti 16GB"));
        assert!(!matches(&rtx, "RTX 50 series"));

        let xtx = key(&["rx", "7900", "xtx"]);
        assert!(matches(&xtx, "Sapphire AMD Radeon RX 7900 XTX 24GB"));
        assert!(!matches(&xtx, "PowerColor AMD Radeon RX 7900 XT Graphics Card"));

        let ryzen = key(&["ryzen", "7", "5700x"]);
        assert!(matches(&ryzen, "AMD Ryzen 7 5700X 8-Core AM4"));
        assert!(!matches(&ryzen, "AMD Ryzen 7 5700 Processor (8 Cores/16 Threads)"));
        assert!(!matches(&ryzen, "AMD Ryzen 7 5700X3D"));

        let board = key(&["b550", "gaming", "x", "v2"]);
        assert!(matches(&board, "Buy Gigabyte B550 Gaming X V2 Motherboard [B550-GAMING-X-V2]"));
        assert!(matches(&board, "B550 GAMING X V2 (Rev. 1.4) - GIGABYTE France"));
        assert!(!matches(&board, "Gigabyte B550 Gaming X Motherboard"));
        assert!(!matches(&board, "Gigabyte B550M Gaming X V2"));
    }
}
