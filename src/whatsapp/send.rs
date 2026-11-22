//! The bodies a WhatsApp send posts to `POST /<phone number id>/messages`, and Meta's answers.
//!
//! A body is a value: [`Request::to_json`] writes it, and it is `Serialize` for a client that writes
//! JSON itself and `Deserialize` for one that reads a body back, such as a send a queue or a
//! model's tool call holds. A message's `type` is the variant it is built from, so a body never
//! names one kind and carries another.

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::channel::{MessageId, WhatsApp};

/// Whom a send is for.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Recipient {
    /// A user by her phone number. With no leading `+`, WhatsApp prepends the business number's
    /// country code, so the full international form is the safe one.
    Number(String),
    /// A user by her [business-scoped id](https://developers.facebook.com/documentation/business-messaging/whatsapp/business-scoped-user-ids).
    User(String),
    /// A group, by its id.
    Group(String),
}

/// A message to send.
#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    recipient: Recipient,
    content: Content,
    reply_to: Option<MessageId<WhatsApp>>,
    callback: Option<String>,
    identity: Option<String>,
}

impl Request {
    /// `content` for `recipient`.
    #[must_use]
    pub fn new(recipient: Recipient, content: impl Into<Content>) -> Self {
        Self { recipient, content: content.into(), reply_to: None, callback: None, identity: None }
    }

    /// The request as a reply to the message `id` names, which WhatsApp shows quoted above it.
    #[must_use]
    pub fn reply_to(mut self, id: impl Into<MessageId<WhatsApp>>) -> Self {
        self.reply_to = Some(id.into());
        self
    }

    /// Data of the caller's, up to 512 characters, that each status of this message repeats as
    /// [`Status::callback`](super::Status::callback). It is no idempotency key: no channel has one.
    #[must_use]
    pub fn callback(mut self, data: impl Into<String>) -> Self {
        self.callback = Some(data.into());
        self
    }

    /// The request delivered only while the recipient's identity hash is still `hash`, the one her messages
    /// or the statuses of earlier sends carried. Where she has changed it, Meta does not deliver it, and its
    /// status fails with [`Reason::IdentityChanged`](crate::Reason::IdentityChanged).
    #[must_use]
    pub fn identity(mut self, hash: impl Into<String>) -> Self {
        self.identity = Some(hash.into());
        self
    }

    /// Whom the request is for.
    #[must_use]
    pub const fn recipient(&self) -> &Recipient {
        &self.recipient
    }

    /// What it sends.
    #[must_use]
    pub const fn content(&self) -> &Content {
        &self.content
    }

    /// The body to post, as JSON.
    #[must_use]
    pub fn to_json(&self) -> Vec<u8> {
        crate::graph::to_json(self)
    }
}

/// What a message says, by its `type`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
#[non_exhaustive]
pub enum Content {
    /// Words.
    Text {
        /// The words.
        text: Text,
    },
    /// An image.
    Image {
        /// The image.
        image: Captioned,
    },
    /// A video.
    Video {
        /// The video.
        video: Captioned,
    },
    /// Audio: a voice note where the file is OGG with the OPUS codec.
    Audio {
        /// The audio.
        audio: Media,
    },
    /// A file.
    Document {
        /// The file.
        document: Document,
    },
    /// A sticker.
    Sticker {
        /// The sticker.
        sticker: Media,
    },
    /// A place.
    Location {
        /// The place.
        location: Location,
    },
    /// A reaction to a message.
    Reaction {
        /// The reaction.
        reaction: Reaction,
    },
    /// An interactive message.
    Interactive {
        /// The message.
        interactive: Interactive,
    },
    /// People's details: at most 257.
    Contacts {
        /// The people.
        contacts: Vec<super::Contact>,
    },
    /// A template Meta approved.
    Template {
        /// The template.
        template: Template,
    },
}

/// A text, at most 4,096 characters.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Text {
    /// The words.
    pub body: String,
    /// Whether WhatsApp shows a preview of the first URL in the words.
    #[serde(default, skip_serializing_if = "is_false")]
    pub preview_url: bool,
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde passes a reference.
const fn is_false(b: &bool) -> bool {
    !*b
}

