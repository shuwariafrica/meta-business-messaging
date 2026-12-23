//! A WhatsApp business number: the events [`read::<WhatsApp>`](crate::read()) gives of a
//! [webhook body](https://developers.facebook.com/documentation/business-messaging/whatsapp/webhooks/overview),
//! and in [`send`] the bodies a send posts.
//!
//! A body carries changes of one or more business accounts, each on a webhook field. This crate reads
//! the `messages`, `smb_message_echoes` and `user_preferences` fields; a change on any other field
//! the app subscribes to is an [`Unread`] of [`Fault::Kind`], kept whole.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;

use crate::channel::{MessageId, WhatsApp};
use crate::read::{self, Decimal, Fault, Scope, Timestamp, Unread};
use crate::words::words;

pub mod send;

pub use send::{Recipient, Request};

/// One event of a WhatsApp body, with the business account and number it is of.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Event {
    /// The WhatsApp Business Account's id: the entry's `id`.
    pub account: String,
    /// The business number the event is of.
    pub number: Number,
    /// What happened.
    pub kind: Kind,
}

/// A business number, as a webhook's `metadata` names it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[non_exhaustive]
pub struct Number {
    /// The number's id, which a send's path names: `POST /<id>/messages`.
    #[serde(rename = "phone_number_id")]
    pub id: String,
    /// The number as WhatsApp users see it.
    #[serde(rename = "display_phone_number")]
    pub display: String,
}

/// What a WhatsApp event says.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum Kind {
    /// A message from a user, or a notice about her.
    Message(Message),
    /// What became of a message the number sent.
    Status(Status),
    /// A message the business sent from the WhatsApp Business app or a linked device, on the
    /// `smb_message_echoes` field.
    Echo(Echo),
    /// A user's stop or resumption of the business's marketing messages, on `user_preferences`.
    Preference(Preference),
    /// A problem on the number or the account that stopped a request, on no message of its own.
    Error(Error),
}

/// A message from a WhatsApp user.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Message {
    /// The message's `wamid`. A redelivery repeats it.
    pub id: MessageId<WhatsApp>,
    /// Who sent it.
    pub sender: User,
    /// When Meta says it was sent.
    pub timestamp: Timestamp,
    /// The message it answers, or that it was forwarded.
    pub context: Option<Context>,
    /// The ad she clicked to send it, on her first message after it.
    pub referral: Option<Referral>,
    /// The group she wrote it in, by the group's id; none for a message to the business alone.
    pub group: Option<String>,
    /// What it says.
    pub content: Content,
}

impl Message {
    /// The chat she wrote it in, as the recipient a send into it names: the group, where she wrote in one,
    /// else her own. An answer to her alone, out of a group, names [`User::recipient`].
    #[must_use]
    pub fn chat(&self) -> Recipient {
        self.group.clone().map_or_else(|| self.sender.recipient(), Recipient::Group)
    }
}

/// A WhatsApp user: by her number, her business-scoped id, or both, and the name her profile shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct User {
    number: Option<String>,
    scoped: Option<String>,
    name: Option<String>,
    handle: Option<String>,
    parent: Option<String>,
    identity: Option<String>,
}

impl User {
    /// Her phone number, where the platform shares it. Meta omits it for a user with a username who
    /// has not messaged the number lately and is not in its contacts.
    #[must_use]
    pub fn number(&self) -> Option<&str> {
        self.number.as_deref()
    }

    /// Her [business-scoped id](https://developers.facebook.com/documentation/business-messaging/whatsapp/business-scoped-user-ids).
    #[must_use]
    pub fn user_id(&self) -> Option<&str> {
        self.scoped.as_deref()
    }

    /// Her profile name, where the body states it.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// Her [parent business-scoped id](https://developers.facebook.com/documentation/business-messaging/whatsapp/business-scoped-user-ids),
    /// one id across a portfolio's numbers, where the portfolio is enrolled in them.
    #[must_use]
    pub fn parent_user_id(&self) -> Option<&str> {
        self.parent.as_deref()
    }

    /// The hash of her identity, where the number has the identity change check on: a send that names it
    /// with [`Request::identity`](send::Request::identity) is delivered only while her identity is the same.
    #[must_use]
    pub fn identity_key_hash(&self) -> Option<&str> {
        self.identity.as_deref()
    }

    /// Her WhatsApp username, where she has one.
    #[must_use]
    pub fn username(&self) -> Option<&str> {
        self.handle.as_deref()
    }

    /// The recipient a send to her alone names, in a group or out of one: her number where the platform
    /// shares it, else her business-scoped id. The reader admits no user with neither.
    #[must_use]
    pub fn recipient(&self) -> Recipient {
        match (&self.number, &self.scoped) {
            (Some(number), _) => Recipient::Number(number.clone()),
            (None, Some(id)) => Recipient::User(id.clone()),
            (None, None) => unreachable!("the reader admits no user with neither a number nor an id"),
        }
    }
}

