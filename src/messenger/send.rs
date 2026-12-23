//! The Send API's bodies, which a Page posts to `POST /<page id>/messages` and an Instagram account
//! to the same path on `graph.facebook.com` through its Page or on `graph.instagram.com` under
//! Instagram Login. A body is refined by its channel, so a reply names a message of the same
//! channel.

use std::marker::PhantomData;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::channel::{Channel, Instagram, MessageId, Messenger};

/// The channels whose sends are the Send API's: a Page's and an Instagram account's. Its
/// implementations are the crate's own, so a WhatsApp id never names a Send API body's message.
pub trait SendApi: Channel + send_api::Sealed {}

mod send_api {
    pub trait Sealed {}

    impl Sealed for crate::channel::Messenger {}

    impl Sealed for crate::channel::Instagram {}
}

impl SendApi for Messenger {}

impl SendApi for Instagram {}

/// Whom a send is for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum Recipient {
    /// A person by the id the platform scoped to her: Page-scoped or Instagram-scoped.
    Id(String),
    /// The author of a comment on the account's or the Page's post, by the comment's id: a private
    /// reply, of one message within seven days of the comment.
    #[serde(rename = "comment_id")]
    Comment(String),
}

/// A message to send: a response within the standard messaging window, or on a Page a utility
/// template after it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request<C> {
    recipient: Recipient,
    sent: Sent,
    reply_to: Option<MessageId<C>>,
    channel: PhantomData<C>,
}

/// What a request sends, which fixes its `messaging_type`.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Sent {
    Response(Message),
    Utility(Template),
}

impl<C: SendApi> Request<C> {
    /// `message` for `recipient`, as a response within the standard messaging window.
    #[must_use]
    pub fn new(recipient: Recipient, message: impl Into<Message>) -> Self {
        Self { recipient, sent: Sent::Response(message.into()), reply_to: None, channel: PhantomData }
    }

    /// The request as a reply to the message `id` names.
    #[must_use]
    pub fn reply_to(mut self, id: impl Into<MessageId<C>>) -> Self {
        self.reply_to = Some(id.into());
        self
    }

    /// The body to post, as JSON.
    #[must_use]
    pub fn to_json(&self) -> Vec<u8> {
        crate::graph::to_json(self)
    }
}

impl Request<Messenger> {
    /// The Page's utility `template` for `recipient`: an order or account update or a reminder, which a
    /// Page sends after the standard messaging window under the `page_utility_messaging` permission.
    #[must_use]
    pub const fn utility(recipient: Recipient, template: Template) -> Self {
        Self { recipient, sent: Sent::Utility(template), reply_to: None, channel: PhantomData }
    }
}

/// A Page's message carrying a file's bytes in the same request, posted as form data: the text fields
/// [`Upload::fields`] gives, then the file as the part named [`Upload::FILE`] with its name and type.
/// Meta's form is a Page's; Instagram's route takes media by URL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Upload {
    recipient: Recipient,
    kind: AttachmentKind,
    reusable: bool,
    reply_to: Option<MessageId<Messenger>>,
}

/// What a file is, as an attachment names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum AttachmentKind {
    /// An image.
    Image,
    /// A video.
    Video,
    /// Audio.
    Audio,
    /// Any other file.
    File,
}

impl Upload {
    /// The name of the form's file part.
    pub const FILE: &'static str = "filedata";

    /// A file of `kind` for `recipient`, as a response within the standard messaging window.
    #[must_use]
    pub const fn new(recipient: Recipient, kind: AttachmentKind) -> Self {
        Self { recipient, kind, reusable: false, reply_to: None }
    }

    /// The upload kept for reuse: the acceptance's `attachment_id` names it to later sends.
    #[must_use]
    pub const fn reusable(mut self) -> Self {
        self.reusable = true;
        self
    }

    /// The upload as a reply to the message `id` names.
    #[must_use]
    pub fn reply_to(mut self, id: impl Into<MessageId<Messenger>>) -> Self {
        self.reply_to = Some(id.into());
        self
    }

