//! Configuration and entry points for generating `upcheck` invariants from protobuf descriptors.

use alloc::collections::BTreeMap;
use std::fs;
use std::path::Path;

use prost::Message as _;

use crate::descriptor::FileDescriptorSet;
use crate::{Error, codegen};

/// Configuration for code generation of `upcheck` invariants and validated accessors from
/// protobuf descriptors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub(crate) emit_validated_accessors: bool,
    pub(crate) allow_unsupported_rules: bool,
    pub(crate) upcheck_path: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            emit_validated_accessors: true,
            allow_unsupported_rules: false,
            upcheck_path: String::from("::upcheck"),
        }
    }
}

impl Config {
    /// Creates a code generation configuration with default values.
    #[must_use]
    // #[gamma::skip(fn_value.default, tag = "equivalent", reason = "Config::new delegates directly to Self::default()")]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets whether to generate `<Message>ValidatedExt` traits with hoisted postconditions
    /// alongside `impl Invariant` (default: `true`).
    #[must_use]
    pub const fn emit_validated_accessors(mut self, enabled: bool) -> Self {
        self.emit_validated_accessors = enabled;
        self
    }

    /// Sets whether to skip unsupported `buf.validate` rules (such as `string.pattern`, `cel`,
    /// `enum`, `ignore`, or constrained `oneof` fields) instead of returning
    /// [`Error::UnsupportedRule`] (default: `false`).
    #[must_use]
    pub const fn allow_unsupported_rules(mut self, enabled: bool) -> Self {
        self.allow_unsupported_rules = enabled;
        self
    }

    /// Sets the Rust path to the `upcheck` crate in generated code (default: `"::upcheck"`).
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
    /// Returns [`Error::InvalidDescriptor`] if a package, message, or field identifier is invalid.
    /// Returns [`Error::UnsupportedRule`] if an unsupported `buf.validate` rule appears while
    /// [`Config::allow_unsupported_rules`] is `false`.
    pub fn generate_from_descriptor_bytes(&self, descriptor_bytes: &[u8]) -> Result<BTreeMap<String, String>, Error> {
        let fds = FileDescriptorSet::decode(descriptor_bytes)?;
        self.generate_from_descriptor_set(&fds)
    }

    /// Generates Rust source code per protobuf package from a decoded [`FileDescriptorSet`].
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidDescriptor`] if a package, message, or field identifier is invalid.
    /// Returns [`Error::UnsupportedRule`] if an unsupported `buf.validate` rule appears while
    /// [`Config::allow_unsupported_rules`] is `false`.
    pub fn generate_from_descriptor_set(&self, fds: &FileDescriptorSet) -> Result<BTreeMap<String, String>, Error> {
        codegen::generate_packages(fds, self)
    }

    /// Reads a `FileDescriptorSet` from `descriptor_path` and writes one `<package>.upcheck.rs`
    /// file per protobuf package into `out_dir`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Io`] if a file read or write fails. Returns [`Error::Decode`] if the
    /// descriptor file is invalid. Returns [`Error::InvalidDescriptor`] or
    /// [`Error::UnsupportedRule`] if descriptor validation fails.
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
