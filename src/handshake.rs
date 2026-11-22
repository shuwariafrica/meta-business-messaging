//! The subscription handshake. Meta calls the callback with
//! `GET ?hub.mode=subscribe&hub.challenge=<challenge>&hub.verify_token=<the app's token>` and takes
//! status 200 with the challenge as the body for a subscription, and anything else as a refusal;
//! every channel does the same. WhatsApp's page calls the challenge "A random string that Meta will
//! generate", and Messenger's and Instagram's "An `int` you must pass back to us": it is answered
//! as the call carries it.

use std::fmt;

/// The verify token the app's webhook settings hold, which a subscription call must carry.
///
/// It prints as `VerifyToken(..)`, so a configuration that derives `Debug` never logs it.
#[derive(Clone)]
pub struct VerifyToken(Box<str>);

/// Why a value cannot be a verify token: it is empty, so a call carrying none would match it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EmptyToken;

impl fmt::Display for EmptyToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the verify token is empty, and a call carrying none would match it")
    }
}

impl std::error::Error for EmptyToken {}

impl fmt::Debug for VerifyToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("VerifyToken(..)")
    }
}

impl VerifyToken {
    /// The token, as the app's webhook settings hold it.
    ///
    /// # Errors
    /// [`EmptyToken`] where `token` is empty.
    pub fn new(token: impl Into<String>) -> Result<Self, EmptyToken> {
        let token = token.into();
        if token.is_empty() { Err(EmptyToken) } else { Ok(Self(token.into_boxed_str())) }
    }

    /// The answer to the subscription call whose query string - the text after `?` - is `query`.
    ///
    /// # Errors
    /// [`Refused`], saying which parameter is missing or undecodable, or that the mode is not
    /// `subscribe`, or that the call's token is not this one. Meta takes any answer but the challenge
    /// as a refusal.
    pub fn answer(&self, query: &str) -> Result<Challenge, Refused> {
        let call = Subscription::parse(query)?;
        self.answer_call(&call)
    }

    /// The answer to a subscription call whose parameters a framework has already decoded.
    ///
    /// # Errors
    /// As [`VerifyToken::answer`], for the mode and the token.
    pub fn answer_call(&self, call: &Subscription) -> Result<Challenge, Refused> {
        if call.mode != "subscribe" {
            return Err(Refused::Mode);
        }
        // The token is a secret. A length that differs is public and ends the comparison; tokens of one
        // length are compared whole, every byte read whatever the first difference.
        let (theirs, ours) = (call.verify_token.as_bytes(), self.0.as_bytes());
        if theirs.len() != ours.len() || theirs.iter().zip(ours).fold(0_u8, |acc, (a, b)| acc | (a ^ b)) != 0 {
            return Err(Refused::Token);
        }
        Ok(Challenge(call.challenge.clone()))
    }
}

/// A subscription call's three parameters, decoded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Subscription {
    /// `hub.mode`.
    pub mode: String,
    /// `hub.challenge`.
    pub challenge: String,
    /// `hub.verify_token`.
    pub verify_token: String,
}

impl Subscription {
    /// The parameters of `query`, each percent-decoded as a form's value is; the last of a
    /// repeated name stands.
    ///
    /// # Errors
    /// [`Refused::Missing`] or [`Refused::Undecodable`], naming the parameter.
    pub fn parse(query: &str) -> Result<Self, Refused> {
        let (mut mode, mut challenge, mut verify_token) = (None, None, None);
        for pair in query.split('&') {
            let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
            let (parameter, slot) = match decoded(name).as_deref() {
                Some("hub.mode") => (Parameter::Mode, &mut mode),
                Some("hub.challenge") => (Parameter::Challenge, &mut challenge),
                Some("hub.verify_token") => (Parameter::VerifyToken, &mut verify_token),
                _ => continue,
            };
            *slot = Some(decoded(value).ok_or(Refused::Undecodable(parameter))?);
        }
        Ok(Self {
            mode: mode.ok_or(Refused::Missing(Parameter::Mode))?,
            challenge: challenge.ok_or(Refused::Missing(Parameter::Challenge))?,
            verify_token: verify_token.ok_or(Refused::Missing(Parameter::VerifyToken))?,
        })
    }
}

/// The answer that completes a subscription: status 200, with the challenge as the body exactly as
/// the call carried it, an empty one included.
///
/// The body is text the caller did not write, so it is sent as `text/plain` and never sniffed as
/// another type: a page that renders it cannot run what it holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Challenge(String);

impl Challenge {
    /// The status to answer with: `200`.
    pub const STATUS: u16 = 200;

    /// The headers to answer with: `content-type: text/plain; charset=utf-8` and
    /// `x-content-type-options: nosniff`.
    pub const HEADERS: [(&'static str, &'static str); 2] = [("content-type", "text/plain; charset=utf-8"), ("x-content-type-options", "nosniff")];

    /// The body to answer with: the challenge.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The body to answer with, owned.
    #[must_use]
    pub fn into_body(self) -> String {
        self.0
    }
}

