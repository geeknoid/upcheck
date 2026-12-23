//! Integration tests for `upcheck` contracts, invariants, traits, and refined newtypes.

#![expect(
    clippy::missing_const_for_fn,
    reason = "functions appear const-eligible only when disable_contracts strips checks"
)]

use upcheck::{
    Invariant, Validated, Violation, contract_trait, debug_ensures, debug_invariant, debug_requires, ensures, exists, forall, invariant,
    modifies, requires, test_ensures, test_invariant, test_requires, verify_ensures, verify_invariant, verify_requires,
};

#[requires(b != 0, "divisor must be non-zero")]
#[ensures(ret <= a)]
fn checked_div(a: u32, b: u32) -> u32 {
    a / b
}

#[requires(x > 0, "x must be positive, got {}", x)]
#[ensures(ret == old(x) * 2)]
fn double_positive(x: i32) -> i32 {
    x * 2
}

#[requires(*val >= 0)]
#[ensures(*val == old(*val) + delta)]
fn add_in_place(val: &mut i32, delta: i32) {
    *val += delta;
}

#[requires(a < b)]
#[ensures(ret >= a && ret <= b)]
fn clamp_early_return(val: i32, a: i32, b: i32) -> i32 {
    if val < a {
        return a;
    }
    if val > b {
        return b;
    }
    val
}

#[requires(x > 0)]
#[ensures(ret.is_ok())]
fn fallible_fn(x: i32) -> Result<i32, &'static str> {
    let v = if x > 0 { Ok(x) } else { Err("bad") }?;
    Ok(v + 1)
}

#[requires(x > 0)]
#[ensures(ret == x + 1)]
const fn const_inc(x: u32) -> u32 {
    x + 1
}

#[requires(a + b > 0)]
#[ensures(ret == a + b)]
fn destructured_pair((a, b): (i32, i32)) -> i32 {
    a + b
}

#[requires(!items.is_empty())]
#[ensures(ret >= 1)]
fn generic_count<T: Clone>(items: &[T]) -> usize {
    items.len()
}

#[requires(x > 0)]
fn rpit_range(x: u32) -> impl Iterator<Item = u32> {
    0..x
}

#[debug_requires(x > 0)]
fn debug_req_fn(x: i32) -> i32 {
    x
}

#[debug_ensures(ret > 0)]
fn debug_ens_fn(x: i32) -> i32 {
    x
}

#[test_requires(x > 0)]
fn test_req_fn(x: i32) -> i32 {
    x
}

#[test_ensures(ret > 0)]
fn test_ens_fn(x: i32) -> i32 {
    x
}

#[requires(x > 0)]
#[ensures(ret == x + 1)]
#[cfg_attr(
    upcheck_disable_contracts,
    expect(clippy::unused_async, reason = "testing async fn contract expansion")
)]
async fn async_inc(x: i32) -> i32 {
    x + 1
}

#[derive(Debug)]
struct BoundedCounter<T> {
    value: usize,
    max: usize,
    tag: T,
}

#[invariant(self.value <= self.max)]
impl<T> BoundedCounter<T> {
    #[requires(max > 0)]
    fn new(max: usize, tag: T) -> Self {
        Self { value: 0, max, tag }
    }

    fn try_with_value(value: usize, max: usize, tag: T) -> Option<Self> {
        (value <= max).then_some(Self { value, max, tag })
    }

    fn try_result(value: usize, max: usize, tag: T) -> Result<Self, &'static str> {
        if value <= max {
            Ok(Self { value, max, tag })
        } else {
            Err("out of bounds")
        }
    }

    fn value(&self) -> usize {
        self.value
    }

    fn tag(&self) -> &T {
        &self.tag
    }

    #[requires(self.value < self.max)]
    #[ensures(self.value == old(self.value) + 1)]
    fn increment(&mut self) {
        self.value += 1;
    }

    fn corrupt(&mut self) {
        self.value = self.max + 1;
    }

    fn consume(self) -> usize {
        self.value
    }
}

struct MethodInvariant {
    v: i32,
}

impl MethodInvariant {
    #[debug_invariant(self.v >= 0)]
    fn bump(&mut self) {
        self.v += 1;
    }

