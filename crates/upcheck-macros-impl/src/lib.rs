//! Implementation of the procedural macros for `upcheck`.
//!
//! This crate operates purely on `proc_macro2::TokenStream` so that every expansion and
//! diagnostic path can be snapshot-tested with `insta` + `prettyplease` and measured with
//! `cargo llvm-cov`.

#![forbid(unsafe_code)]

mod expand;
mod parse;
mod refined;
mod trait_contract;

use proc_macro2::TokenStream;

pub use crate::parse::{ContractKind, ContractMode};

/// Feature-equivalent options controlling contract code generation.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ExpandOptions {
    /// Strip all contract checks completely (`disable_contracts` feature).
    pub disable_contracts: bool,
    /// Downgrade `Always` contracts to `Debug` (`override_debug` feature).
    pub override_debug: bool,
    /// Log contract violations instead of panicking (`override_log` feature).
    pub override_log: bool,
}

impl ExpandOptions {
    /// Constructs options from the active Cargo feature flags.
    #[must_use]
    pub const fn from_features() -> Self {
        Self {
            disable_contracts: cfg!(feature = "disable_contracts"),
            override_debug: cfg!(feature = "override_debug"),
            override_log: cfg!(feature = "override_log"),
        }
    }
}

/// Expands `#[requires(...)]`.
#[must_use]
pub fn requires(attr: TokenStream, item: TokenStream) -> TokenStream {
    expand_contract_with_options(
        ContractKind::Requires,
        ContractMode::Always,
        attr,
        item,
        ExpandOptions::from_features(),
    )
}

/// Expands `#[unsafe_requires(...)]`.
#[must_use]
pub fn unsafe_requires(attr: TokenStream, item: TokenStream) -> TokenStream {
    expand_contract_with_options(
        ContractKind::UnsafeRequires,
        ContractMode::Always,
        attr,
        item,
        ExpandOptions::from_features(),
    )
}

/// Expands `#[debug_requires(...)]`.
#[must_use]
pub fn debug_requires(attr: TokenStream, item: TokenStream) -> TokenStream {
    expand_contract_with_options(
        ContractKind::Requires,
        ContractMode::Debug,
        attr,
        item,
        ExpandOptions::from_features(),
    )
}

/// Expands `#[test_requires(...)]`.
#[must_use]
pub fn test_requires(attr: TokenStream, item: TokenStream) -> TokenStream {
    expand_contract_with_options(
        ContractKind::Requires,
        ContractMode::Test,
        attr,
        item,
        ExpandOptions::from_features(),
    )
}

/// Expands `#[ensures(...)]`.
#[must_use]
pub fn ensures(attr: TokenStream, item: TokenStream) -> TokenStream {
    expand_contract_with_options(
        ContractKind::Ensures,
        ContractMode::Always,
        attr,
        item,
        ExpandOptions::from_features(),
    )
}

/// Expands `#[debug_ensures(...)]`.
#[must_use]
pub fn debug_ensures(attr: TokenStream, item: TokenStream) -> TokenStream {
    expand_contract_with_options(
        ContractKind::Ensures,
        ContractMode::Debug,
        attr,
        item,
        ExpandOptions::from_features(),
    )
}

/// Expands `#[test_ensures(...)]`.
#[must_use]
pub fn test_ensures(attr: TokenStream, item: TokenStream) -> TokenStream {
    expand_contract_with_options(
        ContractKind::Ensures,
        ContractMode::Test,
        attr,
        item,
        ExpandOptions::from_features(),
    )
}

/// Expands `#[invariant(...)]`.
#[must_use]
pub fn invariant(attr: TokenStream, item: TokenStream) -> TokenStream {
    expand_contract_with_options(
        ContractKind::Invariant,
        ContractMode::Always,
        attr,
        item,
        ExpandOptions::from_features(),
    )
}

/// Expands `#[debug_invariant(...)]`.
#[must_use]
pub fn debug_invariant(attr: TokenStream, item: TokenStream) -> TokenStream {
    expand_contract_with_options(
        ContractKind::Invariant,
        ContractMode::Debug,
        attr,
        item,
        ExpandOptions::from_features(),
    )
}

/// Expands `#[test_invariant(...)]`.
#[must_use]
pub fn test_invariant(attr: TokenStream, item: TokenStream) -> TokenStream {
    expand_contract_with_options(
        ContractKind::Invariant,
        ContractMode::Test,
        attr,
        item,
        ExpandOptions::from_features(),
    )
}

/// Expands any contract attribute with explicit [`ExpandOptions`].
#[must_use]
pub fn expand_contract_with_options(
    kind: ContractKind,
    mode: ContractMode,
    attr: TokenStream,
    item: TokenStream,
    options: ExpandOptions,
) -> TokenStream {
    expand::expand_contract(kind, mode, attr, item, options)
}

/// Expands `#[contract_trait]`.
#[must_use]
pub fn contract_trait(attr: TokenStream, item: TokenStream) -> TokenStream {
    expand_contract_trait_with_options(attr, item, ExpandOptions::from_features())
}

/// Expands `#[contract_trait]` with explicit [`ExpandOptions`].
#[must_use]
pub fn expand_contract_trait_with_options(attr: TokenStream, item: TokenStream, options: ExpandOptions) -> TokenStream {
    trait_contract::expand_contract_trait(attr, item, options)
}

/// Expands `#[refined(...)]`.
#[must_use]
pub fn refined(attr: TokenStream, item: TokenStream) -> TokenStream {
    refined::expand_refined(attr, item, cfg!(feature = "serde"))
}

/// Expands `#[refined(...)]` with explicit control over whether validating `serde`
/// implementations are emitted.
#[must_use]
pub fn refined_with_serde(attr: TokenStream, item: TokenStream, emit_serde: bool) -> TokenStream {
    refined::expand_refined(attr, item, emit_serde)
}
