//! Implementation of the procedural macros for `upcheck`.
//!
//! This crate operates on `proc_macro2::TokenStream` so unit tests can snapshot every expansion
//! and diagnostic with `insta` and `prettyplease`, and measure coverage with `cargo llvm-cov`.

#![forbid(unsafe_code)]

mod expand;
mod kani;
mod options;
mod parse;
mod quantifier;
mod struct_invariant;
mod trait_contract;

use proc_macro2::TokenStream;

pub use crate::options::ExpandOptions;
pub use crate::parse::{ContractKind, ContractMode};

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

/// Expands `#[verify_requires(...)]`.
#[must_use]
pub fn verify_requires(attr: TokenStream, item: TokenStream) -> TokenStream {
    expand_contract_with_options(
        ContractKind::Requires,
        ContractMode::Verify,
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

/// Expands `#[verify_ensures(...)]`.
#[must_use]
pub fn verify_ensures(attr: TokenStream, item: TokenStream) -> TokenStream {
    expand_contract_with_options(
        ContractKind::Ensures,
        ContractMode::Verify,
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

/// Expands `#[verify_invariant(...)]`.
#[must_use]
pub fn verify_invariant(attr: TokenStream, item: TokenStream) -> TokenStream {
    expand_contract_with_options(
        ContractKind::Invariant,
        ContractMode::Verify,
        attr,
        item,
        ExpandOptions::from_features(),
    )
}

/// Expands `#[modifies(...)]`.
#[must_use]
pub fn modifies(attr: TokenStream, item: TokenStream) -> TokenStream {
    modifies_with_options(attr, item, ExpandOptions::from_features())
}

/// Expands `#[modifies(...)]` with explicit [`ExpandOptions`].
#[must_use]
#[expect(
    clippy::needless_pass_by_value,
    reason = "matches proc-macro attribute signature (TokenStream, TokenStream)"
)]
pub fn modifies_with_options(attr: TokenStream, item: TokenStream, options: ExpandOptions) -> TokenStream {
    kani::expand_modifies(&attr, item, options)
}

/// Expands `forall!(|x in lo..hi| pred)`.
#[must_use]
pub fn forall(input: TokenStream) -> TokenStream {
    quantifier_with_options(input, true, ExpandOptions::from_features())
}

/// Expands `exists!(|x in lo..hi| pred)`.
#[must_use]
pub fn exists(input: TokenStream) -> TokenStream {
    quantifier_with_options(input, false, ExpandOptions::from_features())
}

/// Expands `forall!` (`is_forall == true`) or `exists!` (`is_forall == false`) with explicit
/// [`ExpandOptions`].
#[must_use]
pub fn quantifier_with_options(input: TokenStream, is_forall: bool, options: ExpandOptions) -> TokenStream {
    quantifier::expand_quantifier(input, is_forall, options)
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
