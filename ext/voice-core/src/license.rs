//! Offline Ed25519 licensing and OS-backed secure storage (Keychain / Credential Manager).
//!
//! Security rules (Section 3.4):
//! - Ed25519 verification exclusively against the canonical JSON payload in Section 2C.
//! - Active license tokens are stored in OS-backed secure storage (`keyring`).
//! - Never commit private signing keys. The default public key constant is a clearly
//!   marked placeholder (`REPLACE_WITH_PRODUCTION_KEY`) that can be replaced via build-time
//!   config or `KOTOVOX_LICENSE_PUBKEY_HEX`.

use base64::Engine as _;
use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};

/// Placeholder service name matching `APP_SLUG`.
const KEYRING_SERVICE: &str = "com.example.kotovox";
const KEYRING_LICENSE_USER: &str = "license_token";

/// Placeholder production Ed25519 public key (hex-encoded 32 bytes).
/// Replace before shipping commercial builds.
pub const EMBEDDED_LICENSE_PUBKEY_HEX: &str = "REPLACE_WITH_PRODUCTION_KEY";

/// Expected `app` claim matching `APP_SLUG`.
pub const EXPECTED_APP_SLUG: &str = "kotovox";

/// Canonical UTF-8 JSON payload signed with Ed25519 (Section 2C).
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct LicensePayload {
    pub license_id: String,
    pub tier: String,
    pub issued_at: String,
    pub expires_at: Option<String>,
    pub app: String,
}

/// Active entitlement state returned to TSX and native hosts.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct EntitlementState {
    pub tier: String,
    pub free_model_id: Option<String>,
    pub expires_at: Option<String>,
}

impl Default for EntitlementState {
    fn default() -> Self {
        Self {
            tier: "free".to_string(),
            free_model_id: None,
            expires_at: None,
        }
    }
}

/// Resolves the configured 32-byte Ed25519 verifying key from env or embedded constant.
fn configured_public_key_hex() -> String {
    if let Ok(val) = std::env::var("KOTOVOX_LICENSE_PUBKEY_HEX") {
        let trimmed = val.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    EMBEDDED_LICENSE_PUBKEY_HEX.to_string()
}

/// Parses a hex-encoded 32-byte Ed25519 verifying key.
pub fn parse_verifying_key(hex_key: &str) -> Result<VerifyingKey, String> {
    if hex_key == "REPLACE_WITH_PRODUCTION_KEY" {
        return Err(
            "Production Ed25519 license public key is not configured yet (set KOTOVOX_LICENSE_PUBKEY_HEX or replace EMBEDDED_LICENSE_PUBKEY_HEX)".to_string(),
        );
    }
    let bytes = hex::decode(hex_key.trim())
        .map_err(|e| format!("Invalid Ed25519 public key hex: {e}"))?;
    let arr: [u8; 32] = bytes
        .try_into()
        .map_err(|_| "Ed25519 public key must be exactly 32 bytes".to_string())?;
    VerifyingKey::from_bytes(&arr)
        .map_err(|e| format!("Invalid Ed25519 verifying key: {e}"))
}

/// Verifies a signed token formatted as `<base64url(canonical_json)>.<base64url(ed25519_sig)>`.
pub fn verify_token_with_key(
    token: &str,
    verifying_key: &VerifyingKey,
) -> Result<LicensePayload, String> {
    let trimmed = token.trim();
    let (payload_b64, sig_b64) = trimmed
        .split_once('.')
        .ok_or_else(|| "License token must use '<payload>.<signature>' format".to_string())?;
    if sig_b64.contains('.') {
        return Err("License token contains unexpected extra segments".to_string());
    }

    let engine = base64::engine::general_purpose::URL_SAFE_NO_PAD;
    let payload_bytes = engine
        .decode(payload_b64)
        .or_else(|_| base64::engine::general_purpose::URL_SAFE.decode(payload_b64))
        .map_err(|e| format!("Invalid base64url license payload: {e}"))?;
    let sig_bytes = engine
        .decode(sig_b64)
        .or_else(|_| base64::engine::general_purpose::URL_SAFE.decode(sig_b64))
        .map_err(|e| format!("Invalid base64url license signature: {e}"))?;

    let sig_arr: [u8; 64] = sig_bytes
        .try_into()
        .map_err(|_| "Ed25519 signature must be exactly 64 bytes".to_string())?;
    let signature = Signature::from_bytes(&sig_arr);

    verifying_key
        .verify(&payload_bytes, &signature)
        .map_err(|_| "License signature verification failed".to_string())?;

    let payload: LicensePayload = serde_json::from_slice(&payload_bytes)
        .map_err(|e| format!("Invalid license payload JSON: {e}"))?;
    let canonical = serde_json::to_vec(&payload)
        .map_err(|e| format!("Failed to canonicalize license payload: {e}"))?;
    if canonical != payload_bytes {
        return Err("License payload is not in canonical JSON form".to_string());
    }

    if payload.app != EXPECTED_APP_SLUG {
        return Err(format!(
            "License is not valid for this application (expected '{}')",
            EXPECTED_APP_SLUG
        ));
    }
    if payload.tier != "pro" && payload.tier != "free" {
        return Err(format!("Unsupported license tier '{}'", payload.tier));
    }
    if let Some(exp) = &payload.expires_at {
        if is_iso8601_expired(exp) {
            return Err("License token has expired".to_string());
        }
    }

    Ok(payload)
}

/// Checks if an ISO-8601 UTC timestamp (`YYYY-MM-DDTHH:MM:SSZ` or `YYYY-MM-DD`) is in the past.
fn is_iso8601_expired(ts: &str) -> bool {
    let Some(exp_epoch) = parse_iso8601_utc(ts) else {
        // Reject unparseable expiry strings conservatively as expired.
        return true;
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    now > exp_epoch
}

fn parse_iso8601_utc(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    if b.len() < 10
        || b[4] != b'-'
        || b[7] != b'-'
        || !b[0..4].iter().all(u8::is_ascii_digit)
        || !b[5..7].iter().all(u8::is_ascii_digit)
        || !b[8..10].iter().all(u8::is_ascii_digit)
    {
        return None;
    }
    let year = s[0..4].parse::<i64>().ok()?;
    let month = s[5..7].parse::<u32>().ok()?;
    let day = s[8..10].parse::<u32>().ok()?;
    if !(1..=12).contains(&month) || day == 0 || day > days_in_month(year, month) {
        return None;
    }
    let days = days_from_civil(year, month, day);
    if b.len() == 10 {
        return Some(days * 86_400 + 23 * 3_600 + 59 * 60 + 59);
    }
    if !matches!(b[10], b'T' | b' ') || b.len() < 20 {
        return None;
    }
    if b[13] != b':' || b[16] != b':' {
        return None;
    }
    if !b[11..13].iter().all(u8::is_ascii_digit)
        || !b[14..16].iter().all(u8::is_ascii_digit)
        || !b[17..19].iter().all(u8::is_ascii_digit)
    {
        return None;
    }
    let hour = s[11..13].parse::<i64>().ok()?;
    let min = s[14..16].parse::<i64>().ok()?;
    let sec = s[17..19].parse::<i64>().ok()?;
    if hour > 23 || min > 59 || sec > 59 {
        return None;
    }
    let mut pos = 19;
    if b.get(pos) == Some(&b'.') {
        pos += 1;
        let start = pos;
        while b.get(pos).is_some_and(u8::is_ascii_digit) {
            pos += 1;
        }
        if pos == start {
            return None;
        }
    }
    let offset_secs: i64 = match b.get(pos) {
        Some(b'Z') if pos + 1 == b.len() => 0,
        Some(&sign @ (b'+' | b'-')) if pos + 6 == b.len() && b[pos + 3] == b':' => {
            let hh = s[pos + 1..pos + 3].parse::<i64>().ok()?;
            let mm = s[pos + 4..pos + 6].parse::<i64>().ok()?;
            if hh > 23 || mm > 59 {
                return None;
            }
            let magnitude = hh * 3_600 + mm * 60;
            if sign == b'+' { magnitude } else { -magnitude }
        }
        _ => return None,
    };
    Some(days * 86_400 + hour * 3_600 + min * 60 + sec - offset_secs)
}

fn days_in_month(year: i64, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
            if leap { 29 } else { 28 }
        }
        _ => 0,
    }
}

