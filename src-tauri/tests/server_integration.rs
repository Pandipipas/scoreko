use std::path::PathBuf;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use axum::body::{to_bytes, Body};
use axum::http::{header, Request, StatusCode};
use axum::routing::{get, post};
use axum::{Json, Router};
use parking_lot::Mutex;
use serde_json::{json, Value};
use tokio::net::TcpListener;
use tower::ServiceExt;

use scoreko_lib::challonge::service::ChallongeService;
use scoreko_lib::config::{AppRuntimeConfig, BundleConfig};
use scoreko_lib::packs::service::PacksService;
use scoreko_lib::paths::{get_application_paths, ApplicationPathsParams};
use scoreko_lib::replicants::ReplicantStore;
use scoreko_lib::startgg::service::StartggService;
use scoreko_lib::{build_router, spawn_server, AppState, RpcResponse};

fn create_test_state(test_name: &str) -> (AppState, PathBuf) {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let temp_root = std::env::temp_dir().join(format!(
        "app-axum-test-{}-{}-{}",
        test_name,
        std::process::id(),
        nanos
    ));
    std::fs::create_dir_all(&temp_root).unwrap();

    let runtime_config = AppRuntimeConfig {
        server_port: "0".to_string(),
        ..Default::default()
    };
    let bundle_config = BundleConfig::default();
    let paths = get_application_paths(ApplicationPathsParams {
        app_config: &runtime_config,
        root_path: &temp_root,
        app_home_override: Some(&temp_root.join(".app")),
    });
    paths.ensure_directories().unwrap();

    let replicants = ReplicantStore::new(paths.replicants_dir.clone(), &bundle_config).unwrap();

    let state = AppState::new(
        Arc::new(replicants),
        Arc::new(runtime_config),
        Arc::new(bundle_config),
        Arc::new(paths),
    );

    (state, temp_root)
}

