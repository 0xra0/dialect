// Copyright 2021 Mufeed Ali
// Copyright 2021 Rafael Mardojai CM
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;

/// Raised when the HTTP transport itself fails (`dialect.providers.errors.RequestError`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestError(pub String);

impl fmt::Display for RequestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for RequestError {}

/// Mirrors the `ProviderError` hierarchy in `dialect/providers/errors.py`.
///
/// The Python code raises distinct classes and the UI matches on them
/// (`window.py` cares about `APIKeyRequired` / `APIKeyInvalid`), so the port
/// keeps the same variants instead of collapsing them into strings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProviderError {
    /// `UnexpectedError`
    Unexpected(String),
    /// `APIKeyRequired`
    ApiKeyRequired(String),
    /// `APIKeyInvalid`
    ApiKeyInvalid(String),
    /// `InvalidLangCode`
    InvalidLangCode(String),
    /// `BatchSizeExceeded`
    BatchSizeExceeded(String),
    /// `CharactersLimitExceeded`
    CharactersLimitExceeded(String),
    /// `ServiceLimitReached`
    ServiceLimitReached(String),
    /// Bare `ProviderError` as raised by concrete providers.
    Other(String),
    /// A transport-level failure surfaced to the UI as a provider failure.
    Request(RequestError),
}

impl ProviderError {
    /// Equivalent of `raise ProviderError(message)`.
    pub fn new(message: impl Into<String>) -> Self {
        Self::Other(message.into())
    }

    /// Equivalent of `raise UnexpectedError(message)`.
    pub fn unexpected(message: impl Into<String>) -> Self {
        Self::Unexpected(message.into())
    }
}

impl fmt::Display for ProviderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unexpected(m)
            | Self::ApiKeyRequired(m)
            | Self::ApiKeyInvalid(m)
            | Self::InvalidLangCode(m)
            | Self::BatchSizeExceeded(m)
            | Self::CharactersLimitExceeded(m)
            | Self::ServiceLimitReached(m)
            | Self::Other(m)
            | Self::Request(RequestError(m)) => f.write_str(m),
        }
    }
}

impl std::error::Error for ProviderError {}

impl From<RequestError> for ProviderError {
    fn from(value: RequestError) -> Self {
        Self::Request(value)
    }
}

impl From<glib::Error> for RequestError {
    fn from(value: glib::Error) -> Self {
        Self(value.message().to_string())
    }
}
