# Changelog

<!-- One section per release, newest first, headed by the version exactly as its tag names it
after the `v`: the tag v0.1.0 is "## 0.1.0". The release takes the section's text, to the next
"## " heading, as its notes; a tag with no section of its own is released with notes that say
so. -->

## 0.1.0-alpha.2

The interface 0.1.0-alpha.1 said would change, now settled: a body is read only once its signature has
proved it, a batch reads part by part, and every send is a value. Code written against
0.1.0-alpha.1 moves as follows.

- The proof. `signature::verify(secret, header, body, Form)` becomes
  `AppSecret::new(secret)?.verify(Some(header), body)`, which returns the `Proven` body the readers
  take. `Form` is gone: a body is proven under either form Meta signs, on every channel, Instagram's
  included. An empty secret is refused by `AppSecret::new` (`EmptySecret`), where the
  configuration is loaded, instead of by `Unproven::EmptySecret` at each call, and a call with no
  header is `Unproven::Absent`. `signature::HEADER` is `proof::HEADER`, and `escape_unicode` is no
  longer public. `AppSecret::appsecret_proof` writes the `appsecret_proof` a Graph call carries
  where the app requires the app secret.
- Reading. `whatsapp::changes`, `whatsapp::values`, `messenger::Envelope` and `instagram::parse`
  become `read::<WhatsApp>`, `read::<Messenger>` and `read::<Instagram>`, each taking a `Proven`.
  A body proven earlier, such as one kept in a queue, is taken again with `Proven::new_unchecked`.
  Reading never fails: it returns each event, or an `Unread` for each part it could not read,
  holding the part's JSON text, its asset and why. A call is answered 200 whatever was read. The
  wire envelopes are no longer public, and events are not `Deserialize`.
- Where an answer goes. `whatsapp::Message::chat()` is the chat the user wrote in, the group where
  the message was written in one, and `User::recipient()` is the user alone; on a Page and an
  Instagram account it is `Event::chat()`, a private reply for a comment.
- Whom a message is to. `whatsapp::Echo::to` is a `User`: her business-scoped id, and her number
  where Meta shows it. A contact that leaves out its profile, or the profile its name, is read.
  `whatsapp::Preference::timestamp` is none where what Meta wrote is no instant.
- What is read besides. WhatsApp also reads group messages, Flow replies, unsupported messages,
  errors on no message and a user's identity key hash. A Page's events now include reactions,
  postbacks, opt-ins, the handover protocol and standby events, policy notices and feedback, and an
  Instagram account's include reactions, postbacks and comments on its media.
- The handshake. `handshake::Query::read` and `handshake::answer(call, token)` become
  `VerifyToken::new(token)?.answer(query)`, or `answer_call` for parameters a framework has already
  decoded. The answer is a `Challenge`, echoed exactly as the call carried it, with
  `Challenge::STATUS` and `Challenge::HEADERS`. An empty token is refused by `VerifyToken::new`
  (`EmptyToken`), and `Refused` is an `Error`.
- Sends. `send` becomes `whatsapp::send`, `messenger::send` and `instagram::send`. A request is a
  value built from a recipient and its content: `to_json()` writes the body, and it is `Serialize`
  and `Deserialize`, for a queue or a model's tool call. A body read back is refused where its
  parts contradict, never taken as whichever part came first. A reply or a reaction names a
  `MessageId` of its own channel. WhatsApp adds reply buttons, lists, a URL button, a location
  request, a Flow, contact cards, reactions, the read receipt with the typing indicator, named
  template parameters, the one-time-password template, and a send held to the recipient's identity
  key hash. A Page adds quick replies, the button and generic templates, sender actions and
  reactions, its utility template after the window, and a file sent with its bytes
  (`messenger::Upload`); a number's media upload is `whatsapp::send::Upload`. Each send's
  `Accepted::read` reads Meta's answer, and an `Answered` says how it was other than an acceptance.
- `Reason` and `reason` are at the crate root, with `TokenRefused` and `IdentityChanged` added.
  Every enum of events, errors, sends and Meta's word sets, and every event struct, is
  `#[non_exhaustive]`, so a later version adds to them without breaking a caller.
- The library builds on Rust 1.87, where 0.1.0-alpha.1 needed 1.100. It requires `ctutils` 0.4.4,
  clear of RUSTSEC-2026-0385 in the comparison that checks a signature, which needs Rust 1.87.
- It requires `serde_json` 1.0.157, clear of RUSTSEC-2026-0650: a body nested deep enough could end
  the program that read it.

## 0.1.0-alpha.1

The first pre-release: Meta's business messaging protocol for a WhatsApp business number, a
Facebook Page and an Instagram professional account. The crate has no transport: it reads the
bytes a call carries and returns values, and a send body is a `Serialize` value the caller writes
with `serde_json`.

This pre-release's interface will change before 0.1.0 in these places: how reading a body is tied
to its proof, so that a body cannot be read unproven; how a batch reads when one of its items
cannot be read; the public envelope types; the form of a send body; which form Instagram signs;
and which sets of words and fields may grow without breaking a caller.

- `signature::verify` proves a webhook call's `X-Hub-Signature-256` under the app secret, the HMAC
  compared in constant time, over the form the channel signs: `Form::Raw` for WhatsApp,
  `Form::EscapedUnicode` for Messenger. It refuses an empty app secret before comparing anything.
- `handshake::Query::read` reads the subscription call's query, and `handshake::answer` returns the
  challenge where the mode is `subscribe` and the verify token is the caller's. It refuses an empty
  verify token of the caller's before comparing anything.
- `whatsapp::changes` and `whatsapp::values` read a WhatsApp body: inbound messages and their
  contacts, the statuses of sent messages with their pricing and errors, system changes and
  marketing preferences. A media message's file is checked against its stated digest.
- `messenger` reads a Page's messages, echoes, deliveries, reads, edits and ad referrals;
  `instagram` reads an account's messages, echoes, deletions, edits, reads and referrals, under either
  login.
- `send` writes WhatsApp text, media and template requests and a Page's responses and attachments,
  and reads Meta's acceptances and refusals.
- `reason` says what a refused send's or a failed status's code means where Meta's code says it, and
  `ANSWER_WITHIN` is the five seconds Messenger allows a call's answer.
- A word outside a closed set reads as that set's `Other`, so a payload Meta extends without a new
  API version still reads.
