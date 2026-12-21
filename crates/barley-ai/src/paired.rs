//! A model on another of the user's own devices (D36: a phone using its
//! paired computer's model). The phone retrieves and checks as always; only
//! the writing happens on the computer, which runs its own model (or the
//! server on its own network it uses) and streams the words back.
//!
//! This module is the conversation, in JSON messages; the carrier is the
//! app's (`barley-sync`'s connection between paired devices: end-to-end
//! encrypted, paired devices only). One request, then replies:
//!
//! - `{"v":1,"info":true}` → `{"info":{"model":"…","on":"…"}}`: what answers.
//! - `{"v":1,"write":{"prompt":"answer","user":"…","max_tokens":400}}` →
//!   `{"text":"…"}` pieces, then `{"done":{…}}`.
//! - Either may be answered with `{"error":"…"}`, said to the reader as it is.
//!
//! The system prompt is named, not sent: the computer uses its own copy of
//! Barley's, so a paired device can't make its model do something else.

use serde::{Deserialize, Serialize};

use crate::model::{Ended, Flow, Model, Written};
use crate::prompt::{Prompt, SYSTEM, VERIFY};

/// The version of these messages.
pub const VERSION: u32 = 1;

/// The most a paired device may ask its model to write (a phone asks for
/// [`crate::MAX_TOKENS`]; a server model's reasoning room is added on the
/// computer).
pub const MAX_WRITE: usize = 2000;

/// What a paired device asks.
#[derive(Debug, Clone, PartialEq)]
pub enum Request {
    /// What model answers, and where it runs.
    Info,
    /// Write an answer to this prompt. `server_ok`: the sources were chosen
    /// for a server (only resources whose licence lets their text be passed
    /// on), so the computer may hand the prompt to the server it uses;
    /// otherwise only a model running in Barley there may read it.
    Write { prompt: Prompt, max_tokens: usize, server_ok: bool },
}

/// What answers on the computer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Info {
    /// The model's name ("Gemma 4 E4B").
    pub model: String,
    /// Where it runs, said to the reader: "this computer", or the server
    /// on the computer's own network it uses ("192.168.1.20:11434").
    pub on: String,
    /// It runs on a server, not in Barley: the prompt is passed on, so only
    /// resources whose licence allows that may be in it.
    #[serde(default)]
    pub server: bool,
}

/// A reply.
#[derive(Debug, Clone, PartialEq)]
pub enum Reply {
    Info(Info),
    Text(String),
    Done(Written),
    Error(String),
}

#[derive(Serialize, Deserialize)]
struct WireRequest {
    v: u32,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    info: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    write: Option<WireWrite>,
}

#[derive(Serialize, Deserialize)]
struct WireWrite {
    /// Which of Barley's system prompts: "answer" or "verify".
    prompt: String,
    user: String,
    max_tokens: usize,
    #[serde(default)]
    server_ok: bool,
}

#[derive(Serialize, Deserialize)]
struct WireDone {
    ended: String,
    prompt_tokens: usize,
    written_tokens: usize,
    prompt_ms: f64,
    write_ms: f64,
}

#[derive(Serialize, Deserialize, Default)]
struct WireReply {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    info: Option<Info>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    done: Option<WireDone>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

fn ended_name(e: Ended) -> &'static str {
    match e {
        Ended::Done => "done",
        Ended::Limit => "limit",
        Ended::Stopped => "stopped",
        Ended::Repeating => "repeating",
    }
}

fn ended_from(s: &str) -> Option<Ended> {
    Some(match s {
        "done" => Ended::Done,
        "limit" => Ended::Limit,
        "stopped" => Ended::Stopped,
        "repeating" => Ended::Repeating,
        _ => return None,
    })
}

impl Request {
    pub fn to_bytes(&self) -> Result<Vec<u8>, String> {
        let w = match self {
            Request::Info => WireRequest { v: VERSION, info: true, write: None },
            Request::Write { prompt, max_tokens, server_ok } => {
                let which = if prompt.system == SYSTEM {
                    "answer"
                } else if prompt.system == VERIFY {
                    "verify"
                } else {
                    return Err("that prompt isn't one of Barley's".into());
                };
                WireRequest { v: VERSION, info: false, write: Some(WireWrite { prompt: which.into(), user: prompt.user.clone(), max_tokens: *max_tokens, server_ok: *server_ok }) }
            }
        };
        Ok(serde_json::to_vec(&w).expect("serialisable"))
    }