    #[test_invariant(self.v < 100)]
    fn check_cap(&self) -> i32 {
        self.v
    }

    #[requires(delta > 0)]
    #[ensures(ret > self.v)]
    async fn async_add(&self, delta: i32) -> i32 {
        struct YieldOnce(bool);
        impl Future for YieldOnce {
            type Output = ();
            fn poll(mut self: core::pin::Pin<&mut Self>, _cx: &mut core::task::Context<'_>) -> core::task::Poll<()> {
                if self.0 {
                    core::task::Poll::Ready(())
                } else {
                    self.0 = true;
                    core::task::Poll::Pending
                }
            }
        }
        YieldOnce(false).await;
        self.v + delta
    }
}

#[contract_trait]
trait Stack<T> {
    fn len(&self) -> usize;

    #[ensures(self.len() == old(self.len()) + 1)]
    fn push(&mut self, item: T);

    #[requires(self.len() > 0, "cannot pop empty stack")]
    #[ensures(self.len() == old(self.len()) - 1)]
    fn pop(&mut self) -> T;
}

struct VecStack<T>(Vec<T>);

#[contract_trait]
impl<T> Stack<T> for VecStack<T> {
    fn len(&self) -> usize {
        self.0.len()
    }

    fn push(&mut self, item: T) {
        self.0.push(item);
    }

    fn pop(&mut self) -> T {
        self.0.pop().expect("non-empty stack guaranteed by trait precondition")
    }
}

#[invariant(self.0 > 0, "port must be non-zero")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Port(u16);

#[invariant(self.0 <= 100)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Percentage(u8);

#[invariant(self.start <= self.end, "start must not exceed end")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct OrderedRange<T: PartialOrd> {
    start: T,
    end: T,
}

#[test]
fn free_function_contracts_pass() {
    assert_eq!(checked_div(10, 2), 5);
    assert_eq!(double_positive(4), 8);

    let mut n = 10;
    add_in_place(&mut n, 5);
    assert_eq!(n, 15);

    assert_eq!(clamp_early_return(-5, 0, 10), 0);
    assert_eq!(clamp_early_return(20, 0, 10), 10);
    assert_eq!(clamp_early_return(5, 0, 10), 5);

    assert_eq!(fallible_fn(3), Ok(4));
    assert_eq!(const_inc(41), 42);
    assert_eq!(destructured_pair((2, 3)), 5);
    assert_eq!(generic_count(&[1, 2, 3]), 3);
    assert_eq!(rpit_range(3).collect::<Vec<_>>(), vec![0, 1, 2]);
    assert_eq!(debug_req_fn(7), 7);
    assert_eq!(debug_ens_fn(7), 7);
    assert_eq!(test_req_fn(7), 7);
    assert_eq!(test_ens_fn(7), 7);
}

#[test]
#[should_panic(expected = "divisor must be non-zero")]
fn precondition_failure_panics_with_custom_message() {
    let _ = checked_div(10, 0);
}

#[test]
#[should_panic(expected = "x must be positive, got -3")]
fn precondition_failure_formats_message() {
    let _ = double_positive(-3);
}

#[test]
#[should_panic(expected = "Postcondition")]
fn postcondition_failure_panics() {
    #[ensures(ret > 100)]
    fn bad_post(x: i32) -> i32 {
        x
    }
    let _ = bad_post(5);
}

#[test]
fn impl_invariants_pass() {
    let mut counter = BoundedCounter::new(2, "hits");
    assert_eq!(counter.value(), 0);
    assert_eq!(*counter.tag(), "hits");
    counter.increment();
    counter.increment();
    assert_eq!(counter.consume(), 2);

    assert!(BoundedCounter::try_with_value(1, 2, ()).is_some());
    assert!(BoundedCounter::try_with_value(5, 2, ()).is_none());
    let _ = BoundedCounter::try_result(1, 2, ()).expect("within bounds");
    let _ = BoundedCounter::try_result(5, 2, ()).expect_err("out of bounds");

    let mut mi = MethodInvariant { v: 10 };
    mi.bump();
    assert_eq!(mi.check_cap(), 11);
}