impl Text {
    /// `body` as a text.
    #[must_use]
    pub fn new(body: impl Into<String>) -> Self {
        Self { body: body.into(), preview_url: false }
    }

    /// The text with a preview of its first URL.
    #[must_use]
    pub const fn with_preview(mut self) -> Self {
        self.preview_url = true;
        self
    }
}

impl From<Text> for Content {
    fn from(text: Text) -> Self {
        Self::Text { text }
    }
}

/// Where a media message's bytes are: uploaded to the number's media, or at a URL WhatsApp fetches
/// and keeps for ten minutes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum Source {
    /// The id an upload returned.
    Id(String),
    /// A URL.
    Link(String),
}

/// Audio or a sticker.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Media {
    /// Where the bytes are.
    #[serde(flatten)]
    pub source: Source,
}

impl Media {
    /// The media at `source`.
    #[must_use]
    pub const fn new(source: Source) -> Self {
        Self { source }
    }
}

/// An image or a video, with words beside it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Captioned {
    /// Where the bytes are.
    #[serde(flatten)]
    pub source: Source,
    /// The words beside it, at most 1,024 characters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub caption: Option<String>,
}

impl Captioned {
    /// The media at `source`.
    #[must_use]
    pub const fn new(source: Source) -> Self {
        Self { source, caption: None }
    }

    /// The media with `caption` beside it.
    #[must_use]
    pub fn caption(mut self, caption: impl Into<String>) -> Self {
        self.caption = Some(caption.into());
        self
    }
}

/// A file, with its name and words beside it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Document {
    /// Where the bytes are.
    #[serde(flatten)]
    pub source: Source,
    /// The words beside it, at most 1,024 characters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub caption: Option<String>,
    /// The file's name as WhatsApp shows it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filename: Option<String>,
}

impl Document {
    /// The file at `source`.
    #[must_use]
    pub const fn new(source: Source) -> Self {
        Self { source, caption: None, filename: None }
    }

    /// The file with `caption` beside it.
    #[must_use]
    pub fn caption(mut self, caption: impl Into<String>) -> Self {
        self.caption = Some(caption.into());
        self
    }

    /// The file under `name`.
    #[must_use]
    pub fn filename(mut self, name: impl Into<String>) -> Self {
        self.filename = Some(name.into());
        self
    }
}

impl Content {
    /// An image.
    #[must_use]
    pub const fn image(image: Captioned) -> Self {
        Self::Image { image }
    }

    /// A video.
    #[must_use]
    pub const fn video(video: Captioned) -> Self {
        Self::Video { video }
    }

    /// Audio.
    #[must_use]
    pub const fn audio(audio: Media) -> Self {
        Self::Audio { audio }
    }

    /// A sticker.
    #[must_use]
    pub const fn sticker(sticker: Media) -> Self {
        Self::Sticker { sticker }
    }

    /// The details of `contacts`.
    #[must_use]
    pub fn contacts(contacts: impl IntoIterator<Item = super::Contact>) -> Self {
        Self::Contacts { contacts: contacts.into_iter().collect() }
    }
}

impl From<Document> for Content {
    fn from(document: Document) -> Self {
        Self::Document { document }
    }
}

/// A place. Meta writes the degrees as text; they are numbers here and written as Meta writes them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Location {
    /// Degrees north.
    #[serde(serialize_with = "degrees_text", deserialize_with = "degrees")]
    pub latitude: f64,
    /// Degrees east.
    #[serde(serialize_with = "degrees_text", deserialize_with = "degrees")]
    pub longitude: f64,
    /// Its name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Its address.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
}

impl Location {
    /// The place at `latitude` and `longitude`.
    #[must_use]
    pub const fn new(latitude: f64, longitude: f64) -> Self {
        Self { latitude, longitude, name: None, address: None }
    }
}

