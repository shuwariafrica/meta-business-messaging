//! A Facebook Page: the events [`read::<Messenger>`](crate::read()) gives of a
//! [webhook body](https://developers.facebook.com/documentation/business-messaging/messenger-platform/webhooks),
//! and in [`send`] the Send API's bodies, which an Instagram account's sends share.
//!
//! A body carries entries of one or more Pages, each with its `messaging` events, or its `standby`
//! events where another app owns the thread. Each event is read on its own, and an event of a kind
//! this crate does not read is an [`Unread`] of [`Fault::Kind`], kept whole.

use serde::{Deserialize, Deserializer};
use serde_json::value::RawValue;

use crate::channel::{MessageId, Messenger};
use crate::read::{self, Fault, Scope, Timestamp, Unread};
use crate::words::words;

pub mod send;

pub use send::{Recipient, Upload};

/// A send from the Page.
pub type Request = send::Request<Messenger>;

/// What the Page shows her: typing, seen, or its reaction to her message.
pub type Action = send::Action<Messenger>;

/// Meta's acceptance of a send from the Page.
pub type Accepted = send::Accepted<Messenger>;

/// One event of a Page.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Event {
    /// The Page's id: the entry's `id`.
    pub page: String,
    /// Whether the event came on `standby`: another app owns the thread, and this one may read and
    /// not answer.
    pub standby: bool,
    /// Who acted: the person, or the Page on an echo. Absent on an event of the Page itself.
    pub sender: Option<Party>,
    /// Who the event is to.
    pub recipient: Party,
    /// When Meta says it happened. Absent on a delivery, which carries its watermark.
    pub timestamp: Option<Timestamp>,
    /// What happened.
    pub kind: Kind,
}

impl Event {
    /// The chat the event is in, as the recipient a send into it names: the person's, by the id the
    /// platform scoped to her, who is an echo's recipient and every other event's sender. None for an
    /// event of the Page alone, and for a person known only by a `user_ref`, whom no [`Recipient`] of this
    /// version names. An event on [`standby`](Self::standby) is another app's to answer.
    #[must_use]
    pub fn chat(&self) -> Option<Recipient> {
        let person = if matches!(self.kind, Kind::Echo(_)) { Some(&self.recipient) } else { self.sender.as_ref() };
        person?.recipient()
    }
}

/// A party to an event: by the id the platform scoped to it, or, for a person who acted through a
/// plugin or a link before she messaged the Page, by a reference.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Party {
    /// A Page-scoped id, an Instagram-scoped id, or the asset's own id.
    Id(String),
    /// A `user_ref`.
    UserRef(String),
}

impl Party {
    /// The recipient that names the party, where one of this version can.
    pub(crate) fn recipient(&self) -> Option<Recipient> {
        match self {
            Self::Id(id) => Some(Recipient::Id(id.clone())),
            Self::UserRef(_) => None,
        }
    }
}

impl<'de> Deserialize<'de> for Party {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct Wire {
            #[serde(default, deserialize_with = "optional_id")]
            id: Option<String>,
            user_ref: Option<String>,
        }
        match Wire::deserialize(d)? {
            Wire { id: Some(id), .. } => Ok(Self::Id(id)),
            Wire { id: None, user_ref: Some(reference) } => Ok(Self::UserRef(reference)),
            Wire { id: None, user_ref: None } => Err(serde::de::Error::custom("a party with neither `id` nor `user_ref`")),
        }
    }
}

fn optional_id<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    read::id_text(d).map(Some)
}

/// What a Page event says.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum Kind {
    /// A person's message.
    Message(Message),
    /// The Page's own message, sent from any app or the Page's inbox, echoed to it.
    Echo(Echo),
    /// The Page's messages reached her: those it names, and every one before the watermark.
    Delivery(Delivery),
    /// She read every Page message before the watermark.
    Read(Timestamp),
    /// She edited a message.
    Edit(Edit),
    /// She reacted to a message, or took her reaction back.
    Reaction(Reaction),
    /// She pressed a postback button, Get Started or a menu item.
    Postback(Postback),
    /// She came to an existing thread from a link or an ad.
    Referral(Referral),
    /// She opted in to the Page's marketing messages, or stopped or resumed them.
    Optin(Optin),
    /// The thread's ownership changed between apps.
    Handover(Handover),
    /// A Meta application handed the conversation to this app, with words for the business.
    Handoff(Handoff),
    /// Meta warned, blocked or unblocked the Page's messaging.
    PolicyEnforcement(PolicyEnforcement),
    /// She judged a message of the Page's good or bad.
    Feedback(Feedback),
}