#[test]
#[should_panic(expected = "Invariant (exit)")]
fn impl_invariant_exit_violation_panics() {
    let mut counter = BoundedCounter::new(2, ());
    counter.corrupt();
}

#[test]
fn trait_contracts_pass() {
    let mut s = VecStack(Vec::new());
    s.push(10);
    s.push(20);
    assert_eq!(s.pop(), 20);
    assert_eq!(s.pop(), 10);
}

#[test]
#[should_panic(expected = "cannot pop empty stack")]
fn trait_precondition_failure_panics() {
    let mut s: VecStack<i32> = VecStack(Vec::new());
    let _ = s.pop();
}

#[test]
fn refined_newtype_and_validated() {
    static DEMO_VIOLATION: upcheck::ViolationDetail = upcheck::ViolationDetail::new("Demo", "x > 0", None);

    #[derive(Debug)]
    struct Even(i32);
    impl Invariant for Even {
        fn is_valid(&self) -> bool {
            self.0 % 2 == 0
        }
    }

    let port = Port::try_new(443).expect("valid port");
    assert_eq!(*port, 443);
    assert_eq!(*Port::get(&port), 443);
    assert_eq!(*port.as_ref(), 443);
    assert!(port.is_valid());
    assert_eq!(Port::into_inner(port), 443);

    let err = Port::try_new(0).unwrap_err();
    assert_eq!(err.type_name(), "Port");
    assert_eq!(err.message(), Some("port must be non-zero"));
    assert_eq!(err.to_string(), "invariant of `Port` violated: port must be non-zero");

    let pct = Percentage::try_from(75).expect("valid percentage");
    assert_eq!(*pct, 75);
    let pct_err = Percentage::try_from(101).unwrap_err();
    assert_eq!(pct_err.message(), None);
    assert_eq!(pct_err.to_string(), "invariant of `Percentage` violated: self.0 <= 100");

    let wrapped = Validated::try_new(Port::new(80)).expect("valid");
    assert_eq!(**wrapped, 80);
    assert_eq!(*Validated::get(&wrapped), Port::new(80));
    assert_eq!(*wrapped.as_ref(), Port::new(80));
    assert_eq!(Validated::into_inner(wrapped), Port::new(80));

    let invalid_err = Validated::try_new(Even(3)).expect_err("odd number fails invariant");
    assert_eq!(invalid_err.condition(), "Invariant::is_valid");
    assert!(invalid_err.type_name().ends_with("Even"));
    assert!(format!("{invalid_err:?}").contains("Invariant::is_valid"));
    let invalid_err_2 = Validated::try_new(Even(5)).expect_err("odd number fails invariant");
    assert_eq!(invalid_err, invalid_err_2);
    {
        use core::hash::{Hash as _, Hasher as _};
        let mut h1 = std::collections::hash_map::DefaultHasher::new();
        let mut h2 = std::collections::hash_map::DefaultHasher::new();
        invalid_err.hash(&mut h1);
        invalid_err_2.hash(&mut h2);
        assert_eq!(h1.finish(), h2.finish());
    }
    let valid_even = Validated::new(Even(4));
    assert_eq!(valid_even.0, 4);

    let v = Violation::from_static(&DEMO_VIOLATION);
    assert_eq!(v.condition(), "x > 0");
    assert_eq!(v.type_name(), "Demo");
    assert_ne!(v, invalid_err);
    assert_eq!(
        core::hint::black_box(upcheck::ViolationDetail::new("Demo", "x > 0", None)),
        DEMO_VIOLATION
    );
    assert_eq!(
        core::hint::black_box(upcheck::ViolationDetail::for_type::<Even>("Invariant::is_valid", None)),
        upcheck::ViolationDetail::for_type::<Even>("Invariant::is_valid", None)
    );
    assert_eq!(size_of::<Violation>(), size_of::<&'static ()>());
    assert!(size_of::<Result<i32, Violation>>() <= 16);

    let range = OrderedRange::try_new(5u32, 10).expect("valid range");
    assert_eq!(*range.start(), 5);
    assert_eq!(*range.end(), 10);
    assert!(range.is_valid());
    let range_new = OrderedRange::new(5u32, 5);
    assert_eq!(*range_new.start(), 5);
    let range_err = OrderedRange::try_new(10u32, 5).expect_err("inverted range");
    assert_eq!(range_err.type_name(), "OrderedRange");
    assert_eq!(range_err.message(), Some("start must not exceed end"));
}

#[test]
#[should_panic(expected = "start must not exceed end")]
fn refined_named_new_panics_on_invalid() {
    let _ = OrderedRange::new(10u32, 5);
}

#[test]
#[should_panic(expected = "Invariant of")]
fn validated_new_panics_on_invalid() {
    struct AlwaysBad;
    impl Invariant for AlwaysBad {
        fn is_valid(&self) -> bool {
            false
        }
    }
    let _ = Validated::new(AlwaysBad);
}

#[test]
#[should_panic(expected = "port must be non-zero")]
fn refined_new_panics_on_invalid() {
    let _ = Port::new(0);
}

#[test]
fn async_fn_contracts_work() {
    use core::future::Future;
    use core::pin::pin;
    use core::task::{Context, Poll, Waker};

    let fut = pin!(async_inc(41));
    let waker = Waker::noop();
    let mut cx = Context::from_waker(waker);
    assert_eq!(fut.poll(&mut cx), Poll::Ready(42));

    let mi = MethodInvariant { v: 10 };
    let mut method_fut = pin!(mi.async_add(5));
    assert_eq!(method_fut.as_mut().poll(&mut cx), Poll::Pending);
    assert_eq!(method_fut.as_mut().poll(&mut cx), Poll::Ready(15));
}

// --- Early return in const fn methods and constructors ---

struct ConstBox(u32);

#[invariant(self.0 > 0)]
impl ConstBox {
    const fn bad_ctor(x: u32) -> Self {
        if x == 0 {
            return Self(0);
        }
        Self(x)
    }

    #[ensures(ret > 0)]
    const fn bad_method(&self, flag: bool) -> u32 {
        if flag {
            return 0;
        }
        self.0
    }
}

#[test]
#[should_panic(expected = "Invariant (exit)")]
fn const_fn_constructor_early_return_checks_invariant() {
    let _ = ConstBox::bad_ctor(0);
}

#[test]
#[should_panic(expected = "Postcondition")]
fn const_fn_method_early_return_checks_postcondition() {
    let b = ConstBox(5);
    let _ = b.bad_method(true);
}

// --- Outer impl<T> generics, ref param bindings, and explicit generics + impl Trait ---

struct GenericHolder<T>(T);

#[invariant(true)]
impl<T: Default + PartialEq> GenericHolder<T> {
    #[requires(flag)]
    fn make_default(flag: bool) -> T {
        T::default()
    }
}

#[expect(clippy::toplevel_ref_arg, reason = "regression test for ref parameter binding in contract macros")]
#[requires(*x > 0)]
#[ensures(ret == *x)]
fn ref_param_fn(ref x: i32) -> i32 {
    *x
}

#[requires(flag)]
fn generic_with_impl_trait<T: Copy>(flag: bool, x: T, _y: impl Copy) -> T {
    x
}

#[test]
fn cor6_fallback_cases_compile_and_pass() {
    assert_eq!(GenericHolder::<u32>::make_default(true), 0);
    assert_eq!(ref_param_fn(7), 7);
    assert_eq!(generic_with_impl_trait::<u16>(true, 42, 99u8), 42);
}

// --- #[contract_trait] generic forwarding & by-value self #[invariant] ---

#[expect(unsafe_code, reason = "test trait exercises unsafe fn forwarding in #[contract_trait]")]
#[contract_trait]
trait ExtendedTrait {
    #[requires(flag)]
    fn make<T: Default>(&self, flag: bool) -> T;

    #[requires(flag)]
    fn zeros<const N: usize>(&self, flag: bool) -> [u8; N];

    #[invariant(self.is_ok())]
    fn into_val(self) -> u32
    where
        Self: Sized;

    fn is_ok(&self) -> bool;

    #[ensures(ret > 0)]
    fn positive(&self) -> i32;

    #[requires(x > 0)]
    async fn async_double(&self, x: i32) -> i32;

    #[requires(x > 0)]
    unsafe fn unsafe_id(&self, x: i32) -> i32;
}

struct GoodExt(u32);

#[contract_trait]
impl ExtendedTrait for GoodExt {
    fn make<T: Default>(&self, _flag: bool) -> T {
        T::default()
    }

    fn zeros<const N: usize>(&self, _flag: bool) -> [u8; N] {
        [0; N]
    }

    fn into_val(self) -> u32 {
        self.0
    }

    fn is_ok(&self) -> bool {
        self.0 > 0
    }

    fn positive(&self) -> i32 {
        1
    }

    async fn async_double(&self, x: i32) -> i32 {
        core::future::ready(x * 2).await
    }

    #[expect(unsafe_code, reason = "test trait impl exercises unsafe fn forwarding")]
    unsafe fn unsafe_id(&self, x: i32) -> i32 {
        x
    }
}

struct BrokenExt(u32);

#[contract_trait]
impl ExtendedTrait for BrokenExt {
    fn make<T: Default>(&self, _flag: bool) -> T {
        T::default()
    }

    fn zeros<const N: usize>(&self, _flag: bool) -> [u8; N] {
        [0; N]
    }

    fn into_val(self) -> u32 {
        self.0
    }

    fn is_ok(&self) -> bool {
        self.0 > 0
    }

    fn positive(&self) -> i32 {
        -5
    }

    async fn async_double(&self, x: i32) -> i32 {
        core::future::ready(x * 2).await
    }

    #[expect(unsafe_code, reason = "test trait impl exercises unsafe fn forwarding")]
    unsafe fn unsafe_id(&self, x: i32) -> i32 {
        x
    }
}

#[test]
fn contract_trait_generics_invariant_async_and_unsafe_work() {
    use core::future::Future;
    use core::pin::pin;
    use core::task::{Context, Poll, Waker};

    let g = GoodExt(9);
    let val: String = g.make(true);
    assert_eq!(val, "");
    let z: [u8; 4] = g.zeros(true);
    assert_eq!(z, [0; 4]);
    assert_eq!(g.positive(), 1);

    {
        let fut = pin!(g.async_double(6));
        let waker = Waker::noop();
        let mut cx = Context::from_waker(waker);
        assert_eq!(fut.poll(&mut cx), Poll::Ready(12));
    }

    #[expect(unsafe_code, reason = "test invokes unsafe trait method to verify #[contract_trait] forwarding")]
    // SAFETY: `unsafe_id` has no memory-safety preconditions beyond the tested `x > 0` contract.
    let id = unsafe { g.unsafe_id(3) };
    assert_eq!(id, 3);
    assert_eq!(g.into_val(), 9);
}

#[test]
#[should_panic(expected = "Postcondition")]
fn trait_postcondition_failure_panics() {
    let b = BrokenExt(1);
    let _ = b.positive();
}

#[test]
#[should_panic(expected = "Invariant (entry)")]
fn trait_owned_self_invariant_failure_panics() {
    let b = BrokenExt(0);
    let _ = b.into_val();
}

// --- Runtime panic tests for debug_* and test_* contract macros ---

#[test]
#[should_panic(expected = "Precondition")]
fn debug_requires_panics_on_violation() {
    let _ = debug_req_fn(0);
}

#[test]
#[should_panic(expected = "Postcondition")]
fn debug_ensures_panics_on_violation() {
    #[debug_ensures(ret > 100)]
    fn bad_debug_ens(x: i32) -> i32 {
        x
    }
    let _ = bad_debug_ens(1);
}

#[test]
#[should_panic(expected = "Precondition")]
fn test_requires_panics_on_violation() {
    let _ = test_req_fn(0);
}

#[test]
#[should_panic(expected = "Postcondition")]
fn test_ensures_panics_on_violation() {
    #[test_ensures(ret > 100)]
    fn bad_test_ens(x: i32) -> i32 {
        x
    }
    let _ = bad_test_ens(1);
}

#[test]
#[should_panic(expected = "Invariant (entry)")]
fn debug_invariant_panics_on_violation() {
    let mut mi = MethodInvariant { v: -1 };
    mi.bump();
}

#[test]
#[should_panic(expected = "Invariant (entry)")]
fn test_invariant_panics_on_violation() {
    let mi = MethodInvariant { v: 1001 };
    let _ = mi.check_cap();
}

// --- Runtime failure paths for async, constructors, entry invariants, early returns ---

#[test]
#[should_panic(expected = "Precondition")]
fn async_fn_precondition_failure_panics_on_poll() {
    use core::future::Future;
    use core::pin::pin;
    use core::task::{Context, Waker};

    let fut = pin!(async_inc(-1));
    let waker = Waker::noop();
    let mut cx = Context::from_waker(waker);
    let _ = fut.poll(&mut cx);
}

#[test]
#[should_panic(expected = "Postcondition")]
fn async_fn_postcondition_failure_panics_on_ready() {
    use core::future::Future;
    use core::pin::pin;
    use core::task::{Context, Waker};

    #[ensures(ret > 100)]
    async fn bad_async_post(x: i32) -> i32 {
        core::future::ready(x).await
    }

    let fut = pin!(bad_async_post(1));
    let waker = Waker::noop();
    let mut cx = Context::from_waker(waker);
    let _ = fut.poll(&mut cx);
}

struct BadCtors {
    value: u32,
    max: u32,
}

#[invariant(self.value <= self.max)]
impl BadCtors {
    fn bad_direct() -> Self {
        Self { value: 10, max: 5 }
    }

    fn bad_option() -> Option<Self> {
        Some(Self { value: 10, max: 5 })
    }

    fn bad_result() -> Result<Self, &'static str> {
        Ok(Self { value: 10, max: 5 })
    }

    fn read(&self) -> u32 {
        self.value
    }

    fn touch(&mut self) {}

    fn take(self) -> u32 {
        self.value
    }
}

