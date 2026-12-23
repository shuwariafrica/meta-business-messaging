//! An Instagram professional account, under Instagram Login or through its Facebook Page: the
//! events [`read::<Instagram>`](crate::read()) gives of a
//! [webhook body](https://developers.facebook.com/documentation/instagram-platform/webhooks/examples),
//! and in [`send`] its sends, which are the Send API's.
//!
//! Meta's examples under Instagram Login show the body as an array of envelopes and through a Page
//! as one envelope; the reader takes either, by the body's first character. An event's leaf types
//! are Messenger's, refined by this channel.

use serde::Deserialize;
use serde_json::value::RawValue;

use crate::channel::{Instagram, MessageId};
use crate::messenger::{self, Attachment, Edit, Party, Postback, Reaction, Referral, WireMessage};
use crate::read::{Fault, Scope, Timestamp, Unread};

/// The account's sends: the Send API's bodies, refined to Instagram.
pub mod send {
    use crate::channel::Instagram;

    pub use crate::messenger::send::{Attachment, Body, Message, QuickReply, Recipient, SenderAction, Source};

    /// A send from the account.
    pub type Request = crate::messenger::send::Request<Instagram>;

    /// What the account shows her: typing, seen, or its reaction to her message.
    pub type Action = crate::messenger::send::Action<Instagram>;

    /// Meta's acceptance of a send from the account.
    pub type Accepted = crate::messenger::send::Accepted<Instagram>;
}

pub use send::{Accepted, Action, Recipient, Request};

/// One event of an Instagram account.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Event {
    /// The account's id: the entry's `id`.
    pub account: String,
    /// Whether the event came on `standby`, another app owning the thread.
    pub standby: bool,
    /// Who acted, where the event names one.
    pub sender: Option<Party>,
    /// Who the event is to, where the event names one.
    pub recipient: Option<Party>,
    /// When Meta says it happened.
    pub timestamp: Option<Timestamp>,
    /// What happened.
    pub kind: Kind,
}

impl Event {
    /// The chat the event is in, as the recipient a send into it names: the person's, by her
    /// Instagram-scoped id, who is an echo's recipient and every other message event's sender; for a
    /// comment, its author's, by the comment ([`Recipient::Comment`]). None where the event names no
    /// person by an id.
    #[must_use]
    pub fn chat(&self) -> Option<Recipient> {
        let person = match &self.kind {
            Kind::Comment(comment) => return Some(Recipient::Comment(comment.id.clone())),
            Kind::Echo(_) => self.recipient.as_ref(),
            _ => self.sender.as_ref(),
        };
        person?.recipient()
    }
}

/// What an Instagram event says.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum Kind {
    /// A person's message.
    Message(Message),
    /// The account's own message, echoed.
    Echo(Echo),
    /// She deleted a message; Meta's terms oblige the app to delete it too.
    Deleted(MessageId<Instagram>),
    /// A person's message whose media the platform cannot convey, with whatever else of it Meta states, such as her words.
    Unsupported(Message),
    /// She saw the message.
    Seen(MessageId<Instagram>),
    /// She edited a message.
    Edit(Edit<Instagram>),
    /// She reacted to a message, or took her reaction back.
    Reaction(Reaction<Instagram>),
    /// She pressed a postback button or an ice breaker.
    Postback(Postback<Instagram>),
    /// She came to an existing thread from a link or an ad.
    Referral(Referral),
    /// A Meta application handed the conversation to this app.
    Handoff(messenger::Handoff),
    /// Someone commented on the account's media: the comment a private reply names.
    Comment(Comment),
}

/// A person's message to an Instagram account.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Message {
    /// Its `mid`.
    pub id: MessageId<Instagram>,
    /// Her words.
    pub text: Option<String>,
    /// The payload of the quick reply she tapped.
    pub quick_reply: Option<String>,
    /// What she answered: a message, or a story of the account's.
    pub reply_to: Option<ReplyTo>,
    /// What she attached.
    pub attachments: Vec<Attachment>,
    /// The ad she came from, on her first message after it.
    pub referral: Option<Referral>,
}