    /// The form's text fields, each a name and its value, in the order they are posted.
    #[must_use]
    pub fn fields(&self) -> Vec<(&'static str, String)> {
        #[derive(Serialize)]
        struct WireUpload {
            attachment: WireFile,
        }
        #[derive(Serialize)]
        struct WireFile {
            #[serde(rename = "type")]
            kind: AttachmentKind,
            payload: WireReusable,
        }
        #[derive(Serialize)]
        struct WireReusable {
            #[serde(skip_serializing_if = "std::ops::Not::not")]
            is_reusable: bool,
        }
        // The form's values hold strings and maps with string keys alone, so each is UTF-8 JSON.
        fn text<T: Serialize>(value: &T) -> String {
            String::from_utf8(crate::graph::to_json(value)).unwrap_or_default()
        }
        let message = WireUpload { attachment: WireFile { kind: self.kind, payload: WireReusable { is_reusable: self.reusable } } };
        let mut fields = vec![("recipient", text(&self.recipient)), ("messaging_type", "RESPONSE".to_owned()), ("message", text(&message))];
        if let Some(id) = &self.reply_to {
            fields.push(("reply_to", text(&WireReplyTo { mid: id.as_str().to_owned() })));
        }
        fields
    }
}

/// A Page's [utility template](https://developers.facebook.com/documentation/business-messaging/messenger-platform/send-messages/utility-messages),
/// approved under its name and language.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Template {
    /// The template's name.
    pub name: String,
    /// The language it was approved in.
    pub language: Language,
    /// The values of its variables, by component.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub components: Vec<Component>,
}

impl Template {
    /// The template `name` in `language`, such as `en`.
    #[must_use]
    pub fn new(name: impl Into<String>, language: impl Into<String>) -> Self {
        Self { name: name.into(), language: Language { code: language.into() }, components: Vec::new() }
    }

    /// The template with `component`'s values.
    #[must_use]
    pub fn with(mut self, component: Component) -> Self {
        self.components.push(component);
        self
    }
}

/// A template's language.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Language {
    /// Its code, such as `en`.
    pub code: String,
}

/// The values of one component's variables, by the component's `type`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
#[non_exhaustive]
pub enum Component {
    /// The header's.
    Header {
        /// The values.
        parameters: Vec<Parameter>,
    },
    /// The body's.
    Body {
        /// The values.
        parameters: Vec<Parameter>,
    },
    /// The buttons': a postback's payload or a URL button's suffix.
    Buttons {
        /// The values.
        parameters: Vec<Parameter>,
    },
}

/// One variable's value, by its `type`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type")]
#[non_exhaustive]
pub enum Parameter {
    /// Words: a named variable's where `parameter_name` names it, else the next positional one's.
    #[serde(rename = "text")]
    Text {
        /// The variable's name, for a template that names its variables.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        parameter_name: Option<String>,
        /// The words.
        text: String,
    },
    /// A postback button's payload, which her press comes back with.
    #[serde(rename = "POSTBACK")]
    Postback {
        /// The payload.
        payload: String,
    },
    /// A URL button's value, appended to the URL the template holds.
    #[serde(rename = "URL")]
    Url {
        /// The value.
        url: String,
    },
}

impl Parameter {
    /// Words for the variable named `name`.
    #[must_use]
    pub fn named(name: impl Into<String>, text: impl Into<String>) -> Self {
        Self::Text { parameter_name: Some(name.into()), text: text.into() }
    }

    /// Words for the next positional variable.
    #[must_use]
    pub fn positional(text: impl Into<String>) -> Self {
        Self::Text { parameter_name: None, text: text.into() }
    }
}

/// What a message carries: words or attachments, and the quick replies offered under them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Message {
    /// Words or attachments.
    #[serde(flatten)]
    pub body: Body,
    /// Quick replies offered under it: at most 13.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub quick_replies: Vec<QuickReply>,
}

impl Message {
    /// The message with `reply` offered under it.
    #[must_use]
    pub fn quick_reply(mut self, reply: QuickReply) -> Self {
        self.quick_replies.push(reply);
        self
    }
}

impl From<Body> for Message {
    fn from(body: Body) -> Self {
        Self { body, quick_replies: Vec::new() }
    }
}

/// Words or attachments, by the member that carries them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum Body {
    /// Words: at most 2,000 characters on a Page, 1,000 bytes on Instagram.
    Text(String),
    /// One attachment.
    Attachment(Attachment),
}

impl Message {
    /// `text` as a message.
    #[must_use]
    pub fn text(text: impl Into<String>) -> Self {
        Body::Text(text.into()).into()
    }

    /// `attachment` as a message.
    #[must_use]
    pub fn attachment(attachment: Attachment) -> Self {
        Body::Attachment(attachment).into()
    }
}

