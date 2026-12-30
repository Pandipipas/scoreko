use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{anyhow, bail, Context, Result};
use parking_lot::Mutex;
use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, AES_256_GCM, NONCE_LEN};
use ring::rand::{SecureRandom, SystemRandom};
use serde::{Deserialize, Serialize};
use serde_json::json;
use tracing::error;

use crate::replicants::ReplicantStore;
use crate::util::fs::{replace_file, temp_sibling_path};

const KEY_LEN: usize = 32;
const TAG_LEN: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ApiStatus {
    Connected,
    Disconnected,
}

impl ApiStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            ApiStatus::Connected => "connected",
            ApiStatus::Disconnected => "disconnected",
        }
    }
}

pub fn hex_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{:02x}", b);
    }
    out
}

#[allow(clippy::manual_is_multiple_of, clippy::chunks_exact_to_as_chunks)]
pub fn hex_decode(hex_str: &str) -> Result<Vec<u8>> {
    let trimmed = hex_str.trim();
    if trimmed.len() % 2 != 0 {
        bail!("Hex string has odd length ({})", trimmed.len());
    }

    let mut bytes = Vec::with_capacity(trimmed.len() / 2);
    let raw = trimmed.as_bytes();
    for chunk in raw.chunks_exact(2) {
        let hi = decode_hex_nibble(chunk[0])?;
        let lo = decode_hex_nibble(chunk[1])?;
        bytes.push((hi << 4) | lo);
    }
    Ok(bytes)
}

fn decode_hex_nibble(byte: u8) -> Result<u8> {
    match byte {
        b'0'..=b'9' => Ok(byte - b'0'),
        b'a'..=b'f' => Ok(byte - b'a' + 10),
        b'A'..=b'F' => Ok(byte - b'A' + 10),
        _ => bail!("Invalid hex character: '{}'", byte as char),
    }
}

// returns "iv_hex:ciphertext_hex:tag_hex"
pub fn encrypt_with_key_and_iv(
    key: &[u8; KEY_LEN],
    iv: &[u8; NONCE_LEN],
    plaintext: &str,
) -> Result<String> {
    let unbound_key = UnboundKey::new(&AES_256_GCM, key)
        .map_err(|_| anyhow!("Failed to initialize AES-256-GCM key"))?;
    let sealing_key = LessSafeKey::new(unbound_key);
    let nonce = Nonce::assume_unique_for_key(*iv);

    let mut in_out = plaintext.as_bytes().to_vec();
    let tag = sealing_key
        .seal_in_place_separate_tag(nonce, Aad::empty(), &mut in_out)
        .map_err(|_| anyhow!("AES-256-GCM encryption failed"))?;

    Ok(format!(
        "{}:{}:{}",
        hex_encode(iv),
        hex_encode(&in_out),
        hex_encode(tag.as_ref())
    ))
}

pub fn encrypt_with_key(key: &[u8; KEY_LEN], plaintext: &str) -> Result<String> {
    let rng = SystemRandom::new();
    let mut iv = [0u8; NONCE_LEN];
    rng.fill(&mut iv)
        .map_err(|_| anyhow!("Failed to generate random IV for AES-256-GCM"))?;
    encrypt_with_key_and_iv(key, &iv, plaintext)
}