#[test]
#[should_panic(expected = "Invariant (exit)")]
fn constructor_direct_self_invariant_failure_panics() {
    let _ = BadCtors::bad_direct();
}

#[test]
#[should_panic(expected = "Invariant (exit)")]
fn constructor_option_self_invariant_failure_panics() {
    let _ = BadCtors::bad_option();
}

#[test]
#[should_panic(expected = "Invariant (exit)")]
fn constructor_result_self_invariant_failure_panics() {
    let _ = BadCtors::bad_result();
}

#[test]
#[should_panic(expected = "Invariant (entry)")]
fn entry_invariant_ref_failure_panics() {
    let bad = BadCtors { value: 10, max: 5 };
    let _ = bad.read();
}

#[test]
#[should_panic(expected = "Invariant (entry)")]
fn entry_invariant_ref_mut_failure_panics() {
    let mut bad = BadCtors { value: 10, max: 5 };
    bad.touch();
}

#[test]
#[should_panic(expected = "Invariant (entry)")]
fn entry_invariant_owned_failure_panics() {
    let bad = BadCtors { value: 10, max: 5 };
    let _ = bad.take();
}

#[test]
#[should_panic(expected = "Postcondition")]
fn early_return_postcondition_failure_panics() {
    #[ensures(ret > 0)]
    fn bad_early_return(flag: bool) -> i32 {
        if flag {
            return -1;
        }
        1
    }
    let _ = bad_early_return(true);
}

