use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use axum::http::{Method, StatusCode};
use serde_json::{json, Map, Value};

use crate::challonge::{
    BracketPlayer, BracketSet, ChallongeStation, ChallongeTournamentDetails, GraphqlId,
    ImportedPlayer, RecentTournament,
};
use crate::util::countries::resolve_country_code;
use crate::util::http_client::HttpClient;
use crate::util::rate_limiter::RateLimiter;
use crate::util::url::normalize_avatar_url;

pub const CHALLONGE_API_BASE: &str = "https://api.challonge.com/v2.1";
pub const CHALLONGE_V1_API_BASE: &str = "https://api.challonge.com/v1";
pub const RECENT_TOURNAMENTS_LIMIT: usize = 20;

// percent-encode path/query segments (keeps unreserved chars and !*'())
pub fn encode_uri_component(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for b in input.bytes() {
        match b {
            b'A'..=b'Z'
            | b'a'..=b'z'
            | b'0'..=b'9'
            | b'-'
            | b'_'
            | b'.'
            | b'!'
            | b'~'
            | b'*'
            | b'\''
            | b'('
            | b')' => out.push(b as char),
            _ => {
                out.push('%');
                out.push(
                    char::from_digit((b >> 4) as u32, 16)
                        .unwrap_or('0')
                        .to_ascii_uppercase(),
                );
                out.push(
                    char::from_digit((b & 0x0f) as u32, 16)
                        .unwrap_or('0')
                        .to_ascii_uppercase(),
                );
            }
        }
    }
    out
}

fn parse_json_bytes(body: &[u8]) -> Value {
    if body.is_empty() {
        return Value::Null;
    }
    serde_json::from_slice::<Value>(body).unwrap_or(Value::Null)
}

fn extract_detail_or_title(obj: &Map<String, Value>) -> Option<String> {
    let candidate = obj
        .get("detail")
        .filter(|v| !v.is_null())
        .or_else(|| obj.get("title").filter(|v| !v.is_null()));
    match candidate {
        Some(Value::String(s)) if !s.is_empty() => Some(s.clone()),
        _ => None,
    }
}

pub const CHALLONGE_API_QUOTA_EXCEEDED_MSG: &str = "Challonge API request limit exceeded. Your Challonge plan allows 500 requests per 30 days (this limit is set by Challonge, not Scoreko). Reduce usage or upgrade your Challonge plan.";

fn is_challonge_quota_error(status: StatusCode, message: &str) -> bool {
    if status == StatusCode::TOO_MANY_REQUESTS {
        return true;
    }
    let lower = message.to_ascii_lowercase();
    lower.contains("api request limit exceeded")
        || lower.contains("requests per 30 days")
        || lower.contains("your plan allows 500 requests")
}

pub fn format_challonge_error(payload: &Value, fallback: &str) -> String {
    let Some(p) = payload.as_object() else {
        return fallback.to_string();
    };

    if let Some(Value::Array(errors_arr)) = p.get("errors") {
        let msgs: Vec<String> = errors_arr
            .iter()
            .filter_map(|err| match err {
                Value::String(s) if !s.is_empty() => Some(s.clone()),
                Value::Object(obj) => extract_detail_or_title(obj),
                _ => None,
            })
            .collect();
        if !msgs.is_empty() {
            return msgs.join(", ");
        }
    }

    if let Some(Value::Object(errors_obj)) = p.get("errors") {
        if let Some(detail) = extract_detail_or_title(errors_obj) {
            return detail;
        }
    }

    if let Some(Value::String(err_str)) = p.get("error") {
        if !err_str.is_empty() {
            return err_str.clone();
        }
    }

    if let Some(Value::String(msg_str)) = p.get("message") {
        if !msg_str.is_empty() {
            return msg_str.clone();
        }
    }

    fallback.to_string()
}

pub fn format_challonge_http_error(status: StatusCode, payload: &Value, fallback: &str) -> String {
    let message = format_challonge_error(payload, fallback);
    if is_challonge_quota_error(status, &message) {
        return CHALLONGE_API_QUOTA_EXCEEDED_MSG.to_string();
    }
    message
}

fn extract_versioned_body<'a>(body: Option<&'a Value>, version_key: &str) -> Option<&'a Value> {
    let b = body?;
    if b.is_null() {
        return None;
    }
    if let Some(obj) = b.as_object() {
        if let Some(version_val) = obj.get(version_key) {
            return if version_val.is_null() {
                None
            } else {
                Some(version_val)
            };
        }
    }
    Some(b)
}

// Challonge v1 API keys are 40-char opaque strings; OAuth2 tokens are JWTs or 64+ char strings.
pub fn is_likely_oauth_token(token: &str) -> bool {
    let trimmed = token.trim();
    trimmed.contains('.') || trimmed.len() > 45
}

#[derive(Clone, Copy)]
pub struct ChallongeRequestSpec<'a> {
    pub method: &'a str,
    pub path: &'a str,
    pub body: Option<&'a Value>,
}

fn append_api_key_query(url: &str, token: &str) -> String {
    let sep = if url.contains('?') { '&' } else { '?' };
    format!("{}{}api_key={}", url, sep, encode_uri_component(token))
}

#[derive(Clone)]
pub struct ChallongeApiClient {
    pub http_client: HttpClient,
    pub v2_api_base: String,
    pub v1_api_base: String,
    pub rate_limiter: Arc<RateLimiter>,
}

impl Default for ChallongeApiClient {
    fn default() -> Self {
        Self::new()
    }
}

impl ChallongeApiClient {
    pub fn new() -> Self {
        Self {
            http_client: HttpClient::new(),
            v2_api_base: CHALLONGE_API_BASE.to_string(),
            v1_api_base: CHALLONGE_V1_API_BASE.to_string(),
            rate_limiter: Arc::new(RateLimiter::new(60, 60_000)),
        }
    }

    pub fn with_endpoints(
        mut self,
        v2_api_base: impl Into<String>,
        v1_api_base: impl Into<String>,
    ) -> Self {
        self.v2_api_base = v2_api_base.into().trim_end_matches('/').to_string();
        self.v1_api_base = v1_api_base.into().trim_end_matches('/').to_string();
        self
    }

    async fn execute_v1(
        &self,
        path: &str,
        token: &str,
        is_api_key: bool,
        http_method: Method,
        body: Option<&Value>,
    ) -> Result<Value, (StatusCode, String)> {
        let v1_body = extract_versioned_body(body, "v1");
        let base_url = format!("{}{}", self.v1_api_base, path);
        let v1_request_url = if is_api_key {
            append_api_key_query(&base_url, token)
        } else {
            base_url
        };

        let bearer_header = (!is_api_key).then(|| format!("Bearer {}", token));
        let mut headers: Vec<(&str, &str)> = vec![("Accept", "application/json")];
        if let Some(ref auth) = bearer_header {
            headers.push(("Authorization", auth));
        }

        let body_bytes = if let Some(b) = v1_body {
            headers.push(("Content-Type", "application/json"));
            Some(
                serde_json::to_vec(b)
                    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?,
            )
        } else {
            None
        };

        let v1_response = self
            .http_client
            .send(http_method, &v1_request_url, &headers, body_bytes)
            .await
            .map_err(|e| (StatusCode::BAD_GATEWAY, e))?;
        let v1_payload = parse_json_bytes(&v1_response.body);

        if v1_response.status.is_success() {
            return Ok(v1_payload);
        }

        if v1_response.status == StatusCode::UNAUTHORIZED {
            return Err((
                v1_response.status,
                "Invalid or expired Challonge API token".to_string(),
            ));
        }

        let status_text = v1_response.status.canonical_reason().unwrap_or("");
        let fallback = format!(
            "Challonge responded with {} {}",
            v1_response.status.as_u16(),
            status_text
        );
        Err((
            v1_response.status,
            format_challonge_http_error(v1_response.status, &v1_payload, fallback.trim()),
        ))
    }