async fn call_rpc(app: &Router, method: &str, params: Value) -> RpcResponse {
    let req = Request::builder()
        .method("POST")
        .uri("/api/rpc")
        .header("content-type", "application/json")
        .body(Body::from(
            serde_json::to_vec(&json!({ "method": method, "params": params })).unwrap(),
        ))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let bytes = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

#[tokio::test]
async fn get_and_put_replicant_endpoints_work_and_broadcast() {
    let (state, temp_root) = create_test_state("http_replicants");
    let app = build_router(state.clone());
    let mut rx = state.replicants.subscribe();

    let get_req = Request::builder()
        .method("GET")
        .uri("/api/replicants/scoreboard")
        .body(Body::empty())
        .unwrap();
    let get_res = app.clone().oneshot(get_req).await.unwrap();
    assert_eq!(get_res.status(), StatusCode::OK);
    let body_bytes = to_bytes(get_res.into_body(), usize::MAX).await.unwrap();
    let scoreboard: Value = serde_json::from_slice(&body_bytes).unwrap();
    assert_eq!(scoreboard.get("leftScore"), Some(&json!(0)));
    assert_eq!(scoreboard.get("rightScore"), Some(&json!(0)));

    let mut updated_scoreboard = scoreboard.clone();
    updated_scoreboard
        .as_object_mut()
        .unwrap()
        .insert("leftScore".to_string(), json!(2));
    updated_scoreboard
        .as_object_mut()
        .unwrap()
        .insert("round".to_string(), json!("Winners Finals"));

    let put_req = Request::builder()
        .method("PUT")
        .uri("/api/replicants/scoreboard")
        .header("content-type", "application/json")
        .body(Body::from(serde_json::to_vec(&updated_scoreboard).unwrap()))
        .unwrap();
    let put_res = app.clone().oneshot(put_req).await.unwrap();
    assert_eq!(put_res.status(), StatusCode::OK);

    let evt = rx.try_recv().unwrap();
    assert_eq!(evt.name, "scoreboard");
    assert_eq!(evt.value.get("leftScore"), Some(&json!(2)));
    assert_eq!(evt.value.get("round"), Some(&json!("Winners Finals")));

    let get_req2 = Request::builder()
        .method("GET")
        .uri("/api/replicants/scoreboard")
        .body(Body::empty())
        .unwrap();
    let get_res2 = app.oneshot(get_req2).await.unwrap();
    let body_bytes2 = to_bytes(get_res2.into_body(), usize::MAX).await.unwrap();
    let scoreboard2: Value = serde_json::from_slice(&body_bytes2).unwrap();
    assert_eq!(scoreboard2.get("leftScore"), Some(&json!(2)));

    let _ = std::fs::remove_dir_all(&temp_root);
}

#[tokio::test]
async fn rpc_endpoint_handles_known_and_unknown_methods() {
    let (state, temp_root) = create_test_state("rpc");
    let app = build_router(state);

    let storage_req = Request::builder()
        .method("POST")
        .uri("/api/rpc")
        .header("content-type", "application/json")
        .body(Body::from(
            serde_json::to_vec(&json!({
                "method": "getPacksStorageInfo",
                "params": null
            }))
            .unwrap(),
        ))
        .unwrap();
    let storage_res = app.clone().oneshot(storage_req).await.unwrap();
    assert_eq!(storage_res.status(), StatusCode::OK);
    let bytes = to_bytes(storage_res.into_body(), usize::MAX).await.unwrap();
    let parsed: RpcResponse = serde_json::from_slice(&bytes).unwrap();
    assert!(parsed.ok);
    assert!(parsed.data.is_some());

    let unknown_req = Request::builder()
        .method("POST")
        .uri("/api/rpc")
        .header("content-type", "application/json")
        .body(Body::from(
            serde_json::to_vec(&json!({
                "method": "unknownMethod",
                "params": {}
            }))
            .unwrap(),
        ))
        .unwrap();
    let unknown_res = app.oneshot(unknown_req).await.unwrap();
    assert_eq!(unknown_res.status(), StatusCode::NOT_IMPLEMENTED);
    let bytes = to_bytes(unknown_res.into_body(), usize::MAX).await.unwrap();
    let parsed: RpcResponse = serde_json::from_slice(&bytes).unwrap();
    assert!(!parsed.ok);
    assert!(parsed
        .error
        .unwrap()
        .contains("RPC method 'unknownMethod' is not implemented"));

    let _ = std::fs::remove_dir_all(&temp_root);
}

#[tokio::test]
async fn serves_dist_and_static_routes() {
    let (state, temp_root) = create_test_state("static_routes");

    let dashboard_dir = temp_root.join("dist/dashboard");
    let scoreboard_dir = temp_root.join("dist/graphics/scoreboard");
    let commentary_dir = temp_root.join("dist/graphics/commentary");
    let assets_dir = temp_root.join("dist/assets");
    let static_dir = temp_root.join("static");

    std::fs::create_dir_all(&dashboard_dir).unwrap();
    std::fs::create_dir_all(&scoreboard_dir).unwrap();
    std::fs::create_dir_all(&commentary_dir).unwrap();
    std::fs::create_dir_all(&assets_dir).unwrap();
    std::fs::create_dir_all(&static_dir).unwrap();

    std::fs::write(dashboard_dir.join("main.html"), "<html>dashboard</html>").unwrap();
    std::fs::write(scoreboard_dir.join("main.html"), "<html>scoreboard</html>").unwrap();
    std::fs::write(commentary_dir.join("main.html"), "<html>commentary</html>").unwrap();
    std::fs::write(assets_dir.join("app.js"), "console.log('app');").unwrap();
    std::fs::write(static_dir.join("update.html"), "<html>update</html>").unwrap();

    let app = build_router(state);

    for uri in ["/dashboard", "/dashboard/", "/dashboard/main.html"] {
        let req = Request::builder().uri(uri).body(Body::empty()).unwrap();
        let res = app.clone().oneshot(req).await.unwrap();
        assert_eq!(res.status(), StatusCode::OK, "failed for URI {}", uri);
        let body = to_bytes(res.into_body(), usize::MAX).await.unwrap();
        assert_eq!(&body[..], b"<html>dashboard</html>");
    }

    for uri in ["/graphics/scoreboard", "/graphics/scoreboard/main.html"] {
        let req = Request::builder().uri(uri).body(Body::empty()).unwrap();
        let res = app.clone().oneshot(req).await.unwrap();
        assert_eq!(res.status(), StatusCode::OK, "failed for URI {}", uri);
        let body = to_bytes(res.into_body(), usize::MAX).await.unwrap();
        assert_eq!(&body[..], b"<html>scoreboard</html>");
    }

    for uri in ["/graphics/commentary", "/graphics/commentary/main.html"] {
        let req = Request::builder().uri(uri).body(Body::empty()).unwrap();
        let res = app.clone().oneshot(req).await.unwrap();
        assert_eq!(res.status(), StatusCode::OK, "failed for URI {}", uri);
        let body = to_bytes(res.into_body(), usize::MAX).await.unwrap();
        assert_eq!(&body[..], b"<html>commentary</html>");
    }

    let asset_req = Request::builder()
        .uri("/assets/app.js")
        .body(Body::empty())
        .unwrap();
    let asset_res = app.clone().oneshot(asset_req).await.unwrap();
    assert_eq!(asset_res.status(), StatusCode::OK);

    let static_req = Request::builder()
        .uri("/static/update.html")
        .body(Body::empty())
        .unwrap();
    let static_res = app.oneshot(static_req).await.unwrap();
    assert_eq!(static_res.status(), StatusCode::OK);
    let static_body = to_bytes(static_res.into_body(), usize::MAX).await.unwrap();
    assert_eq!(&static_body[..], b"<html>update</html>");

    let _ = std::fs::remove_dir_all(&temp_root);
}

#[tokio::test]
async fn oauth_callback_routes_and_sync_auth_state_with_token_store_work() {
    let (state, temp_root) = create_test_state("oauth_and_token_store");
    state
        .token_store
        .set_token("startgg", "secret_token_abc")
        .unwrap();

    let app = build_router(state);

    let auth_req = Request::builder()
        .uri("/api/replicants/integration_auth_state")
        .body(Body::empty())
        .unwrap();
    let auth_res = app.clone().oneshot(auth_req).await.unwrap();
    assert_eq!(auth_res.status(), StatusCode::OK);
    let bytes = to_bytes(auth_res.into_body(), usize::MAX).await.unwrap();
    let parsed: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(parsed, json!({ "startgg": true }));

    for uri in ["/startgg/callback", "/challonge/callback"] {
        let req = Request::builder().uri(uri).body(Body::empty()).unwrap();
        let res = app.clone().oneshot(req).await.unwrap();
        assert_eq!(res.status(), StatusCode::BAD_REQUEST);
        let body = to_bytes(res.into_body(), usize::MAX).await.unwrap();
        let html = String::from_utf8(body.to_vec()).unwrap();
        assert!(html.contains(r#"<div class="glass-panel">"#));
        assert!(html.contains("Invalid OAuth"));
    }

    let _ = std::fs::remove_dir_all(&temp_root);
}

#[tokio::test]
async fn packs_rpc_lifecycle_and_asset_server_work_end_to_end() {
    use scoreko_lib::packs::server::DEFAULT_SILHOUETTE_SVG;
    use scoreko_lib::packs::{
        sha256_hex, PackCharacter, PackManifest, PackPalette, PackRegistry, PackRegistryEntry,
    };

    let ryu_bytes = b"ryu-main-webp-bytes".to_vec();
    let ryu_thumb_bytes = b"ryu-thumb-webp-bytes".to_vec();
    let ryu_sha = sha256_hex(&ryu_bytes);
    let ryu_thumb_sha = sha256_hex(&ryu_thumb_bytes);
    let ryu_total_size = (ryu_bytes.len() + ryu_thumb_bytes.len()) as u64;

    let manifest_v1 = PackManifest {
        id: "sf6".to_string(),
        name: "Street Fighter 6".to_string(),
        game_version: "1.0.0".to_string(),
        palette: PackPalette {
            start: "#E66B3C".to_string(),
            end: "#121212".to_string(),
        },
        format: None,
        assist_label: None,
        default_pair: None,
        characters: vec![PackCharacter {
            name: "Ryu".to_string(),
            slug: "ryu".to_string(),
            dlc: Some(false),
            size_bytes: ryu_total_size,
            sha256: Some(ryu_sha.clone()),
            thumb_sha256: Some(ryu_thumb_sha.clone()),
        }],
        assists: vec![],
    };

    let mut manifest_v2 = manifest_v1.clone();
    manifest_v2.game_version = "2.0.0".to_string();

    let registry_v1 = PackRegistry {
        schema_version: 1,
        updated_at: "2026-05-01T00:00:00Z".to_string(),
        packs: vec![PackRegistryEntry {
            id: "sf6".to_string(),
            name: "Street Fighter 6".to_string(),
            game_version: "1.0.0".to_string(),
            total_size_bytes: ryu_total_size,
            logo_path: "sf6/logo.webp".to_string(),
            character_count: 1,
            assist_count: None,
            assist_label: None,
            format: None,
            palette: PackPalette {
                start: "#E66B3C".to_string(),
                end: "#121212".to_string(),
            },
        }],
    };

    let mut registry_v2 = registry_v1.clone();
    registry_v2.packs[0].game_version = "2.0.0".to_string();

    let current_manifest = Arc::new(Mutex::new(manifest_v1.clone()));
    let current_registry = Arc::new(Mutex::new(registry_v1.clone()));

    let m_manifest = current_manifest.clone();
    let m_registry = current_registry.clone();
    let m_ryu = ryu_bytes.clone();
    let m_ryu_thumb = ryu_thumb_bytes.clone();

    let mock_repo = Router::new()
        .route(
            "/Pandipipas/scoreko-packs/raw/branch/main/registry.json",
            get(move || {
                let reg = m_registry.lock().clone();
                async move { Json(reg) }
            }),
        )
        .route(
            "/Pandipipas/scoreko-packs/raw/branch/main/sf6/manifest.json",
            get(move || {
                let man = m_manifest.lock().clone();
                async move { Json(man) }
            }),
        )
        .route(
            "/Pandipipas/scoreko-packs/raw/branch/main/sf6/logo.webp",
            get(|| async { b"sf6-logo-bytes".to_vec() }),
        )
        .route(
            "/Pandipipas/scoreko-packs/raw/branch/main/sf6/hero.webp",
            get(|| async { b"sf6-hero-bytes".to_vec() }),
        )
        .route(
            "/Pandipipas/scoreko-packs/raw/branch/main/sf6/header.webp",
            get(|| async { b"sf6-header-bytes".to_vec() }),
        )
        .route(
            "/Pandipipas/scoreko-packs/raw/branch/main/sf6/ingame.webp",
            get(|| async { b"sf6-ingame-bytes".to_vec() }),
        )
        .route(
            "/Pandipipas/scoreko-packs/raw/branch/main/sf6/characters/ryu.webp",
            get(move || {
                let b = m_ryu.clone();
                async move { b }
            }),
        )
        .route(
            "/Pandipipas/scoreko-packs/raw/branch/main/sf6/characters/ryu-thumb.webp",
            get(move || {
                let b = m_ryu_thumb.clone();
                async move { b }
            }),
        );

    let repo_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let repo_addr = repo_listener.local_addr().unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(repo_listener, mock_repo).await;
    });

    let (mut state, temp_root) = create_test_state("packs_e2e");
    state.packs_service = Arc::new(
        PacksService::new(state.replicants.clone(), state.paths.packs_dir.clone())
            .with_retry_delay_ms(5),
    );
    state
        .replicants
        .set(
            "packsConfig",
            json!({
                "baseUrl": format!("http://{}", repo_addr),
                "owner": "Pandipipas",
                "repo": "scoreko-packs",
                "branch": "main"
            }),
        )
        .unwrap();

    let app = build_router(state.clone());

    let reg_res = call_rpc(&app, "fetchPackRegistry", Value::Null).await;
    assert!(reg_res.ok);
    assert_eq!(
        state
            .replicants
            .get("packRegistry")
            .unwrap()
            .get("packs")
            .and_then(Value::as_array)
            .map(Vec::len),
        Some(1)
    );

    let remote_man = call_rpc(&app, "getRemotePackManifest", json!("sf6")).await;
    assert!(remote_man.ok);
    assert_eq!(
        remote_man.data.unwrap().get("gameVersion"),
        Some(&json!("1.0.0"))
    );

    let fallback_man = call_rpc(&app, "getPackManifest", json!("sf6")).await;
    assert!(fallback_man.ok);

    let dl_res = call_rpc(&app, "downloadPack", json!("sf6")).await;
    assert!(dl_res.ok);
    assert_eq!(
        dl_res.data,
        Some(json!({ "packId": "sf6", "characterCount": 1 }))
    );
    assert_eq!(
        state.replicants.get("installedPacks").unwrap(),
        json!(["sf6"])
    );

    let local_man = call_rpc(&app, "readLocalManifest", json!("sf6")).await;
    assert!(local_man.ok);
    assert_eq!(
        local_man.data.unwrap().get("gameVersion"),
        Some(&json!("1.0.0"))
    );

    let img_req = Request::builder()
        .uri("/packs/sf6/characters/ryu.webp")
        .body(Body::empty())
        .unwrap();
    let img_res = app.clone().oneshot(img_req).await.unwrap();
    assert_eq!(img_res.status(), StatusCode::OK);
    assert_eq!(
        img_res.headers().get(header::CACHE_CONTROL).unwrap(),
        "public, max-age=86400, immutable"
    );
    let img_body = to_bytes(img_res.into_body(), usize::MAX).await.unwrap();
    assert_eq!(&img_body[..], &ryu_bytes[..]);

    let ingame_req = Request::builder()
        .uri("/packs/sf6/ingame.webp")
        .body(Body::empty())
        .unwrap();
    let ingame_res = app.clone().oneshot(ingame_req).await.unwrap();
    assert_eq!(ingame_res.status(), StatusCode::OK);
    let ingame_body = to_bytes(ingame_res.into_body(), usize::MAX).await.unwrap();
    assert_eq!(&ingame_body[..], b"sf6-ingame-bytes");

    let missing_root_img_req = Request::builder()
        .uri("/packs/sf6/missing-banner.webp")
        .body(Body::empty())
        .unwrap();
    let missing_root_img_res = app.clone().oneshot(missing_root_img_req).await.unwrap();
    assert_eq!(missing_root_img_res.status(), StatusCode::NOT_FOUND);

    let missing_char_req = Request::builder()
        .uri("/packs/sf6/characters/ken.webp")
        .body(Body::empty())
        .unwrap();
    let missing_char_res = app.clone().oneshot(missing_char_req).await.unwrap();
    assert_eq!(missing_char_res.status(), StatusCode::OK);
    let fallback_hero_body = to_bytes(missing_char_res.into_body(), usize::MAX)
        .await
        .unwrap();
    assert_eq!(&fallback_hero_body[..], b"sf6-hero-bytes");

    let missing_pack_req = Request::builder()
        .uri("/packs/unknown_pack/characters/ken.webp")
        .body(Body::empty())
        .unwrap();
    let missing_pack_res = app.clone().oneshot(missing_pack_req).await.unwrap();
    assert_eq!(missing_pack_res.status(), StatusCode::OK);
    let svg_body = to_bytes(missing_pack_res.into_body(), usize::MAX)
        .await
        .unwrap();
    assert_eq!(
        std::str::from_utf8(&svg_body).unwrap(),
        DEFAULT_SILHOUETTE_SVG
    );

    *current_registry.lock() = registry_v2;
    *current_manifest.lock() = manifest_v2;

    let reg_res2 = call_rpc(&app, "fetchPackRegistry", Value::Null).await;
    assert!(reg_res2.ok);
    assert_eq!(
        state.replicants.get("availableUpdates").unwrap(),
        json!({
            "sf6": {
                "installedVersion": "1.0.0",
                "latestVersion": "2.0.0"
            }
        })
    );

    let upd_res = call_rpc(&app, "updatePack", json!("sf6")).await;
    assert!(upd_res.ok);
    assert_eq!(
        upd_res.data,
        Some(json!({ "packId": "sf6", "version": "2.0.0" }))
    );
    assert_eq!(state.replicants.get("availableUpdates").unwrap(), json!({}));

    state.packs_service.verify_and_check_updates().await;
    assert_eq!(
        state.replicants.get("installedPacks").unwrap(),
        json!(["sf6"])
    );

    let cancel_res = call_rpc(&app, "cancelPackDownload", json!("sf6")).await;
    assert!(!cancel_res.ok);
    assert!(cancel_res
        .error
        .unwrap()
        .contains("No active download for pack \"sf6\""));

    let uninst_res = call_rpc(&app, "uninstallPack", json!("sf6")).await;
    assert!(uninst_res.ok);
    assert_eq!(state.replicants.get("installedPacks").unwrap(), json!([]));
    assert!(!state.paths.packs_dir.join("sf6").exists());

    let _ = std::fs::remove_dir_all(&temp_root);
}

#[tokio::test]
async fn packs_with_assists_and_format_download_verify_and_serve_end_to_end() {
    use scoreko_lib::packs::{
        sha256_hex, PackAssistLabel, PackCharacter, PackGameFormat, PackManifest, PackPalette,
        PackRegistry, PackRegistryEntry,
    };

    let sub_playable = b"sub-zero-playable-webp".to_vec();
    let sub_playable_thumb = b"sub-zero-playable-thumb".to_vec();
    let sub_kameo = b"sub-zero-kameo-webp".to_vec();
    let sub_kameo_thumb = b"sub-zero-kameo-thumb".to_vec();

    let manifest = PackManifest {
        id: "mk1".to_string(),
        name: "Mortal Kombat 1".to_string(),
        game_version: "1.24.0".to_string(),
        palette: PackPalette {
            start: "#D97706".to_string(),
            end: "#DC2626".to_string(),
        },
        format: Some(PackGameFormat {
            characters_per_side: Some(1),
            max_players_per_side: Some(1),
            default_players_per_side: None,
        }),
        assist_label: Some(PackAssistLabel {
            singular: "Kameo".to_string(),
            plural: "Kameos".to_string(),
        }),
        default_pair: None,
        characters: vec![PackCharacter {
            name: "Sub-Zero".to_string(),
            slug: "sub-zero".to_string(),
            dlc: Some(false),
            size_bytes: (sub_playable.len() + sub_playable_thumb.len()) as u64,
            sha256: Some(sha256_hex(&sub_playable)),
            thumb_sha256: Some(sha256_hex(&sub_playable_thumb)),
        }],
        assists: vec![PackCharacter {
            name: "Sub-Zero".to_string(),
            slug: "sub-zero".to_string(),
            dlc: Some(false),
            size_bytes: (sub_kameo.len() + sub_kameo_thumb.len()) as u64,
            sha256: Some(sha256_hex(&sub_kameo)),
            thumb_sha256: Some(sha256_hex(&sub_kameo_thumb)),
        }],
    };

    let registry = PackRegistry {
        schema_version: 1,
        updated_at: "2026-12-19".to_string(),
        packs: vec![PackRegistryEntry {
            id: "mk1".to_string(),
            name: "Mortal Kombat 1".to_string(),
            game_version: "1.24.0".to_string(),
            total_size_bytes: manifest.characters[0].size_bytes + manifest.assists[0].size_bytes,
            logo_path: "mk1/logo.webp".to_string(),
            character_count: 1,
            assist_count: Some(1),
            assist_label: manifest.assist_label.clone(),
            format: manifest.format.clone(),
            palette: manifest.palette.clone(),
        }],
    };

    let m_manifest = manifest.clone();
    let m_registry = registry.clone();
    let p_main = sub_playable.clone();
    let p_thumb = sub_playable_thumb.clone();
    let a_main = sub_kameo.clone();
    let a_thumb = sub_kameo_thumb.clone();

    let mock_repo = Router::new()
        .route(
            "/Pandipipas/scoreko-packs/raw/branch/main/registry.json",
            get(move || {
                let reg = m_registry.clone();
                async move { Json(reg) }
            }),
        )
        .route(
            "/Pandipipas/scoreko-packs/raw/branch/main/mk1/manifest.json",
            get(move || {
                let man = m_manifest.clone();
                async move { Json(man) }
            }),
        )
        .route(
            "/Pandipipas/scoreko-packs/raw/branch/main/mk1/characters/sub-zero.webp",
            get(move || {
                let b = p_main.clone();
                async move { b }
            }),
        )
        .route(
            "/Pandipipas/scoreko-packs/raw/branch/main/mk1/characters/sub-zero-thumb.webp",
            get(move || {
                let b = p_thumb.clone();
                async move { b }
            }),
        )
        .route(
            "/Pandipipas/scoreko-packs/raw/branch/main/mk1/assists/sub-zero.webp",
            get(move || {
                let b = a_main.clone();
                async move { b }
            }),
        )
        .route(
            "/Pandipipas/scoreko-packs/raw/branch/main/mk1/assists/sub-zero-thumb.webp",
            get(move || {
                let b = a_thumb.clone();
                async move { b }
            }),
        );

    let repo_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let repo_addr = repo_listener.local_addr().unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(repo_listener, mock_repo).await;
    });

    let (mut state, temp_root) = create_test_state("packs_assists_e2e");
    state.packs_service = Arc::new(
        PacksService::new(state.replicants.clone(), state.paths.packs_dir.clone())
            .with_retry_delay_ms(5),
    );
    state
        .replicants
        .set(
            "packsConfig",
            json!({
                "baseUrl": format!("http://{}", repo_addr),
                "owner": "Pandipipas",
                "repo": "scoreko-packs",
                "branch": "main"
            }),
        )
        .unwrap();

    let app = build_router(state.clone());

    let dl_res = call_rpc(&app, "downloadPack", json!("mk1")).await;
    assert!(dl_res.ok);
    assert_eq!(
        dl_res.data,
        Some(json!({ "packId": "mk1", "characterCount": 1, "assistCount": 1 }))
    );

    let verify_res = call_rpc(&app, "verifyPackIntegrity", json!("mk1")).await;
    assert!(verify_res.ok);
    let report = verify_res.data.unwrap();
    assert_eq!(report["valid"], true);
    assert_eq!(report["checkedCharacters"], 1);
    assert_eq!(report["checkedAssists"], 1);

    let char_res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/packs/mk1/characters/sub-zero.webp")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(char_res.status(), StatusCode::OK);
    let char_body = to_bytes(char_res.into_body(), usize::MAX).await.unwrap();
    assert_eq!(&char_body[..], &sub_playable[..]);

    let assist_res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/packs/mk1/assists/sub-zero.webp")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(assist_res.status(), StatusCode::OK);
    let assist_body = to_bytes(assist_res.into_body(), usize::MAX).await.unwrap();
    assert_eq!(&assist_body[..], &sub_kameo[..]);

    let traversal_res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/packs/mk1/assists/%2e%2e/%2e%2e/secret.webp")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(traversal_res.status(), StatusCode::FORBIDDEN);

    let missing_assist_res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/packs/mk1/assists/nonexistent.webp")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(missing_assist_res.status(), StatusCode::OK);
    assert_eq!(
        missing_assist_res
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok()),
        Some("image/svg+xml")
    );

    let _ = std::fs::remove_dir_all(&temp_root);
}

