//! Integration tests for `upcheck` contracts, invariants, traits, and refined newtypes.

#![expect(
    clippy::missing_const_for_fn,
    reason = "functions appear const-eligible only when disable_contracts strips checks"
)]

use upcheck::{
    Invariant, Validated, Violation, contract_trait, debug_ensures, debug_invariant, debug_requires, ensures, invariant, refined, requires,
    test_ensures, test_invariant, test_requires,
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
#[expect(clippy::unused_async, reason = "testing async fn contract expansion")]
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

#[refined(self.0 > 0, "port must be non-zero")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Port(u16);

#[refined(self.0 <= 100)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Percentage(u8);

#[refined(self.start <= self.end, "start must not exceed end")]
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
#[should_panic(expected = "Post-condition")]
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
    #[derive(Debug)]
    struct Even(i32);
    impl Invariant for Even {
        fn is_valid(&self) -> bool {
            self.0 % 2 == 0
        }
    }

    let port = Port::try_new(443).expect("valid port");
    assert_eq!(*port, 443);
    assert_eq!(*port.get(), 443);
    assert_eq!(*port.as_ref(), 443);
    assert!(port.is_valid());
    assert_eq!(port.into_inner(), 443);

    let err = Port::try_new(0).unwrap_err();
    assert_eq!(err.type_name(), "Port");
    assert_eq!(err.message(), Some("port must be non-zero"));
    assert!(err.to_string().contains("port must be non-zero"));

    let pct = Percentage::try_from(75).expect("valid percentage");
    assert_eq!(*pct, 75);
    let pct_err = Percentage::try_from(101).unwrap_err();
    assert_eq!(pct_err.message(), None);
    assert!(pct_err.to_string().contains("Percentage"));

    let wrapped = Validated::try_new(Port::new(80)).expect("valid");
    assert_eq!(**wrapped, 80);
    assert_eq!(*wrapped.get(), Port::new(80));
    assert_eq!(*wrapped.as_ref(), Port::new(80));
    assert_eq!(wrapped.into_inner(), Port::new(80));

    let invalid_err = Validated::try_new(Even(3)).expect_err("odd number fails invariant");
    assert_eq!(invalid_err.condition(), "Invariant::is_valid");
    let valid_even = Validated::new(Even(4));
    assert_eq!(valid_even.0, 4);

    let v = Violation::new("Demo", "x > 0", None);
    assert_eq!(v.condition(), "x > 0");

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
