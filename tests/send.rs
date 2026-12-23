//! Writing each channel's send bodies through the public surface, against Meta's own examples. Each
//! example is read into the crate's value and written back as the same JSON, and the same body is built
//! from the constructors a caller writes. A page is cited by its URL, and a line range is of its Markdown (the
//! URL with `.md`) as fetched on 1 November 2026; `tests/fixtures/SOURCES.tsv` names the fixtures' pages.

#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)] // The helpers are the tests' own: a failed expectation is the finding.

use meta_business_messaging::whatsapp::send::{
    Captioned, Component, Document, Header, Interactive, List, Parameter, Reaction, Read, ReplyButton, Section, Source, Template, Text, Words,
};
use meta_business_messaging::whatsapp::{self, Choice, Recipient};
use meta_business_messaging::{Answered, Instagram, MessageId, Messenger, Reason, WhatsApp, instagram, messenger};
use serde_json::{Value, json};

fn fixture(name: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(format!("{}/tests/fixtures/{name}.json", env!("CARGO_MANIFEST_DIR"))).unwrap()).unwrap()
}

/// `body` read as `T` and written back: the value, and the JSON it writes.
fn both_ways<T: serde::de::DeserializeOwned + serde::Serialize>(body: &Value) -> (T, Value) {
    let read: T = serde_json::from_value(body.clone()).unwrap_or_else(|e| panic!("{e}: {body}"));
    let written = serde_json::to_value(&read).unwrap();
    (read, written)
}

fn json_of(bytes: &[u8]) -> Value {
    serde_json::from_slice(bytes).unwrap()
}

#[test]
fn every_whatsapp_send_example_of_meta_reads_and_writes_as_itself() {
    let mut location = fixture("wa-send-location");
    location["location"]["latitude"] = "37.44216251868683".into();
    location["location"]["longitude"] = "-122.16153582049394".into();
    let examples = [
        "wa-send-text",
        "wa-send-reaction",
        "wa-send-buttons",
        "wa-send-list",
        "wa-send-image",
        "wa-send-document",
        "wa-send-template-named",
        "wa-send-cta-url",
        "wa-send-location-request",
    ];
    for body in examples.iter().map(|name| fixture(name)).chain([location]) {
        let (_, written) = both_ways::<whatsapp::Request>(&body);
        assert_eq!(written, body);
    }
    // Meta's contacts example omits `recipient_type`, which every request the crate writes carries.
    let contacts = fixture("wa-send-contacts");
    let (read, written) = both_ways::<whatsapp::Request>(&contacts);
    let mut with_type = contacts.clone();
    with_type["recipient_type"] = "individual".into();
    assert_eq!(written, with_type);
    let whatsapp::send::Content::Contacts { contacts: people } = read.content() else { panic!() };
    assert_eq!(serde_json::to_value(people).unwrap(), contacts["contacts"], "every field of Meta's card is kept");
}

#[test]
fn a_contact_card_is_built_from_the_fields_a_caller_has() {
    use whatsapp::{Contact, ContactName, ContactPhone};
    let card = Contact {
        name: Some(ContactName { formatted_name: Some("Lucky Shrub".into()), ..Default::default() }),
        phones: vec![ContactPhone { phone: Some("+16505551234".into()), label: Some("WORK".into()), ..Default::default() }],
        ..Default::default()
    };
    let sent = whatsapp::Request::new(Recipient::Number("+16505551234".into()), whatsapp::send::Content::contacts([card]));
    assert_eq!(
        json_of(&sent.to_json())["contacts"],
        json!([{"name": {"formatted_name": "Lucky Shrub"}, "phones": [{"phone": "+16505551234", "type": "WORK"}]}])
    );
    let link = Interactive::CtaUrl {
        header: Some(Header::Image {
            image: whatsapp::send::Media::new(Source::Link("https://www.luckyshrub.com/assets/lucky-shrub-banner-logo-v1.png".into())),
        }),
        body: Words::new("Tap the button below to see available dates."),
        footer: Some(Words::new("Dates subject to change.")),
        action: whatsapp::send::Link::new("See Dates", "https://www.luckyshrub.com?clickID=kqDGWd24Q5TRwoEQTICY7W1JKoXvaZOXWAS7h1P76s0R7Paec4"),
    };
    assert_eq!(json_of(&whatsapp::Request::new(to_lucky(), link).to_json()), fixture("wa-send-cta-url"));
}

fn to_lucky() -> Recipient {
    Recipient::Number("+16505551234".into())
}