pub fn decrypt_with_key(key: &[u8; KEY_LEN], ciphertext: &str) -> Result<String> {
    let parts: Vec<&str> = ciphertext.split(':').collect();
    if parts.len() != 3 {
        bail!("Invalid encrypted string format");
    }

    let iv_bytes = hex_decode(parts[0]).context("Invalid IV hex in encrypted string")?;
    let iv: [u8; NONCE_LEN] = iv_bytes
        .as_slice()
        .try_into()
        .map_err(|_| anyhow!("Invalid IV length: expected {} bytes", NONCE_LEN))?;

    let encrypted = hex_decode(parts[1]).context("Invalid ciphertext hex in encrypted string")?;
    let auth_tag = hex_decode(parts[2]).context("Invalid auth tag hex in encrypted string")?;
    if auth_tag.len() != TAG_LEN {
        bail!("Invalid auth tag length: expected {} bytes", TAG_LEN);
    }

    let unbound_key = UnboundKey::new(&AES_256_GCM, key)
        .map_err(|_| anyhow!("Failed to initialize AES-256-GCM key"))?;
    let opening_key = LessSafeKey::new(unbound_key);
    let nonce = Nonce::assume_unique_for_key(iv);

    let mut in_out = Vec::with_capacity(encrypted.len() + auth_tag.len());
    in_out.extend_from_slice(&encrypted);
    in_out.extend_from_slice(&auth_tag);

    let decrypted_bytes = opening_key
        .open_in_place(nonce, Aad::empty(), &mut in_out)
        .map_err(|_| anyhow!("AES-256-GCM authentication or decryption failed"))?;

    String::from_utf8(decrypted_bytes.to_vec()).context("Decrypted payload is not valid UTF-8")
}

fn write_key_file_0600(path: &Path, hex_key: &str) -> Result<()> {
    if let Some(parent) = path.parent() {
        ensure_dir_0700(parent)?;
    }

    let tmp_path = temp_sibling_path(path);
    let write_res = (|| -> Result<()> {
        let mut opts = OpenOptions::new();
        opts.create_new(true).write(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }

        let mut file = opts.open(&tmp_path).with_context(|| {
            format!(
                "Failed to open temporary key file at {}",
                tmp_path.display()
            )
        })?;
        file.write_all(hex_key.as_bytes())?;
        file.sync_all()?;

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&tmp_path, fs::Permissions::from_mode(0o600));
        }

        Ok(())
    })();

    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }

    if let Err(err) = replace_file(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(err).with_context(|| {
            format!(
                "Failed to atomically persist key file at {}",
                path.display()
            )
        });
    }

    Ok(())
}

fn ensure_dir_0700(dir: &Path) -> Result<()> {
    if !dir.exists() {
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            let mut builder = fs::DirBuilder::new();
            builder.recursive(true).mode(0o700);
            builder.create(dir)?;
        }
        #[cfg(not(unix))]
        {
            fs::create_dir_all(dir)?;
        }
    }
    Ok(())
}

fn parse_32_byte_hex_key(hex_key: &str) -> Result<[u8; KEY_LEN]> {
    let decoded = hex_decode(hex_key.trim())?;
    decoded.as_slice().try_into().map_err(|_| {
        anyhow!(
            "Encryption key must be {} bytes (64 hex chars), got {} bytes",
            KEY_LEN,
            decoded.len()
        )
    })
}

pub struct TokenStore {
    replicants: Arc<ReplicantStore>,
    encryption_key_path: PathBuf,
    encryption_key: Mutex<Option<[u8; KEY_LEN]>>,
}

impl TokenStore {
    pub fn new(replicants: Arc<ReplicantStore>, encryption_key_path: PathBuf) -> Self {
        Self {
            replicants,
            encryption_key_path,
            encryption_key: Mutex::new(None),
        }
    }

    pub fn get_encryption_key(&self) -> Result<[u8; KEY_LEN]> {
        let mut guard = self.encryption_key.lock();
        if let Some(key) = *guard {
            return Ok(key);
        }

        let result: Result<[u8; KEY_LEN]> = (|| {
            if let Some(parent) = self.encryption_key_path.parent() {
                ensure_dir_0700(parent)?;
            }

            if self.encryption_key_path.is_file() {
                let raw = fs::read_to_string(&self.encryption_key_path)?;
                return parse_32_byte_hex_key(&raw);
            }

            let rng = SystemRandom::new();
            let mut new_key = [0u8; KEY_LEN];
            rng.fill(&mut new_key)
                .map_err(|_| anyhow!("Failed to generate random encryption key"))?;
            let hex_key = hex_encode(&new_key);
            write_key_file_0600(&self.encryption_key_path, &hex_key)?;
            Ok(new_key)
        })();

        match result {
            Ok(key) => {
                *guard = Some(key);
                Ok(key)
            }
            Err(err) => {
                error!("Failed to load or generate encryption key: {}", err);
                bail!("Encryption key unavailable")
            }
        }
    }

