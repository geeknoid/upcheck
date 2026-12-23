//! Design-by-contract attributes for Rust with call-site check elimination.
//!
//! This crate supports the [design-by-contract pattern](https://en.wikipedia.org/wiki/Design_by_contract), first
//! pioneered in the [Eiffel language](https://www.eiffel.com/values/design-by-contract/) and reproduced in
//! a variety of languages and frameworks since.
//!
//! The [`contracts`](https://crates.io/crates/contracts) crate dates back to 2019 and provides a
//! foundation for design-by-contract in Rust. `upcheck` replaces it with a broader contract
//! vocabulary, direct support for the [Kani](https://model-checking.github.io/kani/) static model
//! checker, and hoisted checks that improve the generated machine code.
//!
//! # Assertions vs. Contracts
//!
//! Standard Rust code uses the `assert!` macro to check preconditions inside functions:
//!
//! ```rust
//! pub fn checked_div(a: u32, b: u32) -> u32 {
//!     assert!(b != 0, "divisor must be non-zero");
//!     a / b
//! }
//! ```
//!
//! This approach has two flaws:
//!
//! - The callee runs the assertion on every call. Even when the caller passes a non-zero constant
//!   or already checked the divisor, `checked_div` still runs the check and wastes cycles.
//!
//! - The assertion does not appear in the function's documentation. Because the assertion states a
//!   requirement for callers, the documentation must list the condition. Hand-written notes drift
//!   over time or get omitted.
//!
//! With `upcheck`, you write preconditions, postconditions, and invariants as attributes on the
//! function. The `checked_div` function becomes:
//!
//! ```rust
//! # use upcheck::{ensures, requires};
//! #[requires(b != 0, "divisor must be non-zero")]
//! pub fn checked_div(a: u32, b: u32) -> u32 {
//!     a / b
//! }
//! ```
//!
//! The [`requires`] attribute adds the precondition to `checked_div`'s docs and hoists the check
//! into the caller. When the compiler proves that the divisor is non-zero at the call site, it
//! removes the check completely.
//!
//! # Newtypes vs. Contracts
//!
//! In Rust, a newtype is a tuple struct with one private field, such as `pub struct Port(u16);`.
//! Because the inner field is private, callers can construct the type only through a constructor
//! that checks the invariant. At runtime, a single-field newtype has the same layout and size as
//! its inner type.
//!
//! ```rust
//! #[derive(Debug, Clone, Copy, PartialEq, Eq)]
//! pub struct Port(u16);
//!
//! impl Port {
//!     pub const fn new(port: u16) -> Option<Self> {
//!         if port > 0 { Some(Self(port)) } else { None }
//!     }
//!
//!     pub const fn get(self) -> u16 {
//!         self.0
//!     }
//! }
//!
//! pub fn bind(port: Port) -> u16 {
//!     // Guaranteed non-zero without a runtime check here.
//!     port.get()
//! }
//!
//! assert_eq!(Port::new(8080).map(bind), Some(8080));
//! assert!(Port::new(0).is_none());
//! ```
//!
//! ## When to Prefer Newtypes
//!
//! Prefer a newtype (a standard type such as `core::num::NonZeroU16`, a hand-written newtype, or
//! a [`#[invariant]`](macro@invariant) struct) over `#[requires]` whenever a rule belongs to the
//! data itself:
//!
//! - **Compile-time enforcement**: The type checker rejects an unvalidated `u16` where a `Port`
//!   is required.
//!
//! - **Check once at the boundary**: A newtype checks the rule once when a value enters the
//!   program. Every function that takes `Port` receives a valid value without repeating the check
//!   or relying on optimizer elimination.
//!
//! - **Prevent argument swaps**: Two `u64` parameters such as `(user_id, tenant_id)` are easy to
//!   swap by mistake. Distinct newtypes (`UserId`, `TenantId`) make that swap a compile error.
//!
//! - **Self-documenting signatures**: A signature `fn bind(port: Port)` states the rule in the
//!   type itself, so callers and generic code carry the guarantee automatically.
//!
//! ## When to Use Contracts
//!
//! Use [`#[requires]`](macro@requires), [`#[ensures]`](macro@ensures), and
//! [`#[invariant]`](macro@invariant) when a rule cannot be expressed by a single value's type
//! alone:
//!
//! - **Relationships between separate arguments**: Rules such as `idx < slice.len()`,
//!   `a.len() == b.len()`, or `dst.len() >= src.len()`.
//!
//! - **Postconditions and state transitions**: Rules that compare the return value or post-state
//!   against inputs or prior state, such as `ret <= a` or `*count == old(*count) + 1`.
//!
//! - **Object state machines**: Methods that require or preserve a runtime state on `self`, such
//!   as `self.is_connected()` or `self.value <= self.max`.
//!
//! - **Trait contracts and Kani verification**: Rules shared across trait implementations with
//!   [`#[contract_trait]`](macro@contract_trait), or formal verification specs with
//!   `#[verify_requires]`, `#[verify_ensures]`, and [`#[modifies]`](macro@modifies).
//!
//! # How `upcheck` Improves Perf
//!
//! Consider this example:
//!
//! ```rust
//! # use upcheck::{ensures, invariant, requires};
//! # pub struct Buffer { len: usize, cap: usize }
//! #[invariant(self.len <= self.cap)]
//! impl Buffer {
//!     #[requires(start <= end && end <= self.len)]
//!     #[ensures(ret < self.len)]
//!     pub fn find_peak(&mut self, start: usize, end: usize) -> usize {
//!         // ... large method body ...
//! #         let _ = (start, end);
//! #         0
//!     }
//! }
//! ```
//!
//! `upcheck` expands the method into a small `#[inline(always)]` wrapper around an out-of-line
//! body:
//!
//! ```rust
//! # pub struct Buffer { len: usize, cap: usize }
//! # fn __call_body<R>(f: impl FnOnce() -> R) -> R { f() }
//! impl Buffer {
//!     #[inline(always)]
//!     pub fn find_peak(&mut self, start: usize, end: usize) -> usize {
//!         assert!(self.len <= self.cap, "Invariant (entry) of `find_peak` violated: self.len <= self.cap");
//!         assert!(
//!             start <= end && end <= self.len,
//!             "Precondition of `find_peak` violated: start <= end && end <= self.len"
//!         );
//!         let ret = __call_body(|| {
//!             // ... original method body stays out of line ...
//! #             let _ = (start, end);
//! #             0
//!         });
//!         assert!(ret < self.len, "Postcondition of `find_peak` violated: ret < self.len");
//!         assert!(self.len <= self.cap, "Invariant (exit) of `find_peak` violated: self.len <= self.cap");
//!         ret
//!     }
//! }
//! ```
//!
//! The inlined wrapper helps the optimizer in three ways:
//!
//! 1. **Preconditions disappear at the call site**: The compiler inlines the wrapper into the
//!    caller, so `assert!(start <= end && end <= self.len)` sits next to the caller logic. If the
//!    caller already establishes those bounds (for example, `let (lo, hi) = (a.min(b), a.max(b))`),
//!    the compiler proves the condition is true and deletes the check.
//!
//! 2. **Postconditions pass facts back to the caller**: `assert!(ret < self.len)` runs in the
//!    caller right after the body returns. As a result, the compiler can remove later bounds checks
//!    on the returned index in the caller.
//!
//! 3. **Adjacent invariants collapse**: When a caller invokes two methods on the same `Buffer` back
//!    to back, the exit invariant (`self.len <= self.cap`) of the first call sits right before the
//!    entry invariant of the second call, so the compiler deletes the duplicate entry check.
//!
//! # Contracts and AI-Assisted Coding
//!
//! Contracts make a codebase easier for coding agents to read, edit, and test safely:
//!
//! - **Exact specifications on the signature**: An agent can read `#[requires]`, `#[ensures]`,
//!   and `#[invariant]` directly on a function, struct, or trait. It does not need to read the
//!   implementation body or rely on prose comments that drift out of date.
//!
//! - **Fast, localized feedback**: When an agent writes a caller that breaks a precondition, the
//!   check fails at the violating call with the exact failed condition. The agent sees the root
//!   cause immediately instead of chasing a later failure.
//!
//! - **Guardrails during edits**: Struct and `impl` invariants and function postconditions run
//!   during every test that reaches the modified code. If an agent makes a local edit that breaks
//!   a rule, the existing test suite catches it.
//!
//! - **Built-in oracles for fuzzing and Kani**: Coding agents can generate property tests and
//!   Kani proof harnesses quickly. Because `upcheck` contracts state what correct behavior means,
//!   each harness returns either a concrete counterexample to fix or a proof across all inputs.
//!
//! - **Safer refactoring**: Type invariants and function contracts show which assumptions callers
//!   depend on before an agent rewrites an implementation.
//!
//! # Quick Start
//!
//! ## Preconditions and Postconditions
//!
//! Use [`requires`] to indicate required conditions on the incoming arguments to a function,
//! and use [`ensures`] to describe guarantees that the function makes upon return. Both
//! attributes support an additional message argument to provide specialized error text at runtime.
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
//! In an [`ensures`] expression, the symbol `ret` is used to indicate the return value of the function. So in the
//! above example, the attribute indicates that the function always returns a value <= to the value of the `a` argument.
//!
//! ## Logical Operators and Range Quantifiers
//!
//! Contract expressions accept two logical operators:
//!
//! - Implication (`a -> b`): right-associative and rewritten to `!(a) || (b)`.
//! - Biconditional (`a <-> b`): rewritten to `(a) == (b)`.
//!
//! For ranges, use `forall!(|i in lo..hi| pred)` and `exists!(|i in lo..hi| pred)`. An optional
//! type annotation (`|i: usize in lo..hi|`) is also supported.
//!
//! ```rust
//! use upcheck::{ensures, exists, forall, requires};
//!
//! #[requires(strict -> forall!(|i in 0..slice.len()| slice[i] > 0))]
//! #[ensures(ret <-> exists!(|i: usize in 0..slice.len()| slice[i] == target))]
//! pub fn contains_value(slice: &[i32], target: i32, strict: bool) -> bool {
//!     slice.contains(&target)
//! }
//!
//! assert!(contains_value(&[1, 2, 3], 2, true));
//! assert!(!contains_value(&[-1, 0, 2], 5, false));
//! ```
//!
//! ## Values Before and After with `old(...)`
//!
//! A postcondition can compare a value after a function runs against its value before the
//! function runs. Inside `#[ensures(...)]`, wrap an expression in `old(...)` to evaluate and save
//! it before the function body runs:
//!
//! ```rust
//! use upcheck::ensures;
//!
//! #[ensures(*count == old(*count) + 1)]
//! pub fn increment(count: &mut u32) {
//!     *count += 1;
//! }
//!
//! let mut n = 41;
//! increment(&mut n);
//! assert_eq!(n, 42);
//! ```
//!
//! ## Type Invariants
//!
//! Place `#[invariant(...)]` on an `impl` block to check a rule across all methods in that block:
//!
//! - Methods that take `&self` check the invariant on entry.
//! - Methods that take `&mut self` check the invariant on entry and exit.
//! - Constructors that return `Self`, `Option<Self>`, or `Result<Self, _>` check the invariant on
//!   exit.
//!
//! ```rust
//! use upcheck::{invariant, requires};
//!
//! pub struct BoundedCounter {
//!     value: usize,
//!     max: usize,
//! }
//!
//! #[invariant(self.value <= self.max)]
//! impl BoundedCounter {
//!     pub fn new(max: usize) -> Self {
//!         Self { value: 0, max }
//!     }
//!
//!     #[requires(self.value < self.max)]
//!     pub fn bump(&mut self) {
//!         self.value += 1;
//!     }
//! }
//!
//! let mut c = BoundedCounter::new(2);
//! c.bump();
//! ```
//!
//! ## Trait Contracts with `#[contract_trait]`
//!
//! Apply [`#[contract_trait]`](macro@contract_trait) to a trait definition and to each `impl`
//! block for that trait. The macro checks the trait contracts in an `#[inline(always)]` wrapper
//! before and after each implementation runs.
//!
//! ```rust
//! use upcheck::{contract_trait, ensures, requires};
//!
//! #[contract_trait]
//! pub trait RateLimiter {
//!     #[requires(cost > 0)]
//!     #[ensures(ret <= old(self.remaining()))]
//!     fn remaining_after(&self, cost: u32) -> u32;
//!
//!     fn remaining(&self) -> u32;
//! }
//!
//! pub struct FixedLimiter(u32);
//!
//! #[contract_trait]
//! impl RateLimiter for FixedLimiter {
//!     fn remaining_after(&self, cost: u32) -> u32 {
//!         self.0.saturating_sub(cost)
//!     }
//!
//!     fn remaining(&self) -> u32 {
//!         self.0
//!     }
//! }
//!
//! let limiter = FixedLimiter(10);
//! assert_eq!(limiter.remaining_after(3), 7);
//! ```
//!
//! ## Supported Predicates and Types
//!
//! `upcheck` does not use a custom validation language. Every contract (`#[requires]`,
//! `#[ensures]`, `#[invariant]`) accepts a standard Rust expression that evaluates
//! to `bool`. Contracts work with all Rust types, including primitives, `String`, `Vec<u16>`,
//! custom structs, and generic types. A contract can call helper functions or methods, such as a
//! primality check or a UTF-16 check:
//!
//! ```rust
//! use upcheck::{debug_requires, invariant};
//!
//! fn is_prime(n: u64) -> bool {
//!     n >= 2 && (2..).take_while(|d| d * d <= n).all(|d| n % d != 0)
//! }
//!
//! #[invariant(is_prime(self.0), "value must be prime")]
//! #[derive(Debug, Clone, Copy, PartialEq, Eq)]
//! pub struct Prime(u64);
//!
//! #[debug_requires(core::char::decode_utf16(units.iter().copied()).all(|r| r.is_ok()))]
//! pub fn count_utf16_chars(units: &[u16]) -> usize {
//!     core::char::decode_utf16(units.iter().copied()).count()
//! }
//!
//! assert!(Prime::try_new(17).is_ok());
//! assert!(Prime::try_new(15).is_err());
//! assert_eq!(count_utf16_chars(&[0x0041, 0x0042]), 2);
//! ```
//!
//! The compiler removes simple comparisons and range checks (`b != 0`, `start <= end`,
//! `idx < slice.len()`) most easily at the call site. Expensive checks like primality or full
//! UTF-16 checks still work as runtime checks. Use `#[debug_requires]` or `#[test_requires]` to
//! run expensive checks only in debug or test builds.
//!
//! ## In-Body Preconditions with `callee_check`
//!
//! By default, [`#[requires]`](macro@requires) hoists its `assert!` into an `#[inline(always)]`
//! wrapper while leaving the function body out of line (`fn __upcheck_body` or `__call_body`).
//! For small functions and methods (which the compiler inlines back into the wrapper) and for
//! domain preconditions (such as `start <= end`), hoisting eliminates checks at proven call sites
//! with no downside.
//!
//! But on a large out-of-line function whose precondition duplicates a built-in check inside the
//! body (such as `idx < slice.len()` before `slice[idx]`, or `b != 0` before `a / b`), the
//! out-of-line body cannot see the wrapper's `assert!`. Unproven callers then run two checks (the
//! wrapper `assert!` plus the in-body bounds or division check).
//!
//! Prefix the condition with `callee_check,` (supported on `#[requires]`, `#[debug_requires]`,
//! and `#[test_requires]`) to place the `assert!` directly at the top of the function body with
//! no wrapper stub:
//!
//! ```rust
//! use upcheck::requires;
//!
//! #[inline(never)]
//! #[requires(callee_check, idx < slice.len(), "index out of bounds")]
//! pub fn read_slot(slice: &[u64], idx: usize) -> u64 {
//!     slice[idx]
//! }
//!
//! assert_eq!(read_slot(&[4, 8, 15], 2), 15);
//! ```
//!
//! Because `read_slot` has no hoisted contracts, `upcheck` leaves it unwrapped and expands it to:
//!
//! ```rust
//! #[inline(never)]
//! pub fn read_slot(slice: &[u64], idx: usize) -> u64 {
//!     assert!(idx < slice.len(), "index out of bounds");
//!     slice[idx]
//! }
//!
//! assert_eq!(read_slot(&[4, 8, 15], 2), 15);
//! ```
//!
//! This emits a single check that lets the compiler eliminate redundant bounds and division checks
//! inside the body using 100% safe Rust, while still generating the `# Contracts` rustdoc section,
//! honoring build-wide overrides, and lowering to Kani contracts under `--cfg upcheck_kani`. If a
//! function stacks `callee_check` with a hoisted contract (such as `#[ensures]`), the hoisted
//! contract stays in the wrapper and the `callee_check` runs at the top of the out-of-line body.
//!
//! # Validated Newtypes with `#[invariant]`
//!
//! Some rules belong on a type instead of on every function that accepts the value. Applying
//! [`#[invariant(...)]`](macro@invariant) directly to a struct turns it into a validated type that
//! callers cannot construct in an invalid state.
//!
//! ## Single-Field Newtypes
//!
//! Apply `#[invariant(...)]` to a single-field tuple struct such as `Port`:
//!
//! ```rust
//! use upcheck::invariant;
//!
//! #[invariant(self.0 > 0, "port must be non-zero")]
//! #[derive(Debug, Clone, Copy, PartialEq, Eq)]
//! pub struct Port(u16);
//! ```
//!
//! `#[invariant]` keeps the struct definition and generates the following items:
//!
//! ```rust
//! use core::ops::Deref;
//! use upcheck::{Invariant, Violation, ViolationDetail};
//!
//! #[derive(Debug, Clone, Copy, PartialEq, Eq)]
//! pub struct Port(u16);
//!
//! // Evaluates the refinement rule; used by constructors and `Validated<T>`.
//! impl Invariant for Port {
//!     #[inline]
//!     fn is_valid(&self) -> bool {
//!         self.0 > 0
//!     }
//! }
//!
//! impl Port {
//!     // Fallible constructor; hoisted at the call site and returns `Violation` on failure.
//!     #[inline(always)]
//!     pub fn try_new(value: u16) -> Result<Self, Violation> {
//!         let candidate = Self(value);
//!         if candidate.is_valid() {
//!             Ok(candidate)
//!         } else {
//!             Err(Violation::from_static(const {
//!                 &ViolationDetail::new("Port", "self.0 > 0", Some("port must be non-zero"))
//!             }))
//!         }
//!     }
//!
//!     // Panicking constructor; hoisted at the call site so proven inputs eliminate the check.
//!     #[inline(always)]
//!     pub fn new(value: u16) -> Self {
//!         let candidate = Self(value);
//!         assert!(candidate.is_valid(), "port must be non-zero");
//!         candidate
//!     }
//!
//!     // Associated accessors (taking `this` instead of `self`) so they never shadow
//!     // methods named `get` or `into_inner` on the inner type through `Deref`.
//!     #[inline]
//!     pub const fn get(this: &Self) -> &u16 {
//!         &this.0
//!     }
//!
//!     #[inline]
//!     pub fn into_inner(this: Self) -> u16 {
//!         this.0
//!     }
//! }
//!
//! // Standard conversion and read-only access traits.
//! // `DerefMut` is never generated so callers cannot mutate the inner value into an invalid state.
//! impl TryFrom<u16> for Port {
//!     type Error = Violation;
//!     #[inline]
//!     fn try_from(value: u16) -> Result<Self, Self::Error> {
//!         Self::try_new(value)
//!     }
//! }
//!
//! impl AsRef<u16> for Port {
//!     #[inline]
//!     fn as_ref(&self) -> &u16 {
//!         &self.0
//!     }
//! }
//!
//! impl Deref for Port {
//!     type Target = u16;
//!     #[inline]
//!     fn deref(&self) -> &Self::Target {
//!         &self.0
//!     }
//! }
//! ```
//!
//! ## Multi-Field Validated Structs
//!
//! `#[invariant(...)]` also works on named structs with multiple fields. Use it for relational
//! invariants such as ordered ranges, because `core::ops::Range` allows `start > end`. For a named
//! struct, `#[invariant(...)]` generates `try_new(...)`, `new(...)`, `impl Invariant`, and a
//! read-only `const fn` getter for each field:
//!
//! ```rust
//! use upcheck::{Violation, invariant};
//!
//! #[invariant(self.start <= self.end, "start must not exceed end")]
//! #[derive(Debug, Clone, Copy, PartialEq, Eq)]
//! pub struct OrderedRange<T: PartialOrd> {
//!     start: T,
//!     end: T,
//! }
//!
//! # fn main() -> Result<(), Violation> {
//! // `try_new(start, end)`, `new(start, end)`, `start(&self)`, and `end(&self)` are generated:
//! let range = OrderedRange::try_new(10u32, 20)?;
//! assert_eq!((*range.start(), *range.end()), (10, 20));
//! assert!(OrderedRange::try_new(20u32, 10).is_err());
//! # Ok(())
//! # }
//! ```
//!
//! With the `serde` feature enabled, prefix the condition with `serde,` to generate `Serialize`
//! and validating `Deserialize` implementations:
//!
//! ```rust
//! # #[cfg(feature = "serde")]
//! # mod demo {
//! use upcheck::invariant;
//!
//! #[invariant(serde, self.0 > 0, "port must be non-zero")]
//! pub struct Port(u16);
//! # }
//! ```
//!
//! ## Wrapping Existing Types with `Validated<T>`
//!
//! Some types are not defined with `#[invariant]` on a struct, such as protobuf messages whose
//! [`Invariant`] implementation comes from `upcheck-prost`. Wrap those values in [`Validated<T>`]
//! at your API boundary. `Validated::try_new(value)` calls `value.is_valid()` once and returns a
//! read-only wrapper (`Deref<Target = T>`, with no `DerefMut`) that proves the value passed
//! validation:
//!
//! ```rust
//! use upcheck::{Invariant, Validated, Violation};
//!
//! struct Even(i32);
//! impl Invariant for Even {
//!     fn is_valid(&self) -> bool {
//!         self.0 % 2 == 0
//!     }
//! }
//!
//! # fn main() -> Result<(), Violation> {
//! let valid = Validated::try_new(Even(4))?;
//! assert_eq!(valid.0, 4);
//! assert!(Validated::try_new(Even(3)).is_err());
//! # Ok(())
//! # }
//! ```
//!
//! # Using `upcheck` with `nutype`
//!
//! If your crate uses [`nutype`](https://crates.io/crates/nutype) for single-field sanitization
//! (`trim`, `lowercase`, `regex`) and per-field error enums, you can use both crates together. Let
//! `nutype` own sanitized single-value types at the API edge. Use `upcheck` for relational
//! contracts, postconditions, object invariants, and multi-field `#[invariant]` structs:
//!
//! ```ignore
//! use nutype::nutype;
//! use upcheck::{ensures, invariant, requires};
//!
//! #[nutype(sanitize(trim, lowercase), validate(not_empty), derive(Debug, Clone, PartialEq, Eq))]
//! pub struct Username(String);
//!
//! #[invariant(self.start <= self.end)]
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
//! # Contract Modes and Generated Code
//!
//! `upcheck` lets you control when a contract is checked and what code the macros generate at two
//! levels: per-attribute modes on individual contracts, and build-wide `--cfg` overrides via
//! `RUSTFLAGS`.
//!
//! ## Per-Attribute Modes
//!
//! Every contract attribute (`requires`, `ensures`, `invariant`) comes in four enforcement modes,
//! and runtime preconditions also accept the `callee_check,` prefix:
//!
//! | Attribute family | Generated runtime code | `old(...)` captures | Rustdoc `# Contracts` | Active under Kani |
//! | :--- | :--- | :--- | :---: | :---: |
//! | `#[requires]` / `#[ensures]` / `#[invariant]` | `#[inline(always)]` stub with `assert!` + out-of-line body | Always evaluated | Yes | Yes |
//! | `#[requires(callee_check, ...)]` | `assert!` at the top of the body (no wrapper stub if alone) | N/A | Yes | Yes |
//! | `#[debug_requires]` / `#[debug_ensures]` / `#[debug_invariant]` | Stub with `#[cfg(debug_assertions)] debug_assert!` | Only in debug builds | Yes | Yes |
//! | `#[test_requires]` / `#[test_ensures]` / `#[test_invariant]` | Stub with `#[cfg(test)] assert!` | Only in test builds | Yes | Yes |
//! | `#[verify_requires]` / `#[verify_ensures]` / `#[verify_invariant]` | None (original function left unwrapped) | None at runtime | Yes | Yes |
//!
//! Key codegen details:
//!
//! - **Hoisted stub vs. untouched function**: Whenever a function has at least one hoisted runtime
//!   contract, `upcheck` wraps it in an `#[inline(always)]` stub and moves the original body into
//!   a nested `fn __upcheck_body` or trampoline helper. If a function carries only `callee_check`
//!   preconditions or `#[verify_*]` attributes, `upcheck` does not wrap the function. Instead, it
//!   prepends any `callee_check` assertions to the body and appends the `# Contracts` rustdoc
//!   section.
//! - **`old(...)` capture gating**: In `#[debug_ensures]` and `#[test_ensures]`, any `old(expr)`
//!   snapshot is emitted under the same `#[cfg(debug_assertions)]` or `#[cfg(test)]` gate as the
//!   check itself, so release builds do not evaluate or clone `old(...)` expressions.
//!
//! ## Build-Wide Override Modes (`RUSTFLAGS`)
//!
//! Global check-stripping and mode overrides use `--cfg` flags through `RUSTFLAGS` instead of
//! Cargo features. Because Cargo unifies features across the dependency graph, using `RUSTFLAGS`
//! prevents a transitive dependency from silently disabling your crate's contracts.
//!
//! | `RUSTFLAGS` setting | Effect on generated code |
//! | :--- | :--- |
//! | `--cfg upcheck_disable_contracts` | Strips all contract checks, `old(...)` captures, `#[modifies]` attributes, and `#[inline(always)]` wrappers. Leaves every function body as written. |
//! | `--cfg upcheck_override_debug` | Downgrades always-on `#[requires]`, `#[ensures]`, and `#[invariant]` checks to `#[cfg(debug_assertions)] debug_assert!`. `#[test_*]` and `#[verify_*]` keep their normal behavior. |
//! | `--cfg upcheck_override_log` *(requires feature `override_log`)* | Replaces panicking `assert!` / `debug_assert!` checks with `if !(cond) { log::error!(...); }` so violations are observed without crashing. Preserves each attribute's `#[cfg(...)]` gating (`always`, `debug_assertions`, or `test`). |
//! | `--cfg upcheck_kani` | Replaces runtime stubs with Kani verification code: native `#[::kani::requires]`, `#[::kani::ensures]`, and `#[::kani::modifies]` on pure functions and `&mut` functions with `#[modifies]`, or inline `::kani::assume` / `::kani::assert` on other `&mut` functions. Lowers `forall!` / `exists!` to Kani quantifiers and adds `impl ::kani::Invariant` and `impl ::kani::Arbitrary` to `#[invariant]` structs. |
//!
//! ## Cargo Feature Flags
//!
//! Enable optional Cargo features in `Cargo.toml`:
//!
//! - `serde`: Implements `serde::Serialize` and validating `serde::Deserialize` for
//!   [`Validated<T>`] and opt-in [`#[invariant(serde, ...)]`](macro@invariant) structs.
//!   Deserialization cannot bypass invariants.
//! - `override_log`: Enables the `log`-backed runtime helper required by
//!   `--cfg upcheck_override_log`.
//!
//! # Formal Verification with Kani
//!
//! ## What Is Kani?
//!
//! [Kani](https://model-checking.github.io/kani/) is an open-source, bit-precise model checker
//! for Rust maintained by AWS. Unlike unit tests or fuzzers that check a sample of inputs, Kani
//! uses symbolic execution and a SAT/SMT solver to explore all possible bit-level inputs and
//! execution paths (up to configured loop bounds). Kani automatically checks for panics, integer
//! overflow, out-of-bounds indexing, undefined behavior in `unsafe` code, and user-defined
//! contracts.
//!
//! ## Why Use Kani with `upcheck`?
//!
//! - **Proofs across all inputs**: Runtime contracts find a violation only when a test or caller
//!   hits the bad input. Kani proves that a function's postconditions and invariants hold for
//!   every input that satisfies its preconditions, or prints a concrete counterexample that breaks
//!   them.
//! - **One set of annotations**: You do not need a separate specification language or duplicate
//!   macros. The same `#[requires]`, `#[ensures]`, `#[invariant]`, `forall!`, and `exists!`
//!   attributes act as runtime checks in normal builds and lower directly to Kani's verification
//!   primitives under `--cfg upcheck_kani`.
//! - **Zero-cost verification-only rules**: Expensive properties (such as `forall!` over a slice
//!   or complex `old(...)` postconditions) can use `#[verify_requires]`, `#[verify_ensures]`, and
//!   `#[verify_invariant]`. Kani verifies them while normal builds pay zero runtime cost.
//! - **Modular verification**: Functions that lower to native Kani contract attributes can be
//!   verified once with `#[kani::proof_for_contract]` and replaced by their contract in callers
//!   with `#[kani::stub_verified]`, avoiding re-analysis of the callee's body.
//!
//! ## How to Use `upcheck` with Kani
//!
//! 1. **Install Kani** (supported natively on Linux and macOS, or via WSL2 on Windows):
//!
//! ```text
//! cargo install --locked kani-verifier
//! cargo kani setup
//! ```
//!
//! 2. **Write contracts and `#[cfg(kani)]` proof harnesses**:
//!
//! ```rust
//! use upcheck::{ensures, modifies, requires, verify_ensures};
//!
//! #[requires(b != 0)]
//! #[ensures(ret <= a)]
//! pub fn checked_div(a: u32, b: u32) -> u32 {
//!     a / b
//! }
//!
//! #[modifies(dst)]
//! #[requires(*dst < u32::MAX)]
//! #[verify_ensures(*dst == old(*dst) + 1)]
//! pub fn increment(dst: &mut u32) {
//!     *dst += 1;
//! }
//!
//! #[cfg(kani)]
//! mod verification {
//!     use super::*;
//!
//!     #[kani::proof_for_contract(checked_div)]
//!     fn verify_checked_div() {
//!         let a: u32 = kani::any();
//!         let b: u32 = kani::any();
//!         let _ = checked_div(a, b);
//!     }
//!
//!     #[kani::proof_for_contract(increment)]
//!     fn verify_increment() {
//!         let mut dst: u32 = kani::any();
//!         increment(&mut dst);
//!     }
//! }
//!
//! assert_eq!(checked_div(10, 2), 5);
//! let mut n = 4;
//! increment(&mut n);
//! assert_eq!(n, 5);
//! ```
//!
//! 3. **Run Kani with `--cfg upcheck_kani`**:
//!
//! ```text
//! RUSTFLAGS="--cfg upcheck_kani" cargo kani -Z function-contracts
//! ```
//!
//! ## Verification-Only Contracts and Framing
//!
//! When a specification is too expensive to run in production, or applies only to formal proofs,
//! use [`#[verify_requires]`](macro@verify_requires), [`#[verify_ensures]`](macro@verify_ensures),
//! and [`#[verify_invariant]`](macro@verify_invariant). In normal builds these attributes emit no
//! runtime checks and leave the function unwrapped, appending only the `# Contracts` rustdoc
//! section. Under `--cfg upcheck_kani`, Kani checks them like always-on contracts.
//!
//! For functions that take `&mut` parameters, Kani's native function contracts require a framing
//! clause listing every memory location that the function can write. Add
//! [`#[modifies(...)]`](macro@modifies) (as on `increment` above) to emit `#[::kani::modifies(...)]`
//! under `--cfg upcheck_kani`. In normal builds `#[modifies]` is a no-op. If a `&mut` function
//! omits `#[modifies]`, `upcheck` emits inline `::kani::assume` and `::kani::assert` statements
//! so standard `#[kani::proof]` harnesses still check the function.
//!
//! ## What `upcheck` Emits Under `--cfg upcheck_kani`
//!
//! - **Native function contracts**: Functions without `&mut` parameters, and `&mut` functions
//!   annotated with [`#[modifies(...)]`](macro@modifies), emit `#[::kani::requires]`,
//!   `#[::kani::ensures]`, and `#[::kani::modifies]` directly on the function. This enables
//!   `#[kani::proof_for_contract]` and `#[kani::stub_verified]`.
//! - **Inline verification for other `&mut` functions**: `&mut` functions without `#[modifies]`
//!   emit `::kani::assume(...)` on entry and `::kani::assert(...)` on exit so standard
//!   `#[kani::proof]` harnesses still check them.
//! - **Quantifiers**: `forall!` and `exists!` lower to `::kani::forall!` and `::kani::exists!`.
//! - **Validated structs**: [`#[invariant]`](macro@invariant) structs also generate
//!   `impl ::kani::Invariant` and `impl ::kani::Arbitrary`, so `kani::any::<Port>()` produces only
//!   valid instances.
//!
//! Kani targets synchronous Rust (not multi-threaded or async runtimes). Functions with loops can
//! require a `#[kani::unwind(N)]` attribute on the proof harness.
//!
//! # Code Generation and Benchmarks
//!
//! The tables that follow show `aarch64` measurements from `rustc` release builds (`opt-level=3`).
//! They compare classic `contracts` (checks inside the callee) against `upcheck` (hoisted stub).
//!
//! ## Call-Site Elimination (Same-Crate and Cross-Crate, Even with `lto=off`)
//!
//! | Scenario | Classic `contracts` | `upcheck` | Result |
//! | :--- | :---: | :---: | :--- |
//! | Proven precondition (`lo <= hi` to `#[requires(start <= end)]`) | 1 check (31 insns) | 0 checks (22 insns) | Matches no-contracts codegen |
//! | Postcondition + indexing (`#[ensures(ret < s.len())]`, then `s[idx]`) | 2 checks (40 insns) | 1 check (33 insns) | Removes caller `bounds_check` |
//! | $N$ chained `#[invariant]` calls (`c.step_a(); c.step_b();`) | $2N$ checks | $N + 1$ checks | Collapses adjacent exit/entry checks |
//! | Small or inlined body (`#[requires(idx < s.len())]`) | 0 checks | 0 checks | Removes both stub and body checks |
//!
//! ## Out-of-Line Body (`__upcheck_body`) Across Optimization Modes
//!
//! | Out-of-line function | `cgu=16, lto=off` | `cgu=1, lto=off` | `lto=thin` | `lto=fat, cgu=1` |
//! | :--- | :--- | :--- | :--- | :--- |
//! | `#[requires(idx < s.len())]` (`#[inline(never)]`) | 21 insns, 1 `bounds_check` | 21 insns, 1 `bounds_check` | 21 insns, 1 `bounds_check` | 21 insns, 1 `bounds_check` |
//! | `#[requires(d != 0)]` (all callers pass `d = 7`) | 12 insns, 1 `div_by_zero` | 12 insns, 1 `div_by_zero` | 12 insns, 1 `div_by_zero` | 15 insns, 0 panics |
//!
//! For out-of-line bodies whose precondition duplicates an in-body bounds or division check and
//! whose callers are mostly unproven, use `#[requires(callee_check, ...)]` to emit one check at
//! the top of the body instead of checking in both the wrapper and the body.
//!

