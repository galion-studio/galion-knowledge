// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Galion Labs

use std::fmt;

pub type Result<T> = std::result::Result<T, GateError>;

#[derive(Debug)]
pub enum GateError {
    Message(String),
    Io(std::io::Error),
}

impl GateError {
    pub fn message(text: impl Into<String>) -> Self {
        Self::Message(text.into())
    }
}

impl fmt::Display for GateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Message(text) => write!(f, "{text}"),
            Self::Io(err) => write!(f, "{err}"),
        }
    }
}

impl std::error::Error for GateError {}

impl From<std::io::Error> for GateError {
    fn from(err: std::io::Error) -> Self {
        Self::Io(err)
    }
}

impl From<String> for GateError {
    fn from(text: String) -> Self {
        Self::Message(text)
    }
}

impl From<&str> for GateError {
    fn from(text: &str) -> Self {
        Self::Message(text.to_string())
    }
}