impl From<Location> for Content {
    fn from(location: Location) -> Self {
        Self::Location { location }
    }
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde passes a reference.
fn degrees_text<S: Serializer>(degrees: &f64, s: S) -> Result<S::Ok, S::Error> {
    s.collect_str(degrees)
}

fn degrees<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Either {
        Number(f64),
        Text(String),
    }
    match Either::deserialize(d)? {
        Either::Number(n) => Ok(n),
        Either::Text(t) => t.parse().map_err(serde::de::Error::custom),
    }
}

/// A reaction to a message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Reaction {
    /// The message reacted to.
    pub message_id: MessageId<WhatsApp>,
    /// The emoji.
    pub emoji: String,
}

impl Reaction {
    /// `emoji` on the message `id` names.
    #[must_use]
    pub fn new(id: impl Into<MessageId<WhatsApp>>, emoji: impl Into<String>) -> Self {
        Self { message_id: id.into(), emoji: emoji.into() }
    }
}

impl From<Reaction> for Content {
    fn from(reaction: Reaction) -> Self {
        Self::Reaction { reaction }
    }
}

/// An interactive message, by its `type`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
#[non_exhaustive]
pub enum Interactive {
    /// Up to three reply buttons.
    Button {
        /// Above the body.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        header: Option<Header>,
        /// The words.
        body: Words,
        /// Below the body.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        footer: Option<Words>,
        /// The buttons.
        action: Buttons,
    },
    /// A list of rows in sections, opened by a button.
    List {
        /// Above the body, text alone.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        header: Option<Header>,
        /// The words.
        body: Words,
        /// Below the body.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        footer: Option<Words>,
        /// The button and the sections.
        action: List,
    },
    /// A button that opens a URL in her browser.
    CtaUrl {
        /// Above the body: text, or an image, a video or a document by link.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        header: Option<Header>,
        /// The words.
        body: Words,
        /// Below the body.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        footer: Option<Words>,
        /// The button.
        action: Link,
    },
    /// A button that opens one of the business's published Flows, whose submission comes back as
    /// [`Interactive::Flow`](super::Interactive::Flow).
    Flow {
        /// Above the body.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        header: Option<Header>,
        /// The words.
        body: Words,
        /// Below the body.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        footer: Option<Words>,
        /// The Flow and how it opens.
        action: Opens,
    },
    /// A request that she share her location, which comes back as a location message.
    LocationRequestMessage {
        /// The words.
        body: Words,
        /// The button that shares it.
        action: SendLocation,
    },
}

/// A button labelled `display_text` that opens `url`: `{"name": "cta_url", "parameters": {...}}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(into = "WireLink", from = "WireLink")]
#[non_exhaustive]
pub struct Link {
    /// The label: at most 20 characters.
    pub display_text: String,
    /// The URL.
    pub url: String,
}

impl Link {
    /// The button labelled `display_text` that opens `url`.
    #[must_use]
    pub fn new(display_text: impl Into<String>, url: impl Into<String>) -> Self {
        Self { display_text: display_text.into(), url: url.into() }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "name", rename_all = "snake_case")]
enum WireLink {
    CtaUrl { parameters: WireLinkParameters },
}

#[derive(Serialize, Deserialize)]
struct WireLinkParameters {
    display_text: String,
    url: String,
}

impl From<Link> for WireLink {
    fn from(link: Link) -> Self {
        Self::CtaUrl { parameters: WireLinkParameters { display_text: link.display_text, url: link.url } }
    }
}

impl From<WireLink> for Link {
    fn from(wire: WireLink) -> Self {
        let WireLink::CtaUrl { parameters } = wire;
        Self { display_text: parameters.display_text, url: parameters.url }
    }
}

/// The button that opens a Flow: `{"name": "flow", "parameters": {...}}`, as Meta's echo of a sent Flow
/// shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(into = "WireOpens", try_from = "WireOpens")]
pub struct Opens {
    flow_id: String,
    flow_cta: String,
    flow_action: Option<FlowAction>,
    screen: Option<String>,
}

impl Opens {
    /// The button labelled `cta` that opens the Flow `flow_id`.
    #[must_use]
    pub fn new(flow_id: impl Into<String>, cta: impl Into<String>) -> Self {
        Self { flow_id: flow_id.into(), flow_cta: cta.into(), flow_action: None, screen: None }
    }

