use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use serde_json::Value;
use url::Url;

const COUNTRIES: &[(&str, &str)] = &[
    ("AD", "Andorra"),
    ("AE", "United Arab Emirates (the)"),
    ("AF", "Afghanistan"),
    ("AG", "Antigua and Barbuda"),
    ("AI", "Anguilla"),
    ("AL", "Albania"),
    ("AM", "Armenia"),
    ("AO", "Angola"),
    ("AQ", "Antarctica"),
    ("AR", "Argentina"),
    ("AS", "American Samoa"),
    ("AT", "Austria"),
    ("AU", "Australia"),
    ("AW", "Aruba"),
    ("AX", "Åland Islands"),
    ("AZ", "Azerbaijan"),
    ("BA", "Bosnia and Herzegovina"),
    ("BB", "Barbados"),
    ("BD", "Bangladesh"),
    ("BE", "Belgium"),
    ("BF", "Burkina Faso"),
    ("BG", "Bulgaria"),
    ("BH", "Bahrain"),
    ("BI", "Burundi"),
    ("BJ", "Benin"),
    ("BL", "Saint Barthélemy"),
    ("BM", "Bermuda"),
    ("BN", "Brunei Darussalam"),
    ("BO", "Bolivia (Plurinational State of)"),
    ("BQ", "Bonaire, Sint Eustatius and Saba"),
    ("BR", "Brazil"),
    ("BS", "Bahamas (The)"),
    ("BT", "Bhutan"),
    ("BV", "Bouvet Island"),
    ("BW", "Botswana"),
    ("BY", "Belarus"),
    ("BZ", "Belize"),
    ("CA", "Canada"),
    ("CC", "Cocos (Keeling) Islands (the)"),
    ("CD", "Congo (the Democratic Republic of the)"),
    ("CF", "Central African Republic (the)"),
    ("CG", "Congo (the)"),
    ("CH", "Switzerland"),
    ("CI", "Côte d'Ivoire"),
    ("CK", "Cook Islands (the)"),
    ("CL", "Chile"),
    ("CM", "Cameroon"),
    ("CN", "China"),
    ("CO", "Colombia"),
    ("CR", "Costa Rica"),
    ("CU", "Cuba"),
    ("CV", "Cabo Verde"),
    ("CW", "Curaçao"),
    ("CX", "Christmas Island"),
    ("CY", "Cyprus"),
    ("CZ", "Czechia"),
    ("DE", "Germany"),
    ("DJ", "Djibouti"),
    ("DK", "Denmark"),
    ("DM", "Dominica"),
    ("DO", "Dominican Republic (the)"),
    ("DZ", "Algeria"),
    ("EC", "Ecuador"),
    ("EE", "Estonia"),
    ("EG", "Egypt"),
    ("EH", "Western Sahara*"),
    ("ER", "Eritrea"),
    ("ES", "Spain"),
    ("ET", "Ethiopia"),
    ("FI", "Finland"),
    ("FJ", "Fiji"),
    ("FK", "Falkland Islands (the) [Malvinas]"),
    ("FM", "Micronesia (Federated States of)"),
    ("FO", "Faroe Islands (the)"),
    ("FR", "France"),
    ("GA", "Gabon"),
    (
        "GB",
        "United Kingdom of Great Britain and Northern Ireland (the)",
    ),
    ("GD", "Grenada"),
    ("GE", "Georgia"),
    ("GF", "French Guiana"),
    ("GG", "Guernsey"),
    ("GH", "Ghana"),
    ("GI", "Gibraltar"),
    ("GL", "Greenland"),
    ("GM", "Gambia (the)"),
    ("GN", "Guinea"),
    ("GP", "Guadeloupe"),
    ("GQ", "Equatorial Guinea"),
    ("GR", "Greece"),
    ("GS", "South Georgia and the South Sandwich Islands"),
    ("GT", "Guatemala"),
    ("GU", "Guam"),
    ("GW", "Guinea-Bissau"),
    ("GY", "Guyana"),
    ("HK", "Hong Kong"),
    ("HM", "Heard Island and McDonald Islands"),
    ("HN", "Honduras"),
    ("HR", "Croatia"),
    ("HT", "Haiti"),
    ("HU", "Hungary"),
    ("ID", "Indonesia"),
    ("IE", "Ireland"),
    ("IL", "Israel"),
    ("IM", "Isle of Man"),
    ("IN", "India"),
    ("IO", "British Indian Ocean Territory (the)"),
    ("IQ", "Iraq"),
    ("IR", "Iran (Islamic Republic of)"),
    ("IS", "Iceland"),
    ("IT", "Italy"),
    ("JE", "Jersey"),
    ("JM", "Jamaica"),
    ("JO", "Jordan"),
    ("JP", "Japan"),
    ("KE", "Kenya"),
    ("KG", "Kyrgyzstan"),
    ("KH", "Cambodia"),
    ("KI", "Kiribati"),
    ("KM", "Comoros (the)"),
    ("KN", "Saint Kitts and Nevis"),
    ("KP", "Korea (the Democratic People's Republic of)"),
    ("KR", "Korea (the Republic of)"),
    ("KW", "Kuwait"),
    ("KY", "Cayman Islands (the)"),
    ("KZ", "Kazakhstan"),
    ("LA", "Lao People's Democratic Republic (the)"),
    ("LB", "Lebanon"),
    ("LC", "Saint Lucia"),
    ("LI", "Liechtenstein"),
    ("LK", "Sri Lanka"),
    ("LR", "Liberia"),
    ("LS", "Lesotho"),
    ("LT", "Lithuania"),
    ("LU", "Luxembourg"),
    ("LV", "Latvia"),
    ("LY", "Libya"),
    ("MA", "Morocco"),
    ("MC", "Monaco"),
    ("MD", "Moldova (the Republic of)"),
    ("ME", "Montenegro"),
    ("MF", "Saint Martin (French part)"),
    ("MG", "Madagascar"),
    ("MH", "Marshall Islands (the)"),
    ("MK", "North Macedonia"),
    ("ML", "Mali"),
    ("MM", "Myanmar"),
    ("MN", "Mongolia"),
    ("MO", "Macao"),
    ("MP", "Northern Mariana Islands (the)"),
    ("MQ", "Martinique"),
    ("MR", "Mauritania"),
    ("MS", "Montserrat"),
    ("MT", "Malta"),
    ("MU", "Mauritius"),
    ("MV", "Maldives"),
    ("MW", "Malawi"),
    ("MX", "Mexico"),
    ("MY", "Malaysia"),
    ("MZ", "Mozambique"),
    ("NA", "Namibia"),
    ("NC", "New Caledonia"),
    ("NE", "Niger (the)"),
    ("NF", "Norfolk Island"),
    ("NG", "Nigeria"),
    ("NI", "Nicaragua"),
    ("NL", "Netherlands (Kingdom of the)"),
    ("NO", "Norway"),
    ("NP", "Nepal"),
    ("NR", "Nauru"),
    ("NU", "Niue"),
    ("NZ", "New Zealand"),
    ("OM", "Oman"),
    ("PA", "Panama"),
    ("PE", "Peru"),
    ("PF", "French Polynesia"),
    ("PG", "Papua New Guinea"),
    ("PH", "Philippines (the)"),
    ("PK", "Pakistan"),
    ("PL", "Poland"),
    ("PM", "Saint Pierre and Miquelon"),
    ("PN", "Pitcairn"),
    ("PR", "Puerto Rico"),
    ("PS", "Palestine, State of"),
    ("PT", "Portugal"),
    ("PW", "Palau"),
    ("PY", "Paraguay"),
    ("QA", "Qatar"),
    ("RE", "Réunion"),
    ("RO", "Romania"),
    ("RS", "Serbia"),
    ("RU", "Russian Federation (the)"),
    ("RW", "Rwanda"),
    ("SA", "Saudi Arabia"),
    ("SB", "Solomon Islands"),
    ("SC", "Seychelles"),
    ("SD", "Sudan (the)"),
    ("SE", "Sweden"),
    ("SG", "Singapore"),
    ("SH", "Saint Helena, Ascension and Tristan da Cunha"),
    ("SI", "Slovenia"),
    ("SJ", "Svalbard and Jan Mayen"),
    ("SK", "Slovakia"),
    ("SL", "Sierra Leone"),
    ("SM", "San Marino"),
    ("SN", "Senegal"),
    ("SO", "Somalia"),
    ("SR", "Suriname"),
    ("SS", "South Sudan"),
    ("ST", "Sao Tome and Principe"),
    ("SV", "El Salvador"),
    ("SX", "Sint Maarten (Dutch part)"),
    ("SY", "Syrian Arab Republic (the)"),
    ("SZ", "Eswatini"),
    ("TC", "Turks and Caicos Islands (the)"),
    ("TD", "Chad"),
    ("TF", "French Southern Territories (the)"),
    ("TG", "Togo"),
    ("TH", "Thailand"),
    ("TJ", "Tajikistan"),
    ("TK", "Tokelau"),
    ("TL", "Timor-Leste"),
    ("TM", "Turkmenistan"),
    ("TN", "Tunisia"),
    ("TO", "Tonga"),
    ("TR", "Türkiye"),
    ("TT", "Trinidad and Tobago"),
    ("TV", "Tuvalu"),
    ("TW", "Taiwan (Province of China)"),
    ("TZ", "Tanzania, the United Republic of"),
    ("UA", "Ukraine"),
    ("UG", "Uganda"),
    ("UM", "United States Minor Outlying Islands (the)"),
    ("US", "United States of America (the)"),
    ("UY", "Uruguay"),
    ("UZ", "Uzbekistan"),
    ("VA", "Holy See (the)"),
    ("VC", "Saint Vincent and the Grenadines"),
    ("VE", "Venezuela (Bolivarian Republic of)"),
    ("VG", "Virgin Islands (British)"),
    ("VI", "Virgin Islands (U.S.)"),
    ("VN", "Viet Nam"),
    ("VU", "Vanuatu"),
    ("WF", "Wallis and Futuna"),
    ("WS", "Samoa"),
    ("YE", "Yemen"),
    ("YT", "Mayotte"),
    ("ZA", "South Africa"),
    ("ZM", "Zambia"),
    ("ZW", "Zimbabwe"),
];