/// What a message answers, or that it was forwarded.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Context {
    /// The business's message she answered: a reply, a button she pressed or an option she chose.
    pub replied_to: Option<MessageId<WhatsApp>>,
    /// Whether, and how often, the message was forwarded.
    pub forwarded: Forwarded,
}

/// How often a message was forwarded before it reached the business.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Forwarded {
    /// Not forwarded.
    No,
    /// Forwarded five times or fewer.
    Yes,
    /// Forwarded more than five times.
    Frequently,
}

/// [A Click-to-WhatsApp ad's referral](https://developers.facebook.com/documentation/business-messaging/whatsapp/webhooks/reference/messages/text).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[non_exhaustive]
pub struct Referral {
    /// What she clicked.
    pub source_type: SourceType,
    /// The ad's or post's id.
    pub source_id: Option<String>,
    /// The ad's or post's URL.
    pub source_url: Option<String>,
    /// The ad's headline.
    pub headline: Option<String>,
    /// The ad's text.
    pub body: Option<String>,
    /// The click's id, absent for an ad in WhatsApp Status.
    pub ctwa_clid: Option<String>,
}

words! {
    /// What a referral's source is.
    pub enum SourceType {
        /// An ad, or a post.
        Ad = "ad",
    }
}

/// What a message says, by its `type`.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum Content {
    /// Words.
    Text(Text),
    /// An image, with its caption.
    Image(Media),
    /// A video, with its caption.
    Video(Media),
    /// An audio file or a voice note.
    Audio(Audio),
    /// A file, with its name and caption.
    Document(Media),
    /// A sticker.
    Sticker(Sticker),
    /// A place she shared.
    Location(Location),
    /// The people whose details she shared.
    Contacts(Vec<Contact>),
    /// Her answer to an interactive message.
    Interactive(Interactive),
    /// A template's quick-reply button she pressed.
    Button(Button),
    /// Her reaction to a message, or its removal.
    Reaction(Reaction),
    /// An order she placed from the catalogue.
    Order(Order),
    /// A change of her number or her business-scoped id.
    System(System),
    /// Her edit of an earlier message.
    Edit(Edit),
    /// Her deletion of an earlier message.
    Revoke(MessageId<WhatsApp>),
    /// A message the platform cannot convey, with its reasons.
    Unsupported(Unsupported),
    /// A message of a type newer than this crate: its `type`, and the message as JSON text.
    Other {
        /// The message's `type`.
        kind: String,
        /// The whole message, as the body carries it.
        raw: String,
    },
}

/// A text message's words.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[non_exhaustive]
pub struct Text {
    /// The words.
    pub body: String,
}

/// Media the platform holds for the number to fetch by `id`, which [`MediaUrl`] locates.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[non_exhaustive]
pub struct Media {
    /// The media's id.
    pub id: String,
    /// Its type.
    pub mime_type: String,
    /// Its SHA-256 digest, as Meta writes it.
    pub sha256: Option<String>,
    /// Her words beside it, on an image, a video or a document.
    pub caption: Option<String>,
    /// The file's name, on a document.
    pub filename: Option<String>,
}

/// An audio message.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Audio {
    /// The audio.
    pub media: Media,
    /// Whether she recorded it as a voice note.
    pub voice: bool,
}

/// A sticker.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Sticker {
    /// The sticker.
    pub media: Media,
    /// Whether it moves.
    pub animated: bool,
}

/// A place.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[non_exhaustive]
pub struct Location {
    /// Degrees north.
    pub latitude: f64,
    /// Degrees east.
    pub longitude: f64,
    /// Its name.
    pub name: Option<String>,
    /// Its address.
    pub address: Option<String>,
    /// Its URL.
    pub url: Option<String>,
}

/// One person's details, as a contacts message carries them both ways: what she shared, and what
/// the business sends with [`send::Content::contacts`]. A caller writes the fields she has and
/// `..Default::default()` for the rest.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Contact {
    /// The name, as formatted and in parts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<ContactName>,
    /// The numbers.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub phones: Vec<ContactPhone>,
    /// The email addresses.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub emails: Vec<ContactEmail>,
    /// The web addresses.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub urls: Vec<ContactUrl>,
    /// The postal addresses.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub addresses: Vec<ContactAddress>,
    /// The birthday, as written: `YYYY-MM-DD` on Meta's page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub birthday: Option<String>,
    /// Where the person works.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub org: Option<ContactOrg>,
}

/// A contact's name.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContactName {
    /// The whole name as shown: a send needs it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub formatted_name: Option<String>,
    /// The first name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_name: Option<String>,
    /// The middle name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub middle_name: Option<String>,
    /// The last name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_name: Option<String>,
    /// A prefix, such as a title.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prefix: Option<String>,
    /// A suffix.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suffix: Option<String>,
}