/// A Meta application's handoff of a conversation to this app: words for the business, which Meta
/// does not keep, and why, where Meta states it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[non_exhaustive]
pub struct Handoff {
    /// The words for the business.
    #[serde(alias = "admin_text")]
    pub text: String,
    /// Why the conversation was handed over.
    #[serde(rename = "handoff_reason")]
    pub reason: Option<HandoffReason>,
}

words! {
    /// Why a Meta Business Agent handed a conversation over.
    pub enum HandoffReason {
        /// She means to buy.
        PurchaseIntent = "purchase_intent",
        /// She has paid.
        PaymentReceived = "payment_received",
        /// She asked for a person.
        HumanRequested = "human_requested",
        /// Another reason.
        Another = "other",
    }
}

/// A person's message to a Page.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Message {
    /// Its `mid`.
    pub id: MessageId<Messenger>,
    /// Her words.
    pub text: Option<String>,
    /// The payload of the quick reply she tapped, which the business set.
    pub quick_reply: Option<String>,
    /// The message she answered.
    pub reply_to: Option<MessageId<Messenger>>,
    /// What she attached.
    pub attachments: Vec<Attachment>,
    /// The ad or the shop product she came from, on her first message after it.
    pub referral: Option<Referral>,
    /// The bot commands her message invoked, by name.
    pub commands: Vec<String>,
}

/// The Page's own message, echoed.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Echo {
    /// The message.
    pub message: Message,
    /// The app that sent it, which the Page's own inbox has an id of its own for.
    pub app_id: Option<String>,
    /// The `metadata` the send carried.
    pub metadata: Option<String>,
}

/// What a person attached, or the Page did, by its `type`. One set for Pages and Instagram accounts.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Attachment {
    /// An image or a GIF, fetched from `url`, which the platform signed.
    Image {
        /// Where the bytes are.
        url: String,
    },
    /// A video.
    Video {
        /// Where the bytes are.
        url: String,
    },
    /// Audio.
    Audio {
        /// Where the bytes are.
        url: String,
    },
    /// A file.
    File {
        /// Where the bytes are.
        url: String,
    },
    /// A sticker, by the platform's persistent id for it.
    Sticker {
        /// Where the image is.
        url: Option<String>,
        /// The sticker's id: `369239263222822` is the Like sticker.
        sticker_id: Option<String>,
    },
    /// A shared post or reel, by its `type` (`post`, `ig_post`, `share`, `reel`, `ig_reel`).
    Shared {
        /// The `type`.
        kind: String,
        /// Where it is.
        url: Option<String>,
        /// Its title or caption.
        title: Option<String>,
        /// The post's or the reel's id.
        id: Option<String>,
    },
    /// A link Messenger could not render otherwise.
    Fallback {
        /// The link.
        url: Option<String>,
        /// Its title.
        title: Option<String>,
    },
    /// An Instagram story that mentioned the account.
    StoryMention {
        /// Where the story is.
        url: String,
    },
    /// Media that may be seen once, which the platform conveys without a URL.
    Ephemeral,
    /// An appointment booked with the Page.
    Appointment(Appointment),
    /// An attachment of a type this crate does not read: its `type`, and the attachment as JSON text.
    Other {
        /// The `type`.
        kind: String,
        /// The attachment, as the body carries it.
        raw: String,
    },
}

/// An appointment booked through a Page.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[non_exhaustive]
pub struct Appointment {
    /// The booking's id.
    pub booking_id: String,
    /// Its state.
    pub status: AppointmentStatus,
    /// When it starts.
    #[serde(rename = "start_time", deserialize_with = "read::seconds_as_number")]
    pub start: Timestamp,
    /// When it ends.
    #[serde(rename = "end_time", deserialize_with = "read::seconds_as_number")]
    pub end: Timestamp,
    /// Its time zone, an IANA identifier such as `Africa/Nairobi`.
    pub timezone: String,
}

