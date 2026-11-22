// expect: E0004
// A case set Meta's protocol can grow is matched with a wildcard from the start.
#![allow(unused_imports)] // A case and its twin each use only some of the imports.
use meta_business_messaging::Unproven;
fn main() {
    let fault = Unproven::Absent;
    #[cfg(not(feature = "bad"))]
    let _ = match fault {
        Unproven::Absent | Unproven::Malformed | Unproven::Mismatch => 1,
        _ => 2,
    };
    #[cfg(feature = "bad")]
    let _ = match fault {
        Unproven::Absent | Unproven::Malformed | Unproven::Mismatch => 1,
    };
}
