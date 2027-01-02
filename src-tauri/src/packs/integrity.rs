use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use tracing::warn;

use crate::packs::validation::{validate_character_slug, validate_pack_id_in_dir};
use crate::packs::{sha256_hex, PackCharacter, PackIntegrityReport, PackManifest};

fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn dir_size_bytes_sync(dir: &Path) -> u64 {
    if std::fs::metadata(dir).is_err() {
        return 0;
    }

    let mut total: u64 = 0;
    let mut stack: Vec<PathBuf> = vec![dir.to_path_buf()];

    while let Some(current) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&current) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            if meta.is_dir() {
                stack.push(entry.path());
            } else if meta.is_file() {
                total = total.saturating_add(meta.len());
            }
        }
    }

    total
}

pub async fn dir_size_bytes(dir: &Path) -> u64 {
    let dir = dir.to_path_buf();
    tokio::task::spawn_blocking(move || dir_size_bytes_sync(&dir))
        .await
        .unwrap_or(0)
}

fn inspect_roster_entries(
    entries: &[PackCharacter],
    entries_dir: &Path,
    rel_prefix: &str,
    slug_label: &str,
    missing_files: &mut Vec<String>,
    corrupted_files: &mut Vec<String>,
) {
    for character in entries {
        if !validate_character_slug(&character.slug) {
            corrupted_files.push(format!("invalid {} slug: {}", slug_label, character.slug));
            continue;
        }
        let main_rel = format!("{}/{}.webp", rel_prefix, character.slug);
        let thumb_rel = format!("{}/{}-thumb.webp", rel_prefix, character.slug);
        let char_path = entries_dir.join(format!("{}.webp", character.slug));
        let thumb_path = entries_dir.join(format!("{}-thumb.webp", character.slug));

        let mut char_has_issue = false;
        let mut main_size: u64 = 0;
        let mut thumb_size: Option<u64> = None;

        match std::fs::metadata(&char_path) {
            Ok(meta) => {
                main_size = meta.len();
                if let Some(ref expected_sha) = character.sha256 {
                    if !expected_sha.is_empty() {
                        match std::fs::read(&char_path) {
                            Ok(bytes) => {
                                main_size = bytes.len() as u64;
                                let actual_sha = sha256_hex(&bytes);
                                if !actual_sha.eq_ignore_ascii_case(expected_sha) {
                                    corrupted_files.push(main_rel.clone());
                                    char_has_issue = true;
                                }
                            }
                            Err(_) => {
                                corrupted_files.push(main_rel.clone());
                                char_has_issue = true;
                            }
                        }
                    }
                }
            }
            Err(_) => {
                missing_files.push(main_rel.clone());
                char_has_issue = true;
            }
        }

        if let Some(ref expected_thumb_sha) = character.thumb_sha256 {
            if !expected_thumb_sha.is_empty() {
                match std::fs::metadata(&thumb_path) {
                    Ok(_) => match std::fs::read(&thumb_path) {
                        Ok(thumb_bytes) => {
                            thumb_size = Some(thumb_bytes.len() as u64);
                            let actual_thumb_sha = sha256_hex(&thumb_bytes);
                            if !actual_thumb_sha.eq_ignore_ascii_case(expected_thumb_sha) {
                                corrupted_files.push(thumb_rel.clone());
                                char_has_issue = true;
                            }
                        }
                        Err(_) => {
                            corrupted_files.push(thumb_rel.clone());
                            char_has_issue = true;
                        }
                    },
                    Err(_) => {
                        missing_files.push(thumb_rel.clone());
                        char_has_issue = true;
                    }
                }
            }
        }

        if !char_has_issue && character.size_bytes > 0 {
            let thumb_size_bytes = thumb_size
                .unwrap_or_else(|| std::fs::metadata(&thumb_path).map(|m| m.len()).unwrap_or(0));
            let total_size = main_size + thumb_size_bytes;

            if total_size != character.size_bytes {
                corrupted_files.push(format!("{} (size mismatch)", main_rel));
            }
        }
    }
}

fn invalid_report(
    pack_id: &str,
    missing_files: Vec<String>,
    corrupted_files: Vec<String>,
    disk_size_bytes: u64,
    checked_at_ms: u64,
) -> PackIntegrityReport {
    PackIntegrityReport {
        pack_id: pack_id.to_string(),
        valid: false,
        manifest_valid: false,
        checked_characters: 0,
        checked_assists: 0,
        missing_files,
        corrupted_files,
        disk_size_bytes,
        checked_at_ms,
    }
}

