//! An S3-compatible bucket's grant (docs/sync-vault.md §3.7): what a device
//! keeps to reach it, checked and in the one form kept. Apart from [`super::s3`]
//! so a build without the network (datum.day's CLI) keeps the same form.

use serde_json::{json, Value};

use super::check_name;

/// What a device keeps to reach its bucket: `{"store": "s3", …}`.
#[derive(Clone, PartialEq)]
pub struct Grant {
    /// `https://<account>.r2.cloudflarestorage.com`, `https://s3.<region>.amazonaws.com`.
    pub endpoint: String,
    /// `auto` for R2, otherwise the AWS region (`eu-central-1`).
    pub region: String,
    pub bucket: String,
    /// Where under the bucket the vault is: empty, or ending in `/`.
    pub prefix: String,
    pub access_key_id: String,
    pub secret_access_key: String,
}

impl std::fmt::Debug for Grant {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Grant")
            .field("endpoint", &self.endpoint)
            .field("region", &self.region)
            .field("bucket", &self.bucket)
            .field("prefix", &self.prefix)
            .field("access_key_id", &self.access_key_id)
            .finish_non_exhaustive()
    }
}

impl Grant {
    /// The grant, its endpoint and prefix checked and put in the one form
    /// kept: an endpoint with no trailing `/`, a prefix empty or ending in one.
    pub fn new(
        endpoint: &str,
        region: &str,
        bucket: &str,
        prefix: &str,
        access_key_id: &str,
        secret_access_key: &str,
    ) -> Result<Grant, String> {
        let endpoint = endpoint.trim_end_matches('/');
        let (rest, plain) = match endpoint.strip_prefix("https://") {
            Some(rest) => (rest, false),
            None => endpoint
                .strip_prefix("http://")
                .map(|rest| (rest, true))
                .ok_or_else(|| format!("the endpoint is no https URL: {endpoint}"))?,
        };
        let odd = |c: char| c.is_whitespace() || c.is_control() || "/?#@\"\\".contains(c);
        if rest.is_empty() || rest.contains(odd) {
            return Err(format!(
                "the endpoint is a scheme and a host alone: {endpoint}"
            ));
        }
        // Plain http carries every request in the clear, a signed DELETE
        // replayable within its signing window: only to this machine.
        let host = match rest.split_once(']') {
            Some((v6, _)) => &rest[..=v6.len()],
            None => rest.split(':').next().unwrap_or(rest),
        };
        if plain && !matches!(host, "localhost" | "127.0.0.1" | "[::1]") {
            return Err(format!(
                "the endpoint must be https (plain http only to localhost): {endpoint}"
            ));
        }
        let bucket_ok = !bucket.is_empty()
            && bucket
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-._".contains(&b));
        if !bucket_ok {
            return Err(format!("no bucket name: {bucket:?}"));
        }
        let prefix = prefix.trim_matches('/');
        if !prefix.is_empty() {
            check_name(prefix).map_err(|e| format!("the prefix: {e}"))?;
        }
        let none = |what: &str, v: &str| match v.is_empty() || v.contains(char::is_control) {
            true => Err(format!("no {what}")),
            false => Ok(v.to_owned()),
        };
        Ok(Grant {
            endpoint: endpoint.to_owned(),
            region: none("region", region)?,
            bucket: bucket.to_owned(),
            prefix: match prefix.is_empty() {
                true => String::new(),
                false => format!("{prefix}/"),
            },
            access_key_id: none("access key id", access_key_id)?,
            secret_access_key: none("secret access key", secret_access_key)?,
        })
    }

    /// As it is kept.
    pub fn to_json(&self) -> Value {
        json!({
            "store": "s3",
            "endpoint": self.endpoint,
            "region": self.region,
            "bucket": self.bucket,
            "prefix": self.prefix,
            "access_key_id": self.access_key_id,
            "secret_access_key": self.secret_access_key,
        })
    }

    /// The grant kept as [`Grant::to_json`] wrote it.
    pub fn from_json(v: &Value) -> Result<Grant, String> {
        let s = |k: &str| {
            v[k].as_str()
                .ok_or_else(|| format!("the kept S3 store has no {k}"))
        };
        Grant::new(
            s("endpoint")?,
            s("region")?,
            s("bucket")?,
            s("prefix")?,
            s("access_key_id")?,
            s("secret_access_key")?,
        )
    }

    /// The host as signed and sent: the endpoint's, its port included.
    pub(crate) fn host(&self) -> &str {
        self.endpoint.split_once("://").map_or("", |(_, h)| h)
    }
}
