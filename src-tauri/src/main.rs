#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{Context, Result};
use scoreko_lib::brand::{APP_NAME, APP_SLUG};
use scoreko_lib::config::{get_runtime_config, load_env_file, AppRuntimeConfig, BundleConfig};
use scoreko_lib::paths::{get_application_paths, ApplicationPathsParams};
use scoreko_lib::replicants::ReplicantStore;
use scoreko_lib::shortcuts::GlobalShortcutService;
use scoreko_lib::updater::open_changelog_window;
use scoreko_lib::window::create_main_window_options;
use scoreko_lib::{init_logging, spawn_server, AppState};
use tauri::window::Color;
use tauri::Manager;
use tracing::{info, warn};
use url::Url;

#[cfg(windows)]
fn show_fatal_dialog(title: &str, message: &str) {
    use std::os::windows::ffi::OsStrExt;
    let wide_msg: Vec<u16> = std::ffi::OsStr::new(message)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let wide_title: Vec<u16> = std::ffi::OsStr::new(title)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    // SAFETY: wide_msg and wide_title are null-terminated UTF-16 buffers alive for this call.
    unsafe {
        windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW(
            std::ptr::null_mut(),
            wide_msg.as_ptr(),
            wide_title.as_ptr(),
            windows_sys::Win32::UI::WindowsAndMessaging::MB_ICONERROR
                | windows_sys::Win32::UI::WindowsAndMessaging::MB_OK,
        );
    }
}

fn apply_dev_runtime_defaults(config: &mut AppRuntimeConfig, is_dev: bool) {
    if !is_dev {
        return;
    }
    if config.user_data_directory_name == APP_SLUG {
        config.user_data_directory_name = format!("{}-dev", APP_SLUG);
    }
    if config.title == APP_NAME {
        config.title = format!("{} (Dev)", APP_NAME);
    }
}

fn find_manifest_project_root() -> Option<PathBuf> {
    let manifest_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let parent = manifest_root.parent()?;
    if parent.join(".env").is_file() || parent.join(".env.example").is_file() {
        Some(parent.to_path_buf())
    } else {
        None
    }
}

fn locate_project_root(resource_dir: Option<&Path>) -> PathBuf {
    // dev builds run out of target/debug, so check the workspace root before exe_dir/dist
    #[cfg(debug_assertions)]
    if let Some(root) = find_manifest_project_root() {
        return root;
    }

    if let Ok(exe_path) = std::env::current_exe() {
        if let Some(exe_dir) = exe_path.parent() {
            if exe_dir.join("static").is_dir() || exe_dir.join("dist").is_dir() {
                return exe_dir.to_path_buf();
            }
        }
    }

    if let Some(res) = resource_dir {
        if res.join("static").is_dir() {
            return res.to_path_buf();
        }
    }

    #[cfg(not(debug_assertions))]
    if let Some(root) = find_manifest_project_root() {
        return root;
    }

    if let Ok(cwd) = std::env::current_dir() {
        if cwd.join(".env").is_file() || cwd.join(".env.example").is_file() {
            return cwd;
        }
        if let Some(parent) = cwd.parent() {
            if parent.join(".env").is_file() || parent.join(".env.example").is_file() {
                return parent.to_path_buf();
            }
        }
    }

    let manifest_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest_root
        .parent()
        .map(PathBuf::from)
        .unwrap_or(manifest_root)
}

