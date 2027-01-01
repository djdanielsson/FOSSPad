//! AES-256-GCM encrypted git credentials stored in `.notedesk/credentials.json`.
//!
//! The on-disk format matches the legacy FOSSPad format exactly: base64 salt/nonce/ciphertext
//! values, key derived from SHA-256 of a fixed domain separator, OS user, home directory, and
//! the per-value random salt.

use aes_gcm::aead::{Aead, Generate, KeyInit};
use aes_gcm::{Aes256Gcm, Key, Nonce};
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Serialize, Deserialize, Clone, Default, PartialEq, Eq)]
pub struct EncryptedCredentials {
    pub salt: String,
    pub nonce: String,
    pub ciphertext: String,
}

#[derive(Debug, Serialize, Deserialize, Clone, Default, PartialEq, Eq)]
pub struct GitCredentials {
    pub username: Option<EncryptedCredentials>,
    pub token: Option<EncryptedCredentials>,
}

/// Summary returned to the UI: whether a username and token are stored.
#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Default)]
pub struct CredentialsSummary {
    pub has_username: bool,
    pub has_token: bool,
}

fn derive_key(salt: &[u8]) -> [u8; 32] {
    let user = std::env::var("USER")
        .or_else(|_| std::env::var("USERNAME"))
        .unwrap_or_default();
    let home = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .unwrap_or_default();
    let mut hasher = Sha256::new();
    hasher.update(b"fosspad-credential-key-v1");
    hasher.update(user.as_bytes());
    hasher.update(home.as_bytes());
    hasher.update(salt);
    hasher.finalize().into()
}

pub fn encrypt_value(plaintext: &str) -> Result<EncryptedCredentials, String> {
    let mut salt = [0u8; 16];
    getrandom::fill(&mut salt).map_err(|e| format!("rng failed: {e}"))?;
    let key_bytes = derive_key(&salt);
    let key = Key::<Aes256Gcm>::from(key_bytes);
    let cipher = Aes256Gcm::new(&key);
    let nonce = Nonce::generate();
    let ciphertext = cipher
        .encrypt(&nonce, plaintext.as_bytes())
        .map_err(|e| format!("encryption failed: {e}"))?;
    Ok(EncryptedCredentials {
        salt: B64.encode(salt),
        nonce: B64.encode(nonce),
        ciphertext: B64.encode(ciphertext),
    })
}

pub fn decrypt_value(enc: &EncryptedCredentials) -> Result<String, String> {
    let salt = B64.decode(&enc.salt).map_err(|e| e.to_string())?;
    let nonce_bytes = B64.decode(&enc.nonce).map_err(|e| e.to_string())?;
    let ct = B64.decode(&enc.ciphertext).map_err(|e| e.to_string())?;
    let key_bytes = derive_key(&salt);
    let key = Key::<Aes256Gcm>::from(key_bytes);
    let cipher = Aes256Gcm::new(&key);
    let nonce =
        Nonce::try_from(nonce_bytes.as_slice()).map_err(|_| "invalid nonce length".to_string())?;
    let plaintext = cipher
        .decrypt(&nonce, ct.as_ref())
        .map_err(|e| format!("decryption failed: {e}"))?;
    String::from_utf8(plaintext).map_err(|e| e.to_string())
}

pub fn credentials_path(workspace_path: &str) -> PathBuf {
    PathBuf::from(workspace_path)
        .join(".notedesk")
        .join("credentials.json")
}

pub fn load_credentials(workspace_path: &str) -> GitCredentials {
    let path = credentials_path(workspace_path);
    if !path.exists() {
        return GitCredentials::default();
    }
    let Ok(content) = fs::read_to_string(&path) else {
        return GitCredentials::default();
    };
    serde_json::from_str(&content).unwrap_or_default()
}

pub fn save_credentials(workspace_path: &str, creds: &GitCredentials) -> Result<(), String> {
    let dir = PathBuf::from(workspace_path).join(".notedesk");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join("credentials.json");
    let json = serde_json::to_string_pretty(creds).map_err(|e| e.to_string())?;
    fs::write(&path, json).map_err(|e| e.to_string())
}

/// Encrypt and persist non-empty username and/or token fields.  Empty strings are ignored,
/// matching the legacy API.
pub fn save_git_credentials(
    workspace_path: &str,
    username: Option<String>,
    token: Option<String>,
) -> Result<(), String> {
    let mut creds = load_credentials(workspace_path);
    if let Some(ref u) = username {
        if !u.is_empty() {
            creds.username = Some(encrypt_value(u)?);
        }
    }
    if let Some(ref t) = token {
        if !t.is_empty() {
            creds.token = Some(encrypt_value(t)?);
        }
    }
    save_credentials(workspace_path, &creds)
}

pub fn load_git_credentials(workspace_path: &str) -> Result<CredentialsSummary, String> {
    let creds = load_credentials(workspace_path);
    Ok(CredentialsSummary {
        has_username: creds.username.is_some(),
        has_token: creds.token.is_some(),
    })
}

pub fn clear_git_credentials(workspace_path: &str) -> Result<(), String> {
    save_credentials(workspace_path, &GitCredentials::default())
}

/// Decrypted username/token for git operations.
pub fn decrypted_credentials(workspace_path: &str) -> (Option<String>, Option<String>) {
    let creds = load_credentials(workspace_path);
    let username = creds.username.as_ref().and_then(|e| decrypt_value(e).ok());
    let token = creds.token.as_ref().and_then(|e| decrypt_value(e).ok());
    (username, token)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::tests::TempDir;

    #[test]
    fn encrypt_decrypt_round_trip() {
        let enc = encrypt_value("secret-token-123").unwrap();
        assert_ne!(enc.ciphertext, "secret-token-123");
        assert_eq!(decrypt_value(&enc).unwrap(), "secret-token-123");
        // Each encryption uses a fresh salt and nonce.
        let enc2 = encrypt_value("secret-token-123").unwrap();
        assert_ne!(enc.salt, enc2.salt);
        assert_ne!(enc.nonce, enc2.nonce);
    }

    #[test]
    fn tampered_ciphertext_fails() {
        let mut enc = encrypt_value("hello").unwrap();
        enc.ciphertext = B64.encode("tampered");
        assert!(decrypt_value(&enc).is_err());
    }

    #[test]
    fn credentials_persist_as_encrypted_json() {
        let dir = TempDir::new("credentials");
        let root = dir.path_str();
        assert_eq!(
            load_git_credentials(&root).unwrap(),
            CredentialsSummary::default()
        );

        save_git_credentials(&root, Some("alice".into()), Some("ghp_token".into())).unwrap();
        let summary = load_git_credentials(&root).unwrap();
        assert!(summary.has_username && summary.has_token);

        let raw = fs::read_to_string(credentials_path(&root)).unwrap();
        assert!(!raw.contains("ghp_token"));
        assert!(!raw.contains("alice"));

        let (user, token) = decrypted_credentials(&root);
        assert_eq!(user.as_deref(), Some("alice"));
        assert_eq!(token.as_deref(), Some("ghp_token"));

        // Passing empty strings leaves existing values alone.
        save_git_credentials(&root, Some(String::new()), Some(String::new())).unwrap();
        assert!(load_git_credentials(&root).unwrap().has_token);

        clear_git_credentials(&root).unwrap();
        assert_eq!(
            load_git_credentials(&root).unwrap(),
            CredentialsSummary::default()
        );
    }
}
