//! Design-by-contract attributes for Rust that hoist checks into `#[inline(always)]` call-site
//! stubs while keeping the function body out of line.
//!
//! # Why `upcheck`?
//!
//! Traditional contract macros place precondition and postcondition checks inside the callee's
//! body. When the callee is too large to be inlined, the optimizer cannot see what the caller
//! already knows about its arguments, nor can it propagate postcondition facts back into the
//! caller.
//!
//! `upcheck` splits every annotated function into two pieces:
//!
//! 1. An `#[inline(always)]` wrapper stub containing the precondition checks, `old(...)`
//!    captures, and postcondition checks.
//! 2. An out-of-line inner function (or closure trampoline for methods) containing the original
//!    body.
//!
//! Because the stub is always inlined into the caller, LLVM can often eliminate precondition
//! checks by construction when the caller already proved them, and can reuse postcondition facts
//! to eliminate subsequent checks.
//!
//! # Quick Start
//!
//! ```rust
//! use upcheck::{ensures, requires};
//!
//! #[requires(b != 0, "divisor must be non-zero")]
//! #[ensures(ret <= a)]
//! pub fn checked_div(a: u32, b: u32) -> u32 {
//!     a / b
//! }
//!
//! assert_eq!(checked_div(10, 2), 5);
//! ```
//!
//! # Refined Newtypes and `Validated<T>`
//!
//! For single-argument domain invariants, prefer a validated newtype over repeating `#[requires]`
//! on every function. `upcheck` provides [`refined`] and [`Validated<T>`] so newtypes and
//! contracts work together seamlessly:
//!
//! ```rust
//! use upcheck::{Invariant, Validated, refined};
//!
//! #[refined(self.0 > 0, "port must be non-zero")]
//! #[derive(Debug, Clone, Copy, PartialEq, Eq)]
//! pub struct Port(u16);
//!
//! let port = Port::try_new(8080).expect("valid port");
//! assert_eq!(*port, 8080);
//! assert!(port.is_valid());
//! assert!(Port::try_new(0).is_err());
//!
//! let wrapped = Validated::try_new(port).expect("already valid");
//! assert_eq!(**wrapped, 8080);
//! ```
//!
//! `#[refined]` also supports multi-field named structs, making it easy to enforce relational
//! invariants like ordered ranges (note that `core::ops::Range` allows `start > end`):
//!
//! ```rust
//! use upcheck::refined;
//!
//! #[refined(self.start <= self.end, "start must not exceed end")]
//! #[derive(Debug, Clone, Copy, PartialEq, Eq)]
//! pub struct OrderedRange<T: PartialOrd> {
//!     start: T,
//!     end: T,
//! }
//!
//! let range = OrderedRange::try_new(10u32, 20).expect("ordered");
//! assert_eq!((*range.start(), *range.end()), (10, 20));
//! assert!(OrderedRange::try_new(20u32, 10).is_err());
//! ```
//!
//! ## Contracts vs. Newtypes
//!
//! - **Single-value domain constraint** used across multiple APIs (`port > 0`, `pct <= 100`) →
//!   prefer a [`#[refined]`](macro@refined) newtype (or `core::num::NonZero*`).
//! - **Related values that travel together** (`start <= end`, `min <= max`, `width`/`height`) →
//!   prefer a multi-field [`#[refined]`](macro@refined) struct.
//! - **Cross-argument, postcondition, or state-machine constraints** (`idx < slice.len()`,
//!   `a.len() == b.len()`, `ret >= old(self.len())`, `self.is_connected()`) →
//!   use [`#[requires]`](macro@requires), [`#[unsafe_requires]`](macro@unsafe_requires),
//!   [`#[ensures]`](macro@ensures), and [`#[invariant]`](macro@invariant).
//!
//! ## Composing with `nutype`
//!
//! If you already use [`nutype`](https://crates.io/crates/nutype) for rich single-field
//! sanitization (`trim`, `lowercase`, `regex`) and per-field error enums, `upcheck` composes
//! cleanly alongside it—let `nutype` own sanitized single-value domain types at your API edge,
//! and use `upcheck` for relational contracts, postconditions, object invariants, and multi-field
//! `#[refined]` structs:
//!
//! ```ignore
//! use nutype::nutype;
//! use upcheck::{ensures, refined, requires};
//!
//! #[nutype(sanitize(trim, lowercase), validate(not_empty), derive(Debug, Clone, PartialEq, Eq))]
//! pub struct Username(String);
//!
//! #[refined(self.start <= self.end)]
//! pub struct PageWindow {
//!     start: usize,
//!     end: usize,
//! }
//!
//! #[requires(window.end() <= users.len())]
//! #[ensures(ret.len() == *window.end() - *window.start())]
//! pub fn slice_users<'a>(users: &'a [Username], window: &PageWindow) -> &'a [Username] {
//!     &users[*window.start()..*window.end()]
//! }
//! ```
//!
//! # Code Generation & Benchmarks
//!
//! Measurements on `aarch64` with `rustc` release builds (`opt-level=3`) comparing **no contracts**,
//! **classic `contracts`** (checks inside the callee), **`upcheck`** (hoisted stub), and
//! **`#[unsafe_requires]`** (hoisted stub + `core::hint::assert_unchecked` inside the body):
//!
//! ## Call-Site Elimination (same-crate and cross-crate, even with `lto=off`)
//!
//! | Scenario | Classic `contracts` | `upcheck` | Result |
//! | :--- | :---: | :---: | :--- |
//! | Proven precondition (`lo <= hi` → `#[requires(start <= end)]`) | 1 check (31 insns) | **0 checks** (22 insns) | Matches no-contracts codegen |
//! | Postcondition + indexing (`#[ensures(ret < s.len())]`, then `s[idx]`) | 2 checks (40 insns) | **1 check** (33 insns) | Eliminates caller's `bounds_check` |
//! | $N$ chained `#[invariant]` calls (`c.step_a(); c.step_b();`) | $2N$ checks | **$N + 1$ checks** | Collapses adjacent exit/entry checks |
//! | Small/inlined body (`#[requires(idx < s.len())]`) | 0 checks | **0 checks** | Both stub and body checks eliminated |
//!
//! ## Out-of-Line Body (`__upcheck_body`) Across Optimization Modes
//!
//! | Out-of-line function | `cgu=16, lto=off` | `cgu=1, lto=off` | `lto=thin` | `lto=fat, cgu=1` |
//! | :--- | :--- | :--- | :--- | :--- |
//! | `#[requires(idx < s.len())]` (`#[inline(never)]`) | 21 insns, 1 `bounds_check` | 21 insns, 1 `bounds_check` | 21 insns, 1 `bounds_check` | 21 insns, 1 `bounds_check` |
//! | `#[requires(d != 0)]` (all callers pass `d = 7`) | 12 insns, 1 `div_by_zero` | 12 insns, 1 `div_by_zero` | 12 insns, 1 `div_by_zero` | **15 insns, 0 panics** |
//! | `#[unsafe_requires(idx < s.len())]` (`#[inline(never)]`) | **11 insns, 0 panics** | **11 insns, 0 panics** | **11 insns, 0 panics** | **11 insns, 0 panics** |
//!
//! Without `#[unsafe_requires]`, LLVM only propagates single-argument constants into an
//! out-of-line `__upcheck_body` under `lto=fat` + `cgu=1`, and does not propagate relational
//! inequalities (`idx < s.len()`). With [`#[unsafe_requires]`](macro@unsafe_requires), LLVM
//! eliminates the body's bounds checks in **every** optimization mode (even cross-crate with
//! `lto=off`), cutting the out-of-line body nearly in half while keeping 0 checks at proven call
//! sites.
//!
//! # Feature Flags
//!
//! - `disable_contracts`: Strips all contract checks (and `unsafe_requires` assumptions) at
//!   compile time.
//! - `override_debug`: Converts `#[requires]`, `#[unsafe_requires]`, `#[ensures]`, and
//!   `#[invariant]` into their `debug_*` equivalents (disabling `assert_unchecked`).
//! - `override_log`: Logs violations via `log::error!` instead of panicking (disabling
//!   `assert_unchecked`).
//! - `serde`: Implements `serde::Serialize` and validating `serde::Deserialize` for
//!   [`Validated<T>`] and opt-in [`#[refined(serde, ...)]`](macro@refined) structs so
//!   deserialization cannot bypass invariants.

