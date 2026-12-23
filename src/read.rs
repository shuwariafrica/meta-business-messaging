//! What every channel's reader shares: the part of a proven body it could not read, kept whole,
//! and the values Meta writes the same way on every channel.

use std::fmt;
use std::time::{Duration, SystemTime};

use serde::Deserialize;
use serde::de::{self, Deserializer};
use serde_json::value::RawValue;

/// A part of a proven body that the crate could not read, kept as Meta wrote it.
///
/// A reader never refuses a proven body. Whatever it cannot read - the body, an entry or one event of
/// a batch - comes back as an `Unread` beside everything it read, so a caller answers Meta 200 and
/// keeps what was unread. A call answered with anything else is sent again for as long as Meta retries
/// it (seven days on WhatsApp, 36 hours on Instagram) and, on a Page or an Instagram account, unsubscribes
/// the app after an hour of such answers, while the same body reads the same way each time.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Unread {
    /// What the part is: the body, one entry of it, or one event of an entry.
    pub scope: Scope,
    /// The id of the asset - business account, Page or Instagram account - the part is of, where the
    /// body states it.
    pub asset: Option<String>,
    /// The part as JSON text, exactly as the body carries it. A body that is not UTF-8 is kept with each
    /// sequence that is not UTF-8 replaced by U+FFFD.
    pub raw: String,
    /// Why it was not read.
    pub fault: Fault,
}

/// What an [`Unread`] part is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Scope {
    /// The whole body.
    Body,
    /// One envelope of a body that is an array of them, as Instagram Login's is.
    Envelope,
    /// One entry of the body: an asset's events.
    Entry,
    /// One change of an entry: a webhook field's value, such as a WhatsApp field's or a Page's feed.
    Change,
    /// One event of an entry.
    Event,
}

/// Why a part was not read.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Fault {
    /// The body is not JSON.
    NotJson,
    /// The body is another channel's: its `object` is this one.
    Object(String),
    /// The part is not of the shape Meta documents for it; the text says where.
    Shape(String),
    /// The part is of a kind this version of the crate does not read: a webhook field, an event or an
    /// attachment Meta added, or one the crate leaves to a later version.
    Kind(String),
}

impl fmt::Display for Unread {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let scope = match self.scope {
            Scope::Body => "the body",
            Scope::Envelope => "an envelope",
            Scope::Entry => "an entry",
            Scope::Change => "a change",
            Scope::Event => "an event",
        };
        match &self.fault {
            Fault::NotJson => write!(f, "{scope} is not JSON"),
            Fault::Object(object) => write!(f, "{scope} is of object {object}, another channel's"),
            Fault::Shape(detail) => write!(f, "{scope} is not of Meta's documented shape: {detail}"),
            Fault::Kind(kind) => write!(f, "{scope} is a {kind}, which this version does not read"),
        }
    }
}

impl std::error::Error for Unread {}

impl Unread {
    pub(crate) fn new(scope: Scope, asset: Option<&str>, raw: &RawValue, fault: Fault) -> Self {
        Self { scope, asset: asset.map(str::to_owned), raw: raw.get().to_owned(), fault }
    }

    pub(crate) fn body(body: &[u8], fault: Fault) -> Self {
        Self { scope: Scope::Body, asset: None, raw: String::from_utf8_lossy(body).into_owned(), fault }
    }
}

/// The instant Meta states for an event: Unix seconds written as text on WhatsApp, Unix milliseconds
/// as a number on Messenger and Instagram, held here to the millisecond.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Timestamp(u64);

/// The latest instant a [`Timestamp`] holds, the last millisecond of the year 9999, so that every
/// platform's [`SystemTime`] holds each one.
const LATEST: u64 = 253_402_300_799_999;

impl Timestamp {
    /// The instant `millis` milliseconds after the Unix epoch; none past the year 9999.
    #[must_use]
    pub const fn from_unix_millis(millis: u64) -> Option<Self> {
        if millis <= LATEST { Some(Self(millis)) } else { None }
    }

    /// Milliseconds since the Unix epoch.
    #[must_use]
    pub const fn unix_millis(self) -> u64 {
        self.0
    }

    /// Whole seconds since the Unix epoch.
    #[must_use]
    pub const fn unix_seconds(self) -> u64 {
        self.0 / 1000
    }
}

impl From<Timestamp> for SystemTime {
    fn from(t: Timestamp) -> Self {
        SystemTime::UNIX_EPOCH + Duration::from_millis(t.0)
    }
}

impl<'de> Deserialize<'de> for Timestamp {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let millis = u64::deserialize(d)?;
        Self::from_unix_millis(millis).ok_or_else(|| de::Error::custom("a timestamp past the year 9999"))
    }
}

