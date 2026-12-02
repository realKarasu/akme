//! The online part: image search results, parsed and scored, then one image downloaded and
//! checked. Everything the web returns is untrusted: URLs are checked before any request, the
//! image must be a real JPEG, PNG or WebP of a sensible size, and pages are read as text only.

use super::name::{matches, Target};
use reqwest::{Client, Url};
use serde::Deserialize;
use std::sync::OnceLock;
use std::time::Duration;

/// A generic browser name: nothing about this PC or its user.
const AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
/// Largest search page read.
const PAGE_CAP: usize = 3 * 1024 * 1024;
/// Largest image kept.
pub const IMAGE_CAP: usize = 4 * 1024 * 1024;
/// How many images are tried for one part before giving up.
const TRIES: usize = 4;

/// A photo found online.
#[derive(Clone, Debug)]
pub struct Found {
    pub bytes: Vec<u8>,
    pub mime: &'static str,
    /// The page the photo comes from, shown as its site name.
    pub page: Option<String>,
}

/// One image result.
#[derive(Clone, Debug, PartialEq)]
pub struct Candidate {
    pub image: String,
    /// The search engine's own small copy, tried when the original refuses.
    pub thumb: Option<String>,
    pub page: Option<String>,
    pub title: String,
}

/// Only plain web addresses on public names: no local files, no addresses on this network.
pub fn safe_url(raw: &str) -> Option<Url> {
    let u = Url::parse(raw.trim()).ok()?;
    if !matches!(u.scheme(), "https" | "http") || !u.username().is_empty() || u.password().is_some() {
        return None;
    }
    let host = u.host_str()?.to_ascii_lowercase();
    // Addresses written as numbers (IPv4 or IPv6) are never fetched.
    if host.starts_with('[') || host.parse::<std::net::IpAddr>().is_ok() {
        return None;
    }
    let local = host == "localhost"
        || host.ends_with(".localhost")
        || host.ends_with(".local")
        || host.ends_with(".lan")
        || host.ends_with(".internal")
        || !host.contains('.');
    if local || u.port().is_some_and(|p| p != 80 && p != 443) {
        return None;
    }
    Some(u)
}

fn client() -> Result<&'static Client, String> {
    static CLIENT: OnceLock<Client> = OnceLock::new();
    if let Some(c) = CLIENT.get() {
        return Ok(c);
    }
    // reqwest is built without a TLS provider of its own: use ring, like the updater.
    if rustls::crypto::CryptoProvider::get_default().is_none() {
        let _ = rustls::crypto::ring::default_provider().install_default();
    }
    // Redirects follow the same rule as the first address.
    let redirects = reqwest::redirect::Policy::custom(|attempt| {
        if attempt.previous().len() >= 5 || safe_url(attempt.url().as_str()).is_none() {
            attempt.stop()
        } else {
            attempt.follow()
        }
    });
    let built = Client::builder()
        .user_agent(AGENT)
        .redirect(redirects)
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|_| "Akmē could not prepare a secure connection.".to_string())?;
    Ok(CLIENT.get_or_init(|| built))
}

/// The answer to a GET, cut at `cap` bytes (None when longer), with its content type.
async fn get(url: &Url, cap: usize) -> Result<Option<(Vec<u8>, String)>, String> {
    let resp = client()?
        .get(url.clone())
        .header("Accept-Language", "en-US,en;q=0.8")
        .send()
        .await
        .map_err(|_| "The photo search could not be reached.".to_string())?;
    if !resp.status().is_success() {
        return Ok(None);
    }
    let kind = resp.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or("").to_ascii_lowercase();
    if resp.content_length().is_some_and(|n| n as usize > cap) {
        return Ok(None);
    }
    let mut resp = resp;
    let mut body = Vec::new();
    while let Some(chunk) = resp.chunk().await.map_err(|_| "The photo download broke off.".to_string())? {
        body.extend_from_slice(&chunk);
        if body.len() > cap {
            return Ok(None);
        }
    }
    Ok(Some((body, kind)))
}

// ---------------- Bing images ----------------

