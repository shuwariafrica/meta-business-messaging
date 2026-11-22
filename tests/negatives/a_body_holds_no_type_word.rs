// expect: E0616
// A request's type is the content it was built from: no field names it to be set otherwise.
#![allow(unused_imports)] // A case and its twin each use only some of the imports.
use meta_business_messaging::whatsapp::{Recipient, Request, send::Text};
fn main() {
    let request = Request::new(Recipient::Number("+1".into()), Text::new("hi"));
    #[cfg(not(feature = "bad"))]
    let _ = request.content();
    #[cfg(feature = "bad")]
    let _ = request.content;
}
