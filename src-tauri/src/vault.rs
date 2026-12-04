use argon2::{Algorithm, Argon2, Params, Version};
use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use rand::rngs::OsRng;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, RwLock};
use std::time::{SystemTime, UNIX_EPOCH};
use zeroize::{Zeroize, Zeroizing};

const VAULT_MAGIC: &str = "GATEWAY_VAULT_V1";
const LEGACY_RETINA_VAULT_MAGIC: &str = "RETINA_VAULT_V1";
const LEGACY_VAULT_MAGIC: &str = "ATLAS_VAULT_V1";
const ARGON_MEM_KIB: u32 = 65_536; // 64 MiB memory-hard KDF
const ARGON_ITERS: u32 = 3;
const ARGON_PARALLELISM: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultEntry {
    pub id: String,
    pub title: String,
    pub domain: String,
    pub username: String,
    pub password: String,
    pub notes: String,
    pub updated_at: u64,
    pub strength_score: u8,
}

impl Drop for VaultEntry {
    fn drop(&mut self) {
        self.password.zeroize();
        self.notes.zeroize();
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultEntryMeta {
    pub id: String,
    pub title: String,
    pub domain: String,
    pub username: String,
    pub notes: String,
    pub updated_at: u64,
    pub strength_score: u8,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultEntrySecret {
    pub id: String,
    pub title: String,
    pub domain: String,
    pub username: String,
    pub password: String,
    pub notes: String,
    pub updated_at: u64,
    pub strength_score: u8,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultStatus {
    pub enabled: bool,
    pub initialized: bool,
    pub unlocked: bool,
    pub entry_count: usize,
    pub auto_lock_seconds: u64,
    pub clipboard_clear_seconds: u64,
    pub cipher_label: String,
    pub kdf_label: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct DiskVaultEnvelope {
    magic: String,
    salt_b64: String,
    nonce_b64: String,
    ciphertext_b64: String,
    entry_count: usize,
}

#[derive(Debug, Serialize, Deserialize, Default)]
struct PlainVaultPayload {
    entries: Vec<VaultEntry>,
}

struct VaultInner {
    file_path: PathBuf,
    enabled: bool,
    auto_lock_seconds: u64,
    clipboard_clear_seconds: u64,
    master_key: Option<Zeroizing<[u8; 32]>>,
    salt: Option<[u8; 16]>,
    entries: Vec<VaultEntry>,
    cached_count: usize,
    last_activity_at: u64,
}

#[derive(Clone)]
pub struct VaultState {
    inner: Arc<RwLock<VaultInner>>,
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn derive_key(master_password: &str, salt: &[u8; 16]) -> Result<Zeroizing<[u8; 32]>, String> {
    let params = Params::new(ARGON_MEM_KIB, ARGON_ITERS, ARGON_PARALLELISM, Some(32))
        .map_err(|e| format!("Paramètres Argon2id invalides: {e}"))?;
    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let mut key = Zeroizing::new([0u8; 32]);
    argon2
        .hash_password_into(master_password.as_bytes(), salt, &mut *key)
        .map_err(|e| format!("Dérivation Argon2id échouée: {e}"))?;
    Ok(key)
}

pub fn score_password_strength(password: &str) -> u8 {
    let len = password.chars().count();
    let has_lower = password.chars().any(|c| c.is_ascii_lowercase());
    let has_upper = password.chars().any(|c| c.is_ascii_uppercase());
    let has_digit = password.chars().any(|c| c.is_ascii_digit());
    let has_sym = password.chars().any(|c| !c.is_ascii_alphanumeric());

    let classes = [has_lower, has_upper, has_digit, has_sym]
        .into_iter()
        .filter(|&b| b)
        .count();

    if len >= 16 && classes >= 3 {
        4
    } else if len >= 12 && classes >= 3 {
        3
    } else if len >= 9 && classes >= 2 {
        2
    } else if len >= 6 {
        1
    } else {
        0
    }
}

pub fn generate_csprng_password(length: usize, include_symbols: bool) -> String {
    let len = length.clamp(10, 64);
    let lower = b"abcdefghijkmnopqrstuvwxyz";
    let upper = b"ABCDEFGHJKLMNPQRSTUVWXYZ";
    let digits = b"23456789";
    let symbols = b"!@#$%^&*-_=+?";

    let mut pool = Vec::with_capacity(96);
    pool.extend_from_slice(lower);
    pool.extend_from_slice(upper);
    pool.extend_from_slice(digits);
    if include_symbols {
        pool.extend_from_slice(symbols);
    }

    let mut out: Vec<u8> = Vec::with_capacity(len);
    // Guarantee at least one char from each selected class
    out.push(pick_unbiased(&mut OsRng, lower));
    out.push(pick_unbiased(&mut OsRng, upper));
    out.push(pick_unbiased(&mut OsRng, digits));
    if include_symbols {
        out.push(pick_unbiased(&mut OsRng, symbols));
    }

    while out.len() < len {
        out.push(pick_unbiased(&mut OsRng, &pool));
    }

    // Fisher-Yates shuffle with OsRng
    for i in (1..out.len()).rev() {
        let j = random_below(&mut OsRng, i + 1);
        out.swap(i, j);
    }

    String::from_utf8(out).unwrap_or_default()
}

fn random_below(rng: &mut OsRng, upper_exclusive: usize) -> usize {
    let limit = u32::MAX - (u32::MAX % upper_exclusive as u32);
    loop {
        let val = rng.next_u32();
        if val < limit {
            return (val as usize) % upper_exclusive;
        }
    }
}

fn pick_unbiased(rng: &mut OsRng, slice: &[u8]) -> u8 {
    slice[random_below(rng, slice.len())]
}

impl VaultState {
    pub fn new(app_data_dir: PathBuf) -> Self {
        let _ = fs::create_dir_all(&app_data_dir);
        let file_path = app_data_dir.join("vault.gatewayv1");
        if !file_path.exists() {
            for legacy_name in ["vault.retinav1", "vault.atlasv1"] {
                let legacy_path = app_data_dir.join(legacy_name);
                if legacy_path.exists() {
                    let _ = fs::rename(&legacy_path, &file_path);
                    break;
                }
            }
        }

        let cached_count = fs::read_to_string(&file_path)
            .ok()
            .and_then(|raw| serde_json::from_str::<DiskVaultEnvelope>(&raw).ok())
            .map(|env| env.entry_count)
            .unwrap_or(0);

        Self {
            inner: Arc::new(RwLock::new(VaultInner {
                file_path,
                enabled: true,
                auto_lock_seconds: 300,
                clipboard_clear_seconds: 20,
                master_key: None,
                salt: None,
                entries: Vec::new(),
                cached_count,
                last_activity_at: now_secs(),
            })),
        }
    }

    pub fn status(&self) -> VaultStatus {
        let guard = self.inner.read().expect("vault lock poisoned");
        let initialized = guard.file_path.exists();
        let unlocked = guard.master_key.is_some();
        VaultStatus {
            enabled: guard.enabled,
            initialized,
            unlocked,
            entry_count: if unlocked {
                guard.entries.len()
            } else {
                guard.cached_count
            },
            auto_lock_seconds: guard.auto_lock_seconds,
            clipboard_clear_seconds: guard.clipboard_clear_seconds,
            cipher_label: "XChaCha20-Poly1305 (192-bit nonce)".to_string(),
            kdf_label: "Argon2id (64 MiB · 3 passes)".to_string(),
        }
    }

    pub fn set_enabled(&self, enabled: bool) -> VaultStatus {
        if let Ok(mut guard) = self.inner.write() {
            guard.enabled = enabled;
            if !enabled {
                Self::wipe_unlocked_memory(&mut guard);
            }
        }
        self.status()
    }

    pub fn init_vault(&self, master_password: &str) -> Result<VaultStatus, String> {
        if master_password.chars().count() < 8 {
            return Err("Le mot de passe maître doit contenir au moins 8 caractères.".to_string());
        }
        let mut guard = self
            .inner
            .write()
            .map_err(|_| "Verrou interne coffre corrompu".to_string())?;
        if guard.file_path.exists() {
            return Err("Un coffre-fort existe déjà sur cet appareil.".to_string());
        }

        let mut salt = [0u8; 16];
        OsRng.fill_bytes(&mut salt);
        let key = derive_key(master_password, &salt)?;

        guard.salt = Some(salt);
        guard.master_key = Some(key);
        guard.entries.clear();
        guard.cached_count = 0;
        guard.last_activity_at = now_secs();

        Self::persist_locked(&guard)?;
        drop(guard);
        Ok(self.status())
    }

    pub fn unlock(&self, master_password: &str) -> Result<VaultStatus, String> {
        let mut guard = self
            .inner
            .write()
            .map_err(|_| "Verrou interne coffre corrompu".to_string())?;
        if !guard.file_path.exists() {
            return Err("Coffre non initialisé.".to_string());
        }

        let raw = fs::read_to_string(&guard.file_path)
            .map_err(|e| format!("Lecture coffre impossible: {e}"))?;
        let env: DiskVaultEnvelope = serde_json::from_str(&raw)
            .map_err(|_| "Format de coffre-fort invalide ou corrompu.".to_string())?;
        if env.magic != VAULT_MAGIC
            && env.magic != LEGACY_RETINA_VAULT_MAGIC
            && env.magic != LEGACY_VAULT_MAGIC
        {
            return Err("Signature du coffre-fort invalide.".to_string());
        }

        let salt_vec = B64
            .decode(&env.salt_b64)
            .map_err(|_| "Sel cryptographique corrompu.".to_string())?;
        let salt: [u8; 16] = salt_vec
            .try_into()
            .map_err(|_| "Taille du sel invalide.".to_string())?;

        let nonce_vec = B64
            .decode(&env.nonce_b64)
            .map_err(|_| "Nonce XChaCha20 corrompu.".to_string())?;
        let nonce_arr: [u8; 24] = nonce_vec
            .try_into()
            .map_err(|_| "Taille du nonce invalide.".to_string())?;

        let ciphertext = B64
            .decode(&env.ciphertext_b64)
            .map_err(|_| "Données chiffrées corrompues.".to_string())?;

        let key = derive_key(master_password, &salt)?;
        let cipher = XChaCha20Poly1305::new_from_slice(&*key)
            .map_err(|_| "Initialisation clé AEAD échouée".to_string())?;
        let plaintext = cipher
            .decrypt(XNonce::from_slice(&nonce_arr), ciphertext.as_ref())
            .map_err(|_| "Mot de passe maître incorrect (authentification AEAD refusée).".to_string())?;

        let plaintext_zero = Zeroizing::new(plaintext);
        let payload: PlainVaultPayload = serde_json::from_slice(&plaintext_zero)
            .map_err(|_| "Contenu du coffre illisible.".to_string())?;

        guard.salt = Some(salt);
        guard.master_key = Some(key);
        guard.entries = payload.entries;
        guard.cached_count = guard.entries.len();
        guard.last_activity_at = now_secs();
        drop(guard);

        Ok(self.status())
    }

    pub fn lock(&self) -> VaultStatus {
        if let Ok(mut guard) = self.inner.write() {
            Self::wipe_unlocked_memory(&mut guard);
        }
        self.status()
    }

    pub fn check_auto_lock(&self) -> bool {
        if let Ok(mut guard) = self.inner.write() {
            if guard.master_key.is_some()
                && now_secs().saturating_sub(guard.last_activity_at) >= guard.auto_lock_seconds
            {
                Self::wipe_unlocked_memory(&mut guard);
                return true;
            }
        }
        false
    }

    fn wipe_unlocked_memory(guard: &mut VaultInner) {
        guard.cached_count = guard.entries.len().max(guard.cached_count);
        guard.entries.clear();
        guard.entries.shrink_to_fit();
        guard.master_key = None; // Zeroizing<[u8; 32]> wipes automatically on Drop
        if let Some(ref mut s) = guard.salt {
            s.zeroize();
        }
        guard.salt = None;
    }

    pub fn list_entries(&self) -> Result<Vec<VaultEntryMeta>, String> {
        let mut guard = self
            .inner
            .write()
            .map_err(|_| "Verrou interne coffre corrompu".to_string())?;
        if guard.master_key.is_none() {
            return Err("Coffre verrouillé.".to_string());
        }
        guard.last_activity_at = now_secs();
        Ok(guard
            .entries
            .iter()
            .map(|e| VaultEntryMeta {
                id: e.id.clone(),
                title: e.title.clone(),
                domain: e.domain.clone(),
                username: e.username.clone(),
                notes: e.notes.clone(),
                updated_at: e.updated_at,
                strength_score: e.strength_score,
            })
            .collect())
    }

    pub fn save_entry(
        &self,
        id: Option<String>,
        title: String,
        domain: String,
        username: String,
        password: String,
        notes: String,
    ) -> Result<VaultEntryMeta, String> {
        let mut guard = self
            .inner
            .write()
            .map_err(|_| "Verrou interne coffre corrompu".to_string())?;
        if guard.master_key.is_none() {
            return Err("Déverrouillez le coffre avant d'ajouter un identifiant.".to_string());
        }
        guard.last_activity_at = now_secs();

        let ts = now_secs();
        let strength = score_password_strength(&password);
        let entry_id = id.filter(|s| !s.is_empty()).unwrap_or_else(|| {
            let mut bytes = [0u8; 8];
            OsRng.fill_bytes(&mut bytes);
            format!("vlt_{}", B64.encode(bytes).replace(['+', '/', '='], ""))
        });

        let new_entry = VaultEntry {
            id: entry_id.clone(),
            title: title.trim().to_string(),
            domain: domain.trim().to_lowercase(),
            username: username.trim().to_string(),
            password,
            notes,
            updated_at: ts,
            strength_score: strength,
        };

        let meta = VaultEntryMeta {
            id: new_entry.id.clone(),
            title: new_entry.title.clone(),
            domain: new_entry.domain.clone(),
            username: new_entry.username.clone(),
            notes: new_entry.notes.clone(),
            updated_at: new_entry.updated_at,
            strength_score: new_entry.strength_score,
        };

        if let Some(existing) = guard.entries.iter_mut().find(|e| e.id == entry_id) {
            *existing = new_entry;
        } else {
            guard.entries.insert(0, new_entry);
        }
        guard.cached_count = guard.entries.len();

        Self::persist_locked(&guard)?;
        Ok(meta)
    }

    pub fn reveal_entry(&self, id: &str) -> Result<VaultEntrySecret, String> {
        let mut guard = self
            .inner
            .write()
            .map_err(|_| "Verrou interne coffre corrompu".to_string())?;
        if guard.master_key.is_none() {
            return Err("Coffre verrouillé.".to_string());
        }
        guard.last_activity_at = now_secs();
        let entry = guard
            .entries
            .iter()
            .find(|e| e.id == id)
            .ok_or_else(|| "Entrée introuvable.".to_string())?;

        Ok(VaultEntrySecret {
            id: entry.id.clone(),
            title: entry.title.clone(),
            domain: entry.domain.clone(),
            username: entry.username.clone(),
            password: entry.password.clone(),
            notes: entry.notes.clone(),
            updated_at: entry.updated_at,
            strength_score: entry.strength_score,
        })
    }

    pub fn delete_entry(&self, id: &str) -> Result<VaultStatus, String> {
        let mut guard = self
            .inner
            .write()
            .map_err(|_| "Verrou interne coffre corrompu".to_string())?;
        if guard.master_key.is_none() {
            return Err("Coffre verrouillé.".to_string());
        }
        guard.last_activity_at = now_secs();
        guard.entries.retain(|e| e.id != id);
        guard.cached_count = guard.entries.len();
        Self::persist_locked(&guard)?;
        drop(guard);
        Ok(self.status())
    }

    fn persist_locked(guard: &VaultInner) -> Result<(), String> {
        let key = guard
            .master_key
            .as_ref()
            .ok_or_else(|| "Clé absente".to_string())?;
        let salt = guard.salt.ok_or_else(|| "Sel absent".to_string())?;

        let payload = PlainVaultPayload {
            entries: guard.entries.clone(),
        };
        let serialized = Zeroizing::new(
            serde_json::to_vec(&payload).map_err(|e| format!("Sérialisation échouée: {e}"))?,
        );

        let mut nonce_bytes = [0u8; 24];
        OsRng.fill_bytes(&mut nonce_bytes);

        let cipher = XChaCha20Poly1305::new_from_slice(&**key)
            .map_err(|_| "Erreur initialisation chiffrement".to_string())?;
        let ciphertext = cipher
            .encrypt(XNonce::from_slice(&nonce_bytes), serialized.as_ref())
            .map_err(|_| "Chiffrement AEAD échoué".to_string())?;

        let envelope = DiskVaultEnvelope {
            magic: VAULT_MAGIC.to_string(),
            salt_b64: B64.encode(salt),
            nonce_b64: B64.encode(nonce_bytes),
            ciphertext_b64: B64.encode(ciphertext),
            entry_count: guard.entries.len(),
        };

        let json = serde_json::to_string_pretty(&envelope)
            .map_err(|e| format!("Encodage enveloppe échoué: {e}"))?;

        let tmp_path = guard.file_path.with_extension("gatewayv1.tmp");
        fs::write(&tmp_path, json).map_err(|e| format!("Écriture temporaire coffre: {e}"))?;
        fs::rename(&tmp_path, &guard.file_path)
            .map_err(|e| format!("Validation atomique coffre: {e}"))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vault_argon2id_xchacha20_roundtrip_and_tamper_resistance() {
        let temp_dir = std::env::temp_dir().join(format!(
            "gateway_vault_test_{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let vault = VaultState::new(temp_dir.clone());
        assert!(!vault.status().initialized);

        vault.init_vault("MasterPass!2026").expect("init vault");
        let saved = vault
            .save_entry(
                None,
                "Proton".into(),
                "account.proton.me".into(),
                "alice@proton.me".into(),
                "S3cr3t!Pass#99".into(),
                "Note privée".into(),
            )
            .expect("save entry");
        assert_eq!(saved.domain, "account.proton.me");

        vault.lock();
        assert!(!vault.status().unlocked);
        assert!(vault.list_entries().is_err());
        assert!(vault.unlock("WrongPass123").is_err());

        vault.unlock("MasterPass!2026").expect("unlock");
        let list = vault.list_entries().expect("list");
        assert_eq!(list.len(), 1);
        let sec = vault.reveal_entry(&list[0].id).expect("reveal");
        assert_eq!(sec.password, "S3cr3t!Pass#99");

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn generates_high_entropy_passwords() {
        let pw = generate_csprng_password(24, true);
        assert_eq!(pw.len(), 24);
        assert_eq!(score_password_strength(&pw), 4);
    }
}
