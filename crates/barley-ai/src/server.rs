//! A model on a server the user chose (their own computer running
//! llama.cpp's `llama-server`, Ollama, LM Studio, LocalAI or vLLM, or a
//! service), spoken to in the OpenAI-style chat API that all of them
//! offer: `POST {address}/chat/completions`, the reply streamed as
//! server-sent events. Only the protocol is here (no network): the request
//! body, reading the stream, the list of models. The app sends it.
//!
//! Barley still chooses the sources and checks the answer: the server only
//! writes. What leaves the device is the prompt, the question and the
//! sources' text, and only from resources whose licence allows it
//! ([`crate::refused`]).

use serde_json::{Value, json};

use crate::{Ended, Flow, Model, Prompt, Written};

/// The chat request: the instructions and the message, the model's name
/// on that server, greedy (temperature 0, like the local engine), streamed
/// with the token counts at the end where the server gives them. With
/// `no_thinking`, it asks the chat template to leave the model's thinking
/// out (`chat_template_kwargs`, read by llama.cpp's server, vLLM, SGLang
/// and LM Studio): without it Gemma 4 and Qwen3.5 write their reasoning
/// into the answer. Strict services refuse fields they don't know; then
/// it is sent without.
pub fn chat_request(prompt: &Prompt, model: &str, max_tokens: usize, no_thinking: bool) -> Vec<u8> {
    let mut v = json!({
        "model": model,
        "messages": [
            { "role": "system", "content": prompt.system },
            { "role": "user", "content": prompt.user },
        ],
        "max_tokens": max_tokens,
        "temperature": 0,
        "stream": true,
        "stream_options": { "include_usage": true },
    });
    if no_thinking {
        v["chat_template_kwargs"] = json!({ "enable_thinking": false });
    }
    v.to_string().into_bytes()
}

/// `{address}/chat/completions` and `{address}/models`, from an address
/// such as `http://192.168.1.20:8080/v1` (a trailing slash or a full
/// `/chat/completions` address are accepted too).
pub fn endpoint(address: &str, what: &str) -> String {
    let a = address.trim().trim_end_matches('/');
    let a = a.strip_suffix("/chat/completions").unwrap_or(a);
    format!("{a}/{what}")
}

/// What a piece of the stream said.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    Text(String),
    /// Why the model stopped (`length`: it reached `max_tokens`).
    Finished(Ended),
    /// Tokens read and written, from the last event.
    Usage { prompt: usize, written: usize },
    /// The server's error, sent inside the stream.
    Error(String),
    /// The stream's end (`data: [DONE]`).
    Done,
}

/// Reads server-sent events as they arrive, in pieces that may split a
/// line or a character anywhere.
#[derive(Debug, Default)]
pub struct Stream {
    pending: Vec<u8>,
}

impl Stream {
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<Event> {
        self.pending.extend_from_slice(bytes);
        let mut out = Vec::new();
        while let Some(end) = self.pending.iter().position(|&b| b == b'\n') {
            let line: Vec<u8> = self.pending.drain(..=end).collect();
            let line = String::from_utf8_lossy(&line);
            let line = line.trim();
            // other fields (event:, id:, comments such as ": keep-alive") carry nothing here
            let Some(data) = line.strip_prefix("data:") else { continue };
            let data = data.trim();
            if data == "[DONE]" {
                out.push(Event::Done);
                continue;
            }
            match serde_json::from_str::<Value>(data) {
                Ok(v) => read_event(&v, &mut out),
                Err(e) => out.push(Event::Error(format!("the server sent something that isn't a chat reply ({e}): {}", short(data)))),
            }
        }
        out
    }

    /// Text left over when the connection closed: a server that answered
    /// with plain JSON instead of a stream (some ignore `stream`).
    pub fn finish(&mut self) -> Vec<Event> {
        let rest = String::from_utf8_lossy(&std::mem::take(&mut self.pending)).trim().to_string();
        if rest.is_empty() {
            return Vec::new();
        }
        let mut out = Vec::new();
        match serde_json::from_str::<Value>(&rest) {
            Ok(v) => read_event(&v, &mut out),
            Err(_) => out.push(Event::Error(format!("the server's reply ended in the middle: {}", short(&rest)))),
        }
        out
    }
}

