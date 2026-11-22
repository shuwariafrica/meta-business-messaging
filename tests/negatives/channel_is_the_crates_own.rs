// expect: E0277
// A channel is one of the crate's three: its reader is the crate's to know.
#![allow(unused_imports)] // A case and its twin each use only some of the imports.
#[derive(Debug, Clone, Copy)]
struct Telegram;
#[cfg(feature = "bad")]
impl meta_business_messaging::Channel for Telegram {
    type Event = ();
}
fn main() {
    let _ = Telegram;
    #[cfg(not(feature = "bad"))]
    let _ = <meta_business_messaging::WhatsApp as meta_business_messaging::Channel>::Event::clone;
}