#![no_std]
#![forbid(unsafe_code)]

mod invariant;
mod validated;
mod violation;

pub use invariant::Invariant;
#[doc(inline)]
pub use upcheck_macros::{
    contract_trait, debug_ensures, debug_invariant, debug_requires, ensures, exists, forall, invariant, modifies, requires, test_ensures,
    test_invariant, test_requires, verify_ensures, verify_invariant, verify_requires,
};
pub use validated::Validated;
pub use violation::{Violation, ViolationDetail};

/// Internal helpers used by `upcheck-macros` generated code. Not part of the public API.
#[doc(hidden)]
pub mod __private {
    #[cfg(feature = "override_log")]
    use core::fmt;

    #[cfg(feature = "serde")]
    pub use serde;

    /// Trampoline for method bodies whose signatures reference `Self` or outer generic parameters.
    ///
    /// Standalone attributes on associated functions inside a generic `impl<T>` block that do not
    /// mention `Self` cannot see the outer `impl` generics. Leaving the inlining attribute unset
    /// lets the compiler inline small method bodies into the contract wrapper while keeping large
    /// bodies out of line.
    pub fn __call_body<F: FnOnce() -> R, R>(f: F) -> R {
        f()
    }

    /// Trampoline for method bodies explicitly annotated with `#[inline]`.
    #[inline]
    pub fn __call_body_inline<F: FnOnce() -> R, R>(f: F) -> R {
        f()
    }

    /// Trampoline for method bodies explicitly annotated with `#[inline(always)]`.
    #[inline(always)]
    #[expect(
        clippy::inline_always,
        reason = "honors explicit #[inline(always)] written by the caller on the annotated method"
    )]
    pub fn __call_body_always<F: FnOnce() -> R, R>(f: F) -> R {
        f()
    }

    /// Trampoline for method bodies explicitly annotated with `#[inline(never)]`.
    #[inline(never)]
    pub fn __call_body_never<F: FnOnce() -> R, R>(f: F) -> R {
        f()
    }

    /// Logs a contract violation when `--cfg upcheck_override_log` and the `override_log`
    /// feature are enabled.
    #[cfg(feature = "override_log")]
    #[cold]
    #[inline(never)]
    pub fn log_violation(args: fmt::Arguments<'_>) {
        log::error!("{args}");
    }
}
