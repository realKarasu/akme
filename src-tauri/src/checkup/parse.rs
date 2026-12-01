//! Turning what Windows hands back (CIM dates, Security Center states, event XML, registry
//! strings) into plain values.

/// Days from 1970-01-01 to a date, for any year from 1970 on.
fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m as i64 + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn valid_date(y: i64, m: u32, d: u32) -> bool {
    (1970..=9999).contains(&y) && (1..=12).contains(&m) && (1..=31).contains(&d)
}

/// A WMI date such as "20261201083000.500000+060" to seconds since 1970 (UTC).
pub fn cim_datetime(s: &str) -> Option<i64> {
    let s = s.trim();
    if s.len() < 14 || !s.is_char_boundary(14) {
        return None;
    }
    let num = |a: usize, b: usize| s.get(a..b)?.parse::<i64>().ok();
    let (y, mo, d) = (num(0, 4)?, num(4, 6)? as u32, num(6, 8)? as u32);
    let (h, mi, se) = (num(8, 10).unwrap_or(0), num(10, 12).unwrap_or(0), num(12, 14).unwrap_or(0));
    if !valid_date(y, mo, d) {
        return None;
    }
    let mut t = days_from_civil(y, mo, d) * 86400 + h * 3600 + mi * 60 + se;
    // The offset in minutes follows the sign at position 21.
    if let Some(sign) = s.get(21..22) {
        if let Some(off) = s.get(22..).and_then(|o| o.trim().parse::<i64>().ok()) {
            match sign {
                "+" => t -= off * 60,
                "-" => t += off * 60,
                _ => {}
            }
        }
    }
    Some(t)
}

/// An event time such as "2026-11-30T21:04:11.1234567Z" to seconds since 1970.
pub fn iso_datetime(s: &str) -> Option<i64> {
    let s = s.trim();
    let num = |a: usize, b: usize| s.get(a..b)?.parse::<i64>().ok();
    let (y, mo, d) = (num(0, 4)?, num(5, 7)? as u32, num(8, 10)? as u32);
    if !valid_date(y, mo, d) {
        return None;
    }
    let (h, mi, se) = (num(11, 13).unwrap_or(0), num(14, 16).unwrap_or(0), num(17, 19).unwrap_or(0));
    Some(days_from_civil(y, mo, d) * 86400 + h * 3600 + mi * 60 + se)
}

/// The "M/D/YYYY" or "YYYYMMDD" dates of installed updates to seconds since 1970.
pub fn update_date(s: &str) -> Option<i64> {
    let s = s.trim();
    let parts: Vec<&str> = s.split('/').collect();
    let (y, m, d) = if parts.len() == 3 {
        (parts[2].trim().parse().ok()?, parts[0].trim().parse().ok()?, parts[1].trim().parse().ok()?)
    } else if s.len() == 8 && s.bytes().all(|b| b.is_ascii_digit()) {
        (s[..4].parse().ok()?, s[4..6].parse().ok()?, s[6..].parse().ok()?)
    } else {
        return None;
    };
    valid_date(y, m, d).then(|| days_from_civil(y, m, d) * 86400)
}

/// Security Center's productState: (enabled, definitions up to date). Bits 12 and 13 hold
/// off (0), on (1), snoozed (2) or expired (3); only "on" scans.
pub fn av_state(state: u32) -> (bool, bool) {
    ((state >> 12) & 3 == 1, state & 0x10 == 0)
}

/// The value of an attribute in the first element of that name.
pub fn xml_attr(xml: &str, element: &str, attr: &str) -> Option<String> {
    let start = xml.find(&format!("<{element}"))?;
    let tag_end = xml[start..].find('>')? + start;
    let tag = &xml[start..tag_end];
    let key = format!("{attr}=");
    let at = tag.find(&key)? + key.len();
    let quote = tag[at..].chars().next()?;
    let rest = &tag[at + 1..];
    let end = rest.find(quote)?;
    Some(unescape(&rest[..end]))
}

/// The texts of the `<Data>` elements of an event, in order.
pub fn xml_data(xml: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(i) = rest.find("<Data") {
        rest = &rest[i + 5..];
        let Some(gt) = rest.find('>') else { break };
        if rest[..gt].ends_with('/') {
            out.push(String::new());
            rest = &rest[gt + 1..];
            continue;
        }
        rest = &rest[gt + 1..];
        let Some(end) = rest.find("</Data>") else { break };
        out.push(unescape(&rest[..end]));
        rest = &rest[end..];
    }
    out
}

fn unescape(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
}