    async fn execute_v2_once(
        &self,
        path: &str,
        token: &str,
        use_oauth_bearer: bool,
        http_method: Method,
        body: Option<&Value>,
    ) -> Result<(StatusCode, Value), String> {
        let request_url = format!("{}{}", self.v2_api_base, path);
        let v2_body = extract_versioned_body(body, "v2");

        let (auth_type, auth_header) = if use_oauth_bearer {
            ("v2", format!("Bearer {}", token))
        } else {
            ("v1", token.to_string())
        };

        let v2_headers: Vec<(&str, &str)> = vec![
            ("Accept", "application/json"),
            ("Content-Type", "application/vnd.api+json"),
            ("Authorization-Type", auth_type),
            ("Authorization", &auth_header),
        ];

        let v2_body_bytes = if let Some(b) = v2_body {
            Some(serde_json::to_vec(b).map_err(|e| e.to_string())?)
        } else {
            None
        };

        let v2_response = self
            .http_client
            .send(http_method, &request_url, &v2_headers, v2_body_bytes)
            .await?;
        let v2_payload = parse_json_bytes(&v2_response.body);
        Ok((v2_response.status, v2_payload))
    }

    // tries v2.1 first for OAuth tokens or v1 first for API keys, using version-specific routes/methods
    pub async fn request_challonge_versioned(
        &self,
        v2: ChallongeRequestSpec<'_>,
        v1: ChallongeRequestSpec<'_>,
        token: &str,
    ) -> Result<Value, String> {
        self.rate_limiter.acquire().await;

        let v2_method = Method::from_bytes(v2.method.as_bytes()).unwrap_or(Method::GET);
        let v1_method = Method::from_bytes(v1.method.as_bytes()).unwrap_or(Method::GET);
        let likely_oauth = is_likely_oauth_token(token);

        if !likely_oauth {
            match self
                .execute_v1(v1.path, token, true, v1_method, v1.body)
                .await
            {
                Ok(val) => return Ok(val),
                Err((status, v1_err)) => {
                    if matches!(
                        status,
                        StatusCode::UNAUTHORIZED
                            | StatusCode::NOT_FOUND
                            | StatusCode::UNPROCESSABLE_ENTITY
                    ) {
                        if let Ok((v2_status, v2_payload)) = self
                            .execute_v2_once(v2.path, token, false, v2_method.clone(), v2.body)
                            .await
                        {
                            if v2_status.is_success() {
                                return Ok(v2_payload);
                            }
                        }
                        if status == StatusCode::UNAUTHORIZED {
                            if let Ok((v2_status, v2_payload)) = self
                                .execute_v2_once(v2.path, token, true, v2_method, v2.body)
                                .await
                            {
                                if v2_status.is_success() {
                                    return Ok(v2_payload);
                                }
                            }
                        }
                    }
                    return Err(v1_err);
                }
            }
        }

        let (v2_status, v2_payload) = self
            .execute_v2_once(v2.path, token, true, v2_method.clone(), v2.body)
            .await?;

        if v2_status.is_success() {
            return Ok(v2_payload);
        }

        if v2_status == StatusCode::UNAUTHORIZED {
            if let Ok((retry_status, retry_payload)) = self
                .execute_v2_once(v2.path, token, false, v2_method, v2.body)
                .await
            {
                if retry_status.is_success() {
                    return Ok(retry_payload);
                }
            }
        }

        if matches!(
            v2_status,
            StatusCode::UNAUTHORIZED | StatusCode::NOT_FOUND | StatusCode::UNPROCESSABLE_ENTITY
        ) {
            if let Ok(v1_val) = self
                .execute_v1(v1.path, token, false, v1_method.clone(), v1.body)
                .await
            {
                return Ok(v1_val);
            }
            if v2_status == StatusCode::UNAUTHORIZED {
                if let Ok(v1_val) = self
                    .execute_v1(v1.path, token, true, v1_method, v1.body)
                    .await
                {
                    return Ok(v1_val);
                }
            }
        }

        let status_text = v2_status.canonical_reason().unwrap_or("");
        let fallback = format!(
            "Challonge responded with {} {}",
            v2_status.as_u16(),
            status_text
        );
        Err(format_challonge_http_error(
            v2_status,
            &v2_payload,
            fallback.trim(),
        ))
    }

    pub async fn request_challonge(
        &self,
        path: &str,
        token: &str,
        method: &str,
        body: Option<&Value>,
    ) -> Result<Value, String> {
        let spec = ChallongeRequestSpec { method, path, body };
        self.request_challonge_versioned(spec, spec, token).await
    }

    // v2.1 only, no v1 fallback (works with both OAuth tokens and API keys)
    pub async fn request_challonge_v2(
        &self,
        path: &str,
        token: &str,
        method: &str,
        body: Option<&Value>,
    ) -> Result<Value, String> {
        self.rate_limiter.acquire().await;

        let http_method = Method::from_bytes(method.as_bytes()).unwrap_or(Method::GET);
        let likely_oauth = is_likely_oauth_token(token);

        let (v2_status, v2_payload) = self
            .execute_v2_once(path, token, likely_oauth, http_method.clone(), body)
            .await?;

        if v2_status.is_success() {
            return Ok(v2_payload);
        }

        if v2_status == StatusCode::UNAUTHORIZED {
            if let Ok((retry_status, retry_payload)) = self
                .execute_v2_once(path, token, !likely_oauth, http_method, body)
                .await
            {
                if retry_status.is_success() {
                    return Ok(retry_payload);
                }
            }
            return Err("Invalid or expired Challonge API token".to_string());
        }

        let status_text = v2_status.canonical_reason().unwrap_or("");
        let fallback = format!(
            "Challonge responded with {} {}",
            v2_status.as_u16(),
            status_text
        );
        Err(format_challonge_http_error(
            v2_status,
            &v2_payload,
            fallback.trim(),
        ))
    }
}

fn is_challonge_locale_segment(segment: &str) -> bool {
    let bytes = segment.as_bytes();
    if bytes.len() == 2 && bytes.iter().all(u8::is_ascii_alphabetic) {
        return true;
    }
    if bytes.len() == 5
        && (bytes[2] == b'_' || bytes[2] == b'-')
        && bytes[..2].iter().all(u8::is_ascii_alphabetic)
        && bytes[3..].iter().all(u8::is_ascii_alphabetic)
    {
        return true;
    }
    false
}

fn extract_challonge_subdomain(host: &str) -> Option<&str> {
    let host_no_port = host.split(':').next().unwrap_or(host);
    let suffix = ".challonge.com";
    if host_no_port.len() <= suffix.len() {
        return None;
    }
    let split_at = host_no_port.len() - suffix.len();
    if !host_no_port.is_char_boundary(split_at)
        || !host_no_port[split_at..].eq_ignore_ascii_case(suffix)
    {
        return None;
    }
    let sub = &host_no_port[..split_at];
    if sub.is_empty()
        || sub.contains('.')
        || sub.eq_ignore_ascii_case("www")
        || sub.eq_ignore_ascii_case("api")
    {
        return None;
    }
    Some(sub)
}