fn run_app() -> Result<()> {
    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            info!("Second instance detected; focusing main window");
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_updater::Builder::new().build());

    #[cfg(desktop)]
    let builder = builder.plugin(
        tauri_plugin_global_shortcut::Builder::new()
            .with_handler(|app, shortcut, event| {
                if event.state == tauri_plugin_global_shortcut::ShortcutState::Pressed {
                    if let Some(svc) = app.try_state::<Arc<GlobalShortcutService>>() {
                        svc.handle_shortcut_id(shortcut.id());
                    }
                }
            })
            .build(),
    );

    builder
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { .. } = event {
                if window.label() == "main" {
                    if let Some(replicants) = window.app_handle().try_state::<Arc<ReplicantStore>>()
                    {
                        replicants.flush_all_sync();
                    }
                    window.app_handle().exit(0);
                }
            }
        })
        .setup(|app| {
            let is_dev = cfg!(debug_assertions);
            let resource_dir = app.path().resource_dir().ok();
            let root_path = locate_project_root(resource_dir.as_deref());

            // keep dev isolated from the official installation's ~/.scoreko/.env
            if !is_dev {
                let home_env = scoreko_lib::paths::default_app_home_dir().join(".env");
                if home_env.is_file() {
                    let _ = load_env_file(&home_env);
                }
            }
            let env_file_path = root_path.join(".env");
            let _ = load_env_file(&env_file_path);
            let mut config_load_error = None;
            let mut runtime_config = get_runtime_config().unwrap_or_else(|err| {
                config_load_error = Some(err);
                AppRuntimeConfig::default()
            });
            apply_dev_runtime_defaults(&mut runtime_config, is_dev);

            // needed so Windows groups the taskbar icon properly
            #[cfg(windows)]
            {
                use std::os::windows::ffi::OsStrExt;
                let wide: Vec<u16> = std::ffi::OsStr::new(&runtime_config.user_model_id)
                    .encode_wide()
                    .chain(std::iter::once(0))
                    .collect();
                // SAFETY: wide is a null-terminated UTF-16 buffer alive for this call.
                unsafe {
                    windows_sys::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID(
                        wide.as_ptr(),
                    );
                }
            }

            let paths = get_application_paths(ApplicationPathsParams {
                app_config: &runtime_config,
                root_path: &root_path,
                app_home_override: None,
            });
            paths.ensure_directories()?;
            init_logging(&paths.log_file_path, is_dev);

            if let Some(err) = config_load_error {
                warn!(
                    scope = "config",
                    "Failed to load runtime configuration ({}); using defaults", err
                );
            }

            info!(
                "Starting {} v{} (port {})",
                runtime_config.title,
                env!("CARGO_PKG_VERSION"),
                runtime_config.server_port
            );

            let bundle_config_path = [
                paths.app_home_dir.join("cfg").join("app.json"),
                paths.root_path.join("cfg").join("app.json"),
            ]
            .into_iter()
            .find(|p| p.is_file())
            .unwrap_or_else(|| paths.root_path.join("cfg").join("app.json"));
            let bundle_config = BundleConfig::load(Some(&bundle_config_path));
            let replicants = ReplicantStore::new(paths.replicants_dir.clone(), &bundle_config)?;

            let state = AppState::new(
                Arc::new(replicants),
                Arc::new(runtime_config.clone()),
                Arc::new(bundle_config),
                Arc::new(paths.clone()),
            );
            state.update_service.set_app_handle(app.handle().clone());
            app.manage(state.replicants.clone());
            app.manage(state.shortcuts_service.clone());
            state.shortcuts_service.set_app_handle(app.handle().clone());

            let pending_changelog = scoreko_lib::updater::take_pending_changelog(
                &state.paths.pending_changelog_path,
                env!("CARGO_PKG_VERSION"),
            );
            let has_pending_changelog = pending_changelog.is_some();
            if let Some(ref pending) = pending_changelog {
                info!(
                    scope = "updater",
                    "Pending changelog for v{}; opening changelog window", pending.version
                );
                state.update_service.set_changelog(pending.clone());
            }

            tauri::async_runtime::block_on(async { spawn_server(state.clone()).await })?;

            state
                .update_service
                .schedule_update_check(&state.runtime_config);

            let window_options = create_main_window_options(&runtime_config, is_dev);

            let dashboard_url_for_nav = paths.main_dashboard_url.clone();
            let parsed_url = Url::parse(&paths.main_dashboard_url)
                .with_context(|| format!("Invalid dashboard URL: {}", paths.main_dashboard_url))?;

            #[cfg_attr(not(windows), allow(unused_mut))]
            let mut win_builder = tauri::WebviewWindowBuilder::new(
                app,
                &window_options.label,
                tauri::WebviewUrl::External(parsed_url),
            )
            .title(&window_options.title)
            .inner_size(window_options.width, window_options.height)
            .min_inner_size(window_options.min_width, window_options.min_height)
            .background_color(Color(15, 15, 15, 255))
            .visible(true)
            .initialization_script(&window_options.initialization_script)
            .on_navigation(move |url| {
                scoreko_lib::navigation::handle_navigation_request(
                    url.as_str(),
                    &dashboard_url_for_nav,
                )
            })
            .on_new_window(|url, _features| {
                scoreko_lib::navigation::handle_new_window_request(url.as_str());
                tauri::webview::NewWindowResponse::Deny
            });

            #[cfg(windows)]
            if let Ok(img) = tauri::image::Image::from_app_icon_resource(32) {
                win_builder = win_builder.icon(img)?;
            }

            let main_win = win_builder.build()?;
            main_win.unminimize()?;
            main_win.show()?;
            main_win.set_focus()?;

            info!(
                scope = "window",
                "Main window ready ({}x{}, min {}x{})",
                window_options.width,
                window_options.height,
                window_options.min_width,
                window_options.min_height
            );

            if has_pending_changelog {
                if let Err(err) = open_changelog_window(app.handle(), &runtime_config.server_port) {
                    warn!(
                        scope = "updater",
                        "Failed to open changelog window: {}", err
                    );
                }
            }

            Ok(())
        })
        .run(tauri::generate_context!())
        .with_context(|| format!("{} Tauri application runtime failed", APP_NAME))?;

    Ok(())
}

fn main() -> Result<()> {
    std::panic::set_hook(Box::new(|panic_info| {
        #[cfg(windows)]
        {
            let msg = format!(
                "A critical error occurred during execution:\n\n{}",
                panic_info
            );
            show_fatal_dialog(&format!("{} - Critical Error", APP_NAME), &msg);
        }
        scoreko_lib::write_fatal("core", &format!("Unhandled panic: {}", panic_info));
    }));

    if let Err(err) = run_app() {
        #[cfg(windows)]
        show_fatal_dialog(
            &format!("{} - Startup Error", APP_NAME),
            &format!("Failed to start {}:\n\n{:#}", APP_NAME, err),
        );
        scoreko_lib::write_fatal("core", &format!("Fatal startup error: {:#}", err));
        return Err(err);
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apply_dev_runtime_defaults_isolates_defaults_in_dev_only() {
        let mut dev_cfg = AppRuntimeConfig::default();
        apply_dev_runtime_defaults(&mut dev_cfg, true);
        assert_eq!(
            dev_cfg.user_data_directory_name,
            format!("{}-dev", APP_SLUG)
        );
        assert_eq!(dev_cfg.title, format!("{} (Dev)", APP_NAME));

        let mut custom_cfg = AppRuntimeConfig {
            user_data_directory_name: "scoreko-custom".to_string(),
            title: "Custom Title".to_string(),
            ..Default::default()
        };
        apply_dev_runtime_defaults(&mut custom_cfg, true);
        assert_eq!(custom_cfg.user_data_directory_name, "scoreko-custom");
        assert_eq!(custom_cfg.title, "Custom Title");

        let mut release_cfg = AppRuntimeConfig::default();
        apply_dev_runtime_defaults(&mut release_cfg, false);
        assert_eq!(release_cfg.user_data_directory_name, APP_SLUG);
        assert_eq!(release_cfg.title, APP_NAME);
    }
}