#[test]
fn a_caller_builds_each_whatsapp_example_from_its_parts() {
    let to = || Recipient::Number("+16505551234".into());
    let text =
        whatsapp::Request::new(to(), Text::new("As requested, here's the link to our latest product: https://www.meta.com/quest/quest-3/").with_preview());
    assert_eq!(json_of(&text.to_json()), fixture("wa-send-text"));

    let image =
        whatsapp::Request::new(to(), whatsapp::send::Content::image(Captioned::new(Source::Id("1479537139650973".into())).caption("The best succulent ever?")));
    assert_eq!(json_of(&image.to_json()), fixture("wa-send-image"));

    let pdf = Document::new(Source::Id("1376223850470843".into())).filename("order_abc123.pdf").caption("Your order confirmation (PDF)");
    assert_eq!(json_of(&whatsapp::Request::new(to(), pdf).to_json()), fixture("wa-send-document"));

    let buttons = Interactive::Button {
        header: Some(Header::Image { image: whatsapp::send::Media::new(Source::Id("2762702990552401".into())) }),
        body: Words::new("Hi Pablo! Your gardening workshop is scheduled for 9am tomorrow. Use the buttons if you need to reschedule. Thank you!"),
        footer: Some(Words::new("Lucky Shrub: Your gateway to succulents!\u{2122}")),
        action: whatsapp::send::Buttons::new([ReplyButton::new("change-button", "Change"), ReplyButton::new("cancel-button", "Cancel")]),
    };
    assert_eq!(json_of(&whatsapp::Request::new(to(), buttons).to_json()), fixture("wa-send-buttons"));

    let row = |id: &str, title: &str, description: &str| Choice::new(id, title).description(description);
    let list = Interactive::List {
        header: Some(Header::Text { text: "Choose Shipping Option".into() }),
        body: Words::new("Which shipping option do you prefer?"),
        footer: Some(Words::new("Lucky Shrub: Your gateway to succulents\u{2122}")),
        action: List::new(
            "Shipping Options",
            [
                Section::new([
                    row("priority_express", "Priority Mail Express", "Next Day to 2 Days"),
                    row("priority_mail", "Priority Mail", "1\u{2013}3 Days"),
                ])
                .title("I want it ASAP!"),
                Section::new([row("usps_ground_advantage", "USPS Ground Advantage", "2\u{2013}5 Days"), row("media_mail", "Media Mail", "2\u{2013}8 Days")])
                    .title("I can wait a bit"),
            ],
        ),
    };
    assert_eq!(json_of(&whatsapp::Request::new(to(), list).to_json()), fixture("wa-send-list"));

    let template = Template::new("order_confirmation", "en_US")
        .with(Component::Body { parameters: vec![Parameter::named("first_name", "Jessica"), Parameter::named("order_number", "SKBUP2-4CPIG9")] });
    assert_eq!(json_of(&whatsapp::Request::new(to(), template).to_json()), fixture("wa-send-template-named"));

    let reaction = Reaction::new(MessageId::new("<WHATSAPP_MESSAGE_ID>"), "<EMOJI>");
    let reacted = whatsapp::Request::new(Recipient::Number("<WHATSAPP_USER_PHONE_NUMBER>".into()), reaction);
    assert_eq!(json_of(&reacted.to_json()), fixture("wa-send-reaction"));
}

/// The one-time-password send of Meta's two authentication pages, with each page's placeholders
/// given the values the pages' tables give: "Copy code authentication templates" and "One-tap autofill
/// authentication templates", as saved on 21 November 2026.
fn otp(index: &Value) -> Value {
    json!({
        "messaging_product": "whatsapp", "recipient_type": "individual", "to": "12015553931", "type": "template",
        "template": {"name": "verification_code", "language": {"code": "en_US"}, "components": [
            {"type": "body", "parameters": [{"type": "text", "text": "J$FpnYnP"}]},
            {"type": "button", "sub_type": "url", "index": index, "parameters": [{"type": "text", "text": "J$FpnYnP"}]}
        ]}
    })
}

#[test]
fn a_one_time_password_carries_its_code_where_both_authentication_pages_place_it() {
    let built = whatsapp::Request::new(Recipient::Number("12015553931".into()), Template::new("verification_code", "en_US").one_time_password("J$FpnYnP"));
    // The copy-code page writes the index as text, which the crate writes.
    let copy_code = otp(&json!("0"));
    assert_eq!(json_of(&built.to_json()), copy_code);
    // The one-tap page writes it as a number: it reads as the same request.
    let (from_number, _) = both_ways::<whatsapp::Request>(&otp(&json!(0)));
    let (from_text, written) = both_ways::<whatsapp::Request>(&copy_code);
    assert_eq!(from_number, from_text);
    assert_eq!(written, copy_code);
}

