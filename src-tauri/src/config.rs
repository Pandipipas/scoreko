use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{anyhow, bail, Result};
use serde::{Deserialize, Serialize};
use tracing::warn;

use crate::brand::{APP_IDENTIFIER, APP_NAME, APP_SLUG};
pub use crate::brand::{
    DEFAULT_PACKS_REPO_BASE_URL, DEFAULT_PACKS_REPO_BRANCH, DEFAULT_PACKS_REPO_NAME,
    DEFAULT_PACKS_REPO_OWNER,
};
pub use crate::util::helpers::validate_packs_url;

pub const MIN_TCP_PORT: i64 = 1;
pub const MAX_TCP_PORT: i64 = 65535;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppRuntimeConfig {
    pub title: String,
    pub user_model_id: String,
    pub user_data_directory_name: String,
    pub server_port: String,
    pub main_dashboard_route: String,
    pub updates_enabled: bool,
    pub update_check_delay_ms: i64,
    #[serde(default)]
    pub updater_endpoint_override: Option<String>,
}

impl Default for AppRuntimeConfig {
    fn default() -> Self {
        Self {
            title: APP_NAME.to_string(),
            user_model_id: APP_IDENTIFIER.to_string(),
            user_data_directory_name: APP_SLUG.to_string(),
            server_port: "9090".to_string(),
            main_dashboard_route: "dashboard".to_string(),
            updates_enabled: true,
            update_check_delay_ms: 5000,
            updater_endpoint_override: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BundleConfig {
    #[serde(default)]
    pub startgg_client_id: Option<String>,
    #[serde(default, skip_serializing)]
    pub startgg_client_secret: Option<String>,
    #[serde(default)]
    pub challonge_client_id: Option<String>,
    #[serde(default, skip_serializing)]
    pub challonge_client_secret: Option<String>,
    #[serde(default = "default_packs_repo_base_url")]
    pub packs_repo_base_url: String,
    #[serde(default = "default_packs_repo_owner")]
    pub packs_repo_owner: String,
    #[serde(default = "default_packs_repo_name")]
    pub packs_repo_name: String,
    #[serde(default = "default_packs_repo_branch")]
    pub packs_repo_branch: String,
}

fn default_packs_repo_base_url() -> String {
    DEFAULT_PACKS_REPO_BASE_URL.to_string()
}

fn default_packs_repo_owner() -> String {
    DEFAULT_PACKS_REPO_OWNER.to_string()
}

fn default_packs_repo_name() -> String {
    DEFAULT_PACKS_REPO_NAME.to_string()
}

fn default_packs_repo_branch() -> String {
    DEFAULT_PACKS_REPO_BRANCH.to_string()
}

impl Default for BundleConfig {
    fn default() -> Self {
        Self {
            startgg_client_id: None,
            startgg_client_secret: None,
            challonge_client_id: None,
            challonge_client_secret: None,
            packs_repo_base_url: default_packs_repo_base_url(),
            packs_repo_owner: default_packs_repo_owner(),
            packs_repo_name: default_packs_repo_name(),
            packs_repo_branch: default_packs_repo_branch(),
        }
    }
}

impl BundleConfig {
    pub fn load(config_file: Option<&Path>) -> Self {
        let mut config = if let Some(path) = config_file {
            if path.exists() {
                match fs::read_to_string(path)
                    .ok()
                    .and_then(|raw| serde_json::from_str::<BundleConfig>(&raw).ok())
                {
                    Some(parsed) => parsed,
                    None => {
                        warn!(
                            "Failed to parse bundle config at {:?}; using defaults",
                            path
                        );
                        Self::default()
                    }
                }
            } else {
                Self::default()
            }
        } else {
            Self::default()
        };

        if let Some(v) = get_optional_env("STARTGG_CLIENT_ID") {
            config.startgg_client_id = Some(v);
        }
        if let Some(v) = get_optional_env("STARTGG_CLIENT_SECRET") {
            config.startgg_client_secret = Some(v);
        }
        if let Some(v) = get_optional_env("CHALLONGE_CLIENT_ID") {
            config.challonge_client_id = Some(v);
        }
        if let Some(v) = get_optional_env("CHALLONGE_CLIENT_SECRET") {
            config.challonge_client_secret = Some(v);
        }
        if let Some(v) = get_optional_env("PACKS_REPO_BASE_URL") {
            config.packs_repo_base_url = v;
        }
        if let Some(v) = get_optional_env("PACKS_REPO_OWNER") {
            config.packs_repo_owner = v;
        }
        if let Some(v) = get_optional_env("PACKS_REPO_NAME") {
            config.packs_repo_name = v;
        }
        if let Some(v) = get_optional_env("PACKS_REPO_BRANCH") {
            config.packs_repo_branch = v;
        }

        config.sanitize()
    }

    pub fn sanitize(mut self) -> Self {
        let trimmed_url = self.packs_repo_base_url.trim().to_string();
        if !validate_packs_url(&trimmed_url) {
            warn!(
                "Invalid or insecure packsRepoBaseUrl '{}'; using default",
                trimmed_url
            );
            self.packs_repo_base_url = DEFAULT_PACKS_REPO_BASE_URL.to_string();
        } else {
            self.packs_repo_base_url = trimmed_url;
        }

        let owner = self.packs_repo_owner.trim();
        self.packs_repo_owner = if owner.is_empty() {
            DEFAULT_PACKS_REPO_OWNER.to_string()
        } else {
            owner.to_string()
        };

        let repo = self.packs_repo_name.trim();
        self.packs_repo_name = if repo.is_empty() {
            DEFAULT_PACKS_REPO_NAME.to_string()
        } else {
            repo.to_string()
        };

        let branch = self.packs_repo_branch.trim();
        self.packs_repo_branch = if branch.is_empty() {
            DEFAULT_PACKS_REPO_BRANCH.to_string()
        } else {
            branch.to_string()
        };

        self
    }
}

pub fn resolve_env_file_path(env_file_path: &Path) -> Result<PathBuf> {
    if env_file_path.is_file() {
        return Ok(env_file_path.to_path_buf());
    }

    if let Some(dir) = env_file_path.parent() {
        let fallback_path = dir.join(".env.example");
        if fallback_path.is_file() {
            return Ok(fallback_path);
        }
    }

    Err(anyhow!(
        "Required configuration file not found: {} (create a .env file from .env.example in the application root)",
        env_file_path.display()
    ))
}

pub fn parse_env_content(content: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();

    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }

        let line = line
            .strip_prefix("export ")
            .map(str::trim_start)
            .unwrap_or(line);
        let Some((raw_key, raw_val)) = line.split_once('=') else {
            continue;
        };

        let key = raw_key.trim();
        if key.is_empty() {
            continue;
        }

        let val_trimmed = raw_val.trim();
        let value = if (val_trimmed.starts_with('"')
            && val_trimmed.ends_with('"')
            && val_trimmed.len() >= 2)
            || (val_trimmed.starts_with('\'')
                && val_trimmed.ends_with('\'')
                && val_trimmed.len() >= 2)
        {
            val_trimmed[1..val_trimmed.len() - 1].to_string()
        } else {
            match val_trimmed.find(" #") {
                Some(idx) => val_trimmed[..idx].trim_end().to_string(),
                None => val_trimmed.to_string(),
            }
        };

        map.insert(key.to_string(), value);
    }

    map
}

// existing env vars win over values in .env
pub fn load_env_file(env_file_path: &Path) -> Result<()> {
    let resolved_path = resolve_env_file_path(env_file_path)?;
    let content = fs::read_to_string(&resolved_path)
        .map_err(|err| anyhow!("Failed to read .env configuration file: {}", err))?;

    let parsed = parse_env_content(&content);
    for (key, value) in parsed {
        if std::env::var_os(&key).is_none() {
            std::env::set_var(&key, value);
        }
    }

    Ok(())
}

pub fn get_runtime_config() -> Result<AppRuntimeConfig> {
    Ok(AppRuntimeConfig {
        title: get_required_env("APP_TITLE")?,
        user_model_id: get_required_env("APP_USER_MODEL_ID")?,
        user_data_directory_name: get_required_env("APP_USER_DATA_DIRECTORY")?,
        server_port: parse_env_port("APP_PORT", "9090")?,
        main_dashboard_route: get_required_env("APP_DASHBOARD_ROUTE")?,
        updates_enabled: parse_required_env_bool("APP_UPDATES_ENABLED")?,
        update_check_delay_ms: parse_required_env_int_in_range(
            "APP_UPDATE_CHECK_DELAY_MS",
            0,
            600_000,
        )?,
        updater_endpoint_override: get_optional_env("APP_UPDATER_ENDPOINT"),
    })
}

pub fn get_required_env(name: &str) -> Result<String> {
    match std::env::var(name) {
        Ok(val) => {
            let trimmed = val.trim();
            if trimmed.is_empty() {
                bail!(
                    "The required environment variable '{}' is not defined in the .env file.",
                    name
                );
            }
            Ok(trimmed.to_string())
        }
        Err(_) => bail!(
            "The required environment variable '{}' is not defined in the .env file.",
            name
        ),
    }
}

pub fn get_optional_env(name: &str) -> Option<String> {
    let val = std::env::var(name).ok()?;
    let trimmed = val.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

pub fn get_env(name: &str, fallback: &str) -> String {
    get_optional_env(name).unwrap_or_else(|| fallback.to_string())
}

pub fn parse_required_env_int_in_range(name: &str, min: i64, max: i64) -> Result<i64> {
    let raw_value = get_required_env(name)?;
    match raw_value.trim().parse::<i64>() {
        Ok(v) if v >= min && v <= max => Ok(v),
        _ => bail!(
            "The {} variable must be an integer between {} and {}. Received value: '{}'.",
            name,
            min,
            max,
            raw_value
        ),
    }
}

pub fn parse_required_env_bool(name: &str) -> Result<bool> {
    let raw_value = get_required_env(name)?.to_ascii_lowercase();
    match raw_value.as_str() {
        "1" | "true" | "yes" | "on" => Ok(true),
        "0" | "false" | "no" | "off" => Ok(false),
        _ => bail!(
            "The {} variable must be a boolean. Received value: '{}'.",
            name,
            raw_value
        ),
    }
}

pub fn parse_env_port(name: &str, fallback: &str) -> Result<String> {
    let raw_value = get_env(name, fallback);
    match raw_value.trim().parse::<i64>() {
        Ok(v) if (MIN_TCP_PORT..=MAX_TCP_PORT).contains(&v) => Ok(v.to_string()),
        _ => bail!(
            "The {} variable must be a valid TCP port ({}-{}). Received value: '{}'.",
            name,
            MIN_TCP_PORT,
            MAX_TCP_PORT,
            raw_value
        ),
    }
}

pub fn resolve_oauth_proxy_base_url(default_url: &str) -> String {
    if let Some(raw) = get_optional_env("OAUTH_PROXY_BASE_URL") {
        let trimmed = raw.trim().trim_end_matches('/');
        if crate::util::helpers::validate_packs_url(trimmed) {
            return trimmed.to_string();
        }
        warn!("Ignoring invalid OAUTH_PROXY_BASE_URL (must be public HTTPS); using default proxy");
    }
    default_url.trim().trim_end_matches('/').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use parking_lot::Mutex;

    static ENV_LOCK: Mutex<()> = Mutex::new(());

    fn with_env<F: FnOnce()>(name: &str, value: Option<&str>, run: F) {
        let _guard = ENV_LOCK.lock();
        let previous = std::env::var_os(name);

        match value {
            Some(v) => std::env::set_var(name, v),
            None => std::env::remove_var(name),
        }

        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(run));

        match previous {
            Some(prev) => std::env::set_var(name, prev),
            None => std::env::remove_var(name),
        }

        if let Err(err) = result {
            std::panic::resume_unwind(err);
        }
    }

    fn with_envs<F: FnOnce()>(envs: &[(&str, Option<&str>)], run: F) {
        let _guard = ENV_LOCK.lock();
        let mut previous = Vec::with_capacity(envs.len());

        for (name, value) in envs {
            previous.push((name.to_string(), std::env::var_os(name)));
            match value {
                Some(v) => std::env::set_var(name, v),
                None => std::env::remove_var(name),
            }
        }

        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(run));

        for (name, prev) in previous {
            match prev {
                Some(v) => std::env::set_var(&name, v),
                None => std::env::remove_var(&name),
            }
        }

        if let Err(err) = result {
            std::panic::resume_unwind(err);
        }
    }

