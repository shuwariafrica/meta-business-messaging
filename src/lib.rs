//! Meta's business messaging protocol for the three assets a business answers customers on: a
//! WhatsApp business number, a Facebook Page and an Instagram professional account.
//!
//! A webhook call is answered in three steps, and the types hold their order: [`AppSecret::verify`]
//! proves the body came from Meta, [`read()`] reads a [`Proven`] body into the channel's events, and
//! a caller answers Meta 200 whatever was read, keeping each [`Unread`] part. [`VerifyToken::answer`]
//! answers the subscription handshake. Each channel's module writes the bodies a send posts and
//! reads Meta's answer to them. The crate has no transport: it takes the bytes a call carries and
//! returns what to answer and what to post.

use std::time::Duration;

mod channel;
mod graph;
pub mod handshake;
pub mod instagram;
pub mod messenger;
pub mod proof;
mod read;
pub mod send;
pub mod whatsapp;
mod words;

pub use channel::{Channel, Instagram, MessageId, Messenger, WhatsApp};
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
