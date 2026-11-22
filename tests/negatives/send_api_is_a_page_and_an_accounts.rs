// expect: E0599
// The Send API's request is a Page's or an Instagram account's: code generic over every channel cannot
// build one for WhatsApp, whose ids it would name.
#![allow(unused_imports)] // A case and its twin each use only some of the imports.
use meta_business_messaging::messenger::send::{Message, Recipient, Request};
use meta_business_messaging::{Instagram, MessageId, WhatsApp};
fn main() {
    #[cfg(not(feature = "bad"))]
    let _ = Request::<Instagram>::new(Recipient::Id("IGSID".into()), Message::text("hi"));
    #[cfg(feature = "bad")]
    let _ = Request::<WhatsApp>::new(Recipient::Id("PSID".into()), Message::text("hi")).reply_to(MessageId::<WhatsApp>::new("wamid.1"));
}