#[test]
#[should_panic(expected = "Postcondition")]
fn try_operator_postcondition_failure_panics() {
    #[ensures(ret.is_ok())]
    fn bad_try() -> Result<i32, &'static str> {
        let err: Result<i32, &'static str> = Err("boom");
        let _x = err?;
        Ok(1)
    }
    let _ = bad_try();
}

// --- Compile-time Send + Sync + Unpin assertions ---

#[test]
fn public_types_are_send_sync_unpin() {
    const fn assert_send_sync_unpin<T: Send + Sync + Unpin>() {}
    assert_send_sync_unpin::<Validated<u32>>();
    assert_send_sync_unpin::<Violation>();
    assert_send_sync_unpin::<upcheck::ViolationDetail>();
}

// --- Logical implication (`->`) operator in contracts and `#[refined]` ---

#[requires(flag -> x > 0, "x must be positive when flag is set")]
#[ensures(old(flag) -> ret > 0)]
fn implied_positive(flag: bool, x: i32) -> i32 {
    let _ = flag;
    x
}

#[ensures(a -> b -> ret > 0)]
fn right_assoc_implication(a: bool, b: bool, out: i32) -> i32 {
    let _ = (a, b);
    out
}

#[invariant(self.enabled -> self.limit > 0, "limit must be positive when enabled")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct OptionalLimit {
    enabled: bool,
    limit: u32,
}