#[test]
fn a_read_receipt_and_the_typing_indicator_are_written_as_meta_shows_them() {
    let id = MessageId::<WhatsApp>::new("wamid.HBgLMTY1MDM4Nzk0MzkVAgARGBJDQjZCMzlEQUE4OTJBMTE4RTUA");
    // https://developers.facebook.com/documentation/business-messaging/whatsapp/messages/mark-message-as-read lines 57-62.
    let read = json!({"messaging_product": "whatsapp", "status": "read", "message_id": id.as_str()});
    assert_eq!(json_of(&Read::new(&id).to_json()), read);
    // https://developers.facebook.com/documentation/business-messaging/whatsapp/typing-indicators lines 52-59.
    let typing = json!({"messaging_product": "whatsapp", "status": "read", "message_id": id.as_str(), "typing_indicator": {"type": "text"}});
    assert_eq!(json_of(&Read::new(&id).typing().to_json()), typing);
    assert_eq!(both_ways::<Read>(&typing), (Read::new(&id).typing(), typing.clone()));
}

#[test]
fn a_whatsapp_answer_reads_as_its_acceptance_or_as_meta_refusal() {
    // The copy-code page's answer, with its placeholders given values.
    let accepted = br#"{"messaging_product":"whatsapp","contacts":[{"input":"12015553931","wa_id":"12015553931"}],"messages":[{"id":"wamid.A"}]}"#;
    let read = whatsapp::send::Accepted::read(accepted).unwrap();
    assert_eq!((read.id, read.wa_id.as_deref()), (MessageId::new("wamid.A"), Some("12015553931")));
    let refused = br#"{"error":{"message":"(#131047) Re-engagement message","type":"OAuthException","code":131047,"error_subcode":2494010,"fbtrace_id":"Az8or2yhqkZfEZ-_4Qn_Bam"}}"#;
    let Err(Answered::Refused(error)) = whatsapp::send::Accepted::read(refused) else { panic!() };
    assert_eq!((error.code, error.reason()), (131_047, Reason::WindowClosed));
    assert!(matches!(whatsapp::send::Accepted::read(b"<html>502</html>"), Err(Answered::Unreadable(_))));
}

#[test]
fn every_messenger_send_example_reads_and_writes_as_itself_and_is_built_from_its_parts() {
    use messenger::send::{Attachment, Message, QuickReply, SenderAction};
    // https://developers.facebook.com/documentation/business-messaging/messenger-platform/send-messages/quick-replies lines 18-39.
    let quick = json!({"recipient": {"id": "{PSID}"}, "messaging_type": "RESPONSE", "message": {"text": "Pick a color:", "quick_replies": [
        {"content_type": "text", "title": "Red", "payload": "{POSTBACK_PAYLOAD}", "image_url": "http://example.com/img/red.png"},
        {"content_type": "text", "title": "Green", "payload": "{POSTBACK_PAYLOAD}", "image_url": "http://example.com/img/green.png"}]}});
    let (read, written) = both_ways::<messenger::Request>(&quick);
    assert_eq!(written, quick);
    let colour = |title: &str, image: &str| QuickReply::Text { title: title.into(), payload: "{POSTBACK_PAYLOAD}".into(), image_url: Some(image.into()) };
    let built = messenger::Request::new(
        messenger::Recipient::Id("{PSID}".into()),
        Message::text("Pick a color:")
            .quick_reply(colour("Red", "http://example.com/img/red.png"))
            .quick_reply(colour("Green", "http://example.com/img/green.png")),
    );
    assert_eq!(built, read);

    // https://developers.facebook.com/documentation/business-messaging/messenger-platform/send-messages/saving-assets lines 26-39: the page writes no
    // `messaging_type`, which every request the crate writes carries.
    let asset = messenger::Request::new(
        messenger::Recipient::Id("<PSID>".into()),
        Message::attachment(Attachment::Image(messenger::send::Source::Url { url: "<ASSET_URL>".into(), is_reusable: true })),
    );
    let page = json!({"recipient": {"id": "<PSID>"}, "messaging_type": "RESPONSE", "message": {"attachment": {"type": "image", "payload": {"url": "<ASSET_URL>", "is_reusable": true}}}});
    assert_eq!(json_of(&asset.to_json()), page);
    assert_eq!(both_ways::<messenger::Request>(&page).1, page);

    // https://developers.facebook.com/documentation/business-messaging/messenger-platform/send-messages/sender-actions lines 13-16 and 31-39.
    let typing = messenger::Action::new(messenger::Recipient::Id("<PSID>".into()), SenderAction::TypingOn);
    assert_eq!(json_of(&typing.to_json()), json!({"recipient": {"id": "<PSID>"}, "sender_action": "typing_on"}));
    let react = json!({"recipient": {"id": "{PSID}"}, "sender_action": "react", "payload": {"message_id": "<MESSAGE_ID>", "reaction": "\u{1F60A}"}});
    let built = messenger::Action::react(messenger::Recipient::Id("{PSID}".into()), MessageId::new("<MESSAGE_ID>"), "\u{1F60A}");
    assert_eq!(json_of(&built.to_json()), react);
    assert_eq!(both_ways::<messenger::Action>(&react), (built, react.clone()));
    let unreact = json!({"recipient": {"id": "{PSID}"}, "sender_action": "unreact", "payload": {"message_id": "<MESSAGE_ID>"}});
    assert_eq!(json_of(&messenger::Action::unreact(messenger::Recipient::Id("{PSID}".into()), MessageId::new("<MESSAGE_ID>")).to_json()), unreact);
}