/// A contact's number.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContactPhone {
    /// The number as written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phone: Option<String>,
    /// Its label, such as `MOBILE`.
    #[serde(default, rename = "type", skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// The number's WhatsApp id, where it has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wa_id: Option<String>,
}

/// A contact's email address.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContactEmail {
    /// The address.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    /// Its label, such as `WORK`.
    #[serde(default, rename = "type", skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

/// A contact's web address.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContactUrl {
    /// The address.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// Its label, such as `Company`.
    #[serde(default, rename = "type", skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

/// A contact's postal address.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContactAddress {
    /// The street and number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub street: Option<String>,
    /// The city.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub city: Option<String>,
    /// The state or region.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
    /// The postal code.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zip: Option<String>,
    /// The country's name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub country: Option<String>,
    /// The country's code, such as `US`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub country_code: Option<String>,
    /// Its label, such as `Office`.
    #[serde(default, rename = "type", skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

/// Where a contact works.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContactOrg {
    /// The company or organisation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub company: Option<String>,
    /// The department.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub department: Option<String>,
    /// The job title.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
}

/// Her answer to an interactive message.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum Interactive {
    /// The row she chose in a list.
    ListReply(Choice),
    /// The reply button she pressed.
    ButtonReply(Choice),
    /// A product from the business's catalogue she sent, asking about it.
    Product(Product),
    /// What she submitted in a Flow: the `nfm_reply`.
    Flow(FlowReply),
    /// An interactive answer of a type newer than this crate.
    Other {
        /// Its `type`.
        kind: String,
        /// The `interactive` object as JSON text.
        raw: String,
    },
}

/// [What she submitted in a Flow](https://developers.facebook.com/documentation/business-messaging/whatsapp/flows/guides/receiveflowresponse).
/// It does not name the Flow, as Meta's page warns: the Flow's own data does where it carries an
/// identifier, or a `flow_token` where the Flow's send set one, which a send of this version does not.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[non_exhaustive]
pub struct FlowReply {
    /// `flow` for a Flow's reply.
    pub name: String,
    /// The words the chat shows for it: `Sent`.
    pub body: String,
    /// The submitted data, as JSON text: its shape is the Flow's, or its endpoint's final answer's.
    pub response_json: String,
}

impl FlowReply {
    /// The `flow_token` the submitted data carries, where it is a JSON object with a string of that name.
    #[must_use]
    pub fn flow_token(&self) -> Option<String> {
        #[derive(Deserialize)]
        struct Token {
            flow_token: Option<String>,
        }
        serde_json::from_str::<Token>(&self.response_json).ok().and_then(|t| t.flow_token)
    }
}

/// An option of the business's: the reply button or list row it offers, and the one she chose,
/// which comes back with the id the business gave it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Choice {
    /// The id the option comes back with.
    pub id: String,
    /// The title shown.
    pub title: String,
    /// The description shown, on a list row.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

impl Choice {
    /// An option titled `title` that comes back as `id`.
    #[must_use]
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> Self {
        Self { id: id.into(), title: title.into(), description: None }
    }

    /// The option with `description` shown under its title, on a list row.
    #[must_use]
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }
}

/// A product of the business's catalogue, as she asked about it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[non_exhaustive]
pub struct Product {
    /// The catalogue's id for it.
    pub retailer_id: String,
    /// Its title.
    pub title: Option<String>,
    /// Its description.
    pub description: Option<String>,
    /// The currency of its prices.
    pub currency_code: Option<String>,
    /// Its price, exactly as the catalogue states it.
    pub price_amount: Option<Decimal>,
    /// Its sale price.
    pub sale_price_amount: Option<Decimal>,
    /// Its page.
    pub url: Option<String>,
}

/// A template's quick-reply button she pressed.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[non_exhaustive]
pub struct Button {
    /// The button's label.
    pub text: String,
    /// The payload the business set on the button.
    pub payload: Option<String>,
}

/// A reaction, or its removal where `emoji` is none.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Reaction {
    /// The message she reacted to.
    pub message_id: MessageId<WhatsApp>,
    /// The emoji; none where she took her reaction back.
    pub emoji: Option<String>,
}

/// An order from the business's catalogue.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[non_exhaustive]
pub struct Order {
    /// The catalogue's id.
    pub catalog_id: String,
    /// Her words beside the order.
    pub text: Option<String>,
    /// The products.
    #[serde(rename = "product_items")]
    pub items: Vec<OrderItem>,
}

/// One product of an order.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[non_exhaustive]
pub struct OrderItem {
    /// The catalogue's id for the product.
    pub product_retailer_id: String,
    /// How many.
    pub quantity: u64,
    /// The price of one, in `currency`, exactly as the catalogue states it.
    pub item_price: Decimal,
    /// The price's currency.
    pub currency: String,
}