/// The Bing image results page for a search, in English so titles are comparable.
pub fn bing_url(query: &str) -> Url {
    Url::parse_with_params(
        "https://www.bing.com/images/async",
        [("q", query), ("first", "0"), ("count", "35"), ("mmasync", "1"), ("mkt", "en-US"), ("setlang", "en"), ("cc", "US")],
    )
    .expect("fixed address")
}

#[derive(Deserialize)]
struct BingMeta {
    #[serde(default)]
    murl: String,
    #[serde(default)]
    turl: String,
    #[serde(default)]
    purl: String,
    #[serde(default)]
    t: String,
}

/// Decodes the few entities found in attribute values.
pub fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let (text, len) =
            [("&quot;", '"'), ("&amp;", '&'), ("&lt;", '<'), ("&gt;", '>'), ("&#39;", '\''), ("&#x27;", '\''), ("&apos;", '\'')]
                .iter()
                .find(|(e, _)| rest.starts_with(e))
                .map_or(('&', 1), |(e, c)| (*c, e.len()));
        out.push(text);
        rest = &rest[len..];
    }
    out.push_str(rest);
    out
}

/// The results of a Bing image page: each one is an `m="{json}"` attribute.
pub fn parse_bing(html: &str) -> Vec<Candidate> {
    let mut out = Vec::new();
    for part in html.split(" m=\"").skip(1) {
        let Some(end) = part.find('"') else { continue };
        let Ok(meta) = serde_json::from_str::<BingMeta>(&unescape(&part[..end])) else { continue };
        if meta.murl.is_empty() {
            continue;
        }
        let text = |s: String| Some(s).filter(|s| !s.is_empty());
        out.push(Candidate { image: meta.murl, thumb: text(meta.turl), page: text(meta.purl), title: unescape(&meta.t) });
        if out.len() >= 60 {
            break;
        }
    }
    out
}

// ---------------- DuckDuckGo, then the maker's page ----------------