/// A parameter of the subscription call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Parameter {
    /// `hub.mode`.
    Mode,
    /// `hub.challenge`.
    Challenge,
    /// `hub.verify_token`.
    VerifyToken,
}

/// Why a subscription call is refused. Meta takes any answer but the challenge as a refusal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Refused {
    /// The call does not carry the parameter.
    Missing(Parameter),
    /// The parameter's value has a malformed escape or is not UTF-8.
    Undecodable(Parameter),
    /// `hub.mode` is not `subscribe`.
    Mode,
    /// `hub.verify_token` is not the app's.
    Token,
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = |p: &Parameter| match p {
            Parameter::Mode => "hub.mode",
            Parameter::Challenge => "hub.challenge",
            Parameter::VerifyToken => "hub.verify_token",
        };
        match self {
            Self::Missing(p) => write!(f, "the call carries no {}", name(p)),
            Self::Undecodable(p) => write!(f, "the call's {} does not decode to text", name(p)),
            Self::Mode => f.write_str("the call's hub.mode is not subscribe"),
            Self::Token => f.write_str("the call's hub.verify_token is not the app's"),
        }
    }
}

impl std::error::Error for Refused {}

/// `text` with `+` read as a space and each `%XX` as its byte; none for a malformed escape or bytes
/// that are not UTF-8.
fn decoded(text: &str) -> Option<String> {
    let mut bytes = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();
    while let Some((&first, tail)) = rest.split_first() {
        rest = tail;
        match first {
            b'+' => bytes.push(b' '),
            b'%' => {
                let (hex, tail) = rest.split_first_chunk::<2>()?;
                let digit = |b: u8| char::from(b).to_digit(16).and_then(|d| u8::try_from(d).ok());
                bytes.push(digit(hex[0])? << 4 | digit(hex[1])?);
                rest = tail;
            }
            other => bytes.push(other),
        }
    }
    String::from_utf8(bytes).ok()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic)] // A test asserts; a failed expectation is the finding.
mod tests {
    use super::*;

    // Meta's example, on WhatsApp's page
    // https://developers.facebook.com/documentation/business-messaging/whatsapp/webhooks/create-webhook-endpoint.
    #[test]
    fn the_challenge_is_answered_under_the_apps_token_and_nothing_else() {
        let token = VerifyToken::new("vibecoding").unwrap();
        let answered = token.answer("hub.mode=subscribe&hub.challenge=1158201444&hub.verify_token=vibecoding").unwrap();
        assert_eq!(answered.as_str(), "1158201444");
        assert_eq!(token.answer("hub.mode=subscribe&hub.challenge=1&hub.verify_token=vibecodin"), Err(Refused::Token));
        assert_eq!(token.answer("hub.mode=subscribe&hub.challenge=1&hub.verify_token=vibecoding2"), Err(Refused::Token));
        assert_eq!(token.answer("hub.mode=unsubscribe&hub.challenge=1&hub.verify_token=vibecoding"), Err(Refused::Mode));
        assert_eq!(token.answer("hub.mode=subscribe&hub.verify_token=vibecoding"), Err(Refused::Missing(Parameter::Challenge)));
        assert_eq!(token.answer("hub.mode=subscribe&hub.challenge=1"), Err(Refused::Missing(Parameter::VerifyToken)));
        assert_eq!(token.answer("hub.mode=subscribe&hub.challenge=1&hub.verify_token=%G1"), Err(Refused::Undecodable(Parameter::VerifyToken)));
        assert_eq!(token.answer("hub.mode=subscribe&hub.challenge=%FF&hub.verify_token=vibecoding"), Err(Refused::Undecodable(Parameter::Challenge)));
        assert_eq!(token.answer(""), Err(Refused::Missing(Parameter::Mode)));
        // WhatsApp's page calls the challenge "a random string": it is answered as sent, digits or not, empty or not.
        let odd = token.answer("hub.mode=subscribe&hub.challenge=%3Cb%3Ea1+b%3C%2Fb%3E&hub.verify_token=vibecoding").unwrap();
        assert_eq!(odd.as_str(), "<b>a1 b</b>");
        assert_eq!(token.answer("hub.mode=subscribe&hub.challenge=&hub.verify_token=vibecoding").unwrap().into_body(), "");
        assert_eq!(VerifyToken::new("").map(|_| ()), Err(EmptyToken));
        assert_eq!(format!("{token:?}"), "VerifyToken(..)");
    }

    #[test]
    fn a_framework_decoded_call_is_answered_as_the_query_is() {
        let token = VerifyToken::new("a+b c\u{e4}").unwrap();
        let parsed = Subscription::parse("hub.verify_token=a%2Bb+c%C3%A4&hub.mode=subscribe&other=x&hub.challenge=7").unwrap();
        let decoded = Subscription { mode: "subscribe".into(), challenge: "7".into(), verify_token: "a+b c\u{e4}".into() };
        assert_eq!(parsed, decoded);
        assert_eq!(token.answer_call(&decoded).unwrap().as_str(), "7");
    }
}
