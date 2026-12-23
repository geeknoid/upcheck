# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- Initial implementation of `upcheck` and `upcheck-macros` with `#[inline(always)]` hoisted contract checks (`#[requires]`, `#[ensures]`, `#[invariant]`, `debug_*` and `test_*` variants, `old(...)`, `#[contract_trait]`, `#[refined]`, `Invariant`, `Violation`, `Validated<T>`).
- Initial implementation of `upcheck-prost` for generating `upcheck::Invariant` implementations and validated accessors from `buf.validate` protobuf descriptor rules.
