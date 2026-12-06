//! The bundle cipher (docs/sync-vault.md §2.6, da-vj9iq): a bundle's body
//! sealed to its audience's epoch, a public key, by `seal_grant`'s
//! construction under a label of its own. A fresh ephemeral key per seal,
//! `eph` in the header; X25519 of it and the epoch's key; and
//! `SHA-256("datum vault bundle v1\n" || shared || eph || epoch key)` as the
//! AES-256-GCM key, the nonce fixed since the key is never used twice: a
//! retry or a rerun seals again, and so draws a new `eph`. The associated
//! data is the header line's exact bytes, so a header moved onto another
//! body fails to open.
//!
//! **It authenticates nothing.** An epoch's public key is in the clear, so
//! anyone who can write to the folder can seal a bundle that opens. «It
//! opened» never means «a member wrote it»: what a bundle holds is believed
//! by its ops' signatures alone (§2.7), checked as a session's are.
//!
//! GCM does not commit to its key, so the header's key id names the one
//! secret a holder tries, and an `eph` whose X25519 output is all zero (a
//! low-order point, which anyone could seal under) is refused.

use std::collections::BTreeMap;

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Key};
use data_encoding::HEXLOWER;
use datum_core::db::chain::VaultSecret;
use ed25519_dalek::{SigningKey, VerifyingKey};
use sha2::{Digest, Sha256};

const LABEL: &[u8] = b"datum vault bundle v1\n";

/// What seals one bundle: the `epoch` and `eph` its header names, and the
/// key they make.
pub(crate) struct Seal {
    pub epoch: String,
    pub eph: String,
    key: Key<Aes256Gcm>,
}

/// Why a bundle's body did not open.
#[derive(Debug, PartialEq)]
pub(crate) enum Unopened {
    /// Sealed to an epoch whose secret this copy does not hold yet.
    NoKey,
    /// Anything else: it never will.
    Bad(&'static str),
}

fn key_of(hex: &str) -> Option<VerifyingKey> {
    let bytes: [u8; 32] = HEXLOWER.decode(hex.as_bytes()).ok()?.try_into().ok()?;
    VerifyingKey::from_bytes(&bytes).ok()
}

/// The AES key of a bundle sealed from `eph` to the epoch key `to`.
fn bundle_key(shared: [u8; 32], eph: &[u8; 32], to: &[u8; 32]) -> Result<Key<Aes256Gcm>, Unopened> {
    if shared == [0; 32] {
        return Err(Unopened::Bad(
            "a low-order ephemeral key, whose shared secret is all zero",
        ));
    }
    Ok(Sha256::new()
        .chain_update(LABEL)
        .chain_update(shared)
        .chain_update(eph)
        .chain_update(to)
        .finalize())
}

impl Seal {
    /// A new seal to the epoch `epoch`, whose public key is `public`, hex.
    pub fn to(epoch: &str, public: &str) -> Result<Seal, &'static str> {
        let to = key_of(public).ok_or("no epoch's public key")?;
        let eph = SigningKey::generate(&mut rand::rngs::OsRng);
        let shared = (to.to_montgomery() * eph.to_scalar()).to_bytes();
        let eph = eph.verifying_key().to_bytes();
        let key = bundle_key(shared, &eph, to.as_bytes()).map_err(|_| "a low-order epoch key")?;
        Ok(Seal {
            epoch: epoch.into(),
            eph: HEXLOWER.encode(&eph),
            key,
        })
    }

    /// `plain` sealed, `header` its associated data.
    pub fn seal(&self, header: &str, plain: &[u8]) -> Vec<u8> {
        let payload = Payload {
            msg: plain,
            aad: header.as_bytes(),
        };
        Aes256Gcm::new(&self.key)
            .encrypt(&Default::default(), payload)
            .expect("AES-GCM seals any body under 64 GiB")
    }
}