#![no_std]
#![forbid(unsafe_code)]

use core::error::Error;
use core::fmt::{self, Display, Formatter};
use core::ops::Deref;

pub use upcheck_macros::{
    contract_trait, debug_ensures, debug_invariant, debug_requires, ensures, invariant, refined, requires, test_ensures, test_invariant,
    test_requires, unsafe_requires,
};

/// A type that carries a checkable domain invariant.
///
/// Implement this trait directly, via [`#[refined(...)]`](macro@refined), or via generated
/// protobuf bindings from `upcheck-prost`, then wrap values in [`Validated<T>`] to prove at
/// the type level that the invariant has been checked at a boundary.
pub trait Invariant {
    /// Returns `true` if `self` satisfies its domain invariant.
    fn is_valid(&self) -> bool;
}

/// Error returned when a value fails its [`Invariant`] check.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Violation {
    type_name: &'static str,
    condition: &'static str,
    message: Option<&'static str>,
}

impl Violation {
    /// Creates a new invariant violation record.
    #[inline]
    #[must_use]
    pub const fn new(type_name: &'static str, condition: &'static str, message: Option<&'static str>) -> Self {
        Self {
            type_name,
            condition,
            message,
        }
    }

    /// Returns the name of the type whose invariant was violated.
    #[inline]
    #[must_use]
    pub const fn type_name(&self) -> &'static str {
        self.type_name
    }

    /// Returns the stringified invariant expression that evaluated to `false`.
    #[inline]
    #[must_use]
    pub const fn condition(&self) -> &'static str {
        self.condition
    }

    /// Returns the optional human-readable failure message.
    #[inline]
    #[must_use]
    pub const fn message(&self) -> Option<&'static str> {
        self.message
    }
}

