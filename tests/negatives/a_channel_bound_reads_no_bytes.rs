// expect: E0308
// A `Channel` bound reaches the channel's reader, and the reader still takes only a `Proven`.
#![allow(unused_imports)] // A case and its twin each use only some of the imports.
use meta_business_messaging::{Channel, Proven, Unread, WhatsApp, read};
fn events<C: Channel>(bytes: &[u8]) -> Vec<Result<C::Event, Unread>> {
    #[cfg(not(feature = "bad"))]
    return read::<C>(&Proven::new_unchecked(bytes));
    #[cfg(feature = "bad")]
    return C::read(bytes);
}
fn main() {
    let _ = events::<WhatsApp>(b"{}");
}