/// A DuckDuckGo search limited to the maker's site.
pub fn ddg_url(target: &Target) -> Option<Url> {
    let domain = target.domain?;
    let q = format!("site:{domain} {}", target.query());
    Url::parse_with_params("https://html.duckduckgo.com/html/", [("q", q.as_str())]).ok()
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The result links of a DuckDuckGo HTML page, as (address, title). Ads are left out.
pub fn parse_ddg(html: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for part in html.split("class=\"result__a\"").skip(1) {
        let Some(h) = part.find("href=\"") else { continue };
        let rest = &part[h + 6..];
        let Some(end) = rest.find('"') else { continue };
        let href = unescape(&rest[..end]);
        // Links go through a redirect that carries the real address in `uddg`.
        let real = match href.find("uddg=") {
            Some(i) => percent_decode(href[i + 5..].split('&').next().unwrap_or("")),
            None => href.clone(),
        };
        if real.contains("duckduckgo.com/y.js") || real.contains("ad_domain=") {
            continue;
        }
        let title = rest[end..].split_once('>').map(|(_, t)| t.split('<').next().unwrap_or("")).unwrap_or("");
        out.push((real, unescape(title.trim())));
    }
    out
}

/// The `og:image` of a page, if it has one.
pub fn og_image(html: &str) -> Option<String> {
    for tag in html.split("<meta").skip(1) {
        let tag = tag.split('>').next().unwrap_or("");
        let lower = tag.to_ascii_lowercase();
        if !(lower.contains("property=\"og:image\"") || lower.contains("property='og:image'") || lower.contains("name=\"og:image\"")) {
            continue;
        }
        let at = lower.find("content=")?;
        let rest = &tag[at + 8..];
        let quote = rest.chars().next()?;
        if quote != '"' && quote != '\'' {
            return None;
        }
        let value = rest[1..].split(quote).next()?;
        return Some(unescape(value));
    }
    None
}

// ---------------- scoring ----------------

/// Shops whose product photos sit on plain white backgrounds.
const SHOPS: &[&str] = &[
    "media-amazon.com",
    "neweggimages.com",
    "newegg.com",
    "ldlc.com",
    "bbystatic.com",
    "scan.co.uk",
    "pccasegear.com",
    "bhphotovideo.com",
    "overclockers.co.uk",
    "alternate.de",
    "caseking.de",
    "mindfactory.de",
    "materiel.net",
    "microcenter.com",
    "pc-builds.com",
];

/// Video, social and forum sites: screenshots and photos of desks, not products.
const AVOID: &[&str] =
    &["ytimg.com", "youtube.com", "pinimg.com", "reddit.com", "redd.it", "fbcdn.net", "twimg.com", "tiktok", "instagram", "imgur.com"];

/// Titles of reviews, news and deals rather than product photos.
const NOISE: &[&str] = &[
    "review",
    "vs",
    "versus",
    "benchmark",
    "benchmarks",
    "unboxing",
    "bundle",
    "combo",
    "deal",
    "deals",
    "price",
    "prices",
    "slideshow",
    "open",
    "build",
    "laptop",
    "news",
    "announces",
    "announced",
    "comparison",
    "test",
    "tested",
    "leak",
    "leaked",
    "teardown",
    "repair",
    "broken",
];

fn host(u: &str) -> String {
    Url::parse(u).ok().and_then(|u| u.host_str().map(str::to_ascii_lowercase)).unwrap_or_default()
}

fn on(host: &str, domain: &str) -> bool {
    host == domain || host.ends_with(&format!(".{domain}"))
}

/// How well a result fits the part. None when it does not name the exact model.
pub fn score(target: &Target, c: &Candidate) -> Option<i32> {
    let in_title = matches(&target.key, &c.title);
    let page = c.page.as_deref().unwrap_or("");
    let in_url = matches(&target.key, &percent_decode(&c.image)) || matches(&target.key, &percent_decode(page));
    if !in_title && !in_url {
        return None;
    }
    let hosts = [host(&c.image), host(page)];
    if hosts.iter().any(|h| AVOID.iter().any(|a| h.contains(a))) {
        return None;
    }
    let mut s = if in_title { 3 } else { 1 };
    if in_title && in_url {
        s += 1;
    }
    if let Some(d) = target.domain {
        if hosts.iter().any(|h| on(h, d)) {
            s += 4;
        }
    }
    if hosts.iter().any(|h| SHOPS.iter().any(|shop| on(h, shop))) {
        s += 2;
    }
    let words = super::name::tokens(&c.title);
    if !target.brand.is_empty() && super::name::tokens(&target.brand).iter().all(|b| words.contains(b)) {
        s += 2;
    }
    s -= 3 * words.iter().filter(|w| NOISE.contains(&w.as_str())).count().min(2) as i32;
    (s > 0).then_some(s)
}

/// The fitting results, best first.
pub fn rank(target: &Target, list: Vec<Candidate>) -> Vec<Candidate> {
    let mut scored: Vec<(i32, usize, Candidate)> =
        list.into_iter().enumerate().filter_map(|(i, c)| score(target, &c).map(|s| (s, i, c))).collect();
    // Higher score first; the search engine's own order breaks ties.
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    scored.into_iter().map(|(_, _, c)| c).collect()
}

// ---------------- the image itself ----------------

/// The image type from its first bytes. Only JPEG, PNG and WebP are kept.
pub fn sniff(b: &[u8]) -> Option<&'static str> {
    if b.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if b.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if b.len() >= 12 && &b[..4] == b"RIFF" && &b[8..12] == b"WEBP" {
        Some("image/webp")
    } else {
        None
    }
}