    pub fn encrypt_string(&self, text: &str) -> Result<String> {
        let key = self.get_encryption_key()?;
        encrypt_with_key(&key, text)
    }

    pub fn decrypt_string(&self, ciphertext: &str) -> Result<String> {
        let key = self.get_encryption_key()?;
        decrypt_with_key(&key, ciphertext)
    }

    fn set_auth_state(&self, integration: &str, connected: bool) {
        let _ = self.replicants.mutate("integration_auth_state", |state| {
            if let Some(obj) = state.as_object_mut() {
                obj.insert(integration.to_string(), json!(connected));
            }
        });
        let status_str = if connected {
            ApiStatus::Connected.as_str()
        } else {
            ApiStatus::Disconnected.as_str()
        };
        let _ = self.replicants.mutate("apiStatus", |status| {
            if let Some(obj) = status.as_object_mut() {
                obj.insert(integration.to_string(), json!(status_str));
            }
        });
    }

    pub fn reconcile_auth_state(&self) {
        let stored: Vec<String> = self
            .replicants
            .get("integration_tokens")
            .and_then(|val| val.as_object().cloned())
            .map(|obj| {
                obj.into_iter()
                    .filter_map(|(k, v)| {
                        let s = v.as_str()?;
                        (!s.trim().is_empty()).then_some(k)
                    })
                    .collect()
            })
            .unwrap_or_default();

        for integration in stored {
            let _ = self.get_token(&integration);
        }
    }

    pub fn set_token(&self, integration: &str, token: &str) -> Result<()> {
        if token.is_empty() {
            self.replicants.mutate("integration_tokens", |tokens| {
                if let Some(obj) = tokens.as_object_mut() {
                    obj.remove(integration);
                }
            })?;
            self.set_auth_state(integration, false);
            return Ok(());
        }

        let encrypted = self.encrypt_string(token).map_err(|err| {
            error!("Failed to encrypt token for {}: {}", integration, err);
            err
        })?;
        self.replicants.mutate("integration_tokens", |tokens| {
            if let Some(obj) = tokens.as_object_mut() {
                obj.insert(integration.to_string(), json!(encrypted));
            }
        })?;
        self.set_auth_state(integration, true);
        Ok(())
    }