#[tokio::test]
async fn startgg_rpc_and_oauth_lifecycle_works_end_to_end() {
    use std::time::Duration;
    use url::Url;

    use scoreko_lib::startgg::api::StartggApiClient;

    let last_reported_variables = Arc::new(Mutex::new(Value::Null));
    let last_reported_ref = last_reported_variables.clone();

    let mock_startgg = Router::new()
        .route(
            "/oauth/startgg/client-id",
            get(|| async { Json(json!({ "clientId": "proxy_client_123" })) }),
        )
        .route(
            "/oauth/startgg/token",
            post(|Json(body): Json<Value>| async move {
                let code = body.get("code").and_then(Value::as_str).unwrap_or("");
                Json(json!({
                    "access_token": format!("proxy_token_for_{}", code)
                }))
            }),
        )
        .route(
            "/gql/alpha",
            post(move |Json(payload): Json<Value>| {
                let reported_ref = last_reported_ref.clone();
                async move {
                    let query = payload.get("query").and_then(Value::as_str).unwrap_or("");
                    let vars = payload.get("variables").cloned().unwrap_or(Value::Null);

                    let data = if query.contains("query RecentTournaments") {
                        json!({
                            "currentUser": {
                                "tournaments": {
                                    "nodes": [
                                        { "id": 10, "name": "Older Cup", "slug": "tournament/older-cup", "startAt": 1000, "endAt": 2000 },
                                        { "id": 20, "name": "Newer Major", "slug": "tournament/newer-major", "startAt": 5000, "endAt": 6000 },
                                        { "id": 30, "name": "Missing Slug", "slug": null, "startAt": 9000, "endAt": null }
                                    ]
                                }
                            }
                        })
                    } else if query.contains("query TournamentParticipants") {
                        let page = vars.get("page").and_then(Value::as_i64).unwrap_or(1);
                        if page == 1 {
                            json!({
                                "tournament": {
                                    "participants": {
                                        "pageInfo": { "totalPages": 2 },
                                        "nodes": [
                                            {
                                                "id": 101,
                                                "gamerTag": "Daigo",
                                                "prefix": "Beast",
                                                "user": {
                                                    "location": { "country": "Japan" },
                                                    "authorizations": [
                                                        { "type": "TWITTER", "externalUsername": "daigothebeast" },
                                                        { "type": "TWITCH", "externalUsername": "daigothebeastv" }
                                                    ],
                                                    "images": [
                                                        { "type": "profile", "url": "https://img.example/daigo.png" }
                                                    ]
                                                }
                                            }
                                        ]
                                    }
                                }
                            })
                        } else {
                            json!({
                                "tournament": {
                                    "participants": {
                                        "pageInfo": { "totalPages": 2 },
                                        "nodes": [
                                            {
                                                "id": 102,
                                                "gamerTag": "AngryBird",
                                                "prefix": "NASR",
                                                "user": {
                                                    "location": { "country": "AE" },
                                                    "authorizations": [],
                                                    "images": []
                                                }
                                            }
                                        ]
                                    }
                                }
                            })
                        }
                    } else if query.contains("query TournamentEvents") {
                        json!({
                            "tournament": {
                                "events": [
                                    { "id": 501, "name": "Street Fighter 6" }
                                ]
                            }
                        })
                    } else if query.contains("query EventPhases") {
                        json!({
                            "event": {
                                "phases": [
                                    { "id": 601, "name": "Top 8" }
                                ]
                            }
                        })
                    } else if query.contains("query PhaseGroups") {
                        json!({
                            "phase": {
                                "phaseGroups": {
                                    "nodes": [
                                        { "id": 701, "displayIdentifier": "A1" }
                                    ]
                                }
                            }
                        })
                    } else if query.contains("query GroupSets") {
                        json!({
                            "phaseGroup": {
                                "sets": {
                                    "pageInfo": { "totalPages": 1 },
                                    "nodes": [
                                        {
                                            "id": 801,
                                            "winnerId": null,
                                            "fullRoundText": "Winners Final",
                                            "round": 3,
                                            "state": 2,
                                            "slots": [
                                                {
                                                    "entrant": {
                                                        "id": 901,
                                                        "participants": [
                                                            { "id": 101, "gamerTag": "Daigo", "prefix": "Beast" }
                                                        ]
                                                    },
                                                    "standing": { "stats": { "score": { "value": 1 } } }
                                                },
                                                {
                                                    "entrant": {
                                                        "id": 902,
                                                        "participants": [
                                                            { "id": 102, "gamerTag": "AngryBird", "prefix": "NASR" }
                                                        ]
                                                    },
                                                    "standing": { "stats": { "score": { "value": 1 } } }
                                                }
                                            ]
                                        }
                                    ]
                                }
                            }
                        })
                    } else if query.contains("query GetSetForReport") {
                        json!({
                            "set": {
                                "slots": [
                                    {
                                        "entrant": {
                                            "id": 901,
                                            "participants": [{ "id": 101 }]
                                        }
                                    },
                                    {
                                        "entrant": {
                                            "id": 902,
                                            "participants": [{ "id": 102 }]
                                        }
                                    }
                                ]
                            }
                        })
                    } else if query.contains("mutation ReportSet") {
                        *reported_ref.lock() = vars;
                        json!({
                            "reportBracketSet": { "id": 801, "state": 3 }
                        })
                    } else if query.contains("query TournamentStreamQueue") {
                        json!({
                            "tournament": {
                                "streamQueue": [
                                    {
                                        "stream": {
                                            "id": 300,
                                            "streamName": "capcomfighters",
                                            "streamSource": "TWITCH"
                                        },
                                        "sets": [
                                            {
                                                "id": 801,
                                                "fullRoundText": "Winners Final",
                                                "identifier": "A",
                                                "round": 3,
                                                "state": 2,
                                                "event": { "id": 501, "name": "Street Fighter 6" },
                                                "slots": [
                                                    {
                                                        "entrant": {
                                                            "id": 901,
                                                            "participants": [
                                                                { "id": 101, "gamerTag": "Daigo", "prefix": "Beast" }
                                                            ]
                                                        },
                                                        "standing": null
                                                    },
                                                    {
                                                        "entrant": {
                                                            "id": 902,
                                                            "participants": [
                                                                { "id": 102, "gamerTag": "AngryBird", "prefix": "NASR" }
                                                            ]
                                                        },
                                                        "standing": null
                                                    }
                                                ]
                                            }
                                        ]
                                    }
                                ]
                            }
                        })
                    } else if query.contains("query EventStandings") {
                        json!({
                            "event": {
                                "standings": {
                                    "pageInfo": { "totalPages": 1 },
                                    "nodes": [
                                        { "id": 2, "placement": 2, "entrant": { "id": 902, "name": "NASR | AngryBird" } },
                                        { "id": 1, "placement": 1, "entrant": { "id": 901, "name": "Beast | Daigo" } }
                                    ]
                                }
                            }
                        })
                    } else if query.contains("mutation ResetSet") {
                        json!({ "resetSet": { "id": 801, "state": 1 } })
                    } else if query.contains("mutation MarkSetInProgress") {
                        json!({ "markSetInProgress": { "id": 801, "state": 2 } })
                    } else {
                        json!({})
                    };

                    Json(json!({ "data": data }))
                }
            }),
        );

    let mock_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mock_addr = mock_listener.local_addr().unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(mock_listener, mock_startgg).await;
    });

    let (mut state, temp_root) = create_test_state("startgg_e2e");
    let mock_base = format!("http://{}", mock_addr);
    let api_client = StartggApiClient::new()
        .with_endpoint(format!("{}/gql/alpha", mock_base))
        .with_backoff_scale(0.01);

    state.startgg_service = Arc::new(
        StartggService::new(
            state.replicants.clone(),
            state.bundle_config.clone(),
            state.token_store.clone(),
            state.startgg_oauth.clone(),
        )
        .with_api_client(api_client)
        .with_proxy_base_url(mock_base),
    );

    let app = build_router(state.clone());

    let unauth_res = call_rpc(&app, "startgg:fetchRecentTournaments", json!({})).await;
    assert!(!unauth_res.ok);
    assert_eq!(
        unauth_res.error.as_deref(),
        Some("Missing start.gg API token")
    );

    let create_sess = call_rpc(&app, "startgg:createOAuthSession", json!({})).await;
    assert!(create_sess.ok);
    let sess_data = create_sess.data.unwrap();
    let session_id = sess_data.get("sessionId").and_then(Value::as_str).unwrap();
    let auth_url = sess_data.get("authUrl").and_then(Value::as_str).unwrap();
    assert!(auth_url.contains("client_id=proxy_client_123"));

    let parsed_auth_url = Url::parse(auth_url).unwrap();
    let state_param = parsed_auth_url
        .query_pairs()
        .find(|(k, _)| k == "state")
        .map(|(_, v)| v.to_string())
        .unwrap();

    let cb_req = Request::builder()
        .uri(format!(
            "/startgg/callback?state={}&code=abc999",
            state_param
        ))
        .body(Body::empty())
        .unwrap();
    let cb_res = app.clone().oneshot(cb_req).await.unwrap();
    assert_eq!(cb_res.status(), StatusCode::OK);

    tokio::time::sleep(Duration::from_millis(30)).await;

    let status_res = call_rpc(
        &app,
        "startgg:getOAuthSessionStatus",
        json!({ "sessionId": session_id }),
    )
    .await;
    assert!(status_res.ok);
    let status_data = status_res.data.unwrap();
    assert_eq!(status_data.get("status"), Some(&json!("completed")));
    // token gets saved into TokenStore and shouldn't leak in the HTTP response
    assert_eq!(status_data.get("token"), None);
    assert_eq!(
        state.token_store.get_token("startgg").as_deref(),
        Some("proxy_token_for_abc999")
    );

    let manual_res = call_rpc(
        &app,
        "startgg:setManualToken",
        json!({ "token": "manual_startgg_token" }),
    )
    .await;
    assert!(manual_res.ok);
    assert_eq!(
        state.token_store.get_token("startgg").as_deref(),
        Some("manual_startgg_token")
    );

    let tourneys_res = call_rpc(&app, "startgg:fetchRecentTournaments", json!({})).await;
    assert!(tourneys_res.ok);
    let tourneys = tourneys_res.data.unwrap();
    let tourneys_arr = tourneys.as_array().unwrap();
    assert_eq!(tourneys_arr.len(), 2);
    assert_eq!(
        tourneys_arr[0].get("slug"),
        Some(&json!("tournament/newer-major"))
    );
    assert_eq!(
        tourneys_arr[1].get("slug"),
        Some(&json!("tournament/older-cup"))
    );

    let players_res = call_rpc(
        &app,
        "startgg:fetchTournamentPlayers",
        json!({ "slug": "tournament/newer-major" }),
    )
    .await;
    assert!(players_res.ok);
    let players_arr = players_res.data.unwrap().as_array().unwrap().clone();
    assert_eq!(players_arr.len(), 2);
    assert_eq!(players_arr[0].get("gamertag"), Some(&json!("Daigo")));
    assert_eq!(players_arr[0].get("country"), Some(&json!("JP")));
    assert_eq!(players_arr[0].get("twitter"), Some(&json!("daigothebeast")));
    assert_eq!(players_arr[1].get("gamertag"), Some(&json!("AngryBird")));
    assert_eq!(players_arr[1].get("country"), Some(&json!("AE")));

    let events_res = call_rpc(
        &app,
        "startgg:fetchEvents",
        json!({ "slug": "tournament/newer-major" }),
    )
    .await;
    assert!(events_res.ok);
    assert_eq!(
        events_res.data,
        Some(json!([{ "id": "501", "name": "Street Fighter 6" }]))
    );

    let phases_res = call_rpc(&app, "startgg:fetchPhases", json!({ "eventId": "501" })).await;
    assert!(phases_res.ok);
    assert_eq!(
        phases_res.data,
        Some(json!([{ "id": "601", "name": "Top 8" }]))
    );

    let groups_res = call_rpc(&app, "startgg:fetchGroups", json!({ "phaseId": "601" })).await;
    assert!(groups_res.ok);
    assert_eq!(
        groups_res.data,
        Some(json!([{ "id": "701", "name": "Pool A1" }]))
    );

    let sets_res = call_rpc(&app, "startgg:fetchSets", json!({ "phaseGroupId": "701" })).await;
    assert!(sets_res.ok);
    let sets_arr = sets_res.data.unwrap().as_array().unwrap().clone();
    assert_eq!(sets_arr.len(), 1);
    assert_eq!(sets_arr[0].get("id"), Some(&json!("801")));
    assert_eq!(sets_arr[0].get("state"), Some(&json!("in_progress")));
    assert!(state
        .replicants
        .get("startggParticipantEntrantMap")
        .is_none());

    let report_res = call_rpc(
        &app,
        "startgg:reportSet",
        json!({
            "setId": "801",
            "winnerId": "101",
            "scoresCsv": "2-1"
        }),
    )
    .await;
    assert!(report_res.ok);
    assert_eq!(report_res.data, Some(json!({ "success": true })));
    assert_eq!(
        *last_reported_variables.lock(),
        json!({
            "setId": "801",
            "winnerId": "901",
            "gameData": [
                { "winnerId": "901", "gameNum": 1 },
                { "winnerId": "901", "gameNum": 2 },
                { "winnerId": "902", "gameNum": 3 }
            ]
        })
    );

    let sq_res = call_rpc(
        &app,
        "startgg:fetchStreamQueue",
        json!({ "slug": "tournament/newer-major" }),
    )
    .await;
    assert!(sq_res.ok);
    let sq_arr = sq_res.data.unwrap().as_array().unwrap().clone();
    assert_eq!(sq_arr.len(), 1);
    assert_eq!(
        sq_arr[0].get("stream").and_then(|s| s.get("streamName")),
        Some(&json!("capcomfighters"))
    );

    let standings_res = call_rpc(&app, "startgg:fetchStandings", json!({ "eventId": "501" })).await;
    assert!(standings_res.ok);
    assert_eq!(
        standings_res.data,
        Some(json!([
            { "placement": 1, "entrantId": "901", "entrantName": "Beast | Daigo" },
            { "placement": 2, "entrantId": "902", "entrantName": "NASR | AngryBird" }
        ]))
    );

    let reset_res = call_rpc(&app, "startgg:resetSet", json!({ "setId": "801" })).await;
    assert!(reset_res.ok);
    assert_eq!(reset_res.data, Some(json!({ "success": true })));

    let mark_res = call_rpc(&app, "startgg:markSetInProgress", json!({ "setId": "801" })).await;
    assert!(mark_res.ok);
    assert_eq!(mark_res.data, Some(json!({ "success": true })));

    let _ = std::fs::remove_dir_all(&temp_root);
}

