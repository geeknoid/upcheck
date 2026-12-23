//! Integration tests for `#[unsafe_requires]`.

#![cfg_attr(
    feature = "disable_contracts",
    expect(
        clippy::missing_const_for_fn,
        reason = "functions appear const-eligible only when disable_contracts strips checks"
    )
)]

use upcheck::unsafe_requires;

#[unsafe_requires(idx < slice.len(), "index out of bounds")]
#[ensures(ret == slice[idx])]
#[inline(never)]
fn checked_index(slice: &[u64], idx: usize) -> u64 {
    slice[idx]
}

struct Table<'a>(&'a [u64]);

impl Table<'_> {
    #[unsafe_requires(idx < self.0.len())]
    #[inline(never)]
    fn get(&self, idx: usize) -> u64 {
        self.0[idx]
    }
}

#[test]
fn unsafe_requires_free_fn_and_method_pass() {
    let data = [10, 20, 30, 40];
    for i in 0..data.len() {
        assert_eq!(checked_index(&data, i), data[i]);
    }

    let table = Table(&data);
    assert_eq!(table.get(2), 30);
}

#[test]
#[should_panic(expected = "index out of bounds")]
fn unsafe_requires_panics_in_stub_before_entering_body() {
    let data = [10, 20];
    let _ = checked_index(&data, 5);
}
