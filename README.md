# meta-business-messaging

Meta's business messaging protocol for the three assets a business answers customers on: a
WhatsApp business number, a Facebook Page and an Instagram professional account. The crate has no
transport, so it runs under any HTTP server or client: it takes the bytes of a webhook call and
returns what to answer, and it takes what a business sends and returns the body to post.

A webhook call is answered in the order the types hold. The app secret proves the body, `read`
takes only a proven body, and Meta is answered 200 whatever was read, with each part that could not
be read kept:

```rust
use meta_business_messaging::whatsapp::{Content, Kind, Request, send};
use meta_business_messaging::{AppSecret, Unproven, Unread, WhatsApp, read};

/// The replies a WhatsApp call's messages ask for, each with the number it is posted from, and
/// the parts of the body that were not read. An `Unproven` call is answered with a refusal.
fn answer(secret: &AppSecret, signature: Option<&[u8]>, bytes: &[u8]) -> Result<(Vec<(String, Vec<u8>)>, Vec<Unread>), Unproven> {
    let body = secret.verify(signature, bytes)?;
    let (mut posts, mut kept) = (Vec::new(), Vec::new());
    for event in read::<WhatsApp>(&body) {
        let event = match event {
            Ok(event) => event,
            // The same body would read the same way again, so Meta is answered 200 all the same.
            Err(unread) => {
                kept.push(unread);
                continue;
            }
        };
        let Kind::Message(message) = &event.kind else { continue };
        if let Content::Text(text) = &message.content {
            let reply = Request::new(message.chat(), send::Text::new(format!("You said: {}", text.body))).reply_to(&message.id);
            posts.push((event.number.id.clone(), reply.to_json())); // POST /<number id>/messages
        }
    }
    Ok((posts, kept))
}
```

- `AppSecret::verify` proves a call's `X-Hub-Signature-256` under either form Meta signs, on every
  channel. A service that proves a call at its edge and reads it later takes the kept body again
  with `Proven::new_unchecked`.
- `read::<WhatsApp>`, `read::<Messenger>` and `read::<Instagram>` give each event of a body in
  order. An event of a kind newer than the crate comes back as an `Unread`, kept whole, and a word
  newer than the crate reads as its set's `Other`.
- `chat()` on a WhatsApp message, or on a Page's or an account's event, is where an answer goes: a
  group message is answered in its group.
- Each channel's `send` module writes the bodies a send posts. A send is a value, `Serialize` and
  `Deserialize`, so it can wait in a queue or come from a model's tool call, and a body whose parts
  contradict each other is refused.
- `VerifyToken::answer` answers the webhook subscription, and `AppSecret::appsecret_proof` writes
  the `appsecret_proof` a Graph call carries where the app requires it.

The API is documented at <https://docs.rs/meta-business-messaging>.

## Rust version

The library builds on Rust 1.87 and later. The crate requires `ctutils` 0.4.4, the first release
clear of RUSTSEC-2026-0385, whose constant-time comparison checks a call's signature, and 1.87 is
the earliest Rust that builds it. Cargo resolves dependency versions that build on a package's
`rust-version` where it resolves by Rust version, as it does by default for a package of edition
2024. A package of an earlier edition takes `sha2` 0.11.1, which needs Rust 1.88, unless its
resolution sets `incompatible-rust-versions = "fallback"` under `[resolver]` in Cargo's
configuration.

## Licence

Apache-2.0, in [LICENSE](LICENSE).

## Verifying a release

Each release is signed with the crate's own key, whose fingerprint is

```
06BD696D675FD342D2D38B1633CF36226C3E6A0C
```

[SECURITY.md](https://github.com/shuwariafrica/meta-business-messaging/blob/main/SECURITY.md)
checks a release against it, with a GitHub login or without one.