#[test]
fn implication_operator_works_in_contracts_and_refined() {
    // Antecedent false: consequent is not required.
    assert_eq!(implied_positive(false, -10), -10);
    // Antecedent true and consequent true.
    assert_eq!(implied_positive(true, 5), 5);

    // Right-associativity: `a -> (b -> ret > 0)`:
    // false -> (false -> false) is true; true -> (false -> false) is true.
    assert_eq!(right_assoc_implication(false, false, -1), -1);
    assert_eq!(right_assoc_implication(true, false, -1), -1);
    assert_eq!(right_assoc_implication(true, true, 1), 1);

    let _ = OptionalLimit::try_new(false, 0).expect("disabled limit allows zero");
    let _ = OptionalLimit::try_new(true, 10).expect("enabled positive limit succeeds");
    let err = OptionalLimit::try_new(true, 0).expect_err("enabled with 0 limit must fail");
    assert_eq!(err.condition(), "self.enabled -> self.limit > 0");
}

#[test]
#[should_panic(expected = "x must be positive when flag is set")]
fn implication_precondition_failure_panics() {
    let _ = implied_positive(true, 0);
}

#[test]
#[should_panic(expected = "Postcondition")]
fn right_assoc_implication_postcondition_failure_panics() {
    let _ = right_assoc_implication(true, true, 0);
}

