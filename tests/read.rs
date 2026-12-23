//! Reading each channel's bodies through the public surface, against Meta's own examples
//! (`tests/fixtures`, each copied verbatim; `SOURCES.tsv` names the page and the lines).

#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)] // The helpers are the tests' own: a failed expectation is the finding.

use meta_business_messaging::{AppSecret, Fault, Instagram, MessageId, Messenger, Proven, Scope, Unread, WhatsApp, instagram, messenger, read, whatsapp};

fn fixture(name: &str) -> String {
    std::fs::read_to_string(format!("{}/tests/fixtures/{name}.json", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

/// The body's events, read as a body proven elsewhere: these are Meta's examples, which no
/// signature of Meta's accompanies.
fn wa(body: &str) -> Vec<Result<whatsapp::Event, Unread>> {
    read::<WhatsApp>(&Proven::new_unchecked(body.as_bytes()))
}

/// The one item of `all`.
fn only<T: std::fmt::Debug>(all: Vec<T>) -> [T; 1] {
    all.try_into().unwrap()
}

fn one_wa(name: &str) -> whatsapp::Event {
    let mut all = wa(&fixture(name));
    assert_eq!(all.len(), 1, "{name}: {all:?}");
    all.remove(0).unwrap()
}

fn message(name: &str) -> whatsapp::Message {
    match one_wa(name).kind {
        whatsapp::Kind::Message(m) => m,
        other => panic!("{name}: {other:?}"),
    }
}

#[test]
fn every_whatsapp_example_of_meta_reads_as_its_kind() {
    use whatsapp::{Content, Interactive};
    let text = one_wa("wa-in-text");
    assert_eq!((text.account.as_str(), text.number.id.as_str(), text.number.display.as_str()), ("102290129340398", "106540352242922", "15550783881"));
    let whatsapp::Kind::Message(m) = text.kind else { panic!() };
    assert_eq!(m.sender.number(), Some("16505551234"));
    assert_eq!(m.sender.name(), Some("Sheena Nelson"));
    assert!(matches!(&m.content, Content::Text(t) if t.body == "Does it come in another color?"), "{:?}", m.content);
    assert_eq!(m.timestamp.unix_seconds(), 1_749_416_383);

    let Content::Image(image) = message("wa-in-image").content else { panic!() };
    assert_eq!(image.mime_type, "image/jpeg");
    let Content::Audio(audio) = message("wa-in-audio").content else { panic!() };
    assert!(audio.voice);
    let Content::Sticker(sticker) = message("wa-in-sticker").content else { panic!() };
    assert_eq!(sticker.media.mime_type, "image/webp");
    let Content::Location(place) = message("wa-in-location").content else { panic!() };
    assert!(place.latitude > 37.0 && place.longitude < -122.0, "{place:?}");
    let Content::Contacts(people) = message("wa-in-contacts").content else { panic!() };
    assert!(!people.is_empty() && !people[0].phones.is_empty());
    let Content::Interactive(Interactive::ListReply(row)) = message("wa-in-list-reply").content else { panic!() };
    assert_ne!(row.id, "");
    let Content::Interactive(Interactive::ButtonReply(button)) = message("wa-in-button-reply").content else { panic!() };
    assert_ne!(button.title, "");
    let Content::Interactive(Interactive::Product(product)) = message("wa-in-product").content else { panic!() };
    assert_eq!((product.retailer_id.as_str(), product.price_amount.as_ref().map(meta_business_messaging::Decimal::as_str)), ("2lc20305pt", Some("1000")));
    let flow = message("wa-in-flow");
    let Content::Interactive(Interactive::Flow(reply)) = &flow.content else { panic!("{:?}", flow.content) };
    assert_eq!((reply.name.as_str(), reply.body.as_str(), reply.flow_token().as_deref()), ("flow", "Sent", Some("order-566701")));
    assert_eq!((flow.sender.number(), flow.sender.user_id()), (Some("16505551234"), Some("US.13491208655302741918")));
    let Content::Button(pressed) = message("wa-in-button").content else { panic!() };
    assert_ne!(pressed.text, "");
    let Content::Order(order) = message("wa-in-order").content else { panic!() };
    assert_eq!(
        order.items.iter().map(|i| (i.product_retailer_id.as_str(), i.quantity, i.item_price.as_str())).collect::<Vec<_>>(),
        [("di9ozbzfi4", 2, "30"), ("nqryix03ez", 1, "25")]
    );
    let cents = fixture("wa-in-order").replace("\"item_price\": 30,", "\"item_price\": 30.10,");
    let whatsapp::Kind::Message(priced) = only(wa(&cents)).into_iter().next().unwrap().unwrap().kind else { panic!() };
    let Content::Order(order) = priced.content else { panic!() };
    assert_eq!(order.items[0].item_price.as_str(), "30.10", "a price keeps its text exactly, where a float would read 30.1");
    let Content::Reaction(reaction) = message("wa-in-reaction").content else { panic!() };
    assert!(reaction.emoji.is_some());
    let Content::Reaction(removed) = message("wa-in-reaction-removed").content else { panic!() };
    assert_eq!(removed.emoji, None, "a removal carries no emoji");
    let system = message("wa-in-system");
    let Content::System(change) = &system.content else { panic!() };
    assert_eq!((change.kind.as_str(), change.wa_id.as_deref()), ("user_changed_number", Some("12195555358")));
    let changed = message("wa-in-system-id");
    let Content::System(change) = &changed.content else { panic!() };
    assert_eq!((change.kind.as_str(), change.user_id.as_deref()), ("user_changed_user_id", Some("US.13491208655302741918")));
    assert_eq!((changed.sender.number(), changed.sender.user_id()), (None, Some("US.10230984751029384756")), "she is known by the id she had");
    let Content::Edit(edit) = message("wa-in-edit").content else { panic!() };
    assert_ne!(edit.original.as_str(), "");
    let Content::Revoke(original) = message("wa-in-revoke").content else { panic!() };
    assert_ne!(original.as_str(), "");
    let Content::Unsupported(unsupported) = message("wa-in-unsupported").content else { panic!() };
    assert!(unsupported.errors.iter().any(|e| e.code != 0), "{unsupported:?}");

    let whatsapp::Kind::Error(error) = one_wa("wa-in-errors").kind else { panic!() };
    assert_eq!(error.code, 130_429);
    let whatsapp::Kind::Status(sent) = one_wa("wa-in-status-sent").kind else { panic!() };
    assert_eq!(sent.state, whatsapp::State::Sent);
    let whatsapp::Kind::Status(failed) = one_wa("wa-in-status-failed").kind else { panic!() };
    assert_eq!((failed.state.clone(), failed.errors[0].code), (whatsapp::State::Failed, 131_049));
    let whatsapp::Kind::Echo(echo) = one_wa("wa-in-echo-text").kind else { panic!() };
    assert!(matches!(echo.content, Content::Text(_)));
    assert_eq!((echo.to.number(), echo.to.user_id()), (Some("16505551234"), None));
    let whatsapp::Kind::Preference(preference) = one_wa("wa-in-preference").kind else { panic!() };
    assert_eq!((preference.marketing.clone(), preference.user.user_id()), (whatsapp::Marketing::Resume, Some("US.13491208655302741918")));
    assert_eq!(preference.timestamp.map(meta_business_messaging::Timestamp::unix_seconds), Some(1_731_705_721));
    for stated in ["9223372036854775807", "-1", "\"soon\""] {
        let whatsapp::Kind::Preference(kept) = only(wa(&fixture("wa-in-preference").replace("1731705721", stated))).into_iter().next().unwrap().unwrap().kind
        else {
            panic!()
        };
        assert_eq!((kept.marketing, kept.timestamp), (whatsapp::Marketing::Resume, None), "{stated}: her choice stands whatever its hour");
    }
}

// A message the business sent from the app names its recipient by the ids
// https://developers.facebook.com/documentation/business-messaging/whatsapp/business-scoped-user-ids states, under
// "smb_message_echoes webhooks": the profile is there for a user with a username, with no name, and the number is left out
// where Meta does not show it.
#[test]
fn a_message_sent_from_the_app_names_whom_it_is_to_by_metas_id_with_or_without_her_number_or_a_profile() {
    let to = |echo: &str, contact: &str| {
        let body = fixture("wa-in-echo-text")
            .replace(r#""to": "16505551234","#, echo)
            .replace(r#""message_echoes": ["#, &format!(r#""contacts": [{contact}], "message_echoes": ["#));
        let [Ok(event)] = only(wa(&body)) else { panic!("{body}") };
        let whatsapp::Kind::Echo(echo) = event.kind else { panic!() };
        echo.to
    };
    let id = "US.13491208655302741918";
    let stated = r#""to": "+16505551234", "to_user_id": "US.13491208655302741918","#;
    let both = to(stated, r#"{"wa_id": "16505551234", "user_id": "US.13491208655302741918"}"#);
    assert_eq!((both.number(), both.user_id(), both.name(), both.username()), (Some("+16505551234"), Some(id), None, None));
    let unshown = to(r#""to_user_id": "US.13491208655302741918","#, r#"{"profile": {"username": "sheena"}, "user_id": "US.13491208655302741918"}"#);
    assert_eq!((unshown.number(), unshown.user_id(), unshown.name(), unshown.username()), (None, Some(id), None, Some("sheena")));
    assert_eq!(unshown.recipient(), whatsapp::Recipient::User(id.into()));
    let beside = to(r#""to": "+16505551234","#, r#"{"wa_id": "16505551234", "user_id": "US.13491208655302741918"}"#);
    assert_eq!(beside.user_id(), Some(id), "the id the contact beside it gives that number");
}

#[test]
fn one_unreadable_message_of_a_batch_is_kept_beside_the_rest() {
    let body = fixture("wa-in-text");
    let good: serde_json::Value = serde_json::from_str(&body).unwrap();
    let mut batch = good.clone();
    let messages = batch["entry"][0]["changes"][0]["value"]["messages"].as_array_mut().unwrap();
    let mut broken = messages[0].clone();
    broken.as_object_mut().unwrap().remove("id");
    let mut later = messages[0].clone();
    later["id"] = "wamid.LATER".into();
    messages.insert(0, broken.clone());
    messages.push(later);
    let read = wa(&batch.to_string());
    assert_eq!(read.len(), 3);
    let unread = read[0].as_ref().unwrap_err();
    assert_eq!((unread.scope, unread.asset.as_deref()), (Scope::Event, Some("102290129340398")));
    assert!(matches!(&unread.fault, Fault::Shape(why) if why.contains("id")), "{unread}");
    assert_eq!(serde_json::from_str::<serde_json::Value>(&unread.raw).unwrap(), broken, "the unread message is kept as sent");
    assert!(read[1].is_ok() && read[2].is_ok(), "the messages beside it read");
    let whatsapp::Kind::Message(last) = &read[2].as_ref().unwrap().kind else { panic!() };
    assert_eq!(last.id, MessageId::<WhatsApp>::new("wamid.LATER"));
}

#[test]
fn a_change_on_a_field_the_crate_does_not_read_is_kept_and_the_change_beside_it_read() {
    let mut body: serde_json::Value = serde_json::from_str(&fixture("wa-in-text")).unwrap();
    let account_update = serde_json::json!({"field": "account_update", "value": {"phone_number": "15550783881", "event": "VERIFIED_ACCOUNT"}});
    body["entry"][0]["changes"].as_array_mut().unwrap().insert(0, account_update);
    let read = wa(&body.to_string());
    assert_eq!(read.len(), 2);
    let unread = read[0].as_ref().unwrap_err();
    assert_eq!(unread.scope, Scope::Change);
    assert!(matches!(&unread.fault, Fault::Kind(k) if k.contains("account_update")));
    assert!(read[1].is_ok());
}

#[test]
fn a_part_with_no_event_this_crate_knows_comes_back_unread_and_never_as_nothing() {
    let empty = r#"{"object":"whatsapp_business_account","entry":[{"id":"1","changes":[{"field":"messages","value":{"metadata":{"display_phone_number":"2","phone_number_id":"3"},"calls":[{}]}}]}]}"#;
    let [Err(change)] = only(wa(empty)) else { panic!() };
    assert!(matches!((&change.scope, &change.fault, change.asset.as_deref()), (Scope::Change, Fault::Kind(_), Some("1"))), "{change:?}");
    let [Err(entry)] = only(wa(r#"{"object":"whatsapp_business_account","entry":[{"id":"1","changes":[]}]}"#)) else { panic!() };
    assert!(matches!((&entry.scope, entry.asset.as_deref()), (Scope::Entry, Some("1"))), "{entry:?}");
    let body = Proven::new_unchecked(br#"{"object":"page","entry":[{"id":"9","time":1,"hop_context":[{}]}]}"#);
    let [Err(entry)] = only(read::<Messenger>(&body)) else { panic!() };
    assert!(matches!((&entry.scope, entry.asset.as_deref()), (Scope::Entry, Some("9"))), "{entry:?}");
}

#[test]
fn a_body_of_another_channel_or_none_is_one_unread_body() {
    let page = fixture("msgr-env-commands");
    let [Err(unread)] = only(wa(&page)) else { panic!() };
    assert_eq!((unread.scope, unread.fault.clone()), (Scope::Body, Fault::Object("page".into())));
    let [Err(unread)] = only(wa("not json")) else { panic!() };
    assert_eq!(unread.fault, Fault::NotJson);
    let [Err(unread)] = only(wa("{\"object\":\"whatsapp_business_account\"}")) else { panic!() };
    assert!(matches!(unread.fault, Fault::Shape(_)));
}

#[test]
fn a_duplicated_key_is_read_one_way_wherever_it_is() {
    let body = fixture("wa-in-text").replacen("\"id\": \"wamid.", "\"id\": \"wamid.FIRST\", \"id\": \"wamid.", 1);
    let read = wa(&body);
    assert_eq!(read.len(), 1);
    assert!(matches!(&read[0], Err(Unread { fault: Fault::Shape(why), .. }) if why.contains("duplicate")), "{read:?}");
}

#[test]
fn a_message_of_a_type_newer_than_the_crate_reads_with_its_word_and_its_body() {
    let body = fixture("wa-in-text").replace("\"type\": \"text\"", "\"type\": \"hologram\"");
    let whatsapp::Kind::Message(m) = wa(&body).remove(0).unwrap().kind else { panic!() };
    assert!(matches!(&m.content, whatsapp::Content::Other { kind, raw } if kind == "hologram" && raw.contains("hologram")));
}

/// Meta's Messenger event examples, each inside the envelope that
/// <https://developers.facebook.com/documentation/business-messaging/messenger-platform/webhooks/webhook-events> gives.
fn page(event: &str) -> Vec<Result<messenger::Event, Unread>> {
    let body = format!("{{\"object\":\"page\",\"entry\":[{{\"id\":\"<PAGE_ID>\",\"time\":1458692752478,\"messaging\":[{event}]}}]}}");
    read::<Messenger>(&Proven::new_unchecked(body.as_bytes()))
}

#[test]
fn every_messenger_example_of_meta_reads_as_its_kind() {
    let [Ok(handoff)] = only(page(&fixture("msgr-ev-text"))) else { panic!() };
    assert!(
        matches!(&handoff.kind, messenger::Kind::Handoff(h) if h.reason.as_ref().map(meta_business_messaging::messenger::HandoffReason::as_str) == Some("purchase_intent"))
    );
    let [Ok(ad)] = only(page(&fixture("msgr-ev-ad"))) else { panic!() };
    let messenger::Kind::Message(m) = ad.kind else { panic!() };
    assert!(m.referral.unwrap().is_ad());
    let [Ok(echo)] = only(page(&fixture("msgr-ev-echo"))) else { panic!() };
    let messenger::Kind::Echo(e) = echo.kind else { panic!() };
    assert_eq!(e.app_id.as_deref(), Some("1517776481860111"), "an app id written as a number reads as its text");
    let [Ok(image)] = only(page(&fixture("msgr-ev-echo-image"))) else { panic!() };
    let messenger::Kind::Echo(e) = image.kind else { panic!() };
    assert_eq!(e.message.attachments, vec![messenger::Attachment::Image { url: "<IMAGE_URL>".into() }]);
    let [Ok(passed)] = only(page(&fixture("msgr-ev-pass"))) else { panic!() };
    assert!(matches!(passed.kind, messenger::Kind::Handover(messenger::Handover::Passed { handoff: Some(_), .. })));
    let commands = fixture("msgr-env-commands");
    let [Ok(command)] = only(read::<Messenger>(&Proven::new_unchecked(commands.as_bytes()))) else { panic!() };
    let messenger::Kind::Message(m) = command.kind else { panic!() };
    assert_eq!(m.commands, vec!["flights".to_owned()]);
    assert_eq!(command.timestamp.map(meta_business_messaging::Timestamp::unix_millis), Some(1_697_643_027_400));
    // A postback, as its page's example writes it: a person known by a reference, the time ten digits of text.
    let postback = r#"{"sender":{"user_ref":"USER-REF-ID"},"recipient":{"id":"PAGE-ID"},"timestamp":"1527459824","postback":{"mid":"m_MESSAGE-ID","title":"TITLE-FOR-THE-CTA","payload":"USER-DEFINED-PAYLOAD","referral":{"ref":"USER-DEFINED-REFERRAL-PARAM","source":"SHORT-URL","type":"OPEN_THREAD"}}}"#;
    let [Ok(pressed)] = only(page(postback)) else { panic!() };
    assert_eq!(pressed.sender, Some(messenger::Party::UserRef("USER-REF-ID".into())));
    assert_eq!(pressed.timestamp.map(meta_business_messaging::Timestamp::unix_seconds), Some(1_527_459_824));
    let reaction =
        r#"{"sender":{"id":"P"},"recipient":{"id":"G"},"timestamp":1458668856463,"reaction":{"reaction":"love","emoji":"❤️","action":"react","mid":"m_1"}}"#;
    let [Ok(reacted)] = only(page(reaction)) else { panic!() };
    assert!(matches!(reacted.kind, messenger::Kind::Reaction(r) if r.action == messenger::ReactionAction::React));
    let delivery = r#"{"sender":{"id":"P"},"recipient":{"id":"G"},"delivery":{"mids":["mid.1458668856218:ed81099e15d3f4f233"],"watermark":1458668856253}}"#;
    let [Ok(delivered)] = only(page(delivery)) else { panic!() };
    assert_eq!(delivered.timestamp, None, "a delivery carries its watermark and no timestamp");
    let unknown = r#"{"sender":{"id":"P"},"recipient":{"id":"G"},"timestamp":1,"game_play":{"game_id":"1"}}"#;
    let [Err(unread)] = only(page(unknown)) else { panic!() };
    assert!(matches!(&unread.fault, Fault::Kind(k) if k.contains("game_play")));
}

#[test]
fn instagram_reads_an_array_of_envelopes_or_one_and_says_which_part_failed() {
    let one = fixture("ig-env-message");
    let as_array = format!("[{one}]");
    for body in [&one, &as_array] {
        let [Ok(event)] = only(read::<Instagram>(&Proven::new_unchecked(body.as_bytes()))) else { panic!("{body}") };
        assert!(matches!(event.kind, instagram::Kind::Handoff(_)));
    }
    let deleted = r#"[{"object":"instagram","entry":[{"id":"1","time":1,"messaging":[{"sender":{"id":"u"},"recipient":{"id":"a"},"timestamp":2,"message":{"mid":"m_1","is_deleted":true}}]}]}]"#;
    let [Ok(event)] = only(read::<Instagram>(&Proven::new_unchecked(deleted.as_bytes()))) else { panic!() };
    assert_eq!(event.kind, instagram::Kind::Deleted(MessageId::new("m_1")));
    // A malformed envelope in an array is reported as that envelope's fault, not as the body's other form's.
    let malformed =
        r#"[{"object":"instagram","entry":[{"id":"1","messaging":[{"sender":{"id":"u"},"recipient":{"id":"a"},"timestamp":2,"message":{"text":"no mid"}}]}]}]"#;
    let [Err(unread)] = only(read::<Instagram>(&Proven::new_unchecked(malformed.as_bytes()))) else { panic!() };
    assert_eq!(unread.scope, Scope::Event);
    assert!(matches!(&unread.fault, Fault::Shape(why) if why.contains("mid")), "{unread}");
    let comment = r#"{"object":"instagram","entry":[{"id":"17841","time":1,"changes":[{"field":"comments","value":{"id":"1790","from":{"id":"IGSID","username":"<USERNAME>"},"text":"Bei gani?","media":{"id":"1800","media_product_type":"FEED"}}}]}]}"#;
    let [Ok(event)] = only(read::<Instagram>(&Proven::new_unchecked(comment.as_bytes()))) else { panic!() };
    assert!(matches!(event.kind, instagram::Kind::Comment(c) if c.id == "1790" && c.text.as_deref() == Some("Bei gani?")));
}

#[test]
fn the_common_program_proves_then_reads_then_replies() {
    let secret = AppSecret::new("s3cret").unwrap();
    let bytes = fixture("wa-in-text");
    let header = secret.sign(bytes.as_bytes());
    let body = secret.verify(Some(header.as_bytes()), bytes.as_bytes()).unwrap();
    let mut replies = Vec::new();
    for event in read::<WhatsApp>(&body) {
        let Ok(whatsapp::Event { kind: whatsapp::Kind::Message(message), number, .. }) = event else { continue };
        if let whatsapp::Content::Text(text) = &message.content {
            let answer = whatsapp::Request::new(message.chat(), whatsapp::send::Text::new(format!("You said: {}", text.body))).reply_to(&message.id);
            replies.push((number.id, answer.to_json()));
        }
    }
    let (path, json) = &replies[0];
    assert_eq!(path, "106540352242922");
    let posted: serde_json::Value = serde_json::from_slice(json).unwrap();
    assert_eq!(posted["to"], "16505551234");
    assert_eq!(posted["context"]["message_id"], "wamid.HBgLMTY1MDM4Nzk0MzkVAgASGBQzQTRBNjU5OUFFRTAzODEwMTQ0RgA=");
}

// `group_id` is on a message she wrote in a group, and the participant on a group send's status:
// https://developers.facebook.com/documentation/business-messaging/whatsapp/business-scoped-user-ids
// https://developers.facebook.com/documentation/business-messaging/whatsapp/webhooks/reference/messages/status
#[test]
fn a_group_message_is_answered_in_its_group_and_a_group_status_names_the_participant() {
    let mut body: serde_json::Value = serde_json::from_str(&fixture("wa-in-text")).unwrap();
    let message = &mut body["entry"][0]["changes"][0]["value"]["messages"][0];
    message["group_id"] = "120363000000000000".into();
    message["from_parent_user_id"] = "US.ENT.1".into();
    let whatsapp::Kind::Message(m) = only(wa(&body.to_string())).into_iter().next().unwrap().unwrap().kind else { panic!() };
    assert_eq!(m.group.as_deref(), Some("120363000000000000"));
    assert_eq!(m.chat(), whatsapp::Recipient::Group("120363000000000000".into()), "an answer goes to the group");
    assert_eq!(m.sender.recipient(), whatsapp::Recipient::Number("16505551234".into()), "a private answer goes to her");
    assert_eq!(m.sender.parent_user_id(), Some("US.ENT.1"));
    assert_eq!(self::message("wa-in-text").chat(), whatsapp::Recipient::Number("16505551234".into()), "out of a group, an answer goes to her");

    let mut status: serde_json::Value = serde_json::from_str(&fixture("wa-in-status-sent")).unwrap();
    let sent = &mut status["entry"][0]["changes"][0]["value"]["statuses"][0];
    sent["recipient_id"] = "120363000000000000".into();
    sent["recipient_type"] = "group".into();
    sent["recipient_participant_id"] = "16505551234".into();
    let whatsapp::Kind::Status(s) = only(wa(&status.to_string())).into_iter().next().unwrap().unwrap().kind else { panic!() };
    assert_eq!((s.recipient_id.as_deref(), s.participant.as_deref()), (Some("120363000000000000"), Some("16505551234")));
}

// A member named twice, or an event naming two kinds, is read as neither, and a key written with an escape
// is read as the key it spells.
#[test]
fn a_member_is_read_one_way_and_an_escaped_key_as_the_key_it_spells() {
    let twice = fixture("wa-in-text").replacen("\"text\": {", "\"text\": {\"body\": \"first\"}, \"text\": {", 1);
    assert_ne!(twice, fixture("wa-in-text"), "the edit applied");
    let [Err(unread)] = only(wa(&twice)) else { panic!() };
    assert!(matches!(&unread.fault, Fault::Shape(why) if why.contains("duplicate field `text`")), "{unread}");
    let two_kinds = r#"{"sender":{"id":"P"},"recipient":{"id":"G"},"timestamp":1,"message":{"mid":"m_1","text":"hi"},"postback":{"title":"T","payload":"P"}}"#;
    let [Err(unread)] = only(page(two_kinds)) else { panic!() };
    assert!(matches!(&unread.fault, Fault::Shape(why) if why.contains("`message`, `postback`")), "{unread}");
    let escaped = fixture("wa-in-text").replacen("\"text\": {", "\"te\\u0078t\": {", 1);
    let [Ok(event)] = only(wa(&escaped)) else { panic!("{escaped}") };
    let whatsapp::Kind::Message(m) = event.kind else { panic!() };
    assert!(matches!(m.content, whatsapp::Content::Text(_)));
}

// An envelope of Instagram Login's array is its own scope, and a body that is JSON but neither an object nor
// an array is of the wrong shape, as it is on every channel.
#[test]
fn an_instagram_part_is_named_by_its_own_scope() {
    let envelopes = r#"[{"object":"page","entry":[]},{"object":"instagram","entry":[]}]"#;
    let [Err(unread)] = only(read::<Instagram>(&Proven::new_unchecked(envelopes.as_bytes()))) else { panic!() };
    assert_eq!((unread.scope, unread.fault), (Scope::Envelope, Fault::Object("page".into())));
    let [Err(unread)] = only(read::<Instagram>(&Proven::new_unchecked(b"123"))) else { panic!() };
    assert!(matches!(unread.fault, Fault::Shape(_)), "{unread}");
    let [Err(unread)] = only(read::<Instagram>(&Proven::new_unchecked(b"nope"))) else { panic!() };
    assert_eq!(unread.fault, Fault::NotJson);
}

// The identity hash is on an incoming message's contact, and on a status as `recipient_identity_key_hash`;
// a mismatch fails as 137000: https://developers.facebook.com/documentation/business-messaging/whatsapp/business-phone-numbers/phone-numbers
#[test]
fn an_identity_hash_is_read_from_her_messages_and_the_statuses_of_sends() {
    let mut body: serde_json::Value = serde_json::from_str(&fixture("wa-in-text")).unwrap();
    body["entry"][0]["changes"][0]["value"]["contacts"][0]["identity_key_hash"] = "DF2lS5v2W6x=".into();
    let whatsapp::Kind::Message(m) = only(wa(&body.to_string())).into_iter().next().unwrap().unwrap().kind else { panic!() };
    assert_eq!(m.sender.identity_key_hash(), Some("DF2lS5v2W6x="));
    let mut status: serde_json::Value = serde_json::from_str(&fixture("wa-in-status-sent")).unwrap();
    status["entry"][0]["changes"][0]["value"]["statuses"][0]["recipient_identity_key_hash"] = "DF2lS5v2W6x=".into();
    let whatsapp::Kind::Status(s) = only(wa(&status.to_string())).into_iter().next().unwrap().unwrap().kind else { panic!() };
    assert_eq!(s.identity_key_hash.as_deref(), Some("DF2lS5v2W6x="));
    assert_eq!(meta_business_messaging::reason(137_000, None), meta_business_messaging::Reason::IdentityChanged);
}

// Where an answer goes is the event's chat on a Page and an account, whose events hold the sender. Her
// message, and the Page's own echo, which names her as its recipient:
// https://developers.facebook.com/documentation/business-messaging/messenger-platform/webhooks/webhook-events/messages
// https://developers.facebook.com/documentation/business-messaging/messenger-platform/webhooks/webhook-events/message-echoes
#[test]
fn an_answer_on_a_page_or_an_account_goes_to_the_events_chat() {
    let psid = Some(messenger::Recipient::Id("<PSID>".into()));
    let [Ok(written)] = only(page(&fixture("msgr-ev-ad"))) else { panic!() };
    assert_eq!(written.chat(), psid, "her message is answered to her");
    let [Ok(echo)] = only(page(&fixture("msgr-ev-echo"))) else { panic!() };
    assert_eq!(echo.chat(), psid, "an echo's chat is its recipient's, not the Page's");
    let postback = r#"{"sender":{"id":"P"},"recipient":{"id":"G"},"timestamp":1,"postback":{"mid":"m_1","title":"Get Started","payload":"START"}}"#;
    let [Ok(pressed)] = only(page(postback)) else { panic!() };
    assert_eq!(pressed.chat(), Some(messenger::Recipient::Id("P".into())), "a postback is answered where a message is");
    let by_reference = r#"{"sender":{"user_ref":"USER-REF-ID"},"recipient":{"id":"PAGE-ID"},"timestamp":"1527459824","postback":{"mid":"m_MESSAGE-ID","title":"T","payload":"P"}}"#;
    let [Ok(referenced)] = only(page(by_reference)) else { panic!() };
    assert_eq!(referenced.chat(), None, "no recipient of this version names a user_ref");

    // The common program on a Page: the answer names the chat, and quotes her message.
    let messenger::Kind::Message(message) = &written.kind else { panic!() };
    let answer = messenger::Request::new(written.chat().unwrap(), messenger::send::Message::text("Karibu")).reply_to(&message.id);
    let posted: serde_json::Value = serde_json::from_slice(&answer.to_json()).unwrap();
    assert_eq!(posted["recipient"], serde_json::json!({"id": "<PSID>"}));

    let account = |event: &str| {
        let body = format!(r#"{{"object":"instagram","entry":[{{"id":"a","time":1,"messaging":[{event}]}}]}}"#);
        let [Ok(event)] = only(read::<Instagram>(&Proven::new_unchecked(body.as_bytes()))) else { panic!("{body}") };
        event
    };
    let hers = account(r#"{"sender":{"id":"u"},"recipient":{"id":"a"},"timestamp":2,"message":{"mid":"m_1","text":"hi"}}"#);
    assert_eq!(hers.chat(), Some(instagram::Recipient::Id("u".into())));
    let echoed = account(r#"{"sender":{"id":"a"},"recipient":{"id":"u"},"timestamp":2,"message":{"mid":"m_2","text":"hi","is_echo":true}}"#);
    assert!(matches!(&echoed.kind, instagram::Kind::Echo(echo) if echo.app_id.is_none()));
    let unconveyed = account(r#"{"sender":{"id":"u"},"recipient":{"id":"a"},"timestamp":2,"message":{"mid":"m_4","text":"In blue?","is_unsupported":true}}"#);
    let instagram::Kind::Unsupported(message) = unconveyed.kind else { panic!() };
    assert_eq!(message.text.as_deref(), Some("In blue?"), "her words beside what is not conveyed");
    let by_an_app =
        account(r#"{"sender":{"id":"a"},"recipient":{"id":"u"},"timestamp":2,"message":{"mid":"m_3","text":"hi","is_echo":true,"app_id":263902037430900}}"#);
    assert!(matches!(by_an_app.kind, instagram::Kind::Echo(echo) if echo.app_id.as_deref() == Some("263902037430900")), "the app that sent it, named");
    assert_eq!(echoed.chat(), Some(instagram::Recipient::Id("u".into())), "an account's echo's chat is its recipient's");
    let comment = r#"{"object":"instagram","entry":[{"id":"17841","time":1,"changes":[{"field":"comments","value":{"id":"1790","from":{"id":"IGSID","username":"<USERNAME>"},"text":"Bei gani?","media":{"id":"1800","media_product_type":"FEED"}}}]}]}"#;
    let [Ok(commented)] = only(read::<Instagram>(&Proven::new_unchecked(comment.as_bytes()))) else { panic!() };
    assert_eq!(commented.chat(), Some(instagram::Recipient::Comment("1790".into())), "a comment is answered privately by the comment");
}