/// A change of a user's number or business-scoped id.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[non_exhaustive]
pub struct System {
    /// What changed.
    #[serde(rename = "type")]
    pub kind: SystemKind,
    /// The new number, where it can be shared.
    pub wa_id: Option<String>,
    /// The new business-scoped id.
    pub user_id: Option<String>,
    /// The earlier business-scoped id, where it is available.
    pub previous_user_id: Option<String>,
    /// Meta's words for the change.
    pub body: Option<String>,
}

words! {
    /// What a [`System`] message changed.
    pub enum SystemKind {
        /// Her number: the new one is `wa_id`.
        UserChangedNumber = "user_changed_number",
        /// Her business-scoped id, with no number shared.
        UserChangedUserId = "user_changed_user_id",
    }
}

/// A user's edit of an earlier message.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Edit {
    /// The message she edited.
    pub original: MessageId<WhatsApp>,
    /// What it says now.
    pub content: Box<Content>,
}

/// A message the platform cannot convey.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Unsupported {
    /// The type of what she sent, where Meta names it.
    pub kind: Option<String>,
    /// Why it cannot be conveyed.
    pub errors: Vec<Error>,
}

/// What became of a message the number sent.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Status {
    /// The sent message's `wamid`, which the send's acceptance named.
    pub id: MessageId<WhatsApp>,
    /// What became of it.
    pub state: State,
    /// When.
    pub timestamp: Timestamp,
    /// The user's number, or the group's id, it was sent to.
    pub recipient_id: Option<String>,
    /// The participant's number, where it was sent to a group: `recipient_id` is then the group's.
    pub participant: Option<String>,
    /// The hash of the recipient's identity, where the number has the identity change check on.
    pub identity_key_hash: Option<String>,
    /// The user's business-scoped id, where the send named one.
    pub recipient_user_id: Option<String>,
    /// The `callback` the send carried, repeated.
    pub callback: Option<String>,
    /// What Meta charges for it, on `sent` and on one of `delivered` and `read`.
    pub pricing: Option<Pricing>,
    /// Why it failed, on `failed`.
    pub errors: Vec<Error>,
}

words! {
    /// What became of a sent message.
    pub enum State {
        /// Meta's servers sent it.
        Sent = "sent",
        /// It reached her device.
        Delivered = "delivered",
        /// She opened it.
        Read = "read",
        /// She first played the voice note.
        Played = "played",
        /// It could not be sent or delivered; the status's errors say why.
        Failed = "failed",
    }
}

/// [What Meta charges](https://developers.facebook.com/documentation/business-messaging/whatsapp/webhooks/reference/messages/status) for a message, in its words.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[non_exhaustive]
pub struct Pricing {
    /// The pricing model.
    #[serde(rename = "pricing_model")]
    pub model: PricingModel,
    /// Whether, and on which terms, it is charged.
    #[serde(rename = "type")]
    pub kind: Option<PricingType>,
    /// The rate it is charged at.
    pub category: Category,
    /// `paid_exempt` for a service message free under the policy for governments and non-profits.
    pub subtype: Option<String>,
    /// Whether it is billable; Meta will withdraw this, and `kind` with `category` say it.
    pub billable: Option<bool>,
}

words! {
    /// A pricing model.
    pub enum PricingModel {
        /// Per-message pricing.
        Pmp = "PMP",
        /// Conversation-based pricing, on webhooks sent before 1 July 2025.
        Cbp = "CBP",
    }
}

words! {
    /// Whether, and on which terms, a message is charged.
    pub enum PricingType {
        /// Charged.
        Regular = "regular",
        /// Free within the number's free tier.
        FreeCustomerService = "free_customer_service",
        /// Free within an open free entry point window.
        FreeEntryPoint = "free_entry_point",
        /// Free within a group's free tier.
        FreeGroupCustomerService = "free_group_customer_service",
    }
}

words! {
    /// The rate a message is charged at.
    pub enum Category {
        /// Authentication.
        Authentication = "authentication",
        /// Authentication at the international rate.
        AuthenticationInternational = "authentication-international",
        /// Marketing.
        Marketing = "marketing",
        /// Marketing through the Marketing Messages API.
        MarketingLite = "marketing_lite",
        /// A free entry point conversation.
        ReferralConversion = "referral_conversion",
        /// Service.
        Service = "service",
        /// Utility.
        Utility = "utility",
        /// A group's marketing template.
        GroupMarketing = "group_marketing",
        /// A group's non-template message.
        GroupService = "group_service",
        /// A group's utility template.
        GroupUtility = "group_utility",
    }
}

/// A message the business sent outside the Cloud API: from the WhatsApp Business app or a linked
/// device.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Echo {
    /// Its `wamid`.
    pub id: MessageId<WhatsApp>,
    /// Whom it went to: her number as the business entered it, where Meta shows it, and her business-scoped id. Her name is
    /// not stated beside it, and her username only where she has one.
    pub to: User,
    /// When.
    pub timestamp: Timestamp,
    /// What it says.
    pub content: Content,
}