    #[test]
    fn env_string_helpers_trim_and_enforce_required() {
        with_env("TEST_OPTIONAL_ENV", None, || {
            assert_eq!(get_optional_env("TEST_OPTIONAL_ENV"), None);
        });
        with_env("TEST_OPTIONAL_ENV", Some("  scoreko  "), || {
            assert_eq!(
                get_optional_env("TEST_OPTIONAL_ENV"),
                Some("scoreko".to_string())
            );
        });
        with_env("TEST_ENV", Some("   "), || {
            assert_eq!(get_env("TEST_ENV", "fallback"), "fallback");
        });
        with_env("TEST_ENV", Some("value"), || {
            assert_eq!(get_env("TEST_ENV", "fallback"), "value");
        });
        with_env("TEST_REQUIRED_ENV", None, || {
            assert!(get_required_env("TEST_REQUIRED_ENV")
                .unwrap_err()
                .to_string()
                .contains("not defined"));
        });
        with_env("TEST_REQUIRED_ENV", Some("   scoreko-app   "), || {
            assert_eq!(
                get_required_env("TEST_REQUIRED_ENV").unwrap(),
                "scoreko-app"
            );
        });
    }

    #[test]
    fn env_typed_parsers_validate_ports_ints_and_bools() {
        with_env("TEST_ENV_PORT", Some("70000"), || {
            assert!(parse_env_port("TEST_ENV_PORT", "9090")
                .unwrap_err()
                .to_string()
                .contains("valid TCP port"));
        });
        with_env("TEST_ENV_PORT", Some("009090"), || {
            assert_eq!(parse_env_port("TEST_ENV_PORT", "9090").unwrap(), "9090");
        });

        with_env("TEST_REQ_INT", Some("150"), || {
            assert!(parse_required_env_int_in_range("TEST_REQ_INT", 0, 100)
                .unwrap_err()
                .to_string()
                .contains("must be an integer"));
        });
        with_env("TEST_REQ_INT", Some("42"), || {
            assert_eq!(
                parse_required_env_int_in_range("TEST_REQ_INT", 0, 100).unwrap(),
                42
            );
        });

        with_env("TEST_REQ_BOOL", Some("maybe"), || {
            assert!(parse_required_env_bool("TEST_REQ_BOOL")
                .unwrap_err()
                .to_string()
                .contains("must be a boolean"));
        });
        with_env("TEST_REQ_BOOL", Some("true"), || {
            assert!(parse_required_env_bool("TEST_REQ_BOOL").unwrap());
        });
        with_env("TEST_REQ_BOOL", Some("off"), || {
            assert!(!parse_required_env_bool("TEST_REQ_BOOL").unwrap());
        });
    }

