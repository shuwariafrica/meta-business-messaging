//! The proof on every webhook call: `X-Hub-Signature-256: sha256=<hex>`, an HMAC-SHA-256 of the
//! body under the app secret. A body is read only as a [`Proven`], which [`AppSecret::verify`]
//! returns.
//!
//! Meta's pages name two forms of the signed body. WhatsApp's signs the body as sent; Messenger's
//! signs "an *escaped unicode* version of the payload, with lowercase hex digits", each character
//! beyond ASCII written `\uXXXX`. Instagram's page names neither. [`AppSecret::verify`] proves a body
//! under either form, so no call names its channel's form. Admitting the second form adds no body
//! an attacker could not already send: Meta's signature carries no time, so any body Meta signed
//! can be sent again as it was, and the escaped form of a body is the same JSON text.

use std::fmt;

use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;

/// The header a call's proof rides, as HTTP compares header names: in lowercase.
pub const HEADER: &str = "x-hub-signature-256";

/// The app's secret, under which Meta signs every webhook call.
///
/// It prints as `AppSecret(..)`, so a configuration that derives `Debug` never logs it, and it has
/// no equality: a secret is compared only inside an HMAC.
#[derive(Clone)]
pub struct AppSecret(Box<[u8]>);

/// Why a value cannot be a secret: it is empty, so anyone could sign under it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EmptySecret;

impl fmt::Display for EmptySecret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the secret is empty, and anyone can sign under an empty key")
    }
}

impl std::error::Error for EmptySecret {}

impl AppSecret {
    /// The app secret, as the app's settings show it.
    ///
    /// # Errors
    /// [`EmptySecret`] where `secret` is empty: an HMAC admits an empty key, and a secret loaded
    /// from an unset setting is typically empty.
    pub fn new(secret: impl Into<String>) -> Result<Self, EmptySecret> {
        let secret = secret.into();
        if secret.is_empty() { Err(EmptySecret) } else { Ok(Self(secret.into_bytes().into_boxed_slice())) }
    }

    /// `body` as a [`Proven`], where `signature` - the value of [`HEADER`] - is its HMAC under
    /// this secret, over the body as sent or over its escaped form. The HMAC is compared in constant
    /// time, and nothing is allocated.
    ///
    /// # Errors
    /// [`Unproven::Absent`] where the call carries no signature, [`Unproven::Malformed`] where it is
    /// not `sha256=<64 hex digits>`, and [`Unproven::Mismatch`] where it is not this body's under this
    /// secret.
    pub fn verify<'a>(&self, signature: Option<&[u8]>, body: &'a [u8]) -> Result<Proven<'a>, Unproven> {
        let header = signature.ok_or(Unproven::Absent)?;
        let hex = header.strip_prefix(b"sha256=").ok_or(Unproven::Malformed)?;
        let expected = decode_hex(hex).ok_or(Unproven::Malformed)?;
        let mut raw = self.mac();
        raw.update(body);
        if raw.verify_slice(&expected).is_ok() {
            return Ok(Proven(body));
        }
        // The escaped form differs from the body only where the body holds a character beyond ASCII.
        if body.is_ascii() {
            return Err(Unproven::Mismatch);
        }
        let Ok(text) = std::str::from_utf8(body) else { return Err(Unproven::Mismatch) };
        let mut escaped = self.mac();
        escape_into(text, &mut escaped);
        escaped.verify_slice(&expected).map(|()| Proven(body)).map_err(|_| Unproven::Mismatch)
    }

    /// The value of [`HEADER`] for `body` signed as sent: what Meta sends with it, and what a test
    /// or a service that forwards Meta's calls sends with its own.
    #[must_use]
    pub fn sign(&self, body: &[u8]) -> String {
        use std::fmt::Write as _;
        let mut mac = self.mac();
        mac.update(body);
        mac.finalize().into_bytes().iter().fold(String::from("sha256="), |mut out, b| {
            // Writing into a String cannot fail.
            let _ = write!(out, "{b:02x}");
            out
        })
    }

    /// The `appsecret_proof` parameter that a Graph call made with `access_token` carries, which an
    /// app set to require the app secret refuses a call without: the HMAC-SHA-256 of the token under
    /// this secret, in lowercase hex.
    ///
    /// The key is the one webhook calls are signed under, so a token and its proof together are a valid
    /// signature over the token's text: such a body is not JSON, and reads as one [`crate::Unread`]. A token
    /// is kept as secret as the proof.
    #[must_use]
    pub fn appsecret_proof(&self, access_token: &str) -> String {
        use std::fmt::Write as _;
        let mut mac = self.mac();
        mac.update(access_token.as_bytes());
        mac.finalize().into_bytes().iter().fold(String::with_capacity(64), |mut out, b| {
            // Writing into a String cannot fail.
            let _ = write!(out, "{b:02x}");
            out
        })
    }

    fn mac(&self) -> Hmac<Sha256> {
        // HMAC takes a key of any length; `new` refused the empty one.
        match Hmac::<Sha256>::new_from_slice(&self.0) {
            Ok(mac) => mac,
            Err(_) => unreachable!("HMAC-SHA-256 takes a key of any length"),
        }
    }
}