/// Width and height, read from the header.
pub fn dimensions(b: &[u8]) -> Option<(u32, u32)> {
    let be16 = |i: usize| b.get(i..i + 2).map(|x| u16::from_be_bytes([x[0], x[1]]) as u32);
    let be32 = |i: usize| b.get(i..i + 4).map(|x| u32::from_be_bytes([x[0], x[1], x[2], x[3]]));
    let le16 = |i: usize| b.get(i..i + 2).map(|x| u16::from_le_bytes([x[0], x[1]]) as u32);
    let le24 = |i: usize| b.get(i..i + 3).map(|x| x[0] as u32 | (x[1] as u32) << 8 | (x[2] as u32) << 16);
    match sniff(b)? {
        "image/png" => Some((be32(16)?, be32(20)?)),
        "image/jpeg" => {
            let mut i = 2;
            while i + 9 < b.len() {
                if b[i] != 0xFF {
                    return None;
                }
                let marker = b[i + 1];
                if marker == 0xFF {
                    i += 1;
                    continue;
                }
                let len = be16(i + 2)? as usize;
                // Start of frame (baseline, progressive and the rest, not DHT, JPG or DAC).
                if (0xC0..=0xCF).contains(&marker) && !matches!(marker, 0xC4 | 0xC8 | 0xCC) {
                    return Some((be16(i + 7)?, be16(i + 5)?));
                }
                i += 2 + len;
            }
            None
        }
        _ => match b.get(12..16)? {
            b"VP8 " => Some((le16(26)? & 0x3FFF, le16(28)? & 0x3FFF)),
            b"VP8L" => {
                let v = u32::from_le_bytes([*b.get(21)?, *b.get(22)?, *b.get(23)?, *b.get(24)?]);
                Some(((v & 0x3FFF) + 1, ((v >> 14) & 0x3FFF) + 1))
            }
            b"VP8X" => Some((le24(24)? + 1, le24(27)? + 1)),
            _ => None,
        },
    }
}

/// The image type when the bytes are a photo Akmē keeps: an allowed type by header and by
/// content, at least 150 pixels a side and not a banner.
pub fn accept(bytes: &[u8], content_type: &str) -> Option<&'static str> {
    let declared = content_type.split(';').next().unwrap_or("").trim();
    if !matches!(declared, "image/jpeg" | "image/jpg" | "image/pjpeg" | "image/png" | "image/webp") {
        return None;
    }
    let mime = sniff(bytes)?;
    if bytes.len() > IMAGE_CAP || bytes.len() < 2048 {
        return None;
    }
    let (w, h) = dimensions(bytes)?;
    if w < 150 || h < 150 {
        return None;
    }
    let ratio = w as f32 / h as f32;
    (0.45..=2.3).contains(&ratio).then_some(mime)
}

async fn download(raw: &str) -> Option<Found> {
    let url = safe_url(raw)?;
    let (bytes, kind) = get(&url, IMAGE_CAP).await.ok()??;
    let mime = accept(&bytes, &kind)?;
    Some(Found { bytes, mime, page: None })
}

async fn first_good(target: &Target, list: Vec<Candidate>) -> Option<Found> {
    for c in rank(target, list).into_iter().take(TRIES) {
        let got = match download(&c.image).await {
            Some(f) => Some(f),
            None => match &c.thumb {
                Some(t) => download(t).await,
                None => None,
            },
        };
        if let Some(mut f) = got {
            f.page = c.page.clone().or(Some(c.image.clone()));
            return Some(f);
        }
    }
    None
}

async fn bing(query: &str) -> Result<Vec<Candidate>, String> {
    let Some((body, _)) = get(&bing_url(query), PAGE_CAP).await? else { return Ok(Vec::new()) };
    Ok(parse_bing(&String::from_utf8_lossy(&body)))
}

/// The maker's own product page, found through DuckDuckGo, and its `og:image`. Strict: the
/// image address itself must name the model, so a site-wide picture is never taken.
async fn maker_page(target: &Target) -> Result<Option<Found>, String> {
    let (Some(url), Some(domain)) = (ddg_url(target), target.domain) else { return Ok(None) };
    let Some((body, _)) = get(&url, PAGE_CAP).await? else { return Ok(None) };
    let results = parse_ddg(&String::from_utf8_lossy(&body));
    for (link, title) in results.into_iter().take(3) {
        let Some(page) = safe_url(&link) else { continue };
        if !on(&page.host_str().unwrap_or("").to_ascii_lowercase(), domain)
            || !(matches(&target.key, &title) || matches(&target.key, &percent_decode(&link)))
        {
            continue;
        }
        let Ok(Some((html, _))) = get(&page, PAGE_CAP).await else { continue };
        let Some(img) = og_image(&String::from_utf8_lossy(&html)) else { continue };
        let Some(img) = page.join(&img).ok().map(|u| u.to_string()) else { continue };
        if !matches(&target.key, &percent_decode(&img)) {
            continue;
        }
        if let Some(mut f) = download(&img).await {
            f.page = Some(link);
            return Ok(Some(f));
        }
    }
    Ok(None)
}