words! {
    /// An appointment's state.
    pub enum AppointmentStatus {
        /// Asked for.
        Requested = "requested",
        /// Confirmed.
        Confirmed = "confirmed",
        /// Declined.
        Declined = "declined",
        /// Cancelled.
        Cancelled = "cancelled",
    }
}

/// [A referral](https://developers.facebook.com/documentation/business-messaging/messenger-platform/webhooks/webhook-events/messaging_referrals):
/// how she reached the thread.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[non_exhaustive]
pub struct Referral {
    /// Where she came from.
    pub source: Option<ReferralSource>,
    /// What the referral did.
    #[serde(rename = "type")]
    pub kind: Option<ReferralKind>,
    /// The `ref` the link or the ad set.
    #[serde(rename = "ref")]
    pub reference: Option<String>,
    /// The ad's id.
    pub ad_id: Option<String>,
}

impl Referral {
    /// Whether an ad opened the thread.
    #[must_use]
    pub fn is_ad(&self) -> bool {
        self.source == Some(ReferralSource::Ads)
    }
}

/// Messages the Page sent that reached her.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Delivery {
    /// Some of the messages, where Meta names them.
    pub ids: Vec<MessageId<Messenger>>,
    /// Every message sent before this reached her.
    pub watermark: Timestamp,
}

/// An edit of a message.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Edit<C = Messenger> {
    /// The message edited.
    pub id: MessageId<C>,
    /// Its words now.
    pub text: String,
    /// How many times it has been edited.
    pub count: u32,
}

/// A reaction, or its removal.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Reaction<C = Messenger> {
    /// The message reacted to.
    pub id: MessageId<C>,
    /// Whether she reacted or took it back.
    pub action: ReactionAction,
    /// Meta's word for the reaction: `smile`, `angry`, `sad`, `wow`, `love`, `like`, `dislike` or `other`.
    pub word: Option<String>,
    /// The emoji, absent where she took it back.
    pub emoji: Option<String>,
}

words! {
    /// Whether a person reacted or took her reaction back.
    pub enum ReactionAction {
        /// She reacted.
        React = "react",
        /// She took her reaction back.
        Unreact = "unreact",
    }
}

/// A postback: the button, Get Started or menu item she pressed.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Postback<C = Messenger> {
    /// The button's title.
    pub title: Option<String>,
    /// The payload the business set on the button; Meta sends it only to the app that sent the button.
    pub payload: Option<String>,
    /// The message the button was on.
    pub id: Option<MessageId<C>>,
    /// The link or the ad she came from, on a Get Started pressed after one.
    pub referral: Option<Referral>,
}

/// An opt-in to a Page's marketing messages, or her stop or resumption of them.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[non_exhaustive]
pub struct Optin {
    /// What she opted in to: `notification_messages`.
    #[serde(rename = "type")]
    pub kind: Option<String>,
    /// The payload the business set.
    pub payload: Option<String>,
    /// The title she saw.
    pub title: Option<String>,
    /// The token a marketing message to her names.
    #[serde(rename = "notification_messages_token")]
    pub token: Option<String>,
    /// Whether she stopped or resumed them, where she did.
    #[serde(rename = "notification_messages_status")]
    pub status: Option<NotificationStatus>,
    /// Her time zone.
    #[serde(rename = "notification_messages_timezone")]
    pub timezone: Option<String>,
}

/// A change of a thread's owner between apps.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Handover {
    /// An app passed the thread to another.
    Passed {
        /// A Meta Business Agent's words and reason, where it passed the thread.
        handoff: Option<Handoff>,
        /// The app it came from; none from idle mode.
        from: Option<String>,
        /// The app it went to.
        to: Option<String>,
        /// The metadata the passing app set.
        metadata: Option<String>,
    },
    /// An app took the thread.
    Taken {
        /// The app it was taken from; none from idle mode.
        from: Option<String>,
        /// The app that took it.
        to: Option<String>,
        /// The metadata the taking app set.
        metadata: Option<String>,
    },
    /// An app asked for the thread.
    Requested {
        /// The app that asked.
        by: Option<String>,
        /// The metadata it set.
        metadata: Option<String>,
    },
}

/// Meta's action on the Page's messaging.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[non_exhaustive]
pub struct PolicyEnforcement {
    /// What Meta did.
    pub action: PolicyAction,
    /// Why, absent on `unblock`.
    pub reason: Option<String>,
}

