//! Integration tests for validating `serde` support on `#[invariant]` structs and `Validated<T>`.

#![cfg(feature = "serde")]

use serde::{Deserialize, Serialize};
use upcheck::{Invariant, Validated, invariant};

#[invariant(serde, self.0 > 0, "port must be non-zero")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Port(u16);

#[invariant(serde, self.start <= self.end, "start must not exceed end")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct OrderedRange<T: PartialOrd> {
    start: T,
    end: T,
}

#[derive(Debug, PartialEq, Eq)]
struct Even(i32);

impl Serialize for Even {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.0.serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Even {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        i32::deserialize(deserializer).map(Self)
    }
}

impl Invariant for Even {
    fn is_valid(&self) -> bool {
        self.0 % 2 == 0
    }
}

// Verify that a `#[refined]` struct wrapping a non-serde type still compiles under `feature = "serde"`.
#[derive(Debug, PartialEq, Eq)]
struct NonSerde(u32);

#[invariant(self.0.0 > 0)]
#[derive(Debug, PartialEq, Eq)]
struct RefinedNonSerde(NonSerde);

#[test]
fn refined_tuple_serde_roundtrips_and_rejects_invalid() {
    let port = Port::new(8080);
    let json = serde_json::to_string(&port).expect("serialize port");
    assert_eq!(json, "8080");

    let decoded: Port = serde_json::from_str(&json).expect("deserialize valid port");
    assert_eq!(decoded, port);

    let err = serde_json::from_str::<Port>("0").expect_err("port 0 must fail deserialization");
    assert!(err.to_string().contains("port must be non-zero"));
}

#[test]
fn refined_named_serde_roundtrips_and_rejects_invalid() {
    let range = OrderedRange::new(10u32, 20);
    let json = serde_json::to_string(&range).expect("serialize range");
    let decoded: OrderedRange<u32> = serde_json::from_str(&json).expect("deserialize valid range");
    assert_eq!(decoded, range);

    let err = serde_json::from_str::<OrderedRange<u32>>(r#"{"start":20,"end":10}"#).expect_err("inverted range must fail deserialization");
    assert!(err.to_string().contains("start must not exceed end"));
}

#[test]
fn validated_serde_roundtrips_and_rejects_invalid() {
    let v = Validated::new(Even(42));
    let json = serde_json::to_string(&v).expect("serialize validated");
    assert_eq!(json, "42");

    let decoded: Validated<Even> = serde_json::from_str(&json).expect("deserialize valid");
    assert_eq!(decoded, v);

    let err = serde_json::from_str::<Validated<Even>>("7").expect_err("odd number must fail");
    assert!(err.to_string().contains("Invariant::is_valid"));

    let parse_err = serde_json::from_str::<Validated<Even>>("\"not_an_int\"").expect_err("type mismatch must fail");
    assert_ne!(parse_err.to_string(), "");

    // Also exercise the non-serde refined struct so it isn't dead code.
    let ns = RefinedNonSerde::new(NonSerde(1));
    assert_eq!(RefinedNonSerde::get(&ns).0, 1);
}

#[invariant(serde, !self.name.is_empty(), "label must not be empty")]
#[derive(Debug, PartialEq, Eq)]
struct Label<'a> {
    name: &'a str,
}

#[invariant(serde, !self.0.is_empty(), "items must not be empty")]
#[derive(Debug, PartialEq, Eq)]
struct NonEmptyItems<T>(Vec<T>)
where
    T: Clone;

#[test]
fn refined_serde_generic_lifetimes_and_where_clauses() {
    let label = Label::new("alpha");
    let json = serde_json::to_string(&label).expect("serialize label");
    assert_eq!(json, r#"{"name":"alpha"}"#);

    let decoded: Label<'_> = serde_json::from_str(&json).expect("deserialize borrowed label");
    assert_eq!(decoded, label);

    // Unknown fields are ignored, matching serde_derive defaults.
    let with_extra: Label<'_> = serde_json::from_str(r#"{"extra":123,"name":"beta"}"#).expect("ignore unknown field");
    assert_eq!(*with_extra.name(), "beta");

    // Sequence representation is also supported.
    let from_seq: Label<'_> = serde_json::from_str(r#"["gamma"]"#).expect("deserialize from seq");
    assert_eq!(*from_seq.name(), "gamma");

    let empty_err = serde_json::from_str::<Label<'_>>(r#"{"name":""}"#).expect_err("empty label must fail");
    assert!(empty_err.to_string().contains("label must not be empty"));

    let dup_err = serde_json::from_str::<Label<'_>>(r#"{"name":"a","name":"b"}"#).expect_err("duplicate field must fail");
    assert!(dup_err.to_string().contains("duplicate field"));

    let missing_err = serde_json::from_str::<Label<'_>>("{}").expect_err("missing field must fail");
    assert!(missing_err.to_string().contains("missing field"));

    let items = NonEmptyItems::new(vec![1u32, 2, 3]);
    let items_json = serde_json::to_string(&items).expect("serialize where-clause tuple");
    let items_dec: NonEmptyItems<u32> = serde_json::from_str(&items_json).expect("deserialize where-clause tuple");
    assert_eq!(items_dec, items);

    let empty_items_err = serde_json::from_str::<NonEmptyItems<u32>>("[]").expect_err("empty items must fail");
    assert!(empty_items_err.to_string().contains("items must not be empty"));
}