/// A user's marketing preference.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Preference {
    /// Whose.
    pub user: User,
    /// What she chose.
    pub marketing: Marketing,
    /// Which messages it is of: `marketing_messages`.
    pub category: String,
    /// When; none where what Meta wrote is no instant, so a stop is never lost over its hour.
    pub timestamp: Option<Timestamp>,
}

words! {
    /// A user's choice of the business's marketing messages.
    pub enum Marketing {
        /// She stopped them.
        Stop = "stop",
        /// She resumed them.
        Resume = "resume",
    }
}

/// A platform error on a message, a status or a number.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[non_exhaustive]
pub struct Error {
    /// Meta's code.
    pub code: i64,
    /// Its title.
    pub title: Option<String>,
    /// Its message.
    pub message: Option<String>,
    /// Its details.
    #[serde(default, rename = "error_data", deserialize_with = "details")]
    pub details: Option<String>,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let words = self.message.as_deref().or(self.title.as_deref()).unwrap_or("no words given");
        write!(f, "WhatsApp error {}: {words}", self.code)
    }
}

/// Meta's report of why a message, a status or a number failed, which can stand as the cause in a
/// caller's own error.
impl std::error::Error for Error {}

impl Error {
    /// What the code means, where Meta's code says it.
    #[must_use]
    pub const fn reason(&self) -> crate::Reason {
        crate::reason(self.code, None)
    }
}

fn details<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    #[derive(Deserialize)]
    struct Data {
        details: Option<String>,
    }
    Ok(Option::<Data>::deserialize(d)?.and_then(|data| data.details))
}

/// [Where a media id's bytes are](https://developers.facebook.com/documentation/business-messaging/whatsapp/business-phone-numbers/media):
/// a URL valid for five minutes, downloaded under the same access token, with the bytes' type and
/// digest. Read from the lookup's answer by [`MediaUrl::read`].
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[non_exhaustive]
pub struct MediaUrl {
    /// Where the bytes are.
    pub url: String,
    /// Their type.
    pub mime_type: Option<String>,
    /// Their SHA-256 digest, as Meta writes it.
    pub sha256: Option<String>,
}

/// Whether downloaded bytes are the ones a [`MediaUrl`] names by its digest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Digested {
    /// The lookup states no digest.
    Unstated,
    /// The bytes' SHA-256 is the stated one.
    Matches,
    /// The bytes' SHA-256 is another, or the statement is no SHA-256 digest.
    Differs,
}

impl MediaUrl {
    /// The lookup's answer, `GET /<media id>`.
    ///
    /// # Errors
    /// [`crate::Answered`] where the body is a refusal or neither.
    pub fn read(answer: &[u8]) -> Result<Self, crate::Answered> {
        crate::answered(answer)
    }

    /// `bytes` against the digest stated: in base64 as Meta's examples write it, or in hex.
    #[must_use]
    pub fn digested(&self, bytes: &[u8]) -> Digested {
        use sha2::Digest as _;
        let Some(stated) = self.sha256.as_deref().map(str::trim) else { return Digested::Unstated };
        let digest = sha2::Sha256::digest(bytes);
        let hex = digest.iter().fold(String::with_capacity(64), |mut hex, b| {
            use std::fmt::Write as _;
            // Writing into a String cannot fail.
            let _ = write!(hex, "{b:02x}");
            hex
        });
        if stated.trim_end_matches('=') == base64(&digest).trim_end_matches('=') || stated.eq_ignore_ascii_case(&hex) {
            Digested::Matches
        } else {
            Digested::Differs
        }
    }
}

/// `bytes` in base64's standard alphabet, padded (RFC 4648 section 4).
fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let [a, b, c] = [0, 1, 2].map(|k| chunk.get(k).copied().unwrap_or(0));
        let n = u32::from(a) << 16 | u32::from(b) << 8 | u32::from(c);
        for (k, shift) in [18, 12, 6, 0].into_iter().enumerate() {
            let sextet = usize::try_from((n >> shift) & 0x3f).unwrap_or(0);
            out.push(if k <= chunk.len() { char::from(ALPHABET.get(sextet).copied().unwrap_or(b'=')) } else { '=' });
        }
    }
    out
}

// The wire, as Meta's pages give it. Each array of events is read element by element, so one that
// cannot be read is kept whole beside the rest.

#[derive(Deserialize)]
struct WireBody<'a> {
    object: String,
    #[serde(borrow)]
    entry: Vec<&'a RawValue>,
}

#[derive(Deserialize)]
struct WireEntry<'a> {
    id: String,
    #[serde(borrow, default)]
    changes: Vec<&'a RawValue>,
}

#[derive(Deserialize)]
struct WireChange<'a> {
    field: String,
    #[serde(borrow)]
    value: &'a RawValue,
}