/// A person's judgement of a Page's message.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[non_exhaustive]
pub struct Feedback {
    /// The message judged.
    #[serde(rename = "mid")]
    pub id: MessageId<Messenger>,
    /// Her judgement.
    #[serde(rename = "feedback")]
    pub verdict: Verdict,
}

words! {
    /// Where a referral came from.
    pub enum ReferralSource {
        /// A Click-to-Messenger ad.
        Ads = "ADS",
        /// An m.me link.
        Shortlink = "SHORTLINK",
    }
}

words! {
    /// What a referral did.
    pub enum ReferralKind {
        /// Opened the thread.
        OpenThread = "OPEN_THREAD",
    }
}

words! {
    /// Her choice of a Page's marketing messages.
    pub enum NotificationStatus {
        /// She stopped them.
        Stop = "STOP NOTIFICATIONS",
        /// She resumed them.
        Resume = "RESUME NOTIFICATIONS",
    }
}

words! {
    /// What Meta did to a Page under its policies.
    pub enum PolicyAction {
        /// It warned the Page.
        Warning = "warning",
        /// It blocked the Page's messaging.
        Block = "block",
        /// It lifted the block.
        Unblock = "unblock",
    }
}

words! {
    /// A person's judgement of a Page's message.
    pub enum Verdict {
        /// `Good response`.
        Good = "Good response",
        /// `Bad response`.
        Bad = "Bad response",
    }
}

// The wire, shared with Instagram's reader.

#[derive(Deserialize)]
pub(crate) struct WireBody<'a> {
    pub(crate) object: String,
    #[serde(borrow)]
    pub(crate) entry: Vec<&'a RawValue>,
}

#[derive(Deserialize)]
pub(crate) struct WireEntry<'a> {
    #[serde(deserialize_with = "read::id_text")]
    pub(crate) id: String,
    #[serde(borrow, default)]
    pub(crate) messaging: Vec<&'a RawValue>,
    #[serde(borrow, default)]
    pub(crate) standby: Vec<&'a RawValue>,
    #[serde(borrow, default)]
    pub(crate) changes: Vec<&'a RawValue>,
}

#[derive(Deserialize)]
pub(crate) struct WireEvent {
    pub(crate) sender: Option<Party>,
    pub(crate) recipient: Party,
    #[serde(default, deserialize_with = "instant")]
    pub(crate) timestamp: Option<Timestamp>,
}

/// An event's instant: Unix milliseconds as a number, as every event example but one writes it; the
/// postback page's example writes ten digits as text, which is Unix seconds. Meta's pages state the
/// unit of neither, so a value below 10^11 - before 5138 AD in seconds, 1973 in milliseconds - is
/// read as seconds and any other as milliseconds.
fn instant<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Timestamp>, D::Error> {
    let text = read::id_text(d)?;
    let n: u64 = text.parse().map_err(|_| serde::de::Error::custom("a timestamp that is not a number"))?;
    let millis = if n < 100_000_000_000 { n.checked_mul(1000) } else { Some(n) };
    millis.and_then(Timestamp::from_unix_millis).map(Some).ok_or_else(|| serde::de::Error::custom("a timestamp past the year 9999"))
}

/// The message `text` as a handoff: `admin_text` with no `mid`, as Meta's page states such a
/// message carries no `mid` and no `text`.
pub(crate) fn handoff(text: &str) -> Result<Option<Handoff>, Fault> {
    #[derive(Deserialize)]
    struct Wire {
        mid: Option<String>,
        admin_text: Option<String>,
    }
    let wire: Wire = serde_json::from_str(text).map_err(shape)?;
    if wire.mid.is_none() && wire.admin_text.is_some() { serde_json::from_str(text).map(Some).map_err(shape) } else { Ok(None) }
}

#[allow(clippy::needless_pass_by_value)] // Used as `map_err(shape)`.
pub(crate) fn shape(e: serde_json::Error) -> Fault {
    Fault::Shape(e.to_string())
}

/// The members of the event `text` other than its sender, recipient and timestamp: the one that
/// names its kind.
pub(crate) fn members(text: &str) -> Result<read::Members<'_>, Fault> {
    let mut all = read::members(text)?;
    for common in ["sender", "recipient", "timestamp"] {
        all.remove(common);
    }
    Ok(all)
}