// --- Biconditional (`<->`), `#[modifies]`, `#[verify_*]`, `forall!`, and `exists!` ---

#[requires(a <-> b, "a and b must match")]
#[ensures(ret <-> (a && b))]
fn biconditional_fn(a: bool, b: bool) -> bool {
    a && b
}

#[modifies(x)]
#[verify_requires(*x < 100)]
fn verify_only_and_modifies(x: &mut u32) {
    *x += 1;
}

#[verify_ensures(ret > 1000)]
fn verify_ensures_only(x: u32) -> u32 {
    x
}

struct VerifyOnlyStruct(u32);

#[verify_invariant(self.0 < 10)]
impl VerifyOnlyStruct {
    fn touch(&mut self) {
        self.0 += 100;
    }
}

#[requires(forall!(|i in 0..slice.len()| slice[i] > 0))]
#[ensures(ret == exists!(|i: usize in 0..slice.len()| slice[i] == target))]
fn contains_in_positive_slice(slice: &[i32], target: i32) -> bool {
    slice.contains(&target)
}

#[test]
fn biconditional_modifies_verify_and_quantifiers_work() {
    assert!(biconditional_fn(true, true));
    assert!(!biconditional_fn(false, false));

    // Verify-only contracts do not panic at runtime even when violated.
    let mut big = 200;
    verify_only_and_modifies(&mut big);
    assert_eq!(big, 201);
    assert_eq!(verify_ensures_only(1), 1);

    let mut vs = VerifyOnlyStruct(50);
    vs.touch();
    assert_eq!(vs.0, 150);

    // Quantifiers `forall!` and `exists!` work at runtime.
    assert!(contains_in_positive_slice(&[1, 2, 3], 2));
    assert!(!contains_in_positive_slice(&[1, 2, 3], 9));
}

#[test]
#[should_panic(expected = "a and b must match")]
fn biconditional_precondition_failure_panics() {
    let _ = biconditional_fn(true, false);
}

#[test]
#[should_panic(expected = "Precondition")]
fn forall_precondition_failure_panics() {
    let _ = contains_in_positive_slice(&[1, -2, 3], 1);
}

