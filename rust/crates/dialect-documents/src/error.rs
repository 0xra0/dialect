// Copyright 2026
// SPDX-License-Identifier: GPL-3.0-or-later

/// Base error for document translation, mirroring `DocumentError`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DocumentError {
    Unsupported(String),
    Invalid(String),
    Io(String),
}

impl DocumentError {
    pub fn unsupported(message: impl Into<String>) -> Self {
        Self::Unsupported(message.into())
    }
    pub fn invalid(message: impl Into<String>) -> Self {
        Self::Invalid(message.into())
    }
}

impl std::fmt::Display for DocumentError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unsupported(m) | Self::Invalid(m) | Self::Io(m) => f.write_str(m),
        }
    }
}

impl std::error::Error for DocumentError {}

impl From<std::io::Error> for DocumentError {
    fn from(value: std::io::Error) -> Self {
        Self::Io(value.to_string())
    }
}

/// `UnsupportedDocumentError`.
pub type UnsupportedDocumentError = DocumentError;
/// `InvalidDocumentError`.
pub type InvalidDocumentError = DocumentError;
