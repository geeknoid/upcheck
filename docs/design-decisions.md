# Design Decisions

## Error Types Without `ohno`

`upcheck` and `upcheck_prost` define self-contained error types (`upcheck::Violation` and
`upcheck_prost::Error`) instead of depending on `ohno`:

- `upcheck::Violation`: `upcheck` is `#![no_std]` and has zero runtime dependencies. Embedded,
  kernel, and small library crates can use it without `std`, allocators, or error-formatting
  crates. `Violation` wraps one `&'static ViolationDetail` pointer (8 bytes on 64-bit targets,
  `Copy`, `Eq`, `Hash`, `Send`, `Sync`, `Unpin`, `core::error::Error`) so `Result<T, Violation>`
  fits in registers.
- `upcheck_prost::Error`: `upcheck_prost` is a build-script (`build.rs`) code generator
  published to crates.io. It depends only on `prost` to keep compile times short for downstream
  `build-dependencies`.

## `clippy::redundant_pub_crate` Allowed in Workspace Lints

Root `Cargo.toml` enables both `unreachable_pub = "warn"` (rustc) and `nursery = "warn"`
(clippy). Those two lints conflict on crate-internal items inside private modules: `pub`
triggers `unreachable_pub`, while `pub(crate)` triggers `clippy::redundant_pub_crate`. Allowing
`redundant_pub_crate` preserves `unreachable_pub` and keeps `pub(crate)` explicit for internal
items.
