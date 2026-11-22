//! Meta's Graph API answers, which every channel's sends share: a refusal with its codes, and what
//! a code means.
#![expect(dead_code, reason = "the sends that use these come with the next commit")]

use std::fmt;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

/// How an answer to a send or a lookup is other than its acceptance.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Answered {
    /// Meta refused the request, and said why.
    Refused(GraphError),
    /// The answer is neither an acceptance nor a refusal, such as a proxy's page: Meta may or may
    /// not hold the request. The text says what was read.
    Unreadable(String),
}

impl fmt::Display for Answered {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Refused(error) => write!(f, "Meta refused the request: {} (code {})", error.message, error.code),
            Self::Unreadable(detail) => write!(f, "the answer is neither an acceptance nor a refusal: {detail}"),
        }
    }
}

impl std::error::Error for Answered {}

/// The Graph API's refusal: `{"error": {...}}`, on every channel.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[non_exhaustive]
pub struct GraphError {
    /// Meta's message.
    pub message: String,
    /// Meta's code.
    pub code: i64,
    /// Meta's subcode, where it gave one.
    #[serde(rename = "error_subcode")]
    pub subcode: Option<i64>,
    /// Meta's type for the error, such as `OAuthException`.
    #[serde(rename = "type")]
    pub kind: Option<String>,
    /// The trace id Meta's support asks for.
    pub fbtrace_id: Option<String>,
}

impl GraphError {
    /// What the code and subcode mean, where Meta's codes say it.
    #[must_use]
    pub const fn reason(&self) -> Reason {
        reason(self.code, self.subcode)
    }
}

/// What a refused send or a failed status means, where Meta's code says it. The numbers are Meta's
/// ([WhatsApp's](https://developers.facebook.com/documentation/business-messaging/whatsapp/support/error-codes),
/// [Messenger's and Instagram's](https://developers.facebook.com/documentation/business-messaging/messenger-platform/error-codes)), and a code
/// Meta has since given another meaning reads as that meaning: Messenger's `1545041` is a person not
/// available, and its closed window is `10` with `2534022` or `2018278`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Reason {
    /// The person's window had closed: WhatsApp's `131047`; Messenger's and Instagram's `10` with
    /// `2534022` or `2018278`.
    WindowClosed,
    /// The person cannot be reached: Messenger's `551`, and `1545041` alone or under `200` or `551`.
    Unavailable,
    /// The person stopped the business's marketing messages: WhatsApp's `131050`.
    Stopped,
    /// The access token is no longer accepted: `190`.
    TokenRefused,
    /// The recipient's identity changed since the hash the send named: WhatsApp's `137000`. Her number can no
    /// longer be trusted until her identity is verified again by other means.
    IdentityChanged,
    /// Any other code.
    Other,
}

/// The [`Reason`] of Meta's `code`, with its `subcode` where it gave one.
#[must_use]
pub const fn reason(code: i64, subcode: Option<i64>) -> Reason {
    match (code, subcode) {
        (131_047, _) | (10, Some(2_534_022 | 2_018_278)) => Reason::WindowClosed,
        (1_545_041, _) | (200 | 551, Some(1_545_041)) | (551, None) => Reason::Unavailable,
        (131_050, _) => Reason::Stopped,
        (190, _) => Reason::TokenRefused,
        (137_000, _) => Reason::IdentityChanged,
        _ => Reason::Other,
    }
}

/// `answer` read as `T`, or as Meta's refusal.
pub(crate) fn answered<T: DeserializeOwned>(answer: &[u8]) -> Result<T, Answered> {
    #[derive(Deserialize)]
    struct Refusal {
        error: GraphError,
    }
    match serde_json::from_slice::<Refusal>(answer) {
        Ok(refusal) => Err(Answered::Refused(refusal.error)),
        Err(_) => serde_json::from_slice(answer).map_err(|e| Answered::Unreadable(e.to_string())),
    }
}

/// A send body read back, from any deserializer that describes its input, a caller's own tagged or untagged
/// enum included: refused where writing it back would drop a
/// member it carries, so a body whose parts contradict (a text carrying an image, a source named by both
/// an id and a link) is never taken as one of its parts. `read` builds the value from the body's JSON.
pub(crate) fn read_back<'de, T, D>(d: D, read: impl FnOnce(serde_json::Value) -> Result<T, serde_json::Error>) -> Result<T, D::Error>
where
    T: Serialize,
    D: serde::Deserializer<'de>,
{
    use serde::de::Error as _;
    let carried = d.deserialize_any(Strict)?;
    let built = read(carried.clone()).map_err(D::Error::custom)?;
    let written = serde_json::to_value(&built).map_err(D::Error::custom)?;
    match dropped("", &carried, &written) {
        Some(path) => Err(D::Error::custom(format!("the body carries `{path}`, which a read of its type would drop"))),
        None => Ok(built),
    }
}

/// A body's JSON, refusing a member named twice: `serde_json::Value` keeps the last of two, which would
/// drop the first without a member of the written body to show it.
struct Strict;