    /// The Flow opened on `screen`.
    #[must_use]
    pub fn on_screen(mut self, screen: impl Into<String>) -> Self {
        self.flow_action = Some(FlowAction::Navigate);
        self.screen = Some(screen.into());
        self
    }

    /// The Flow started by asking the business's endpoint for its first screen.
    #[must_use]
    pub fn by_endpoint(mut self) -> Self {
        self.flow_action = Some(FlowAction::DataExchange);
        self.screen = None;
        self
    }

    /// The Flow's id.
    #[must_use]
    pub fn flow_id(&self) -> &str {
        &self.flow_id
    }

    /// The button's label.
    #[must_use]
    pub fn flow_cta(&self) -> &str {
        &self.flow_cta
    }

    /// How the Flow starts, where the send says: none where its first screen needs nothing the send does not
    /// know, as Meta's page advises.
    #[must_use]
    pub const fn flow_action(&self) -> Option<&FlowAction> {
        self.flow_action.as_ref()
    }

    /// The screen it opens on, under [`FlowAction::Navigate`].
    #[must_use]
    pub fn screen(&self) -> Option<&str> {
        self.screen.as_deref()
    }
}

crate::words::words! {
    /// How a Flow starts.
    pub enum FlowAction {
        /// On the screen the send names.
        Navigate = "navigate",
        /// By a data exchange with the business's endpoint.
        DataExchange = "data_exchange",
    }
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "name", rename_all = "snake_case")]
enum WireOpens {
    Flow { parameters: WireFlowParameters },
}

#[derive(Serialize, Deserialize)]
#[expect(clippy::struct_field_names, reason = "each field carries Meta's own name for it")]
struct WireFlowParameters {
    flow_id: String,
    flow_cta: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    flow_action: Option<FlowAction>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    flow_action_payload: Option<WireScreen>,
}

#[derive(Serialize, Deserialize)]
struct WireScreen {
    screen: String,
}

impl From<Opens> for WireOpens {
    fn from(o: Opens) -> Self {
        let flow_action_payload = o.screen.map(|screen| WireScreen { screen });
        Self::Flow { parameters: WireFlowParameters { flow_id: o.flow_id, flow_cta: o.flow_cta, flow_action: o.flow_action, flow_action_payload } }
    }
}

impl TryFrom<WireOpens> for Opens {
    type Error = String;

    /// A screen is named under `navigate` alone: beside another action it contradicts how the Flow starts.
    fn try_from(wire: WireOpens) -> Result<Self, String> {
        let WireOpens::Flow { parameters: p } = wire;
        let screen = p.flow_action_payload.map(|w| w.screen);
        if screen.is_some() && p.flow_action != Some(FlowAction::Navigate) {
            return Err("a Flow names a screen under `navigate` alone".into());
        }
        Ok(Self { flow_id: p.flow_id, flow_cta: p.flow_cta, flow_action: p.flow_action, screen })
    }
}

/// The location request's button: `{"name": "send_location"}`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(into = "WireSendLocation", from = "WireSendLocation")]
pub struct SendLocation;

#[derive(Serialize, Deserialize)]
#[serde(tag = "name", rename_all = "snake_case")]
enum WireSendLocation {
    SendLocation,
}

impl From<SendLocation> for WireSendLocation {
    fn from(_: SendLocation) -> Self {
        Self::SendLocation
    }
}

impl From<WireSendLocation> for SendLocation {
    fn from(_: WireSendLocation) -> Self {
        Self
    }
}

impl From<Interactive> for Content {
    fn from(interactive: Interactive) -> Self {
        Self::Interactive { interactive }
    }
}

/// Words in an interactive message's body or footer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Words {
    /// The words.
    pub text: String,
}

impl Words {
    /// `text`.
    #[must_use]
    pub fn new(text: impl Into<String>) -> Self {
        Self { text: text.into() }
    }
}