fn inspect_pack_sync(packs_dir: &Path, pack_id: &str) -> PackIntegrityReport {
    let checked_at_ms = now_epoch_ms();

    if !validate_pack_id_in_dir(pack_id, packs_dir) {
        warn!("Integrity check failed: invalid packId '{}'", pack_id);
        return invalid_report(
            pack_id,
            Vec::new(),
            vec!["invalid packId".to_string()],
            0,
            checked_at_ms,
        );
    }

    let pack_dir = packs_dir.join(pack_id);
    let disk_size_bytes = dir_size_bytes_sync(&pack_dir);
    let manifest_path = pack_dir.join("manifest.json");

    if std::fs::metadata(&manifest_path).is_err() {
        return invalid_report(
            pack_id,
            vec!["manifest.json".to_string()],
            Vec::new(),
            disk_size_bytes,
            checked_at_ms,
        );
    }

    let raw_manifest = match std::fs::read_to_string(&manifest_path) {
        Ok(raw) => raw,
        Err(_) => {
            return invalid_report(
                pack_id,
                Vec::new(),
                vec!["manifest.json".to_string()],
                disk_size_bytes,
                checked_at_ms,
            );
        }
    };

    let manifest: PackManifest = match serde_json::from_str(&raw_manifest) {
        Ok(m) => m,
        Err(_) => {
            return invalid_report(
                pack_id,
                Vec::new(),
                vec!["manifest.json".to_string()],
                disk_size_bytes,
                checked_at_ms,
            );
        }
    };

    let chars_dir = pack_dir.join("characters");
    let assists_dir = pack_dir.join("assists");
    let mut missing_files = Vec::new();
    let mut corrupted_files = Vec::new();

    inspect_roster_entries(
        &manifest.characters,
        &chars_dir,
        "characters",
        "character",
        &mut missing_files,
        &mut corrupted_files,
    );
    inspect_roster_entries(
        &manifest.assists,
        &assists_dir,
        "assists",
        "assist",
        &mut missing_files,
        &mut corrupted_files,
    );

    let valid = missing_files.is_empty() && corrupted_files.is_empty();

    PackIntegrityReport {
        pack_id: pack_id.to_string(),
        valid,
        manifest_valid: true,
        checked_characters: manifest.characters.len(),
        checked_assists: manifest.assists.len(),
        missing_files,
        corrupted_files,
        disk_size_bytes,
        checked_at_ms,
    }
}

pub async fn inspect_pack(packs_dir: &Path, pack_id: &str) -> PackIntegrityReport {
    let packs_dir = packs_dir.to_path_buf();
    let pack_id_owned = pack_id.to_string();
    let fallback_pack_id = pack_id_owned.clone();
    tokio::task::spawn_blocking(move || inspect_pack_sync(&packs_dir, &pack_id_owned))
        .await
        .unwrap_or_else(|_| {
            invalid_report(
                &fallback_pack_id,
                Vec::new(),
                vec!["integrity check task failed".to_string()],
                0,
                now_epoch_ms(),
            )
        })
}

