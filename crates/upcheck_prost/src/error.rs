//! Error type returned by `upcheck_prost` descriptor parsing and code generation.

use core::error::Error as CoreError;
use core::fmt::{self, Display, Formatter};
use std::io;

use prost::DecodeError;

/// Error returned when descriptor decode, rule check, or file write fails.
#[derive(Debug)]
pub enum Error {
    /// File read or write failed.
    Io(io::Error),
    /// `FileDescriptorSet` protobuf decode failed.
    Decode(DecodeError),
    /// Protobuf descriptor contained an invalid package, message, or field identifier.
    InvalidDescriptor(String),
    /// Protobuf descriptor used an unsupported `buf.validate` rule or constrained `oneof` field.
    UnsupportedRule(String),
}

impl Display for Error {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(err) => write!(f, "I/O error: {err}"),
            Self::Decode(err) => write!(f, "protobuf descriptor decode error: {err}"),
            Self::InvalidDescriptor(msg) => write!(f, "invalid protobuf descriptor: {msg}"),
            Self::UnsupportedRule(msg) => write!(f, "unsupported buf.validate rule: {msg}"),
        }
    }
}

impl CoreError for Error {
    fn source(&self) -> Option<&(dyn CoreError + 'static)> {
        match self {
            Self::Io(err) => Some(err),
            Self::Decode(err) => Some(err),
            Self::InvalidDescriptor(_) | Self::UnsupportedRule(_) => None,
        }
    }
}

impl From<io::Error> for Error {
    fn from(value: io::Error) -> Self {
        Self::Io(value)
    }
}

impl From<DecodeError> for Error {
    fn from(value: DecodeError) -> Self {
        Self::Decode(value)
    }
}
