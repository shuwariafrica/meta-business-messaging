// expect: E0277
// A Send API action read back is a Page's or an account's: never one naming a WhatsApp message.
#![allow(unused_imports)] // A case and its twin each use only some of the imports.
use meta_business_messaging::messenger::send::Action;
use meta_business_messaging::{Messenger, WhatsApp};
fn main() {
    let body = r#"{"recipient":{"id":"P"},"sender_action":"react","payload":{"message_id":"m","reaction":"x"}}"#;
    #[cfg(not(feature = "bad"))]
    let _ = serde_json::from_str::<Action<Messenger>>(body);
    #[cfg(feature = "bad")]
    let _ = serde_json::from_str::<Action<WhatsApp>>(body);
}
