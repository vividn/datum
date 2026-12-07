//! A passkey's approval of a chain record: a WebAuthn assertion over its
//! digest, checked as datum.day's origin made it.

use super::*;

/// Check a passkey's approval code for a record whose digest is
/// `challenge`. The code is base64url of `u16 len ‖ authenticatorData ‖
/// u16 len ‖ clientDataJSON ‖ signature` (lengths big-endian): what
/// `navigator.credentials.get` returns, packed to paste. Checked: the RP ID
/// hash, user presence AND verification, `webauthn.get`, the origin, the
/// challenge, and the signature over `authenticatorData ‖
/// SHA-256(clientDataJSON)`. Not signCount: synced passkeys report 0.
pub(super) fn verify_assertion(
    key: &AdminKey,
    challenge: &[u8; 32],
    code: &str,
) -> std::result::Result<(), String> {
    let bytes = BASE64URL_NOPAD
        .decode(code.trim().as_bytes())
        .map_err(|_| "the approval code is not base64url")?;
    let mut rest = bytes.as_slice();
    let mut part = || -> std::result::Result<&[u8], String> {
        let (n, tail) = rest
            .split_first_chunk::<2>()
            .ok_or("the approval code is cut short")?;
        let n = u16::from_be_bytes(*n) as usize;
        let (part, tail) = tail
            .split_at_checked(n)
            .ok_or("the approval code is cut short")?;
        rest = tail;
        Ok(part)
    };
    let (auth, client) = (part()?, part()?);
    let sig = rest;
    if auth.len() < 37 {
        return Err("authenticatorData is too short".into());
    }
    if auth[..32] != Sha256::digest(RP_ID.as_bytes())[..] {
        return Err(format!("the assertion is not for {RP_ID} (rpIdHash)"));
    }
    if auth[32] & 0x05 != 0x05 {
        return Err("the assertion lacks user presence and verification (UP, UV)".into());
    }
    let cd: Value =
        serde_json::from_slice(client).map_err(|_| "clientDataJSON is not JSON".to_string())?;
    if cd["type"] != "webauthn.get" {
        return Err("clientDataJSON is not a webauthn.get".into());
    }
    if cd["origin"] != ORIGIN {
        return Err(format!("the assertion's origin is not {ORIGIN}"));
    }
    if cd["crossOrigin"] == true {
        return Err("the assertion was made in a cross-origin frame".into());
    }
    if cd["challenge"] != BASE64URL_NOPAD.encode(challenge) {
        return Err("the assertion's challenge is not this record".into());
    }
    let signed = [auth, &Sha256::digest(client)].concat();
    let ok = match key {
        // p256 enforces no low-S, so an authenticator's high-S signature
        // verifies too (`a_high_s_signature_passes`).
        AdminKey::Es256(k) => p256::ecdsa::Signature::from_der(sig)
            .is_ok_and(|s| p256::ecdsa::signature::Verifier::verify(k, &signed, &s).is_ok()),
        AdminKey::PasskeyEd25519(k) => <[u8; 64]>::try_from(sig).is_ok_and(|s| {
            k.verify_strict(&signed, &ed25519_dalek::Signature::from_bytes(&s))
                .is_ok()
        }),
        AdminKey::Ed25519(_) => false,
    };
    ok.then_some(()).ok_or_else(|| "bad signature".into())
}