/// An attachment by its `type`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "payload", rename_all = "snake_case")]
#[non_exhaustive]
pub enum Attachment {
    /// An image.
    Image(Source),
    /// A video.
    Video(Source),
    /// Audio.
    Audio(Source),
    /// A file.
    File(Source),
    /// A structured message: text over buttons, or cards.
    Template(Structured),
}

/// A structured message, by its `template_type`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "template_type", rename_all = "snake_case")]
#[non_exhaustive]
pub enum Structured {
    /// Text over one to three buttons.
    Button {
        /// The text: at most 640 characters.
        text: String,
        /// The buttons.
        buttons: Vec<Button>,
    },
    /// Up to ten cards, scrolled sideways where more than one.
    Generic {
        /// The cards.
        elements: Vec<Element>,
    },
}

/// A button of a structured message, by its `type`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
#[non_exhaustive]
pub enum Button {
    /// Opens `url` in the Messenger webview.
    WebUrl {
        /// The label: at most 20 characters.
        title: String,
        /// The page.
        url: String,
    },
    /// Comes back as a postback event carrying `payload`.
    Postback {
        /// The label: at most 20 characters.
        title: String,
        /// What her press comes back with: at most 1,000 characters.
        payload: String,
    },
}

/// A card of a generic template: its title and at least one more of its parts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Element {
    /// The title: at most 80 characters.
    pub title: String,
    /// The subtitle: at most 80 characters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
    /// The image shown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image_url: Option<String>,
    /// The page a tap on the card opens.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_action: Option<Opens>,
    /// At most three buttons.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub buttons: Vec<Button>,
}

impl Element {
    /// A card titled `title`.
    #[must_use]
    pub fn new(title: impl Into<String>) -> Self {
        Self { title: title.into(), subtitle: None, image_url: None, default_action: None, buttons: Vec::new() }
    }

    /// The card with `subtitle`.
    #[must_use]
    pub fn subtitle(mut self, subtitle: impl Into<String>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    /// The card showing the image at `url`.
    #[must_use]
    pub fn image_url(mut self, url: impl Into<String>) -> Self {
        self.image_url = Some(url.into());
        self
    }

    /// The card opening `opens` when tapped.
    #[must_use]
    pub fn default_action(mut self, opens: Opens) -> Self {
        self.default_action = Some(opens);
        self
    }

    /// The card with `button` below it.
    #[must_use]
    pub fn button(mut self, button: Button) -> Self {
        self.buttons.push(button);
        self
    }
}

/// The page a tap on a card opens: `{"type": "web_url", "url": ...}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename = "web_url")]
#[non_exhaustive]
pub struct Opens {
    /// The page.
    pub url: String,
    /// The webview's height.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub webview_height_ratio: Option<WebviewHeight>,
}

impl Opens {
    /// The page at `url`.
    #[must_use]
    pub fn new(url: impl Into<String>) -> Self {
        Self { url: url.into(), webview_height_ratio: None }
    }

    /// The page in a webview of `ratio`.
    #[must_use]
    pub fn height(mut self, ratio: WebviewHeight) -> Self {
        self.webview_height_ratio = Some(ratio);
        self
    }
}

crate::words::words! {
    /// A webview's height: `tall` is the one Meta's page shows.
    pub enum WebviewHeight {
        /// Tall.
        Tall = "tall",
    }
}

/// Where an attachment's bytes are.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
#[non_exhaustive]
pub enum Source {
    /// A URL the platform fetches, kept for reuse under an `attachment_id` where `is_reusable`.
    Url {
        /// The URL.
        url: String,
        /// Whether the platform keeps it for reuse.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        is_reusable: bool,
    },
    /// An attachment the platform kept from an earlier send or an upload.
    Saved {
        /// Its id.
        attachment_id: String,
    },
}

impl Source {
    /// The bytes at `url`.
    #[must_use]
    pub fn url(url: impl Into<String>) -> Self {
        Self::Url { url: url.into(), is_reusable: false }
    }