pub fn normalize_tournament_slug(value: &str) -> String {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return String::new();
    }

    let mut s = trimmed;
    let mut subdomain: Option<&str> = None;

    let scheme_len = if s
        .as_bytes()
        .get(..8)
        .is_some_and(|b| b.eq_ignore_ascii_case(b"https://"))
    {
        Some(8)
    } else if s
        .as_bytes()
        .get(..7)
        .is_some_and(|b| b.eq_ignore_ascii_case(b"http://"))
    {
        Some(7)
    } else {
        None
    };

    if let Some(len) = scheme_len {
        let after_scheme = &s[len..];
        if let Some(slash_pos) = after_scheme.find('/') {
            if slash_pos > 0 {
                let host = &after_scheme[..slash_pos];
                subdomain = extract_challonge_subdomain(host);
                s = &after_scheme[slash_pos + 1..];
            }
        }
    }

    if let Some(q_pos) = s.find(['?', '#']) {
        s = &s[..q_pos];
    }

    let mut segments = s
        .trim_matches('/')
        .split('/')
        .filter(|seg| !seg.is_empty())
        .peekable();

    while let Some(&first) = segments.peek() {
        let mut rest = segments.clone();
        rest.next();
        if rest.peek().is_none() {
            break;
        }
        if first.eq_ignore_ascii_case("tournaments") || is_challonge_locale_segment(first) {
            segments.next();
        } else {
            break;
        }
    }

    let slug = segments.next().unwrap_or("");
    if slug.is_empty() {
        return String::new();
    }

    if let Some(sub) = subdomain {
        let prefix = format!("{}-", sub);
        if !slug
            .as_bytes()
            .get(..prefix.len())
            .is_some_and(|b| b.eq_ignore_ascii_case(prefix.as_bytes()))
        {
            return format!("{}{}", prefix, slug);
        }
    }

    slug.to_string()
}

fn resolve_tournament_slug(attributes: &Map<String, Value>, fallback_id: &str) -> String {
    let raw_slug = first_non_null(&[
        (attributes, "url"),
        (attributes, "slug"),
        (attributes, "identifier"),
    ])
    .map(json_value_to_string)
    .unwrap_or_else(|| fallback_id.to_string());
    let slug = normalize_tournament_slug(&raw_slug);
    if slug.is_empty() {
        return String::new();
    }

    if let Some(sub) = attributes
        .get("subdomain")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let prefix = format!("{}-", sub);
        if slug != fallback_id
            && !slug
                .as_bytes()
                .get(..prefix.len())
                .is_some_and(|b| b.eq_ignore_ascii_case(prefix.as_bytes()))
        {
            return format!("{}{}", prefix, slug);
        }
    }

    slug
}

fn json_value_to_string(val: &Value) -> String {
    match val {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        other => other.to_string(),
    }
}

fn first_non_null<'a>(sources: &[(&'a Map<String, Value>, &str)]) -> Option<&'a Value> {
    for &(map, key) in sources {
        if let Some(val) = map.get(key) {
            if !val.is_null() {
                return Some(val);
            }
        }
    }
    None
}

fn coalesce_string(sources: &[(&Map<String, Value>, &str)]) -> String {
    first_non_null(sources)
        .map(json_value_to_string)
        .unwrap_or_default()
}

fn json_i64(payload: &Map<String, Value>, keys: &[&str]) -> Option<i64> {
    for &key in keys {
        let Some(raw) = payload.get(key) else {
            continue;
        };
        match raw {
            Value::Number(n) => {
                if let Some(i) = n.as_i64() {
                    return Some(i);
                }
                if let Some(f) = n.as_f64() {
                    if f.is_finite() {
                        return Some(f as i64);
                    }
                }
            }
            Value::String(s) => {
                let trimmed = s.trim();
                if trimmed.is_empty() {
                    return Some(0);
                }
                if let Ok(parsed_i) = trimmed.parse::<i64>() {
                    return Some(parsed_i);
                }
                if let Ok(parsed_f) = trimmed.parse::<f64>() {
                    if parsed_f.is_finite() {
                        return Some(parsed_f as i64);
                    }
                }
            }
            _ => {}
        }
    }
    None
}

pub fn parse_recent_tournaments(payload: &Value) -> Vec<RecentTournament> {
    let mut rows: Vec<RecentTournament> = Vec::new();

    let mut push = |candidate: &Map<String, Value>| {
        let attributes = candidate
            .get("attributes")
            .and_then(Value::as_object)
            .unwrap_or(candidate);

        let id = coalesce_string(&[
            (candidate, "id"),
            (attributes, "id"),
            (attributes, "tournament_id"),
        ])
        .trim()
        .to_string();

        let name = coalesce_string(&[(attributes, "name"), (attributes, "full_name")])
            .trim()
            .to_string();

        let slug = resolve_tournament_slug(attributes, &id);

        if id.is_empty() || name.is_empty() || slug.is_empty() {
            return;
        }

        let timestamps = attributes
            .get("timestamps")
            .and_then(Value::as_object)
            .unwrap_or(attributes);

        let start_at = parse_timestamp_prop(
            attributes,
            &[
                "started_at",
                "start_at",
                "starts_at",
                "created_at",
                "startAt",
            ],
        )
        .or_else(|| {
            parse_timestamp_prop(
                timestamps,
                &["started_at", "starts_at", "start_at", "created_at"],
            )
        });

        let end_at =
            parse_timestamp_prop(attributes, &["completed_at", "end_at", "ended_at", "endAt"])
                .or_else(|| {
                    parse_timestamp_prop(timestamps, &["completed_at", "ended_at", "end_at"])
                });

        rows.push(RecentTournament {
            id: GraphqlId::String(id),
            name,
            slug,
            start_at,
            end_at,
        });
    };

    if let Some(arr) = payload.as_array() {
        for row in arr {
            if let Some(wrapper) = row.as_object() {
                let tournament = wrapper
                    .get("tournament")
                    .and_then(Value::as_object)
                    .unwrap_or(wrapper);
                push(tournament);
            }
        }
        return rows;
    }

    if let Some(p) = payload.as_object() {
        if let Some(tournament) = p.get("tournament").and_then(Value::as_object) {
            push(tournament);
            return rows;
        }

        if let Some(data) = p.get("data") {
            if let Some(data_arr) = data.as_array() {
                for row in data_arr {
                    if let Some(obj) = row.as_object() {
                        push(obj);
                    }
                }
            } else if let Some(data_obj) = data.as_object() {
                push(data_obj);
            } else {
                push(p);
            }
        } else {
            push(p);
        }
    }

    rows
}

fn split_pipe_display_name(raw_display_name: &str) -> Option<(String, String)> {
    // split "TEAM | Tag" only when both sides have text
    for (idx, _) in raw_display_name.match_indices('|') {
        if idx == 0 {
            continue;
        }
        let left = raw_display_name[..idx].trim();
        let right = raw_display_name[idx + 1..].trim();
        if !left.is_empty() && !right.is_empty() {
            return Some((left.to_string(), right.to_string()));
        }
    }
    None
}