/// The account's own message, echoed.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Echo {
    /// The message.
    pub message: Message,
    /// The app that sent it, where Meta names it.
    pub app_id: Option<String>,
}

/// What a message answers.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ReplyTo {
    /// A message, inline.
    Message(MessageId<Instagram>),
    /// A story of the account's.
    Story {
        /// The story's id.
        id: Option<String>,
        /// Where it is.
        url: Option<String>,
    },
}

/// A comment on the account's media.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Comment {
    /// The comment's id: [`send::Recipient::Comment`] replies to its author privately.
    pub id: String,
    /// Its author.
    pub from: Party,
    /// The author's username.
    pub username: Option<String>,
    /// Its words.
    pub text: Option<String>,
    /// The media commented on.
    pub media_id: Option<String>,
    /// The comment it answers, where it answers one.
    pub parent_id: Option<String>,
}

pub(crate) fn read(body: &[u8]) -> Vec<Result<Event, Unread>> {
    let first = body.iter().find(|b| !b.is_ascii_whitespace());
    let envelopes: Vec<Box<RawValue>> = match first {
        Some(b'[') => match serde_json::from_slice::<Vec<Box<RawValue>>>(body) {
            Ok(all) => all,
            Err(e) => return vec![Err(Unread::body(body, fault(&e)))],
        },
        Some(b'{') => match serde_json::from_slice::<Box<RawValue>>(body) {
            Ok(one) => vec![one],
            Err(e) => return vec![Err(Unread::body(body, fault(&e)))],
        },
        _ => {
            let fault = match serde_json::from_slice::<serde::de::IgnoredAny>(body) {
                Ok(_) => Fault::Shape("a body that is neither an object nor an array".into()),
                Err(_) => Fault::NotJson,
            };
            return vec![Err(Unread::body(body, fault))];
        }
    };
    let mut out = Vec::new();
    for envelope in &envelopes {
        let parsed = match serde_json::from_str::<messenger::WireBody<'_>>(envelope.get()) {
            Ok(parsed) => parsed,
            Err(e) => {
                out.push(Err(Unread::new(Scope::Envelope, None, envelope, fault(&e))));
                continue;
            }
        };
        if parsed.object != "instagram" {
            out.push(Err(Unread::new(Scope::Envelope, None, envelope, Fault::Object(parsed.object))));
            continue;
        }
        messenger::entries(
            &parsed.entry,
            &mut out,
            &|account, standby, raw, out| {
                out.push(event(account, standby, raw.get()).map_err(|fault| Unread::new(Scope::Event, Some(account), raw, fault)));
            },
            &|account, raw, out| out.push(change(account, raw.get()).map_err(|fault| Unread::new(Scope::Change, Some(account), raw, fault))),
        );
    }
    out
}

fn fault(e: &serde_json::Error) -> Fault {
    if e.is_syntax() || e.is_eof() { Fault::NotJson } else { Fault::Shape(e.to_string()) }
}

fn event(account: &str, standby: bool, text: &str) -> Result<Event, Fault> {
    let wire: messenger::WireEvent = serde_json::from_str(text).map_err(messenger::shape)?;
    let members = messenger::members(text)?;
    crate::read::one_kind(&members, &["message", "read", "message_edit", "reaction", "postback", "referral"])?;
    let of = |name: &str| members.get(name).map(|raw| raw.get());
    let kind = if let Some(m) = of("message") {
        message(m)?
    } else if let Some(r) = of("read") {
        #[derive(Deserialize)]
        struct Wire {
            mid: MessageId<Instagram>,
        }
        Kind::Seen(serde_json::from_str::<Wire>(r).map_err(messenger::shape)?.mid)
    } else if let Some(e) = of("message_edit") {
        Kind::Edit(serde_json::from_str::<messenger::WireEdit<Instagram>>(e).map_err(messenger::shape)?.read())
    } else if let Some(r) = of("reaction") {
        Kind::Reaction(serde_json::from_str::<messenger::WireReaction<Instagram>>(r).map_err(messenger::shape)?.read())
    } else if let Some(p) = of("postback") {
        Kind::Postback(serde_json::from_str::<messenger::WirePostback<Instagram>>(p).map_err(messenger::shape)?.read())
    } else if let Some(r) = of("referral") {
        Kind::Referral(serde_json::from_str(r).map_err(messenger::shape)?)
    } else {
        return Err(messenger::unknown(&members));
    };
    Ok(Event { account: account.to_owned(), standby, sender: wire.sender, recipient: Some(wire.recipient), timestamp: wire.timestamp, kind })
}

