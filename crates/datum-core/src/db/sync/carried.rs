//! Another copy's ops carried into `db restore --merge` (da-fx82w): an
//! entry the merge creates comes in as its ops, signed again as this copy's,
//! where this install vouched for them.

use std::collections::HashMap;

use super::*;

thread_local! {
    /// While [`carrying`] runs: another copy's ops, by the hid they are of.
    static CARRIED: RefCell<HashMap<String, Vec<Op>>> = RefCell::new(HashMap::new());
}

/// What an install's device key signs to vouch that the ops `endpoint`
/// signed are its own (da-fx82w).
fn vouching(endpoint: &str) -> Vec<u8> {
    format!("datum device vouches\nops of endpoint {endpoint}").into_bytes()
}

/// `db ops export --vouch`'s first line: this install's device key vouching
/// for this copy's endpoint, so `db restore --merge` on another copy of the
/// install carries its ops (da-fx82w). None without a device key.
pub(super) fn vouch(endpoint: &str) -> Option<String> {
    let key = SigningKey::from_bytes(&device_secret()?);
    let sig = key.sign(&vouching(endpoint));
    let vouched = json!({ "endpoint": endpoint, "device_key": hex(key.verifying_key().as_bytes()),
        "device_sig": hex(&sig.to_bytes()) });
    Some(json!({ "vouched": vouched }).to_string())
}

/// The endpoint a [`vouch`] line names, if this install's device key signed it.
fn vouched(line: &Value) -> Option<String> {
    let v = &line["vouched"];
    let mine = device_id()?;
    (v["device_key"].as_str()? == mine).then_some(())?;
    let key = VerifyingKey::from_bytes(&unhex(&mine)?).ok()?;
    let sig = Signature::from_bytes(&unhex(v["device_sig"].as_str()?)?);
    let endpoint = v["endpoint"].as_str()?;
    key.verify_strict(&vouching(endpoint), &sig).ok()?;
    Some(endpoint.into())
}

/// Run `f` carrying another copy's ops, `db ops export --vouch`'s lines
/// (da-fx82w): an entry `f` creates that they are of comes in as those ops,
/// signed again as this copy's next in fold order, so its history comes with
/// it, where it would otherwise be one create of the row as it stands. Their
/// `deps` are this copy's, as for an op made here: the other copy's ops never
/// come. Only an entry whose every op is signed, by an endpoint this install's
/// device key vouched for, is carried: what another install hands over
/// would otherwise be signed again as this copy's history, authored as it
/// says. Any other entry comes in as one create.
pub(crate) fn carrying<T>(lines: &[String], f: impl FnOnce() -> Result<T>) -> Result<T> {
    let (mut ours, mut ops) = (BTreeSet::new(), Vec::new());
    for line in lines {
        let v: Value = serde_json::from_str(line)?;
        if v.get("vouched").is_some() {
            ours.extend(vouched(&v));
            continue;
        }
        let op = Op::parse(line)?;
        if !op.is_chain() {
            ops.push((check_signature(line, &op).is_ok(), op));
        }
    }
    let mut of: HashMap<String, Vec<Op>> = HashMap::new();
    let mut not: BTreeSet<String> = BTreeSet::new();
    for (signed, op) in ops {
        if !signed || !ours.contains(&op.endpoint) {
            not.insert(op.hid.clone());
        }
        of.entry(op.hid.clone()).or_default().push(op);
    }
    of.retain(|hid, _| !not.contains(hid));
    for ops in of.values_mut() {
        ops.sort_by(|a, b| a.order().cmp(&b.order()));
    }
    // Not nested: an inner set would take the outer one's place.
    debug_assert!(CARRIED.with(|c| c.borrow().is_empty()));
    CARRIED.with(|c| *c.borrow_mut() = of);
    // Cleared however `f` ends, a panic too. The ops of an entry `f` did not
    // create (skipped, merged, updated) go unsigned with it, by design: that
    // entry keeps the history it has here.
    struct Clear;
    impl Drop for Clear {
        fn drop(&mut self) {
            CARRIED.with(|c| c.borrow_mut().clear());
        }
    }
    let _clear = Clear;
    f()
}

/// Sign the ops [`carrying`] holds of `hid`, if any, and write its row from
/// them; whether it held any.
pub(super) fn sign_carried(conn: &Connection, ep: &Endpoint, hid: &Hid) -> Result<bool> {
    let Some(ops) = CARRIED.with(|c| c.borrow_mut().remove(hid.as_str())) else {
        return Ok(false);
    };
    for op in &ops {
        let deps = deps_here(conn, ep, &op.hid, &op.kind, &op.effect)?;
        let head = (op.hid.as_str(), op.slug.as_str(), op.field.clone());
        let made = (
            op.raw.clone(),
            op.alias_chain.clone(),
            op.origin.clone(),
            op.author.clone(),
            Some(op.made()),
        );
        sign(conn, ep, head, &op.kind, op.effect.clone(), made, deps)?;
    }
    refold(conn, hid.as_str(), ChangeKind::Create)?;
    Ok(true)
}