const COUNTRY_NAME_ALIASES: &[(&str, &str)] = &[
    ("united states", "US"),
    ("united states of america", "US"),
    ("usa", "US"),
    ("united kingdom", "GB"),
    ("uk", "GB"),
    ("great britain", "GB"),
    ("south korea", "KR"),
    ("republic of korea", "KR"),
    ("north korea", "KP"),
    ("russia", "RU"),
    ("russian federation", "RU"),
    ("vietnam", "VN"),
    ("taiwan", "TW"),
    ("turkey", "TR"),
    ("czech republic", "CZ"),
    ("netherlands", "NL"),
    ("the netherlands", "NL"),
    ("philippines", "PH"),
    ("the philippines", "PH"),
    ("dominican republic", "DO"),
    ("united arab emirates", "AE"),
    ("uae", "AE"),
    ("bahamas", "BS"),
    ("bolivia", "BO"),
    ("venezuela", "VE"),
    ("iran", "IR"),
    ("syria", "SY"),
    ("moldova", "MD"),
    ("tanzania", "TZ"),
    ("ivory coast", "CI"),
    ("cote d'ivoire", "CI"),
    ("curacao", "CW"),
    ("reunion", "RE"),
    ("aland islands", "AX"),
];

struct CountryLookup {
    codes: HashSet<&'static str>,
    by_name: HashMap<String, &'static str>,
}