    pub fn get_token(&self, integration: &str) -> Option<String> {
        let ciphertext = self
            .replicants
            .get("integration_tokens")
            .and_then(|val| val.get(integration).cloned())
            .and_then(|v| v.as_str().map(String::from))?;

        if ciphertext.is_empty() {
            return None;
        }

        match self.decrypt_string(&ciphertext) {
            Ok(token) => Some(token),
            Err(err) => {
                error!("Failed to decrypt token for {}: {}", integration, err);
                self.set_auth_state(integration, false);
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::BundleConfig;
    use crate::util::fs::TestDir;

    #[test]
    fn aes_256_gcm_encrypt_decrypt_nist_vector_and_tamper_rejection() {
        let key_hex = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
        let key = parse_32_byte_hex_key(key_hex).unwrap();
        let plaintext = "startgg_oauth_secret_token_987654321";

        let encrypted = encrypt_with_key(&key, plaintext).unwrap();
        let parts: Vec<&str> = encrypted.split(':').collect();
        assert_eq!(parts.len(), 3);
        assert_eq!(parts[0].len(), 24);
        assert_eq!(parts[1].len(), plaintext.len() * 2);
        assert_eq!(parts[2].len(), 32);
        assert_eq!(decrypt_with_key(&key, &encrypted).unwrap(), plaintext);

        // NIST SP 800-38D test vector 15 (all-zero key & IV, empty plaintext)
        let zero_key = [0u8; 32];
        let zero_iv = [0u8; 12];
        let encrypted_empty = encrypt_with_key_and_iv(&zero_key, &zero_iv, "").unwrap();
        assert_eq!(
            encrypted_empty,
            "000000000000000000000000::530f8afbc74536b9a963b4f1c4cb738b"
        );
        assert_eq!(decrypt_with_key(&zero_key, &encrypted_empty).unwrap(), "");

        let tampered = "000000000000000000000000::530f8afbc74536b9a963b4f1c4cb738c";
        assert!(decrypt_with_key(&zero_key, tampered).is_err());
        assert!(decrypt_with_key(&zero_key, "invalid:format").is_err());
    }

    #[test]
    fn token_store_creates_0600_key_encrypts_and_syncs_replicants() {
        let dir = TestDir::new("token-store");
        let replicants_dir = dir.path().join("replicants");
        let key_path = dir.path().join(".scoreko").join("encryption-key.txt");

        let replicants =
            Arc::new(ReplicantStore::new(replicants_dir, &BundleConfig::default()).unwrap());
        let store = TokenStore::new(replicants.clone(), key_path.clone());

        assert_eq!(store.get_token("startgg"), None);

        store
            .set_token("startgg", "my-super-secret-startgg-token")
            .unwrap();
        assert!(key_path.is_file());

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&key_path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }

        assert_eq!(
            store.get_token("startgg").as_deref(),
            Some("my-super-secret-startgg-token")
        );
        assert_eq!(
            replicants.get("integration_auth_state").unwrap(),
            json!({ "startgg": true })
        );
        assert_eq!(
            replicants.get("apiStatus").unwrap(),
            json!({ "startgg": "connected", "challonge": "disconnected" })
        );

        store.set_token("startgg", "").unwrap();
        assert_eq!(store.get_token("startgg"), None);
        assert_eq!(
            replicants.get("integration_auth_state").unwrap(),
            json!({ "startgg": false })
        );
        assert_eq!(
            replicants.get("apiStatus").unwrap(),
            json!({ "startgg": "disconnected", "challonge": "disconnected" })
        );
    }

    #[test]
    fn decrypt_failure_marks_integration_disconnected_and_reconciles_on_startup() {
        let dir = TestDir::new("token-store-decrypt-fail");
        let replicants_dir = dir.path().join("replicants");
        let key_path = dir.path().join(".scoreko").join("encryption-key.txt");

        let replicants = Arc::new(
            ReplicantStore::new(replicants_dir.clone(), &BundleConfig::default()).unwrap(),
        );
        let store = TokenStore::new(replicants.clone(), key_path.clone());
        store.set_token("startgg", "valid-secret").unwrap();

        // ensure atomic key write left no temporary sibling files behind
        let tmp_leftovers: Vec<_> = fs::read_dir(key_path.parent().unwrap())
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(tmp_leftovers.is_empty());

        // corrupt stored ciphertext while auth state still shows connected
        replicants
            .mutate("integration_tokens", |tokens| {
                if let Some(obj) = tokens.as_object_mut() {
                    obj.insert("startgg".to_string(), json!("not-valid-ciphertext"));
                }
            })
            .unwrap();

        assert_eq!(store.get_token("startgg"), None);
        assert_eq!(
            replicants.get("integration_auth_state").unwrap(),
            json!({ "startgg": false })
        );
        assert_eq!(
            replicants.get("apiStatus").unwrap(),
            json!({ "startgg": "disconnected", "challonge": "disconnected" })
        );

        // simulating restart: ReplicantStore restores connected from non-empty ciphertext,
        // then reconcile_auth_state flips it back to disconnected when decrypt fails
        let reloaded =
            Arc::new(ReplicantStore::new(replicants_dir, &BundleConfig::default()).unwrap());
        assert_eq!(
            reloaded.get("integration_auth_state").unwrap(),
            json!({ "startgg": true })
        );
        let reloaded_store = TokenStore::new(reloaded.clone(), key_path);
        reloaded_store.reconcile_auth_state();
        assert_eq!(
            reloaded.get("integration_auth_state").unwrap(),
            json!({ "startgg": false })
        );
        assert_eq!(
            reloaded.get("apiStatus").unwrap(),
            json!({ "startgg": "disconnected", "challonge": "disconnected" })
        );
    }
}