    /// An attachment kept under `id`.
    #[must_use]
    pub fn saved(id: impl Into<String>) -> Self {
        Self::Saved { attachment_id: id.into() }
    }
}

/// A quick reply offered under a message, by its `content_type`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "content_type", rename_all = "snake_case")]
#[non_exhaustive]
pub enum QuickReply {
    /// A button whose tap comes back as a message carrying `payload`.
    Text {
        /// Its title: at most 20 characters.
        title: String,
        /// What its tap comes back with: at most 1,000 characters.
        payload: String,
        /// An image shown beside the title.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        image_url: Option<String>,
    },
    /// A button that offers her phone number.
    UserPhoneNumber,
    /// A button that offers her email address.
    UserEmail,
}

impl QuickReply {
    /// A button titled `title` whose tap comes back with `payload`.
    #[must_use]
    pub fn text(title: impl Into<String>, payload: impl Into<String>) -> Self {
        Self::Text { title: title.into(), payload: payload.into(), image_url: None }
    }
}

/// What the business shows her: that it is typing or has seen her messages, or its reaction to one
/// of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Action<C> {
    recipient: Recipient,
    act: Act<C>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Act<C> {
    Show(SenderAction),
    React(MessageId<C>, String),
    Unreact(MessageId<C>),
}

impl<C: SendApi> Action<C> {
    /// `action` shown to `recipient`.
    #[must_use]
    pub const fn new(recipient: Recipient, action: SenderAction) -> Self {
        Self { recipient, act: Act::Show(action) }
    }

    /// The business's reaction, `emoji`, to her message `id` names; sent again with another emoji, it
    /// replaces the first.
    #[must_use]
    pub fn react(recipient: Recipient, id: impl Into<MessageId<C>>, emoji: impl Into<String>) -> Self {
        Self { recipient, act: Act::React(id.into(), emoji.into()) }
    }

    /// The business's reaction to her message `id` names, taken back.
    #[must_use]
    pub fn unreact(recipient: Recipient, id: impl Into<MessageId<C>>) -> Self {
        Self { recipient, act: Act::Unreact(id.into()) }
    }

    /// The body to post, as JSON.
    #[must_use]
    pub fn to_json(&self) -> Vec<u8> {
        crate::graph::to_json(self)
    }
}

/// A sender action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum SenderAction {
    /// Show typing.
    TypingOn,
    /// Stop showing typing.
    TypingOff,
    /// Mark her last message seen.
    MarkSeen,
}

/// Meta's acceptance of a send: the id every later event of the message names.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Accepted<C> {
    /// The message's id.
    pub id: MessageId<C>,
    /// The id a reusable attachment is kept under, for later sends to name.
    pub attachment_id: Option<String>,
}

impl<C: SendApi> Accepted<C> {
    /// Meta's answer to a send.
    ///
    /// # Errors
    /// [`crate::Answered`] where the answer is a refusal or neither.
    pub fn read(answer: &[u8]) -> Result<Self, crate::Answered> {
        #[derive(Deserialize)]
        struct Wire {
            message_id: String,
            attachment_id: Option<String>,
        }
        let wire: Wire = crate::answered(answer)?;
        Ok(Self { id: MessageId::new(wire.message_id), attachment_id: wire.attachment_id })
    }
}

// The wire.

#[derive(Serialize, Deserialize)]
struct WireRequest<M> {
    recipient: Recipient,
    // Several of Meta's own examples omit it: such a body is read by what it carries.
    #[serde(default)]
    messaging_type: Option<MessagingType>,
    message: M,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    reply_to: Option<WireReplyTo>,
}

#[derive(Serialize, Deserialize)]
struct WireTemplate {
    template: Template,
}

#[derive(Serialize, Deserialize)]
struct WireReplyTo {
    mid: String,
}

/// The `messaging_type` values a request is written with, each fixed by what it sends. No send of this
/// version is written as `UPDATE` or `MESSAGE_TAG`.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
enum MessagingType {
    Response,
    Utility,
}

/// A request as written: borrowed from the value, so writing one copies nothing.
#[derive(Serialize)]
struct WrittenRequest<'a, M> {
    recipient: &'a Recipient,
    messaging_type: MessagingType,
    message: M,
    #[serde(skip_serializing_if = "Option::is_none")]
    reply_to: Option<WrittenReplyTo<'a>>,
}

#[derive(Serialize)]
struct WrittenReplyTo<'a> {
    mid: &'a str,
}

#[derive(Serialize)]
struct WrittenTemplate<'a> {
    template: &'a Template,
}