impl fmt::Debug for AppSecret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("AppSecret(..)")
    }
}

/// A webhook call's body that its signature proved Meta sent under the app secret. The channel
/// readers take nothing else.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Proven<'a>(&'a [u8]);

impl<'a> Proven<'a> {
    /// `body` taken as proven without a signature: one this process or another proved earlier and
    /// kept, such as a body read again from a queue or a store. The caller asserts the proof; nothing
    /// is checked.
    #[must_use]
    pub const fn new_unchecked(body: &'a [u8]) -> Self {
        Self(body)
    }

    /// The body as the call carried it, to keep whole.
    #[must_use]
    pub const fn as_bytes(&self) -> &'a [u8] {
        self.0
    }
}

/// Why a webhook call's signature proves nothing. Such a call is not Meta's under this secret, and is
/// answered with a refusal such as 403: where the secret itself is wrong, every call of Meta's is refused,
/// Meta sends each again, and on a Page or an Instagram account unsubscribes the app within the hour,
/// which is the alarm a misconfiguration owes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Unproven {
    /// The call carries no signature.
    Absent,
    /// The signature is not `sha256=<64 hex digits>`.
    Malformed,
    /// The signature is another body's, or another secret's.
    Mismatch,
}

impl fmt::Display for Unproven {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Absent => "the call carries no signature",
            Self::Malformed => "the call's signature is not sha256=<64 hex digits>",
            Self::Mismatch => "the signature is not the body's under the app secret",
        })
    }
}

impl std::error::Error for Unproven {}

/// Whether the escaped form writes `c` as `\uXXXX`: a character beyond ASCII, and nothing else.
///
/// The set is what keeps the second form harmless. Inside a JSON string a character beyond ASCII and
/// its `\uXXXX` read the same, and outside one neither is JSON, so a body and its escaped form read
/// to the same values wherever the body is JSON. An ASCII character would break that: were `/`
/// escaped, a body holding `\/` would escape to `\\/`, which reads as a backslash and a slash where
/// the body reads as a slash. Messenger's page names only characters beyond ASCII.
const fn escaped(c: char) -> bool {
    !c.is_ascii()
}

/// `text` in the escaped form: each character [`escaped`] names as `\uXXXX` over its UTF-16 units
/// in lowercase hex, so U+00E4 is `\u00e4` and U+1F600 is `\ud83d\ude00`. Fed to `sink` in pieces,
/// so nothing is allocated.
fn escape(text: &str, sink: &mut impl FnMut(&[u8])) {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut rest = text;
    while let Some(at) = rest.find(escaped) {
        let (plain, tail) = rest.split_at(at);
        sink(plain.as_bytes());
        let mut chars = tail.chars();
        if let Some(ch) = chars.next() {
            let mut units = [0_u16; 2];
            for unit in ch.encode_utf16(&mut units) {
                let nibble = |shift: u16| HEX.get(usize::from((*unit >> shift) & 0xf)).copied().unwrap_or(b'0');
                sink(&[b'\\', b'u', nibble(12), nibble(8), nibble(4), nibble(0)]);
            }
        }
        rest = chars.as_str();
    }
    sink(rest.as_bytes());
}