#[derive(Deserialize)]
struct WireValue<'a> {
    metadata: Number,
    #[serde(default)]
    contacts: Vec<WireContact>,
    #[serde(borrow, default)]
    messages: Vec<&'a RawValue>,
    #[serde(borrow, default)]
    statuses: Vec<&'a RawValue>,
    #[serde(borrow, default)]
    errors: Vec<&'a RawValue>,
    #[serde(borrow, default)]
    message_echoes: Vec<&'a RawValue>,
    #[serde(borrow, default)]
    user_preferences: Vec<&'a RawValue>,
}

#[derive(Deserialize)]
struct WireContact {
    wa_id: Option<String>,
    user_id: Option<String>,
    parent_user_id: Option<String>,
    identity_key_hash: Option<String>,
    profile: Option<WireProfile>,
}

#[derive(Deserialize)]
struct WireProfile {
    name: Option<String>,
    username: Option<String>,
}

#[derive(Deserialize)]
struct WireMessage {
    from: Option<String>,
    from_user_id: Option<String>,
    from_parent_user_id: Option<String>,
    group_id: Option<String>,
    id: MessageId<WhatsApp>,
    #[serde(deserialize_with = "read::seconds_as_text")]
    timestamp: Timestamp,
    #[serde(rename = "type")]
    kind: String,
    context: Option<WireContext>,
    referral: Option<Referral>,
}

#[derive(Deserialize)]
struct WireContext {
    id: Option<MessageId<WhatsApp>>,
    #[serde(default)]
    forwarded: bool,
    #[serde(default)]
    frequently_forwarded: bool,
}

#[derive(Deserialize)]
struct WireEcho {
    to: Option<String>,
    to_user_id: Option<String>,
    to_parent_user_id: Option<String>,
    id: MessageId<WhatsApp>,
    #[serde(deserialize_with = "read::seconds_as_text")]
    timestamp: Timestamp,
    #[serde(rename = "type")]
    kind: String,
}

#[derive(Deserialize)]
struct WireStatus {
    id: MessageId<WhatsApp>,
    status: State,
    #[serde(deserialize_with = "read::seconds_as_text")]
    timestamp: Timestamp,
    recipient_id: Option<String>,
    recipient_user_id: Option<String>,
    recipient_participant_id: Option<String>,
    recipient_identity_key_hash: Option<String>,
    biz_opaque_callback_data: Option<String>,
    pricing: Option<Pricing>,
    #[serde(default)]
    errors: Vec<Error>,
}

#[derive(Deserialize)]
struct WirePreference {
    wa_id: Option<String>,
    user_id: Option<String>,
    category: String,
    value: Marketing,
    #[serde(default, deserialize_with = "read::seconds_or_none")]
    timestamp: Option<Timestamp>,
}

const OBJECT: &str = "whatsapp_business_account";

pub(crate) fn read(body: &[u8]) -> Vec<Result<Event, Unread>> {
    let parsed = match serde_json::from_slice::<WireBody<'_>>(body) {
        Ok(parsed) => parsed,
        Err(e) if e.is_syntax() || e.is_eof() => return vec![Err(Unread::body(body, Fault::NotJson))],
        Err(e) => return vec![Err(Unread::body(body, Fault::Shape(e.to_string())))],
    };
    if parsed.object != OBJECT {
        return vec![Err(Unread::body(body, Fault::Object(parsed.object)))];
    }
    let mut out = Vec::new();
    for raw_entry in parsed.entry {
        let entry = match serde_json::from_str::<WireEntry<'_>>(raw_entry.get()) {
            Ok(entry) => entry,
            Err(e) => {
                out.push(Err(Unread::new(Scope::Entry, None, raw_entry, Fault::Shape(e.to_string()))));
                continue;
            }
        };
        if entry.changes.is_empty() {
            out.push(Err(Unread::new(Scope::Entry, Some(&entry.id), raw_entry, Fault::Kind("entry of no change".into()))));
        }
        for raw_change in entry.changes {
            read_change(&entry.id, raw_change, &mut out);
        }
    }
    out
}