pub(crate) fn unknown(members: &read::Members<'_>) -> Fault {
    Fault::Kind(format!("event of `{}`", members.keys().map(AsRef::as_ref).collect::<Vec<&str>>().join("`, `")))
}

/// The members that name a Page event's kind.
const KINDS: [&str; 13] = [
    "message",
    "delivery",
    "read",
    "message_edit",
    "reaction",
    "postback",
    "referral",
    "optin",
    "policy_enforcement",
    "response_feedback",
    "pass_thread_control",
    "take_thread_control",
    "request_thread_control",
];

#[derive(Deserialize)]
pub(crate) struct WireMessage {
    pub(crate) mid: String,
    pub(crate) text: Option<String>,
    pub(crate) quick_reply: Option<WirePayload>,
    #[serde(default)]
    pub(crate) is_echo: bool,
    #[serde(default, deserialize_with = "optional_id")]
    pub(crate) app_id: Option<String>,
    pub(crate) metadata: Option<String>,
    #[serde(default)]
    pub(crate) attachments: Vec<WireAttachment>,
    pub(crate) referral: Option<Referral>,
}

#[derive(Deserialize)]
pub(crate) struct WirePayload {
    pub(crate) payload: Option<String>,
}

#[derive(Deserialize)]
pub(crate) struct WireAttachment {
    #[serde(rename = "type")]
    kind: String,
    payload: Option<Box<RawValue>>,
}

impl WireAttachment {
    pub(crate) fn read(self) -> Result<Attachment, Fault> {
        #[derive(Deserialize, Default)]
        struct Payload {
            url: Option<String>,
            title: Option<String>,
            #[serde(default, deserialize_with = "optional_id")]
            sticker_id: Option<String>,
            #[serde(default, deserialize_with = "optional_id")]
            id: Option<String>,
            #[serde(default, deserialize_with = "optional_id")]
            reel_video_id: Option<String>,
            #[serde(default, deserialize_with = "optional_id")]
            ig_post_media_id: Option<String>,
        }
        let raw = || format!("{{\"type\":{},\"payload\":{}}}", serde_json::Value::String(self.kind.clone()), self.payload.as_ref().map_or("null", |p| p.get()));
        if self.kind == "appointment_booking" {
            let text = self.payload.as_ref().map_or("null", |p| p.get());
            return serde_json::from_str(text).map(Attachment::Appointment).map_err(shape);
        }
        let payload: Payload = match &self.payload {
            Some(p) => serde_json::from_str(p.get()).map_err(shape)?,
            None => Payload::default(),
        };
        let url = |kind: &str| payload.url.clone().ok_or_else(|| Fault::Shape(format!("an `{kind}` attachment with no URL")));
        Ok(match self.kind.as_str() {
            "image" if payload.sticker_id.is_some() => Attachment::Sticker { url: payload.url, sticker_id: payload.sticker_id },
            "image" => Attachment::Image { url: url("image")? },
            "video" => Attachment::Video { url: url("video")? },
            "audio" => Attachment::Audio { url: url("audio")? },
            "file" => Attachment::File { url: url("file")? },
            "sticker" => Attachment::Sticker { url: payload.url, sticker_id: payload.sticker_id },
            "post" | "ig_post" | "share" | "reel" | "ig_reel" => Attachment::Shared {
                kind: self.kind.clone(),
                url: payload.url,
                title: payload.title,
                id: payload.id.or(payload.reel_video_id).or(payload.ig_post_media_id),
            },
            "fallback" => Attachment::Fallback { url: payload.url, title: payload.title },
            "story_mention" => Attachment::StoryMention { url: url("story_mention")? },
            "ephemeral" => Attachment::Ephemeral,
            _ => Attachment::Other { kind: self.kind.clone(), raw: raw() },
        })
    }
}

#[derive(Deserialize)]
#[serde(bound = "")]
pub(crate) struct WireReaction<C> {
    mid: MessageId<C>,
    action: ReactionAction,
    reaction: Option<String>,
    emoji: Option<String>,
}

impl<C> WireReaction<C> {
    pub(crate) fn read(self) -> Reaction<C> {
        Reaction { id: self.mid, action: self.action, word: self.reaction, emoji: self.emoji }
    }
}

#[derive(Deserialize)]
#[serde(bound = "")]
pub(crate) struct WireEdit<C> {
    mid: MessageId<C>,
    text: String,
    num_edit: u32,
}

