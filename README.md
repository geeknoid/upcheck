# upcheck

<!-- cargo-rdme start -->

Design-by-contract attributes for Rust that hoist checks into `#[inline(always)]` call-site
stubs while keeping the function body out of line.

## Why `upcheck`?

Traditional contract macros place precondition and postcondition checks inside the callee's
body. When the callee is too large to be inlined, the optimizer cannot see what the caller
already knows about its arguments, nor can it propagate postcondition facts back into the
caller.

`upcheck` splits every annotated function into two pieces:

1. An `#[inline(always)]` wrapper stub containing the precondition checks, `old(...)`
   captures, and postcondition checks.
2. An out-of-line inner function (or closure trampoline for methods) containing the original
   body.

Because the stub is always inlined into the caller, LLVM can often eliminate precondition
checks by construction when the caller already proved them, and can reuse postcondition facts
to eliminate subsequent checks.

## Quick Start

```rust
use upcheck::{ensures, requires};

#[requires(b != 0, "divisor must be non-zero")]
#[ensures(ret <= a)]
pub fn checked_div(a: u32, b: u32) -> u32 {
    a / b
}

assert_eq!(checked_div(10, 2), 5);
```

## Refined Newtypes and `Validated<T>`

For single-argument domain invariants, prefer a validated newtype over repeating `#[requires]`
on every function. `upcheck` provides `refined` and `Validated<T>` so newtypes and
contracts work together seamlessly:

```rust
use upcheck::{Invariant, Validated, refined};

#[refined(self.0 > 0, "port must be non-zero")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Port(u16);

let port = Port::try_new(8080).expect("valid port");
assert_eq!(*port, 8080);
assert!(port.is_valid());
assert!(Port::try_new(0).is_err());

let wrapped = Validated::try_new(port).expect("already valid");
assert_eq!(**wrapped, 8080);
```

`#[refined]` also supports multi-field named structs, making it easy to enforce relational
invariants like ordered ranges (note that `core::ops::Range` allows `start > end`):

```rust
use upcheck::refined;

#[refined(self.start <= self.end, "start must not exceed end")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OrderedRange<T: PartialOrd> {
    start: T,
    end: T,
}

let range = OrderedRange::try_new(10u32, 20).expect("ordered");
assert_eq!((*range.start(), *range.end()), (10, 20));
assert!(OrderedRange::try_new(20u32, 10).is_err());
```

### Contracts vs. Newtypes

- **Single-value domain constraint** used across multiple APIs (`port > 0`, `pct <= 100`) →
  prefer a `#[refined]` newtype (or `core::num::NonZero*`).
- **Related values that travel together** (`start <= end`, `min <= max`, `width`/`height`) →
  prefer a multi-field `#[refined]` struct.
- **Cross-argument, postcondition, or state-machine constraints** (`idx < slice.len()`,
  `a.len() == b.len()`, `ret >= old(self.len())`, `self.is_connected()`) →
  use `#[requires]`, `#[unsafe_requires]`, `#[ensures]`, and `#[invariant]`.

### Composing with `nutype`