impl<'de> serde::de::Visitor<'de> for Strict {
    type Value = serde_json::Value;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a JSON value")
    }
    fn visit_bool<E>(self, v: bool) -> Result<Self::Value, E> {
        Ok(v.into())
    }
    fn visit_i64<E>(self, v: i64) -> Result<Self::Value, E> {
        Ok(v.into())
    }
    fn visit_u64<E>(self, v: u64) -> Result<Self::Value, E> {
        Ok(v.into())
    }
    fn visit_f64<E>(self, v: f64) -> Result<Self::Value, E> {
        Ok(serde_json::Number::from_f64(v).map_or(serde_json::Value::Null, serde_json::Value::Number))
    }
    fn visit_str<E>(self, v: &str) -> Result<Self::Value, E> {
        Ok(v.into())
    }
    fn visit_string<E>(self, v: String) -> Result<Self::Value, E> {
        Ok(v.into())
    }
    fn visit_unit<E>(self) -> Result<Self::Value, E> {
        Ok(serde_json::Value::Null)
    }
    fn visit_none<E>(self) -> Result<Self::Value, E> {
        Ok(serde_json::Value::Null)
    }
    fn visit_some<D: serde::Deserializer<'de>>(self, d: D) -> Result<Self::Value, D::Error> {
        d.deserialize_any(Strict)
    }
    fn visit_seq<A: serde::de::SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
        let mut all = Vec::new();
        while let Some(v) = seq.next_element_seed(Strict)? {
            all.push(v);
        }
        Ok(all.into())
    }
    fn visit_map<A: serde::de::MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        use serde::de::Error as _;
        let mut all = serde_json::Map::new();
        while let Some(key) = map.next_key::<String>()? {
            let value = map.next_value_seed(Strict)?;
            if all.contains_key(&key) {
                return Err(A::Error::custom(format_args!("the body names `{key}` twice")));
            }
            all.insert(key, value);
        }
        Ok(all.into())
    }
}

impl<'de> serde::de::DeserializeSeed<'de> for Strict {
    type Value = serde_json::Value;

    fn deserialize<D: serde::Deserializer<'de>>(self, d: D) -> Result<Self::Value, D::Error> {
        d.deserialize_any(self)
    }
}

/// The members the crate's writers leave out at their default, each by the member it sits in and the JSON
/// type of its default: a body that carries one at that default, as Meta's own pages do (`"preview_url":
/// false` in a text), carries nothing a read drops. A member elsewhere, at another type, or at another
/// value is still a dropped member. An element of an array sits in the member that holds the array.
const OMITTED_AT_DEFAULT: [(&str, &str, Default); 9] = [
    ("text", "preview_url", Default::False),
    ("payload", "is_reusable", Default::False),
    ("template", "components", Default::Empty),
    ("message", "quick_replies", Default::Empty),
    ("elements", "buttons", Default::Empty),
    ("contacts", "phones", Default::Empty),
    ("contacts", "emails", Default::Empty),
    ("contacts", "urls", Default::Empty),
    ("contacts", "addresses", Default::Empty),
];

/// A writer's default, as JSON.
#[derive(Clone, Copy)]
enum Default {
    False,
    Empty,
}

/// Whether `value` is the default the writers leave `key` out at, inside the member `within`.
fn default_of(within: &str, key: &str, value: &serde_json::Value) -> bool {
    OMITTED_AT_DEFAULT.iter().any(|(parent, name, default)| {
        *parent == within
            && *name == key
            && match default {
                Default::False => value == &serde_json::Value::Bool(false),
                Default::Empty => value.as_array().is_some_and(Vec::is_empty),
            }
    })
}

/// The first member `carried` holds that `written` does not, by its path, inside the member `within` (empty
/// for the body). A `null` is no member, nor is a member at the default its writer omits; a scalar written
/// in another form (a number Meta's page writes as text) is the same member.
fn dropped(within: &str, carried: &serde_json::Value, written: &serde_json::Value) -> Option<String> {
    use serde_json::Value;
    match (carried, written) {
        (Value::Object(carried), Value::Object(written)) => carried.iter().filter(|(_, v)| !v.is_null()).find_map(|(key, v)| match written.get(key) {
            None if default_of(within, key, v) => None,
            None => Some(key.clone()),
            Some(w) => dropped(key, v, w).map(|inner| format!("{key}.{inner}")),
        }),
        (Value::Array(carried), Value::Array(written)) if carried.len() == written.len() => {
            carried.iter().zip(written).enumerate().find_map(|(i, (c, w))| dropped(within, c, w).map(|inner| format!("{i}.{inner}")))
        }
        (Value::Array(carried), Value::Array(_)) => Some(format!("{}", carried.len())),
        (Value::Object(_) | Value::Array(_), _) => Some(String::new()),
        _ => None,
    }
}

/// `value` as JSON. The crate's send bodies hold strings, numbers and maps with string keys alone,
/// so writing one cannot fail.
pub(crate) fn to_json<T: Serialize>(value: &T) -> Vec<u8> {
    match serde_json::to_vec(value) {
        Ok(json) => json,
        Err(e) => unreachable!("a send body is always JSON: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Each code as Meta's pages name it today, and one Meta gave another meaning: Messenger's 1545041 once read
    // "Messaging window closed".
    #[test]
    fn a_code_reads_as_metas_current_pages_name_it() {
        assert_eq!(reason(131_047, None), Reason::WindowClosed);
        assert_eq!(reason(10, Some(2_534_022)), Reason::WindowClosed);
        assert_eq!(reason(10, Some(2_018_278)), Reason::WindowClosed);
        assert_eq!(reason(10, Some(2_018_065)), Reason::Other, "a window news messaging alone opens");
        assert_eq!(reason(10, None), Reason::Other);
        assert_eq!(reason(1_545_041, None), Reason::Unavailable);
        assert_eq!(reason(200, Some(1_545_041)), Reason::Unavailable);
        assert_eq!(reason(551, Some(1_545_041)), Reason::Unavailable);
        assert_eq!(reason(551, None), Reason::Unavailable);
        assert_eq!(reason(200, None), Reason::Other);
        assert_eq!(reason(131_050, None), Reason::Stopped);
        assert_eq!(reason(190, None), Reason::TokenRefused);
        assert_eq!(reason(137_000, None), Reason::IdentityChanged);
        assert_eq!(reason(131_049, None), Reason::Other);
    }
}