#[tokio::test]
async fn challonge_rpc_and_oauth_lifecycle_works_end_to_end() {
    use axum::routing::{delete, put};
    use std::time::Duration;
    use url::Url;

    use scoreko_lib::challonge::api::ChallongeApiClient;

    let participants_state = Arc::new(Mutex::new(vec![
        json!({
            "id": "501",
            "attributes": {
                "display_name": "Beast | Daigo",
                "country": "Japan",
                "twitter_handle": "daigothebeast",
                "seed": 1
            }
        }),
        json!({
            "id": "502",
            "attributes": {
                "display_name": "NASR | AngryBird",
                "country": "AE",
                "seed": 2
            }
        }),
    ]));
    let last_reported_body = Arc::new(Mutex::new(Value::Null));

    let p_get = participants_state.clone();
    let p_create = participants_state.clone();
    let p_bulk = participants_state.clone();
    let p_delete = participants_state.clone();
    let reported_ref = last_reported_body.clone();

    let mock_challonge = Router::new()
        .route(
            "/oauth/challonge/client-id",
            get(|| async { Json(json!({ "clientId": "challonge_proxy_client_999" })) }),
        )
        .route(
            "/oauth/challonge/token",
            post(|Json(body): Json<Value>| async move {
                let code = body.get("code").and_then(Value::as_str).unwrap_or("");
                Json(json!({
                    "access_token": format!("v2.oauth.{}", code)
                }))
            }),
        )
        .route(
            "/v2.1/tournaments.json",
            get(|| async {
                Json(json!({
                    "data": [
                        {
                            "id": "10",
                            "attributes": {
                                "name": "Older Weekly",
                                "url": "older_weekly",
                                "start_at": 1000
                            }
                        },
                        {
                            "id": "20",
                            "attributes": {
                                "name": "SF6 Monthly",
                                "url": "https://challonge.com/tournaments/sf6_monthly",
                                "start_at": 5000
                            }
                        }
                    ]
                }))
            })
            .post(|Json(body): Json<Value>| async move {
                let name = body
                    .get("data")
                    .and_then(|d| d.get("attributes"))
                    .and_then(|a| a.get("name"))
                    .and_then(Value::as_str)
                    .unwrap_or("New Bracket");
                Json(json!({
                    "data": {
                        "id": "30",
                        "attributes": {
                            "name": name,
                            "url": "created_bracket",
                            "start_at": 9000
                        }
                    }
                }))
            }),
        )
        .route(
            "/v2.1/tournaments/sf6_monthly/participants.json",
            get(move || {
                let list = p_get.lock().clone();
                async move { Json(json!({ "data": list })) }
            })
            .post(move |Json(body): Json<Value>| {
                let p_create = p_create.clone();
                async move {
                    let name = body
                        .get("data")
                        .and_then(|d| d.get("attributes"))
                        .and_then(|a| a.get("name"))
                        .and_then(Value::as_str)
                        .unwrap_or("Player");
                    p_create.lock().push(json!({
                        "id": "503",
                        "attributes": {
                            "display_name": name,
                            "seed": 3
                        }
                    }));
                    Json(json!({ "data": { "id": "503" } }))
                }
            }),
        )
        .route(
            "/v2.1/tournaments/sf6_monthly/participants/bulk_add.json",
            post(move |Json(_body): Json<Value>| {
                let p_bulk = p_bulk.clone();
                async move {
                    p_bulk.lock().push(json!({
                        "id": "504",
                        "attributes": {
                            "display_name": "Bandits | MenaRD",
                            "seed": 4
                        }
                    }));
                    Json(json!({ "data": [] }))
                }
            }),
        )
        .route(
            "/v2.1/tournaments/sf6_monthly/participants/randomize.json",
            put(|| async { Json(json!({ "data": [] })) }),
        )
        .route(
            "/v2.1/tournaments/sf6_monthly/participants/504.json",
            delete(move || {
                let p_delete = p_delete.clone();
                async move {
                    p_delete
                        .lock()
                        .retain(|item| item.get("id").and_then(Value::as_str) != Some("504"));
                    Json(json!({}))
                }
            }),
        )
        .route(
            "/v2.1/tournaments/sf6_monthly/matches.json",
            get(|| async {
                Json(json!({
                    "data": [
                        {
                            "id": "9001",
                            "attributes": {
                                "round": 1,
                                "state": "underway",
                                "points_by_participant": [
                                    { "participant_id": "501", "scores": [1] },
                                    { "participant_id": "502", "scores": [0] }
                                ]
                            }
                        },
                        {
                            "id": "9002",
                            "attributes": {
                                "round": -1,
                                "state": "open",
                                "points_by_participant": [
                                    { "participant_id": "502", "scores": [0] },
                                    { "participant_id": "501", "scores": [0] }
                                ]
                            }
                        }
                    ]
                }))
            }),
        )
        .route(
            "/v2.1/tournaments/sf6_monthly/matches/9001.json",
            put(move |Json(body): Json<Value>| {
                let reported_ref = reported_ref.clone();
                async move {
                    *reported_ref.lock() = body;
                    Json(json!({ "data": { "id": "9001" } }))
                }
            }),
        )
        .route(
            "/v2.1/tournaments/sf6_monthly/matches/9001/change_state.json",
            put(|Json(body): Json<Value>| async move {
                let target_state = body
                    .get("data")
                    .and_then(|d| d.get("attributes"))
                    .and_then(|a| a.get("state"))
                    .and_then(Value::as_str)
                    .unwrap_or("");
                if target_state == "reopen" {
                    (
                        StatusCode::UNPROCESSABLE_ENTITY,
                        Json(json!({ "error": "Cannot reopen underway match" })),
                    )
                } else {
                    (StatusCode::OK, Json(json!({ "success": true })))
                }
            }),
        )
        .route(
            "/v2.1/tournaments/sf6_monthly/change_state.json",
            put(|Json(body): Json<Value>| async move {
                let target_state = body
                    .get("data")
                    .and_then(|d| d.get("attributes"))
                    .and_then(|a| a.get("state"))
                    .and_then(Value::as_str)
                    .unwrap_or("");
                if matches!(
                    target_state,
                    "start" | "reset" | "finalize" | "process_checkin"
                ) {
                    (StatusCode::OK, Json(json!({ "success": true })))
                } else {
                    (
                        StatusCode::UNPROCESSABLE_ENTITY,
                        Json(json!({ "error": "Unknown state" })),
                    )
                }
            }),
        );

    let mock_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mock_addr = mock_listener.local_addr().unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(mock_listener, mock_challonge).await;
    });

    let (mut state, temp_root) = create_test_state("challonge_e2e");
    let mock_base = format!("http://{}", mock_addr);
    let api_client = ChallongeApiClient::new()
        .with_endpoints(format!("{}/v2.1", mock_base), format!("{}/v1", mock_base));

    state.challonge_service = Arc::new(
        ChallongeService::new(
            state.replicants.clone(),
            state.bundle_config.clone(),
            state.token_store.clone(),
            state.challonge_oauth.clone(),
        )
        .with_api_client(api_client)
        .with_proxy_base_url(mock_base),
    );

    let app = build_router(state.clone());

    let unauth_res = call_rpc(&app, "challonge:fetchRecentTournaments", json!({})).await;
    assert!(!unauth_res.ok);
    assert_eq!(
        unauth_res.error.as_deref(),
        Some("Missing Challonge API token")
    );

    let create_sess = call_rpc(&app, "challonge:createOAuthSession", json!({})).await;
    assert!(create_sess.ok);
    let sess_data = create_sess.data.unwrap();
    let session_id = sess_data.get("sessionId").and_then(Value::as_str).unwrap();
    let auth_url = sess_data.get("authUrl").and_then(Value::as_str).unwrap();
    assert!(auth_url.starts_with("https://api.challonge.com/oauth/authorize?"));
    assert!(auth_url.contains("client_id=challonge_proxy_client_999"));
    assert!(auth_url.contains("redirect_uri=http%3A%2F%2Flocalhost%3A9090%2Fchallonge%2Fcallback"));

    let parsed_auth_url = Url::parse(auth_url).unwrap();
    let state_param = parsed_auth_url
        .query_pairs()
        .find(|(k, _)| k == "state")
        .map(|(_, v)| v.to_string())
        .unwrap();

    let cb_req = Request::builder()
        .uri(format!(
            "/challonge/callback?state={}&code=tok777",
            state_param
        ))
        .body(Body::empty())
        .unwrap();
    let cb_res = app.clone().oneshot(cb_req).await.unwrap();
    assert_eq!(cb_res.status(), StatusCode::OK);

    tokio::time::sleep(Duration::from_millis(30)).await;

    let status_res = call_rpc(
        &app,
        "challonge:getOAuthSessionStatus",
        json!({ "sessionId": session_id }),
    )
    .await;
    assert!(status_res.ok);
    assert_eq!(status_res.data, Some(json!({ "status": "completed" })));
    assert_eq!(
        state.token_store.get_token("challonge").as_deref(),
        Some("v2.oauth.tok777")
    );

    let clear_tok = call_rpc(&app, "challonge:setManualToken", json!({ "token": "" })).await;
    assert!(clear_tok.ok);
    assert_eq!(state.token_store.get_token("challonge"), None);
    assert_eq!(
        state
            .replicants
            .get("integration_auth_state")
            .and_then(|v| v.get("challonge").cloned()),
        Some(json!(false))
    );

    let set_tok = call_rpc(
        &app,
        "challonge:setManualToken",
        json!({ "token": "v2.manual.token" }),
    )
    .await;
    assert!(set_tok.ok);
    assert_eq!(
        state.token_store.get_token("challonge").as_deref(),
        Some("v2.manual.token")
    );

    let recent_res = call_rpc(&app, "challonge:fetchRecentTournaments", json!({})).await;
    assert!(recent_res.ok);
    let tournaments = recent_res.data.unwrap().as_array().unwrap().clone();
    assert_eq!(tournaments.len(), 2);
    assert_eq!(tournaments[0].get("slug"), Some(&json!("sf6_monthly")));
    assert_eq!(tournaments[1].get("slug"), Some(&json!("older_weekly")));

    let players_res = call_rpc(
        &app,
        "challonge:fetchTournamentPlayers",
        json!({ "slug": "https://challonge.com/tournaments/sf6_monthly" }),
    )
    .await;
    assert!(players_res.ok);
    let players_arr = players_res.data.unwrap().as_array().unwrap().clone();
    assert_eq!(players_arr.len(), 2);
    assert_eq!(players_arr[0].get("gamertag"), Some(&json!("Daigo")));
    assert_eq!(players_arr[0].get("team"), Some(&json!("Beast")));
    assert!(state
        .replicants
        .get("challongeParticipantsMap")
        .unwrap()
        .get("501")
        .is_some());

    let matches_res = call_rpc(
        &app,
        "challonge:fetchMatches",
        json!({ "slug": "sf6_monthly" }),
    )
    .await;
    assert!(matches_res.ok);
    let matches_arr = matches_res.data.unwrap().as_array().unwrap().clone();
    assert_eq!(matches_arr.len(), 2);
    assert_eq!(
        matches_arr[0]
            .get("player1")
            .and_then(|p| p.get("gamertag")),
        Some(&json!("Daigo"))
    );
    assert_eq!(
        matches_arr[0]
            .get("player2")
            .and_then(|p| p.get("gamertag")),
        Some(&json!("AngryBird"))
    );

    let report_res = call_rpc(
        &app,
        "challonge:reportMatch",
        json!({
            "slug": "sf6_monthly",
            "matchId": "9001",
            "winnerId": "501",
            "scoresCsv": "2-0"
        }),
    )
    .await;
    assert!(report_res.ok);
    assert_eq!(report_res.data, Some(json!({ "success": true })));
    assert_eq!(
        *last_reported_body.lock(),
        json!({
            "data": {
                "type": "Match",
                "attributes": {
                    "match": [
                        {
                            "participant_id": "501",
                            "advancing": true,
                            "score_set": "2-0"
                        }
                    ]
                }
            }
        })
    );

    let reopen_res = call_rpc(
        &app,
        "challonge:changeMatchState",
        json!({
            "slug": "sf6_monthly",
            "matchId": "9001",
            "action": "reopen"
        }),
    )
    .await;
    assert!(reopen_res.ok);

    let mark_res = call_rpc(
        &app,
        "challonge:changeMatchState",
        json!({
            "slug": "sf6_monthly",
            "matchId": "9001",
            "action": "mark_underway"
        }),
    )
    .await;
    assert!(mark_res.ok);

    let create_t_res = call_rpc(
        &app,
        "challonge:createTournament",
        json!({
            "name": "Runback Cup",
            "tournamentType": "double elimination",
            "openSignup": false
        }),
    )
    .await;
    assert!(create_t_res.ok);
    assert_eq!(
        create_t_res.data.unwrap().get("slug"),
        Some(&json!("created_bracket"))
    );

    let state_t_res = call_rpc(
        &app,
        "challonge:changeTournamentState",
        json!({
            "slug": "sf6_monthly",
            "action": "start"
        }),
    )
    .await;
    assert!(state_t_res.ok);

    let reset_t_res = call_rpc(
        &app,
        "challonge:changeTournamentState",
        json!({
            "slug": "sf6_monthly",
            "action": "reset"
        }),
    )
    .await;
    assert!(reset_t_res.ok);

    let create_p_res = call_rpc(
        &app,
        "challonge:createParticipant",
        json!({
            "slug": "sf6_monthly",
            "name": "REJECT | Tokido",
            "seed": 3
        }),
    )
    .await;
    assert!(create_p_res.ok);
    assert_eq!(create_p_res.data.unwrap().as_array().unwrap().len(), 3);

    let bulk_p_res = call_rpc(
        &app,
        "challonge:bulkCreateParticipants",
        json!({
            "slug": "sf6_monthly",
            "participants": [
                { "name": "Bandits | MenaRD", "seed": 4 }
            ]
        }),
    )
    .await;
    assert!(bulk_p_res.ok);
    assert_eq!(bulk_p_res.data.unwrap().as_array().unwrap().len(), 4);
    assert!(state
        .replicants
        .get("challongeParticipantsMap")
        .unwrap()
        .get("504")
        .is_some());

    let rand_p_res = call_rpc(
        &app,
        "challonge:randomizeParticipants",
        json!({ "slug": "sf6_monthly" }),
    )
    .await;
    assert!(rand_p_res.ok);

    let del_p_res = call_rpc(
        &app,
        "challonge:deleteParticipant",
        json!({
            "slug": "sf6_monthly",
            "participantId": "504"
        }),
    )
    .await;
    assert!(del_p_res.ok);
    assert_eq!(del_p_res.data.unwrap().as_array().unwrap().len(), 3);
    assert!(state
        .replicants
        .get("challongeParticipantsMap")
        .unwrap()
        .get("504")
        .is_none());

    let _ = std::fs::remove_dir_all(&temp_root);
}

