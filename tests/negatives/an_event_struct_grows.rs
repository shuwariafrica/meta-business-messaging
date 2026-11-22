// expect: E0639
// An event's struct gains a field without breaking a caller, who reads it and never builds it whole.
#![allow(unused_imports)] // A case and its twin each use only some of the imports.
use meta_business_messaging::whatsapp::Number;
fn main() {
    let body = r#"{"phone_number_id":"1","display_phone_number":"2"}"#;
    #[cfg(not(feature = "bad"))]
    let _: Number = serde_json::from_str(body).unwrap();
    #[cfg(feature = "bad")]
    let _ = Number { id: "1".into(), display: "2".into() };
}