/// Howard Hinnant's civil-from-days inverse: days since 1970-01-01.
fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m = m as i64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Stores the verified license token in OS-backed secure storage.
pub fn store_license_token(token: &str) -> Result<(), String> {
    let entry = keyring::Entry::new(KEYRING_SERVICE, KEYRING_LICENSE_USER)
        .map_err(|e| format!("Keychain unavailable: {e}"))?;
    entry
        .set_password(token)
        .map_err(|e| format!("Failed to save license to secure storage: {e}"))
}

/// Loads a previously saved license token from OS-backed secure storage.
pub fn load_license_token() -> Option<String> {
    let entry = keyring::Entry::new(KEYRING_SERVICE, KEYRING_LICENSE_USER).ok()?;
    entry.get_password().ok().filter(|s| !s.trim().is_empty())
}

/// Stores the user's single claimed free-tier language id in a plain file (no keychain).
pub fn store_free_model_id(id: &str) -> Result<(), String> {
    let dir = nsh_core::data_dir()
        .unwrap_or_else(|| std::env::temp_dir().join("kotovox"));
    std::fs::create_dir_all(&dir).map_err(|e| format!("Cannot create data dir: {e}"))?;
    std::fs::write(dir.join("free_model_id.txt"), id)
        .map_err(|e| format!("Failed to save free model choice: {e}"))
}