pub fn parse_imported_players(payload: &Value) -> Vec<ImportedPlayer> {
    let mut order: Vec<String> = Vec::new();
    let mut map: HashMap<String, ImportedPlayer> = HashMap::new();

    let mut push = |candidate: &Map<String, Value>| {
        let attributes = candidate
            .get("attributes")
            .and_then(Value::as_object)
            .unwrap_or(candidate);

        let id = coalesce_string(&[
            (candidate, "id"),
            (attributes, "id"),
            (attributes, "participant_id"),
        ])
        .trim()
        .to_string();

        let raw_display_name = coalesce_string(&[
            (attributes, "display_name"),
            (attributes, "name"),
            (attributes, "username"),
            (attributes, "gamer_tag"),
        ])
        .trim()
        .to_string();

        if id.is_empty() || raw_display_name.is_empty() {
            return;
        }

        let (team_from_name, gamertag) = match split_pipe_display_name(&raw_display_name) {
            Some((t, g)) => (t, g),
            None => (String::new(), raw_display_name),
        };

        let explicit_team = coalesce_string(&[(attributes, "team_name")])
            .trim()
            .to_string();
        let team = if !explicit_team.is_empty() {
            explicit_team
        } else {
            team_from_name
        };

        let raw_seed = first_non_null(&[
            (attributes, "seed"),
            (candidate, "seed"),
            (attributes, "seed_number"),
            (candidate, "seed_number"),
        ]);

        let seed = match raw_seed {
            Some(Value::Number(n)) => n
                .as_i64()
                .or_else(|| n.as_f64().filter(|f| f.is_finite()).map(|f| f as i64)),
            Some(Value::String(s)) if !s.trim().is_empty() => {
                s.trim().parse::<i64>().ok().or_else(|| {
                    s.trim()
                        .parse::<f64>()
                        .ok()
                        .filter(|f| f.is_finite())
                        .map(|f| f as i64)
                })
            }
            _ => None,
        };

        let country_raw = attributes.get("country").and_then(Value::as_str);
        let country = resolve_country_code(country_raw);

        let twitter = coalesce_string(&[(attributes, "twitter_handle"), (attributes, "twitter")])
            .trim()
            .to_string();

        let raw_avatar_url = coalesce_string(&[
            (attributes, "attached_participatable_portrait_url"),
            (attributes, "attached_participant_portrait_url"),
            (attributes, "portrait_url"),
            (attributes, "icon_url"),
            (attributes, "avatar_url"),
        ]);
        let avatar_url = normalize_avatar_url(&raw_avatar_url);

        let final_rank = json_i64(attributes, &["final_rank", "finalRank"])
            .or_else(|| json_i64(candidate, &["final_rank", "finalRank"]))
            .filter(|&r| r > 0);

        let checked_in = attributes
            .get("checked_in")
            .or_else(|| attributes.get("checkedIn"))
            .and_then(Value::as_bool);

        let checked_in_at =
            first_non_null(&[(attributes, "checked_in_at"), (attributes, "checkedInAt")])
                .map(json_value_to_string)
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());

        let misc = first_non_null(&[(attributes, "misc")])
            .map(json_value_to_string)
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        let active = attributes.get("active").and_then(Value::as_bool);

        if !map.contains_key(&id) {
            order.push(id.clone());
        }

        map.insert(
            id.clone(),
            ImportedPlayer {
                id: id.clone(),
                gamertag,
                name: String::new(),
                team,
                country,
                twitter,
                twitch: None,
                avatar_url: Some(avatar_url),
                startgg_id: None,
                challonge_id: Some(id),
                seed,
                final_rank,
                checked_in,
                checked_in_at,
                misc,
                active,
            },
        );
    };

    if let Some(arr) = payload.as_array() {
        for row in arr {
            if let Some(wrapper) = row.as_object() {
                let participant = wrapper
                    .get("participant")
                    .and_then(Value::as_object)
                    .unwrap_or(wrapper);
                push(participant);
            }
        }
        return order.into_iter().filter_map(|id| map.remove(&id)).collect();
    }

    if let Some(p) = payload.as_object() {
        if let Some(data_arr) = p.get("data").and_then(Value::as_array) {
            for row in data_arr {
                if let Some(obj) = row.as_object() {
                    push(obj);
                }
            }
        } else if let Some(part_arr) = p.get("participants").and_then(Value::as_array) {
            for row in part_arr {
                if let Some(wrapper) = row.as_object() {
                    let participant = wrapper
                        .get("participant")
                        .and_then(Value::as_object)
                        .unwrap_or(wrapper);
                    push(participant);
                }
            }
        } else if let Some(part_obj) = p.get("participant").and_then(Value::as_object) {
            push(part_obj);
        } else if let Some(data_obj) = p.get("data").and_then(Value::as_object) {
            push(data_obj);
        }
    }

    order.into_iter().filter_map(|id| map.remove(&id)).collect()
}

fn is_truthy_json(val: Option<&Value>) -> bool {
    match val {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().map(|f| f != 0.0 && !f.is_nan()).unwrap_or(false),
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Array(_)) | Some(Value::Object(_)) => true,
    }
}

pub(crate) fn parse_scores_csv(scores_csv: &str) -> Option<(i64, i64)> {
    // grab the first "a-b" pair (can be negative for DQs, and CSV may list multiple sets)
    let bytes = scores_csv.as_bytes();
    let len = bytes.len();

    let parse_signed_digits = |start: usize| -> Option<(i64, usize)> {
        if start >= len {
            return None;
        }
        let mut idx = start;
        if bytes[idx] == b'-' {
            idx += 1;
        }
        let digits_start = idx;
        while idx < len && bytes[idx].is_ascii_digit() {
            idx += 1;
        }
        if idx == digits_start {
            return None;
        }
        let val = scores_csv[start..idx].parse::<i64>().ok()?;
        Some((val, idx))
    };

    for i in 0..len {
        if let Some((s1, after_s1)) = parse_signed_digits(i) {
            if after_s1 < len && bytes[after_s1] == b'-' {
                if let Some((s2, _after_s2)) = parse_signed_digits(after_s1 + 1) {
                    return Some((s1, s2));
                }
            }
        }
    }

    None
}