/// An interactive message's header, by its `type`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
#[non_exhaustive]
pub enum Header {
    /// Words.
    Text {
        /// The words.
        text: String,
    },
    /// An image.
    Image {
        /// The image.
        image: Media,
    },
    /// A video.
    Video {
        /// The video.
        video: Media,
    },
    /// A file.
    Document {
        /// The file.
        document: Media,
    },
}

/// Reply buttons.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Buttons {
    /// The buttons, at most three.
    pub buttons: Vec<ReplyButton>,
}

impl Buttons {
    /// `buttons`, in the order shown.
    #[must_use]
    pub fn new(buttons: impl IntoIterator<Item = ReplyButton>) -> Self {
        Self { buttons: buttons.into_iter().collect() }
    }
}

/// A reply button: `{"type": "reply", "reply": {id, title}}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
#[non_exhaustive]
pub enum ReplyButton {
    /// A button whose press comes back as [`Interactive::ButtonReply`](super::Interactive::ButtonReply).
    Reply {
        /// Its id and title.
        reply: super::Choice,
    },
}

impl ReplyButton {
    /// A button titled `title` that comes back as `id`.
    #[must_use]
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> Self {
        Self::Reply { reply: super::Choice::new(id, title) }
    }
}

/// A list's button and sections.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct List {
    /// The label of the button that opens the list.
    pub button: String,
    /// The sections.
    pub sections: Vec<Section>,
}

impl List {
    /// The list of `sections`, opened by a button labelled `button`.
    #[must_use]
    pub fn new(button: impl Into<String>, sections: impl IntoIterator<Item = Section>) -> Self {
        Self { button: button.into(), sections: sections.into_iter().collect() }
    }
}

/// A section of a list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Section {
    /// Its title, which a list of more than one section needs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Its rows.
    pub rows: Vec<super::Choice>,
}

impl Section {
    /// A section of `rows`.
    #[must_use]
    pub fn new(rows: impl IntoIterator<Item = super::Choice>) -> Self {
        Self { title: None, rows: rows.into_iter().collect() }
    }

    /// The section under `title`.
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }
}

/// A template Meta approved, by name and language.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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
    /// The template `name` in `language`, such as `en_US`.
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

    /// The authentication template, of a copy-code or a one-tap button, carrying `code`: in its body
    /// and in its button, the two places Meta's send names it. Meta refuses it to a business-scoped id
    /// with error 131062: it goes to [`Recipient::Number`].
    #[must_use]
    pub fn one_time_password(self, code: impl Into<String>) -> Self {
        let code = code.into();
        self.with(Component::Body { parameters: vec![Parameter::positional(code.clone())] }).with(Component::Button {
            sub_type: ButtonKind::Url,
            index: 0,
            parameters: vec![Parameter::positional(code)],
        })
    }
}

impl From<Template> for Content {
    fn from(template: Template) -> Self {
        Self::Template { template }
    }
}

/// A template's language.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Language {
    /// Its code, such as `en_US`.
    pub code: String,
}

/// The values of one component's variables, by the component's `type`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
#[non_exhaustive]
pub enum Component {
    /// The header's: one text, a media asset or a place.
    Header {
        /// The values.
        parameters: Vec<Parameter>,
    },
    /// The body's.
    Body {
        /// The values.
        parameters: Vec<Parameter>,
    },
    /// A button's, by its kind and its place among the template's buttons.
    Button {
        /// The button's kind.
        sub_type: ButtonKind,
        /// Its place among the buttons, from 0.
        #[serde(serialize_with = "index_text", deserialize_with = "index")]
        index: u8,
        /// The values.
        parameters: Vec<Parameter>,
    },
}

crate::words::words! {
    /// A template button's kind, as a send names it.
    pub enum ButtonKind {
        /// A URL button, whose value is appended to its URL, percent-encoded.
        Url = "url",
    }
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde passes a reference.
fn index_text<S: Serializer>(index: &u8, s: S) -> Result<S::Ok, S::Error> {
    s.collect_str(index)
}

/// A button's place, read as text or as a number: Meta's copy-code page writes `"0"`, its one-tap page `0`.
fn index<'de, D: Deserializer<'de>>(d: D) -> Result<u8, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Either {
        Number(u8),
        Text(String),
    }
    match Either::deserialize(d)? {
        Either::Number(n) => Ok(n),
        Either::Text(t) => t.parse().map_err(serde::de::Error::custom),
    }
}

