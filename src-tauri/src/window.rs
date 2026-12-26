use crate::brand::APP_NAME;
use crate::config::AppRuntimeConfig;

pub const MAIN_WINDOW_LABEL: &str = "main";

pub const HIDE_SCROLLBAR_CSS: &str = "::-webkit-scrollbar { display: none !important; }";

pub const CONTENT_SECURITY_POLICY: &str = "default-src 'self' data: http://localhost:* http://127.0.0.1:*; script-src 'self' http://localhost:* http://127.0.0.1:*; style-src 'self' 'unsafe-inline' http://localhost:* http://127.0.0.1:*; connect-src 'self' ws://127.0.0.1:* wss://127.0.0.1:* http://localhost:* http://127.0.0.1:* https://api.start.gg https://api.challonge.com https://api.github.com https://scoreko-oauth-proxy.panver.workers.dev https://raw.githubusercontent.com https://gitea.panver.cloud; img-src 'self' https: http://127.0.0.1:* http://localhost:* data: blob:; media-src 'self' https: http://127.0.0.1:* http://localhost:* data: blob:; font-src 'self' https: data:; object-src 'none'; base-uri 'self';";

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WindowDimensions {
    pub width: f64,
    pub height: f64,
    pub min_width: f64,
    pub min_height: f64,
}

pub const DEFAULT_WINDOW_SIZE: WindowDimensions = WindowDimensions {
    width: 1920.0,
    height: 1080.0,
    min_width: 1600.0,
    min_height: 900.0,
};

#[derive(Debug, Clone, PartialEq)]
pub struct MainWindowOptions {
    pub label: String,
    pub title: String,
    pub width: f64,
    pub height: f64,
    pub min_width: f64,
    pub min_height: f64,
    pub initialization_script: String,
}

pub fn build_webview_init_script(window_title: &str, allow_devtools: bool) -> String {
    let fallback_title = serde_json::to_string(APP_NAME).unwrap_or_else(|_| "\"App\"".to_string());
    let title_json = serde_json::to_string(window_title).unwrap_or(fallback_title);
    let css_json = serde_json::to_string(HIDE_SCROLLBAR_CSS).unwrap_or_else(|_| "\"\"".to_string());

    let devtools_guard = if allow_devtools {
        ""
    } else {
        r#"
  window.addEventListener("keydown", function (e) {
    if (
      e.key === "F12" ||
      ((e.ctrlKey || e.metaKey) && e.shiftKey && (e.key === "I" || e.key === "i" || e.key === "J" || e.key === "j" || e.key === "C" || e.key === "c"))
    ) {
      e.preventDefault();
      e.stopPropagation();
    }
  }, true);
"#
    };

    format!(
        r#"(function () {{
  function injectScrollbarStyle() {{
    if (!document.head && !document.documentElement) return;
    if (document.getElementById("app-scrollbar-style")) return;
    var style = document.createElement("style");
    style.id = "app-scrollbar-style";
    style.textContent = {css_json};
    (document.head || document.documentElement).appendChild(style);
  }}
  if (document.readyState === "loading") {{
    document.addEventListener("DOMContentLoaded", injectScrollbarStyle, {{ once: true }});
  }} else {{
    injectScrollbarStyle();
  }}
  window.addEventListener("load", injectScrollbarStyle, {{ once: true }});
  try {{
    document.title = {title_json};
  }} catch (_) {{}}{devtools_guard}
}})();"#
    )
}

pub fn create_main_window_options(
    app_config: &AppRuntimeConfig,
    allow_devtools: bool,
) -> MainWindowOptions {
    let initialization_script = build_webview_init_script(&app_config.title, allow_devtools);

    MainWindowOptions {
        label: MAIN_WINDOW_LABEL.to_string(),
        title: app_config.title.clone(),
        width: DEFAULT_WINDOW_SIZE.width,
        height: DEFAULT_WINDOW_SIZE.height,
        min_width: DEFAULT_WINDOW_SIZE.min_width,
        min_height: DEFAULT_WINDOW_SIZE.min_height,
        initialization_script,
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use serde_json::Value;

    use super::*;

    #[test]
    fn tauri_security_csp_and_changelog_capability_boundaries_hold() {
        let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let conf: Value = serde_json::from_str(
            &std::fs::read_to_string(manifest_dir.join("tauri.conf.json")).unwrap(),
        )
        .unwrap();

        assert_eq!(
            conf.pointer("/app/security/csp").and_then(Value::as_str),
            Some(CONTENT_SECURITY_POLICY)
        );

        let windows = conf
            .pointer("/app/windows")
            .and_then(Value::as_array)
            .unwrap();
        for label in ["main", "update", "changelog"] {
            let win = windows
                .iter()
                .find(|w| w.get("label").and_then(Value::as_str) == Some(label))
                .unwrap_or_else(|| panic!("missing window config for '{label}'"));
            assert_eq!(
                win.get("create").and_then(Value::as_bool),
                Some(false),
                "window '{label}' should be created on demand"
            );
        }

        let changelog_cap: Value = serde_json::from_str(
            &std::fs::read_to_string(manifest_dir.join("capabilities").join("changelog.json"))
                .unwrap(),
        )
        .unwrap();
        let perms = changelog_cap
            .get("permissions")
            .and_then(Value::as_array)
            .unwrap();
        assert!(!perms.contains(&Value::String("updater:default".to_string())));
        assert!(!perms.contains(&Value::String("global-shortcut:default".to_string())));
    }
}