pub fn parse_matches(payload: &Value) -> Vec<BracketSet> {
    let mut rows: Vec<BracketSet> = Vec::new();

    let mut push = |candidate: &Map<String, Value>| {
        let attributes = candidate
            .get("attributes")
            .and_then(Value::as_object)
            .unwrap_or(candidate);

        let timestamps = attributes.get("timestamps").and_then(Value::as_object);
        let mut state = "pending".to_string();
        let attr_state = attributes.get("state").and_then(Value::as_str);
        if attr_state == Some("underway")
            || is_truthy_json(attributes.get("underway_at"))
            || is_truthy_json(timestamps.and_then(|ts| ts.get("underway_at")))
        {
            state = "in_progress".to_string();
        }
        if attr_state == Some("complete") {
            state = "completed".to_string();
        }

        let mut player1_id = String::new();
        let mut player2_id = String::new();
        let mut p1_score = Value::Null;
        let mut p2_score = Value::Null;

        let winner_id = attributes
            .get("winner_id")
            .filter(|v| is_truthy_json(Some(v)))
            .map(json_value_to_string);

        if let Some(pbp) = attributes
            .get("points_by_participant")
            .and_then(Value::as_array)
        {
            if let Some(p0) = pbp.first().and_then(Value::as_object) {
                if let Some(pid) = p0.get("participant_id").filter(|v| is_truthy_json(Some(v))) {
                    player1_id = json_value_to_string(pid);
                }
                p1_score = extract_pbp_score(p0.get("scores"));
            }
            if let Some(p1) = pbp.get(1).and_then(Value::as_object) {
                if let Some(pid) = p1.get("participant_id").filter(|v| is_truthy_json(Some(v))) {
                    player2_id = json_value_to_string(pid);
                }
                p2_score = extract_pbp_score(p1.get("scores"));
            }
        }

        if player1_id.is_empty() {
            player1_id = extract_player_id(candidate, attributes, "player1", "player1_id");
        }
        if player2_id.is_empty() {
            player2_id = extract_player_id(candidate, attributes, "player2", "player2_id");
        }
        if player1_id.is_empty() || player2_id.is_empty() {
            if let Some(rel_participants) = candidate
                .get("relationships")
                .and_then(Value::as_object)
                .and_then(|rels| rels.get("participants"))
                .and_then(Value::as_object)
                .and_then(|obj| obj.get("data"))
                .and_then(Value::as_array)
            {
                if player1_id.is_empty() {
                    if let Some(id_val) = rel_participants
                        .first()
                        .and_then(Value::as_object)
                        .and_then(|d| d.get("id"))
                        .filter(|v| is_truthy_json(Some(v)))
                    {
                        player1_id = json_value_to_string(id_val);
                    }
                }
                if player2_id.is_empty() {
                    if let Some(id_val) = rel_participants
                        .get(1)
                        .and_then(Value::as_object)
                        .and_then(|d| d.get("id"))
                        .filter(|v| is_truthy_json(Some(v)))
                    {
                        player2_id = json_value_to_string(id_val);
                    }
                }
            }
        }

        if p1_score.is_null() && p2_score.is_null() {
            if let Some(scores_csv) = attributes
                .get("scores_csv")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
            {
                if let Some((s1, s2)) = parse_scores_csv(scores_csv) {
                    p1_score = json!(s1);
                    p2_score = json!(s2);
                }
            }
        }

        let round_num = json_i64(attributes, &["round"]).unwrap_or(0);
        let id = coalesce_string(&[(candidate, "id"), (attributes, "id")]);

        let player1 = (!player1_id.is_empty()).then(|| BracketPlayer {
            id: player1_id,
            gamertag: "Unknown".to_string(),
            team: None,
            score: Some(p1_score),
        });

        let player2 = (!player2_id.is_empty()).then(|| BracketPlayer {
            id: player2_id,
            gamertag: "Unknown".to_string(),
            team: None,
            score: Some(p2_score),
        });

        let identifier = coalesce_string(&[(candidate, "identifier"), (attributes, "identifier")]);
        let completed_at = if state == "completed" {
            parse_timestamp_prop(attributes, &["completed_at", "updated_at"]).or_else(|| {
                timestamps.and_then(|ts| parse_timestamp_prop(ts, &["completed_at", "updated_at"]))
            })
        } else {
            None
        };

        rows.push(BracketSet {
            id,
            full_round_text: String::new(),
            round: round_num,
            state,
            player1,
            player2,
            winner_id,
            identifier: (!identifier.is_empty()).then_some(identifier),
            station_name: None,
            stream_name: None,
            completed_at,
        });
    };

    if let Some(arr) = payload.as_array() {
        for row in arr {
            if let Some(wrapper) = row.as_object() {
                let match_obj = wrapper
                    .get("match")
                    .and_then(Value::as_object)
                    .unwrap_or(wrapper);
                push(match_obj);
            }
        }
    } else if let Some(p) = payload.as_object() {
        if let Some(data_arr) = p.get("data").and_then(Value::as_array) {
            for row in data_arr {
                if let Some(obj) = row.as_object() {
                    push(obj);
                }
            }
        }
    }

    let is_double_elim = rows.iter().any(|r| r.round < 0);
    let min_loser_round = if is_double_elim {
        rows.iter()
            .map(|r| r.round)
            .filter(|&r| r < 0)
            .min()
            .unwrap_or(0)
    } else {
        0
    };

    let mut w_rounds_set: HashSet<i64> = HashSet::new();
    for r in &rows {
        if r.round > 0 {
            w_rounds_set.insert(r.round);
        }
    }
    let mut w_rounds: Vec<i64> = w_rounds_set.into_iter().collect();
    w_rounds.sort_by_key(|&r| std::cmp::Reverse(r));

    let single_match_rounds: Vec<i64> = w_rounds
        .iter()
        .copied()
        .filter(|&r| rows.iter().filter(|x| x.round == r).count() == 1)
        .collect();

    let mut wf_round: i64 = -1;
    let mut gf_round: i64 = -1;
    let mut gf_reset_round: i64 = -1;

    if is_double_elim {
        if single_match_rounds.len() >= 3 {
            gf_reset_round = single_match_rounds[0];
            gf_round = single_match_rounds[1];
            wf_round = single_match_rounds[2];
        } else if single_match_rounds.len() == 2 {
            gf_round = single_match_rounds[0];
            wf_round = single_match_rounds[1];
        } else if single_match_rounds.len() == 1 {
            wf_round = single_match_rounds[0];
            if let Some(wf_index) = w_rounds.iter().position(|&r| r == wf_round) {
                if wf_index > 0 {
                    gf_round = w_rounds[wf_index - 1];
                }
            }
        } else if single_match_rounds.is_empty() && !w_rounds.is_empty() {
            gf_round = w_rounds[0];
            wf_round = if w_rounds.len() > 1 { w_rounds[1] } else { -1 };
        }
    } else if !single_match_rounds.is_empty() {
        gf_round = single_match_rounds[0];
    }

    for m in &mut rows {
        if m.round > 0 {
            if m.round == gf_reset_round {
                m.full_round_text = "Grand Final Reset".to_string();
            } else if m.round == gf_round {
                m.full_round_text = "Grand Final".to_string();
            } else if m.round == wf_round {
                m.full_round_text = "Winners Final".to_string();
            } else {
                let pivot_round = if wf_round != -1 { wf_round } else { gf_round };
                let wf_index = w_rounds.iter().position(|&r| r == pivot_round);
                if let Some(idx) = wf_index {
                    if w_rounds.get(idx + 1) == Some(&m.round) {
                        m.full_round_text = if is_double_elim {
                            "Winners Semi-Finals".to_string()
                        } else {
                            "Semi-Finals".to_string()
                        };
                    } else if w_rounds.get(idx + 2) == Some(&m.round) {
                        m.full_round_text = if is_double_elim {
                            "Winners Quarter-Finals".to_string()
                        } else {
                            "Quarter-Finals".to_string()
                        };
                    } else {
                        m.full_round_text = if is_double_elim {
                            format!("Winners Round {}", m.round)
                        } else {
                            format!("Round {}", m.round)
                        };
                    }
                } else {
                    m.full_round_text = if is_double_elim {
                        format!("Winners Round {}", m.round)
                    } else {
                        format!("Round {}", m.round)
                    };
                }
            }
        } else if m.round < 0 {
            if m.round == min_loser_round {
                m.full_round_text = "Losers Final".to_string();
            } else if m.round == min_loser_round + 1 {
                m.full_round_text = "Losers Semi-Finals".to_string();
            } else if m.round == min_loser_round + 2 {
                m.full_round_text = "Losers Quarter-Finals".to_string();
            } else {
                m.full_round_text = format!("Losers Round {}", m.round.abs());
            }
        }
    }

    rows
}

fn normalize_score_value(val: &Value) -> Value {
    match val {
        Value::Number(n) => Value::Number(n.clone()),
        Value::String(s) => {
            let trimmed = s.trim();
            if let Ok(i) = trimmed.parse::<i64>() {
                json!(i)
            } else {
                Value::String(s.clone())
            }
        }
        _ => Value::Null,
    }
}

fn extract_pbp_score(pts: Option<&Value>) -> Value {
    match pts {
        Some(Value::Array(arr)) if !arr.is_empty() => normalize_score_value(&arr[0]),
        Some(v) => normalize_score_value(v),
        None => Value::Null,
    }
}

fn extract_player_id(
    candidate: &Map<String, Value>,
    attributes: &Map<String, Value>,
    rel_key: &str,
    attr_key: &str,
) -> String {
    if let Some(attr_val) = attributes.get(attr_key).filter(|v| is_truthy_json(Some(v))) {
        return json_value_to_string(attr_val);
    }

    if let Some(id_val) = candidate
        .get("relationships")
        .and_then(Value::as_object)
        .and_then(|rels| rels.get(rel_key))
        .and_then(Value::as_object)
        .and_then(|player_obj| player_obj.get("data"))
        .and_then(Value::as_object)
        .and_then(|data_obj| data_obj.get("id"))
        .filter(|v| is_truthy_json(Some(v)))
    {
        return json_value_to_string(id_val);
    }

    String::new()
}