fn read_event(v: &Value, out: &mut Vec<Event>) {
    if let Some(e) = v.get("error") {
        let msg = e.get("message").and_then(Value::as_str).map(str::to_string).unwrap_or_else(|| e.to_string());
        out.push(Event::Error(msg));
        return;
    }
    for c in v.get("choices").and_then(Value::as_array).into_iter().flatten() {
        // streamed pieces come in `delta`; a whole reply in `message`
        let part = c.get("delta").or_else(|| c.get("message"));
        if let Some(t) = part.and_then(|d| d.get("content")).and_then(Value::as_str)
            && !t.is_empty()
        {
            out.push(Event::Text(t.to_string()));
        }
        match c.get("finish_reason").and_then(Value::as_str) {
            Some("length") => out.push(Event::Finished(Ended::Limit)),
            Some(_) => out.push(Event::Finished(Ended::Done)),
            None => {}
        }
    }
    if let Some(u) = v.get("usage").filter(|u| !u.is_null()) {
        let n = |k: &str| u.get(k).and_then(Value::as_u64).unwrap_or(0) as usize;
        // a reasoning model's hidden reasoning is counted in its completion; the answer is the rest
        let reasoning = u.pointer("/completion_tokens_details/reasoning_tokens").and_then(Value::as_u64).unwrap_or(0) as usize;
        out.push(Event::Usage { prompt: n("prompt_tokens"), written: n("completion_tokens").saturating_sub(reasoning) });
    }
}

fn short(s: &str) -> String {
    let mut t: String = s.chars().take(200).collect();
    if t.len() < s.len() {
        t.push('…');
    }
    t
}

/// The model names a server offers (`GET {address}/models`), sorted.
pub fn model_names(reply: &[u8]) -> Result<Vec<String>, String> {
    let v: Value = serde_json::from_slice(reply).map_err(|e| format!("the server's list of models isn't readable: {e}"))?;
    // OpenAI's `data` (ids), or Ollama's `models` (names)
    let (list, key) = match (v.get("data").and_then(Value::as_array), v.get("models").and_then(Value::as_array)) {
        (Some(l), _) => (l, "id"),
        (None, Some(l)) => (l, "model"),
        _ => return Err("the server's reply has no list of models".into()),
    };
    let mut names: Vec<String> = list.iter().filter_map(|m| m.get(key).or_else(|| m.get("name")).and_then(Value::as_str)).map(str::to_string).collect();
    names.sort();
    names.dedup();
    Ok(names)
}

/// Sends a request and streams the reply's body to the callback (which
/// returns false to stop): the app's network connection (`sheaf-fetch`,
/// https and Tor as the user chose). Arguments: address, headers, body.
pub type Transport<'a> = dyn Fn(&str, &[(&str, &str)], Vec<u8>, &mut dyn FnMut(&[u8]) -> bool) -> Result<(), String> + Sync + 'a;

/// A model on a server.
pub struct ServerModel<'a> {
    /// e.g. `http://192.168.1.20:8080/v1`
    pub address: String,
    /// Sent as `Authorization: Bearer …` when set (services; a server of
    /// one's own usually has none).
    pub key: Option<String>,
    /// The model's name on that server.
    pub model: String,
    pub send: &'a Transport<'a>,
}

impl ServerModel<'_> {
    fn headers(&self) -> Vec<(&'static str, String)> {
        let mut h = vec![("content-type", "application/json".to_string()), ("accept", "text/event-stream".to_string())];
        if let Some(k) = self.key.as_deref().map(str::trim).filter(|k| !k.is_empty()) {
            h.push(("authorization", format!("Bearer {k}")));
        }
        h
    }
}

/// Tokens allowed beyond the answer's own limit for a model's hidden
/// reasoning. The answer's length is still bounded by the prompt (two to
/// five sentences) and by [`crate::ask`] stopping a model that repeats.
pub const REASONING_ROOM: usize = 1600;

