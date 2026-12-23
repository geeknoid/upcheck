//! Procedural macros for the `upcheck` design-by-contract crate.
//!
//! This crate is a thin `proc-macro = true` shim over `upcheck-macros-impl`.

#![forbid(unsafe_code)]
#![cfg_attr(coverage_nightly, feature(coverage_attribute))]
#![cfg_attr(coverage_nightly, coverage(off))]

use proc_macro::TokenStream;

/// Enforces a precondition before executing the annotated function or method.
///
/// The check is hoisted into an `#[inline(always)]` wrapper stub so the optimizer can
/// eliminate it at call sites where the condition is already known to hold.
#[proc_macro_attribute]
pub fn requires(attr: TokenStream, item: TokenStream) -> TokenStream {
    upcheck_macros_impl::requires(attr.into(), item.into()).into()
}

/// Enforces a precondition in the `#[inline(always)]` stub **and** emits
/// `unsafe { core::hint::assert_unchecked(...) }` at the start of the out-of-line body.
///
/// This allows LLVM to eliminate bounds checks and division-by-zero checks inside the
/// out-of-line body even without LTO.
///
/// # Safety Requirements
///
/// The condition expression must be pure, deterministic, and race-free: its truth value
/// must not change between the stub's `assert!` and the body's `assert_unchecked`. When
/// `disable_contracts`, `override_debug`, or `override_log` is enabled, `assert_unchecked`
/// is omitted automatically so no undefined behavior can occur.
#[proc_macro_attribute]
pub fn unsafe_requires(attr: TokenStream, item: TokenStream) -> TokenStream {
    upcheck_macros_impl::unsafe_requires(attr.into(), item.into()).into()
}

/// Enforces a precondition only when `debug_assertions` are enabled.
#[proc_macro_attribute]
pub fn debug_requires(attr: TokenStream, item: TokenStream) -> TokenStream {
    upcheck_macros_impl::debug_requires(attr.into(), item.into()).into()
}

/// Enforces a precondition only when `cfg(test)` is active.
#[proc_macro_attribute]
pub fn test_requires(attr: TokenStream, item: TokenStream) -> TokenStream {
    upcheck_macros_impl::test_requires(attr.into(), item.into()).into()
}

/// Enforces a postcondition after executing the annotated function or method.
///
/// Inside the condition expression, `ret` refers to the return value and `old(expr)` captures
/// the value of `expr` before the function body executes.
#[proc_macro_attribute]
pub fn ensures(attr: TokenStream, item: TokenStream) -> TokenStream {
    upcheck_macros_impl::ensures(attr.into(), item.into()).into()
}

/// Enforces a postcondition only when `debug_assertions` are enabled.
#[proc_macro_attribute]
pub fn debug_ensures(attr: TokenStream, item: TokenStream) -> TokenStream {
    upcheck_macros_impl::debug_ensures(attr.into(), item.into()).into()
}

/// Enforces a postcondition only when `cfg(test)` is active.
#[proc_macro_attribute]
pub fn test_ensures(attr: TokenStream, item: TokenStream) -> TokenStream {
    upcheck_macros_impl::test_ensures(attr.into(), item.into()).into()
}

/// Enforces an invariant on a method or across all methods in an `impl` block.
#[proc_macro_attribute]
pub fn invariant(attr: TokenStream, item: TokenStream) -> TokenStream {
    upcheck_macros_impl::invariant(attr.into(), item.into()).into()
}

/// Enforces an invariant only when `debug_assertions` are enabled.
#[proc_macro_attribute]
pub fn debug_invariant(attr: TokenStream, item: TokenStream) -> TokenStream {
    upcheck_macros_impl::debug_invariant(attr.into(), item.into()).into()
}

/// Enforces an invariant only when `cfg(test)` is active.
#[proc_macro_attribute]
pub fn test_invariant(attr: TokenStream, item: TokenStream) -> TokenStream {
    upcheck_macros_impl::test_invariant(attr.into(), item.into()).into()
}

/// Enables contract attributes on trait definitions and their implementations.
///
/// Apply `#[contract_trait]` to both the `trait` definition and every `impl Trait for Type`
/// block. Trait contract checks are hoisted into `#[inline(always)]` default methods.
#[proc_macro_attribute]
pub fn contract_trait(attr: TokenStream, item: TokenStream) -> TokenStream {
    upcheck_macros_impl::contract_trait(attr.into(), item.into()).into()
}

/// Turns a single-field tuple struct or non-empty named struct into a validated type
/// implementing `upcheck::Invariant`.
///
/// - For single-field tuple structs (`struct Port(u16);`), generates `try_new`, `new` (with a
///   hoisted check), `get`, `into_inner`, `TryFrom`, `AsRef`, and read-only `Deref`.
/// - For non-empty named structs (`struct OrderedRange { start: u32, end: u32 }`), generates
///   `try_new`, `new` (with a hoisted check), and read-only `const fn` getters for each field.
#[proc_macro_attribute]
pub fn refined(attr: TokenStream, item: TokenStream) -> TokenStream {
    upcheck_macros_impl::refined(attr.into(), item.into()).into()
}