#[tokio::test]
async fn updater_routes_and_lifecycle_work() {
    let (state, temp_root) = create_test_state("updater-routes");
    let app = build_router(state.clone());

    let req = Request::builder()
        .method("GET")
        .uri("/api/updater/state")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body_bytes = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let state_val: Value = serde_json::from_slice(&body_bytes).unwrap();
    assert_eq!(state_val["state"], "idle");

    let update = scoreko_lib::updater::UpdateInfo {
        version: "0.8.0".to_string(),
        title: "Scoreko 0.8.0".to_string(),
        release_notes: "## Major Changes\n- Auto Updater".to_string(),
        asset_name: "Scoreko-setup.exe".to_string(),
        download_url: "https://example.com/setup.exe".to_string(),
        asset_size: 12345,
    };
    state.update_service.set_available(update);

    let req = Request::builder()
        .method("GET")
        .uri("/api/updater/state")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body_bytes = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let state_val: Value = serde_json::from_slice(&body_bytes).unwrap();
    assert_eq!(state_val["state"], "available");
    assert_eq!(state_val["payload"]["version"], "0.8.0");

    let req = Request::builder()
        .method("POST")
        .uri("/api/updater/choice")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(json!({ "choice": "dismiss" }).to_string()))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    let req = Request::builder()
        .method("GET")
        .uri("/api/updater/state")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let body_bytes = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let state_val: Value = serde_json::from_slice(&body_bytes).unwrap();
    assert_eq!(state_val["state"], "idle");

    state.update_service.set_downloading(42.0, 420, 1000);
    let req = Request::builder()
        .method("POST")
        .uri("/api/updater/choice")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(json!({ "choice": "hide" }).to_string()))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    let req = Request::builder()
        .method("GET")
        .uri("/api/updater/state")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let body_bytes = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let state_val: Value = serde_json::from_slice(&body_bytes).unwrap();
    assert_eq!(state_val["state"], "downloading");

    let req = Request::builder()
        .method("POST")
        .uri("/api/updater/choice")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(json!({ "choice": "later" }).to_string()))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    let req = Request::builder()
        .method("GET")
        .uri("/api/updater/state")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let body_bytes = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let state_val: Value = serde_json::from_slice(&body_bytes).unwrap();
    assert_eq!(state_val["state"], "idle");

    state
        .update_service
        .set_changelog(scoreko_lib::updater::PendingChangelog {
            version: "0.8.0".to_string(),
            notes: "### Added\n- Built-in Updater".to_string(),
        });

    let req = Request::builder()
        .method("GET")
        .uri("/api/updater/changelog")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body_bytes = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let ch_val: Value = serde_json::from_slice(&body_bytes).unwrap();
    assert_eq!(ch_val["version"], "0.8.0");
    assert!(ch_val["html"].as_str().unwrap().contains("<h3>Added</h3>"));

    let req = Request::builder()
        .method("POST")
        .uri("/api/updater/choice")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            json!({ "choice": "close-changelog" }).to_string(),
        ))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    let req = Request::builder()
        .method("GET")
        .uri("/api/updater/mock/latest.json")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body_bytes = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let manifest: Value = serde_json::from_slice(&body_bytes).unwrap();
    assert_eq!(manifest["version"], "2.0.0");
    assert!(manifest["platforms"]["linux-x86_64"]["url"]
        .as_str()
        .unwrap()
        .contains("/api/updater/mock/download/"));
    assert!(!manifest["platforms"]["linux-x86_64"]["signature"]
        .as_str()
        .unwrap()
        .is_empty());

    let req = Request::builder()
        .method("GET")
        .uri("/api/updater/mock/download/app-mock-payload")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body_bytes = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    assert_eq!(body_bytes.as_ref(), b"test");

    let req = Request::builder()
        .method("POST")
        .uri("/api/updater/mock/trigger")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(
        state.update_service.get_state_payload()["state"],
        "available"
    );
    assert_eq!(
        state.update_service.get_state_payload()["payload"]["version"],
        "2.0.0"
    );

    let req = Request::builder()
        .method("POST")
        .uri("/api/rpc")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            json!({ "method": "updater:triggerMock", "params": {} }).to_string(),
        ))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body_bytes = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let rpc_res: Value = serde_json::from_slice(&body_bytes).unwrap();
    assert_eq!(rpc_res["ok"], true);
    assert_eq!(rpc_res["data"]["triggered"], true);

    let _ = std::fs::remove_dir_all(&temp_root);
}

