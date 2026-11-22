//! Meta's business messaging protocol for the three assets a business answers customers on: a
//! WhatsApp business number, a Facebook Page and an Instagram professional account.
//!
//! A webhook call is answered in three steps, and the types hold their order: [`AppSecret::verify`]
//! proves the body came from Meta, [`read()`] reads a [`Proven`] body into the channel's events, and
//! a caller answers Meta 200 whatever was read, keeping each [`Unread`] part. [`VerifyToken::answer`]
//! answers the subscription handshake. Each channel's module writes the bodies a send posts and
//! reads Meta's answer to them. The crate has no transport: it takes the bytes a call carries and
//! returns what to answer and what to post.
//!
//! ```
//! use meta_business_messaging::whatsapp::{Content, Kind, Request, send};
//! use meta_business_messaging::{AppSecret, WhatsApp, read};
//!
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! # let secret = AppSecret::new("s3cret")?;
//! # let bytes = br#"{"object":"whatsapp_business_account","entry":[{"id":"1","changes":[{"field":"messages","value":{"messaging_product":"whatsapp","metadata":{"display_phone_number":"15550783881","phone_number_id":"106540352242922"},"contacts":[{"profile":{"name":"Sheena"},"wa_id":"16505551234"}],"messages":[{"from":"16505551234","id":"wamid.1","timestamp":"1739321024","type":"text","text":{"body":"Hi"}}]}}]}]}"#;
//! # let header = secret.sign(bytes);
//! # let mut kept = Vec::new();
//! let body = secret.verify(Some(header.as_bytes()), bytes)?;
//! for event in read::<WhatsApp>(&body) {
//!     let event = match event {
//!         Ok(event) => event,
//!         // Meta is answered 200 all the same: the same body would read the same way again.
//!         Err(unread) => { kept.push(unread); continue }
//!     };
//!     let Kind::Message(message) = &event.kind else { continue };
//!     if let Content::Text(text) = &message.content {
//!         let answer = Request::new(message.chat(), send::Text::new(format!("You said: {}", text.body)));
//!         let post: Vec<u8> = answer.reply_to(&message.id).to_json(); // POST /<event.number.id>/messages
//! #       assert!(post.starts_with(b"{"));
//!     }
//! }
//! # Ok(()) }
//! ```

use std::time::Duration;

mod channel;
mod graph;
pub mod handshake;
pub mod instagram;
pub mod messenger;
pub mod proof;
mod read;
pub mod whatsapp;
mod words;

pub use channel::{Channel, Instagram, MessageId, Messenger, WhatsApp};
pub(crate) use graph::answered;
pub use graph::{Answered, GraphError, Reason, reason};
pub use handshake::VerifyToken;
pub use proof::{AppSecret, Proven, Unproven};
pub use read::{Decimal, Fault, Scope, Timestamp, Unread};

/// Each event `body` carries, in the order sent, and each part of it that could not be read.
#[must_use]
pub fn read<C: Channel>(body: &Proven<'_>) -> Vec<Result<C::Event, Unread>> {
    C::read(body)
}

/// How long a call waits for its answer before Meta takes it as failed: the five seconds Messenger's
/// webhooks page states, the strictest bound any of the three channels' pages state.
pub const ANSWER_WITHIN: Duration = Duration::from_secs(5);
