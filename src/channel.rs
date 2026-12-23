//! The three channels as types, and what each refines: the events a body reads into and the ids
//! of its messages. Each channel's module implements [`Channel`] for its marker.

use std::fmt;
use std::hash::{Hash, Hasher};
use std::marker::PhantomData;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::proof::Proven;
use crate::read::Unread;

/// A WhatsApp business number's channel: the WhatsApp Cloud API.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WhatsApp;

/// A Facebook Page's channel: the Messenger Platform.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Messenger;

/// An Instagram professional account's channel, under Instagram Login or through a Page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Instagram;

/// One of Meta's three messaging channels. Its implementations are the crate's own.
pub trait Channel: sealed::Sealed + Copy + fmt::Debug + Send + Sync + 'static {
    /// What a body of this channel reads into.
    type Event: fmt::Debug + Send + Sync;
}

pub(crate) mod sealed {
    use super::{Proven, Unread};

    pub trait Sealed {
        /// The body's events. It takes a [`Proven`], since a caller reaches it through a [`super::Channel`]
        /// bound as well as through [`crate::read()`].
        fn read(body: &Proven<'_>) -> Vec<Result<<Self as super::Channel>::Event, Unread>>
        where
            Self: super::Channel;
    }
}

/// The id a channel gave a message: WhatsApp's `wamid`, a Page's or an Instagram account's `mid`.
/// A redelivered event repeats it, every later status names it, and a reply or a reaction targets
/// it; an id of one channel is never another's.
pub struct MessageId<C>(String, PhantomData<C>);

impl<C> MessageId<C> {
    /// The id as the channel wrote it, such as one kept from an earlier event.
    #[must_use]
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into(), PhantomData)
    }

    /// The id's text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The id's text, owned.
    #[must_use]
    pub fn into_string(self) -> String {
        self.0
    }
}

/// A borrowed id, copied: where a reply or a reaction names a message the caller still holds.
impl<C> From<&MessageId<C>> for MessageId<C> {
    fn from(id: &MessageId<C>) -> Self {
        id.clone()
    }
}

impl<C> Clone for MessageId<C> {
    fn clone(&self) -> Self {
        Self(self.0.clone(), PhantomData)
    }
}

impl<C> PartialEq for MessageId<C> {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl<C> Eq for MessageId<C> {}

impl<C> Hash for MessageId<C> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.hash(state);
    }
}

impl<C> fmt::Debug for MessageId<C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("MessageId").field(&self.0).finish()
    }
}

impl<C> fmt::Display for MessageId<C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl<C> Serialize for MessageId<C> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.0)
    }
}

impl<'de, C> Deserialize<'de> for MessageId<C> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        String::deserialize(d).map(Self::new)
    }
}