impl<C> WireEdit<C> {
    pub(crate) fn read(self) -> Edit<C> {
        Edit { id: self.mid, text: self.text, count: self.num_edit }
    }
}

#[derive(Deserialize)]
#[serde(bound = "")]
pub(crate) struct WirePostback<C> {
    title: Option<String>,
    payload: Option<String>,
    mid: Option<MessageId<C>>,
    referral: Option<Referral>,
}

impl<C> WirePostback<C> {
    pub(crate) fn read(self) -> Postback<C> {
        Postback { title: self.title, payload: self.payload, id: self.mid, referral: self.referral }
    }
}

#[derive(Deserialize)]
struct WireHandover {
    #[serde(default, deserialize_with = "optional_id")]
    previous_owner_app_id: Option<String>,
    #[serde(default, deserialize_with = "optional_id")]
    new_owner_app_id: Option<String>,
    #[serde(default, deserialize_with = "optional_id")]
    requested_owner_app_id: Option<String>,
    metadata: Option<String>,
    thread_control_metadata: Option<Handoff>,
}

pub(crate) fn handover(members: &read::Members<'_>) -> Option<Result<Handover, Fault>> {
    let read = |raw: &RawValue| serde_json::from_str::<WireHandover>(raw.get()).map_err(shape);
    if let Some(raw) = members.get("pass_thread_control") {
        return Some(read(raw).map(|w| Handover::Passed {
            handoff: w.thread_control_metadata,
            from: w.previous_owner_app_id,
            to: w.new_owner_app_id,
            metadata: w.metadata,
        }));
    }
    if let Some(raw) = members.get("take_thread_control") {
        return Some(read(raw).map(|w| Handover::Taken { from: w.previous_owner_app_id, to: w.new_owner_app_id, metadata: w.metadata }));
    }
    members.get("request_thread_control").map(|raw| read(raw).map(|w| Handover::Requested { by: w.requested_owner_app_id, metadata: w.metadata }))
}

/// What a reader gives: each event, or the part it could not read.
pub(crate) type Read<E> = Vec<Result<E, Unread>>;

/// How an entry's event is read: of the asset, whether on standby, the event, into the reading.
pub(crate) type OnEvent<'f, E> = &'f dyn Fn(&str, bool, &RawValue, &mut Read<E>);

/// How an entry's change is read: of the asset, the change, into the reading.
pub(crate) type OnChange<'f, E> = &'f dyn Fn(&str, &RawValue, &mut Read<E>);

/// Each entry of a Page-platform body, with its events read by `event` and its changes by `change`.
pub(crate) fn entries<E>(entry: &[&RawValue], out: &mut Read<E>, event: OnEvent<'_, E>, change: OnChange<'_, E>) {
    for raw_entry in entry {
        let parsed = match serde_json::from_str::<WireEntry<'_>>(raw_entry.get()) {
            Ok(parsed) => parsed,
            Err(e) => {
                out.push(Err(Unread::new(Scope::Entry, None, raw_entry, Fault::Shape(e.to_string()))));
                continue;
            }
        };
        if parsed.messaging.is_empty() && parsed.standby.is_empty() && parsed.changes.is_empty() {
            out.push(Err(Unread::new(Scope::Entry, Some(&parsed.id), raw_entry, Fault::Kind("entry of no event".into()))));
        }
        for raw in &parsed.messaging {
            event(&parsed.id, false, raw, out);
        }
        for raw in &parsed.standby {
            event(&parsed.id, true, raw, out);
        }
        for raw in &parsed.changes {
            change(&parsed.id, raw, out);
        }
    }
}

pub(crate) fn read(body: &[u8]) -> Vec<Result<Event, Unread>> {
    let parsed = match serde_json::from_slice::<WireBody<'_>>(body) {
        Ok(parsed) => parsed,
        Err(e) if e.is_syntax() || e.is_eof() => return vec![Err(Unread::body(body, Fault::NotJson))],
        Err(e) => return vec![Err(Unread::body(body, Fault::Shape(e.to_string())))],
    };
    if parsed.object != "page" {
        return vec![Err(Unread::body(body, Fault::Object(parsed.object)))];
    }
    let mut out = Vec::new();
    entries(
        &parsed.entry,
        &mut out,
        &|page, standby, raw, out| out.push(event(page, standby, raw.get()).map_err(|fault| Unread::new(Scope::Event, Some(page), raw, fault))),
        &|page, raw, out| out.push(Err(Unread::new(Scope::Change, Some(page), raw, Fault::Kind("change of a Page's feed".into())))),
    );
    out
}

