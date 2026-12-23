//! Procedural macros for the `upcheck` design-by-contract crate.
//!
//! This crate is a `proc-macro` wrapper around `upcheck-macros-impl`.

#![forbid(unsafe_code)]

use proc_macro::TokenStream;

/// Checks a precondition before a function or method runs.
///
/// By default, the macro moves the check into an `#[inline(always)]` wrapper. When the caller
/// already proves the condition, the compiler can remove the check. Prefix the condition with
/// `callee_check,` to emit the check directly at the top of the function body without a wrapper.
/// Conditions accept `a -> b` (implication) and `a <-> b` (biconditional). The macro also adds
/// the contract to the rustdoc comment of the item.
///
/// # Examples
///
/// ```rust
/// use upcheck::requires;
///
/// #[requires(b != 0, "divisor must be non-zero")]
/// fn checked_div(a: u32, b: u32) -> u32 {
///     a / b
/// }
///
/// assert_eq!(checked_div(10, 2), 5);
/// ```
#[proc_macro_attribute]
pub fn requires(attr: TokenStream, item: TokenStream) -> TokenStream {
    upcheck_macros_impl::requires(attr.into(), item.into()).into()
}

/// Checks a precondition only when `debug_assertions` is active.
///
/// # Examples
///
/// ```rust
/// use upcheck::debug_requires;
///
/// #[debug_requires(values.windows(2).all(|w| w[0] <= w[1]))]
/// fn first_min(values: &[i32]) -> Option<i32> {
///     values.first().copied()
/// }
///
/// assert_eq!(first_min(&[1, 2, 3]), Some(1));
/// ```
#[proc_macro_attribute]
pub fn debug_requires(attr: TokenStream, item: TokenStream) -> TokenStream {
    upcheck_macros_impl::debug_requires(attr.into(), item.into()).into()
}

/// Checks a precondition only when `cfg(test)` is active.
///
/// # Examples
///
/// ```rust
/// use upcheck::test_requires;
///
/// #[test_requires(x > 0)]
/// fn double(x: i32) -> i32 {
///     x * 2
/// }
///
/// assert_eq!(double(4), 8);
/// ```
#[proc_macro_attribute]
pub fn test_requires(attr: TokenStream, item: TokenStream) -> TokenStream {
    upcheck_macros_impl::test_requires(attr.into(), item.into()).into()
}

/// Checks a precondition only under Kani verification (`--cfg upcheck_kani`).
///
/// This attribute emits no runtime check and adds zero cost to normal builds.
///
/// # Examples
///
/// ```rust
/// use upcheck::verify_requires;
///
/// #[verify_requires(x < u32::MAX)]
/// fn next_id(x: u32) -> u32 {
///     x.wrapping_add(1)
/// }
///
/// assert_eq!(next_id(4), 5);
/// ```
#[proc_macro_attribute]
pub fn verify_requires(attr: TokenStream, item: TokenStream) -> TokenStream {
    upcheck_macros_impl::verify_requires(attr.into(), item.into()).into()
}

/// Checks a postcondition after a function or method returns.
///
/// Inside the condition, `ret` names the return value. Wrap an expression in `old(expr)` to
/// evaluate and save it before the body runs. Conditions accept `a -> b` (implication) and
/// `a <-> b` (biconditional). The macro also adds the contract to the rustdoc comment of the
/// item.
///
/// # Examples
///
/// ```rust
/// use upcheck::ensures;
///
/// #[ensures(*count == old(*count) + 1)]
/// #[ensures(ret == *count)]
/// fn increment(count: &mut u32) -> u32 {
///     *count += 1;
///     *count
/// }
///
/// let mut n = 4;
/// assert_eq!(increment(&mut n), 5);
/// ```
#[proc_macro_attribute]
pub fn ensures(attr: TokenStream, item: TokenStream) -> TokenStream {
    upcheck_macros_impl::ensures(attr.into(), item.into()).into()
}

/// Checks a postcondition only when `debug_assertions` is active.
///
/// # Examples
///
/// ```rust
/// use upcheck::debug_ensures;
///
/// #[debug_ensures(ret >= x)]
/// fn abs_i32(x: i32) -> i32 {
///     x.abs()
/// }
///
/// assert_eq!(abs_i32(-3), 3);
/// ```
#[proc_macro_attribute]
pub fn debug_ensures(attr: TokenStream, item: TokenStream) -> TokenStream {
    upcheck_macros_impl::debug_ensures(attr.into(), item.into()).into()
}

