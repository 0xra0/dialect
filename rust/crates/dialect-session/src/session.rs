// Copyright 2021 Mufeed Ali
// Copyright 2021 Rafael Mardojai CM
// SPDX-License-Identifier: GPL-3.0-or-later

//! Port of `dialect/session.py` + `dialect/providers/soup.py`.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use soup;
use soup::prelude::*;

use crate::error::{ProviderError, RequestError};

/// Best-effort equivalent of `dialect.providers.errors` mapping raised from
/// response status codes. Concrete providers override `check_known_errors`;
/// this is the fallback used when they do not.
fn http_status_error(status: u32, body: &str) -> Option<ProviderError> {
    match status {
        401 | 403 => Some(ProviderError::ApiKeyInvalid(body.to_string())),
        429 => Some(ProviderError::ServiceLimitReached(body.to_string())),
        _ => None,
    }
}

/// Shared Soup session, equivalent of `Session.getInstance()`.
pub struct Session {
    session: soup::Session,
}

thread_local! {
    static INSTANCE: RefCell<Option<Rc<Session>>> = const { RefCell::new(None) };
}

impl Session {
    pub fn new() -> Rc<Self> {
        Rc::new(Self {
            session: soup::Session::new(),
        })
    }

    /// Return the active singleton, creating it on first use.
    pub fn get() -> Rc<Self> {
        INSTANCE.with(|cell| {
            let mut slot = cell.borrow_mut();
            slot.get_or_insert_with(Self::new).clone()
        })
    }

    pub fn soup(&self) -> &soup::Session {
        &self.session
    }

    /// `Session.get_response` equivalent: reads the body or maps the
    /// `GLib.Error` to a [`RequestError`].
    pub async fn send_and_read(&self, msg: &soup::Message) -> Result<Vec<u8>, RequestError> {
        let bytes = self
            .session
            .send_and_read_future(msg, glib::Priority::DEFAULT)
            .await
            .map_err(RequestError::from)?;
        Ok(bytes.as_ref().to_vec())
    }
}

/// Port of `SoupProvider`: request helpers on top of [`Session`].
pub struct Http {
    session: Rc<Session>,
    pub retry_errors: Vec<u32>,
    pub max_retries: u32,
}

impl Http {
    pub fn new() -> Self {
        Self {
            session: Session::get(),
            retry_errors: Vec::new(),
            max_retries: 5,
        }
    }

    fn message(&self, method: &str, url: &str, data: Option<&serde_json::Value>, headers: &[(&str, &str)], form: bool) -> soup::Message {
        let msg = if form {
            // `Soup.form_encode_hash` equivalent.
            let mut parts: Vec<String> = Vec::new();
            if let Some(serde_json::Value::Object(map)) = data {
                for (k, v) in map {
                    let value = match v {
                        serde_json::Value::String(s) => s.clone(),
                        other => other.to_string(),
                    };
                    parts.push(format!(
                        "{}={}",
                        urlencoding(k),
                        urlencoding(&value)
                    ));
                }
            }
            let encoded = parts.join("&");
            soup::Message::from_encoded_form(method, url, encoded.into())
                .unwrap_or_else(|_| soup::Message::new(method, url).expect("valid request uri"))
        } else {
            soup::Message::new(method, url).expect("valid request uri")
        };

        if let Some(body) = data.filter(|_| !form) {
            let json = serde_json::to_vec(body).unwrap_or_default();
            let bytes = glib::Bytes::from_owned(json);
            msg.set_request_body_from_bytes(Some("application/json"), Some(&bytes));
        }
        if let Some(outgoing) = msg.request_headers() {
            for (name, value) in headers {
                outgoing.append(name, value);
            }
            if !headers.iter().any(|(n, _)| n.eq_ignore_ascii_case("user-agent")) {
                outgoing.append("User-Agent", "Dialect App");
            }
        }
        msg
    }