fn escape_into(text: &str, mac: &mut Hmac<Sha256>) {
    escape(text, &mut |piece| mac.update(piece));
}

fn decode_hex(hex: &[u8]) -> Option<[u8; 32]> {
    if hex.len() != 64 {
        return None;
    }
    let digit = |b: u8| match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    };
    let mut out = [0_u8; 32];
    for (slot, pair) in out.iter_mut().zip(hex.chunks_exact(2)) {
        let [high, low] = pair else { return None };
        *slot = digit(*high)? << 4 | digit(*low)?;
    }
    Some(out)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic)] // A test asserts; a failed expectation is the finding.
mod tests {
    use super::*;

    /// The published HMAC-SHA-256 vector: key `key`, message `The quick brown fox jumps over the lazy dog`.
    const VECTOR: &[u8] = b"sha256=f7bc83f430538424b13298e6aa6fb143ef4d59a14946175997479dbc2d1a3cd8";
    const FOX: &[u8] = b"The quick brown fox jumps over the lazy dog";

    fn signed_over(secret: &[u8], signed: &[u8]) -> String {
        let mut mac = Hmac::<Sha256>::new_from_slice(secret).unwrap();
        mac.update(signed);
        mac.finalize().into_bytes().iter().map(|b| format!("{b:02x}")).fold(String::from("sha256="), |acc, h| acc + &h)
    }

    #[test]
    fn a_body_is_proven_under_the_published_vector_and_refused_for_each_other_fault() {
        let key = AppSecret::new("key").unwrap();
        assert_eq!(key.verify(Some(VECTOR), FOX).map(|p| p.as_bytes()), Ok(FOX));
        assert_eq!(AppSecret::new("other").unwrap().verify(Some(VECTOR), FOX), Err(Unproven::Mismatch));
        assert_eq!(key.verify(Some(VECTOR), b"The quick brown fox"), Err(Unproven::Mismatch));
        assert_eq!(key.verify(None, FOX), Err(Unproven::Absent));
        assert_eq!(key.verify(Some(b"sha1=abc"), FOX), Err(Unproven::Malformed));
        assert_eq!(key.verify(Some(&VECTOR[..VECTOR.len() - 1]), FOX), Err(Unproven::Malformed), "63 digits");
        assert_eq!(key.verify(Some(&[VECTOR, b"0"].concat()), FOX), Err(Unproven::Malformed), "65 digits");
        let signed_pair = String::from_utf8(VECTOR.to_vec()).unwrap().replacen("f7bc", "f7+c", 1);
        assert_eq!(key.verify(Some(signed_pair.as_bytes()), FOX), Err(Unproven::Malformed), "a digit pair carries no sign");
        let upper = String::from_utf8(VECTOR.to_vec()).unwrap().to_uppercase().replace("SHA256", "sha256");
        assert!(key.verify(Some(upper.as_bytes()), FOX).is_ok(), "hex case is not part of the proof");
        assert_eq!(key.sign(FOX).as_bytes(), VECTOR, "sign writes what verify reads");
    }

    // Graph's formula on Meta's page "Secure Graph API Calls", `hash_hmac('sha256', $access_token,
    // $app_secret)`, takes the token as the message and the secret as the key, and PHP's `hash_hmac` returns
    // lowercase hex (php-src 8.5.13, ext/hash/hash.c). The published vector holds both: a swap of the two
    // gives another digest.
    #[test]
    fn the_graph_proof_is_the_tokens_hmac_under_the_secret_in_lowercase_hex() {
        let key = AppSecret::new("key").unwrap();
        let fox = std::str::from_utf8(FOX).unwrap();
        assert_eq!(key.appsecret_proof(fox).as_bytes(), &VECTOR[b"sha256=".len()..]);
        let swapped = AppSecret::new(fox).unwrap().appsecret_proof("key");
        assert_ne!(swapped.as_bytes(), &VECTOR[b"sha256=".len()..], "the secret is the key, the token the message");
    }

