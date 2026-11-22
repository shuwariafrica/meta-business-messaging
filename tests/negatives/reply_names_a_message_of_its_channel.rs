// expect: E0277
// A WhatsApp reply names a WhatsApp message, never a Page's.
#![allow(unused_imports)] // A case and its twin each use only some of the imports.
use meta_business_messaging::whatsapp::{Recipient, Request, send::Text};
use meta_business_messaging::{MessageId, Messenger, WhatsApp};
fn main() {
    let request = Request::new(Recipient::Number("+1".into()), Text::new("hi"));
    #[cfg(not(feature = "bad"))]
    let _ = request.reply_to(&MessageId::<WhatsApp>::new("wamid.1"));
    #[cfg(feature = "bad")]
    let _ = request.reply_to(&MessageId::<Messenger>::new("m_1"));
}
