// expect: E0277
// The Send API is shared, and an Instagram reply still names an Instagram message.
#![allow(unused_imports)] // A case and its twin each use only some of the imports.
use meta_business_messaging::messenger::send::Message;
use meta_business_messaging::{Instagram, MessageId, Messenger, instagram};
fn main() {
    let request = instagram::Request::new(instagram::Recipient::Id("IGSID".into()), Message::text("hi"));
    #[cfg(not(feature = "bad"))]
    let _ = request.reply_to(&MessageId::<Instagram>::new("m_1"));
    #[cfg(feature = "bad")]
    let _ = request.reply_to(&MessageId::<Messenger>::new("m_1"));
}