/// Loads the user's single claimed free-tier language id from a plain file.
pub fn load_free_model_id() -> Option<String> {
    let dir = nsh_core::data_dir()
        .unwrap_or_else(|| std::env::temp_dir().join("kotovox"));
    std::fs::read_to_string(dir.join("free_model_id.txt"))
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// Evaluates current entitlement from OS-backed secure storage.
pub fn current_entitlement(fallback_free_model_id: Option<String>) -> EntitlementState {
    let free_model_id = load_free_model_id().or(fallback_free_model_id);
    if let (Some(token), Ok(key)) = (
        load_license_token(),
        parse_verifying_key(&configured_public_key_hex()),
    ) {
        if let Ok(payload) = verify_token_with_key(&token, &key) {
            return EntitlementState {
                tier: payload.tier,
                free_model_id,
                expires_at: payload.expires_at,
            };
        }
    }
    EntitlementState {
        tier: "free".to_string(),
        free_model_id,
        expires_at: None,
    }
}

/// Verifies a new license token, persists it to OS secure storage, and returns the updated entitlement.
pub fn activate_license(
    token: &str,
    fallback_free_model_id: Option<String>,
) -> Result<EntitlementState, String> {
    let key = parse_verifying_key(&configured_public_key_hex())?;
    let payload = verify_token_with_key(token, &key)?;
    store_license_token(token.trim())?;
    Ok(EntitlementState {
        tier: payload.tier,
        free_model_id: load_free_model_id().or(fallback_free_model_id),
        expires_at: payload.expires_at,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    #[test]
    fn verifies_valid_ed25519_license_and_rejects_tampering() {
        let seed = [42u8; 32];
        let signing = SigningKey::from_bytes(&seed);
        let verifying = signing.verifying_key();

        let payload = LicensePayload {
            license_id: "lic_test_001".to_string(),
            tier: "pro".to_string(),
            issued_at: "2026-01-01T00:00:00Z".to_string(),
            expires_at: None,
            app: EXPECTED_APP_SLUG.to_string(),
        };
        let bytes = serde_json::to_vec(&payload).unwrap();
        let sig = signing.sign(&bytes);
        let enc = base64::engine::general_purpose::URL_SAFE_NO_PAD;
        let token = format!("{}.{}", enc.encode(&bytes), enc.encode(sig.to_bytes()));

        let parsed = verify_token_with_key(&token, &verifying).unwrap();
        assert_eq!(parsed, payload);

        let tampered = format!("{}.{}", enc.encode(b"{\"tier\":\"pro\"}"), enc.encode(sig.to_bytes()));
        assert!(verify_token_with_key(&tampered, &verifying).is_err());
    }

    #[test]
    fn rejects_expired_and_wrong_app_license() {
        let seed = [7u8; 32];
        let signing = SigningKey::from_bytes(&seed);
        let verifying = signing.verifying_key();
        let enc = base64::engine::general_purpose::URL_SAFE_NO_PAD;

        let wrong_app = LicensePayload {
            license_id: "lic_2".to_string(),
            tier: "pro".to_string(),
            issued_at: "2026-01-01T00:00:00Z".to_string(),
            expires_at: None,
            app: "otherapp".to_string(),
        };
        let bytes = serde_json::to_vec(&wrong_app).unwrap();
        let token = format!(
            "{}.{}",
            enc.encode(&bytes),
            enc.encode(signing.sign(&bytes).to_bytes())
        );
        assert!(verify_token_with_key(&token, &verifying).is_err());

        let expired = LicensePayload {
            license_id: "lic_3".to_string(),
            tier: "pro".to_string(),
            issued_at: "2020-01-01T00:00:00Z".to_string(),
            expires_at: Some("2021-01-01T00:00:00Z".to_string()),
            app: EXPECTED_APP_SLUG.to_string(),
        };
        let bytes = serde_json::to_vec(&expired).unwrap();
        let token = format!(
            "{}.{}",
            enc.encode(&bytes),
            enc.encode(signing.sign(&bytes).to_bytes())
        );
        assert!(verify_token_with_key(&token, &verifying).is_err());
    }

    #[test]
    fn rejects_noncanonical_signed_payload() {
        let signing = SigningKey::from_bytes(&[9u8; 32]);
        let verifying = signing.verifying_key();
        let enc = base64::engine::general_purpose::URL_SAFE_NO_PAD;
        let bytes = br#"{"tier":"pro","license_id":"lic_canon","issued_at":"2026-01-01T00:00:00Z","expires_at":null,"app":"kotovox"}"#;
        let token = format!(
            "{}.{}",
            enc.encode(bytes),
            enc.encode(signing.sign(bytes).to_bytes())
        );
        assert!(verify_token_with_key(&token, &verifying)
            .unwrap_err()
            .contains("canonical"));
    }

    #[test]
    fn parses_iso8601_strictly() {
        let base = parse_iso8601_utc("2026-01-01T00:00:00Z").unwrap();
        assert_eq!(base, 1_767_225_600);
        assert_eq!(parse_iso8601_utc("2026-01-01T01:00:00+01:00"), Some(base));
        assert_eq!(parse_iso8601_utc("2025-12-31T19:00:00-05:00"), Some(base));
        assert_eq!(parse_iso8601_utc("2026-01-01T00:00:00.123Z"), Some(base));
        assert!(parse_iso8601_utc("2026-02-30T00:00:00Z").is_none());
        assert!(parse_iso8601_utc("2026-01-01T00:00:00Ztrailing").is_none());
        assert!(parse_iso8601_utc("2026-01-01T00:00:00").is_none());
        assert!(parse_iso8601_utc("2026-01-01").is_some());
    }
}
