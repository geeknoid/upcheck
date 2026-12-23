//! Code generator that connects [`protovalidate`](https://github.com/bufbuild/protovalidate)
//! (`buf.validate`) Protocol Buffer rules with `upcheck`.
//!
//! # What `protovalidate` Does
//!
//! Standard `.proto` files define field names and wire types (`string`, `int32`, `repeated`).
//! They do not express semantic rules such as "count must be between 1 and 100" or "name must
//! have at least 3 characters". [`protovalidate`](https://github.com/bufbuild/protovalidate)
//! (Buf's successor to `protoc-gen-validate`) is the standard Protobuf extension for attaching
//! validation rules directly to `.proto` fields:
//!
//! ```protobuf
//! syntax = "proto3";
//! package acme.v1;
//!
//! import "buf/validate/validate.proto";
//!
//! message CreateWidgetRequest {
//!   string name = 1 [(buf.validate.field).string = { min_len: 3, max_len: 32 }];
//!   int32 count = 2 [(buf.validate.field).int32 = { gt: 0, lte: 100 }];
//! }
//! ```
//!
//! # What `upcheck-prost` Generates
//!
//! `upcheck-prost` reads the compiled Protobuf `FileDescriptorSet` from `prost-build` (with
//! `file_descriptor_set_path`) or `protoc --descriptor_set_out`. It writes Rust code alongside
//! your `prost` structs:
//!
//! 1. **`impl ::upcheck::Invariant for <Message>`**: An `is_valid(&self) -> bool` method that
//!    checks all supported `buf.validate` field rules in Rust, with no CEL runtime required.
//! 2. **`<Message>ValidatedExt` for `::upcheck::Validated<<Message>>`** (enabled by default):
//!    `#[inline(always)]` accessors such as `validated_count(&self) -> i32` with hoisted scalar
//!    and length postconditions. Because the compiler inlines these checks at the call site, it
//!    can propagate `.proto` bounds into Rust code and remove downstream division-by-zero or
//!    bounds checks.
//!
//! # Supported `buf.validate` Rules
//!
//! - Integers (`int32`, `int64`, `uint32`, `uint64`, `sint32`, `sint64`, `fixed32`, `fixed64`,
//!   `sfixed32`, `sfixed64`): `const`, `lt`, `lte`, `gt`, `gte`, `in`, `not_in`.
//! - Floats (`float`, `double`): `const`, `lt`, `lte`, `gt`, `gte`, `in`, `not_in`, `finite`.
//! - Booleans (`bool`): `const`.
//! - Strings (`string`): `const`, `len`, `min_len`, `max_len`, `len_bytes`, `min_bytes`,
//!   `max_bytes`, `prefix`, `suffix`, `contains`, `not_contains`, `in`, `not_in`.
//! - Bytes (`bytes`): `const`, `len`, `min_len`, `max_len`, `prefix`, `suffix`, `in`, `not_in`.
//! - Repeated (`repeated`): `min_items`, `max_items`, `unique`, and per-element `items` rules.
//! - Maps (`map`): `min_pairs`, `max_pairs`, and per-entry `keys` and `values` rules.
//! - Presence: `required = true` on optional, message, repeated, map, and scalar fields.
//!
//! By default, `upcheck-prost` returns [`Error::UnsupportedRule`] if it encounters unsupported
//! rules such as CEL expressions, regex patterns, `enum`, `ignore`, or constrained `oneof`
//! fields. Call [`Config::allow_unsupported_rules`] to skip unsupported rules when a runtime
//! `protovalidate` validator checks them at the RPC boundary.
//!
//! # End-to-End Usage
//!
//! ## 1. Generate Invariants in `build.rs`
//!
//! ```no_run
//! use std::path::PathBuf;
//!
//! let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR set by cargo"));
//! let descriptor_path = out_dir.join("file_descriptor_set.bin");
//!
//! // First compile `.proto` files with `prost_build::Config::new()
//! //   .file_descriptor_set_path(&descriptor_path)
//! //   .compile_protos(&["proto/acme/v1/widget.proto"], &["proto"])?;`
//!
//! upcheck_prost::Config::new()
//!     .generate_from_descriptor_file(&descriptor_path, &out_dir)
//!     .expect("failed to generate upcheck invariants");
//! ```
//!
//! ## 2. Include and Use the Generated Code
//!
//! ```ignore
//! pub mod acme_v1 {
//!     include!(concat!(env!("OUT_DIR"), "/acme.v1.rs"));
//!     include!(concat!(env!("OUT_DIR"), "/acme.v1.upcheck.rs"));
//! }
//!
//! use acme_v1::{CreateWidgetRequest, CreateWidgetRequestValidatedExt};
//! use upcheck::Validated;
//!
//! fn handle_request(raw: CreateWidgetRequest) -> Result<i32, upcheck::Violation> {
//!     // Validate once at the RPC boundary:
//!     let req = Validated::try_new(raw)?;
//!     // `validated_count()` asserts `ret <= 100 && ret > 0` in an inline stub, so the compiler
//!     // knows `count > 0` and can remove the division-by-zero check:
//!     Ok(1000 / req.validated_count())
//! }
//! ```

#![forbid(unsafe_code)]

extern crate alloc;

mod codegen;
mod config;
pub mod descriptor;
mod error;

pub use config::Config;
pub use error::Error;