/// WhatsApp's form: Unix seconds written as text.
pub(crate) fn seconds_as_text<'de, D: Deserializer<'de>>(d: D) -> Result<Timestamp, D::Error> {
    let text = <std::borrow::Cow<'de, str>>::deserialize(d)?;
    let seconds: u64 = text.parse().map_err(|_| de::Error::custom("a timestamp that is not Unix seconds"))?;
    seconds.checked_mul(1000).and_then(Timestamp::from_unix_millis).ok_or_else(|| de::Error::custom("a timestamp past the year 9999"))
}

/// WhatsApp's `user_preferences` form: Unix seconds as a number, none where they are none an instant holds.
pub(crate) fn seconds_or_none<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Timestamp>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Wire {
        Seconds(u64),
        Other(de::IgnoredAny),
    }
    Ok(match Wire::deserialize(d)? {
        Wire::Seconds(seconds) => seconds.checked_mul(1000).and_then(Timestamp::from_unix_millis),
        Wire::Other(_) => None,
    })
}

/// Unix seconds as a number.
pub(crate) fn seconds_as_number<'de, D: Deserializer<'de>>(d: D) -> Result<Timestamp, D::Error> {
    let seconds = u64::deserialize(d)?;
    seconds.checked_mul(1000).and_then(Timestamp::from_unix_millis).ok_or_else(|| de::Error::custom("a timestamp past the year 9999"))
}

/// Unix milliseconds as a number: a Page's watermark.
pub(crate) fn millis<'de, D: Deserializer<'de>>(d: D) -> Result<Timestamp, D::Error> {
    let millis = u64::deserialize(d)?;
    Timestamp::from_unix_millis(millis).ok_or_else(|| de::Error::custom("a timestamp past the year 9999"))
}

/// A decimal number exactly as Meta wrote it, such as a price, which a binary float would not hold.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Decimal(String);

impl Decimal {
    /// The number's text, as the body carries it.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Decimal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for Decimal {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let raw = Box::<RawValue>::deserialize(d)?;
        let text = raw.get();
        if serde_json::from_str::<serde_json::Number>(text).is_ok() {
            Ok(Self(text.to_owned()))
        } else {
            Err(de::Error::custom("a value that is not a number"))
        }
    }
}

/// An id Meta writes as a number on some events and as text on others, read as its text.
pub(crate) fn id_text<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Either {
        Text(String),
        Number(u64),
    }
    Ok(match Either::deserialize(d)? {
        Either::Text(text) => text,
        Either::Number(n) => n.to_string(),
    })
}

/// An object's members by key, each key as the body writes it or, where it writes an escape, unescaped.
pub(crate) type Members<'a> = std::collections::BTreeMap<std::borrow::Cow<'a, str>, &'a RawValue>;

/// The members of the JSON object `text`. A member named twice is a fault of the part, the same fault a
/// field named twice is, so no member is read two ways.
pub(crate) fn members(text: &str) -> Result<Members<'_>, Fault> {
    struct All<'a>(Members<'a>);
    struct Key<'a>(std::borrow::Cow<'a, str>);
    impl<'de> Deserialize<'de> for Key<'de> {
        fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
            struct Visit;
            impl<'de> de::Visitor<'de> for Visit {
                type Value = Key<'de>;
                fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    f.write_str("a member's name")
                }
                fn visit_borrowed_str<E: de::Error>(self, v: &'de str) -> Result<Key<'de>, E> {
                    Ok(Key(std::borrow::Cow::Borrowed(v)))
                }
                fn visit_str<E: de::Error>(self, v: &str) -> Result<Key<'de>, E> {
                    Ok(Key(std::borrow::Cow::Owned(v.to_owned())))
                }
            }
            d.deserialize_str(Visit)
        }
    }
    impl<'de> Deserialize<'de> for All<'de> {
        fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
            struct Visit;
            impl<'de> de::Visitor<'de> for Visit {
                type Value = All<'de>;
                fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    f.write_str("an object")
                }
                fn visit_map<A: de::MapAccess<'de>>(self, mut map: A) -> Result<All<'de>, A::Error> {
                    let mut all = Members::new();
                    while let Some(Key(key)) = map.next_key()? {
                        let value: &'de RawValue = map.next_value()?;
                        if all.contains_key(&key) {
                            return Err(de::Error::custom(format_args!("duplicate field `{key}`")));
                        }
                        all.insert(key, value);
                    }
                    Ok(All(all))
                }
            }
            d.deserialize_map(Visit)
        }
    }
    serde_json::from_str::<All<'_>>(text).map(|all| all.0).map_err(|e| Fault::Shape(e.to_string()))
}

/// A fault where more than one of `kinds` names the part's kind: an event is of one kind, and a part
/// naming two is read as neither.
pub(crate) fn one_kind(members: &Members<'_>, kinds: &[&str]) -> Result<(), Fault> {
    let named: Vec<&str> = kinds.iter().copied().filter(|k| members.contains_key(*k)).collect();
    if named.len() > 1 { Err(Fault::Shape(format!("a part naming {} kinds: `{}`", named.len(), named.join("`, `")))) } else { Ok(()) }
}