pub fn parse_stations(payload: &Value) -> Vec<ChallongeStation> {
    let mut rows: Vec<ChallongeStation> = Vec::new();

    let mut push = |candidate: &Map<String, Value>| {
        let attributes = candidate
            .get("attributes")
            .and_then(Value::as_object)
            .unwrap_or(candidate);

        let id = coalesce_string(&[(candidate, "id"), (attributes, "id")])
            .trim()
            .to_string();
        let name = coalesce_string(&[(attributes, "name"), (candidate, "name")])
            .trim()
            .to_string();

        if id.is_empty() || name.is_empty() {
            return;
        }

        let raw_match_id = extract_player_id(candidate, attributes, "match", "match_id");
        let trimmed_match_id = raw_match_id.trim();
        let match_id = if trimmed_match_id.is_empty() || trimmed_match_id == "0" {
            None
        } else {
            Some(trimmed_match_id.to_string())
        };

        let raw_stream = coalesce_string(&[(attributes, "stream_url"), (candidate, "stream_url")])
            .trim()
            .to_string();
        let stream_url = (!raw_stream.is_empty()).then_some(raw_stream);

        rows.push(ChallongeStation {
            id,
            name,
            match_id,
            stream_url,
        });
    };

    if let Some(arr) = payload.as_array() {
        for row in arr {
            if let Some(wrapper) = row.as_object() {
                let station = wrapper
                    .get("station")
                    .and_then(Value::as_object)
                    .unwrap_or(wrapper);
                push(station);
            }
        }
        return rows;
    }

    if let Some(p) = payload.as_object() {
        if let Some(station_obj) = p.get("station").and_then(Value::as_object) {
            push(station_obj);
            return rows;
        }
        if let Some(data) = p.get("data") {
            if let Some(data_arr) = data.as_array() {
                for row in data_arr {
                    if let Some(obj) = row.as_object() {
                        push(obj);
                    }
                }
            } else if let Some(data_obj) = data.as_object() {
                push(data_obj);
            }
        }
    }

    rows
}

