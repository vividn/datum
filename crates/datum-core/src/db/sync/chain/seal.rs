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

/// The `v` a grant, a vault key and a login carry (da-mc16v): how what they
/// seal is sealed, today [`seal_under`]'s. A record or message from before
/// it carries none, and is this one.
pub const SEAL_V: i64 = 1;

/// Why `r`, a `what`, is sealed in a way this datum does not open, if it
/// is: a `v` other than [`SEAL_V`]. A newer datum's, so the words say to
/// update; a chain record refused so is taken by the build that reads it,
/// as every fold is made again from the records held.
pub(super) fn unread_seal(r: &serde_json::Value, what: &str) -> Option<String> {
    let v = r.get("v").filter(|v| !v.is_null())?;
    (v.as_i64() != Some(SEAL_V)).then(|| {
        format!("a {what} sealed as version {v}, which this datum does not open: update datum")
    })
}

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

#[cfg(test)]
mod tests {
    use ed25519_dalek::Signer;
    use serde_json::{json, Value};

    use super::super::tests::fold;
    use super::super::*;

    /// A grant, a vault key and a login say how they are sealed, `v`
    /// (da-mc16v): one this datum does not open is refused in words that say
    /// to update, by the fold or by the login; one with no `v`, from before
    /// it, is this datum's.
    #[test]
    fn a_seal_of_an_unknown_version_is_refused_in_words() {
        let key = "11".repeat(32);
        let grant = |v: Value| {
            let mut r = json!({"type": "grant", "chain": "c1", "to": key, "eph": "22".repeat(32), "sealed": "x"});
            if !v.is_null() {
                r["v"] = v;
            }
            r
        };
        let vault_key = json!({"type": "vault_key", "chain": "c1", "v": 2, "audience": "all"});
        let (chain, done) = fold(&[
            (
                1,
                json!({"type": "genesis", "chain": "c1", "admins": [], "label": "a"}),
                None,
            ),
            (2, grant(2.into()), None),
            (3, grant(SEAL_V.into()), None),
            (4, grant(Value::Null), None),
            (5, vault_key, None),
        ]);
        let newer = |what: &str| {
            format!("a {what} sealed as version 2, which this datum does not open: update datum")
        };
        assert_eq!(done[1], Err(newer("grant")));
        assert_eq!(done[2..4], [Ok(()), Ok(())]);
        assert_eq!(chain.grants.len(), 2);
        assert_eq!(done[4], Err(newer("vault key")));
        let to = hex(SigningKey::from_bytes(&[7u8; 32])
            .verifying_key()
            .as_bytes());
        let mut m: Value =
            serde_json::from_str(&seal_login(&to, "n1", &[9u8; 32]).unwrap()).unwrap();
        assert_eq!(m["v"], SEAL_V);
        m["v"] = 2.into();
        assert_eq!(
            open_login(m.to_string().as_bytes(), "n1"),
            Err(newer("sign-in"))
        );
    }

    /// `sig_pq` is reserved inside what Ed25519 signs (da-mc16v): an op's
    /// `sig` signs its body without `sig` alone, and an admin's its record
    /// without `sig` and `batch`, so taking `sig_pq` off either breaks it.
    #[test]
    fn sig_pq_is_inside_what_ed25519_signs() {
        let key = SigningKey::from_bytes(&[5u8; 32]);
        let mut v = json!({
            "endpoint": hex(key.verifying_key().as_bytes()), "seq": 1,
            "hlc": "2026-09-29T00:00:01.000Z/0000", "hid": CHAIN_HID, "slug": CHAIN_HID,
            "kind": "chain", "effect": {"type": "upgrade", "datum": "3.9.0"},
            "sig_pq": "mldsa65:00",
        });
        v["sig"] = hex(&key.sign(&digest(&v)).to_bytes()).into();
        let check = |v: &Value| {
            let body = v.to_string();
            check_signature(&body, &Op::parse(&body).unwrap())
        };
        assert_eq!(check(&v), Ok(()));
        v.as_object_mut().unwrap().remove("sig_pq");
        assert_eq!(check(&v), Err("bad signature".into()));
        let admin = [3u8; 32];
        let mut r = json!({"type": "pin", "chain": "c1", "version": "3.9", "sig_pq": "mldsa65:00"});
        r["sig"] = sign_ed25519(&r, &admin).into();
        let signed = record_digest(&r);
        r.as_object_mut().unwrap().remove("sig_pq");
        assert_ne!(record_digest(&r), signed);
    }
}