static COUNTRY_LOOKUP: OnceLock<CountryLookup> = OnceLock::new();

fn get_country_lookup() -> &'static CountryLookup {
    COUNTRY_LOOKUP.get_or_init(|| {
        let mut codes = HashSet::with_capacity(COUNTRIES.len());
        let mut by_name = HashMap::with_capacity(COUNTRIES.len() + COUNTRY_NAME_ALIASES.len());

        for &(code, name) in COUNTRIES {
            codes.insert(code);
            by_name.insert(name.to_lowercase(), code);
        }

        for &(alias, code) in COUNTRY_NAME_ALIASES {
            by_name.entry(alias.to_string()).or_insert(code);
        }

        CountryLookup { codes, by_name }
    })
}

pub fn resolve_country_code(country: Option<&str>) -> String {
    let raw = country.unwrap_or("").trim();
    if raw.is_empty() {
        return String::new();
    }

    let lookup = get_country_lookup();
    let upper = raw.to_uppercase();
    if lookup.codes.contains(upper.as_str()) {
        return upper;
    }

    let lower = raw.to_lowercase();
    lookup
        .by_name
        .get(&lower)
        .copied()
        .unwrap_or("")
        .to_string()
}

pub fn escape_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for c in input.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            other => out.push(other),
        }
    }
    out
}