pub async fn verify_pack(packs_dir: &Path, pack_id: &str) -> bool {
    let report = inspect_pack(packs_dir, pack_id).await;
    if !report.valid {
        warn!(
            "Integrity check failed for '{}': missing={:?}, corrupted={:?}",
            pack_id, report.missing_files, report.corrupted_files
        );
    }
    report.valid
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::packs::{PackCharacter, PackPalette};
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn create_temp_packs_dir(test_name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "scoreko-pack-integrity-test-{}-{}-{}",
            test_name,
            std::process::id(),
            nanos
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[tokio::test]
    async fn verifies_valid_pack_and_detects_tampering_or_missing_files() {
        let packs_dir = create_temp_packs_dir("integrity");
        let pack_dir = packs_dir.join("sf6");
        let chars_dir = pack_dir.join("characters");
        std::fs::create_dir_all(&chars_dir).unwrap();

        let ryu_bytes = b"webp-main-image-bytes";
        let ryu_thumb_bytes = b"webp-thumb-bytes";
        std::fs::write(chars_dir.join("ryu.webp"), ryu_bytes).unwrap();
        std::fs::write(chars_dir.join("ryu-thumb.webp"), ryu_thumb_bytes).unwrap();

        let manifest = PackManifest {
            id: "sf6".to_string(),
            name: "Street Fighter 6".to_string(),
            game_version: "1.0.0".to_string(),
            palette: PackPalette {
                start: "#111111".to_string(),
                end: "#222222".to_string(),
            },
            format: None,
            assist_label: None,
            default_pair: None,
            characters: vec![PackCharacter {
                name: "Ryu".to_string(),
                slug: "ryu".to_string(),
                dlc: Some(false),
                size_bytes: (ryu_bytes.len() + ryu_thumb_bytes.len()) as u64,
                sha256: Some(sha256_hex(ryu_bytes)),
                thumb_sha256: Some(sha256_hex(ryu_thumb_bytes)),
            }],
            assists: vec![],
        };

        std::fs::write(
            pack_dir.join("manifest.json"),
            serde_json::to_string_pretty(&manifest).unwrap(),
        )
        .unwrap();

        assert!(verify_pack(&packs_dir, "sf6").await);

        std::fs::write(chars_dir.join("ryu.webp"), b"webp-main-image-tampr").unwrap();
        assert!(!verify_pack(&packs_dir, "sf6").await);

        std::fs::write(chars_dir.join("ryu.webp"), ryu_bytes).unwrap();
        let mut wrong_size_manifest = manifest.clone();
        wrong_size_manifest.characters[0].size_bytes += 10;
        std::fs::write(
            pack_dir.join("manifest.json"),
            serde_json::to_string_pretty(&wrong_size_manifest).unwrap(),
        )
        .unwrap();
        assert!(!verify_pack(&packs_dir, "sf6").await);

        assert!(!verify_pack(&packs_dir, "../sf6").await);

        let _ = std::fs::remove_dir_all(&packs_dir);
    }

    #[tokio::test]
    async fn inspect_pack_integrity_reports_missing_and_corrupted_files_and_disk_size() {
        let packs_dir = create_temp_packs_dir("detailed-report");
        let pack_dir = packs_dir.join("tekken8");
        let chars_dir = pack_dir.join("characters");
        std::fs::create_dir_all(&chars_dir).unwrap();

        let jin_bytes = b"jin-valid-image-bytes";
        let jin_thumb = b"jin-thumb";
        let kazuya_bytes = b"kazuya-valid-image";
        std::fs::write(chars_dir.join("jin.webp"), jin_bytes).unwrap();
        std::fs::write(chars_dir.join("jin-thumb.webp"), jin_thumb).unwrap();
        // kazuya is corrupted on purpose, reina is missing
        std::fs::write(chars_dir.join("kazuya.webp"), b"kazuya-tampered!!!").unwrap();

        let manifest = PackManifest {
            id: "tekken8".to_string(),
            name: "Tekken 8".to_string(),
            game_version: "2.0.0".to_string(),
            palette: PackPalette {
                start: "#111111".to_string(),
                end: "#222222".to_string(),
            },
            format: None,
            assist_label: None,
            default_pair: None,
            characters: vec![
                PackCharacter {
                    name: "Jin".to_string(),
                    slug: "jin".to_string(),
                    dlc: Some(false),
                    size_bytes: (jin_bytes.len() + jin_thumb.len()) as u64,
                    sha256: Some(sha256_hex(jin_bytes)),
                    thumb_sha256: Some(sha256_hex(jin_thumb)),
                },
                PackCharacter {
                    name: "Kazuya".to_string(),
                    slug: "kazuya".to_string(),
                    dlc: Some(false),
                    size_bytes: kazuya_bytes.len() as u64,
                    sha256: Some(sha256_hex(kazuya_bytes)),
                    thumb_sha256: None,
                },
                PackCharacter {
                    name: "Reina".to_string(),
                    slug: "reina".to_string(),
                    dlc: Some(true),
                    size_bytes: 123,
                    sha256: Some(sha256_hex(b"reina")),
                    thumb_sha256: None,
                },
            ],
            assists: vec![],
        };

        std::fs::write(
            pack_dir.join("manifest.json"),
            serde_json::to_string_pretty(&manifest).unwrap(),
        )
        .unwrap();

        let report = inspect_pack(&packs_dir, "tekken8").await;
        assert!(!report.valid);
        assert!(report.manifest_valid);
        assert_eq!(report.checked_characters, 3);
        assert_eq!(report.missing_files, vec!["characters/reina.webp"]);
        assert_eq!(report.corrupted_files, vec!["characters/kazuya.webp"]);
        assert!(report.disk_size_bytes > (jin_bytes.len() + jin_thumb.len()) as u64);

        let _ = std::fs::remove_dir_all(&packs_dir);
    }

    #[tokio::test]
    async fn rejects_path_traversal_character_slug_in_manifest() {
        let packs_dir = create_temp_packs_dir("slug-traversal");
        let pack_dir = packs_dir.join("sf6");
        std::fs::create_dir_all(pack_dir.join("characters")).unwrap();

        let manifest = PackManifest {
            id: "sf6".to_string(),
            name: "Street Fighter 6".to_string(),
            game_version: "1.0.0".to_string(),
            palette: PackPalette {
                start: "#111111".to_string(),
                end: "#222222".to_string(),
            },
            format: None,
            assist_label: None,
            default_pair: None,
            characters: vec![PackCharacter {
                name: "Evil".to_string(),
                slug: "../evil".to_string(),
                dlc: Some(false),
                size_bytes: 0,
                sha256: None,
                thumb_sha256: None,
            }],
            assists: vec![],
        };
        std::fs::write(
            pack_dir.join("manifest.json"),
            serde_json::to_string_pretty(&manifest).unwrap(),
        )
        .unwrap();

        let report = inspect_pack(&packs_dir, "sf6").await;
        assert!(!report.valid);
        assert!(report
            .corrupted_files
            .iter()
            .any(|entry| entry.contains("../evil")));

        let _ = std::fs::remove_dir_all(&packs_dir);
    }

    #[tokio::test]
    async fn verifies_assists_separately_even_when_slugs_match_playable_characters() {
        let packs_dir = create_temp_packs_dir("assists-integrity");
        let pack_dir = packs_dir.join("mk1");
        let chars_dir = pack_dir.join("characters");
        let assists_dir = pack_dir.join("assists");
        std::fs::create_dir_all(&chars_dir).unwrap();
        std::fs::create_dir_all(&assists_dir).unwrap();

        let sub_char_bytes = b"sub-zero-playable-bytes";
        let sub_assist_bytes = b"sub-zero-kameo-bytes";
        std::fs::write(chars_dir.join("sub-zero.webp"), sub_char_bytes).unwrap();
        std::fs::write(assists_dir.join("sub-zero.webp"), sub_assist_bytes).unwrap();

        let manifest = PackManifest {
            id: "mk1".to_string(),
            name: "Mortal Kombat 1".to_string(),
            game_version: "1.0.0".to_string(),
            palette: PackPalette {
                start: "#d97706".to_string(),
                end: "#dc2626".to_string(),
            },
            format: None,
            assist_label: None,
            default_pair: None,
            characters: vec![PackCharacter {
                name: "Sub-Zero".to_string(),
                slug: "sub-zero".to_string(),
                dlc: Some(false),
                size_bytes: sub_char_bytes.len() as u64,
                sha256: Some(sha256_hex(sub_char_bytes)),
                thumb_sha256: None,
            }],
            assists: vec![
                PackCharacter {
                    name: "Sub-Zero".to_string(),
                    slug: "sub-zero".to_string(),
                    dlc: Some(false),
                    size_bytes: sub_assist_bytes.len() as u64,
                    sha256: Some(sha256_hex(sub_assist_bytes)),
                    thumb_sha256: None,
                },
                PackCharacter {
                    name: "Ferra".to_string(),
                    slug: "ferra".to_string(),
                    dlc: Some(true),
                    size_bytes: 50,
                    sha256: Some(sha256_hex(b"ferra")),
                    thumb_sha256: None,
                },
            ],
        };
        std::fs::write(
            pack_dir.join("manifest.json"),
            serde_json::to_string_pretty(&manifest).unwrap(),
        )
        .unwrap();

        let report = inspect_pack(&packs_dir, "mk1").await;
        assert!(!report.valid);
        assert_eq!(report.checked_characters, 1);
        assert_eq!(report.checked_assists, 2);
        assert_eq!(report.missing_files, vec!["assists/ferra.webp"]);
        assert!(report.corrupted_files.is_empty());

        let _ = std::fs::remove_dir_all(&packs_dir);
    }
}
