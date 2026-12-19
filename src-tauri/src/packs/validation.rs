use std::collections::HashSet;
use std::path::Path;

use percent_encoding::percent_decode_str;

use crate::packs::PackManifest;
use crate::paths::resolve_path;

pub fn validate_character_slug(slug: &str) -> bool {
    if slug.is_empty() || slug.contains('\0') {
        return false;
    }

    match percent_decode_str(slug).decode_utf8() {
        Ok(decoded) if decoded == slug => {}
        _ => return false,
    }

    if Path::new(slug).is_absolute() {
        return false;
    }

    slug.chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

pub fn validate_manifest(manifest: &PackManifest) -> Result<(), String> {
    let mut seen_characters = HashSet::with_capacity(manifest.characters.len());
    for character in &manifest.characters {
        if !validate_character_slug(&character.slug) {
            return Err(format!("Invalid character slug '{}'", character.slug));
        }
        if !seen_characters.insert(character.slug.as_str()) {
            return Err(format!("Duplicate character slug '{}'", character.slug));
        }
    }

    let mut seen_assists = HashSet::with_capacity(manifest.assists.len());
    for assist in &manifest.assists {
        if !validate_character_slug(&assist.slug) {
            return Err(format!("Invalid assist slug '{}'", assist.slug));
        }
        if !seen_assists.insert(assist.slug.as_str()) {
            return Err(format!("Duplicate assist slug '{}'", assist.slug));
        }
    }

    if let Some(ref pair) = manifest.default_pair {
        let check_optional_slug = |field: &str, slug: &str| -> Result<(), String> {
            if !slug.is_empty() && !validate_character_slug(slug) {
                return Err(format!("Invalid defaultPair.{} slug '{}'", field, slug));
            }
            Ok(())
        };
        check_optional_slug("left", &pair.left)?;
        check_optional_slug("right", &pair.right)?;
        for slug in &pair.left_tag {
            check_optional_slug("leftTag", slug)?;
        }
        for slug in &pair.right_tag {
            check_optional_slug("rightTag", slug)?;
        }
        if let Some(ref slug) = pair.left_assist {
            check_optional_slug("leftAssist", slug)?;
        }
        if let Some(ref slug) = pair.right_assist {
            check_optional_slug("rightAssist", slug)?;
        }
    }

    if let Some(ref format) = manifest.format {
        if let Some(chars) = format.characters_per_side {
            if !(1..=4).contains(&chars) {
                return Err(format!(
                    "Invalid format.charactersPerSide {} (expected 1..=4)",
                    chars
                ));
            }
        }
        if let Some(max_players) = format.max_players_per_side {
            if !(1..=2).contains(&max_players) {
                return Err(format!(
                    "Invalid format.maxPlayersPerSide {} (expected 1..=2)",
                    max_players
                ));
            }
        }
        if let Some(default_players) = format.default_players_per_side {
            let max_players = format.max_players_per_side.unwrap_or(1);
            if default_players < 1 || default_players > max_players {
                return Err(format!(
                    "Invalid format.defaultPlayersPerSide {} (expected 1..={})",
                    default_players, max_players
                ));
            }
        }
    }

    Ok(())
}

pub fn validate_pack_id_in_dir(pack_id: &str, packs_dir: &Path) -> bool {
    if pack_id.is_empty() || pack_id.contains('\0') {
        return false;
    }

    match percent_decode_str(pack_id).decode_utf8() {
        Ok(decoded) if decoded == pack_id => {}
        _ => return false,
    }

    if Path::new(pack_id).is_absolute() {
        return false;
    }

    if !pack_id
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return false;
    }

    let resolved_base = resolve_path(packs_dir);
    let resolved_path = resolve_path(&resolved_base.join(pack_id));

    if !resolved_path.starts_with(&resolved_base) {
        return false;
    }

    if resolved_path == resolved_base {
        return false;
    }

    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn validates_pack_ids() {
        let base = PathBuf::from("/tmp/scoreko-packs");
        for id in ["sf6", "tekken-8", "ggst_season_4", "2XKO"] {
            assert!(validate_pack_id_in_dir(id, &base), "expected valid: {id}");
        }
        for id in [
            "",
            ".",
            "..",
            "../etc",
            "sf6/ryu",
            "sf6\\ryu",
            "/etc/passwd",
            "sf6\0",
            "%2e%2e",
            "sf6%20pack",
            "sf6 pack",
        ] {
            assert!(
                !validate_pack_id_in_dir(id, &base),
                "expected invalid: {id}"
            );
        }
    }

    #[test]
    fn validates_character_slugs_strictly() {
        assert!(validate_character_slug("ryu"));
        assert!(validate_character_slug("a-k-i"));
        assert!(validate_character_slug("jp_01"));
        assert!(!validate_character_slug(""));
        assert!(!validate_character_slug(".."));
        assert!(!validate_character_slug("../evil"));
        assert!(!validate_character_slug("ryu/ken"));
        assert!(!validate_character_slug("ryu\\ken"));
        assert!(!validate_character_slug("ryu\0"));
        assert!(!validate_character_slug("%2e%2e"));
    }

    #[test]
    fn validates_assist_slugs_in_manifest() {
        use crate::packs::{PackCharacter, PackDefaultPair, PackGameFormat, PackPalette};

        let make_char = |slug: &str| PackCharacter {
            name: slug.to_string(),
            slug: slug.to_string(),
            dlc: Some(false),
            size_bytes: 0,
            sha256: None,
            thumb_sha256: None,
        };

        let base_manifest = PackManifest {
            id: "mk1".to_string(),
            name: "Mortal Kombat 1".to_string(),
            game_version: "1.0.0".to_string(),
            palette: PackPalette {
                start: "#000000".to_string(),
                end: "#ffffff".to_string(),
            },
            format: Some(PackGameFormat {
                characters_per_side: Some(2),
                max_players_per_side: Some(2),
                default_players_per_side: Some(1),
            }),
            assist_label: None,
            default_pair: Some(PackDefaultPair {
                left: "sub-zero".to_string(),
                right: "scorpion".to_string(),
                left_tag: vec!["smoke".to_string()],
                right_tag: vec![],
                left_assist: Some("sub-zero".to_string()),
                right_assist: None,
            }),
            characters: vec![make_char("sub-zero")],
            assists: vec![make_char("sub-zero")],
        };
        assert!(validate_manifest(&base_manifest).is_ok());

        let mut bad_assist = base_manifest.clone();
        bad_assist.assists[0].slug = "../escape".to_string();
        assert!(validate_manifest(&bad_assist).is_err());

        let mut dup_char = base_manifest.clone();
        dup_char.characters.push(make_char("sub-zero"));
        assert!(validate_manifest(&dup_char).is_err());

        let mut dup_assist = base_manifest.clone();
        dup_assist.assists.push(make_char("sub-zero"));
        assert!(validate_manifest(&dup_assist).is_err());

        let mut bad_pair = base_manifest.clone();
        bad_pair.default_pair.as_mut().unwrap().left_assist = Some("../escape".to_string());
        assert!(validate_manifest(&bad_pair).is_err());

        let mut bad_format_zero = base_manifest.clone();
        bad_format_zero.format = Some(PackGameFormat {
            characters_per_side: Some(0),
            max_players_per_side: Some(1),
            default_players_per_side: Some(1),
        });
        assert!(validate_manifest(&bad_format_zero).is_err());

        let mut bad_format_default = base_manifest;
        bad_format_default.format = Some(PackGameFormat {
            characters_per_side: Some(2),
            max_players_per_side: Some(1),
            default_players_per_side: Some(2),
        });
        assert!(validate_manifest(&bad_format_default).is_err());
    }
}
