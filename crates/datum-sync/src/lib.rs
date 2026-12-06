//! Easy Sync's native side (da-rugg8) and the sync vault.
//!
//! - [`net`]'s items, re-exported here, behind the `net` feature: the
//!   session over iroh, `sync run`, the QR, the host's name.
//! - [`vault`]: the store a chain's encrypted bundles wait in while no copy
//!   is online, and the side channel that joins it to Easy Sync
//!   (docs/sync-vault.md §1.6, da-zi3ix). Its format builds with no `net`
//!   too, so datum.day's CLI, compiled for WASI, makes and opens bundles.

pub mod vault;

#[cfg(feature = "net")]
mod net;
#[cfg(feature = "net")]
pub use net::*;