/// What the stream has said so far.
#[derive(Default)]
struct State {
    text: String,
    first: Option<std::time::Instant>,
    ended: Option<Ended>,
    usage: (usize, usize),
    done: bool,
    stopped: bool,
    error: Option<String>,
}

impl State {
    /// Take in events; false when reading should stop.
    fn take(&mut self, events: Vec<Event>, on_text: &mut dyn FnMut(&str) -> Flow) -> bool {
        for e in events {
            match e {
                Event::Text(t) => {
                    self.first.get_or_insert_with(std::time::Instant::now);
                    self.text.push_str(&t);
                    if on_text(&t) == Flow::Stop {
                        self.stopped = true;
                        return false;
                    }
                }
                Event::Finished(e) => self.ended = Some(e),
                Event::Usage { prompt, written } => self.usage = (prompt, written),
                Event::Error(e) => {
                    self.error = Some(e);
                    return false;
                }
                Event::Done => {
                    self.done = true;
                    return false;
                }
            }
        }
        true
    }
}

impl Model for ServerModel<'_> {
    fn write(&self, prompt: &Prompt, max_tokens: usize, on_text: &mut dyn FnMut(&str) -> Flow) -> Result<Written, String> {
        match self.attempt(prompt, max_tokens, on_text, true) {
            // a strict service that doesn't know the field: ask again without it
            Err(e) if e.contains("chat_template_kwargs") => self.attempt(prompt, max_tokens, on_text, false),
            r => r,
        }
    }
}