#[tokio::test]
async fn origin_host_and_cors_security_guards() {
    let (mut state, temp_root) = create_test_state("cors_and_origin_security");
    let mut custom_runtime = (*state.runtime_config).clone();
    custom_runtime.server_port = "9191".to_string();
    state.runtime_config = Arc::new(custom_runtime);
    let app = build_router(state);

    let rpc_body = || json!({ "method": "getPacksStorageInfo" }).to_string();

    for (method, uri, headers_list) in [
        ("POST", "/api/rpc", vec![("origin", "https://evil.com")]),
        ("POST", "/api/rpc", vec![("origin", "null")]),
        (
            "POST",
            "/api/rpc",
            vec![("origin", "http://127.0.0.1:9090")],
        ),
        ("POST", "/api/rpc", vec![("sec-fetch-site", "cross-site")]),
        (
            "PUT",
            "/api/replicants/scoreboard",
            vec![("origin", "http://attacker.com:9191")],
        ),
        (
            "GET",
            "/api/replicants",
            vec![("host", "rebind.evil.com:9191")],
        ),
        (
            "GET",
            "/api/replicants",
            vec![("origin", "https://evil.com")],
        ),
        (
            "GET",
            "/api/replicants",
            vec![("sec-fetch-site", "cross-site")],
        ),
        ("GET", "/ws", vec![("origin", "https://evil.com")]),
        ("GET", "/ws", vec![("host", "evil.com")]),
    ] {
        let mut builder = Request::builder().method(method).uri(uri);
        for (k, v) in &headers_list {
            builder = builder.header(*k, *v);
        }
        let body = if method == "POST" {
            builder = builder.header(header::CONTENT_TYPE, "application/json");
            Body::from(rpc_body())
        } else if method == "PUT" {
            builder = builder.header(header::CONTENT_TYPE, "application/json");
            Body::from(json!({ "leftScore": 99 }).to_string())
        } else {
            Body::empty()
        };
        let res = app
            .clone()
            .oneshot(builder.body(body).unwrap())
            .await
            .unwrap();
        assert_eq!(
            res.status(),
            StatusCode::FORBIDDEN,
            "expected 403 for {method} {uri} {headers_list:?}"
        );
    }

    for allowed_origin in [
        "http://127.0.0.1:9191",
        "http://localhost:9191",
        "tauri://localhost",
    ] {
        let req = Request::builder()
            .method("POST")
            .uri("/api/rpc")
            .header(header::ORIGIN, allowed_origin)
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(rpc_body()))
            .unwrap();
        let res = app.clone().oneshot(req).await.unwrap();
        assert_eq!(res.status(), StatusCode::OK, "origin={allowed_origin}");
        assert_eq!(
            res.headers()
                .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
                .and_then(|v| v.to_str().ok()),
            Some(allowed_origin)
        );
    }

    let get_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/replicants")
                .header(header::HOST, "127.0.0.1:9191")
                .header(header::ORIGIN, "http://127.0.0.1:9191")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(get_res.status(), StatusCode::OK);
    assert_eq!(
        get_res
            .headers()
            .get(header::X_CONTENT_TYPE_OPTIONS)
            .and_then(|v| v.to_str().ok()),
        Some("nosniff")
    );
    assert_eq!(
        get_res
            .headers()
            .get(header::X_FRAME_OPTIONS)
            .and_then(|v| v.to_str().ok()),
        Some("SAMEORIGIN")
    );
    assert_eq!(
        get_res
            .headers()
            .get(header::REFERRER_POLICY)
            .and_then(|v| v.to_str().ok()),
        Some("no-referrer")
    );

    let preflight = app
        .oneshot(
            Request::builder()
                .method("OPTIONS")
                .uri("/api/rpc")
                .header(header::ORIGIN, "https://evil.com")
                .header(header::ACCESS_CONTROL_REQUEST_METHOD, "POST")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert!(preflight
        .headers()
        .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
        .is_none());

    let _ = std::fs::remove_dir_all(&temp_root);
}

