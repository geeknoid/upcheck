//! Integration tests for validating `serde` support on `#[refined]` and `Validated<T>`.

#![cfg(feature = "serde")]

use serde::{Deserialize, Serialize};
use upcheck::{Invariant, Validated, refined};

#[refined(serde, self.0 > 0, "port must be non-zero")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Port(u16);

#[refined(serde, self.start <= self.end, "start must not exceed end")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct OrderedRange<T: PartialOrd> {
    start: T,
    end: T,
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Even(i32);

impl Invariant for Even {
    fn is_valid(&self) -> bool {
        self.0 % 2 == 0
    }
}

// Verify that a `#[refined]` struct wrapping a non-serde type still compiles under `feature = "serde"`.
#[derive(Debug, PartialEq, Eq)]
struct NonSerde(u32);

#[refined(self.0.0 > 0)]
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
    assert_eq!(ns.get().0, 1);
}
