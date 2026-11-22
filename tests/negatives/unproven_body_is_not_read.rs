// expect: E0308
// A body is read only as a `Proven`: bytes are not one.
#![allow(unused_imports)] // A case and its twin each use only some of the imports.
use meta_business_messaging::{AppSecret, WhatsApp, read};
fn main() {
    let secret = AppSecret::new("s").unwrap();
    let bytes: &[u8] = b"{}";
    #[cfg(not(feature = "bad"))]
    let _ = secret.verify(Some(secret.sign(bytes).as_bytes()), bytes).map(|body| read::<WhatsApp>(&body));
    #[cfg(feature = "bad")]
    let _ = read::<WhatsApp>(&bytes);
    let _ = secret;
}
