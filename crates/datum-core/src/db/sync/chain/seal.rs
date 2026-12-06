//! How a chain record seals a secret to one key (da-vj9iq): a grant to a
//! device, a vault key to a holder, each under a label of its own.

use data_encoding::BASE64URL_NOPAD;
use ed25519_dalek::SigningKey;
use sha2::{Digest, Sha256};

use super::{hex, unhex};

/// The key a seal under `label` to `to` from the ephemeral `eph` is made
/// with: X25519 of the two Ed25519 keys, through SHA-256. One key signs and
/// agrees here, which is sound for a KEM (eprint.iacr.org/2021/509); `eph`
/// is fresh per seal, so the key is too, and its nonce may be fixed. A grant
/// and a vault key ([`super::vault_key`]) each seal under a label of its own.
pub(super) fn sealing_key(
    label: &[u8],
    shared: [u8; 32],
    eph: &[u8],
    to: &[u8],
) -> aes_gcm::Key<aes_gcm::Aes256Gcm> {
    let mut h = Sha256::new();
    h.update(label);
    h.update(shared);
    h.update(eph);
    h.update(to);
    h.finalize()
}

pub(super) const GRANT: &[u8] = b"datum grant\n";

/// `eph` and `sealed`: `payload` sealed under `label` so that only the holder
/// of the Ed25519 key `to`'s secret opens it ([`open_under`]).
pub(super) fn seal_under(
    label: &[u8],
    to: &str,
    payload: &[u8],
) -> std::result::Result<(String, String), String> {
    use aes_gcm::aead::{Aead, KeyInit};
    let key = unhex::<32>(to).ok_or("not a device key")?;
    let to_key = ed25519_dalek::VerifyingKey::from_bytes(&key).map_err(|_| "not a device key")?;
    // Its shared secret anyone could compute (ístina).
    if to_key.is_weak() {
        return Err("a small-order key, which anyone could open a seal to".into());
    }
    let eph = SigningKey::generate(&mut rand::rngs::OsRng);
    let shared = (to_key.to_montgomery() * eph.to_scalar()).to_bytes();
    let eph_key = eph.verifying_key().to_bytes();
    let sealed = aes_gcm::Aes256Gcm::new(&sealing_key(label, shared, &eph_key, &key))
        .encrypt(&Default::default(), payload)
        .map_err(|_| "sealing failed")?;
    Ok((hex(&eph_key), BASE64URL_NOPAD.encode(&sealed)))
}

/// What `sealed` from `eph` opens to under `label` with `secret`, if it does.
pub(super) fn open_under(
    label: &[u8],
    secret: &SigningKey,
    eph: &str,
    sealed: &str,
) -> Option<Vec<u8>> {
    use aes_gcm::aead::{Aead, KeyInit};
    let to = secret.verifying_key().to_bytes();
    // A small-order `eph` would make the shared secret all zeros.
    let eph = ed25519_dalek::VerifyingKey::from_bytes(&unhex::<32>(eph)?).ok();
    let eph = eph.filter(|k| !k.is_weak())?;
    let shared = (eph.to_montgomery() * secret.to_scalar()).to_bytes();
    let sealed = BASE64URL_NOPAD.decode(sealed.as_bytes()).ok()?;
    aes_gcm::Aes256Gcm::new(&sealing_key(label, shared, eph.as_bytes(), &to))
        .decrypt(&Default::default(), sealed.as_slice())
        .ok()
}
