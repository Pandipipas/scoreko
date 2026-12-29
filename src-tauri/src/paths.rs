use std::fs;
use std::path::{Component, Path, PathBuf};

use anyhow::{bail, Context, Result};
use directories::BaseDirs;

use crate::brand::APP_SLUG;
use crate::config::AppRuntimeConfig;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplicationPaths {
    pub root_path: PathBuf,
    pub app_home_dir: PathBuf,
    pub replicants_dir: PathBuf,
    pub packs_dir: PathBuf,
    pub logs_dir: PathBuf,
    pub log_file_path: PathBuf,
    pub pending_changelog_path: PathBuf,
    pub encryption_key_path: PathBuf,
    pub player_history_path: PathBuf,
    pub main_dashboard_url: String,
}

impl ApplicationPaths {
    pub fn ensure_directories(&self) -> Result<()> {
        fs::create_dir_all(&self.app_home_dir).with_context(|| {
            format!(
                "Failed to create application home directory at {}",
                self.app_home_dir.display()
            )
        })?;
        fs::create_dir_all(&self.replicants_dir).with_context(|| {
            format!(
                "Failed to create replicants directory at {}",
                self.replicants_dir.display()
            )
        })?;
        fs::create_dir_all(&self.packs_dir).with_context(|| {
            format!(
                "Failed to create packs directory at {}",
                self.packs_dir.display()
            )
        })?;
        fs::create_dir_all(&self.logs_dir).with_context(|| {
            format!(
                "Failed to create logs directory at {}",
                self.logs_dir.display()
            )
        })?;
        Ok(())
    }
}

// normalize `..` and `.` without hitting the filesystem (works on paths that don't exist yet)
pub fn normalize_lexical_path(path: &Path) -> PathBuf {
    let mut normalized = PathBuf::new();

    for component in path.components() {
        match component {
            Component::Prefix(prefix) => normalized.push(prefix.as_os_str()),
            Component::RootDir => normalized.push(component.as_os_str()),
            Component::CurDir => {}
            Component::ParentDir => {
                let can_pop = matches!(
                    normalized.components().next_back(),
                    Some(Component::Normal(_))
                );
                if can_pop {
                    normalized.pop();
                } else if !normalized.has_root() {
                    normalized.push("..");
                }
            }
            Component::Normal(part) => normalized.push(part),
        }
    }

    if normalized.as_os_str().is_empty() {
        PathBuf::from(".")
    } else {
        normalized
    }
}

pub fn resolve_path(path: &Path) -> PathBuf {
    if path.is_absolute() {
        normalize_lexical_path(path)
    } else {
        let base = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("/"));
        normalize_lexical_path(&base.join(path))
    }
}

pub fn safe_child_path(parent_directory: &Path, file_name: &str) -> Result<PathBuf> {
    let resolved_parent = resolve_path(parent_directory);
    let candidate = Path::new(file_name);

    if candidate.is_absolute() {
        bail!(
            "Refusing to build a path outside {}: {}",
            resolved_parent.display(),
            file_name
        );
    }

    let resolved_child = resolve_path(&resolved_parent.join(candidate));
    let relative = match resolved_child.strip_prefix(&resolved_parent) {
        Ok(rel) => rel,
        Err(_) => bail!(
            "Refusing to build a path outside {}: {}",
            resolved_parent.display(),
            file_name
        ),
    };

    if relative.as_os_str().is_empty()
        || relative.components().any(|c| {
            matches!(
                c,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        })
    {
        bail!(
            "Refusing to build a path outside {}: {}",
            resolved_parent.display(),
            file_name
        );
    }

    Ok(resolved_child)
}

pub fn get_dashboard_url(port: &str, dashboard_route: &str) -> String {
    let route = dashboard_route.trim_start_matches('/');
    format!("http://127.0.0.1:{}/{}", port, route)
}

fn resolve_dot_dir_name(raw: &str) -> String {
    let trimmed = raw.trim().trim_start_matches('.');
    let valid = !trimmed.is_empty()
        && !trimmed.contains('/')
        && !trimmed.contains('\\')
        && !trimmed.contains("..");
    let slug = if valid { trimmed } else { APP_SLUG };
    format!(".{}", slug)
}

// uses $APP_HOME if set, otherwise ~/.<dir_name>
pub fn default_app_home_dir_for(dir_name: &str) -> PathBuf {
    if let Ok(custom) = std::env::var("APP_HOME") {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }

    let dot_dir = resolve_dot_dir_name(dir_name);

    if let Some(base_dirs) = BaseDirs::new() {
        return base_dirs.home_dir().join(&dot_dir);
    }

    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home).join(&dot_dir);
    }

    PathBuf::from(dot_dir)
}