    /// `SoupProvider.send_and_read_and_process`.
    pub async fn request_raw(
        &self,
        method: &str,
        url: &str,
        data: Option<&serde_json::Value>,
        headers: &[(&str, &str)],
        form: bool,
    ) -> Result<(u32, Vec<u8>), RequestError> {
        let msg = self.message(method, url, data, headers, form);

        let mut body = self.session.send_and_read(&msg).await?;
        let mut status = msg.status_code();

        let mut delay = Duration::from_secs(1);
        for _ in 0..self.max_retries {
            if !self.retry_errors.contains(&status) {
                break;
            }
            glib::timeout_future(delay).await;
            let msg = self.message(method, url, data, headers, form);
            body = self.session.send_and_read(&msg).await?;
            status = msg.status_code();
            delay *= 2;
        }

        Ok((status, body))
    }

    /// `SoupProvider.request` with `return_json=True`: parses JSON, then maps
    /// known errors. Returns the parsed body on success.
    pub async fn request_json(
        &self,
        method: &str,
        url: &str,
        data: Option<&serde_json::Value>,
        headers: &[(&str, &str)],
        form: bool,
    ) -> Result<serde_json::Value, RequestError> {
        let (status, body) = self.request_raw(method, url, data, headers, form).await?;
        let parsed = if body.is_empty() {
            serde_json::Value::Object(Default::default())
        } else {
            serde_json::from_slice(&body)
                .map_err(|e| RequestError(format!("JSON parse error: {e}")))?
        };
        if let Some(err) = http_status_error(status, &body_text(&body)) {
            return Err(RequestError(err.to_string()));
        }
        Ok(parsed)
    }

    /// POST with a pre-built body (already form-encoded), returning status and
    /// body. Used where the caller, not the JSON encoder, owns the wire
    /// format — e.g. gTTS-compatible `f.req=...&` payloads.
    pub async fn post_raw_body(
        &self,
        url: &str,
        body: &[u8],
        content_type: &str,
        headers: &[(&str, &str)],
    ) -> Result<(u32, Vec<u8>), RequestError> {
        let msg = soup::Message::new("POST", url).expect("valid request uri");
        msg.set_request_body_from_bytes(Some(content_type), Some(&glib::Bytes::from(body)));
        if let Some(outgoing) = msg.request_headers() {
            for (name, value) in headers {
                outgoing.append(name, value);
            }
            if !headers.iter().any(|(n, _)| n.eq_ignore_ascii_case("user-agent")) {
                outgoing.append("User-Agent", "Dialect App");
            }
        }
        let bytes = self.session.send_and_read(&msg).await?;
        Ok((msg.status_code(), bytes.to_vec()))
    }

    /// Send a request and return `(status, parsed JSON)` without interpreting
    /// the status. Used by providers that implement their own
    /// `check_known_errors`, exactly as `SoupProvider` lets them.
    pub async fn send_json(
        &self,
        method: &str,
        url: &str,
        data: Option<&serde_json::Value>,
        headers: &[(&str, &str)],
        form: bool,
    ) -> Result<(u32, serde_json::Value), RequestError> {
        let (status, body) = self.request_raw(method, url, data, headers, form).await?;
        let value = if body.is_empty() {
            serde_json::Value::Null
        } else {
            serde_json::from_slice(&body).unwrap_or(serde_json::Value::Null)
        };
        Ok((status, value))
    }

    /// GET returning raw bytes; providers that parse HTML use this.
    pub async fn get_raw(&self, url: &str, headers: &[(&str, &str)]) -> Result<(u32, Vec<u8>), RequestError> {
        self.request_raw("GET", url, None, headers, false).await
    }

    pub async fn get(&self, url: &str, headers: &[(&str, &str)]) -> Result<serde_json::Value, RequestError> {
        self.request_json("GET", url, None, headers, false).await
    }

    pub async fn post(
        &self,
        url: &str,
        data: &serde_json::Value,
        headers: &[(&str, &str)],
        form: bool,
    ) -> Result<serde_json::Value, RequestError> {
        self.request_json("POST", url, Some(data), headers, form).await
    }
}

impl Default for Http {
    fn default() -> Self {
        Self::new()
    }
}

fn body_text(body: &[u8]) -> String {
    String::from_utf8_lossy(body).into_owned()
}

/// `urllib.parse.quote` equivalent for form encoding: unreserved characters
/// are kept, everything else percent-encoded.
fn urlencoding(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(*byte as char),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}
