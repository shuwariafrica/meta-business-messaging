// expect: E0599
// A utility template is a Page's send: Instagram's request has no such constructor.
#![allow(unused_imports)] // A case and its twin each use only some of the imports.
use meta_business_messaging::messenger::send::Template;
use meta_business_messaging::{instagram, messenger};
fn main() {
    let template = Template::new("order_update", "en");
    #[cfg(not(feature = "bad"))]
    let _ = messenger::Request::utility(messenger::Recipient::Id("PSID".into()), template);
    #[cfg(feature = "bad")]
    let _ = instagram::Request::utility(instagram::Recipient::Id("IGSID".into()), template);
}