#[tokio::test]
async fn spawn_server_fails_with_diagnostic_when_port_is_in_use() {
    let occupied_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let occupied_port = occupied_listener.local_addr().unwrap().port();

    let (mut state, temp_root) = create_test_state("port_in_use");
    let mut runtime_cfg = (*state.runtime_config).clone();
    runtime_cfg.server_port = occupied_port.to_string();
    state.runtime_config = Arc::new(runtime_cfg);

    let err = spawn_server(state).await.unwrap_err();
    let err_msg = format!("{:#}", err);
    assert!(
        err_msg.contains(&format!("Port {} is already in use", occupied_port)),
        "Expected port in use message, got: {}",
        err_msg
    );
    assert!(
        err_msg.contains("APP_PORT"),
        "Expected APP_PORT suggestion, got: {}",
        err_msg
    );

    let _ = std::fs::remove_dir_all(&temp_root);
}

#[tokio::test]
async fn security_hardening_redacts_secrets_and_blocks_sensitive_replicants() {
    let (mut state, temp_root) = create_test_state("security_secrets");
    state.bundle_config = Arc::new(BundleConfig {
        startgg_client_id: Some("public-startgg-id".to_string()),
        startgg_client_secret: Some("super-secret-startgg".to_string()),
        challonge_client_id: Some("public-challonge-id".to_string()),
        challonge_client_secret: Some("super-secret-challonge".to_string()),
        ..Default::default()
    });
    let serialized = serde_json::to_value(&*state.bundle_config).unwrap();
    assert_eq!(serialized["startggClientId"], "public-startgg-id");
    assert_eq!(serialized["challongeClientId"], "public-challonge-id");
    assert!(serialized.get("startggClientSecret").is_none());
    assert!(serialized.get("challongeClientSecret").is_none());

    let app = build_router(state);

    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/replicants")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let replicants_map: Value =
        serde_json::from_slice(&to_bytes(res.into_body(), usize::MAX).await.unwrap()).unwrap();
    assert!(replicants_map.get("integration_tokens").is_none());
    assert!(replicants_map.get("packsConfig").is_some());

    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/replicants/integration_tokens")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::FORBIDDEN);

    for (method, uri, body_val) in [
        (
            "PUT",
            "/api/replicants/integration_tokens",
            Body::from(json!({ "value": {} }).to_string()),
        ),
        (
            "PUT",
            "/api/replicants/packsConfig",
            Body::from(json!({ "value": { "baseUrl": "https://evil.example" } }).to_string()),
        ),
        ("POST", "/api/replicants/packsConfig/reset", Body::empty()),
    ] {
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(method)
                    .uri(uri)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(body_val)
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::FORBIDDEN);
    }

    let _ = std::fs::remove_dir_all(&temp_root);
}

#[tokio::test]
async fn challonge_fetch_players_auto_enriches_exact_startgg_matches() {
    use scoreko_lib::challonge::api::ChallongeApiClient;
    use scoreko_lib::startgg::api::StartggApiClient;

    let mock_challonge = Router::new().route(
        "/v2.1/tournaments/local_weekly/participants.json",
        get(|| async {
            Json(json!({
                "data": [
                    {
                        "id": "c-1",
                        "attributes": {
                            "display_name": "Eipols",
                            "seed": 1
                        }
                    },
                    {
                        "id": "c-2",
                        "attributes": {
                            "display_name": "CUSTOM | eipols",
                            "country": "France",
                            "seed": 2
                        }
                    },
                    {
                        "id": "c-3",
                        "attributes": {
                            "display_name": "Eipols2",
                            "seed": 3
                        }
                    },
                    {
                        "id": "c-4",
                        "attributes": {
                            "display_name": "UnknownPlayer",
                            "seed": 4
                        }
                    }
                ]
            }))
        }),
    );

    let mock_startgg = Router::new().route(
        "/gql",
        post(|Json(body): Json<Value>| async move {
            let query = body.get("query").and_then(Value::as_str).unwrap_or("");
            if query.contains("RecentTournaments") {
                return Json(json!({
                    "data": {
                        "currentUser": {
                            "tournaments": {
                                "nodes": [
                                    {
                                        "id": 77,
                                        "name": "StartGG Local",
                                        "slug": "tournament/startgg-local",
                                        "startAt": 1700000000,
                                        "endAt": 1700010000
                                    }
                                ]
                            }
                        }
                    }
                }));
            }

            if query.contains("TournamentParticipants") {
                return Json(json!({
                    "data": {
                        "tournament": {
                            "participants": {
                                "pageInfo": { "totalPages": 1 },
                                "nodes": [
                                    {
                                        "id": 9001,
                                        "gamerTag": "Eipols",
                                        "prefix": "MAD",
                                        "user": {
                                            "id": 42,
                                            "slug": "user/eipols99",
                                            "name": "Eipols Real",
                                            "location": { "country": "Spain" },
                                            "authorizations": [
                                                { "type": "TWITTER", "externalUsername": "eipols_fgc" },
                                                { "type": "TWITCH", "externalUsername": "eipols_tv" }
                                            ],
                                            "images": [
                                                { "type": "profile", "url": "https://images.start.gg/eipols.png" }
                                            ]
                                        }
                                    }
                                ]
                            }
                        }
                    }
                }));
            }

            Json(json!({ "data": {} }))
        }),
    );

    let challonge_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let challonge_addr = challonge_listener.local_addr().unwrap();
    let challonge_handle = tokio::spawn(async move {
        let _ = axum::serve(challonge_listener, mock_challonge).await;
    });

    let startgg_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let startgg_addr = startgg_listener.local_addr().unwrap();
    let startgg_handle = tokio::spawn(async move {
        let _ = axum::serve(startgg_listener, mock_startgg).await;
    });

    let (mut state, temp_root) = create_test_state("challonge_startgg_enrich_e2e");
    let challonge_base = format!("http://{}", challonge_addr);
    let challonge_api = ChallongeApiClient::new().with_endpoints(
        format!("{}/v2.1", challonge_base),
        format!("{}/v1", challonge_base),
    );
    state.challonge_service = Arc::new(
        ChallongeService::new(
            state.replicants.clone(),
            state.bundle_config.clone(),
            state.token_store.clone(),
            state.challonge_oauth.clone(),
        )
        .with_api_client(challonge_api)
        .with_proxy_base_url(challonge_base),
    );

    let startgg_api = StartggApiClient::new().with_endpoint(format!("http://{}/gql", startgg_addr));
    state.startgg_service = Arc::new(
        StartggService::new(
            state.replicants.clone(),
            state.bundle_config.clone(),
            state.token_store.clone(),
            state.startgg_oauth.clone(),
        )
        .with_api_client(startgg_api),
    );

    state
        .token_store
        .set_token("challonge", "challonge.mock.token")
        .unwrap();
    state
        .token_store
        .set_token("startgg", "startgg.mock.token")
        .unwrap();

    let app = build_router(state.clone());

    let req = Request::builder()
        .method("POST")
        .uri("/api/rpc")
        .header("content-type", "application/json")
        .body(Body::from(
            serde_json::to_vec(&json!({
                "method": "challonge:fetchTournamentPlayers",
                "params": { "slug": "local_weekly" }
            }))
            .unwrap(),
        ))
        .unwrap();
    let res = app.oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let bytes = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let rpc: RpcResponse = serde_json::from_slice(&bytes).unwrap();
    assert!(rpc.ok);

    let players = rpc.data.unwrap().as_array().unwrap().clone();
    assert_eq!(players.len(), 4);

    assert_eq!(players[0].get("gamertag"), Some(&json!("Eipols")));
    assert_eq!(
        players[0].get("avatarUrl"),
        Some(&json!("https://images.start.gg/eipols.png"))
    );
    assert_eq!(players[0].get("country"), Some(&json!("ES")));
    assert_eq!(players[0].get("team"), Some(&json!("MAD")));
    assert_eq!(players[0].get("twitter"), Some(&json!("eipols_fgc")));
    assert_eq!(players[0].get("twitch"), Some(&json!("eipols_tv")));
    assert_eq!(players[0].get("name"), Some(&json!("Eipols Real")));
    assert_eq!(players[0].get("startggId"), Some(&json!("user/eipols99")));
    assert_eq!(players[0].get("challongeId"), Some(&json!("c-1")));

    assert_eq!(players[1].get("gamertag"), Some(&json!("eipols")));
    assert_eq!(players[1].get("team"), Some(&json!("CUSTOM")));
    assert_eq!(players[1].get("country"), Some(&json!("FR")));
    assert_eq!(
        players[1].get("avatarUrl"),
        Some(&json!("https://images.start.gg/eipols.png"))
    );
    assert_eq!(players[1].get("startggId"), Some(&json!("user/eipols99")));

    assert_eq!(players[2].get("gamertag"), Some(&json!("Eipols2")));
    assert_eq!(players[2].get("avatarUrl"), Some(&json!("")));
    assert_eq!(players[2].get("country"), Some(&json!("")));
    assert_eq!(players[2].get("startggId"), None);

    assert_eq!(players[3].get("gamertag"), Some(&json!("UnknownPlayer")));
    assert_eq!(players[3].get("avatarUrl"), Some(&json!("")));
    assert_eq!(players[3].get("startggId"), None);

    challonge_handle.abort();
    startgg_handle.abort();
    let _ = std::fs::remove_dir_all(&temp_root);
}

