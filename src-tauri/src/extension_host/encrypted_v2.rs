//! M2 · Public Encrypted Registry v2, Device Identity & Hybrid Envelope Encryption.
#![allow(dead_code)] // M2 protocol primitives consumed across M2.7/M4/M5 and cross-repo vector tests.
//!
//! Cryptographic contract (shared byte-for-byte with Node.js publisher `v2-crypto.mjs`):
//! - Signing: Ed25519 over `b"bench-registry-v2-sig\n"` + canonical sorted compact JSON
//!   (with `signatureB64` omitted).
//! - Key Encapsulation: X25519 (RFC 7748 via `curve25519-dalek`) + HKDF-SHA256
//!   (info = `bench-v2-wrap|{sourceId}|{resourceId}|{revision}|{deviceId}`) + AES-256-GCM.
//! - Content Encryption: Fresh 32-byte random CEK + 12-byte random nonce per blob/revision,
//!   AES-256-GCM with AAD = `bench-v2-blob|{sourceId}|{resourceId}|{revision}|{kind}`.
//! - Anti-Rollback: Monotonic `revision: u64` persisted per `sourceId`; never decreases.
//! - Privacy: Public outer registry exposes ZERO plugin IDs, versions, names, or secrets.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
};

use aes_gcm::{
    aead::{Aead, KeyInit, Payload},
    Aes256Gcm, Nonce,
};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use chrono::{DateTime, Utc};
use curve25519_dalek::{constants::X25519_BASEPOINT, montgomery::MontgomeryPoint};
use ed25519_dalek::{Signature as EdSignature, Signer, SigningKey, Verifier, VerifyingKey};
use hkdf::Hkdf;
use rand::Rng;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

use crate::error::{AppError, AppResult};

pub const V2_SCHEMA_VERSION: u32 = 2;
pub const MAX_OUTER_REGISTRY_BYTES: usize = 2 * 1024 * 1024;
const SIG_DOMAIN_PREFIX: &[u8] = b"bench-registry-v2-sig\n";
const ROTATION_DOMAIN_PREFIX: &[u8] = b"bench-registry-v2-rotate\n";
const DEVICE_KEYRING_ACCOUNT: &str = "device-x25519.v1";

static WATERMARK_LOCK: Mutex<()> = Mutex::new(());