/// The body `sealed` under `header`, whose key id is `epoch` and ephemeral
/// key `eph`, opened with the one secret of `secrets` that id names.
pub(crate) fn open(
    header: &str,
    epoch: &str,
    eph: &str,
    sealed: &[u8],
    secrets: &BTreeMap<String, VaultSecret>,
) -> Result<Vec<u8>, Unopened> {
    let secret = SigningKey::from_bytes(&secrets.get(epoch).ok_or(Unopened::NoKey)?.secret);
    let eph = key_of(eph).ok_or(Unopened::Bad("its header's eph is no key"))?;
    let shared = (eph.to_montgomery() * secret.to_scalar()).to_bytes();
    let key = bundle_key(shared, eph.as_bytes(), secret.verifying_key().as_bytes())?;
    let payload = Payload {
        msg: sealed,
        aad: header.as_bytes(),
    };
    Aes256Gcm::new(&key)
        .decrypt(&Default::default(), payload)
        .map_err(|_| {
            Unopened::Bad("it does not open under its epoch: altered, or another body's header")
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use datum_core::db::chain::key_id;

    fn epoch() -> (String, String, BTreeMap<String, VaultSecret>) {
        let secret = SigningKey::generate(&mut rand::rngs::OsRng);
        let public = secret.verifying_key().to_bytes();
        let id = key_id(&public);
        let held = VaultSecret {
            audience: "all".into(),
            secret: secret.to_bytes(),
            accepted: true,
        };
        (
            id.clone(),
            HEXLOWER.encode(&public),
            BTreeMap::from([(id, held)]),
        )
    }

    fn sealed(epoch: &str, public: &str, body: &[u8]) -> (String, String, Vec<u8>) {
        let s = Seal::to(epoch, public).unwrap();
        let header = format!(r#"{{"epoch":"{epoch}","eph":"{}"}}"#, s.eph);
        let sealed = s.seal(&header, body);
        (header, s.eph, sealed)
    }

    #[test]
    fn a_bundle_opens_under_its_epoch_and_its_own_header_alone() {
        let (id, public, secrets) = epoch();
        let (h1, e1, b1) = sealed(&id, &public, b"one");
        let (h2, e2, b2) = sealed(&id, &public, b"two");
        assert_eq!(open(&h1, &id, &e1, &b1, &secrets), Ok(b"one".to_vec()));
        assert_eq!(open(&h2, &id, &e2, &b2, &secrets), Ok(b"two".to_vec()));
        // A header moved onto another body.
        assert!(matches!(
            open(&h1, &id, &e1, &b2, &secrets),
            Err(Unopened::Bad(_))
        ));
        assert!(matches!(
            open(&h2, &id, &e1, &b1, &secrets),
            Err(Unopened::Bad(_))
        ));
    }

    #[test]
    fn the_same_plaintext_sealed_twice_takes_two_ephs() {
        let (id, public, _) = epoch();
        let (_, e1, b1) = sealed(&id, &public, b"same");
        let (_, e2, b2) = sealed(&id, &public, b"same");
        assert_ne!(e1, e2);
        assert_ne!(b1, b2);
    }

    /// A holder tries the one secret the header names: a bundle naming a key
    /// id it does not hold is not tried with another, and waits for its key.
    #[test]
    fn a_bundle_naming_a_key_it_does_not_hold_is_tried_with_no_other() {
        let (id, public, secrets) = epoch();
        let (header, eph, body) = sealed(&id, &public, b"one");
        let (other, _, _) = epoch();
        // The secret that opens it, held under another id: not tried.
        let moved: BTreeMap<String, VaultSecret> = [(other, secrets[&id].clone())].into();
        assert_eq!(
            open(&header, &id, &eph, &body, &moved),
            Err(Unopened::NoKey)
        );
        assert_eq!(
            open(&header, &id, &eph, &body, &secrets),
            Ok(b"one".to_vec())
        );
    }

    /// An `eph` whose X25519 output is all zero: the identity point. Anyone
    /// can compute the key it makes, so a body sealed under it would open.
    #[test]
    fn an_eph_whose_shared_secret_is_all_zero_is_refused() {
        let (id, public, secrets) = epoch();
        let mut identity = [0u8; 32];
        identity[0] = 1;
        let eph = HEXLOWER.encode(&identity);
        let header = format!(r#"{{"epoch":"{id}","eph":"{eph}"}}"#);
        let to = key_of(&public).unwrap();
        let key: Key<Aes256Gcm> = Sha256::new()
            .chain_update(LABEL)
            .chain_update([0u8; 32])
            .chain_update(identity)
            .chain_update(to.as_bytes())
            .finalize();
        let payload = Payload {
            msg: b"forged".as_slice(),
            aad: header.as_bytes(),
        };
        let body = Aes256Gcm::new(&key)
            .encrypt(&Default::default(), payload)
            .unwrap();
        assert_eq!(
            open(&header, &id, &eph, &body, &secrets),
            Err(Unopened::Bad(
                "a low-order ephemeral key, whose shared secret is all zero"
            ))
        );
    }
}