#[test]
fn violation_detail_debug_eq_and_hash() {
    use core::hash::{Hash, Hasher};
    use std::collections::hash_map::DefaultHasher;
    use upcheck::ViolationDetail;

    fn hash_of(d: &ViolationDetail) -> u64 {
        let mut h = DefaultHasher::new();
        d.hash(&mut h);
        h.finish()
    }

    let a = ViolationDetail::new("u32", "x > 0", Some("must be positive"));
    let a_same = ViolationDetail::new("u32", "x > 0", Some("must be positive"));
    let diff_ty = ViolationDetail::new("i32", "x > 0", Some("must be positive"));
    let diff_cond = ViolationDetail::new("u32", "x >= 0", Some("must be positive"));
    let diff_msg = ViolationDetail::new("u32", "x > 0", Some("other"));

    assert_eq!(
        format!("{a:?}"),
        "ViolationDetail { type_name: \"u32\", condition: \"x > 0\", message: Some(\"must be positive\") }"
    );
    assert_eq!(a, a_same);
    assert_ne!(a, diff_ty);
    assert_ne!(a, diff_cond);
    assert_ne!(a, diff_msg);

    let empty_hash = DefaultHasher::new().finish();
    assert_ne!(hash_of(&a), empty_hash);
    assert_eq!(hash_of(&a), hash_of(&a_same));
    assert_ne!(hash_of(&a), hash_of(&diff_ty));
    assert_ne!(hash_of(&a), hash_of(&diff_cond));
    assert_ne!(hash_of(&a), hash_of(&diff_msg));
}

#[test]
fn method_inline_attributes_preserve_behavior() {
    struct SliceHolder<'a>(&'a [u64]);

    impl SliceHolder<'_> {
        #[requires(idx < self.0.len())]
        fn get_default(&self, idx: usize) -> u64 {
            self.0[idx]
        }

        #[inline]
        #[requires(idx < self.0.len())]
        fn get_inline(&self, idx: usize) -> u64 {
            self.0[idx]
        }

        #[inline(always)]
        #[requires(idx < self.0.len())]
        fn get_always(&self, idx: usize) -> u64 {
            self.0[idx]
        }

        #[inline(never)]
        #[requires(idx < self.0.len())]
        fn get_never(&self, idx: usize) -> u64 {
            self.0[idx]
        }
    }

    let holder = SliceHolder(&[10, 20, 30]);
    assert_eq!(holder.get_default(1), 20);
    assert_eq!(holder.get_inline(2), 30);
    assert_eq!(holder.get_always(0), 10);
    assert_eq!(holder.get_never(1), 20);
}

#[test]
fn callee_check_preconditions_work_standalone_and_stacked() {
    #[inline(never)]
    #[requires(callee_check, idx < slice.len(), "index out of bounds")]
    fn read_slot(slice: &[u64], idx: usize) -> u64 {
        slice[idx]
    }

    #[debug_requires(callee_check, idx < slice.len())]
    #[test_requires(callee_check, !slice.is_empty())]
    #[ensures(ret == slice[idx])]
    fn read_slot_stacked(slice: &[u64], idx: usize) -> u64 {
        slice[idx]
    }

    assert_eq!(read_slot(&[10, 20, 30], 2), 30);
    assert_eq!(read_slot_stacked(&[10, 20, 30], 1), 20);
}

#[test]
#[should_panic(expected = "index out of bounds")]
fn callee_check_precondition_failure_panics() {
    #[requires(callee_check, idx < slice.len(), "index out of bounds")]
    fn read_slot(slice: &[u64], idx: usize) -> u64 {
        slice[idx]
    }

    let _ = read_slot(&[10, 20], 5);
}

#[test]
#[should_panic(expected = "Precondition of `inc_slot` violated")]
fn callee_check_runs_before_old_capture() {
    #[requires(callee_check, idx < slice.len())]
    #[ensures(slice[idx] == old(slice[idx]) + 1)]
    fn inc_slot(slice: &mut [u64], idx: usize) {
        slice[idx] += 1;
    }

    let mut data = [10, 20];
    inc_slot(&mut data, 5);
}