fn message(text: &str) -> Result<Kind, Fault> {
    #[derive(Deserialize)]
    struct Extra {
        #[serde(default)]
        is_deleted: bool,
        #[serde(default)]
        is_unsupported: bool,
        reply_to: Option<WireReplyTo>,
    }
    #[derive(Deserialize)]
    struct WireReplyTo {
        mid: Option<MessageId<Instagram>>,
        story: Option<WireStory>,
    }
    #[derive(Deserialize)]
    struct WireStory {
        id: Option<String>,
        url: Option<String>,
    }
    if let Some(handoff) = messenger::handoff(text)? {
        return Ok(Kind::Handoff(handoff));
    }
    let wire: WireMessage = serde_json::from_str(text).map_err(messenger::shape)?;
    let extra: Extra = serde_json::from_str(text).map_err(messenger::shape)?;
    let id = MessageId::new(wire.mid);
    if extra.is_deleted {
        return Ok(Kind::Deleted(id));
    }
    let reply_to = extra.reply_to.and_then(|r| match (r.mid, r.story) {
        (Some(mid), _) => Some(ReplyTo::Message(mid)),
        (None, Some(story)) => Some(ReplyTo::Story { id: story.id, url: story.url }),
        (None, None) => None,
    });
    let message = Message {
        id,
        text: wire.text,
        quick_reply: wire.quick_reply.and_then(|q| q.payload),
        reply_to,
        attachments: wire.attachments.into_iter().map(messenger::WireAttachment::read).collect::<Result<_, _>>()?,
        referral: wire.referral,
    };
    Ok(match (wire.is_echo, extra.is_unsupported) {
        (true, _) => Kind::Echo(Echo { message, app_id: wire.app_id }),
        (false, true) => Kind::Unsupported(message),
        (false, false) => Kind::Message(message),
    })
}

fn change(account: &str, text: &str) -> Result<Event, Fault> {
    #[derive(Deserialize)]
    struct Wire<'a> {
        field: String,
        #[serde(borrow)]
        value: &'a RawValue,
    }
    #[derive(Deserialize)]
    struct WireComment {
        #[serde(alias = "comment_id")]
        id: String,
        from: WireFrom,
        text: Option<String>,
        media: Option<WireMedia>,
        parent_id: Option<String>,
    }
    #[derive(Deserialize)]
    struct WireFrom {
        id: String,
        username: Option<String>,
    }
    #[derive(Deserialize)]
    struct WireMedia {
        id: Option<String>,
    }
    let wire: Wire<'_> = serde_json::from_str(text).map_err(messenger::shape)?;
    if wire.field != "comments" {
        return Err(Fault::Kind(format!("change on the `{}` field", wire.field)));
    }
    let c: WireComment = serde_json::from_str(wire.value.get()).map_err(messenger::shape)?;
    let comment =
        Comment { id: c.id, from: Party::Id(c.from.id), username: c.from.username, text: c.text, media_id: c.media.and_then(|m| m.id), parent_id: c.parent_id };
    Ok(Event { account: account.to_owned(), standby: false, sender: None, recipient: None, timestamp: None, kind: Kind::Comment(comment) })
}

impl crate::Channel for Instagram {
    type Event = Event;
}

impl crate::channel::sealed::Sealed for Instagram {
    fn read(body: &crate::Proven<'_>) -> Vec<Result<Event, Unread>> {
        read(body.as_bytes())
    }
}