/// One variable's value, by its `type`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
#[non_exhaustive]
pub enum Parameter {
    /// Words: a named variable's where `parameter_name` names it, else the next positional one's.
    Text {
        /// The variable's name, for a template that names its variables.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        parameter_name: Option<String>,
        /// The words.
        text: String,
    },
    /// A header's image.
    Image {
        /// The image.
        image: Media,
    },
    /// A header's video.
    Video {
        /// The video.
        video: Media,
    },
    /// A header's file.
    Document {
        /// The file.
        document: Media,
    },
    /// A header's place.
    Location {
        /// The place.
        location: Location,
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

/// The receipt that marks a user's message read, and shows her the business typing where asked:
/// posted to the same path as a message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Read {
    message_id: MessageId<WhatsApp>,
    typing: bool,
}

impl Read {
    /// The receipt for the message `id` names, and every earlier one in the thread.
    #[must_use]
    pub fn new(id: impl Into<MessageId<WhatsApp>>) -> Self {
        Self { message_id: id.into(), typing: false }
    }

    /// The receipt that also shows the business typing, for up to 25 seconds or until it answers.
    #[must_use]
    pub const fn typing(mut self) -> Self {
        self.typing = true;
        self
    }

    /// The body to post, as JSON.
    #[must_use]
    pub fn to_json(&self) -> Vec<u8> {
        crate::graph::to_json(self)
    }
}

/// Meta's acceptance of a message: the `wamid` every later status of it names.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Accepted {
    /// The message's id.
    pub id: MessageId<WhatsApp>,
    /// The user's WhatsApp id, as the answer names her.
    pub wa_id: Option<String>,
}

impl Accepted {
    /// Meta's answer to a send.
    ///
    /// # Errors
    /// [`crate::Answered`] where the answer is a refusal or neither.
    pub fn read(answer: &[u8]) -> Result<Self, crate::Answered> {
        #[derive(Deserialize)]
        struct Wire {
            #[serde(default)]
            contacts: Vec<WireContact>,
            messages: Vec<WireMessage>,
        }
        #[derive(Deserialize)]
        struct WireContact {
            wa_id: Option<String>,
        }
        #[derive(Deserialize)]
        struct WireMessage {
            id: MessageId<WhatsApp>,
        }
        let wire: Wire = crate::answered(answer)?;
        let id = wire.messages.into_iter().next().ok_or_else(|| crate::Answered::Unreadable("an acceptance naming no message".into()))?;
        Ok(Self { id: id.id, wa_id: wire.contacts.into_iter().next().and_then(|c| c.wa_id) })
    }
}

/// An upload of a file to the number's media, `POST /<phone number id>/media`, posted as form data: the
/// text fields [`Upload::fields`] gives, then the file as the part named [`Upload::FILE`]. Its answer is
/// [`Uploaded`], whose id a message names the file by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Upload {
    mime_type: String,
}

impl Upload {
    /// The name of the form's file part.
    pub const FILE: &'static str = "file";

    /// An upload of a file of `mime_type`, such as `image/jpeg`.
    #[must_use]
    pub fn new(mime_type: impl Into<String>) -> Self {
        Self { mime_type: mime_type.into() }
    }

