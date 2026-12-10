#[cfg(not(target_os = "windows"))]
use std::process::Command;

use anyhow::{bail, Context, Result};
use tracing::warn;
use url::Url;

const SAFE_EXTERNAL_SCHEMES: &[&str] = &["http", "https", "mailto"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NavigationAction {
    AllowInternal,
    OpenExternal(String),
    Deny,
}

pub fn should_allow_internal_navigation(target_url: &str, dashboard_url: &str) -> bool {
    let Ok(target) = Url::parse(target_url) else {
        return false;
    };
    let Ok(dashboard) = Url::parse(dashboard_url) else {
        return false;
    };

    if !is_safe_http_scheme(target.scheme()) {
        return false;
    }

    let Some(host) = target.host_str() else {
        return false;
    };
    if !is_loopback_host(host) {
        return false;
    }

    if target.port() != dashboard.port() {
        return false;
    }

    let path = target.path();
    path == "/"
        || path.starts_with("/dashboard")
        || path.starts_with("/graphics")
        || path.starts_with("/static")
        || path.starts_with("/api")
        || path.starts_with("/packs")
}

pub fn should_open_external_navigation(target_url: &str) -> bool {
    let Ok(target) = Url::parse(target_url) else {
        return false;
    };

    SAFE_EXTERNAL_SCHEMES.contains(&target.scheme())
}

pub fn evaluate_navigation(target_url: &str, dashboard_url: &str) -> NavigationAction {
    let trimmed = target_url.trim();
    if trimmed == "about:blank" {
        return NavigationAction::AllowInternal;
    }

    if should_allow_internal_navigation(target_url, dashboard_url) {
        return NavigationAction::AllowInternal;
    }

    if should_open_external_navigation(target_url) {
        return NavigationAction::OpenExternal(target_url.to_string());
    }

    NavigationAction::Deny
}

// never open in-app popups; send safe http(s) links to the system browser instead
pub fn evaluate_window_open(target_url: &str) -> NavigationAction {
    if should_open_external_navigation(target_url) {
        return NavigationAction::OpenExternal(target_url.to_string());
    }

    NavigationAction::Deny
}

#[cfg(target_os = "windows")]
fn open_external_url_windows(target_url: &str) -> Result<()> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let wide_op: Vec<u16> = OsStr::new("open")
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let wide_url: Vec<u16> = OsStr::new(target_url)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    // SAFETY: `wide_op` and `wide_url` are valid NUL-terminated UTF-16 buffers that outlive the FFI call.
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            wide_op.as_ptr(),
            wide_url.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };

    if (result as isize) <= 32 {
        bail!(
            "Failed to open external URL on Windows via ShellExecuteW (code {}): {}",
            result as isize,
            target_url
        );
    }

    Ok(())
}

pub fn open_external_url(target_url: &str) -> Result<()> {
    if !should_open_external_navigation(target_url) {
        bail!(
            "Refusing to open disallowed external URL scheme: {}",
            target_url
        );
    }

    let normalized_url = Url::parse(target_url)
        .with_context(|| format!("Invalid external URL: {}", target_url))?
        .to_string();

    #[cfg(target_os = "windows")]
    {
        open_external_url_windows(&normalized_url)?;
    }

    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg(&normalized_url)
            .spawn()
            .with_context(|| {
                format!("Failed to open external URL with open: {}", normalized_url)
            })?;
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        Command::new("xdg-open")
            .arg(&normalized_url)
            .spawn()
            .with_context(|| {
                format!(
                    "Failed to open external URL with xdg-open: {}",
                    normalized_url
                )
            })?;
    }

    Ok(())
}

pub fn handle_navigation_request(target_url: &str, dashboard_url: &str) -> bool {
    match evaluate_navigation(target_url, dashboard_url) {
        NavigationAction::AllowInternal => true,
        NavigationAction::OpenExternal(url) => {
            if let Err(err) = open_external_url(&url) {
                warn!("Failed to open external URL '{}': {}", url, err);
            }
            false
        }
        NavigationAction::Deny => false,
    }
}

pub fn handle_new_window_request(target_url: &str) {
    if let NavigationAction::OpenExternal(url) = evaluate_window_open(target_url) {
        if let Err(err) = open_external_url(&url) {
            warn!("Failed to open external URL '{}': {}", url, err);
        }
    }
}

fn is_safe_http_scheme(scheme: &str) -> bool {
    scheme == "http" || scheme == "https"
}

fn is_loopback_host(hostname: &str) -> bool {
    hostname == "localhost" || hostname == "127.0.0.1"
}

#[cfg(test)]
mod tests {
    use super::*;

    const DASHBOARD_URL: &str = "http://localhost:9090/dashboard";

    #[test]
    fn internal_navigation_policy() {
        for (url, expected) in [
            ("http://127.0.0.1:9090/dashboard", true),
            ("http://localhost:9090/dashboard/main.html", true),
            ("http://localhost:9090/graphics/scoreboard", true),
            ("http://evil.local:9090/dashboard", false),
            ("http://localhost:8080/dashboard", false),
            ("http://localhost:9090/admin/settings", false),
            ("javascript:alert(1)", false),
        ] {
            assert_eq!(
                should_allow_internal_navigation(url, DASHBOARD_URL),
                expected,
                "url={url}"
            );
        }
    }

    #[test]
    fn external_navigation_protocols() {
        for (url, expected) in [
            ("https://scoreko.com/docs", true),
            ("http://scoreko.com/docs", true),
            ("mailto:test@scoreko.com", true),
            ("file:///etc/passwd", false),
            ("javascript:alert(1)", false),
            ("app://open-logs", false),
        ] {
            assert_eq!(should_open_external_navigation(url), expected, "url={url}");
        }
    }

    #[test]
    fn navigation_routing_and_external_open_guard() {
        assert_eq!(
            evaluate_navigation("http://127.0.0.1:9090/dashboard", DASHBOARD_URL),
            NavigationAction::AllowInternal
        );
        assert_eq!(
            evaluate_navigation("https://start.gg/tournament/test", DASHBOARD_URL),
            NavigationAction::OpenExternal("https://start.gg/tournament/test".to_string())
        );
        assert_eq!(
            evaluate_navigation("javascript:void(0)", DASHBOARD_URL),
            NavigationAction::Deny
        );
        assert_eq!(
            evaluate_navigation("data:text/html,<h1>hi</h1>", DASHBOARD_URL),
            NavigationAction::Deny
        );
        assert_eq!(
            evaluate_navigation("about:blank", DASHBOARD_URL),
            NavigationAction::AllowInternal
        );
        assert_eq!(
            evaluate_window_open("https://challonge.com"),
            NavigationAction::OpenExternal("https://challonge.com".to_string())
        );
        assert_eq!(
            evaluate_window_open("file:///etc/shadow"),
            NavigationAction::Deny
        );
        let err = open_external_url("javascript:alert(1)").unwrap_err();
        assert!(err.to_string().contains("Refusing to open disallowed"));
    }
}