#[test]
fn a_private_reply_names_the_comment_and_an_instagram_reply_a_message_of_instagram() {
    use messenger::send::Message;
    // https://developers.facebook.com/documentation/instagram-platform/private-replies lines 53-62, which writes no `messaging_type`.
    let reply = instagram::Request::new(instagram::Recipient::Comment("<COMMENT_ID>".into()), Message::text("<COMMENT_TEXT>"));
    let page = json!({"recipient": {"comment_id": "<COMMENT_ID>"}, "messaging_type": "RESPONSE", "message": {"text": "<COMMENT_TEXT>"}});
    assert_eq!(json_of(&reply.to_json()), page);
    let answer = instagram::Request::new(instagram::Recipient::Id("IGSID".into()), Message::text("Asante")).reply_to(MessageId::<Instagram>::new("m_1"));
    assert_eq!(json_of(&answer.to_json())["reply_to"], json!({"mid": "m_1"}));
}

#[test]
fn a_pages_utility_template_is_written_as_a_utility_send_and_instagram_reads_none() {
    use messenger::send::{Component, Parameter, Template};
    // https://developers.facebook.com/documentation/business-messaging/messenger-platform/send-messages/utility-messages lines 702-735.
    let postback = json!({"recipient": {"id": "25381719828140932"}, "messaging_type": "UTILITY", "message": {"template": {
        "name": "jaspers_market_order_confirmation_update_us", "language": {"code": "en"}, "components": [
            {"type": "body", "parameters": [{"type": "text", "text": "confirmed"}]},
            {"type": "buttons", "parameters": [{"type": "POSTBACK", "payload": "12345"}]}]}}});
    let (read, written) = both_ways::<messenger::Request>(&postback);
    assert_eq!(written, postback);
    let template = Template::new("jaspers_market_order_confirmation_update_us", "en")
        .with(Component::Body { parameters: vec![Parameter::positional("confirmed")] })
        .with(Component::Buttons { parameters: vec![Parameter::Postback { payload: "12345".into() }] });
    assert_eq!(messenger::Request::utility(messenger::Recipient::Id("25381719828140932".into()), template), read);
    // Lines 861-894 of the same page: the URL button's suffix.
    let url = postback.to_string().replace(r#"{"payload":"12345","type":"POSTBACK"}"#, r#"{"type":"URL","url":"1234"}"#);
    assert_ne!(url, postback.to_string(), "the edit applied");
    let url: Value = serde_json::from_str(&url).unwrap();
    assert_eq!(both_ways::<messenger::Request>(&url).1, url);
    // Lines 392-431 write no `messaging_type`; line 151 says to set it to UTILITY, as lines 706 and 865 do.
    let named = Template::new("jaspers_market_order_delivery_update_named_us", "en")
        .with(Component::Header { parameters: vec![Parameter::named("order_type", "Order")] })
        .with(Component::Body { parameters: vec![Parameter::named("order_id", "566701"), Parameter::named("customer_name", "John")] });
    let written = json_of(&messenger::Request::utility(messenger::Recipient::Id("2348927398743287".into()), named).to_json());
    assert_eq!(written["messaging_type"], "UTILITY");
    assert_eq!(written["message"]["template"]["components"][1]["parameters"][1], json!({"type": "text", "parameter_name": "customer_name", "text": "John"}));
    // A utility template is a Page's alone: Instagram's request reads none.
    let refused = serde_json::from_value::<instagram::Request>(postback).unwrap_err();
    assert!(refused.to_string().contains("Page's send alone"), "{refused}");
}

#[test]
fn a_page_answer_reads_as_its_acceptance() {
    // https://developers.facebook.com/documentation/business-messaging/messenger-platform/send-messages/utility-messages lines 437-440.
    let accepted = br#"{"recipient_id":"25381719828140932","message_id":"m_zm2fACsz21560tai1om"}"#;
    assert_eq!(messenger::Accepted::read(accepted).unwrap().id, MessageId::<Messenger>::new("m_zm2fACsz21560tai1om"));
}

#[test]
fn a_file_sent_with_its_bytes_is_the_form_meta_shows_with_the_file_part_named() {
    use messenger::send::AttachmentKind as Kind;
    // https://developers.facebook.com/documentation/business-messaging/messenger-platform/send-messages/saving-assets lines 97-100, with the
    // `messaging_type` every request the crate writes carries.
    let upload = messenger::Upload::new(messenger::Recipient::Id("<PSID>".into()), Kind::Image).reusable();
    let fields = upload.fields();
    let names: Vec<_> = fields.iter().map(|(name, _)| *name).collect();
    assert_eq!(names, ["recipient", "messaging_type", "message"]);
    assert_eq!(json_of(fields[0].1.as_bytes()), json!({"id": "<PSID>"}));
    assert_eq!(fields[1].1, "RESPONSE");
    assert_eq!(json_of(fields[2].1.as_bytes()), json!({"attachment": {"type": "image", "payload": {"is_reusable": true}}}));
    assert_eq!(messenger::Upload::FILE, "filedata");
    let reply = messenger::Upload::new(messenger::Recipient::Id("<PSID>".into()), Kind::File).reply_to(MessageId::new("m_1")).fields();
    assert_eq!(json_of(reply[2].1.as_bytes()), json!({"attachment": {"type": "file", "payload": {}}}));
    assert_eq!((reply[3].0, json_of(reply[3].1.as_bytes())), ("reply_to", json!({"mid": "m_1"})));
    // https://developers.facebook.com/documentation/business-messaging/instagram-messaging/features/attachment-upload lines 216-222.
    let kept = br#"{"recipient_id":"<IGSID>","message_id":"<MESSAGE_ID>","attachment_id":"<ATTACHMENT_ID>"}"#;
    assert_eq!(messenger::Accepted::read(kept).unwrap().attachment_id.as_deref(), Some("<ATTACHMENT_ID>"));
}

#[test]
fn a_pages_structured_messages_are_written_as_meta_shows_them() {
    use messenger::send::{Attachment, Button, Element, Message, Opens, Structured};
    // https://developers.facebook.com/documentation/business-messaging/messenger-platform/send-messages/template/generic lines 41-74, with the
    // `messaging_type` every request the crate writes carries.
    let card = Element::new("Welcome!")
        .image_url("https://raw.githubusercontent.com/fbsamples/original-coast-clothing/main/public/styles/male-work.jpg")
        .subtitle("We have the right hat for everyone.")
        .default_action(Opens::new("https://www.originalcoastclothing.com/").height(messenger::send::WebviewHeight::Tall))
        .button(Button::WebUrl { title: "View Website".into(), url: "https://www.originalcoastclothing.com/".into() })
        .button(Button::Postback { title: "Start Chatting".into(), payload: "DEVELOPER_DEFINED_PAYLOAD".into() });
    let generic = messenger::Request::new(
        messenger::Recipient::Id("<PSID>".into()),
        Message::attachment(Attachment::Template(Structured::Generic { elements: vec![card] })),
    );
    let page = json!({"recipient": {"id": "<PSID>"}, "messaging_type": "RESPONSE", "message": {"attachment": {"type": "template", "payload": {
        "template_type": "generic", "elements": [{
            "title": "Welcome!",
            "image_url": "https://raw.githubusercontent.com/fbsamples/original-coast-clothing/main/public/styles/male-work.jpg",
            "subtitle": "We have the right hat for everyone.",
            "default_action": {"type": "web_url", "url": "https://www.originalcoastclothing.com/", "webview_height_ratio": "tall"},
            "buttons": [
                {"type": "web_url", "url": "https://www.originalcoastclothing.com/", "title": "View Website"},
                {"type": "postback", "title": "Start Chatting", "payload": "DEVELOPER_DEFINED_PAYLOAD"}]}]}}}});
    assert_eq!(json_of(&generic.to_json()), page);
    assert_eq!(both_ways::<messenger::Request>(&page), (generic, page.clone()));
    // https://developers.facebook.com/documentation/business-messaging/messenger-platform/send-messages/buttons/postback lines 29-48.
    let buttons = Structured::Button {
        text: "Try the postback button!".into(),
        buttons: vec![Button::Postback { title: "Postback Button".into(), payload: "DEVELOPER_DEFINED_PAYLOAD".into() }],
    };
    let written = json_of(&messenger::Request::new(messenger::Recipient::Id("<PSID>".into()), Message::attachment(Attachment::Template(buttons))).to_json());
    assert_eq!(
        written["message"]["attachment"]["payload"],
        json!({"template_type": "button", "text": "Try the postback button!", "buttons": [{"type": "postback", "title": "Postback Button", "payload": "DEVELOPER_DEFINED_PAYLOAD"}]})
    );
}

// A model's tools are dispatched by the application's own enum, whose tag serde reads before the value it names.
#[test]
fn a_send_reads_back_inside_a_callers_tagged_enum() {
    #[derive(serde::Deserialize)]
    #[serde(tag = "tool")]
    enum Tool {
        Page { input: messenger::Request },
        Account { input: instagram::Request },
    }
    let call = json!({"tool": "Page", "input": {"recipient": {"id": "<PSID>"}, "messaging_type": "RESPONSE", "message": {"text": "hi"}}});
    let Tool::Page { input } = serde_json::from_value::<Tool>(call).unwrap_or_else(|e| panic!("a Page's send in a tagged enum: {e}")) else { panic!() };
    assert_eq!(input, messenger::Request::new(messenger::Recipient::Id("<PSID>".into()), messenger::send::Message::text("hi")));
    let call = r#"{"tool":"Account","input":{"recipient":{"id":"IGSID"},"messaging_type":"RESPONSE","message":{"text":"hi"}}}"#;
    let Ok(Tool::Account { input }) = serde_json::from_str::<Tool>(call) else { panic!("an Instagram send in a tagged enum, from text") };
    assert_eq!(json_of(&input.to_json())["recipient"], json!({"id": "IGSID"}));
}

// Each body names two parts where its type holds one, and is refused, never read as whichever part comes
// first.
#[test]
fn a_send_whose_parts_contradict_is_refused_naming_the_part_it_would_drop() {
    let refused = |body: Value| -> String {
        let wa = serde_json::from_value::<whatsapp::Request>(body.clone()).err();
        let page = serde_json::from_value::<messenger::Request>(body.clone()).err();
        wa.or(page).map_or_else(|| panic!("read: {body}"), |e| e.to_string())
    };
    let base = || json!({"messaging_product": "whatsapp", "recipient_type": "individual", "to": "+16505551234"});
    let with = |extra: Value| {
        let mut body = base();
        body.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        body
    };
    let text_and_image = with(json!({"type": "text", "text": {"body": "hi"}, "image": {"id": "9"}}));
    assert!(refused(text_and_image).contains("`image`"));
    for image in [json!({"id": "9", "link": "https://x"}), json!({"link": "https://x", "id": "9"})] {
        let why = refused(with(json!({"type": "image", "image": image})));
        assert!(why.contains("`image.link`") || why.contains("`image.id`"), "{why}");
    }
    let buttons_with_list = with(json!({"type": "interactive", "interactive": {"type": "button", "body": {"text": "b"},
        "action": {"buttons": [{"type": "reply", "reply": {"id": "a", "title": "A"}}], "button": "Open", "sections": []}}}));
    assert!(refused(buttons_with_list).contains("`interactive.action.button`"));
    let page = |message: Value| json!({"recipient": {"id": "<PSID>"}, "messaging_type": "RESPONSE", "message": message});
    let page_refused = |body: Value| serde_json::from_value::<messenger::Request>(body).unwrap_err().to_string();
    let both = page_refused(page(json!({"text": "hi", "attachment": {"type": "image", "payload": {"url": "https://x"}}})));
    assert!(both.contains("`message.attachment`") || both.contains("`message.text`"), "{both}");
    let sources = page_refused(page(json!({"attachment": {"type": "image", "payload": {"url": "https://x", "attachment_id": "1"}}})));
    assert!(sources.contains("`message.attachment.payload.attachment_id`"), "{sources}");
    // A member Meta's own page omits and the crate writes is no contradiction: it is added, never dropped.
    let (_, written) = both_ways::<whatsapp::Request>(&fixture("wa-send-contacts"));
    assert_eq!(written["recipient_type"], "individual");
}

// https://developers.facebook.com/documentation/business-messaging/whatsapp/webhooks/reference/standby lines 340-368: Meta's echo of a sent Flow, "The exact
// request body as passed to POST /{phone-number-id}/messages" (line 395).
#[test]
fn a_flow_is_sent_as_metas_echo_of_a_sent_flow_shows_it() {
    use whatsapp::send::Opens;
    let echoed = json!({"messaging_product": "whatsapp", "to": "<WHATSAPP_USER_PHONE_NUMBER>", "recipient_type": "individual", "type": "interactive",
        "interactive": {"type": "flow", "header": {"type": "text", "text": "Book Appointment"}, "body": {"text": "Schedule your visit with us."},
            "footer": {"text": "Tap below to continue"}, "action": {"name": "flow", "parameters": {"flow_id": "<FLOW_ID>", "flow_cta": "Book Now",
                "flow_action": "navigate", "flow_action_payload": {"screen": "APPOINTMENT_SCREEN"}}}}});
    let (read, written) = both_ways::<whatsapp::Request>(&echoed);
    assert_eq!(written, echoed);
    let flow = Interactive::Flow {
        header: Some(Header::Text { text: "Book Appointment".into() }),
        body: Words::new("Schedule your visit with us."),
        footer: Some(Words::new("Tap below to continue")),
        action: Opens::new("<FLOW_ID>", "Book Now").on_screen("APPOINTMENT_SCREEN"),
    };
    assert_eq!(whatsapp::Request::new(Recipient::Number("<WHATSAPP_USER_PHONE_NUMBER>".into()), flow), read);
    let by_endpoint = json_of(
        &whatsapp::Request::new(
            to_lucky(),
            Interactive::Flow { header: None, body: Words::new("b"), footer: None, action: Opens::new("1", "Go").by_endpoint() },
        )
        .to_json(),
    );
    assert_eq!(by_endpoint["interactive"]["action"]["parameters"], json!({"flow_id": "1", "flow_cta": "Go", "flow_action": "data_exchange"}));
}

// https://developers.facebook.com/documentation/business-messaging/whatsapp/business-phone-numbers/media lines 30-43.
#[test]
fn a_file_uploaded_to_a_number_is_the_form_meta_shows() {
    let upload = whatsapp::send::Upload::new("video/mp4");
    assert_eq!(upload.fields(), [("messaging_product", "whatsapp"), ("type", "video/mp4")]);
    assert_eq!(whatsapp::send::Upload::FILE, "file");
    assert_eq!(whatsapp::send::Uploaded::read(br#"{"id":"1376223850470843"}"#).unwrap().id, "1376223850470843");
}

// A member named twice is a contradiction the written body cannot show: the read keeps one of the two.
#[test]
fn a_send_naming_a_member_twice_is_refused() {
    let twice = [
        r#"{"messaging_product":"whatsapp","to":"111","to":"222","type":"text","text":{"body":"hi"}}"#,
        r#"{"messaging_product":"whatsapp","to":"1","type":"image","type":"text","text":{"body":"hi"}}"#,
        r#"{"messaging_product":"whatsapp","to":"1","type":"text","text":{"body":"pay 10"},"text":{"body":"pay 1000"}}"#,
    ];
    for body in twice {
        let refused = serde_json::from_str::<whatsapp::Request>(body).map(|r| r.recipient().clone()).unwrap_err();
        assert!(refused.to_string().contains("twice"), "{body}: {refused}");
    }
    let page = r#"{"recipient":{"id":"A"},"recipient":{"id":"B"},"messaging_type":"RESPONSE","message":{"text":"hi"}}"#;
    assert!(serde_json::from_str::<messenger::Request>(page).unwrap_err().to_string().contains("twice"));
    let action =
        r#"{"recipient":{"id":"A"},"sender_action":"react","payload":{"message_id":"m1","reaction":"x"},"payload":{"message_id":"m2","reaction":"x"}}"#;
    assert!(serde_json::from_str::<messenger::Action>(action).unwrap_err().to_string().contains("twice"));
    // Once each, the same bodies read.
    let once = r#"{"messaging_product":"whatsapp","to":"111","type":"text","text":{"body":"hi"}}"#;
    assert_eq!(serde_json::from_str::<whatsapp::Request>(once).unwrap().recipient(), &Recipient::Number("111".into()));
}

// A member a writer leaves out at its default is no contradiction, as Meta's own body shows
// (https://developers.facebook.com/documentation/business-messaging/whatsapp/business-phone-numbers/phone-numbers lines 295-305, which also names the
// recipient's identity hash); a member no type holds is still refused, at any value.
#[test]
fn a_member_at_the_default_its_writer_omits_reads_back_and_an_unknown_one_does_not() {
    let meta = json!({"messaging_product": "whatsapp", "recipient_type": "individual", "to": "+16505551234",
        "recipient_identity_key_hash": "DF2lS5v2W6x=", "type": "text",
        "text": {"preview_url": false, "body": "Your latest statement is attached. See... "}});
    let (read, written) = both_ways::<whatsapp::Request>(&meta);
    let mut without_default = meta.clone();
    without_default["text"].as_object_mut().unwrap().remove("preview_url");
    assert_eq!(written, without_default, "the default is left out, and nothing else");
    let built =
        whatsapp::Request::new(Recipient::Number("+16505551234".into()), Text::new("Your latest statement is attached. See... ")).identity("DF2lS5v2W6x=");
    assert_eq!(read, built);
    // Each member the writers leave out at its default.
    let wa = |extra: Value| {
        let mut body = json!({"messaging_product": "whatsapp", "recipient_type": "individual", "to": "1"});
        body.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        serde_json::from_value::<whatsapp::Request>(body)
    };
    assert!(wa(json!({"type": "template", "template": {"name": "n", "language": {"code": "en"}, "components": []}})).is_ok());
    assert!(wa(json!({"type": "contacts", "contacts": [{"name": {"formatted_name": "N"}, "phones": [], "emails": [], "urls": [], "addresses": []}]})).is_ok());
    let page =
        |message: Value| serde_json::from_value::<messenger::Request>(json!({"recipient": {"id": "P"}, "messaging_type": "RESPONSE", "message": message}));
    assert!(page(json!({"text": "hi", "quick_replies": []})).is_ok());
    assert!(page(json!({"attachment": {"type": "image", "payload": {"url": "https://x", "is_reusable": false}}})).is_ok());
    assert!(
        page(
            json!({"attachment": {"type": "template", "payload": {"template_type": "generic", "elements": [{"title": "T", "subtitle": "S", "buttons": []}]}}})
        )
        .is_ok()
    );
    let utility =
        json!({"recipient": {"id": "P"}, "messaging_type": "UTILITY", "message": {"template": {"name": "n", "language": {"code": "en"}, "components": []}}});
    assert!(serde_json::from_value::<messenger::Request>(utility).is_ok());
    // A member no type holds is refused at a default value too, and a default key at another value is kept.
    let unknown = wa(json!({"type": "text", "text": {"body": "hi", "silent": false}})).unwrap_err();
    assert!(unknown.to_string().contains("`text.silent`"), "{unknown}");
    // A default key outside the member that writes it, or at another JSON type, is refused.
    for misplaced in [
        json!({"type": "text", "text": {"body": "hi"}, "phones": []}),
        json!({"type": "text", "text": {"body": "hi", "phones": []}}),
        json!({"type": "text", "text": {"body": "hi", "preview_url": []}}),
    ] {
        assert!(wa(misplaced.clone()).is_err(), "{misplaced}");
    }
    assert!(page(json!({"text": "hi", "quick_replies": false})).is_err());
    let shown = wa(json!({"type": "text", "text": {"body": "hi", "preview_url": true}})).unwrap();
    assert_eq!(json_of(&shown.to_json())["text"]["preview_url"], true);
}

// Meta's own Send API bodies without `messaging_type` read as what they carry.
#[test]
fn a_send_api_body_without_its_messaging_type_reads_as_what_it_carries() {
    // https://developers.facebook.com/documentation/instagram-platform/private-replies lines 53-62.
    let reply = json!({"recipient": {"comment_id": "<COMMENT_ID>"}, "message": {"text": "<COMMENT_TEXT>"}});
    let read: instagram::Request = serde_json::from_value(reply).unwrap();
    assert_eq!(json_of(&read.to_json())["messaging_type"], "RESPONSE");
    // https://developers.facebook.com/documentation/business-messaging/messenger-platform/send-messages/utility-messages lines 392-431, shortened.
    let named = json!({"recipient": {"id": "2348927398743287"}, "message": {"template": {"name": "jaspers_market_order_delivery_update_named_us",
        "language": {"code": "en"}, "components": [{"type": "body", "parameters": [{"type": "text", "parameter_name": "order_id", "text": "566701"}]}]}}});
    let read: messenger::Request = serde_json::from_value(named.clone()).unwrap();
    assert_eq!(json_of(&read.to_json())["messaging_type"], "UTILITY");
    assert!(serde_json::from_value::<instagram::Request>(named).is_err(), "a utility template is a Page's send alone");
}

// A Flow names a screen under `navigate` alone.
#[test]
fn a_flow_naming_a_screen_beside_another_start_is_refused() {
    let body = |action: &str| {
        json!({"messaging_product": "whatsapp", "recipient_type": "individual", "to": "1", "type": "interactive",
        "interactive": {"type": "flow", "body": {"text": "b"}, "action": {"name": "flow", "parameters": {"flow_id": "1", "flow_cta": "Go",
            "flow_action": action, "flow_action_payload": {"screen": "S"}}}}})
    };
    assert!(serde_json::from_value::<whatsapp::Request>(body("navigate")).is_ok());
    let refused = serde_json::from_value::<whatsapp::Request>(body("data_exchange")).unwrap_err();
    assert!(refused.to_string().contains("under `navigate` alone"), "{refused}");
}