fn read_change(account: &str, raw: &RawValue, out: &mut Vec<Result<Event, Unread>>) {
    let unread = |fault| Unread::new(Scope::Change, Some(account), raw, fault);
    let change = match serde_json::from_str::<WireChange<'_>>(raw.get()) {
        Ok(change) => change,
        Err(e) => return out.push(Err(unread(Fault::Shape(e.to_string())))),
    };
    if !matches!(change.field.as_str(), "messages" | "smb_message_echoes" | "user_preferences") {
        return out.push(Err(unread(Fault::Kind(format!("change on the `{}` field", change.field)))));
    }
    let value = match serde_json::from_str::<WireValue<'_>>(change.value.get()) {
        Ok(value) => value,
        Err(e) => return out.push(Err(unread(Fault::Shape(e.to_string())))),
    };
    let before = out.len();
    let names: BTreeMap<&str, &WireContact> =
        value.contacts.iter().flat_map(|c| [c.wa_id.as_deref(), c.user_id.as_deref()].into_iter().flatten().map(move |id| (id, c))).collect();
    let event = |kind| Event { account: account.to_owned(), number: value.metadata.clone(), kind };
    let each = |raw: &RawValue, read: &dyn Fn(&str) -> Result<Kind, Fault>| {
        read(raw.get()).map(event).map_err(|fault| Unread::new(Scope::Event, Some(account), raw, fault))
    };
    for raw in &value.messages {
        out.push(each(raw, &|text| message(text, &names).map(Kind::Message)));
    }
    for raw in &value.statuses {
        out.push(each(raw, &|text| status(text).map(Kind::Status)));
    }
    for raw in &value.errors {
        out.push(each(raw, &|text| serde_json::from_str::<Error>(text).map(Kind::Error).map_err(shape)));
    }
    for raw in &value.message_echoes {
        out.push(each(raw, &|text| echo(text, &names).map(Kind::Echo)));
    }
    for raw in &value.user_preferences {
        out.push(each(raw, &|text| preference(text, &names).map(Kind::Preference)));
    }
    if out.len() == before {
        out.push(Err(unread(Fault::Kind(format!("change on the `{}` field with no event of it", change.field)))));
    }
}

#[allow(clippy::needless_pass_by_value)] // Used as `map_err(shape)`.
fn shape(e: serde_json::Error) -> Fault {
    Fault::Shape(e.to_string())
}

fn user(number: Option<String>, user_id: Option<String>, parent: Option<String>, names: &BTreeMap<&str, &WireContact>) -> Result<User, Fault> {
    if number.is_none() && user_id.is_none() {
        return Err(Fault::Shape("a user with neither a number nor a business-scoped id".into()));
    }
    // A contact's `wa_id` is written with no `+`, which a number beside it may carry.
    let contact = [number.as_deref().map(|n| n.trim_start_matches('+')), user_id.as_deref()].into_iter().flatten().find_map(|id| names.get(id));
    let user_id = user_id.or_else(|| contact.and_then(|c| c.user_id.clone()));
    let profile = contact.and_then(|c| c.profile.as_ref());
    let parent = parent.or_else(|| contact.and_then(|c| c.parent_user_id.clone()));
    let identity = contact.and_then(|c| c.identity_key_hash.clone());
    Ok(User { name: profile.and_then(|p| p.name.clone()), handle: profile.and_then(|p| p.username.clone()), number, scoped: user_id, parent, identity })
}

fn message(text: &str, names: &BTreeMap<&str, &WireContact>) -> Result<Message, Fault> {
    let wire: WireMessage = serde_json::from_str(text).map_err(shape)?;
    let said = content(text, &wire.kind)?;
    // A change of her id with no number shared names her by the earlier id alone.
    let earlier = if let Content::System(change) = &said { change.previous_user_id.clone() } else { None };
    let sender = user(wire.from, wire.from_user_id.or(earlier), wire.from_parent_user_id, names)?;
    let context = wire.context.map(|c| Context {
        replied_to: c.id,
        forwarded: if c.frequently_forwarded {
            Forwarded::Frequently
        } else if c.forwarded {
            Forwarded::Yes
        } else {
            Forwarded::No
        },
    });
    Ok(Message { id: wire.id, sender, timestamp: wire.timestamp, context, referral: wire.referral, group: wire.group_id, content: said })
}