    #[test]
    fn an_empty_secret_is_refused_before_any_call_is_read() {
        assert_eq!(AppSecret::new("").map(|_| ()), Err(EmptySecret));
        assert_eq!(format!("{:?}", AppSecret::new("s3cret").unwrap()), "AppSecret(..)", "the secret never prints");
    }

    fn escaped_text(text: &str) -> String {
        let mut out = Vec::new();
        escape(text, &mut |piece| out.extend_from_slice(piece));
        String::from_utf8(out).unwrap()
    }

    // The condition the second form rests on, walked over every body of up to five characters from an
    // alphabet that holds each character the escape touches or that JSON gives meaning to beside it: a
    // body the check accepts under a signature over its escaped form reads to the same values as that
    // escaped form, which is what Meta signed. Each body is a string's contents and an object key.
    #[test]
    fn every_body_that_is_json_reads_as_its_escaped_form_reads() {
        const ALPHABET: [char; 10] = ['"', '\\', 'u', '0', 'e', '4', '/', 'a', '\u{e4}', '\u{1F600}'];
        let mut walked = 0_u32;
        let mut json = 0_u32;
        let mut stack: Vec<String> = vec![String::new()];
        while let Some(s) = stack.pop() {
            for body in [format!("{{\"t\":\"{s}\"}}"), format!("{{\"{s}\":1}}")] {
                walked += 1;
                if let Ok(read) = serde_json::from_str::<serde_json::Value>(&body) {
                    json += 1;
                    let escaped = escaped_text(&body);
                    let read_escaped = serde_json::from_str::<serde_json::Value>(&escaped);
                    assert_eq!(read_escaped.as_ref().ok(), Some(&read), "{body:?} reads otherwise than its escaped form {escaped:?}");
                }
            }
            if s.chars().count() < 5 {
                stack.extend(ALPHABET.iter().map(|c| format!("{s}{c}")));
            }
        }
        assert_eq!(walked, 2 * (1..=5).map(|n| 10_u32.pow(n)).sum::<u32>() + 2, "every body of up to five characters");
        assert!(json > 10_000, "the walk read {json} bodies that are JSON");
        assert_eq!(escaped_text("\u{e4}/\\\u{1F600}"), "\\u00e4/\\\\ud83d\\ude00", "only characters beyond ASCII are escaped");
    }

    #[test]
    fn a_body_is_proven_over_its_escaped_form_as_messengers_page_states_it() {
        let secret = AppSecret::new("secret").unwrap();
        let body = "{\"text\":\"\u{e4}\u{f6}\u{e5} \u{1F600}\"}";
        let escaped = "{\"text\":\"\\u00e4\\u00f6\\u00e5 \\ud83d\\ude00\"}";
        let over_escaped = signed_over(b"secret", escaped.as_bytes());
        assert!(secret.verify(Some(over_escaped.as_bytes()), body.as_bytes()).is_ok(), "raw body, escaped signature");
        assert!(secret.verify(Some(over_escaped.as_bytes()), escaped.as_bytes()).is_ok(), "escaped body as sent");
        let over_raw = signed_over(b"secret", body.as_bytes());
        assert!(secret.verify(Some(over_raw.as_bytes()), body.as_bytes()).is_ok(), "raw body, raw signature");
        assert_eq!(secret.verify(Some(over_raw.as_bytes()), &[0xff, 0xfe]), Err(Unproven::Mismatch), "not UTF-8 has no escaped form");
        assert_eq!(AppSecret::new("other").unwrap().verify(Some(over_escaped.as_bytes()), body.as_bytes()), Err(Unproven::Mismatch));
    }
}