/// Validate an opaque encrypted blob resource ID (single safe path segment, no traversal or query).
pub fn is_valid_resource_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id != "."
        && id != ".."
        && !id.contains("..")
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DeviceEnvelope {
    pub device_id: String,
    pub epk_b64: String,
    pub nonce_b64: String,
    pub wrapped_key_b64: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EncryptedBlobRef {
    pub resource_id: String,
    pub sha256: String,
    pub size: u64,
    pub nonce_b64: String,
    pub envelopes: Vec<DeviceEnvelope>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct KeyRotationV2 {
    pub new_public_key_b64: String,
    pub effective_from_revision: u64,
    pub signed_by_old_key_b64: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OuterRegistryV2 {
    pub schema_version: u32,
    pub source_id: String,
    pub revision: u64,
    pub expires_at: String,
    pub catalog_blob: EncryptedBlobRef,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key_rotation: Option<KeyRotationV2>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signature_b64: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct InnerVersionV2 {
    pub version: String,
    pub platforms: Vec<String>,
    pub engines_bench: String,
    pub plaintext_sha256: String,
    pub plaintext_size: u64,
    pub package_blob: EncryptedBlobRef,
    #[serde(default)]
    pub yanked: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct InnerPluginV2 {
    pub id: String,
    pub display_en: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_zh: Option<String>,
    pub versions: Vec<InnerVersionV2>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct InnerRevocationV2 {
    pub id: String,
    pub version: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct InnerCatalogV2 {
    pub schema_version: u32,
    pub source_id: String,
    pub revision: u64,
    pub plugins: Vec<InnerPluginV2>,
    #[serde(default)]
    pub revoked: Vec<InnerRevocationV2>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DeviceEnrollRequest {
    pub device_id: String,
    pub public_key_b64: String,
    pub fingerprint_sha256: String,
    pub request_nonce: String,
    pub created_at: String,
    pub expires_at: String,
}

#[derive(Clone)]
pub struct DeviceKeypair {
    pub device_id: String,
    secret: Zeroizing<[u8; 32]>,
    pub public: [u8; 32],
}

impl DeviceKeypair {
    pub fn generate(device_id: impl Into<String>) -> Self {
        let mut secret = [0u8; 32];
        rand::rng().fill_bytes(&mut secret);
        Self::from_secret(device_id.into(), secret)
    }

    pub fn from_secret(device_id: String, secret: [u8; 32]) -> Self {
        let public = X25519_BASEPOINT.mul_clamped(secret).to_bytes();
        Self {
            device_id,
            secret: Zeroizing::new(secret),
            public,
        }
    }

    pub fn public_key_b64(&self) -> String {
        BASE64.encode(self.public)
    }

    pub fn fingerprint_sha256(&self) -> String {
        sha256_hex(&self.public)
    }

    pub fn export_enroll_request(&self, ttl_secs: i64) -> DeviceEnrollRequest {
        let now = Utc::now();
        let expires = now + chrono::Duration::seconds(ttl_secs.max(60));
        let mut nonce = [0u8; 16];
        rand::rng().fill_bytes(&mut nonce);
        DeviceEnrollRequest {
            device_id: self.device_id.clone(),
            public_key_b64: self.public_key_b64(),
            fingerprint_sha256: self.fingerprint_sha256(),
            request_nonce: hex_encode(&nonce),
            created_at: now.to_rfc3339(),
            expires_at: expires.to_rfc3339(),
        }
    }

    /// Persist device X25519 private key in OS Keychain (never touches React/logs/Git).
    #[allow(dead_code)] // Invoked by host device enrollment IPC in M2.3/M2.7.
    pub fn save_to_keyring(&self, app_identifier: &str) -> AppResult<()> {
        let entry = device_keyring_entry(app_identifier)?;
        let payload = format!("{}:{}", self.device_id, BASE64.encode(*self.secret));
        entry
            .set_password(&payload)
            .map_err(|_| AppError::internal("Unable to save device identity to secure storage."))
    }

    #[allow(dead_code)] // Invoked by host device unlock IPC in M2.3/M2.7.
    pub fn load_from_keyring(app_identifier: &str) -> AppResult<Option<Self>> {
        let entry = device_keyring_entry(app_identifier)?;
        let raw = match entry.get_password() {
            Ok(val) => Zeroizing::new(val),
            Err(keyring::Error::NoEntry) => return Ok(None),
            Err(_) => {
                return Err(AppError::internal(
                    "Unable to read device identity from secure storage.",
                ))
            }
        };
        let (device_id, secret_b64) = raw
            .split_once(':')
            .ok_or_else(|| AppError::internal("Corrupted device identity in secure storage."))?;
        let decoded = Zeroizing::new(
            BASE64
                .decode(secret_b64)
                .map_err(|_| AppError::internal("Corrupted device key encoding."))?,
        );
        let secret: [u8; 32] = decoded
            .as_slice()
            .try_into()
            .map_err(|_| AppError::internal("Invalid device key length."))?;
        Ok(Some(Self::from_secret(device_id.to_owned(), secret)))
    }
}

#[allow(dead_code)]
fn device_keyring_entry(app_identifier: &str) -> AppResult<keyring::Entry> {
    if app_identifier.is_empty()
        || app_identifier.len() > 128
        || !app_identifier
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-' | '_'))
    {
        return Err(AppError::invalid_input("Invalid application identifier."));
    }
    keyring::Entry::new(
        &format!("bench.ext-device.{app_identifier}"),
        DEVICE_KEYRING_ACCOUNT,
    )
    .map_err(|_| AppError::internal("Unable to access device secure storage."))
}

pub(super) fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    hex_encode(&digest)
}

fn hex_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

fn sort_json(value: Value) -> Value {
    match value {
        Value::Object(map) => {
            let sorted: BTreeMap<String, Value> =
                map.into_iter().map(|(k, v)| (k, sort_json(v))).collect();
            Value::Object(sorted.into_iter().collect())
        }
        Value::Array(arr) => Value::Array(arr.into_iter().map(sort_json).collect()),
        other => other,
    }
}

/// Deterministic signing bytes for OuterRegistryV2 (omits `signatureB64`, sorts keys recursively).
pub fn canonical_outer_signing_bytes(outer: &OuterRegistryV2) -> AppResult<Vec<u8>> {
    let mut val = serde_json::to_value(outer)
        .map_err(|e| AppError::internal(format!("serialize outer registry: {e}")))?;
    if let Value::Object(ref mut map) = val {
        map.remove("signatureB64");
    }
    let compact = sort_json(val).to_string();
    let mut out = Vec::with_capacity(SIG_DOMAIN_PREFIX.len() + compact.len());
    out.extend_from_slice(SIG_DOMAIN_PREFIX);
    out.extend_from_slice(compact.as_bytes());
    Ok(out)
}

pub fn sign_outer_registry(outer: &mut OuterRegistryV2, signing_key: &SigningKey) -> AppResult<()> {
    let bytes = canonical_outer_signing_bytes(outer)?;
    let sig = signing_key.sign(&bytes);
    outer.signature_b64 = Some(BASE64.encode(sig.to_bytes()));
    Ok(())
}

pub fn sign_key_rotation(
    source_id: &str,
    new_public_key: &[u8; 32],
    effective_from_revision: u64,
    old_signing_key: &SigningKey,
) -> KeyRotationV2 {
    let new_b64 = BASE64.encode(new_public_key);
    let msg = rotation_signing_bytes(source_id, &new_b64, effective_from_revision);
    let sig = old_signing_key.sign(&msg);
    KeyRotationV2 {
        new_public_key_b64: new_b64,
        effective_from_revision,
        signed_by_old_key_b64: BASE64.encode(sig.to_bytes()),
    }
}

fn rotation_signing_bytes(source_id: &str, new_pk_b64: &str, effective_rev: u64) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(ROTATION_DOMAIN_PREFIX);
    out.extend_from_slice(format!("{source_id}|{effective_rev}|{new_pk_b64}").as_bytes());
    out
}

/// Verify OuterRegistryV2: size limit, schema version, key rotation chain, Ed25519 signature,
/// monotonic revision watermark, and RFC 3339 expiry.
/// Returns the active trusted verifying key (which may be rotated if a valid keyRotation is present).
pub fn verify_outer_registry(
    raw_bytes: &[u8],
    trusted_root_pk: &[u8; 32],
    highest_trusted_revision: u64,
    now: DateTime<Utc>,
) -> AppResult<(OuterRegistryV2, [u8; 32])> {
    if raw_bytes.len() > MAX_OUTER_REGISTRY_BYTES {
        return Err(AppError::new(
            "V2_OUTER_TOO_LARGE",
            "Encrypted registry outer metadata exceeds size limit.",
        ));
    }
    let outer: OuterRegistryV2 = serde_json::from_slice(raw_bytes)
        .map_err(|_| AppError::new("V2_SCHEMA_INVALID", "Malformed v2 outer registry JSON."))?;
    if outer.schema_version != V2_SCHEMA_VERSION {
        return Err(AppError::new(
            "V2_SCHEMA_UNSUPPORTED",
            format!(
                "Unsupported v2 registry schema version: {}",
                outer.schema_version
            ),
        ));
    }
    if outer.source_id.trim().is_empty()
        || outer.source_id.len() > 128
        || !is_valid_resource_id(&outer.catalog_blob.resource_id)
        || !super::manifest::is_valid_sha256_hex(&outer.catalog_blob.sha256)
    {
        return Err(AppError::new(
            "V2_SCHEMA_INVALID",
            "Outer registry contains invalid sourceId or catalogBlob metadata.",
        ));
    }

    let root_vk = VerifyingKey::from_bytes(trusted_root_pk)
        .map_err(|_| AppError::new("V2_SIGNATURE_INVALID", "Invalid trusted root public key."))?;

    let active_pk = if let Some(rot) = &outer.key_rotation {
        let rot_sig_bytes = BASE64.decode(&rot.signed_by_old_key_b64).map_err(|_| {
            AppError::new(
                "V2_KEY_ROTATION_INVALID",
                "Invalid key rotation signature encoding.",
            )
        })?;
        let rot_sig = EdSignature::from_slice(&rot_sig_bytes).map_err(|_| {
            AppError::new(
                "V2_KEY_ROTATION_INVALID",
                "Invalid key rotation signature length.",
            )
        })?;
        let rot_msg = rotation_signing_bytes(
            &outer.source_id,
            &rot.new_public_key_b64,
            rot.effective_from_revision,
        );
        root_vk.verify(&rot_msg, &rot_sig).map_err(|_| {
            AppError::new(
                "V2_KEY_ROTATION_INVALID",
                "Key rotation is not signed by trusted root.",
            )
        })?;
        let new_pk_vec = BASE64.decode(&rot.new_public_key_b64).map_err(|_| {
            AppError::new(
                "V2_KEY_ROTATION_INVALID",
                "Invalid rotated public key encoding.",
            )
        })?;
        let new_pk: [u8; 32] = new_pk_vec.as_slice().try_into().map_err(|_| {
            AppError::new(
                "V2_KEY_ROTATION_INVALID",
                "Invalid rotated public key length.",
            )
        })?;
        if outer.revision >= rot.effective_from_revision {
            new_pk
        } else {
            *trusted_root_pk
        }
    } else {
        *trusted_root_pk
    };

    let active_vk = VerifyingKey::from_bytes(&active_pk)
        .map_err(|_| AppError::new("V2_SIGNATURE_INVALID", "Invalid active verifying key."))?;

    let sig_b64 = outer.signature_b64.as_deref().ok_or_else(|| {
        AppError::new("V2_SIGNATURE_INVALID", "Missing outer registry signature.")
    })?;
    let sig_bytes = BASE64
        .decode(sig_b64)
        .map_err(|_| AppError::new("V2_SIGNATURE_INVALID", "Invalid signature base64."))?;
    let sig = EdSignature::from_slice(&sig_bytes)
        .map_err(|_| AppError::new("V2_SIGNATURE_INVALID", "Invalid Ed25519 signature."))?;
    let msg = canonical_outer_signing_bytes(&outer)?;
    active_vk
        .verify(&msg, &sig)
        .map_err(|_| AppError::new("V2_SIGNATURE_INVALID", "Outer registry signature mismatch."))?;

    if outer.revision < highest_trusted_revision {
        return Err(AppError::new(
            "V2_ROLLBACK_DETECTED",
            format!(
                "Registry revision {} is lower than highest trusted revision {}.",
                outer.revision, highest_trusted_revision
            ),
        ));
    }

    let expires = DateTime::parse_from_rfc3339(&outer.expires_at)
        .map_err(|_| AppError::new("V2_CATALOG_EXPIRED", "Invalid expiresAt timestamp."))?
        .with_timezone(&Utc);
    if now > expires {
        return Err(AppError::new(
            "V2_CATALOG_EXPIRED",
            "Encrypted registry metadata has expired.",
        ));
    }

    Ok((outer, active_pk))
}

fn derive_wrap_key(
    shared_secret: &[u8; 32],
    source_id: &str,
    resource_id: &str,
    revision: u64,
    device_id: &str,
) -> AppResult<Zeroizing<[u8; 32]>> {
    let info = format!("bench-v2-wrap|{source_id}|{resource_id}|{revision}|{device_id}");
    let hk = Hkdf::<Sha256>::new(Some(b"bench-v2-hkdf-salt"), shared_secret);
    let mut okm = Zeroizing::new([0u8; 32]);
    hk.expand(info.as_bytes(), &mut *okm)
        .map_err(|_| AppError::internal("HKDF expansion failed."))?;
    Ok(okm)
}

fn blob_aad(source_id: &str, resource_id: &str, revision: u64, kind: &str) -> Vec<u8> {
    format!("bench-v2-blob|{source_id}|{resource_id}|{revision}|{kind}").into_bytes()
}

fn wrap_aad(source_id: &str, resource_id: &str, revision: u64, device_id: &str) -> Vec<u8> {
    format!("bench-v2-wrap|{source_id}|{resource_id}|{revision}|{device_id}").into_bytes()
}

/// Encrypt a plaintext payload with a fresh random CEK and wrap the CEK for each authorized device.
pub fn encrypt_blob_for_devices(
    plaintext: &[u8],
    source_id: &str,
    resource_id: &str,
    revision: u64,
    kind: &str,
    recipients: &[(&str, [u8; 32])],
) -> AppResult<(Vec<u8>, EncryptedBlobRef)> {
    let mut cek = Zeroizing::new([0u8; 32]);
    let mut blob_nonce = [0u8; 12];
    rand::rng().fill_bytes(&mut *cek);
    rand::rng().fill_bytes(&mut blob_nonce);

    let cipher = Aes256Gcm::new_from_slice(&*cek)
        .map_err(|_| AppError::internal("Failed to init AES-256-GCM."))?;
    let aad = blob_aad(source_id, resource_id, revision, kind);
    let ciphertext = cipher
        .encrypt(
            &Nonce::from(blob_nonce),
            Payload {
                msg: plaintext,
                aad: &aad,
            },
        )
        .map_err(|_| AppError::internal("Blob encryption failed."))?;

    let mut envelopes = Vec::with_capacity(recipients.len());
    for (device_id, recipient_pub) in recipients {
        let mut eph_secret = Zeroizing::new([0u8; 32]);
        let mut wrap_nonce = [0u8; 12];
        rand::rng().fill_bytes(&mut *eph_secret);
        rand::rng().fill_bytes(&mut wrap_nonce);

        let epk = X25519_BASEPOINT.mul_clamped(*eph_secret).to_bytes();
        let shared = Zeroizing::new(
            MontgomeryPoint(*recipient_pub)
                .mul_clamped(*eph_secret)
                .to_bytes(),
        );
        // RFC 7748 §6.1: reject low-order recipient keys producing an all-zero shared secret.
        if shared.iter().all(|&b| b == 0) {
            return Err(AppError::new(
                "V2_ENCRYPT_FAILED",
                "Rejected low-order recipient X25519 public key.",
            ));
        }
        let kek = derive_wrap_key(&shared, source_id, resource_id, revision, device_id)?;
        let wrap_cipher = Aes256Gcm::new_from_slice(&*kek)
            .map_err(|_| AppError::internal("Failed to init wrap cipher."))?;
        let w_aad = wrap_aad(source_id, resource_id, revision, device_id);
        let wrapped = wrap_cipher
            .encrypt(
                &Nonce::from(wrap_nonce),
                Payload {
                    msg: &*cek,
                    aad: &w_aad,
                },
            )
            .map_err(|_| AppError::internal("CEK wrapping failed."))?;
        envelopes.push(DeviceEnvelope {
            device_id: (*device_id).to_owned(),
            epk_b64: BASE64.encode(epk),
            nonce_b64: BASE64.encode(wrap_nonce),
            wrapped_key_b64: BASE64.encode(wrapped),
        });
    }

    let blob_ref = EncryptedBlobRef {
        resource_id: resource_id.to_owned(),
        sha256: sha256_hex(&ciphertext),
        size: ciphertext.len() as u64,
        nonce_b64: BASE64.encode(blob_nonce),
        envelopes,
    };
    Ok((ciphertext, blob_ref))
}

/// Verify ciphertext digest/size, unwrap CEK for `device`, and authenticate-decrypt the blob.
pub fn decrypt_blob_for_device(
    ciphertext: &[u8],
    blob_ref: &EncryptedBlobRef,
    source_id: &str,
    revision: u64,
    kind: &str,
    device: &DeviceKeypair,
) -> AppResult<Zeroizing<Vec<u8>>> {
    if ciphertext.len() as u64 != blob_ref.size || sha256_hex(ciphertext) != blob_ref.sha256 {
        return Err(AppError::new(
            "V2_CIPHERTEXT_DIGEST_MISMATCH",
            "Encrypted blob size or SHA-256 digest does not match signed metadata.",
        ));
    }
    let env = blob_ref
        .envelopes
        .iter()
        .find(|e| e.device_id == device.device_id)
        .ok_or_else(|| {
            AppError::new(
                "V2_DEVICE_NOT_AUTHORIZED",
                "This device is not authorized to decrypt this resource.",
            )
        })?;

    let epk_vec = BASE64
        .decode(&env.epk_b64)
        .map_err(|_| AppError::new("V2_DECRYPT_FAILED", "Invalid ephemeral public key."))?;
    let epk: [u8; 32] = epk_vec
        .as_slice()
        .try_into()
        .map_err(|_| AppError::new("V2_DECRYPT_FAILED", "Invalid ephemeral key length."))?;
    let wrap_nonce_vec = BASE64
        .decode(&env.nonce_b64)
        .map_err(|_| AppError::new("V2_DECRYPT_FAILED", "Invalid wrap nonce."))?;
    let wrap_nonce: [u8; 12] = wrap_nonce_vec
        .as_slice()
        .try_into()
        .map_err(|_| AppError::new("V2_DECRYPT_FAILED", "Invalid wrap nonce length."))?;
    let wrapped = BASE64
        .decode(&env.wrapped_key_b64)
        .map_err(|_| AppError::new("V2_DECRYPT_FAILED", "Invalid wrapped key."))?;

    let shared = Zeroizing::new(MontgomeryPoint(epk).mul_clamped(*device.secret).to_bytes());
    // RFC 7748 §6.1: abort if X25519 produces the all-zero low-order shared secret.
    if shared.iter().all(|&b| b == 0) {
        return Err(AppError::new(
            "V2_DECRYPT_FAILED",
            "Rejected low-order ephemeral X25519 public key.",
        ));
    }
    let kek = derive_wrap_key(
        &shared,
        source_id,
        &blob_ref.resource_id,
        revision,
        &device.device_id,
    )?;
    let wrap_cipher = Aes256Gcm::new_from_slice(&*kek)
        .map_err(|_| AppError::new("V2_DECRYPT_FAILED", "Wrap cipher init failed."))?;
    let w_aad = wrap_aad(
        source_id,
        &blob_ref.resource_id,
        revision,
        &device.device_id,
    );
    let cek_vec = Zeroizing::new(
        wrap_cipher
            .decrypt(
                &Nonce::from(wrap_nonce),
                Payload {
                    msg: &wrapped,
                    aad: &w_aad,
                },
            )
            .map_err(|_| {
                AppError::new(
                    "V2_DECRYPT_FAILED",
                    "Failed to unwrap content key (wrong key or context mismatch).",
                )
            })?,
    );
    let cek: Zeroizing<[u8; 32]> =
        Zeroizing::new(cek_vec.as_slice().try_into().map_err(|_| {
            AppError::new("V2_DECRYPT_FAILED", "Unwrapped CEK has invalid length.")
        })?);

    let blob_nonce_vec = BASE64
        .decode(&blob_ref.nonce_b64)
        .map_err(|_| AppError::new("V2_DECRYPT_FAILED", "Invalid blob nonce."))?;
    let blob_nonce: [u8; 12] = blob_nonce_vec
        .as_slice()
        .try_into()
        .map_err(|_| AppError::new("V2_DECRYPT_FAILED", "Invalid blob nonce length."))?;
    let cipher = Aes256Gcm::new_from_slice(&*cek)
        .map_err(|_| AppError::new("V2_DECRYPT_FAILED", "Blob cipher init failed."))?;
    let aad = blob_aad(source_id, &blob_ref.resource_id, revision, kind);
    let plaintext = cipher
        .decrypt(
            &Nonce::from(blob_nonce),
            Payload {
                msg: ciphertext,
                aad: &aad,
            },
        )
        .map_err(|_| {
            AppError::new(
                "V2_DECRYPT_FAILED",
                "Authenticated decryption failed (tampered or truncated ciphertext).",
            )
        })?;
    Ok(Zeroizing::new(plaintext))
}

/// Persistent per-source highest trusted revision watermark (anti-rollback across offline restarts).
pub struct RevisionWatermarkStore {
    path: PathBuf,
}

impl RevisionWatermarkStore {
    pub fn new(records_root: &Path) -> Self {
        Self {
            path: records_root.join("v2-revision-watermarks.json"),
        }
    }

    pub fn load_all(&self) -> AppResult<BTreeMap<String, u64>> {
        match fs::read(&self.path) {
            Ok(raw) => serde_json::from_slice(&raw)
                .map_err(|_| AppError::internal("Corrupted v2 revision watermark store.")),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(BTreeMap::new()),
            Err(e) => Err(AppError::io(format!("read v2 watermarks: {e}"))),
        }
    }

    pub fn highest_for(&self, source_id: &str) -> AppResult<u64> {
        Ok(self.load_all()?.get(source_id).copied().unwrap_or(0))
    }

    /// Monotonically raise the trusted revision watermark. Rejects any attempt to lower it.
    pub fn advance(&self, source_id: &str, revision: u64) -> AppResult<()> {
        let _lock = WATERMARK_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut map = self.load_all()?;
        let current = map.get(source_id).copied().unwrap_or(0);
        if revision < current {
            return Err(AppError::new(
                "V2_ROLLBACK_DETECTED",
                "Cannot lower highest trusted revision watermark.",
            ));
        }
        if revision == current {
            return Ok(());
        }
        map.insert(source_id.to_owned(), revision);
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| AppError::io(format!("create watermark dir: {e}")))?;
        }
        let bytes = serde_json::to_vec_pretty(&map)
            .map_err(|e| AppError::internal(format!("serialize v2 watermarks: {e}")))?;
        crate::persistence::atomic_write(&self.path, &bytes)
            .map_err(|e| AppError::io(format!("write v2 watermarks: {e}")))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_signing_key(seed: u8) -> SigningKey {
        SigningKey::from_bytes(&[seed; 32])
    }

    #[test]
    fn end_to_end_two_devices_encrypt_verify_decrypt_revoke_and_rotate() {
        let root_sk = test_signing_key(7);
        let root_pk = root_sk.verifying_key().to_bytes();
        let dev_a = DeviceKeypair::generate("dev-mac-a");
        let dev_b = DeviceKeypair::generate("dev-win-b");
        let recovery = DeviceKeypair::generate("recovery-offline");

        let enroll_a = dev_a.export_enroll_request(3600);
        assert_eq!(enroll_a.fingerprint_sha256, dev_a.fingerprint_sha256());

        let inner = InnerCatalogV2 {
            schema_version: 2,
            source_id: "src-private-1".into(),
            revision: 1,
            plugins: vec![InnerPluginV2 {
                id: "token-calculator".into(),
                display_en: "Token Calculator".into(),
                display_zh: Some("Token 计算器".into()),
                versions: vec![],
            }],
            revoked: vec![],
        };
        let inner_bytes = serde_json::to_vec(&inner).unwrap();
        let (ct, blob_ref) = encrypt_blob_for_devices(
            &inner_bytes,
            "src-private-1",
            "blob-cat-001",
            1,
            "catalog",
            &[
                (&dev_a.device_id, dev_a.public),
                (&dev_b.device_id, dev_b.public),
                (&recovery.device_id, recovery.public),
            ],
        )
        .unwrap();

        let now = Utc::now();
        let mut outer = OuterRegistryV2 {
            schema_version: 2,
            source_id: "src-private-1".into(),
            revision: 1,
            expires_at: (now + chrono::Duration::days(7)).to_rfc3339(),
            catalog_blob: blob_ref,
            key_rotation: None,
            signature_b64: None,
        };
        sign_outer_registry(&mut outer, &root_sk).unwrap();
        let outer_raw = serde_json::to_vec(&outer).unwrap();

        // Public surface leaks ZERO plugin names or IDs.
        let public_str = String::from_utf8_lossy(&outer_raw);
        assert!(!public_str.contains("token-calculator"));
        assert!(!public_str.contains("Token Calculator"));

        // Verify outer & decrypt on both devices.
        let (verified_outer, active_pk) =
            verify_outer_registry(&outer_raw, &root_pk, 0, now).unwrap();
        assert_eq!(active_pk, root_pk);
        let dec_a = decrypt_blob_for_device(
            &ct,
            &verified_outer.catalog_blob,
            &verified_outer.source_id,
            verified_outer.revision,
            "catalog",
            &dev_a,
        )
        .unwrap();
        let dec_b = decrypt_blob_for_device(
            &ct,
            &verified_outer.catalog_blob,
            &verified_outer.source_id,
            verified_outer.revision,
            "catalog",
            &dev_b,
        )
        .unwrap();
        assert_eq!(*dec_a, inner_bytes);
        assert_eq!(*dec_b, inner_bytes);

        // Unauthorized device fails with V2_DEVICE_NOT_AUTHORIZED.
        let rogue = DeviceKeypair::generate("dev-rogue");
        assert_eq!(
            decrypt_blob_for_device(
                &ct,
                &verified_outer.catalog_blob,
                &verified_outer.source_id,
                verified_outer.revision,
                "catalog",
                &rogue,
            )
            .unwrap_err()
            .code,
            "V2_DEVICE_NOT_AUTHORIZED"
        );

        // Tampered ciphertext rejected before decrypt.
        let mut bad_ct = ct.clone();
        bad_ct[0] ^= 0xff;
        assert_eq!(
            decrypt_blob_for_device(
                &bad_ct,
                &verified_outer.catalog_blob,
                &verified_outer.source_id,
                verified_outer.revision,
                "catalog",
                &dev_a,
            )
            .unwrap_err()
            .code,
            "V2_CIPHERTEXT_DIGEST_MISMATCH"
        );

        // Wrong context (revision / kind) rejected.
        assert_eq!(
            decrypt_blob_for_device(
                &ct,
                &verified_outer.catalog_blob,
                &verified_outer.source_id,
                verified_outer.revision + 1,
                "catalog",
                &dev_a,
            )
            .unwrap_err()
            .code,
            "V2_DECRYPT_FAILED"
        );

        // Revoke dev_a & rotate root key in revision 2.
        let new_sk = test_signing_key(99);
        let new_pk = new_sk.verifying_key().to_bytes();
        let rotation = sign_key_rotation("src-private-1", &new_pk, 2, &root_sk);

        let (ct2, blob_ref2) = encrypt_blob_for_devices(
            &inner_bytes,
            "src-private-1",
            "blob-cat-002",
            2,
            "catalog",
            &[
                (&dev_b.device_id, dev_b.public),
                (&recovery.device_id, recovery.public),
            ],
        )
        .unwrap();
        let mut outer2 = OuterRegistryV2 {
            schema_version: 2,
            source_id: "src-private-1".into(),
            revision: 2,
            expires_at: (now + chrono::Duration::days(7)).to_rfc3339(),
            catalog_blob: blob_ref2,
            key_rotation: Some(rotation),
            signature_b64: None,
        };
        sign_outer_registry(&mut outer2, &new_sk).unwrap();
        let outer2_raw = serde_json::to_vec(&outer2).unwrap();

        let (v2, rotated_pk) = verify_outer_registry(&outer2_raw, &root_pk, 1, now).unwrap();
        assert_eq!(rotated_pk, new_pk);

        // Device A is revoked; Device B still decrypts.
        assert_eq!(
            decrypt_blob_for_device(
                &ct2,
                &v2.catalog_blob,
                "src-private-1",
                2,
                "catalog",
                &dev_a
            )
            .unwrap_err()
            .code,
            "V2_DEVICE_NOT_AUTHORIZED"
        );
        assert_eq!(
            *decrypt_blob_for_device(
                &ct2,
                &v2.catalog_blob,
                "src-private-1",
                2,
                "catalog",
                &dev_b
            )
            .unwrap(),
            inner_bytes
        );

        // Replay of old revision 1 is rejected once watermark is at 2.
        assert_eq!(
            verify_outer_registry(&outer_raw, &root_pk, 2, now)
                .unwrap_err()
                .code,
            "V2_ROLLBACK_DETECTED"
        );

        // Expired metadata is rejected.
        let future = now + chrono::Duration::days(30);
        assert_eq!(
            verify_outer_registry(&outer2_raw, &root_pk, 2, future)
                .unwrap_err()
                .code,
            "V2_CATALOG_EXPIRED"
        );

        // Unknown root cannot take over.
        let fake_pk = test_signing_key(42).verifying_key().to_bytes();
        assert_eq!(
            verify_outer_registry(&outer2_raw, &fake_pk, 0, now)
                .unwrap_err()
                .code,
            "V2_KEY_ROTATION_INVALID"
        );
    }

    #[test]
    fn watermark_store_persists_and_blocks_rollback() {
        let dir = std::env::temp_dir().join(format!("bench-v2-wm-{}", uuid::Uuid::new_v4()));
        let store = RevisionWatermarkStore::new(&dir);
        assert_eq!(store.highest_for("src-1").unwrap(), 0);
        store.advance("src-1", 5).unwrap();
        assert_eq!(store.highest_for("src-1").unwrap(), 5);
        assert_eq!(
            store.advance("src-1", 4).unwrap_err().code,
            "V2_ROLLBACK_DETECTED"
        );
        assert_eq!(store.highest_for("src-1").unwrap(), 5);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rejects_low_order_x25519_keys_and_invalid_resource_ids() {
        let dev = DeviceKeypair::generate("dev-low-order");
        // Encrypting to an all-zero low-order public key must fail (RFC 7748 §6.1).
        let err = encrypt_blob_for_devices(
            b"secret",
            "src-1",
            "blob-1",
            1,
            "catalog",
            &[("dev-zero", [0u8; 32])],
        )
        .unwrap_err();
        assert_eq!(err.code, "V2_ENCRYPT_FAILED");

        // Decrypting an envelope carrying an all-zero ephemeral public key must fail.
        let (ct, mut blob_ref) = encrypt_blob_for_devices(
            b"secret",
            "src-1",
            "blob-1",
            1,
            "catalog",
            &[(&dev.device_id, dev.public)],
        )
        .unwrap();
        blob_ref.envelopes[0].epk_b64 = BASE64.encode([0u8; 32]);
        let err = decrypt_blob_for_device(&ct, &blob_ref, "src-1", 1, "catalog", &dev).unwrap_err();
        assert_eq!(err.code, "V2_DECRYPT_FAILED");

        // Resource ID validation blocks traversal and query injection.
        assert!(is_valid_resource_id("blob-cat_001.enc"));
        for bad in [
            "",
            ".",
            "..",
            "../secret",
            "a/b",
            "a\\b",
            "blob?x=1",
            "blob#1",
        ] {
            assert!(
                !is_valid_resource_id(bad),
                "expected `{bad}` to be rejected"
            );
        }
    }

    #[test]
    fn cross_language_node_vector_interop_when_provided() {
        let Ok(vector_path) = std::env::var("BENCH_V2_VECTOR_PATH") else {
            return;
        };
        let raw = fs::read_to_string(&vector_path).expect("read vector json");
        let v: serde_json::Value = serde_json::from_str(&raw).expect("parse vector json");
        let root_pk: [u8; 32] = BASE64
            .decode(v["rootPublicKeyB64"].as_str().unwrap())
            .unwrap()
            .try_into()
            .unwrap();
        let dev_a_sec: [u8; 32] = BASE64
            .decode(v["deviceA"]["privateKeyB64"].as_str().unwrap())
            .unwrap()
            .try_into()
            .unwrap();
        let dev_a = DeviceKeypair::from_secret(
            v["deviceA"]["deviceId"].as_str().unwrap().to_owned(),
            dev_a_sec,
        );
        assert_eq!(
            dev_a.public_key_b64(),
            v["deviceA"]["publicKeyB64"].as_str().unwrap()
        );

        let outer_raw = v["outerJson"].as_str().unwrap().as_bytes();
        let now = DateTime::parse_from_rfc3339(v["nowIso"].as_str().unwrap())
            .unwrap()
            .with_timezone(&Utc);
        let (outer, active_pk) = verify_outer_registry(outer_raw, &root_pk, 0, now).unwrap();
        assert_eq!(active_pk, root_pk);

        let ct = BASE64
            .decode(v["catalogCiphertextB64"].as_str().unwrap())
            .unwrap();
        let decrypted = decrypt_blob_for_device(
            &ct,
            &outer.catalog_blob,
            &outer.source_id,
            outer.revision,
            "catalog",
            &dev_a,
        )
        .unwrap();
        let expected_plain = v["expectedCatalogJson"].as_str().unwrap().as_bytes();
        assert_eq!(*decrypted, expected_plain);

        // Unauthorized device B from Node vector must fail with V2_DEVICE_NOT_AUTHORIZED.
        let dev_b_sec: [u8; 32] = BASE64
            .decode(v["unauthorizedDevice"]["privateKeyB64"].as_str().unwrap())
            .unwrap()
            .try_into()
            .unwrap();
        let dev_b = DeviceKeypair::from_secret(
            v["unauthorizedDevice"]["deviceId"]
                .as_str()
                .unwrap()
                .to_owned(),
            dev_b_sec,
        );
        assert_eq!(
            decrypt_blob_for_device(
                &ct,
                &outer.catalog_blob,
                &outer.source_id,
                outer.revision,
                "catalog",
                &dev_b,
            )
            .unwrap_err()
            .code,
            "V2_DEVICE_NOT_AUTHORIZED"
        );
    }
}