pub fn default_app_home_dir() -> PathBuf {
    default_app_home_dir_for(APP_SLUG)
}

pub struct ApplicationPathsParams<'a> {
    pub app_config: &'a AppRuntimeConfig,
    pub root_path: &'a Path,
    pub app_home_override: Option<&'a Path>,
}

pub fn get_application_paths(params: ApplicationPathsParams<'_>) -> ApplicationPaths {
    let root_path = params.root_path.to_path_buf();
    let app_home_dir = params
        .app_home_override
        .map(Path::to_path_buf)
        .unwrap_or_else(|| default_app_home_dir_for(&params.app_config.user_data_directory_name));

    let replicants_dir = app_home_dir.join("replicants");
    let packs_dir = app_home_dir.join("packs");
    let logs_dir = app_home_dir.join("logs");
    let log_file_path = logs_dir.join("app.log");
    let pending_changelog_path = app_home_dir.join("pending-changelog.json");
    let encryption_key_path = app_home_dir.join("encryption-key.txt");
    let player_history_path = app_home_dir.join("player-history.json");

    ApplicationPaths {
        app_home_dir,
        replicants_dir,
        packs_dir,
        logs_dir,
        log_file_path,
        pending_changelog_path,
        encryption_key_path,
        player_history_path,
        main_dashboard_url: get_dashboard_url(
            &params.app_config.server_port,
            &params.app_config.main_dashboard_route,
        ),
        root_path,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_application_paths_keeps_packaged_root_and_app_subdirs() {
        let app_config = AppRuntimeConfig {
            user_data_directory_name: "app".to_string(),
            server_port: "9090".to_string(),
            main_dashboard_route: "dashboard".to_string(),
            ..Default::default()
        };

        let paths = get_application_paths(ApplicationPathsParams {
            app_config: &app_config,
            root_path: Path::new("/opt/App/resources"),
            app_home_override: Some(Path::new("/home/test/.app")),
        });

        assert_eq!(paths.root_path, PathBuf::from("/opt/App/resources"));
        assert_eq!(paths.main_dashboard_url, "http://127.0.0.1:9090/dashboard");
        assert_eq!(
            paths.replicants_dir,
            PathBuf::from("/home/test/.app/replicants")
        );
        assert_eq!(paths.packs_dir, PathBuf::from("/home/test/.app/packs"));
        assert_eq!(paths.logs_dir, PathBuf::from("/home/test/.app/logs"));
        assert_eq!(
            paths.pending_changelog_path,
            PathBuf::from("/home/test/.app/pending-changelog.json")
        );
        assert_eq!(
            paths.encryption_key_path,
            PathBuf::from("/home/test/.app/encryption-key.txt")
        );
    }

    #[test]
    fn resolve_dot_dir_name_uses_custom_name_and_rejects_traversal() {
        assert_eq!(resolve_dot_dir_name("scoreko-event"), ".scoreko-event");
        assert_eq!(resolve_dot_dir_name(".scoreko-event"), ".scoreko-event");
        assert_eq!(resolve_dot_dir_name(""), format!(".{}", APP_SLUG));
        assert_eq!(resolve_dot_dir_name("../evil"), format!(".{}", APP_SLUG));
        assert_eq!(resolve_dot_dir_name("a/b"), format!(".{}", APP_SLUG));
        assert_eq!(resolve_dot_dir_name("a\\b"), format!(".{}", APP_SLUG));
    }

    #[test]
    fn safe_child_path_rejects_path_traversal() {
        let base = Path::new("/tmp/app-updates");
        assert_eq!(
            safe_child_path(base, "setup.exe").unwrap(),
            resolve_path(base).join("setup.exe")
        );
        let err = safe_child_path(base, "../setup.exe").unwrap_err();
        assert!(err.to_string().contains("outside"));
    }
}