/// The content the message's `type` names: the member of that name, read as that type.
fn content(text: &str, kind: &str) -> Result<Content, Fault> {
    #[derive(Deserialize)]
    struct Flags {
        #[serde(default)]
        voice: bool,
        #[serde(default)]
        animated: bool,
    }
    let members = read::members(text)?;
    let of = |name: &str| members.get(name).map(|raw| raw.get()).ok_or_else(|| Fault::Shape(format!("a `{kind}` message with no `{name}`")));
    let parse = |name: &str| -> Result<Media, Fault> { serde_json::from_str(of(name)?).map_err(shape) };
    let flags = |name: &str| -> Result<Flags, Fault> { serde_json::from_str(of(name)?).map_err(shape) };
    Ok(match kind {
        "text" => Content::Text(serde_json::from_str(of("text")?).map_err(shape)?),
        "image" => Content::Image(parse("image")?),
        "video" => Content::Video(parse("video")?),
        "document" => Content::Document(parse("document")?),
        "audio" => Content::Audio(Audio { media: parse("audio")?, voice: flags("audio")?.voice }),
        "sticker" => Content::Sticker(Sticker { media: parse("sticker")?, animated: flags("sticker")?.animated }),
        "location" => Content::Location(serde_json::from_str(of("location")?).map_err(shape)?),
        "contacts" => Content::Contacts(serde_json::from_str(of("contacts")?).map_err(shape)?),
        "button" => Content::Button(serde_json::from_str(of("button")?).map_err(shape)?),
        "order" => Content::Order(serde_json::from_str(of("order")?).map_err(shape)?),
        "system" => Content::System(serde_json::from_str(of("system")?).map_err(shape)?),
        "interactive" => Content::Interactive(interactive(of("interactive")?)?),
        "reaction" => {
            #[derive(Deserialize)]
            struct Wire {
                message_id: MessageId<WhatsApp>,
                emoji: Option<String>,
            }
            let wire: Wire = serde_json::from_str(of("reaction")?).map_err(shape)?;
            Content::Reaction(Reaction { message_id: wire.message_id, emoji: wire.emoji })
        }
        "edit" => {
            #[derive(Deserialize)]
            struct Wire<'a> {
                original_message_id: MessageId<WhatsApp>,
                #[serde(borrow)]
                message: &'a RawValue,
            }
            #[derive(Deserialize)]
            struct Typed {
                #[serde(rename = "type")]
                kind: String,
            }
            let wire: Wire<'_> = serde_json::from_str(of("edit")?).map_err(shape)?;
            let typed: Typed = serde_json::from_str(wire.message.get()).map_err(shape)?;
            Content::Edit(Edit { original: wire.original_message_id, content: Box::new(content(wire.message.get(), &typed.kind)?) })
        }
        "revoke" => {
            #[derive(Deserialize)]
            struct Wire {
                original_message_id: MessageId<WhatsApp>,
            }
            Content::Revoke(serde_json::from_str::<Wire>(of("revoke")?).map_err(shape)?.original_message_id)
        }
        "unsupported" => {
            #[derive(Deserialize)]
            struct Wire {
                #[serde(default)]
                errors: Vec<Error>,
                unsupported: Option<Named>,
            }
            #[derive(Deserialize)]
            struct Named {
                #[serde(rename = "type")]
                kind: Option<String>,
            }
            let wire: Wire = serde_json::from_str(text).map_err(shape)?;
            Content::Unsupported(Unsupported { kind: wire.unsupported.and_then(|u| u.kind), errors: wire.errors })
        }
        other => Content::Other { kind: other.to_owned(), raw: text.to_owned() },
    })
}

fn interactive(text: &str) -> Result<Interactive, Fault> {
    #[derive(Deserialize)]
    struct Wire {
        #[serde(rename = "type")]
        kind: String,
        list_reply: Option<Choice>,
        button_reply: Option<Choice>,
        product: Option<Product>,
        nfm_reply: Option<FlowReply>,
    }
    let wire: Wire = serde_json::from_str(text).map_err(shape)?;
    let missing = |name: &str| Fault::Shape(format!("an interactive `{name}` with no `{name}`"));
    Ok(match wire.kind.as_str() {
        "list_reply" => Interactive::ListReply(wire.list_reply.ok_or_else(|| missing("list_reply"))?),
        "button_reply" => Interactive::ButtonReply(wire.button_reply.ok_or_else(|| missing("button_reply"))?),
        "product" => Interactive::Product(wire.product.ok_or_else(|| missing("product"))?),
        "nfm_reply" => Interactive::Flow(wire.nfm_reply.ok_or_else(|| missing("nfm_reply"))?),
        _ => Interactive::Other { kind: wire.kind, raw: text.to_owned() },
    })
}

fn status(text: &str) -> Result<Status, Fault> {
    let w: WireStatus = serde_json::from_str(text).map_err(shape)?;
    Ok(Status {
        id: w.id,
        state: w.status,
        timestamp: w.timestamp,
        recipient_id: w.recipient_id,
        recipient_user_id: w.recipient_user_id,
        participant: w.recipient_participant_id,
        identity_key_hash: w.recipient_identity_key_hash,
        callback: w.biz_opaque_callback_data,
        pricing: w.pricing,
        errors: w.errors,
    })
}

fn echo(text: &str, names: &BTreeMap<&str, &WireContact>) -> Result<Echo, Fault> {
    let w: WireEcho = serde_json::from_str(text).map_err(shape)?;
    let to = user(w.to, w.to_user_id, w.to_parent_user_id, names)?;
    Ok(Echo { id: w.id, to, timestamp: w.timestamp, content: content(text, &w.kind)? })
}

fn preference(text: &str, names: &BTreeMap<&str, &WireContact>) -> Result<Preference, Fault> {
    let w: WirePreference = serde_json::from_str(text).map_err(shape)?;
    Ok(Preference { user: user(w.wa_id, w.user_id, None, names)?, marketing: w.value, category: w.category, timestamp: w.timestamp })
}

impl crate::Channel for WhatsApp {
    type Event = Event;
}

impl crate::channel::sealed::Sealed for WhatsApp {
    fn read(body: &crate::Proven<'_>) -> Vec<Result<Event, Unread>> {
        read(body.as_bytes())
    }
}
