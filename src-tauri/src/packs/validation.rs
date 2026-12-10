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

pub fn validate_manifest_characters(manifest: &PackManifest) -> Result<(), String> {
    for character in &manifest.characters {
        if !validate_character_slug(&character.slug) {
            return Err(format!("Invalid character slug '{}'", character.slug));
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
}