    #[test]
    fn runtime_config_parses_vars_applies_default_port_and_rejects_missing() {
        let missing_path = PathBuf::from("/tmp/scoreko-non-existent-dir-12345/does-not-exist-.env");
        assert!(load_env_file(&missing_path)
            .unwrap_err()
            .to_string()
            .contains("Required configuration file not found"));

        with_envs(
            &[
                ("APP_TITLE", None),
                ("APP_USER_MODEL_ID", Some("com.app.desktop")),
                ("APP_USER_DATA_DIRECTORY", Some("app")),
                ("APP_PORT", Some("9090")),
                ("APP_DASHBOARD_ROUTE", Some("dashboard")),
                ("APP_UPDATES_ENABLED", Some("true")),
                ("APP_UPDATE_CHECK_DELAY_MS", Some("5000")),
            ],
            || {
                assert!(get_runtime_config()
                    .unwrap_err()
                    .to_string()
                    .contains("APP_TITLE"));
            },
        );

        with_envs(
            &[
                ("APP_TITLE", Some("Test App")),
                ("APP_USER_MODEL_ID", Some("com.app.test")),
                ("APP_USER_DATA_DIRECTORY", Some("app-test")),
                ("APP_PORT", Some("9191")),
                ("APP_DASHBOARD_ROUTE", Some("dashboard/test.html")),
                ("APP_UPDATES_ENABLED", Some("false")),
                ("APP_UPDATE_CHECK_DELAY_MS", Some("3000")),
            ],
            || {
                let config = get_runtime_config().unwrap();
                assert_eq!(config.title, "Test App");
                assert_eq!(config.server_port, "9191");
                assert!(!config.updates_enabled);
                assert_eq!(config.update_check_delay_ms, 3000);
            },
        );

        with_envs(
            &[
                ("APP_TITLE", Some("Fallback App")),
                ("APP_USER_MODEL_ID", Some("com.app.test")),
                ("APP_USER_DATA_DIRECTORY", Some("app-test")),
                ("APP_PORT", None),
                ("APP_DASHBOARD_ROUTE", Some("dashboard")),
                ("APP_UPDATES_ENABLED", Some("true")),
                ("APP_UPDATE_CHECK_DELAY_MS", Some("5000")),
            ],
            || {
                assert_eq!(get_runtime_config().unwrap().server_port, "9090");
            },
        );
    }

    #[test]
    fn bundle_config_sanitizes_invalid_packs_url_to_default() {
        let cfg = BundleConfig {
            packs_repo_base_url: "http://localhost:3000".to_string(),
            ..Default::default()
        }
        .sanitize();

        assert_eq!(cfg.packs_repo_base_url, DEFAULT_PACKS_REPO_BASE_URL);
        assert_eq!(cfg.packs_repo_owner, DEFAULT_PACKS_REPO_OWNER);
        assert_eq!(cfg.packs_repo_name, DEFAULT_PACKS_REPO_NAME);
        assert_eq!(cfg.packs_repo_branch, DEFAULT_PACKS_REPO_BRANCH);
    }
}