impl Display for Violation {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        if let Some(msg) = self.message {
            write!(f, "invariant of `{}` violated: {msg}", self.type_name)
        } else {
            write!(f, "invariant of `{}` violated: {}", self.type_name, self.condition)
        }
    }
}

impl Error for Violation {}

/// A read-only wrapper proving that `T` has satisfied its [`Invariant`] at construction time.
///
/// `Validated<T>` intentionally does **not** implement `DerefMut` so the inner value cannot be
/// mutated into an invalid state while wrapped.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Validated<T>(T);

impl<T: Invariant> Validated<T> {
    /// Validates `value` using [`Invariant::is_valid`] and wraps it in [`Validated<T>`].
    ///
    /// # Errors
    ///
    /// Returns [`Violation`] if `value.is_valid()` returns `false`.
    #[inline(always)]
    #[expect(
        clippy::inline_always,
        reason = "hoists invariant check into the call site for optimizer elimination"
    )]
    pub fn try_new(value: T) -> Result<Self, Violation> {
        if value.is_valid() {
            Ok(Self(value))
        } else {
            Err(Violation::new(core::any::type_name::<T>(), "Invariant::is_valid", None))
        }
    }

    /// Validates `value` at the call site and wraps it in [`Validated<T>`].
    ///
    /// # Panics
    ///
    /// Panics if `value.is_valid()` returns `false`.
    #[inline(always)]
    #[must_use]
    #[expect(
        clippy::inline_always,
        reason = "hoists invariant check into the call site for optimizer elimination"
    )]
    pub fn new(value: T) -> Self {
        assert!(value.is_valid(), "Invariant of `{}` violated", core::any::type_name::<T>());
        Self(value)
    }
}

impl<T> Validated<T> {
    /// Returns a shared reference to the validated inner value.
    #[inline]
    #[must_use]
    pub const fn get(&self) -> &T {
        &self.0
    }

    /// Consumes the wrapper and returns the inner value.
    #[inline]
    #[must_use]
    pub fn into_inner(self) -> T {
        self.0
    }
}

impl<T> Deref for Validated<T> {
    type Target = T;

    #[inline]
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl<T> AsRef<T> for Validated<T> {
    #[inline]
    fn as_ref(&self) -> &T {
        &self.0
    }
}

#[cfg(feature = "serde")]
impl<T: serde::Serialize> serde::Serialize for Validated<T> {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        self.0.serialize(serializer)
    }
}

#[cfg(feature = "serde")]
impl<'de, T: serde::Deserialize<'de> + Invariant> serde::Deserialize<'de> for Validated<T> {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let value = T::deserialize(deserializer)?;
        Self::try_new(value).map_err(serde::de::Error::custom)
    }
}

/// Internal helpers used by `upcheck-macros` generated code. Not part of the public API.
#[doc(hidden)]
pub mod __private {
    #[cfg(feature = "serde")]
    pub use serde;
    /// Out-of-line trampoline for method bodies whose signatures reference `Self` or outer
    /// generic parameters.
    ///
    /// Intentionally *not* marked `#[inline(always)]` so large bodies stay out of line while the
    /// enclosing contract stub is inlined at the call site.
    #[inline(never)]
    pub fn __call_body<F: FnOnce() -> R, R>(f: F) -> R {
        f()
    }

    /// Out-of-line trampoline for `async fn` method bodies.
    #[inline(never)]
    pub const fn __call_async<F: Future>(fut: F) -> F {
        fut
    }

    /// Logs a contract violation when the `override_log` feature is enabled.
    #[cfg(feature = "override_log")]
    #[inline(never)]
    pub fn log_violation(args: core::fmt::Arguments<'_>) {
        log::error!("{args}");
    }
}