/// Checks a postcondition only when `cfg(test)` is active.
///
/// # Examples
///
/// ```rust
/// use upcheck::test_ensures;
///
/// #[test_ensures(ret > x)]
/// fn add_one(x: i32) -> i32 {
///     x + 1
/// }
///
/// assert_eq!(add_one(1), 2);
/// ```
#[proc_macro_attribute]
pub fn test_ensures(attr: TokenStream, item: TokenStream) -> TokenStream {
    upcheck_macros_impl::test_ensures(attr.into(), item.into()).into()
}

/// Checks a postcondition only under Kani verification (`--cfg upcheck_kani`).
///
/// This attribute emits no runtime check and adds zero cost to normal builds.
///
/// # Examples
///
/// ```rust
/// use upcheck::verify_ensures;
///
/// #[verify_ensures(ret >= a)]
/// fn saturating_inc(a: u32) -> u32 {
///     a.saturating_add(1)
/// }
///
/// assert_eq!(saturating_inc(9), 10);
/// ```
#[proc_macro_attribute]
pub fn verify_ensures(attr: TokenStream, item: TokenStream) -> TokenStream {
    upcheck_macros_impl::verify_ensures(attr.into(), item.into()).into()
}

/// Checks an invariant on a method, across all methods in an `impl` block, or on a `struct`.
///
/// - On a **method** or **`impl` block**: checks the invariant on entry, on exit, or on both.
/// - On a **single-field tuple `struct`** (for example, `struct Port(u16);`): implements
///   `upcheck::Invariant` and generates `try_new`, `new`, `get`, `into_inner`, `TryFrom`, `AsRef`,
///   and read-only `Deref`.
/// - On a **non-empty named `struct`** (for example, `struct OrderedRange { start: u32, end: u32 }`):
///   implements `upcheck::Invariant` and generates `try_new`, `new`, and a read-only `const fn`
///   getter for each field.
/// - Opt-in `serde` support on structs (`#[invariant(serde, ...)]`): generates `Serialize` and
///   validating `Deserialize` when the `serde` feature of `upcheck` is enabled.
///
/// # Examples
///
/// On an `impl` block:
///
/// ```rust
/// use upcheck::invariant;
///
/// struct Counter {
///     value: usize,
///     max: usize,
/// }
///
/// #[invariant(self.value <= self.max)]
/// impl Counter {
///     fn new(max: usize) -> Self {
///         Self { value: 0, max }
///     }
///
///     fn value(&self) -> usize {
///         self.value
///     }
/// }
///
/// let c = Counter::new(5);
/// assert_eq!(c.value(), 0);
/// ```
///
/// On a `struct`:
///
/// ```rust
/// use upcheck::{Violation, invariant};
///
/// #[invariant(self.0 > 0, "port must be non-zero")]
/// struct Port(u16);
///
/// # fn main() -> Result<(), Violation> {
/// let p = Port::try_new(8080)?;
/// assert_eq!(*p, 8080);
/// assert!(Port::try_new(0).is_err());
/// # Ok(())
/// # }
/// ```
#[proc_macro_attribute]
pub fn invariant(attr: TokenStream, item: TokenStream) -> TokenStream {
    upcheck_macros_impl::invariant(attr.into(), item.into()).into()
}

/// Checks an invariant only when `debug_assertions` is active.
///
/// # Examples
///
/// ```rust
/// use upcheck::debug_invariant;
///
/// struct Pair(i32, i32);
///
/// #[debug_invariant(self.0 <= self.1)]
/// impl Pair {
///     fn new(a: i32, b: i32) -> Self {
///         Self(a.min(b), a.max(b))
///     }
/// }
///
/// let _ = Pair::new(5, 2);
/// ```
#[proc_macro_attribute]
pub fn debug_invariant(attr: TokenStream, item: TokenStream) -> TokenStream {
    upcheck_macros_impl::debug_invariant(attr.into(), item.into()).into()
}

/// Checks an invariant only when `cfg(test)` is active.
///
/// # Examples
///
/// ```rust
/// use upcheck::test_invariant;
///
/// struct NonZero(u32);
///
/// #[test_invariant(self.0 > 0)]
/// impl NonZero {
///     fn one() -> Self {
///         Self(1)
///     }
/// }
///
/// let _ = NonZero::one();
/// ```
#[proc_macro_attribute]
pub fn test_invariant(attr: TokenStream, item: TokenStream) -> TokenStream {
    upcheck_macros_impl::test_invariant(attr.into(), item.into()).into()
}

