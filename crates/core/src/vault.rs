//! The `.invest` file: the whole book, encrypted with a key derived from the
//! user's password.
//!
//! Layout (all integers little-endian):
//!
//! | bytes | field                                   |
//! |-------|-----------------------------------------|
//! | 7     | magic `INVEST\0`                        |
//! | 2     | format version (1)                      |
//! | 12    | Argon2id memory KiB, iterations, lanes  |
//! | 16    | salt                                    |
//! | 12    | AES-256-GCM nonce                       |
//! | rest  | ciphertext of the JSON document         |
//!
//! The header is authenticated as associated data, so changing the KDF
//! parameters or salt makes decryption fail instead of silently weakening it.

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use argon2::{Algorithm, Argon2, Params, Version};
use rand_core::{OsRng, RngCore};
use serde::{Deserialize, Serialize};

use crate::bank::BankAccount;
use crate::debt::Debt;
use crate::ledger::Ledger;
use crate::plan::Plan;
use crate::positioning::Positioning;
use crate::prices::PriceBook;
use crate::private::PrivateHolding;
use crate::{Currency, Error, Result};

const MAGIC: &[u8; 7] = b"INVEST\0";
const FORMAT_VERSION: u16 = 1;
const HEADER_LEN: usize = 7 + 2 + 12 + 16 + 12;
/// Refuse files asking for absurd work so a crafted file cannot hang the app.
const MAX_MEMORY_KIB: u32 = 1 << 21;
const MAX_ITERATIONS: u32 = 16;

/// Everything stored in a `.invest` file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Vault {
    pub settings: Settings,
    pub ledger: Ledger,
    #[serde(default)]
    pub plan: Plan,
    #[serde(default)]
    pub prices: PriceBook,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub private: Vec<PrivateHolding>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub banks: Vec<BankAccount>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub debts: Vec<Debt>,
    #[serde(default, skip_serializing_if = "Positioning::is_empty")]
    pub positioning: Positioning,
}

/// Preferences that travel with the file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    pub base_currency: Currency,
    /// BCP 47 language tag of the interface, e.g. `en` or `bg`.
    pub language: String,
    /// ISO 3166 country of tax residency, e.g. `BG`.
    pub tax_residency: String,
}

impl Vault {
    pub fn new(settings: Settings) -> Self {
        let ledger = Ledger::new(settings.base_currency.clone());
        Self { settings, ledger, plan: Plan::default(), prices: PriceBook::default(), private: Vec::new(), banks: Vec::new(), debts: Vec::new(), positioning: Positioning::default() }
    }
}

/// Argon2id cost. The default suits a laptop; tests use cheaper settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KdfParams {
    pub memory_kib: u32,
    pub iterations: u32,
    pub lanes: u32,
}

impl Default for KdfParams {
    fn default() -> Self {
        Self { memory_kib: 64 * 1024, iterations: 3, lanes: 1 }
    }
}

const KEY_BYTES: usize = 32 + 16 + 12;

/// A key derived from the password. Kept in memory while a file is open so
/// that saving does not repeat the deliberately slow key derivation.
#[derive(Clone)]
pub struct SealingKey {
    key: [u8; 32],
    salt: [u8; 16],
    params: KdfParams,
}

impl std::fmt::Debug for SealingKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SealingKey").field("params", &self.params).finish_non_exhaustive()
    }
}

impl SealingKey {
    /// Derives a key for a new file, with a fresh random salt.
    pub fn derive(password: &str, params: KdfParams) -> Result<Self> {
        let mut salt = [0u8; 16];
        OsRng.fill_bytes(&mut salt);
        Ok(Self { key: derive_key(password, &salt, params)?, salt, params })
    }

    /// The key with its salt and settings, so an open file can be resumed
    /// without the password. Treat these bytes like the password itself.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(KEY_BYTES);
        out.extend_from_slice(&self.key);
        out.extend_from_slice(&self.salt);
        for value in [self.params.memory_kib, self.params.iterations, self.params.lanes] {
            out.extend_from_slice(&value.to_le_bytes());
        }
        out
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        if bytes.len() != KEY_BYTES {
            return Err(Error::Decrypt);
        }
        let u32_at = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().expect("4 bytes"));
        Ok(Self {
            key: bytes[..32].try_into().expect("32 bytes"),
            salt: bytes[32..48].try_into().expect("16 bytes"),
            params: KdfParams { memory_kib: u32_at(48), iterations: u32_at(52), lanes: u32_at(56) },
        })
    }

    /// Whether `password` is the one this key was derived from.
    pub fn matches(&self, password: &str) -> Result<bool> {
        Ok(derive_key(password, &self.salt, self.params)? == self.key)
    }
}

