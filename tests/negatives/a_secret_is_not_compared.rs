// expect: E0369
// A secret is compared only inside an HMAC, in constant time; it has no `==`.
#![allow(unused_imports)] // A case and its twin each use only some of the imports.
use meta_business_messaging::AppSecret;
fn main() {
    let (a, b) = (AppSecret::new("s").unwrap(), AppSecret::new("s").unwrap());
    #[cfg(not(feature = "bad"))]
    let _ = a.verify(Some(b.sign(b"x").as_bytes()), b"x").is_ok();
    #[cfg(feature = "bad")]
    let _ = a == b;
}