fn event(page: &str, standby: bool, text: &str) -> Result<Event, Fault> {
    let wire: WireEvent = serde_json::from_str(text).map_err(shape)?;
    let members = members(text)?;
    read::one_kind(&members, &KINDS)?;
    let of = |name: &str| members.get(name).map(|raw| raw.get());
    let kind = if let Some(m) = of("message") {
        message(m)?
    } else if let Some(d) = of("delivery") {
        #[derive(Deserialize)]
        struct Wire {
            #[serde(default)]
            mids: Vec<MessageId<Messenger>>,
            #[serde(deserialize_with = "read::millis")]
            watermark: Timestamp,
        }
        let w: Wire = serde_json::from_str(d).map_err(shape)?;
        Kind::Delivery(Delivery { ids: w.mids, watermark: w.watermark })
    } else if let Some(r) = of("read") {
        #[derive(Deserialize)]
        struct Wire {
            #[serde(deserialize_with = "read::millis")]
            watermark: Timestamp,
        }
        Kind::Read(serde_json::from_str::<Wire>(r).map_err(shape)?.watermark)
    } else if let Some(e) = of("message_edit") {
        Kind::Edit(serde_json::from_str::<WireEdit<Messenger>>(e).map_err(shape)?.read())
    } else if let Some(r) = of("reaction") {
        Kind::Reaction(serde_json::from_str::<WireReaction<Messenger>>(r).map_err(shape)?.read())
    } else if let Some(p) = of("postback") {
        Kind::Postback(serde_json::from_str::<WirePostback<Messenger>>(p).map_err(shape)?.read())
    } else if let Some(r) = of("referral") {
        Kind::Referral(serde_json::from_str(r).map_err(shape)?)
    } else if let Some(o) = of("optin") {
        Kind::Optin(serde_json::from_str(o).map_err(shape)?)
    } else if let Some(p) = of("policy_enforcement") {
        Kind::PolicyEnforcement(serde_json::from_str(p).map_err(shape)?)
    } else if let Some(f) = of("response_feedback") {
        Kind::Feedback(serde_json::from_str(f).map_err(shape)?)
    } else if let Some(handover) = handover(&members) {
        Kind::Handover(handover?)
    } else {
        return Err(unknown(&members));
    };
    Ok(Event { page: page.to_owned(), standby, sender: wire.sender, recipient: wire.recipient, timestamp: wire.timestamp, kind })
}

fn message(text: &str) -> Result<Kind, Fault> {
    #[derive(Deserialize)]
    struct ReplyTo {
        mid: Option<MessageId<Messenger>>,
    }
    #[derive(Deserialize)]
    struct Command {
        name: String,
    }
    #[derive(Deserialize)]
    struct Extra {
        reply_to: Option<ReplyTo>,
        #[serde(default)]
        commands: Vec<Command>,
    }
    if let Some(handoff) = handoff(text)? {
        return Ok(Kind::Handoff(handoff));
    }
    let wire: WireMessage = serde_json::from_str(text).map_err(shape)?;
    let extra: Extra = serde_json::from_str(text).map_err(shape)?;
    let message = Message {
        id: MessageId::new(wire.mid),
        text: wire.text,
        quick_reply: wire.quick_reply.and_then(|q| q.payload),
        reply_to: extra.reply_to.and_then(|r| r.mid),
        attachments: wire.attachments.into_iter().map(WireAttachment::read).collect::<Result<_, _>>()?,
        referral: wire.referral,
        commands: extra.commands.into_iter().map(|c| c.name).collect(),
    };
    Ok(if wire.is_echo { Kind::Echo(Echo { message, app_id: wire.app_id, metadata: wire.metadata }) } else { Kind::Message(message) })
}

impl crate::Channel for Messenger {
    type Event = Event;
}

impl crate::channel::sealed::Sealed for Messenger {
    fn read(body: &crate::Proven<'_>) -> Vec<Result<Event, Unread>> {
        read(body.as_bytes())
    }
}