/// Checks an invariant only under Kani verification (`--cfg upcheck_kani`).
///
/// This attribute emits no runtime check and adds zero cost to normal builds.
///
/// # Examples
///
/// ```rust
/// use upcheck::verify_invariant;
///
/// struct Budget {
///     spent: u32,
///     limit: u32,
/// }
///
/// #[verify_invariant(self.spent <= self.limit)]
/// impl Budget {
///     fn new(limit: u32) -> Self {
///         Self { spent: 0, limit }
///     }
/// }
///
/// let _ = Budget::new(100);
/// ```
#[proc_macro_attribute]
pub fn verify_invariant(attr: TokenStream, item: TokenStream) -> TokenStream {
    upcheck_macros_impl::verify_invariant(attr.into(), item.into()).into()
}

/// Declares mutable targets that a function changes for Kani modular verification.
///
/// This attribute does nothing at runtime. Under `--cfg upcheck_kani`, it lowers to
/// `#[::kani::modifies(...)]` so `&mut` functions can use native Kani contracts.
///
/// # Examples
///
/// ```rust
/// use upcheck::{ensures, modifies};
///
/// #[modifies(target)]
/// #[ensures(*target == old(*target) + 1)]
/// fn step(target: &mut u32) {
///     *target += 1;
/// }
///
/// let mut x = 1;
/// step(&mut x);
/// assert_eq!(x, 2);
/// ```
#[proc_macro_attribute]
pub fn modifies(attr: TokenStream, item: TokenStream) -> TokenStream {
    upcheck_macros_impl::modifies(attr.into(), item.into()).into()
}

/// Checks that a predicate holds for every value in a half-open range.
///
/// Syntax: `forall!(|i in lo..hi| pred)` or `forall!(|i: Ty in lo..hi| pred)`.
/// Expands to `(lo..hi).all(|i| pred)` at runtime and `::kani::forall!(|i in (lo, hi)| pred)`
/// under `--cfg upcheck_kani`.
///
/// # Examples
///
/// ```rust
/// use upcheck::{forall, requires};
///
/// #[requires(forall!(|i in 0..slice.len()| slice[i] > 0))]
/// fn sum_positive(slice: &[i32]) -> i32 {
///     slice.iter().sum()
/// }
///
/// assert_eq!(sum_positive(&[1, 2, 3]), 6);
/// ```
#[proc_macro]
pub fn forall(input: TokenStream) -> TokenStream {
    upcheck_macros_impl::forall(input.into()).into()
}

/// Checks that a predicate holds for at least one value in a half-open range.
///
/// Syntax: `exists!(|i in lo..hi| pred)` or `exists!(|i: Ty in lo..hi| pred)`.
/// Expands to `(lo..hi).any(|i| pred)` at runtime and `::kani::exists!(|i in (lo, hi)| pred)`
/// under `--cfg upcheck_kani`.
///
/// # Examples
///
/// ```rust
/// use upcheck::{ensures, exists};
///
/// #[ensures(ret == exists!(|i: usize in 0..slice.len()| slice[i] == target))]
/// fn contains(slice: &[i32], target: i32) -> bool {
///     slice.contains(&target)
/// }
///
/// assert!(contains(&[3, 5, 7], 5));
/// ```
#[proc_macro]
pub fn exists(input: TokenStream) -> TokenStream {
    upcheck_macros_impl::exists(input.into()).into()
}

/// Enables contract attributes on trait definitions and trait implementations.
///
/// Apply `#[contract_trait]` to the `trait` definition and to each `impl Trait for Type` block.
/// The macro moves trait contract checks into `#[inline(always)]` default methods.
///
/// # Examples
///
/// ```rust
/// use upcheck::{contract_trait, ensures, requires};
///
/// #[contract_trait]
/// trait Store {
///     #[requires(key > 0)]
///     #[ensures(ret >= key)]
///     fn next_key(&self, key: u32) -> u32;
/// }
///
/// struct MemStore;
///
/// #[contract_trait]
/// impl Store for MemStore {
///     fn next_key(&self, key: u32) -> u32 {
///         key + 1
///     }
/// }
///
/// assert_eq!(MemStore.next_key(4), 5);
/// ```
#[proc_macro_attribute]
pub fn contract_trait(attr: TokenStream, item: TokenStream) -> TokenStream {
    upcheck_macros_impl::contract_trait(attr.into(), item.into()).into()
}
