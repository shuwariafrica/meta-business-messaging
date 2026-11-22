// expect: E0423
// A `Proven` comes from `verify`, or from `new_unchecked`, whose name says what the caller asserts.
#![allow(unused_imports)] // A case and its twin each use only some of the imports.
use meta_business_messaging::Proven;
fn main() {
    #[cfg(not(feature = "bad"))]
    let _ = Proven::new_unchecked(b"{}");
    #[cfg(feature = "bad")]
    let _ = Proven(b"{}");
}