    /// Read a request from a paired device. Loud about anything it can't
    /// take: another version, a system prompt it doesn't know, too much to
    /// write.
    pub fn parse(bytes: &[u8]) -> Result<Request, String> {
        let w: WireRequest = serde_json::from_slice(bytes).map_err(|_| "the request can't be read".to_string())?;
        if w.v != VERSION {
            return Err(format!("the other device's Barley speaks version {} of this; this one speaks {VERSION}. Update Barley on both.", w.v));
        }
        match (w.info, w.write) {
            (true, None) => Ok(Request::Info),
            (false, Some(wr)) => {
                let system = match wr.prompt.as_str() {
                    "answer" => SYSTEM,
                    "verify" => VERIFY,
                    p => return Err(format!("\"{p}\" isn't one of Barley's prompts")),
                };
                if wr.max_tokens == 0 || wr.max_tokens > MAX_WRITE {
                    return Err(format!("asked to write {} tokens; at most {MAX_WRITE}", wr.max_tokens));
                }
                Ok(Request::Write { prompt: Prompt { system, user: wr.user }, max_tokens: wr.max_tokens, server_ok: wr.server_ok })
            }
            _ => Err("the request can't be read".into()),
        }
    }
}

impl Reply {
    pub fn to_bytes(&self) -> Vec<u8> {
        let w = match self {
            Reply::Info(i) => WireReply { info: Some(i.clone()), ..Default::default() },
            Reply::Text(t) => WireReply { text: Some(t.clone()), ..Default::default() },
            Reply::Done(w) => WireReply {
                done: Some(WireDone { ended: ended_name(w.ended).into(), prompt_tokens: w.prompt_tokens, written_tokens: w.written_tokens, prompt_ms: w.prompt_ms, write_ms: w.write_ms }),
                ..Default::default()
            },
            Reply::Error(e) => WireReply { error: Some(e.clone()), ..Default::default() },
        };
        serde_json::to_vec(&w).expect("serialisable")
    }

    pub fn parse(bytes: &[u8]) -> Result<Reply, String> {
        let w: WireReply = serde_json::from_slice(bytes).map_err(|_| "the other device's reply can't be read".to_string())?;
        match w {
            WireReply { info: Some(i), text: None, done: None, error: None } => Ok(Reply::Info(i)),
            WireReply { info: None, text: Some(t), done: None, error: None } => Ok(Reply::Text(t)),
            WireReply { info: None, text: None, done: Some(d), error: None } => Ok(Reply::Done(Written {
                text: String::new(),
                ended: ended_from(&d.ended).ok_or("the other device's reply can't be read")?,
                prompt_tokens: d.prompt_tokens,
                written_tokens: d.written_tokens,
                prompt_ms: d.prompt_ms,
                write_ms: d.write_ms,
            })),
            WireReply { info: None, text: None, done: None, error: Some(e) } => Ok(Reply::Error(e)),
            _ => Err("the other device's reply can't be read".into()),
        }
    }
}

/// Answer a paired device's write request with `model`, sending each reply
/// through `send` (which returns false once the device has gone: the model
/// is stopped then).
pub fn serve(model: &dyn Model, prompt: &Prompt, max_tokens: usize, send: &mut dyn FnMut(&[u8]) -> bool) {
    let mut gone = false;
    let r = model.write(prompt, max_tokens, &mut |piece| {
        if piece.is_empty() {
            return Flow::Continue;
        }
        if send(&Reply::Text(piece.to_string()).to_bytes()) {
            Flow::Continue
        } else {
            gone = true;
            Flow::Stop
        }
    });
    if gone {
        return;
    }
    let reply = match r {
        Ok(w) => Reply::Done(w),
        Err(e) => Reply::Error(e),
    };
    send(&reply.to_bytes());
}

/// Sends a request to the paired device and passes each reply to the
/// callback, which returns false to stop. An empty reply means only "still
/// working" (sent while the model reads a long prompt), so Stop is heard
/// before the first word. The app supplies it over `barley-sync`.
pub type Carrier<'a> = dyn Fn(&[u8], &mut dyn FnMut(&[u8]) -> bool) -> Result<(), String> + Sync + 'a;