/// Looks the part up: Bing images with the kind of part, then without it, then the maker's
/// page through DuckDuckGo. Ok(None) means nothing fitted; Err means no answer at all
/// (offline), which is not remembered.
pub async fn find(target: &Target) -> Result<Option<Found>, String> {
    let mut reached = false;
    let mut last_err = None;
    for q in [format!("{} {}", target.query(), target.kind.noun()), target.query()] {
        match bing(&q).await {
            Ok(list) => {
                reached = true;
                if let Some(f) = first_good(target, list).await {
                    return Ok(Some(f));
                }
            }
            Err(e) => last_err = Some(e),
        }
    }
    match maker_page(target).await {
        Ok(Some(f)) => return Ok(Some(f)),
        Ok(None) => reached = true,
        Err(e) => last_err = Some(e),
    }
    match (reached, last_err) {
        (false, Some(e)) => Err(e),
        _ => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::super::name::{target, Ask, Kind};
    use super::*;

    const BING: &str = include_str!("testdata/bing_rx7900xtx.html");
    const DDG: &str = include_str!("testdata/ddg_b550.html");

    fn xtx() -> Target {
        target(&Ask { kind: Kind::Gpu, maker: None, model: "AMD Radeon RX 7900 XTX".into() }).unwrap()
    }

    #[test]
    fn bing_results_are_read() {
        let list = parse_bing(BING);
        assert_eq!(list.len(), 12);
        let first = &list[0];
        assert_eq!(first.image, "https://media.ldlc.com/r1600/ld/products/00/06/00/14/LD0006001404.jpg");
        assert_eq!(first.page.as_deref(), Some("https://www.ldlc.com/en/product/PB00535334.html"));
        assert!(first.thumb.as_deref().unwrap().starts_with("https://ts"));
        assert!(first.title.starts_with("Sapphire AMD Radeon RX 7900 XTX"));
        // Entities inside the JSON are decoded too.
        assert!(list.iter().any(|c| c.title == "ASRock > AMD Radeon™ RX 7900 XTX 24GB"));
    }

    #[test]
    fn bing_results_are_ranked_and_siblings_dropped() {
        let t = xtx();
        let ranked = rank(&t, parse_bing(BING));
        assert!(!ranked.is_empty());
        // A shop photo comes first; the RX 7900 XT never shows, the gallery and benchmark pages come last.
        assert!(ranked[0].image.contains("media-amazon.com") || ranked[0].image.contains("ldlc.com"));
        assert!(ranked.iter().all(|c| !c.title.contains("RX 7900 XT Graphics")));
        assert!(ranked.last().unwrap().title.starts_with("Slideshow"));
        // With the card maker known, its own card wins.
        let sapphire = target(&Ask { kind: Kind::Gpu, maker: Some("Sapphire".into()), model: "AMD Radeon RX 7900 XTX".into() }).unwrap();
        assert!(rank(&sapphire, parse_bing(BING))[0].title.starts_with("Sapphire"));
    }

    #[test]
    fn ddg_results_skip_ads() {
        let r = parse_ddg(DDG);
        assert!(r.iter().all(|(u, _)| !u.contains("y.js")));
        assert_eq!(r[0].0, "https://www.gigabyte.com/Motherboard/B550-GAMING-X-V2-rev-10-11-12");
        assert!(r[0].1.starts_with("B550 GAMING X V2"));
    }

    #[test]
    fn og_image_is_read() {
        let page = r#"<html><head><meta charset="utf-8"><meta property="og:title" content="X">
            <meta property="og:image" content="/img/B550-GAMING-X-V2.png?a=1&amp;b=2"></head></html>"#;
        assert_eq!(og_image(page).as_deref(), Some("/img/B550-GAMING-X-V2.png?a=1&b=2"));
        assert_eq!(og_image("<meta name=x content=y>"), None);
    }

    #[test]
    fn only_public_web_addresses() {
        assert!(safe_url("https://media.ldlc.com/a.jpg").is_some());
        assert!(safe_url("file:///C:/Windows/win.ini").is_none());
        assert!(safe_url("http://192.168.1.1/a.jpg").is_none());
        assert!(safe_url("http://[::1]/a.jpg").is_none());
        assert!(safe_url("http://localhost/a.jpg").is_none());
        assert!(safe_url("http://router/a.jpg").is_none());
        assert!(safe_url("https://user:pw@example.com/a.jpg").is_none());
        assert!(safe_url("https://example.com:8080/a.jpg").is_none());
    }

    fn png(w: u32, h: u32) -> Vec<u8> {
        let mut b = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        b.extend_from_slice(&w.to_be_bytes());
        b.extend_from_slice(&h.to_be_bytes());
        b.resize(4096, 0);
        b
    }

    fn jpeg(w: u16, h: u16) -> Vec<u8> {
        let mut b = vec![0xFF, 0xD8, 0xFF, 0xE0, 0, 16];
        b.extend_from_slice(b"JFIF\0\x01\x01\0\0\x01\0\x01\0\0");
        b.extend_from_slice(&[0xFF, 0xC0, 0, 17, 8]);
        b.extend_from_slice(&h.to_be_bytes());
        b.extend_from_slice(&w.to_be_bytes());
        b.resize(4096, 0);
        b
    }

    #[test]
    fn images_are_checked() {
        assert_eq!(dimensions(&png(800, 600)), Some((800, 600)));
        assert_eq!(dimensions(&jpeg(640, 480)), Some((640, 480)));
        assert_eq!(accept(&png(800, 600), "image/png"), Some("image/png"));
        assert_eq!(accept(&jpeg(640, 480), "image/jpeg; charset=binary"), Some("image/jpeg"));
        // The header and the bytes must both say image.
        assert_eq!(accept(&png(800, 600), "text/html"), None);
        assert_eq!(accept(b"<svg xmlns='http://www.w3.org/2000/svg'></svg>", "image/png"), None);
        assert_eq!(accept(b"GIF89a................", "image/gif"), None);
        // Too small, or a banner.
        assert_eq!(accept(&png(100, 100), "image/png"), None);
        assert_eq!(accept(&png(1280, 400), "image/png"), None);
        let mut big = png(800, 600);
        big.resize(IMAGE_CAP + 1, 0);
        assert_eq!(accept(&big, "image/png"), None);
    }

    #[test]
    fn webp_sizes_are_read() {
        let mut lossy = b"RIFF\0\0\0\0WEBPVP8 \0\0\0\0\0\0\0\x9d\x01\x2a".to_vec();
        lossy.extend_from_slice(&400u16.to_le_bytes());
        lossy.extend_from_slice(&300u16.to_le_bytes());
        assert_eq!(dimensions(&lossy), Some((400, 300)));
        let mut extended = b"RIFF\0\0\0\0WEBPVP8X\0\0\0\0\0\0\0\0".to_vec();
        extended.extend_from_slice(&[0x1F, 0x03, 0x00, 0x57, 0x02, 0x00]);
        assert_eq!(dimensions(&extended), Some((800, 600)));
    }

    #[test]
    fn entities_are_decoded() {
        assert_eq!(unescape("a &amp; b &quot;c&quot; &lt;d&gt; &#39;e&#39; & f"), "a & b \"c\" <d> 'e' & f");
        assert_eq!(percent_decode("B550%2DGAMING%20X"), "B550-GAMING X");
        assert_eq!(percent_decode("100%"), "100%");
    }
}
