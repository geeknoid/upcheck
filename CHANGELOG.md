# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.0] - 2026-12-23

### Added

- `upcheck`, `upcheck-macros`, and `upcheck-macros-impl` crates for design-by-contract attributes with `#[inline(always)]` call-site check hoisting:
  - Preconditions, postconditions, and invariants (`#[requires]`, `#[ensures]`, `#[invariant]`), plus `debug_*`, `test_*`, and `verify_*` variants.
  - In-body precondition checks via `#[requires(callee_check, ...)]` (plus `debug_requires` and `test_requires`).
  - Pre-state snapshots with `old(...)`, logical implication (`->`), biconditional (`<->`), and range quantifiers (`forall!`, `exists!`).
  - Automatic rustdoc contract annotations appended to annotated items.
  - Trait contracts via `#[contract_trait]`.
  - Validated single-field and multi-field structs via `#[invariant]` on structs (with opt-in `serde` support), `Invariant`, `Violation`, `ViolationDetail`, and `Validated<T>`.
  - Build-wide `--cfg` override flags (`upcheck_disable_contracts`, `upcheck_override_debug`, `upcheck_override_log`, and `upcheck_kani`) and `#[modifies(...)]` for Kani verification.
- `upcheck-prost` crate for generating `upcheck::Invariant` implementations and hoisted `<Message>ValidatedExt` accessors from `buf.validate` protobuf descriptors.