If you already use [`nutype`](https://crates.io/crates/nutype) for rich single-field
sanitization (`trim`, `lowercase`, `regex`) and per-field error enums, `upcheck` composes
cleanly alongside it—let `nutype` own sanitized single-value domain types at your API edge,
and use `upcheck` for relational contracts, postconditions, object invariants, and multi-field
`#[refined]` structs:

```rust
use nutype::nutype;
use upcheck::{ensures, refined, requires};

#[nutype(sanitize(trim, lowercase), validate(not_empty), derive(Debug, Clone, PartialEq, Eq))]
pub struct Username(String);

#[refined(self.start <= self.end)]
pub struct PageWindow {
    start: usize,
    end: usize,
}

#[requires(window.end() <= users.len())]
#[ensures(ret.len() == *window.end() - *window.start())]
pub fn slice_users<'a>(users: &'a [Username], window: &PageWindow) -> &'a [Username] {
    &users[*window.start()..*window.end()]
}
```

## Code Generation & Benchmarks

Measurements on `aarch64` with `rustc` release builds (`opt-level=3`) comparing **no contracts**,
**classic `contracts`** (checks inside the callee), **`upcheck`** (hoisted stub), and
**`#[unsafe_requires]`** (hoisted stub + `core::hint::assert_unchecked` inside the body):

### Call-Site Elimination (same-crate and cross-crate, even with `lto=off`)

| Scenario | Classic `contracts` | `upcheck` | Result |
| :--- | :---: | :---: | :--- |
| Proven precondition (`lo <= hi` → `#[requires(start <= end)]`) | 1 check (31 insns) | **0 checks** (22 insns) | Matches no-contracts codegen |
| Postcondition + indexing (`#[ensures(ret < s.len())]`, then `s[idx]`) | 2 checks (40 insns) | **1 check** (33 insns) | Eliminates caller's `bounds_check` |
| $N$ chained `#[invariant]` calls (`c.step_a(); c.step_b();`) | $2N$ checks | **$N + 1$ checks** | Collapses adjacent exit/entry checks |
| Small/inlined body (`#[requires(idx < s.len())]`) | 0 checks | **0 checks** | Both stub and body checks eliminated |

### Out-of-Line Body (`__upcheck_body`) Across Optimization Modes

| Out-of-line function | `cgu=16, lto=off` | `cgu=1, lto=off` | `lto=thin` | `lto=fat, cgu=1` |
| :--- | :--- | :--- | :--- | :--- |
| `#[requires(idx < s.len())]` (`#[inline(never)]`) | 21 insns, 1 `bounds_check` | 21 insns, 1 `bounds_check` | 21 insns, 1 `bounds_check` | 21 insns, 1 `bounds_check` |
| `#[requires(d != 0)]` (all callers pass `d = 7`) | 12 insns, 1 `div_by_zero` | 12 insns, 1 `div_by_zero` | 12 insns, 1 `div_by_zero` | **15 insns, 0 panics** |
| `#[unsafe_requires(idx < s.len())]` (`#[inline(never)]`) | **11 insns, 0 panics** | **11 insns, 0 panics** | **11 insns, 0 panics** | **11 insns, 0 panics** |

Without `#[unsafe_requires]`, LLVM only propagates single-argument constants into an
out-of-line `__upcheck_body` under `lto=fat` + `cgu=1`, and does not propagate relational
inequalities (`idx < s.len()`). With `#[unsafe_requires]`, LLVM eliminates the body's bounds
checks in **every** optimization mode (even cross-crate with `lto=off`), cutting the out-of-line
body nearly in half while keeping 0 checks at proven call sites.

## Feature Flags

- `disable_contracts`: Strips all contract checks (and `unsafe_requires` assumptions) at
  compile time.
- `override_debug`: Converts `#[requires]`, `#[unsafe_requires]`, `#[ensures]`, and
  `#[invariant]` into their `debug_*` equivalents (disabling `assert_unchecked`).
- `override_log`: Logs violations via `log::error!` instead of panicking (disabling
  `assert_unchecked`).
- `serde`: Implements `serde::Serialize` and validating `serde::Deserialize` for
  `Validated<T>` and opt-in `#[refined(serde, ...)]` structs so deserialization cannot bypass
  invariants.

<!-- cargo-rdme end -->

## Protobuf / `protovalidate` Integration (`upcheck-prost`)

The companion [`upcheck-prost`](crates/upcheck-prost) crate reads a compiled protobuf
`FileDescriptorSet` containing `buf.validate` field rules and generates pure-Rust
`impl upcheck::Invariant` implementations plus `<Message>ValidatedExt` traits with hoisted
`#[upcheck::ensures(...)]` accessors on `upcheck::Validated<T>`.
