//! Code generator bridging `buf.validate` (`protovalidate`) protobuf constraints with `upcheck`.
//!
//! `upcheck-prost` reads a compiled protobuf `FileDescriptorSet` (such as the one produced by
//! `prost-build`'s `file_descriptor_set_path` or `protoc --descriptor_set_out`) and generates:
//!
//! 1. `impl ::upcheck::Invariant for <Message>` with an `#[inline(always)]` pure-Rust
//!    `is_valid(&self) -> bool` method enforcing all supported `buf.validate` field rules.
//! 2. Optional validated accessor traits (`<Message>ValidatedExt` implemented for
//!    `::upcheck::Validated<<Message>>`) whose `#[inline(always)]` getters carry hoisted
//!    `#[::upcheck::ensures(...)]` postconditions so LLVM can propagate the protobuf constraints
//!    into downstream Rust code.
//!
//! # Usage in `build.rs`
//!
//! ```no_run
//! use std::path::PathBuf;
//!
//! let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR set by cargo"));
//! let descriptor_path = out_dir.join("file_descriptor_set.bin");
//!
//! upcheck_prost::Config::new()
//!     .generate_from_descriptor_file(&descriptor_path, &out_dir)
//!     .expect("failed to generate upcheck invariants");
//! ```

#![forbid(unsafe_code)]

mod codegen;
pub mod descriptor;

use alloc::collections::BTreeMap;
use core::fmt::{self, Display, Formatter};
use std::fs;
use std::path::Path;

extern crate alloc;

use prost::Message as _;

use crate::descriptor::FileDescriptorSet;

/// Error returned when decoding descriptors or writing generated files fails.
#[derive(Debug)]
pub enum Error {
    /// Failed to read or write a file on disk.
    Io(std::io::Error),
    /// Failed to decode a `FileDescriptorSet` protobuf payload.
    Decode(prost::DecodeError),
}

impl Display for Error {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(err) => write!(f, "I/O error: {err}"),
            Self::Decode(err) => write!(f, "protobuf descriptor decode error: {err}"),
        }
    }
}

impl core::error::Error for Error {
    fn source(&self) -> Option<&(dyn core::error::Error + 'static)> {
        match self {
            Self::Io(err) => Some(err),
            Self::Decode(err) => Some(err),
        }
    }
}

impl From<std::io::Error> for Error {
    fn from(value: std::io::Error) -> Self {
        Self::Io(value)
    }
}

impl From<prost::DecodeError> for Error {
    fn from(value: prost::DecodeError) -> Self {
        Self::Decode(value)
    }
}

/// Configuration for generating `upcheck` invariants and validated accessors from protobuf
/// descriptors.
#[derive(Debug, Clone)]
pub struct Config {
    emit_validated_accessors: bool,
    upcheck_path: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            emit_validated_accessors: true,
            upcheck_path: String::from("::upcheck"),
        }
    }
}

impl Config {
    /// Creates a new code generation configuration with default settings.
    #[must_use]
    pub fn new() -> Self {
        Self {
            emit_validated_accessors: true,
            upcheck_path: String::from("::upcheck"),
        }
    }

    /// Controls whether `<Message>ValidatedExt` traits with hoisted `#[ensures(...)]` getters are
    /// generated alongside `impl Invariant` (default: `true`).
    #[must_use]
    pub const fn emit_validated_accessors(mut self, enabled: bool) -> Self {
        self.emit_validated_accessors = enabled;
        self
    }

    /// Sets the Rust path to the `upcheck` crate used in generated code (default: `"::upcheck"`).
    #[must_use]
    pub fn upcheck_path(mut self, path: impl Into<String>) -> Self {
        self.upcheck_path = path.into();
        self
    }

    /// Decodes `descriptor_bytes` as a `FileDescriptorSet` and returns a map from protobuf package
    /// name to generated Rust source code.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Decode`] if `descriptor_bytes` is not a valid `FileDescriptorSet`.
    pub fn generate_from_descriptor_bytes(&self, descriptor_bytes: &[u8]) -> Result<BTreeMap<String, String>, Error> {
        let fds = FileDescriptorSet::decode(descriptor_bytes)?;
        Ok(self.generate_from_descriptor_set(&fds))
    }

    /// Generates Rust source code per protobuf package from an already-decoded
    /// [`FileDescriptorSet`].
    #[must_use]
    pub fn generate_from_descriptor_set(&self, fds: &FileDescriptorSet) -> BTreeMap<String, String> {
        codegen::generate_packages(fds, self)
    }

    /// Reads a `FileDescriptorSet` from `descriptor_path` and writes one `<package>.upcheck.rs`
    /// file per protobuf package into `out_dir`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Io`] on filesystem failure or [`Error::Decode`] if the descriptor file is
    /// invalid.
    pub fn generate_from_descriptor_file(&self, descriptor_path: impl AsRef<Path>, out_dir: impl AsRef<Path>) -> Result<(), Error> {
        let bytes = fs::read(descriptor_path.as_ref())?;
        let packages = self.generate_from_descriptor_bytes(&bytes)?;
        let out_dir = out_dir.as_ref();
        fs::create_dir_all(out_dir)?;

        for (pkg, source) in packages {
            let file_name = if pkg.is_empty() {
                String::from("_.upcheck.rs")
            } else {
                format!("{pkg}.upcheck.rs")
            };
            fs::write(out_dir.join(file_name), source)?;
        }
        Ok(())
    }
}