#[tokio::test]
async fn startgg_oauth_clears_request_cache_and_keeps_token_on_save_error() {
    use scoreko_lib::startgg::api::StartggApiClient;
    use scoreko_lib::startgg::service::StartggService;
    use std::time::Duration;
    use url::Url;

    let mock_startgg = Router::new()
        .route(
            "/oauth/startgg/client-id",
            get(|| async { Json(json!({ "clientId": "proxy_client_123" })) }),
        )
        .route(
            "/oauth/startgg/token",
            post(|Json(body): Json<Value>| async move {
                let code = body.get("code").and_then(Value::as_str).unwrap_or("");
                Json(json!({ "access_token": format!("tok_{}", code) }))
            }),
        )
        .route(
            "/gql/alpha",
            post(
                |headers: axum::http::HeaderMap, Json(_body): Json<Value>| async move {
                    let auth = headers
                        .get(axum::http::header::AUTHORIZATION)
                        .and_then(|v| v.to_str().ok())
                        .unwrap_or("");
                    let slug = if auth.contains("tok_account_b") {
                        "tournament/account-b"
                    } else {
                        "tournament/account-a"
                    };
                    Json(json!({
                        "data": {
                            "currentUser": {
                                "tournaments": {
                                    "nodes": [
                                        {
                                            "id": 1,
                                            "name": slug,
                                            "slug": slug,
                                            "startAt": 1700000000,
                                            "endAt": 1700003600
                                        }
                                    ]
                                }
                            }
                        }
                    }))
                },
            ),
        );

    let mock_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mock_addr = mock_listener.local_addr().unwrap();
    let mock_handle = tokio::spawn(async move {
        let _ = axum::serve(mock_listener, mock_startgg).await;
    });
    let mock_base = format!("http://{}", mock_addr);

    // 1) Switching start.gg accounts via OAuth clears the startgg: request cache
    let (mut state, temp_root) = create_test_state("startgg_oauth_cache");
    let api_client = StartggApiClient::new()
        .with_endpoint(format!("{}/gql/alpha", mock_base))
        .with_backoff_scale(0.01);
    state.startgg_service = Arc::new(
        StartggService::new(
            state.replicants.clone(),
            state.bundle_config.clone(),
            state.token_store.clone(),
            state.startgg_oauth.clone(),
        )
        .with_api_client(api_client)
        .with_proxy_base_url(mock_base.clone()),
    );
    let app = build_router(state.clone());

    let complete_oauth = |app: Router, code: String| async move {
        let create_sess = call_rpc(&app, "startgg:createOAuthSession", json!({})).await;
        assert!(create_sess.ok);
        let sess_data = create_sess.data.unwrap();
        let session_id = sess_data
            .get("sessionId")
            .and_then(Value::as_str)
            .unwrap()
            .to_string();
        let auth_url = sess_data.get("authUrl").and_then(Value::as_str).unwrap();
        let state_param = Url::parse(auth_url)
            .unwrap()
            .query_pairs()
            .find(|(k, _)| k == "state")
            .map(|(_, v)| v.to_string())
            .unwrap();

        let cb_req = Request::builder()
            .uri(format!(
                "/startgg/callback?state={}&code={}",
                state_param, code
            ))
            .body(Body::empty())
            .unwrap();
        let cb_res = app.clone().oneshot(cb_req).await.unwrap();
        assert_eq!(cb_res.status(), StatusCode::OK);
        tokio::time::sleep(Duration::from_millis(30)).await;
        session_id
    };

    let sess_a = complete_oauth(app.clone(), "account_a".to_string()).await;
    let status_a = call_rpc(
        &app,
        "startgg:getOAuthSessionStatus",
        json!({ "sessionId": sess_a }),
    )
    .await;
    assert!(status_a.ok);
    assert_eq!(
        status_a.data.as_ref().and_then(|d| d.get("status")),
        Some(&json!("completed"))
    );

    let tourneys_a = call_rpc(&app, "startgg:fetchRecentTournaments", json!({})).await;
    assert!(tourneys_a.ok);
    assert_eq!(
        tourneys_a.data.unwrap()[0].get("slug"),
        Some(&json!("tournament/account-a"))
    );

    let sess_b = complete_oauth(app.clone(), "account_b".to_string()).await;
    let status_b = call_rpc(
        &app,
        "startgg:getOAuthSessionStatus",
        json!({ "sessionId": sess_b }),
    )
    .await;
    assert!(status_b.ok);
    assert_eq!(
        status_b.data.as_ref().and_then(|d| d.get("status")),
        Some(&json!("completed"))
    );

    let tourneys_b = call_rpc(&app, "startgg:fetchRecentTournaments", json!({})).await;
    assert!(tourneys_b.ok);
    assert_eq!(
        tourneys_b.data.unwrap()[0].get("slug"),
        Some(&json!("tournament/account-b"))
    );

    // 2) If TokenStore::set_token fails, the token stays in the OAuth session and retries don't falsely succeed
    let (mut fail_state, fail_root) = create_test_state("startgg_oauth_save_fail");
    let key_path = fail_state.paths.encryption_key_path.clone();
    std::fs::create_dir_all(key_path.parent().unwrap()).unwrap();
    std::fs::write(&key_path, "corrupt-not-hex").unwrap();

    let fail_api = StartggApiClient::new()
        .with_endpoint(format!("{}/gql/alpha", mock_base))
        .with_backoff_scale(0.01);
    fail_state.startgg_service = Arc::new(
        StartggService::new(
            fail_state.replicants.clone(),
            fail_state.bundle_config.clone(),
            fail_state.token_store.clone(),
            fail_state.startgg_oauth.clone(),
        )
        .with_api_client(fail_api)
        .with_proxy_base_url(mock_base),
    );
    let fail_app = build_router(fail_state.clone());

    let sess_fail = complete_oauth(fail_app.clone(), "retry_me".to_string()).await;
    let first_poll = call_rpc(
        &fail_app,
        "startgg:getOAuthSessionStatus",
        json!({ "sessionId": sess_fail }),
    )
    .await;
    assert!(!first_poll.ok);
    assert!(fail_state.token_store.get_token("startgg").is_none());

    let second_poll = call_rpc(
        &fail_app,
        "startgg:getOAuthSessionStatus",
        json!({ "sessionId": sess_fail }),
    )
    .await;
    assert!(!second_poll.ok);
    assert!(fail_state.token_store.get_token("startgg").is_none());

    // once the key file issue is resolved, polling again saves the retained token
    std::fs::remove_file(&key_path).unwrap();
    let third_poll = call_rpc(
        &fail_app,
        "startgg:getOAuthSessionStatus",
        json!({ "sessionId": sess_fail }),
    )
    .await;
    assert!(third_poll.ok);
    assert_eq!(
        third_poll.data.as_ref().and_then(|d| d.get("status")),
        Some(&json!("completed"))
    );
    assert_eq!(
        fail_state.token_store.get_token("startgg").as_deref(),
        Some("tok_retry_me")
    );

    mock_handle.abort();
    let _ = std::fs::remove_dir_all(&temp_root);
    let _ = std::fs::remove_dir_all(&fail_root);
}

#[tokio::test]
async fn ws_sync_blocks_sensitive_replicants_broadcasts_updates_and_handles_ping_pong() {
    use futures_util::{SinkExt, StreamExt};
    use std::time::Duration;
    use tokio_tungstenite::connect_async;
    use tokio_tungstenite::tungstenite::Message;

    let (state, temp_root) = create_test_state("ws_sync");
    state
        .token_store
        .set_token("startgg", "super_secret_token")
        .unwrap();

    let addr = spawn_server(state.clone()).await.unwrap();
    let ws_url = format!("ws://{}/ws", addr);

    let (mut ws1, _) = connect_async(&ws_url).await.unwrap();
    let (mut ws2, _) = connect_async(&ws_url).await.unwrap();

    async fn next_json(
        ws: &mut tokio_tungstenite::WebSocketStream<
            tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>,
        >,
    ) -> Value {
        let msg = tokio::time::timeout(Duration::from_secs(3), ws.next())
            .await
            .expect("timed out waiting for WS message")
            .expect("WS stream ended")
            .expect("WS frame error");
        match msg {
            Message::Text(text) => serde_json::from_str::<Value>(text.as_str()).unwrap(),
            other => panic!("expected text frame, got {:?}", other),
        }
    }

    let init1 = next_json(&mut ws1).await;
    let init2 = next_json(&mut ws2).await;
    for init in [&init1, &init2] {
        assert_eq!(init.get("type"), Some(&json!("init")));
        let reps = init.get("replicants").and_then(Value::as_object).unwrap();
        assert!(reps.contains_key("scoreboard"));
        assert!(!reps.contains_key("integration_tokens"));
    }

    ws1.send(Message::Text(
        json!({ "type": "replicant:get", "name": "integration_tokens" })
            .to_string()
            .into(),
    ))
    .await
    .unwrap();
    let get_err = next_json(&mut ws1).await;
    assert_eq!(get_err.get("type"), Some(&json!("error")));
    assert_eq!(
        get_err.get("error"),
        Some(&json!("Forbidden: Replicant access denied"))
    );

    ws1.send(Message::Text(
        json!({ "type": "replicant:set", "name": "packsConfig", "value": {} })
            .to_string()
            .into(),
    ))
    .await
    .unwrap();
    let set_err = next_json(&mut ws1).await;
    assert_eq!(set_err.get("type"), Some(&json!("error")));
    assert_eq!(
        set_err.get("error"),
        Some(&json!("Forbidden: Replicant cannot be modified externally"))
    );

    ws1.send(Message::Text(
        json!({ "type": "replicant:reset", "name": "integration_tokens" })
            .to_string()
            .into(),
    ))
    .await
    .unwrap();
    let reset_err = next_json(&mut ws1).await;
    assert_eq!(reset_err.get("type"), Some(&json!("error")));
    assert_eq!(
        reset_err.get("error"),
        Some(&json!("Forbidden: Replicant cannot be modified externally"))
    );

    let mut scoreboard = state.replicants.get("scoreboard").unwrap();
    scoreboard
        .as_object_mut()
        .unwrap()
        .insert("leftScore".to_string(), json!(3));
    ws1.send(Message::Text(
        json!({ "type": "replicant:set", "name": "scoreboard", "value": scoreboard })
            .to_string()
            .into(),
    ))
    .await
    .unwrap();

    let update_on_ws2 = next_json(&mut ws2).await;
    assert_eq!(update_on_ws2.get("type"), Some(&json!("replicant:update")));
    assert_eq!(update_on_ws2.get("name"), Some(&json!("scoreboard")));
    assert_eq!(
        update_on_ws2.get("value").and_then(|v| v.get("leftScore")),
        Some(&json!(3))
    );
    assert_eq!(
        state.replicants.get("scoreboard").unwrap().get("leftScore"),
        Some(&json!(3))
    );

    // drain ws1's own broadcast before checking ping/pong
    let _ = next_json(&mut ws1).await;

    ws1.send(Message::Text(json!({ "type": "ping" }).to_string().into()))
        .await
        .unwrap();
    let pong_json = next_json(&mut ws1).await;
    assert_eq!(pong_json, json!({ "type": "pong" }));

    ws1.send(Message::Ping(b"hb".to_vec().into()))
        .await
        .unwrap();
    let pong_frame = tokio::time::timeout(Duration::from_secs(3), ws1.next())
        .await
        .expect("timed out waiting for WS pong frame")
        .expect("WS stream ended")
        .expect("WS frame error");
    assert_eq!(pong_frame, Message::Pong(b"hb".to_vec().into()));

    let _ = ws1.close(None).await;
    let _ = ws2.close(None).await;
    let _ = std::fs::remove_dir_all(&temp_root);
}