pub fn parse_tournament_details(payload: &Value) -> Option<ChallongeTournamentDetails> {
    let candidate = payload.as_object().and_then(|obj| {
        obj.get("tournament")
            .and_then(Value::as_object)
            .or_else(|| obj.get("data").and_then(Value::as_object))
            .or(Some(obj))
    })?;

    let attributes = candidate
        .get("attributes")
        .and_then(Value::as_object)
        .unwrap_or(candidate);

    let id = coalesce_string(&[(candidate, "id"), (attributes, "id")])
        .trim()
        .to_string();
    let name = coalesce_string(&[(attributes, "name"), (attributes, "full_name")])
        .trim()
        .to_string();
    let slug = resolve_tournament_slug(attributes, &id);

    if id.is_empty() && slug.is_empty() {
        return None;
    }

    let state = coalesce_string(&[(attributes, "state")])
        .trim()
        .to_lowercase();
    let state = if state.is_empty() {
        "pending".to_string()
    } else {
        state
    };

    let tournament_type = coalesce_string(&[(attributes, "tournament_type")])
        .trim()
        .to_string();
    let game_name = first_non_null(&[(attributes, "game_name")])
        .map(json_value_to_string)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let description = first_non_null(&[(attributes, "description")])
        .map(json_value_to_string)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let full_challonge_url = first_non_null(&[
        (attributes, "full_challonge_url"),
        (attributes, "live_image_url"),
    ])
    .map(json_value_to_string)
    .map(|s| s.trim().to_string())
    .filter(|s| !s.is_empty())
    .or_else(|| (!slug.is_empty()).then(|| format!("https://challonge.com/{}", slug)));

    let participants_count = json_i64(attributes, &["participants_count"]);
    let progress_meter = json_i64(attributes, &["progress_meter"]);
    let check_in_duration = json_i64(attributes, &["check_in_duration"]).filter(|&v| v > 0);
    let open_signup = attributes.get("open_signup").and_then(Value::as_bool);
    let hold_third_place_match = attributes
        .get("hold_third_place_match")
        .and_then(Value::as_bool);
    let grand_finals_modifier = first_non_null(&[(attributes, "grand_finals_modifier")])
        .map(json_value_to_string)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let started_at = first_non_null(&[(attributes, "started_at")])
        .map(json_value_to_string)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let completed_at = first_non_null(&[(attributes, "completed_at")])
        .map(json_value_to_string)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    Some(ChallongeTournamentDetails {
        id: if id.is_empty() { slug.clone() } else { id },
        name: if name.is_empty() { slug.clone() } else { name },
        slug,
        state,
        tournament_type: if tournament_type.is_empty() {
            "double elimination".to_string()
        } else {
            tournament_type
        },
        game_name,
        description,
        full_challonge_url,
        participants_count,
        progress_meter,
        check_in_duration,
        open_signup,
        hold_third_place_match,
        grand_finals_modifier,
        started_at,
        completed_at,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChallongeHistoryTournament {
    pub id: String,
    pub name: String,
    pub slug: String,
    pub state: String,
    pub completed: bool,
    pub game_name: Option<String>,
    pub url: Option<String>,
    pub participants_count: Option<i64>,
    pub start_at: Option<i64>,
    pub end_at: Option<i64>,
}

pub fn parse_timestamp_prop(payload: &Map<String, Value>, keys: &[&str]) -> Option<i64> {
    for &key in keys {
        let Some(raw) = payload.get(key) else {
            continue;
        };
        match raw {
            Value::Number(n) => {
                if let Some(i) = n.as_i64().filter(|&v| v > 0) {
                    return Some(i);
                }
                if let Some(f) = n.as_f64().filter(|f| f.is_finite() && *f > 0.0) {
                    return Some(f as i64);
                }
            }
            Value::String(s) => {
                let trimmed = s.trim();
                if trimmed.is_empty() {
                    continue;
                }
                if let Ok(i) = trimmed.parse::<i64>() {
                    if i > 0 {
                        return Some(i);
                    }
                }
                if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(trimmed) {
                    return Some(dt.timestamp());
                }
            }
            _ => {}
        }
    }
    None
}

pub fn parse_history_tournaments(payload: &Value) -> Vec<ChallongeHistoryTournament> {
    let mut rows: Vec<ChallongeHistoryTournament> = Vec::new();

    let mut push = |candidate: &Map<String, Value>| {
        let attributes = candidate
            .get("attributes")
            .and_then(Value::as_object)
            .unwrap_or(candidate);

        let id = coalesce_string(&[
            (candidate, "id"),
            (attributes, "id"),
            (attributes, "tournament_id"),
        ])
        .trim()
        .to_string();

        let name = coalesce_string(&[(attributes, "name"), (attributes, "full_name")])
            .trim()
            .to_string();

        let slug = resolve_tournament_slug(attributes, &id);

        if id.is_empty() || name.is_empty() || slug.is_empty() {
            return;
        }

        let state = coalesce_string(&[(attributes, "state")])
            .trim()
            .to_ascii_lowercase();
        let completed = state == "complete" || state == "completed";

        let game_name = first_non_null(&[(attributes, "game_name")])
            .map(json_value_to_string)
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        let url = first_non_null(&[(attributes, "full_challonge_url")])
            .map(json_value_to_string)
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .or_else(|| Some(format!("https://challonge.com/{}", slug)));

        let timestamps = attributes
            .get("timestamps")
            .and_then(Value::as_object)
            .unwrap_or(attributes);

        let start_at = parse_timestamp_prop(
            attributes,
            &["started_at", "start_at", "created_at", "startAt"],
        )
        .or_else(|| parse_timestamp_prop(timestamps, &["started_at", "starts_at", "created_at"]));

        let end_at =
            parse_timestamp_prop(attributes, &["completed_at", "end_at", "ended_at", "endAt"])
                .or_else(|| parse_timestamp_prop(timestamps, &["completed_at", "ended_at"]));

        let participants_count = json_i64(attributes, &["participants_count"]);

        rows.push(ChallongeHistoryTournament {
            id,
            name,
            slug,
            state,
            completed,
            game_name,
            url,
            participants_count,
            start_at,
            end_at,
        });
    };

    if let Some(arr) = payload.as_array() {
        for row in arr {
            if let Some(wrapper) = row.as_object() {
                let tournament = wrapper
                    .get("tournament")
                    .and_then(Value::as_object)
                    .unwrap_or(wrapper);
                push(tournament);
            }
        }
        return rows;
    }

    if let Some(p) = payload.as_object() {
        if let Some(tournament) = p.get("tournament").and_then(Value::as_object) {
            push(tournament);
            return rows;
        }
        if let Some(data) = p.get("data") {
            if let Some(data_arr) = data.as_array() {
                for row in data_arr {
                    if let Some(obj) = row.as_object() {
                        push(obj);
                    }
                }
            } else if let Some(data_obj) = data.as_object() {
                push(data_obj);
            } else {
                push(p);
            }
        } else {
            push(p);
        }
    }

    rows
}

pub fn parse_history_participants(
    payload: &Value,
) -> Vec<crate::player_history::HistoryParticipant> {
    let mut order: Vec<String> = Vec::new();
    let mut map: HashMap<String, crate::player_history::HistoryParticipant> = HashMap::new();

    let mut push = |candidate: &Map<String, Value>| {
        let attributes = candidate
            .get("attributes")
            .and_then(Value::as_object)
            .unwrap_or(candidate);

        let id = coalesce_string(&[
            (candidate, "id"),
            (attributes, "id"),
            (attributes, "participant_id"),
        ])
        .trim()
        .to_string();

        let raw_display_name = coalesce_string(&[
            (attributes, "display_name"),
            (attributes, "name"),
            (attributes, "username"),
            (attributes, "gamer_tag"),
        ])
        .trim()
        .to_string();

        if id.is_empty() || raw_display_name.is_empty() {
            return;
        }

        let (team_from_name, gamertag) = match split_pipe_display_name(&raw_display_name) {
            Some((t, g)) => (t, g),
            None => (String::new(), raw_display_name),
        };
        let explicit_team = coalesce_string(&[(attributes, "team_name")])
            .trim()
            .to_string();
        let team = if !explicit_team.is_empty() {
            explicit_team
        } else {
            team_from_name
        };

        let challonge_username = first_non_null(&[
            (attributes, "challonge_username"),
            (attributes, "username"),
            (attributes, "challonge_user_id"),
        ])
        .map(json_value_to_string)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

        let seed = json_i64(attributes, &["seed", "seed_number"])
            .or_else(|| json_i64(candidate, &["seed", "seed_number"]))
            .filter(|&s| s > 0);

        let placement = json_i64(attributes, &["final_rank", "finalRank"])
            .or_else(|| json_i64(candidate, &["final_rank", "finalRank"]))
            .filter(|&r| r > 0);

        if !map.contains_key(&id) {
            order.push(id.clone());
        }
        map.insert(
            id.clone(),
            crate::player_history::HistoryParticipant {
                entrant_id: id.clone(),
                participant_id: Some(id),
                startgg_user_slug: None,
                startgg_player_id: None,
                challonge_username,
                gamertag,
                team,
                seed,
                placement,
            },
        );
    };

    if let Some(arr) = payload.as_array() {
        for row in arr {
            if let Some(wrapper) = row.as_object() {
                let participant = wrapper
                    .get("participant")
                    .and_then(Value::as_object)
                    .unwrap_or(wrapper);
                push(participant);
            }
        }
    } else if let Some(p) = payload.as_object() {
        if let Some(data_arr) = p.get("data").and_then(Value::as_array) {
            for row in data_arr {
                if let Some(obj) = row.as_object() {
                    push(obj);
                }
            }
        } else if let Some(part_arr) = p.get("participants").and_then(Value::as_array) {
            for row in part_arr {
                if let Some(wrapper) = row.as_object() {
                    let participant = wrapper
                        .get("participant")
                        .and_then(Value::as_object)
                        .unwrap_or(wrapper);
                    push(participant);
                }
            }
        }
    }

    order.into_iter().filter_map(|id| map.remove(&id)).collect()
}

pub fn parse_match_completed_timestamps(payload: &Value) -> HashMap<String, i64> {
    let mut out = HashMap::new();
    let mut collect = |candidate: &Map<String, Value>| {
        let attributes = candidate
            .get("attributes")
            .and_then(Value::as_object)
            .unwrap_or(candidate);
        let id = coalesce_string(&[(candidate, "id"), (attributes, "id")]);
        if id.is_empty() {
            return;
        }
        let timestamps = attributes
            .get("timestamps")
            .and_then(Value::as_object)
            .unwrap_or(attributes);
        if let Some(ts) = parse_timestamp_prop(attributes, &["completed_at", "updated_at"])
            .or_else(|| parse_timestamp_prop(timestamps, &["completed_at", "updated_at"]))
        {
            out.insert(id, ts);
        }
    };

    if let Some(arr) = payload.as_array() {
        for row in arr {
            if let Some(wrapper) = row.as_object() {
                let m = wrapper
                    .get("match")
                    .and_then(Value::as_object)
                    .unwrap_or(wrapper);
                collect(m);
            }
        }
    } else if let Some(data_arr) = payload
        .as_object()
        .and_then(|p| p.get("data"))
        .and_then(Value::as_array)
    {
        for row in data_arr {
            if let Some(obj) = row.as_object() {
                collect(obj);
            }
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_challonge_http_errors_and_quota_rewrites() {
        let quota_payload = json!({
            "errors": [
                "API request limit exceeded. Your plan allows 500 requests per 30 days. Reduce usage or upgrade your plan."
            ]
        });
        assert_eq!(
            format_challonge_http_error(
                StatusCode::TOO_MANY_REQUESTS,
                &quota_payload,
                "Challonge responded with 429 Too Many Requests",
            ),
            CHALLONGE_API_QUOTA_EXCEEDED_MSG
        );
        assert_eq!(
            format_challonge_http_error(
                StatusCode::FORBIDDEN,
                &quota_payload,
                "Challonge responded with 403 Forbidden",
            ),
            CHALLONGE_API_QUOTA_EXCEEDED_MSG
        );
        assert_eq!(
            format_challonge_http_error(
                StatusCode::TOO_MANY_REQUESTS,
                &json!({}),
                "Challonge responded with 429 Too Many Requests",
            ),
            CHALLONGE_API_QUOTA_EXCEEDED_MSG
        );
        assert_eq!(
            format_challonge_http_error(
                StatusCode::NOT_FOUND,
                &json!({ "errors": ["Tournament not found"] }),
                "Challonge responded with 404 Not Found",
            ),
            "Tournament not found"
        );
    }

    #[test]
    fn classifies_challonge_oauth_tokens_and_v1_api_keys() {
        let v1_api_key = "a1b2c3d4e5f6g7h8i9j0k1l2m3n4o5p6q7r8s9t0";
        assert_eq!(v1_api_key.len(), 40);
        assert!(!is_likely_oauth_token(v1_api_key));

        let opaque_oauth_token = "abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789";
        assert!(opaque_oauth_token.len() > 45);
        assert!(is_likely_oauth_token(opaque_oauth_token));

        assert!(is_likely_oauth_token("v2.oauth.tok777"));
    }

    #[test]
    fn normalize_tournament_slug_handles_urls_subdomains_locales_and_utf8() {
        for (input, expected) in [
            ("", ""),
            ("   ", ""),
            ("my_bracket_2026", "my_bracket_2026"),
            ("  https://challonge.com/tournaments/evo_2026  ", "evo_2026"),
            ("http://challonge.com/sf6_weekly", "sf6_weekly"),
            ("https://challonge.com/es/my_tourney", "my_tourney"),
            (
                "https://challonge.com/zh_CN/tournaments/my_tourney?ref=1",
                "my_tourney",
            ),
            (
                "https://myorg.challonge.com/es/my_tourney/standings",
                "myorg-my_tourney",
            ),
            ("https://www.challonge.com/tournaments/abc123/", "abc123"),
            ("格闘ゲーム大会🏆", "格闘ゲーム大会🏆"),
            ("https://challonge.com/大会_2026", "大会_2026"),
        ] {
            assert_eq!(normalize_tournament_slug(input), expected, "input={input}");
        }
    }

    #[test]
    fn parse_recent_tournaments_preserves_subdomain_prefix() {
        let payload = json!([
            {
                "tournament": {
                    "id": 42,
                    "name": "Org Cup",
                    "url": "org_cup",
                    "subdomain": "myorg"
                }
            }
        ]);
        let parsed = parse_recent_tournaments(&payload);
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].slug, "myorg-org_cup");
    }

    #[test]
    fn parse_recent_tournaments_parses_v1_and_v2_iso_timestamps() {
        let v1_payload = json!([
            {
                "tournament": {
                    "id": 1,
                    "name": "Started Cup",
                    "url": "started_cup",
                    "started_at": "2026-11-15T18:00:00Z",
                    "completed_at": "2026-11-15T22:00:00Z"
                }
            },
            {
                "tournament": {
                    "id": 2,
                    "name": "Pending Cup",
                    "url": "pending_cup",
                    "started_at": null,
                    "created_at": "2026-12-01T10:30:00-05:00"
                }
            }
        ]);
        let v1_parsed = parse_recent_tournaments(&v1_payload);
        assert_eq!(v1_parsed.len(), 2);
        assert_eq!(
            v1_parsed[0].start_at,
            Some(
                chrono::DateTime::parse_from_rfc3339("2026-11-15T18:00:00Z")
                    .unwrap()
                    .timestamp()
            )
        );
        assert_eq!(
            v1_parsed[0].end_at,
            Some(
                chrono::DateTime::parse_from_rfc3339("2026-11-15T22:00:00Z")
                    .unwrap()
                    .timestamp()
            )
        );
        assert_eq!(
            v1_parsed[1].start_at,
            Some(
                chrono::DateTime::parse_from_rfc3339("2026-12-01T10:30:00-05:00")
                    .unwrap()
                    .timestamp()
            )
        );

        let v2_payload = json!({
            "data": [
                {
                    "id": "3",
                    "type": "tournament",
                    "attributes": {
                        "name": "V2 Cup",
                        "url": "v2_cup",
                        "timestamps": {
                            "starts_at": "2026-12-20T15:00:00Z",
                            "completed_at": "2026-12-20T19:00:00Z"
                        }
                    }
                }
            ]
        });
        let v2_parsed = parse_recent_tournaments(&v2_payload);
        assert_eq!(v2_parsed.len(), 1);
        assert_eq!(
            v2_parsed[0].start_at,
            Some(
                chrono::DateTime::parse_from_rfc3339("2026-12-20T15:00:00Z")
                    .unwrap()
                    .timestamp()
            )
        );
        assert_eq!(
            v2_parsed[0].end_at,
            Some(
                chrono::DateTime::parse_from_rfc3339("2026-12-20T19:00:00Z")
                    .unwrap()
                    .timestamp()
            )
        );
    }

    #[test]
    fn parse_matches_falls_back_to_relationships_when_points_by_participant_is_empty() {
        let payload = json!({
            "data": [
                {
                    "id": "7001",
                    "type": "match",
                    "attributes": {
                        "state": "open",
                        "round": 1,
                        "points_by_participant": []
                    },
                    "relationships": {
                        "player1": { "data": { "id": "101", "type": "participant" } },
                        "player2": { "data": { "id": "102", "type": "participant" } }
                    }
                },
                {
                    "id": "7002",
                    "type": "match",
                    "attributes": {
                        "state": "open",
                        "round": 1,
                        "points_by_participant": [
                            { "participant_id": null, "scores": [] },
                            { "participant_id": null, "scores": [] }
                        ]
                    },
                    "relationships": {
                        "participants": {
                            "data": [
                                { "id": "201", "type": "participant" },
                                { "id": "202", "type": "participant" }
                            ]
                        }
                    }
                }
            ]
        });

        let parsed = parse_matches(&payload);
        assert_eq!(parsed.len(), 2);
        assert_eq!(
            parsed[0].player1.as_ref().map(|p| p.id.as_str()),
            Some("101")
        );
        assert_eq!(
            parsed[0].player2.as_ref().map(|p| p.id.as_str()),
            Some("102")
        );
        assert_eq!(
            parsed[1].player1.as_ref().map(|p| p.id.as_str()),
            Some("201")
        );
        assert_eq!(
            parsed[1].player2.as_ref().map(|p| p.id.as_str()),
            Some("202")
        );
    }

    #[test]
    fn parse_matches_detects_nested_v2_timestamps_underway_at() {
        let payload = json!({
            "data": [
                {
                    "id": "8001",
                    "type": "match",
                    "attributes": {
                        "state": "open",
                        "round": 1,
                        "timestamps": {
                            "started_at": "2026-12-07T10:00:00Z",
                            "underway_at": "2026-12-07T10:05:00Z"
                        }
                    },
                    "relationships": {
                        "player1": { "data": { "id": "101", "type": "participant" } },
                        "player2": { "data": { "id": "102", "type": "participant" } }
                    }
                },
                {
                    "id": "8002",
                    "type": "match",
                    "attributes": {
                        "state": "open",
                        "round": 1,
                        "timestamps": {
                            "started_at": "2026-12-07T10:00:00Z",
                            "underway_at": null
                        }
                    },
                    "relationships": {
                        "player1": { "data": { "id": "103", "type": "participant" } },
                        "player2": { "data": { "id": "104", "type": "participant" } }
                    }
                }
            ]
        });

        let parsed = parse_matches(&payload);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].state, "in_progress");
        assert_eq!(parsed[1].state, "pending");
    }

    #[test]
    fn parse_matches_extracts_dq_scores_and_completed_at_for_v1_and_v2() {
        let v1_payload = json!([
            {
                "match": {
                    "id": 9101,
                    "player1_id": 101,
                    "player2_id": 102,
                    "winner_id": 101,
                    "scores_csv": "0--1",
                    "state": "complete",
                    "round": 1,
                    "completed_at": "2026-12-07T11:30:00Z"
                }
            },
            {
                "match": {
                    "id": 9102,
                    "player1_id": 103,
                    "player2_id": 104,
                    "winner_id": 104,
                    "scores_csv": "-1-0",
                    "state": "complete",
                    "round": 1,
                    "updated_at": "2026-12-07T11:35:00Z"
                }
            }
        ]);

        let v1_parsed = parse_matches(&v1_payload);
        assert_eq!(v1_parsed.len(), 2);
        assert_eq!(
            v1_parsed[0].player1.as_ref().and_then(|p| p.score.clone()),
            Some(json!(0))
        );
        assert_eq!(
            v1_parsed[0].player2.as_ref().and_then(|p| p.score.clone()),
            Some(json!(-1))
        );
        assert!(v1_parsed[0].completed_at.is_some());
        assert_eq!(
            v1_parsed[1].player1.as_ref().and_then(|p| p.score.clone()),
            Some(json!(-1))
        );
        assert_eq!(
            v1_parsed[1].player2.as_ref().and_then(|p| p.score.clone()),
            Some(json!(0))
        );
        assert!(v1_parsed[1].completed_at.is_some());

        let v2_payload = json!({
            "data": [
                {
                    "id": "9201",
                    "type": "match",
                    "attributes": {
                        "state": "complete",
                        "round": 2,
                        "winner_id": 201,
                        "points_by_participant": [
                            { "participant_id": 201, "scores": ["0"] },
                            { "participant_id": 202, "scores": ["-1"] }
                        ],
                        "timestamps": {
                            "completed_at": "2026-12-07T12:00:00Z"
                        }
                    }
                }
            ]
        });

        let v2_parsed = parse_matches(&v2_payload);
        assert_eq!(v2_parsed.len(), 1);
        assert_eq!(
            v2_parsed[0].player1.as_ref().and_then(|p| p.score.clone()),
            Some(json!(0))
        );
        assert_eq!(
            v2_parsed[0].player2.as_ref().and_then(|p| p.score.clone()),
            Some(json!(-1))
        );
        assert!(v2_parsed[0].completed_at.is_some());
    }
}
