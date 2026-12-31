//! A relay's host without iroh's trailing dot, which the browser needs ([`crate::BROWSER`]).

use anyhow::Result;
use iroh::address_lookup::{
    AddressLookup, AddressLookupBuilder, AddressLookupBuilderError, Error as LookupError, Item,
    PkarrResolver,
};
use iroh::{Endpoint, EndpointAddr, EndpointId, RelayUrl, TransportAddr};
use n0_future::boxed::BoxStream;
use n0_future::StreamExt as _;

/// `url` with no trailing dot on its host: the same relay.
pub(crate) fn undotted(url: &RelayUrl) -> RelayUrl {
    let mut u = (**url).clone();
    match u
        .host_str()
        .and_then(|h| h.strip_suffix('.'))
        .map(str::to_owned)
    {
        Some(host) if u.set_host(Some(&host)).is_ok() => u.into(),
        _ => url.clone(),
    }
}

/// n0's relays, as the browser names them: iroh's default map, undotted.
pub(crate) fn n0_relays() -> Vec<RelayUrl> {
    let map = iroh::defaults::prod::default_relay_map();
    map.urls::<Vec<_>>().iter().map(undotted).collect()
}

/// `addr` with each relay undotted, so the browser reaches a peer that
/// names its relay as iroh spells it (a native copy's) by the relay's
/// other spelling.
pub(crate) fn undotted_addr(addr: EndpointAddr) -> EndpointAddr {
    let addrs = addr.addrs.into_iter().map(|a| match a {
        TransportAddr::Relay(url) => TransportAddr::Relay(undotted(&url)),
        other => other,
    });
    EndpointAddr::from_parts(addr.id, addrs)
}

/// A lookup whose every relay is undotted: a native copy publishes its own as
/// iroh spells it, so a member known by its id alone, as the account record
/// lists them, was never reached from WebKit (da_darmwrph).
#[derive(Debug)]
pub(crate) struct Undotted<T>(pub(crate) T);

impl<T: AddressLookup> AddressLookup for Undotted<T> {
    fn resolve(&self, id: EndpointId) -> Option<BoxStream<Result<Item, LookupError>>> {
        let found = self.0.resolve(id)?.map(|item| {
            item.map(|i| {
                let (from, at) = (i.provenance(), i.last_updated());
                Item::new(undotted_addr(i.into_endpoint_addr()).into(), from, at)
            })
        });
        Some(Box::pin(found))
    }
}

/// n0's resolver, [`Undotted`].
#[derive(Debug)]
pub(crate) struct UndottedN0;

impl AddressLookupBuilder for UndottedN0 {
    fn into_address_lookup(
        self,
        ep: &Endpoint,
    ) -> Result<impl AddressLookup, AddressLookupBuilderError> {
        let n0 = PkarrResolver::n0_dns().into_address_lookup(ep)?;
        Ok(Undotted(n0))
    }
}
