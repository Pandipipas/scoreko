use std::path::{Component, Path};

use axum::extract::{Path as AxumPath, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use percent_encoding::percent_decode_str;

use crate::packs::validation::validate_pack_id_in_dir;
use crate::paths::resolve_path;
use crate::AppState;

pub const DEFAULT_SILHOUETTE_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="256" height="256" viewBox="0 0 24 24" fill="#666666"><path d="M12 12c2.21 0 4-1.79 4-4s-1.79-4-4-4-4 1.79-4 4 1.79 4 4 4zm0 2c-2.67 0-8 1.34-8 4v2h16v-2c0-2.66-5.33-4-8-4z"/></svg>"##;

fn mime_type_for_extension(path: &Path) -> Option<&'static str> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "webp" => Some("image/webp"),
        "avif" => Some("image/avif"),
        "json" => Some("application/json"),
        _ => None,
    }
}

pub async fn serve_pack_asset_handler(
    AxumPath(raw_path): AxumPath<String>,
    State(state): State<AppState>,
) -> Response {
    serve_pack_asset(&state.paths.packs_dir, &raw_path).await
}

pub async fn serve_pack_asset(packs_dir: &Path, raw_path: &str) -> Response {
    if raw_path.contains('\0') {
        return StatusCode::FORBIDDEN.into_response();
    }

    let decoded = match percent_decode_str(raw_path).decode_utf8() {
        Ok(s) => s.into_owned(),
        Err(_) => return StatusCode::FORBIDDEN.into_response(),
    };

    if decoded.contains('\0') {
        return StatusCode::FORBIDDEN.into_response();
    }

    let normalized_slashes = decoded.replace('\\', "/");
    let trimmed = normalized_slashes.trim_start_matches('/');
    if trimmed.is_empty() {
        return StatusCode::NOT_FOUND.into_response();
    }

    let rel_path = Path::new(trimmed);
    if rel_path.is_absolute()
        || rel_path.components().any(|c| {
            matches!(
                c,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        })
    {
        return StatusCode::FORBIDDEN.into_response();
    }

    let resolved_packs_dir = resolve_path(packs_dir);
    let target_file = resolve_path(&resolved_packs_dir.join(rel_path));

    if !target_file.starts_with(&resolved_packs_dir) || target_file == resolved_packs_dir {
        return StatusCode::FORBIDDEN.into_response();
    }

    let mime_type = mime_type_for_extension(&target_file);

    if let Ok(meta) = tokio::fs::metadata(&target_file).await {
        if meta.is_file() {
            let Some(mime) = mime_type else {
                return StatusCode::NOT_FOUND.into_response();
            };

            if let Ok(bytes) = tokio::fs::read(&target_file).await {
                return (
                    StatusCode::OK,
                    [
                        (header::CONTENT_TYPE, HeaderValue::from_static(mime)),
                        (
                            header::X_CONTENT_TYPE_OPTIONS,
                            HeaderValue::from_static("nosniff"),
                        ),
                        (
                            header::CACHE_CONTROL,
                            HeaderValue::from_static("public, max-age=86400, immutable"),
                        ),
                    ],
                    bytes,
                )
                    .into_response();
            }
        }
    }

    if let Some(mime) = mime_type {
        if mime.starts_with("image/") {
            let pack_id = trimmed.split('/').find(|part| !part.is_empty());
            if let Some(pack_id) = pack_id {
                if validate_pack_id_in_dir(pack_id, &resolved_packs_dir) {
                    let pack_hero = resolved_packs_dir.join(pack_id).join("hero.webp");
                    if let Ok(meta) = tokio::fs::metadata(&pack_hero).await {
                        if meta.is_file() {
                            if let Ok(hero_bytes) = tokio::fs::read(&pack_hero).await {
                                return (
                                    StatusCode::OK,
                                    [
                                        (
                                            header::CONTENT_TYPE,
                                            HeaderValue::from_static("image/webp"),
                                        ),
                                        (
                                            header::CACHE_CONTROL,
                                            HeaderValue::from_static("public, max-age=3600"),
                                        ),
                                    ],
                                    hero_bytes,
                                )
                                    .into_response();
                            }
                        }
                    }

                    let pack_logo = resolved_packs_dir.join(pack_id).join("logo.webp");
                    if let Ok(meta) = tokio::fs::metadata(&pack_logo).await {
                        if meta.is_file() {
                            if let Ok(logo_bytes) = tokio::fs::read(&pack_logo).await {
                                return (
                                    StatusCode::OK,
                                    [
                                        (
                                            header::CONTENT_TYPE,
                                            HeaderValue::from_static("image/webp"),
                                        ),
                                        (
                                            header::CACHE_CONTROL,
                                            HeaderValue::from_static("public, max-age=3600"),
                                        ),
                                    ],
                                    logo_bytes,
                                )
                                    .into_response();
                            }
                        }
                    }
                }
            }

            return (
                StatusCode::OK,
                [
                    (
                        header::CONTENT_TYPE,
                        HeaderValue::from_static("image/svg+xml"),
                    ),
                    (
                        header::CACHE_CONTROL,
                        HeaderValue::from_static("public, max-age=3600"),
                    ),
                ],
                DEFAULT_SILHOUETTE_SVG,
            )
                .into_response();
        }
    }

    StatusCode::NOT_FOUND.into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::to_bytes;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn create_temp_packs_dir(test_name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "scoreko-packs-server-test-{}-{}-{}",
            test_name,
            std::process::id(),
            nanos
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[tokio::test]
    async fn serves_existing_image_and_cascades_fallbacks_hero_logo_svg() {
        let packs_dir = create_temp_packs_dir("fallback_cascade");
        let sf6_chars = packs_dir.join("sf6").join("characters");
        std::fs::create_dir_all(&sf6_chars).unwrap();

        std::fs::write(sf6_chars.join("ryu.webp"), b"ryu-webp-data").unwrap();
        std::fs::write(packs_dir.join("sf6").join("hero.webp"), b"sf6-hero-data").unwrap();
        std::fs::write(packs_dir.join("sf6").join("logo.webp"), b"sf6-logo-data").unwrap();

        let res = serve_pack_asset(&packs_dir, "sf6/characters/ryu.webp").await;
        assert_eq!(res.status(), StatusCode::OK);
        assert_eq!(
            res.headers().get(header::CONTENT_TYPE).unwrap(),
            "image/webp"
        );
        assert_eq!(
            res.headers().get(header::X_CONTENT_TYPE_OPTIONS).unwrap(),
            "nosniff"
        );
        assert_eq!(
            res.headers().get(header::CACHE_CONTROL).unwrap(),
            "public, max-age=86400, immutable"
        );
        let body = to_bytes(res.into_body(), usize::MAX).await.unwrap();
        assert_eq!(&body[..], b"ryu-webp-data");

        let res_hero = serve_pack_asset(&packs_dir, "sf6/characters/ken.webp").await;
        assert_eq!(res_hero.status(), StatusCode::OK);
        assert_eq!(
            res_hero.headers().get(header::CONTENT_TYPE).unwrap(),
            "image/webp"
        );
        assert_eq!(
            res_hero.headers().get(header::CACHE_CONTROL).unwrap(),
            "public, max-age=3600"
        );
        let hero_body = to_bytes(res_hero.into_body(), usize::MAX).await.unwrap();
        assert_eq!(&hero_body[..], b"sf6-hero-data");

        std::fs::remove_file(packs_dir.join("sf6").join("hero.webp")).unwrap();
        let res_logo = serve_pack_asset(&packs_dir, "sf6/characters/ken.webp").await;
        assert_eq!(res_logo.status(), StatusCode::OK);
        assert_eq!(
            res_logo.headers().get(header::CONTENT_TYPE).unwrap(),
            "image/webp"
        );
        let logo_body = to_bytes(res_logo.into_body(), usize::MAX).await.unwrap();
        assert_eq!(&logo_body[..], b"sf6-logo-data");

        std::fs::remove_file(packs_dir.join("sf6").join("logo.webp")).unwrap();
        let res_svg = serve_pack_asset(&packs_dir, "sf6/characters/ken.webp").await;
        assert_eq!(res_svg.status(), StatusCode::OK);
        assert_eq!(
            res_svg.headers().get(header::CONTENT_TYPE).unwrap(),
            "image/svg+xml"
        );
        let svg_body = to_bytes(res_svg.into_body(), usize::MAX).await.unwrap();
        assert_eq!(
            std::str::from_utf8(&svg_body).unwrap(),
            DEFAULT_SILHOUETTE_SVG
        );

        let res_404 = serve_pack_asset(&packs_dir, "sf6/manifest.json").await;
        assert_eq!(res_404.status(), StatusCode::NOT_FOUND);

        let res_403 = serve_pack_asset(&packs_dir, "../secret.webp").await;
        assert_eq!(res_403.status(), StatusCode::FORBIDDEN);

        let res_403_encoded = serve_pack_asset(&packs_dir, "sf6/%2e%2e/%2e%2e/secret.webp").await;
        assert_eq!(res_403_encoded.status(), StatusCode::FORBIDDEN);

        let _ = std::fs::remove_dir_all(&packs_dir);
    }
}
