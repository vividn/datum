//! The account door (docs/sync-vault.md §1.8, da_ir81dq4s): a device signed
//! in by passkey, holding only a pending join, reads the chain's vault with
//! no member online. A full member's push puts, for each Ed25519 admin key
//! of its chain (the account key of a chain made signed in among them), one
//! door per `all` epoch it holds, `doors/<A>/<epoch>.json`: the names key,
//! the store, and that epoch's secret, signed by the member's endpoint and
//! sealed to the admin key. Only the PRF output derives that key's secret,
//! so a device keeping `seal` alone opens nothing.
//!
//! Anyone holding the store's token can put a door, so one is believed only
//! signed by a live full member of the chain, or, before this copy holds
//! the chain, by a member the account's pages list on its pending join. It
//! reads and nothing more: no copy writes to an epoch it opened here (§2.2).

use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use super::{endpoint, hex, open_under, seal_under, unhex, VaultSecret, ALL};
use crate::db::sync::canonical_json;
use crate::db::Db;
use crate::error::Result;

/// The label a door is sealed under, and the tag its signature signs.
const SEALED: &[u8] = b"datum vault account door\n";

/// Where the doors sealed to the admin key `key` (`ed25519:<hex>`) are,
/// ending in `/`: a name says no key to one who does not hold it already.
pub fn account_doors(key: &str) -> String {
    let d = Sha256::new()
        .chain_update(b"datum vault account door name\n")
        .chain_update(key.as_bytes())
        .finalize();
    format!("doors/{}/", hex(&d[..16]))
}

fn signed(payload: &Value) -> [u8; 32] {
    Sha256::new()
        .chain_update(SEALED)
        .chain_update(canonical_json(payload).as_bytes())
        .finalize()
        .into()
}

/// What an account door opens to.
pub struct AccountDoor {
    pub names: [u8; 32],
    pub store: Value,
    pub secret: (String, VaultSecret),
}

impl Db {
    /// The account doors this copy, a live full member holding the names
    /// key, puts that `listed`, the folder of the vault whose names key `key`
    /// commits to, lacks: each name and its sealed bytes.
    pub fn vault_account_doors(
        &self,
        listed: &std::collections::BTreeSet<String>,
        key: &str,
    ) -> Result<Vec<(String, Vec<u8>)>> {
        let chain = self.sync_chain()?;
        let ep = endpoint(&self.conn)?;
        // The record sealed to this endpoint, read as it stands: the pin is
        // the exchange's to check, as it begins.
        let names = (chain.vault_names.iter())
            .filter(|n| n.to == ep.id && n.key == key)
            .find_map(|n| n.open(&ep.key).ok().flatten());
        let Some(names) = names.filter(|_| chain.vault_member(&ep.id)) else {
            return Ok(Vec::new());
        };
        let secrets = self.vault_secrets(&[])?;
        let mut out = Vec::new();
        for admin in &chain.admins {
            let Some(to) = admin.key.strip_prefix("ed25519:") else {
                continue;
            };
            for (epoch, s) in secrets
                .iter()
                .filter(|(_, s)| s.accepted && s.audience == ALL)
            {
                let name = format!("{}{epoch}.json", account_doors(&admin.key));
                if listed.contains(&name) {
                    continue;
                }
                let payload = json!({
                    "chain": chain.id, "by": ep.id, "names_key": hex(&names.key),
                    "store": names.store, "epoch": epoch, "secret": hex(&s.secret),
                });
                let sig = hex(&ep.key.sign(&signed(&payload)).to_bytes());
                let line = json!({"door": payload, "sig": sig}).to_string();
                let Ok((eph, sealed)) = seal_under(SEALED, to, line.as_bytes()) else {
                    continue;
                };
                let bytes = json!({"eph": eph, "sealed": sealed}).to_string();
                out.push((name, bytes.into_bytes()));
            }
        }
        Ok(out)
    }