impl<C> Serialize for Request<C> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let reply_to = self.reply_to.as_ref().map(|id| WrittenReplyTo { mid: id.as_str() });
        let recipient = &self.recipient;
        match &self.sent {
            Sent::Response(message) => WrittenRequest { recipient, messaging_type: MessagingType::Response, message, reply_to }.serialize(s),
            Sent::Utility(template) => {
                let message = WrittenTemplate { template };
                WrittenRequest { recipient, messaging_type: MessagingType::Utility, message, reply_to }.serialize(s)
            }
        }
    }
}

/// A request read back: a utility template only where `utility` says the channel sends one.
fn request<'de, C, D: Deserializer<'de>>(d: D, utility: bool) -> Result<Request<C>, D::Error>
where
    Request<C>: Serialize,
{
    use serde::de::Error as _;
    crate::graph::read_back(d, |body| {
        let wire = WireRequest::<serde_json::Value>::deserialize(body)?;
        let kind = wire.messaging_type.unwrap_or(if wire.message.get("template").is_some() { MessagingType::Utility } else { MessagingType::Response });
        let sent = match kind {
            MessagingType::Response => Sent::Response(serde_json::from_value(wire.message)?),
            MessagingType::Utility if utility => Sent::Utility(serde_json::from_value::<WireTemplate>(wire.message)?.template),
            MessagingType::Utility => return Err(serde_json::Error::custom("a utility template is a Page's send alone")),
        };
        Ok(Request { recipient: wire.recipient, sent, reply_to: wire.reply_to.map(|r| MessageId::new(r.mid)), channel: PhantomData })
    })
}

impl<'de> Deserialize<'de> for Request<Messenger> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        request(d, true)
    }
}

impl<'de> Deserialize<'de> for Request<Instagram> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        request(d, false)
    }
}

#[derive(Serialize, Deserialize)]
struct WireAction {
    recipient: Recipient,
    sender_action: WireSenderAction,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    payload: Option<WireReaction>,
}

#[derive(Serialize, Deserialize, Clone, Copy)]
#[serde(rename_all = "snake_case")]
enum WireSenderAction {
    TypingOn,
    TypingOff,
    MarkSeen,
    React,
    Unreact,
}

#[derive(Serialize, Deserialize)]
struct WireReaction {
    message_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    reaction: Option<String>,
}

#[derive(Serialize)]
struct WrittenAction<'a> {
    recipient: &'a Recipient,
    sender_action: WireSenderAction,
    #[serde(skip_serializing_if = "Option::is_none")]
    payload: Option<WrittenReaction<'a>>,
}

#[derive(Serialize)]
struct WrittenReaction<'a> {
    message_id: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    reaction: Option<&'a str>,
}

impl<C> Serialize for Action<C> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let (sender_action, payload) = match &self.act {
            Act::Show(SenderAction::TypingOn) => (WireSenderAction::TypingOn, None),
            Act::Show(SenderAction::TypingOff) => (WireSenderAction::TypingOff, None),
            Act::Show(SenderAction::MarkSeen) => (WireSenderAction::MarkSeen, None),
            Act::React(id, emoji) => (WireSenderAction::React, Some(WrittenReaction { message_id: id.as_str(), reaction: Some(emoji) })),
            Act::Unreact(id) => (WireSenderAction::Unreact, Some(WrittenReaction { message_id: id.as_str(), reaction: None })),
        };
        WrittenAction { recipient: &self.recipient, sender_action, payload }.serialize(s)
    }
}

impl<'de, C: SendApi> Deserialize<'de> for Action<C> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        crate::graph::read_back(d, |body| {
            let wire = WireAction::deserialize(body)?;
            let id = |p: Option<WireReaction>| p.ok_or_else(|| serde::de::Error::custom("a reaction names its message in `payload`"));
            let act = match wire.sender_action {
                WireSenderAction::TypingOn => Act::Show(SenderAction::TypingOn),
                WireSenderAction::TypingOff => Act::Show(SenderAction::TypingOff),
                WireSenderAction::MarkSeen => Act::Show(SenderAction::MarkSeen),
                WireSenderAction::React => {
                    let p = id(wire.payload)?;
                    let emoji = p.reaction.ok_or_else(|| serde::de::Error::custom("a reaction carries its emoji"))?;
                    Act::React(MessageId::new(p.message_id), emoji)
                }
                WireSenderAction::Unreact => Act::Unreact(MessageId::new(id(wire.payload)?.message_id)),
            };
            Ok(Self { recipient: wire.recipient, act })
        })
    }
}