pub fn seal(vault: &Vault, password: &str, params: KdfParams) -> Result<Vec<u8>> {
    seal_with(vault, &SealingKey::derive(password, params)?)
}

/// Encrypts with an already derived key and a fresh nonce.
pub fn seal_with(vault: &Vault, key: &SealingKey) -> Result<Vec<u8>> {
    let mut nonce = [0u8; 12];
    OsRng.fill_bytes(&mut nonce);

    let mut header = Vec::with_capacity(HEADER_LEN);
    header.extend_from_slice(MAGIC);
    header.extend_from_slice(&FORMAT_VERSION.to_le_bytes());
    for value in [key.params.memory_kib, key.params.iterations, key.params.lanes] {
        header.extend_from_slice(&value.to_le_bytes());
    }
    header.extend_from_slice(&key.salt);
    header.extend_from_slice(&nonce);

    let cipher = Aes256Gcm::new_from_slice(&key.key).map_err(|e| Error::Crypto(e.to_string()))?;
    let plain = serde_json::to_vec(vault)?;
    let sealed = cipher
        .encrypt(Nonce::from_slice(&nonce), Payload { msg: &plain, aad: &header })
        .map_err(|e| Error::Crypto(e.to_string()))?;

    header.extend_from_slice(&sealed);
    Ok(header)
}

pub fn open(bytes: &[u8], password: &str) -> Result<Vault> {
    unlock(bytes, password).map(|(vault, _)| vault)
}

/// Decrypts a file and returns the key for saving it again.
pub fn unlock(bytes: &[u8], password: &str) -> Result<(Vault, SealingKey)> {
    let (params, salt) = read_header(bytes)?;
    let key = SealingKey { key: derive_key(password, &salt, params)?, salt, params };
    Ok((decrypt(bytes, &key)?, key))
}

/// Decrypts a file with a key kept from an earlier unlock. Fails when the
/// file was sealed with another password.
pub fn unlock_with_key(bytes: &[u8], key: &SealingKey) -> Result<Vault> {
    let (params, salt) = read_header(bytes)?;
    if params != key.params || salt != key.salt {
        return Err(Error::Decrypt);
    }
    decrypt(bytes, key)
}

fn read_header(bytes: &[u8]) -> Result<(KdfParams, [u8; 16])> {
    if bytes.len() < HEADER_LEN || &bytes[..7] != MAGIC {
        return Err(Error::NotInvestFile);
    }
    let version = u16::from_le_bytes([bytes[7], bytes[8]]);
    if version != FORMAT_VERSION {
        return Err(Error::UnsupportedVersion(version));
    }
    let u32_at = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().expect("4 bytes"));
    let params = KdfParams { memory_kib: u32_at(9), iterations: u32_at(13), lanes: u32_at(17) };
    if params.memory_kib > MAX_MEMORY_KIB || params.iterations > MAX_ITERATIONS || params.lanes > 16 {
        return Err(Error::Decrypt);
    }
    Ok((params, bytes[21..37].try_into().expect("16 bytes")))
}

fn decrypt(bytes: &[u8], key: &SealingKey) -> Result<Vault> {
    let (header, sealed) = bytes.split_at(HEADER_LEN);
    let nonce = &header[37..49];
    let cipher = Aes256Gcm::new_from_slice(&key.key).map_err(|e| Error::Crypto(e.to_string()))?;
    let plain = cipher
        .decrypt(Nonce::from_slice(nonce), Payload { msg: sealed, aad: header })
        .map_err(|_| Error::Decrypt)?;
    let mut vault: Vault = serde_json::from_slice(&plain)?;
    crate::positioning::set_bank_apart(&mut vault);
    Ok(vault)
}

fn derive_key(password: &str, salt: &[u8], params: KdfParams) -> Result<[u8; 32]> {
    let params = Params::new(params.memory_kib, params.iterations, params.lanes, Some(32))
        .map_err(|_| Error::Decrypt)?;
    let mut key = [0u8; 32];
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(password.as_bytes(), salt, &mut key)
        .map_err(|e| Error::Crypto(e.to_string()))?;
    Ok(key)
}