    /// What `door` opens to under the account key `sign`, believed for the
    /// chain `chain`: none where it does not open to the key, is another
    /// chain's, or its signer is no member this copy knows of.
    pub fn vault_account_door_open(
        &self,
        door: &[u8],
        sign: &[u8; 32],
        chain: &str,
    ) -> Result<Option<AccountDoor>> {
        let v: Value = serde_json::from_slice(door).unwrap_or_default();
        let s = |k: &str| v[k].as_str().unwrap_or_default().to_string();
        let key = SigningKey::from_bytes(sign);
        let Some(line) = open_under(SEALED, &key, &s("eph"), &s("sealed")) else {
            return Ok(None);
        };
        let line: Value = serde_json::from_slice(&line).unwrap_or_default();
        let d = &line["door"];
        let str_of = |k: &str| d[k].as_str().unwrap_or_default();
        let by = str_of("by");
        let verified = (unhex::<32>(by).and_then(|k| VerifyingKey::from_bytes(&k).ok()))
            .zip(unhex::<64>(line["sig"].as_str().unwrap_or_default()))
            .is_some_and(|(k, sig)| k.verify(&signed(d), &Signature::from_bytes(&sig)).is_ok());
        let held = self.sync_chain()?;
        let member = match held.exists() {
            true => held.vault_member(by),
            false => self
                .sync_join_pending()?
                .is_some_and(|j| (j.devices.iter()).any(|m| m.kind == "member" && m.id == by)),
        };
        let (Some(names), Some(secret)) = (
            unhex::<32>(str_of("names_key")),
            unhex::<32>(str_of("secret")),
        ) else {
            return Ok(None);
        };
        if !verified || !member || str_of("chain") != chain {
            return Ok(None);
        }
        // Remembered past the pending join (da_tqiuofrz, da_rkohls0r): this
        // copy holds that chain by the door, and writes nothing to it.
        self.conn.execute(
            "INSERT OR REPLACE INTO _meta (key, value) VALUES ('sync_door_chain', ?1)",
            [chain],
        )?;
        let secret = VaultSecret {
            audience: ALL.into(),
            secret,
            accepted: false,
        };
        Ok(Some(AccountDoor {
            names,
            store: d["store"].clone(),
            secret: (str_of("epoch").to_string(), secret),
        }))
    }
}

/// The chain this copy read through the account's door, if any.
pub(crate) fn door_chain(conn: &rusqlite::Connection) -> Result<Option<String>> {
    use rusqlite::OptionalExtension;
    Ok(conn
        .prepare_cached("SELECT value FROM _meta WHERE key = 'sync_door_chain'")?
        .query_row([], |r| r.get(0))
        .optional()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Anyone with the store's token can seal a door to an account's key: one
    /// signed by no member, or for another chain, opens nothing and leaves no
    /// chain remembered (da_vlcmexjd).
    #[test]
    fn a_door_of_a_non_member_or_of_another_chain_opens_nothing() {
        let db = Db::open_in_memory().unwrap();
        let genesis = json!({"type": "genesis", "chain": "c1", "admins": [], "label": "a"});
        db.sync_chain_write(genesis, true).unwrap();
        let ep = endpoint(&db.conn).unwrap();
        let stray = SigningKey::from_bytes(&[5; 32]);
        let stray_id = hex(stray.verifying_key().as_bytes());
        let account = [9; 32];
        let to = hex(SigningKey::from_bytes(&account).verifying_key().as_bytes());
        let opens = |by: &str, key: &SigningKey, chain: &str| {
            let payload = json!({
                "chain": chain, "by": by, "names_key": hex(&[1; 32]),
                "store": {"store": "local", "path": "/x"}, "epoch": "e", "secret": hex(&[2; 32]),
            });
            let sig = hex(&key.sign(&signed(&payload)).to_bytes());
            let line = json!({"door": payload, "sig": sig}).to_string();
            let (eph, sealed) = seal_under(SEALED, &to, line.as_bytes()).unwrap();
            let door = json!({"eph": eph, "sealed": sealed}).to_string();
            db.vault_account_door_open(door.as_bytes(), &account, "c1")
                .unwrap()
                .is_some()
        };
        assert!(!opens(&stray_id, &stray, "c1"), "a non-member's");
        assert!(!opens(&ep.id, &stray, "c1"), "one forged as a member's");
        assert!(!opens(&ep.id, &ep.key, "c2"), "another chain's");
        assert_eq!(door_chain(&db.conn).unwrap(), None);
        assert!(opens(&ep.id, &ep.key, "c1"), "a member's own");
    }
}