    /// The form's text fields, each a name and its value, in the order they are posted.
    #[must_use]
    pub fn fields(&self) -> [(&'static str, &str); 2] {
        [("messaging_product", "whatsapp"), ("type", &self.mime_type)]
    }
}

/// Meta's answer to an upload of media to `POST /<phone number id>/media`: the id a message names it by.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[non_exhaustive]
pub struct Uploaded {
    /// The media's id.
    pub id: String,
}

impl Uploaded {
    /// Meta's answer to an upload.
    ///
    /// # Errors
    /// [`crate::Answered`] where the answer is a refusal or neither.
    pub fn read(answer: &[u8]) -> Result<Self, crate::Answered> {
        crate::answered(answer)
    }
}

// The wire. A request's constant members are written here, never by a caller.

#[derive(Serialize, Deserialize)]
struct WireRequest {
    messaging_product: Product,
    // Meta's contacts example omits it; a body read back without it is to a person.
    #[serde(default)]
    recipient_type: RecipientType,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    to: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    recipient: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    recipient_identity_key_hash: Option<String>,
    #[serde(flatten)]
    content: Content,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    context: Option<WireContext>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    biz_opaque_callback_data: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct WireContext {
    message_id: MessageId<WhatsApp>,
}

#[derive(Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Product {
    Whatsapp,
}

#[derive(Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
enum RecipientType {
    #[default]
    Individual,
    Group,
}

/// A request as written: borrowed from the value, so writing one copies nothing.
#[derive(Serialize)]
struct WrittenRequest<'a> {
    messaging_product: Product,
    recipient_type: RecipientType,
    #[serde(skip_serializing_if = "Option::is_none")]
    to: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    recipient: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    recipient_identity_key_hash: Option<&'a str>,
    #[serde(flatten)]
    content: &'a Content,
    #[serde(skip_serializing_if = "Option::is_none")]
    context: Option<WrittenContext<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    biz_opaque_callback_data: Option<&'a str>,
}

#[derive(Serialize)]
struct WrittenContext<'a> {
    message_id: &'a MessageId<WhatsApp>,
}

impl Serialize for Request {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let (recipient_type, to, recipient) = match &self.recipient {
            Recipient::Number(number) => (RecipientType::Individual, Some(number.as_str()), None),
            Recipient::User(id) => (RecipientType::Individual, None, Some(id.as_str())),
            Recipient::Group(id) => (RecipientType::Group, Some(id.as_str()), None),
        };
        WrittenRequest {
            messaging_product: Product::Whatsapp,
            recipient_type,
            to,
            recipient,
            recipient_identity_key_hash: self.identity.as_deref(),
            content: &self.content,
            context: self.reply_to.as_ref().map(|message_id| WrittenContext { message_id }),
            biz_opaque_callback_data: self.callback.as_deref(),
        }
        .serialize(s)
    }
}

impl<'de> Deserialize<'de> for Request {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        crate::graph::read_back(d, |body| {
            let wire = WireRequest::deserialize(body)?;
            let recipient = match (wire.recipient_type, wire.to, wire.recipient) {
                (RecipientType::Individual, Some(number), None) => Recipient::Number(number),
                (RecipientType::Individual, None, Some(id)) => Recipient::User(id),
                (RecipientType::Group, Some(id), None) => Recipient::Group(id),
                _ => return Err(serde::de::Error::custom("a request names its recipient by exactly one of `to` and `recipient`")),
            };
            Ok(Self {
                recipient,
                content: wire.content,
                reply_to: wire.context.map(|c| c.message_id),
                callback: wire.biz_opaque_callback_data,
                identity: wire.recipient_identity_key_hash,
            })
        })
    }
}

#[derive(Serialize, Deserialize)]
struct WireRead {
    messaging_product: Product,
    status: ReadStatus,
    message_id: MessageId<WhatsApp>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    typing_indicator: Option<Typing>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum ReadStatus {
    Read,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Typing {
    Text,
}

#[derive(Serialize)]
struct WrittenRead<'a> {
    messaging_product: Product,
    status: ReadStatus,
    message_id: &'a MessageId<WhatsApp>,
    #[serde(skip_serializing_if = "Option::is_none")]
    typing_indicator: Option<Typing>,
}

impl Serialize for Read {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        WrittenRead {
            messaging_product: Product::Whatsapp,
            status: ReadStatus::Read,
            message_id: &self.message_id,
            typing_indicator: self.typing.then_some(Typing::Text),
        }
        .serialize(s)
    }
}

impl<'de> Deserialize<'de> for Read {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        crate::graph::read_back(d, |body| {
            let wire = WireRead::deserialize(body)?;
            Ok(Self { message_id: wire.message_id, typing: wire.typing_indicator.is_some() })
        })
    }
}