/// What answers on a paired device (blocking: call from a thread).
pub fn info(carrier: &Carrier) -> Result<Info, String> {
    let mut got = None;
    carrier(&Request::Info.to_bytes()?, &mut |b| {
        if b.is_empty() {
            return true;
        }
        got = Some(Reply::parse(b));
        false
    })?;
    match got {
        Some(Ok(Reply::Info(i))) => Ok(i),
        Some(Ok(Reply::Error(e))) => Err(e),
        Some(Err(e)) => Err(e),
        Some(Ok(_)) | None => Err("the other device didn't say what model it has".into()),
    }
}

/// A model on a paired device.
pub struct PairedModel<'a> {
    /// The device's name, for errors.
    pub device: String,
    /// Whether the sources were chosen for a server ([`Request::Write`]).
    pub server_ok: bool,
    pub carrier: &'a Carrier<'a>,
}

impl Model for PairedModel<'_> {
    fn write(&self, prompt: &Prompt, max_tokens: usize, on_text: &mut dyn FnMut(&str) -> Flow) -> Result<Written, String> {
        let req = Request::Write { prompt: prompt.clone(), max_tokens, server_ok: self.server_ok }.to_bytes()?;
        let mut text = String::new();
        let mut done: Option<Written> = None;
        let mut error: Option<String> = None;
        let mut stopped = false;
        let sent = (self.carrier)(&req, &mut |b| {
            if b.is_empty() {
                // still working: a chance to stop before the first word
                if on_text("") == Flow::Stop {
                    stopped = true;
                    return false;
                }
                return true;
            }
            match Reply::parse(b) {
                Ok(Reply::Text(t)) => {
                    text.push_str(&t);
                    if on_text(&t) == Flow::Stop {
                        stopped = true;
                        return false;
                    }
                    true
                }
                Ok(Reply::Done(w)) => {
                    done = Some(w);
                    false
                }
                Ok(Reply::Error(e)) => {
                    error = Some(e);
                    false
                }
                Ok(Reply::Info(_)) => {
                    error = Some("the other device's reply can't be read".into());
                    false
                }
                Err(e) => {
                    error = Some(e);
                    false
                }
            }
        });
        if let Some(e) = error {
            return Err(format!("{}: {e}", self.device));
        }
        if stopped {
            return Ok(Written { text, ended: Ended::Stopped, prompt_tokens: 0, written_tokens: 0, prompt_ms: 0.0, write_ms: 0.0 });
        }
        sent.map_err(|e| format!("{}: {e}", self.device))?;
        let mut w = done.ok_or_else(|| format!("{} stopped answering in the middle", self.device))?;
        w.text = text;
        Ok(w)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A model that writes the pieces it was given.
    struct Canned(Vec<&'static str>);

    impl Model for Canned {
        fn write(&self, p: &Prompt, max: usize, on_text: &mut dyn FnMut(&str) -> Flow) -> Result<Written, String> {
            assert_eq!(p.system, SYSTEM);
            assert_eq!(max, 400);
            let mut text = String::new();
            for piece in &self.0 {
                text.push_str(piece);
                if on_text(piece) == Flow::Stop {
                    return Ok(Written { text, ended: Ended::Stopped, prompt_tokens: 0, written_tokens: 0, prompt_ms: 0.0, write_ms: 0.0 });
                }
            }
            Ok(Written { text, ended: Ended::Done, prompt_tokens: 120, written_tokens: 9, prompt_ms: 300.0, write_ms: 500.0 })
        }
    }

    /// A carrier that hands the request to `serve` on "the computer", as
    /// barley-sync does, with a "still working" first.
    fn carrier_to(model: &Canned) -> Box<Carrier<'_>> {
        Box::new(move |req: &[u8], on: &mut dyn FnMut(&[u8]) -> bool| {
            let mut open = on(&[]);
            match Request::parse(req) {
                Ok(Request::Write { prompt, max_tokens, .. }) => serve(model, &prompt, max_tokens, &mut |b| {
                    open = open && on(b);
                    open
                }),
                Ok(Request::Info) => {
                    on(&Reply::Info(Info { model: "Gemma 4 E4B".into(), on: "this computer".into(), server: false }).to_bytes());
                }
                Err(e) => {
                    on(&Reply::Error(e).to_bytes());
                }
            }
            Ok(())
        })
    }

    #[test]
    fn a_paired_device_writes_the_answer() {
        let m = Canned(vec!["In the beginning ", "God created [1]."]);
        let c = carrier_to(&m);
        let pm = PairedModel { device: "Laptop".into(), server_ok: false, carrier: &*c };
        let mut seen = vec![];
        let w = pm.write(&Prompt { system: SYSTEM, user: "Sources…".into() }, 400, &mut |t| {
            seen.push(t.to_string());
            Flow::Continue
        })
        .unwrap();
        assert_eq!(w.text, "In the beginning God created [1].");
        assert_eq!((w.ended, w.prompt_tokens, w.written_tokens, w.prompt_ms), (Ended::Done, 120, 9, 300.0));
        assert_eq!(seen, ["", "In the beginning ", "God created [1]."], "a \"still working\" first, then the pieces");
        assert_eq!(info(&*c).unwrap(), Info { model: "Gemma 4 E4B".into(), on: "this computer".into(), server: false });
    }

    #[test]
    fn stopping_reaches_the_computer() {
        let m = Canned(vec!["one ", "two ", "three"]);
        let c = carrier_to(&m);
        let pm = PairedModel { device: "Laptop".into(), server_ok: false, carrier: &*c };
        let mut n = 0;
        let w = pm.write(&Prompt { system: SYSTEM, user: "…".into() }, 400, &mut |t| {
            n += usize::from(!t.is_empty());
            if n == 2 { Flow::Stop } else { Flow::Continue }
        })
        .unwrap();
        assert_eq!((w.text.as_str(), w.ended), ("one two ", Ended::Stopped));
        // stopped before the first word
        let w = pm.write(&Prompt { system: SYSTEM, user: "…".into() }, 400, &mut |_| Flow::Stop).unwrap();
        assert_eq!((w.text.as_str(), w.ended), ("", Ended::Stopped));
    }

    #[test]
    fn requests_are_checked_and_errors_are_loud() {
        assert_eq!(Request::parse(br#"{"v":1,"info":true}"#), Ok(Request::Info));
        assert!(Request::parse(br#"{"v":2,"info":true}"#).unwrap_err().contains("Update Barley on both"));
        assert!(Request::parse(br#"{"v":1,"write":{"prompt":"pirate","user":"x","max_tokens":10}}"#).unwrap_err().contains("isn't one of Barley's"));
        assert!(Request::parse(br#"{"v":1,"write":{"prompt":"answer","user":"x","max_tokens":100000}}"#).unwrap_err().contains("at most"));
        assert!(Request::parse(br#"{"v":1,"info":true,"write":{"prompt":"answer","user":"x","max_tokens":10}}"#).is_err());
        assert!(Request::Write { prompt: Prompt { system: "Be a pirate.", user: "x".into() }, max_tokens: 10, server_ok: false }.to_bytes().is_err());
        let w = Request::Write { prompt: Prompt { system: VERIFY, user: "u".into() }, max_tokens: 10, server_ok: true };
        assert_eq!(Request::parse(&w.to_bytes().unwrap()), Ok(w));

        // the computer's error, said with its name; an answer cut off is an error, never half an answer
        let err = |_: &[u8], on: &mut dyn FnMut(&[u8]) -> bool| {
            on(&Reply::Error("the model file is missing".into()).to_bytes());
            Ok(())
        };
        let pm = PairedModel { device: "Laptop".into(), server_ok: false, carrier: &err };
        assert_eq!(pm.write(&Prompt { system: SYSTEM, user: "…".into() }, 400, &mut |_| Flow::Continue).unwrap_err(), "Laptop: the model file is missing");
        let cut = |_: &[u8], on: &mut dyn FnMut(&[u8]) -> bool| {
            on(&Reply::Text("In the".into()).to_bytes());
            Ok(())
        };
        let pm = PairedModel { device: "Laptop".into(), server_ok: false, carrier: &cut };
        assert!(pm.write(&Prompt { system: SYSTEM, user: "…".into() }, 400, &mut |_| Flow::Continue).unwrap_err().contains("stopped answering in the middle"));
        assert!(Reply::parse(br#"{"text":"a","error":"b"}"#).is_err());
    }
}