/// The words after the last comma of "@%SystemRoot%\system32\powrprof.dll,-12,Balanced".
pub fn indirect_name(s: &str) -> String {
    let s = s.trim();
    if s.starts_with('@') {
        s.rsplit(',').next().unwrap_or(s).trim().to_string()
    } else {
        s.to_string()
    }
}

/// The kind of a power plan from its id.
pub fn power_kind(guid: &str) -> &'static str {
    match guid.trim().trim_matches(|c| c == '{' || c == '}').to_lowercase().as_str() {
        "a1841308-3541-4fab-bc81-f71556f20b4a" => "saver",
        "381b4222-f694-41f0-9685-ff5bb260df2e" => "balanced",
        "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c" => "high",
        "e9a42b02-d5df-448d-aa00-03f14749eb61" => "ultimate",
        _ => "other",
    }
}

/// The PagingFiles registry list: is there any page file at all?
pub fn page_file_on(lines: &[String]) -> bool {
    lines.iter().any(|l| !l.trim().is_empty())
}

/// A StartupApproved value: an odd first byte means turned off.
pub fn approved(bytes: &[u8]) -> bool {
    !matches!(bytes.first(), Some(b) if b & 1 == 1)
}

/// What a Device Manager error code means, in plain words.
pub fn device_code(code: u32) -> &'static str {
    match code {
        1 | 3 => "Its driver did not load.",
        10 => "It cannot start.",
        12 => "It conflicts with another device.",
        14 | 21 => "It needs a restart.",
        18 | 28 => "Its driver is missing.",
        19 => "Its settings in the registry are damaged.",
        22 => "It is turned off.",
        24 => "It is not present or not working.",
        31 => "Its driver could not be loaded.",
        39 | 41 => "Its driver is damaged or missing.",
        43 => "It stopped after reporting a problem.",
        45 => "It is not connected.",
        48 | 52 => "Windows blocked its driver.",
        _ => "Windows reports an error with it.",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cim_dates() {
        assert_eq!(cim_datetime("19700101000000.000000+000"), Some(0));
        // One hour ahead of UTC.
        assert_eq!(cim_datetime("19700101010000.000000+060"), Some(0));
        assert_eq!(cim_datetime("20240229120000.000000-000"), Some(1_709_208_000));
        assert_eq!(cim_datetime("20240229"), None);
        assert_eq!(cim_datetime("garbage-garbage-garbage"), None);
    }

    #[test]
    fn iso_and_update_dates() {
        assert_eq!(iso_datetime("2024-02-29T12:00:00.1234567Z"), Some(1_709_208_000));
        assert_eq!(update_date("2/29/2024"), Some(1_709_164_800));
        assert_eq!(update_date("20240229"), Some(1_709_164_800));
        assert_eq!(update_date(""), None);
        assert_eq!(update_date("13/1/2024"), None);
    }

    #[test]
    fn antivirus_states() {
        assert_eq!(av_state(397568), (true, true)); // 0x061100
        assert_eq!(av_state(393472), (false, true)); // 0x060100
        assert_eq!(av_state(397584), (true, false)); // 0x061110
        assert_eq!(av_state(401664), (false, true)); // 0x062100, snoozed
        assert_eq!(av_state(405760), (false, true)); // 0x063100, expired
    }

    #[test]
    fn event_xml() {
        let xml = r#"<Event><System><Provider Name='BugCheck'/><TimeCreated SystemTime='2026-11-30T21:04:11.12Z'/></System><EventData><Data Name='param1'>0x0000009f (0x3)</Data><Data/><Data Name='x'>a &amp; b</Data></EventData></Event>"#;
        assert_eq!(xml_attr(xml, "TimeCreated", "SystemTime").as_deref(), Some("2026-11-30T21:04:11.12Z"));
        assert_eq!(xml_attr(xml, "Provider", "Name").as_deref(), Some("BugCheck"));
        assert_eq!(xml_data(xml), vec!["0x0000009f (0x3)".to_string(), String::new(), "a & b".to_string()]);
    }

    #[test]
    fn registry_strings() {
        assert_eq!(indirect_name("@%SystemRoot%\\system32\\powrprof.dll,-12,Balanced"), "Balanced");
        assert_eq!(indirect_name("My plan"), "My plan");
        assert_eq!(power_kind("{A1841308-3541-4FAB-BC81-F71556F20B4A}"), "saver");
        assert_eq!(power_kind("381b4222-f694-41f0-9685-ff5bb260df2e"), "balanced");
        assert_eq!(power_kind("1234"), "other");
        assert!(!page_file_on(&[String::new()]));
        assert!(page_file_on(&["?:\\pagefile.sys".to_string()]));
        assert!(approved(&[2, 0, 0]));
        assert!(!approved(&[3, 0, 0]));
        assert!(approved(&[]));
    }
}