pub fn get_string_prop(payload: &Value, key: &str) -> String {
    let Some(obj) = payload.as_object() else {
        return String::new();
    };
    let Some(val) = obj.get(key) else {
        return String::new();
    };
    match val {
        Value::Null => String::new(),
        Value::String(s) => s.trim().to_string(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.to_string(),
        other => other.to_string().trim().to_string(),
    }
}

fn is_disallowed_ipv4(ip: Ipv4Addr) -> bool {
    let octets = ip.octets();
    // 0.0.0.0/8 unspecified
    if octets[0] == 0 {
        return true;
    }
    if octets[0] == 127 {
        return true;
    }
    if octets[0] == 10 {
        return true;
    }
    if octets[0] == 172 && (16..=31).contains(&octets[1]) {
        return true;
    }
    if octets[0] == 192 && octets[1] == 168 {
        return true;
    }
    // 100.64.0.0/10 CGNAT
    if octets[0] == 100 && (64..=127).contains(&octets[1]) {
        return true;
    }
    // 169.254.0.0/16 link-local & cloud metadata
    if octets[0] == 169 && octets[1] == 254 {
        return true;
    }
    // 224.0.0.0/4 multicast
    if (224..=239).contains(&octets[0]) {
        return true;
    }
    if ip == Ipv4Addr::BROADCAST {
        return true;
    }

    false
}

fn is_disallowed_ipv6(ip: Ipv6Addr) -> bool {
    if ip.is_loopback() {
        return true;
    }
    if ip.is_unspecified() {
        return true;
    }
    // fe80::/10 link-local
    let first_segment = ip.segments()[0];
    if (first_segment & 0xffc0) == 0xfe80 {
        return true;
    }
    // fc00::/7 unique local
    if (first_segment & 0xfe00) == 0xfc00 {
        return true;
    }
    // ff00::/8 multicast
    if (first_segment & 0xff00) == 0xff00 {
        return true;
    }
    if let Some(ipv4) = ip.to_ipv4() {
        if is_disallowed_ipv4(ipv4) {
            return true;
        }
    }

    false
}

// public HTTPS only — blocks localhost, private IPs, and metadata endpoints
pub fn validate_packs_url(url_str: &str) -> bool {
    let parsed = match Url::parse(url_str) {
        Ok(u) => u,
        Err(_) => return false,
    };

    if parsed.scheme() != "https" {
        return false;
    }

    match parsed.host() {
        Some(url::Host::Ipv4(ip)) => {
            if is_disallowed_ipv4(ip) {
                return false;
            }
        }
        Some(url::Host::Ipv6(ip)) => {
            if is_disallowed_ipv6(ip) {
                return false;
            }
        }
        Some(url::Host::Domain(domain)) => {
            let d = domain.to_lowercase();
            if d == "localhost" || d.ends_with(".localhost") {
                return false;
            }
            let unbracketed = d.trim_start_matches('[').trim_end_matches(']');
            if let Ok(ip) = unbracketed.parse::<IpAddr>() {
                match ip {
                    IpAddr::V4(v4) => {
                        if is_disallowed_ipv4(v4) {
                            return false;
                        }
                    }
                    IpAddr::V6(v6) => {
                        if is_disallowed_ipv6(v6) {
                            return false;
                        }
                    }
                }
            }
        }
        None => return false,
    }

    true
}

pub fn normalize_avatar_url(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let normalized = if trimmed.starts_with("//") {
        format!("https:{}", trimmed)
    } else {
        trimmed.to_string()
    };
    if normalized.starts_with("https://") || normalized.starts_with("http://") {
        normalized
    } else {
        String::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn resolves_iso_codes_and_country_names_case_insensitively() {
        assert_eq!(resolve_country_code(Some("ES")), "ES");
        assert_eq!(resolve_country_code(Some("es")), "ES");
        assert_eq!(resolve_country_code(Some("Spain")), "ES");
        assert_eq!(resolve_country_code(Some("  spain  ")), "ES");
        assert_eq!(resolve_country_code(Some("Japan")), "JP");
        assert_eq!(
            resolve_country_code(Some("United States of America (the)")),
            "US"
        );
        assert_eq!(resolve_country_code(Some("United States")), "US");
        assert_eq!(resolve_country_code(Some("Korea (the Republic of)")), "KR");
        assert_eq!(resolve_country_code(Some("South Korea")), "KR");
        assert_eq!(resolve_country_code(Some("Türkiye")), "TR");
        assert_eq!(resolve_country_code(Some("Mexico")), "MX");
        assert_eq!(resolve_country_code(None), "");
        assert_eq!(resolve_country_code(Some("")), "");
        assert_eq!(resolve_country_code(Some("Atlantis")), "");
    }

    #[test]
    fn validates_packs_url_blocking_http_and_private_networks() {
        assert!(validate_packs_url("https://gitea.panver.cloud/"));
        assert!(validate_packs_url("https://172.15.0.1/packs"));
        assert!(validate_packs_url("https://172.32.0.1/packs"));

        assert!(!validate_packs_url("http://gitea.panver.cloud/"));
        assert!(!validate_packs_url("https://localhost/packs"));
        assert!(!validate_packs_url("https://127.0.0.1/packs"));
        assert!(!validate_packs_url("https://[::1]/packs"));
        assert!(!validate_packs_url("https://192.168.1.50/packs"));
        assert!(!validate_packs_url("https://10.0.0.1/packs"));
        assert!(!validate_packs_url("https://172.16.0.1/packs"));
        assert!(!validate_packs_url("https://172.31.255.255/packs"));
        assert!(!validate_packs_url("not-a-url"));

        assert!(!validate_packs_url("https://0.0.0.0/packs"));
        assert!(!validate_packs_url("https://0.0.0.0:8443/packs"));

        assert!(!validate_packs_url(
            "https://169.254.169.254/latest/meta-data"
        ));
        assert!(!validate_packs_url("https://169.254.0.1/packs"));

        assert!(!validate_packs_url("https://[fe80::1]/packs"));
        assert!(!validate_packs_url(
            "https://[fe80::200:5aee:feaa:20a2]/packs"
        ));
        assert!(!validate_packs_url("https://[::]/packs"));
        assert!(!validate_packs_url("https://100.64.0.1/packs"));
        assert!(!validate_packs_url("https://224.0.0.1/packs"));
        assert!(!validate_packs_url("https://[ff02::1]/packs"));
    }

    #[test]
    fn normalizes_avatar_urls() {
        assert_eq!(
            normalize_avatar_url(" //cdn.example.com/a.png "),
            "https://cdn.example.com/a.png"
        );
        assert_eq!(
            normalize_avatar_url("https://cdn.example.com/a.png"),
            "https://cdn.example.com/a.png"
        );
        assert_eq!(normalize_avatar_url("javascript:alert(1)"), "");
        assert_eq!(normalize_avatar_url("   "), "");
    }

    #[test]
    fn extracts_string_props_safely() {
        let payload = json!({
            "slug": "  evo-2026  ",
            "id": 42,
            "empty": null
        });
        assert_eq!(get_string_prop(&payload, "slug"), "evo-2026");
        assert_eq!(get_string_prop(&payload, "id"), "42");
        assert_eq!(get_string_prop(&payload, "empty"), "");
        assert_eq!(get_string_prop(&payload, "missing"), "");
    }
}