impl ServerModel<'_> {
    fn attempt(&self, prompt: &Prompt, max_tokens: usize, on_text: &mut dyn FnMut(&str) -> Flow, no_thinking: bool) -> Result<Written, String> {
        let h = self.headers();
        let headers: Vec<(&str, &str)> = h.iter().map(|(k, v)| (*k, v.as_str())).collect();
        let start = std::time::Instant::now();
        let mut st = State::default();
        let mut stream = Stream::default();
        // room for a reasoning model's hidden thinking, which counts against
        // the limit (gpt-oss used 400 tokens up thinking and wrote nothing)
        let room = max_tokens + REASONING_ROOM;
        let sent = (self.send)(&endpoint(&self.address, "chat/completions"), &headers, chat_request(prompt, &self.model, room, no_thinking), &mut |d| st.take(stream.feed(d), on_text));
        if !st.stopped && !st.done && st.error.is_none() {
            st.take(stream.finish(), on_text);
        }
        sent?;
        if let Some(e) = st.error {
            return Err(format!("the server said: {e}"));
        }
        let ended = if st.stopped {
            Ended::Stopped
        } else {
            match st.ended {
                Some(e) => e,
                None if st.done => Ended::Done,
                None => return Err("the server's reply stopped in the middle".into()),
            }
        };
        let (text, first, usage) = (st.text, st.first, st.usage);
        let now = std::time::Instant::now();
        let first = first.unwrap_or(now);
        Ok(Written {
            text,
            ended,
            prompt_tokens: usage.0,
            written_tokens: usage.1,
            prompt_ms: (first - start).as_secs_f64() * 1000.0,
            write_ms: (now - first).as_secs_f64() * 1000.0,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_request_is_the_usual_chat_call() {
        let p = Prompt { system: "Answer from the sources.", user: "Sources: …".into() };
        let v: Value = serde_json::from_slice(&chat_request(&p, "gemma-4-e4b", 400, true)).unwrap();
        assert_eq!(v["chat_template_kwargs"]["enable_thinking"], false);
        assert!(serde_json::from_slice::<Value>(&chat_request(&p, "m", 400, false)).unwrap().get("chat_template_kwargs").is_none());
        assert_eq!(v["model"], "gemma-4-e4b");
        assert_eq!(v["messages"][0]["role"], "system");
        assert_eq!(v["messages"][1]["content"], "Sources: …");
        assert_eq!(v["max_tokens"], 400);
        assert_eq!(v["stream"], true);
        assert_eq!(endpoint("http://10.0.0.2:8080/v1/", "chat/completions"), "http://10.0.0.2:8080/v1/chat/completions");
        assert_eq!(endpoint("https://x.example/v1/chat/completions", "models"), "https://x.example/v1/models");
    }

    #[test]
    fn a_stream_split_anywhere_is_read_whole() {
        let wire = "data: {\"choices\":[{\"delta\":{\"role\":\"assistant\"}}]}\n\n\
                    : keep-alive\n\n\
                    data: {\"choices\":[{\"delta\":{\"content\":\"God so loved \"}}]}\n\n\
                    data: {\"choices\":[{\"delta\":{\"content\":\"the world [1]. Jud\u{e6}a\"}}]}\n\n\
                    data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"stop\"}]}\n\n\
                    data: {\"choices\":[],\"usage\":{\"prompt_tokens\":900,\"completion_tokens\":12}}\n\n\
                    data: [DONE]\n\n";
        // every split point, including inside the two-byte æ
        for cut in 0..wire.len() {
            let mut s = Stream::default();
            let mut ev = s.feed(&wire.as_bytes()[..cut]);
            ev.extend(s.feed(&wire.as_bytes()[cut..]));
            ev.extend(s.finish());
            let text: String = ev.iter().filter_map(|e| if let Event::Text(t) = e { Some(t.as_str()) } else { None }).collect();
            assert_eq!(text, "God so loved the world [1]. Jud\u{e6}a", "cut at {cut}");
            assert!(ev.contains(&Event::Finished(Ended::Done)));
            assert!(ev.contains(&Event::Usage { prompt: 900, written: 12 }));
            assert_eq!(ev.last(), Some(&Event::Done));
        }
    }

    #[test]
    fn limits_errors_and_unstreamed_replies() {
        let mut s = Stream::default();
        let ev = s.feed(b"data: {\"choices\":[{\"delta\":{\"content\":\"x\"},\"finish_reason\":\"length\"}]}\n");
        assert_eq!(ev, [Event::Text("x".into()), Event::Finished(Ended::Limit)]);
        let ev = s.feed(b"data: {\"choices\":[],\"usage\":{\"prompt_tokens\":10,\"completion_tokens\":300,\"completion_tokens_details\":{\"reasoning_tokens\":240}}}\n");
        assert_eq!(ev, [Event::Usage { prompt: 10, written: 60 }], "reasoning isn't the answer");
        let ev = s.feed(b"data: {\"error\":{\"message\":\"model 'gemma' not found\"}}\n");
        assert_eq!(ev, [Event::Error("model 'gemma' not found".into())]);
        let ev = s.feed(b"data: <html>\n");
        assert!(matches!(&ev[..], [Event::Error(e)] if e.contains("<html>")));
        // a server that ignores "stream" and answers once
        let mut s = Stream::default();
        assert!(s.feed(br#"{"choices":[{"message":{"content":"Whole."},"finish_reason":"stop"}]}"#).is_empty());
        assert_eq!(s.finish(), [Event::Text("Whole.".into()), Event::Finished(Ended::Done)]);
    }

    #[test]
    fn the_models_a_server_offers() {
        let r = br#"{"object":"list","data":[{"id":"qwen3.5-4b","object":"model"},{"id":"gemma-4-e4b"}]}"#;
        assert_eq!(model_names(r).unwrap(), ["gemma-4-e4b", "qwen3.5-4b"]);
        assert_eq!(model_names(br#"{"models":[{"name":"llama3:8b","model":"llama3:8b"}]}"#).unwrap(), ["llama3:8b"]);
        assert!(model_names(b"{}").is_err());
    }
}

#[cfg(test)]
mod model_tests {
    use super::*;

    /// A server that replies with `wire`, in 5-byte pieces, recording the
    /// address and headers.
    fn serve<'s>(wire: &'static str, seen: &'s std::sync::Mutex<Vec<String>>) -> Box<Transport<'s>> {
        Box::new(move |url: &str, headers: &[(&str, &str)], _body: Vec<u8>, on: &mut dyn FnMut(&[u8]) -> bool| {
            let mut s = seen.lock().unwrap();
            s.push(url.to_string());
            s.extend(headers.iter().map(|(k, v)| format!("{k}: {v}")));
            for piece in wire.as_bytes().chunks(5) {
                if !on(piece) {
                    break;
                }
            }
            Ok(())
        })
    }

    const WIRE: &str = "data: {\"choices\":[{\"delta\":{\"content\":\"One [1]. \"}}]}\n\n\
                        data: {\"choices\":[{\"delta\":{\"content\":\"Two [2].\"}}]}\n\n\
                        data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"stop\"}],\"usage\":{\"prompt_tokens\":50,\"completion_tokens\":6}}\n\n\
                        data: [DONE]\n\n";

    fn model<'a>(send: &'a Transport<'a>, key: Option<&str>) -> ServerModel<'a> {
        ServerModel { address: "http://192.168.1.20:8080/v1/".into(), key: key.map(str::to_string), model: "gemma".into(), send }
    }

    #[test]
    fn a_server_model_streams_stops_and_is_loud_about_failures() {
        let p = Prompt { system: "s", user: "u".into() };
        let seen = std::sync::Mutex::new(Vec::new());
        let send = serve(WIRE, &seen);
        let w = model(&*send, Some("k1")).write(&p, 400, &mut |_| Flow::Continue).unwrap();
        assert_eq!((w.text.as_str(), w.ended, w.prompt_tokens, w.written_tokens), ("One [1]. Two [2].", Ended::Done, 50, 6));
        let seen = seen.lock().unwrap().clone();
        assert_eq!(seen[0], "http://192.168.1.20:8080/v1/chat/completions");
        assert!(seen.contains(&"authorization: Bearer k1".to_string()));

        // no key: no authorization header
        let seen = std::sync::Mutex::new(Vec::new());
        let send = serve(WIRE, &seen);
        model(&*send, Some(" ")).write(&p, 400, &mut |_| Flow::Continue).unwrap();
        assert!(!seen.lock().unwrap().iter().any(|h| h.starts_with("authorization")));

        // the reader stops it
        let seen = std::sync::Mutex::new(Vec::new());
        let send = serve(WIRE, &seen);
        let w = model(&*send, None).write(&p, 400, &mut |_| Flow::Stop).unwrap();
        assert_eq!((w.text.as_str(), w.ended), ("One [1]. ", Ended::Stopped));

        // the server's error, a reply cut off, and a failed connection are errors
        let send = serve("data: {\"error\":{\"message\":\"model 'gemma' not found\"}}\n\n", &seen);
        assert_eq!(model(&*send, None).write(&p, 400, &mut |_| Flow::Continue).unwrap_err(), "the server said: model 'gemma' not found");
        let send = serve("data: {\"choices\":[{\"delta\":{\"content\":\"One\"}}]}\n\n", &seen);
        assert!(model(&*send, None).write(&p, 400, &mut |_| Flow::Continue).unwrap_err().contains("stopped in the middle"));
        // a strict service refuses the template field; asked again without it
        let tries = std::sync::Mutex::new(Vec::new());
        let strict = |_: &str, _: &[(&str, &str)], body: Vec<u8>, on: &mut dyn FnMut(&[u8]) -> bool| -> Result<(), String> {
            let body = String::from_utf8(body).unwrap();
            let kw = body.contains("chat_template_kwargs");
            tries.lock().unwrap().push(kw);
            if kw {
                return Err("the server answered 400: Unrecognized request argument supplied: chat_template_kwargs".into());
            }
            on(WIRE.as_bytes());
            Ok(())
        };
        assert_eq!(model(&strict, None).write(&p, 400, &mut |_| Flow::Continue).unwrap().text, "One [1]. Two [2].");
        assert_eq!(*tries.lock().unwrap(), [true, false]);
        let fail = |_: &str, _: &[(&str, &str)], _: Vec<u8>, _: &mut dyn FnMut(&[u8]) -> bool| -> Result<(), String> { Err("connection refused".into()) };
        assert_eq!(model(&fail, None).write(&p, 400, &mut |_| Flow::Continue).unwrap_err(), "connection refused");
    }
}
