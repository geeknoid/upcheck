//! Minimal `prost` message definitions for `google.protobuf.FileDescriptorSet` with the
//! `buf.validate.field` extension (`tag = 1159`) preserved.

#![expect(
    clippy::derive_partial_eq_without_eq,
    reason = "prost::Message generated code derives PartialEq without Eq"
)]

use prost::Message;

/// Protobuf `google.protobuf.FileDescriptorSet`.
#[derive(Clone, PartialEq, Message)]
pub struct FileDescriptorSet {
    /// Files included in this descriptor set.
    #[prost(message, repeated, tag = "1")]
    pub file: Vec<FileDescriptorProto>,
}

/// Subset of `google.protobuf.FileDescriptorProto` needed for validation codegen.
#[derive(Clone, PartialEq, Message)]
pub struct FileDescriptorProto {
    /// File name.
    #[prost(string, optional, tag = "1")]
    pub name: Option<String>,
    /// Protobuf package name.
    #[prost(string, optional, tag = "2")]
    pub package: Option<String>,
    /// Top-level message definitions.
    #[prost(message, repeated, tag = "4")]
    pub message_type: Vec<DescriptorProto>,
    /// Syntax string (`"proto2"`, `"proto3"`, `"editions"`).
    #[prost(string, optional, tag = "12")]
    pub syntax: Option<String>,
}

/// Subset of `google.protobuf.DescriptorProto`.
#[derive(Clone, PartialEq, Message)]
pub struct DescriptorProto {
    /// Message name.
    #[prost(string, optional, tag = "1")]
    pub name: Option<String>,
    /// Fields of the message.
    #[prost(message, repeated, tag = "2")]
    pub field: Vec<FieldDescriptorProto>,
    /// Nested message definitions.
    #[prost(message, repeated, tag = "3")]
    pub nested_type: Vec<Self>,
    /// Message options (used to detect synthetic map entry messages).
    #[prost(message, optional, tag = "7")]
    pub options: Option<MessageOptions>,
}

/// Subset of `google.protobuf.MessageOptions`.
#[derive(Clone, PartialEq, Message)]
pub struct MessageOptions {
    /// Whether this message is a synthetic map entry.
    #[prost(bool, optional, tag = "7")]
    pub map_entry: Option<bool>,
    /// `buf.validate.message` extension (`tag = 1159`).
    #[prost(message, optional, tag = "1159")]
    pub buf_validate: Option<MessageRules>,
}

/// `buf.validate.MessageRules` (extension `1159` on `google.protobuf.MessageOptions`).
#[derive(Clone, PartialEq, Message)]
pub struct MessageRules {
    /// Whether message-level validation is disabled.
    #[prost(bool, optional, tag = "1")]
    pub disabled: Option<bool>,
    /// Message-level CEL expressions.
    #[prost(message, repeated, tag = "3")]
    pub cel: Vec<CelRule>,
}

/// `buf.validate.Rule` (CEL expression rule).
#[derive(Clone, PartialEq, Message)]
pub struct CelRule {
    /// Rule identifier.
    #[prost(string, optional, tag = "1")]
    pub id: Option<String>,
    /// Failure message.
    #[prost(string, optional, tag = "2")]
    pub message: Option<String>,
    /// CEL expression.
    #[prost(string, optional, tag = "3")]
    pub expression: Option<String>,
}

/// Subset of `google.protobuf.FieldDescriptorProto`.
#[derive(Clone, PartialEq, Message)]
pub struct FieldDescriptorProto {
    /// Field name.
    #[prost(string, optional, tag = "1")]
    pub name: Option<String>,
    /// Field label (`1` = optional, `2` = required, `3` = repeated).
    #[prost(int32, optional, tag = "4")]
    pub label: Option<i32>,
    /// Field type enum value (from `google.protobuf.FieldDescriptorProto.Type`).
    #[prost(int32, optional, tag = "5")]
    pub r#type: Option<i32>,
    /// Fully qualified type name for message/enum fields.
    #[prost(string, optional, tag = "6")]
    pub type_name: Option<String>,
    /// Field options containing `buf.validate.field`.
    #[prost(message, optional, tag = "8")]
    pub options: Option<FieldOptions>,
    /// Oneof index if this field is part of a oneof (including proto3 optional).
    #[prost(int32, optional, tag = "9")]
    pub oneof_index: Option<i32>,
    /// Whether this field is a `proto3` explicit `optional` field.
    #[prost(bool, optional, tag = "17")]
    pub proto3_optional: Option<bool>,
}

/// Subset of `google.protobuf.FieldOptions` carrying the `buf.validate.field` extension.
#[derive(Clone, PartialEq, Message)]
pub struct FieldOptions {
    /// `buf.validate.field` extension (`tag = 1159`).
    #[prost(message, optional, tag = "1159")]
    pub buf_validate: Option<FieldRules>,
}

/// `buf.validate.FieldRules` (extension `1159` on `google.protobuf.FieldOptions`).
#[derive(Clone, PartialEq, Message)]
pub struct FieldRules {
    /// Field-level CEL expressions (unsupported by static Rust codegen).
    #[prost(message, repeated, tag = "23")]
    pub cel: Vec<CelRule>,
    /// Whether the field must be present / non-default.
    #[prost(bool, optional, tag = "25")]
    pub required: Option<bool>,
    /// `buf.validate.Ignore` policy (unsupported by static Rust codegen).
    #[prost(int32, optional, tag = "27")]
    pub ignore: Option<i32>,
    /// Type-specific validation rules.
    #[prost(
        oneof = "field_rules::Type",
        tags = "1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 18, 19, 20, 21, 22"
    )]
    pub r#type: Option<field_rules::Type>,
}

/// Placeholder for unsupported `buf.validate.EnumRules`.
#[derive(Clone, PartialEq, Message)]
pub struct EnumRules {
    /// Exact constant enum value.
    #[prost(int32, optional, tag = "1")]
    pub r#const: Option<i32>,
    /// Whether only defined enum values are allowed.
    #[prost(bool, optional, tag = "2")]
    pub defined_only: Option<bool>,
}

/// Placeholder for unsupported well-known type rules (`AnyRules`, `DurationRules`, `TimestampRules`).
#[expect(
    clippy::empty_structs_with_brackets,
    reason = "prost::Message derive requires braced struct syntax"
)]
#[derive(Clone, PartialEq, Message)]
pub struct UnsupportedTypeRules {}

/// Nested oneof types for [`FieldRules`].
pub mod field_rules {
    use prost::Oneof;

    use super::{
        BoolRules, BytesRules, DoubleRules, EnumRules, Fixed32Rules, Fixed64Rules, FloatRules, Int32Rules, Int64Rules, MapRules,
        RepeatedRules, SFixed32Rules, SFixed64Rules, SInt32Rules, SInt64Rules, StringRules, UInt32Rules, UInt64Rules, UnsupportedTypeRules,
    };

    /// Type-specific `buf.validate.FieldRules` variant.
    #[derive(Clone, PartialEq, Oneof)]
    pub enum Type {
        /// Rules for `float` fields.
        #[prost(message, tag = "1")]
        Float(FloatRules),
        /// Rules for `double` fields.
        #[prost(message, tag = "2")]
        Double(DoubleRules),
        /// Rules for `int32` fields.
        #[prost(message, tag = "3")]
        Int32(Int32Rules),
        /// Rules for `int64` fields.
        #[prost(message, tag = "4")]
        Int64(Int64Rules),
        /// Rules for `uint32` fields.
        #[prost(message, tag = "5")]
        Uint32(UInt32Rules),
        /// Rules for `uint64` fields.
        #[prost(message, tag = "6")]
        Uint64(UInt64Rules),
        /// Rules for `sint32` fields.
        #[prost(message, tag = "7")]
        Sint32(SInt32Rules),
        /// Rules for `sint64` fields.
        #[prost(message, tag = "8")]
        Sint64(SInt64Rules),
        /// Rules for `fixed32` fields.
        #[prost(message, tag = "9")]
        Fixed32(Fixed32Rules),
        /// Rules for `fixed64` fields.
        #[prost(message, tag = "10")]
        Fixed64(Fixed64Rules),
        /// Rules for `sfixed32` fields.
        #[prost(message, tag = "11")]
        Sfixed32(SFixed32Rules),
        /// Rules for `sfixed64` fields.
        #[prost(message, tag = "12")]
        Sfixed64(SFixed64Rules),
        /// Rules for `bool` fields.
        #[prost(message, tag = "13")]
        Bool(BoolRules),
        /// Rules for `string` fields.
        #[prost(message, tag = "14")]
        String(StringRules),
        /// Rules for `bytes` fields.
        #[prost(message, tag = "15")]
        Bytes(BytesRules),
        /// Rules for `enum` fields (unsupported).
        #[prost(message, tag = "16")]
        Enum(EnumRules),
        /// Rules for `repeated` fields.
        #[prost(message, tag = "18")]
        Repeated(Box<RepeatedRules>),
        /// Rules for `map` fields.
        #[prost(message, tag = "19")]
        Map(Box<MapRules>),
        /// Rules for `google.protobuf.Any` fields (unsupported).
        #[prost(message, tag = "20")]
        Any(UnsupportedTypeRules),
        /// Rules for `google.protobuf.Duration` fields (unsupported).
        #[prost(message, tag = "21")]
        Duration(UnsupportedTypeRules),
        /// Rules for `google.protobuf.Timestamp` fields (unsupported).
        #[prost(message, tag = "22")]
        Timestamp(UnsupportedTypeRules),
    }
}

/// `buf.validate.FloatRules`.
#[derive(Clone, PartialEq, Message)]
pub struct FloatRules {
    /// Exact constant value.
    #[prost(float, optional, tag = "1")]
    pub r#const: Option<f32>,
    /// Strict upper bound (`<`).
    #[prost(float, optional, tag = "2")]
    pub lt: Option<f32>,
    /// Inclusive upper bound (`<=`).
    #[prost(float, optional, tag = "3")]
    pub lte: Option<f32>,
    /// Strict lower bound (`>`).
    #[prost(float, optional, tag = "4")]
    pub gt: Option<f32>,
    /// Inclusive lower bound (`>=`).
    #[prost(float, optional, tag = "5")]
    pub gte: Option<f32>,
    /// Allowed values.
    #[prost(float, repeated, tag = "6")]
    pub r#in: Vec<f32>,
    /// Disallowed values.
    #[prost(float, repeated, tag = "7")]
    pub not_in: Vec<f32>,
    /// Must be finite (not NaN or infinity).
    #[prost(bool, optional, tag = "8")]
    pub finite: Option<bool>,
}

/// `buf.validate.DoubleRules`.
#[derive(Clone, PartialEq, Message)]
pub struct DoubleRules {
    /// Exact constant value.
    #[prost(double, optional, tag = "1")]
    pub r#const: Option<f64>,
    /// Strict upper bound (`<`).
    #[prost(double, optional, tag = "2")]
    pub lt: Option<f64>,
    /// Inclusive upper bound (`<=`).
    #[prost(double, optional, tag = "3")]
    pub lte: Option<f64>,
    /// Strict lower bound (`>`).
    #[prost(double, optional, tag = "4")]
    pub gt: Option<f64>,
    /// Inclusive lower bound (`>=`).
    #[prost(double, optional, tag = "5")]
    pub gte: Option<f64>,
    /// Allowed values.
    #[prost(double, repeated, tag = "6")]
    pub r#in: Vec<f64>,
    /// Disallowed values.
    #[prost(double, repeated, tag = "7")]
    pub not_in: Vec<f64>,
    /// Must be finite (not NaN or infinity).
    #[prost(bool, optional, tag = "8")]
    pub finite: Option<bool>,
}

macro_rules! define_int_rules {
    ($name:ident, $doc:literal, $prost_ty:ident, $rust_ty:ty) => {
        #[doc = $doc]
        #[derive(Clone, PartialEq, Message)]
        pub struct $name {
            /// Exact constant value.
            #[prost($prost_ty, optional, tag = "1")]
            pub r#const: Option<$rust_ty>,
            /// Strict upper bound (`<`).
            #[prost($prost_ty, optional, tag = "2")]
            pub lt: Option<$rust_ty>,
            /// Inclusive upper bound (`<=`).
            #[prost($prost_ty, optional, tag = "3")]
            pub lte: Option<$rust_ty>,
            /// Strict lower bound (`>`).
            #[prost($prost_ty, optional, tag = "4")]
            pub gt: Option<$rust_ty>,
            /// Inclusive lower bound (`>=`).
            #[prost($prost_ty, optional, tag = "5")]
            pub gte: Option<$rust_ty>,
            /// Allowed values.
            #[prost($prost_ty, repeated, tag = "6")]
            pub r#in: Vec<$rust_ty>,
            /// Disallowed values.
            #[prost($prost_ty, repeated, tag = "7")]
            pub not_in: Vec<$rust_ty>,
        }
    };
}

define_int_rules!(Int32Rules, "`buf.validate.Int32Rules`.", int32, i32);
define_int_rules!(Int64Rules, "`buf.validate.Int64Rules`.", int64, i64);
define_int_rules!(UInt32Rules, "`buf.validate.UInt32Rules`.", uint32, u32);
define_int_rules!(UInt64Rules, "`buf.validate.UInt64Rules`.", uint64, u64);
define_int_rules!(SInt32Rules, "`buf.validate.SInt32Rules`.", sint32, i32);
define_int_rules!(SInt64Rules, "`buf.validate.SInt64Rules`.", sint64, i64);
define_int_rules!(Fixed32Rules, "`buf.validate.Fixed32Rules`.", fixed32, u32);
define_int_rules!(Fixed64Rules, "`buf.validate.Fixed64Rules`.", fixed64, u64);
define_int_rules!(SFixed32Rules, "`buf.validate.SFixed32Rules`.", sfixed32, i32);
define_int_rules!(SFixed64Rules, "`buf.validate.SFixed64Rules`.", sfixed64, i64);

/// `buf.validate.BoolRules`.
#[derive(Clone, PartialEq, Message)]
pub struct BoolRules {
    /// Exact constant value.
    #[prost(bool, optional, tag = "1")]
    pub r#const: Option<bool>,
}

/// `buf.validate.StringRules`.
#[expect(
    clippy::len_without_is_empty,
    reason = "prost::Message derives a len() accessor for the protobuf `len` field"
)]
#[derive(Clone, PartialEq, Message)]
pub struct StringRules {
    /// Exact constant string.
    #[prost(string, optional, tag = "1")]
    pub r#const: Option<String>,
    /// Minimum Unicode scalar value count.
    #[prost(uint64, optional, tag = "2")]
    pub min_len: Option<u64>,
    /// Maximum Unicode scalar value count.
    #[prost(uint64, optional, tag = "3")]
    pub max_len: Option<u64>,
    /// Minimum UTF-8 byte length.
    #[prost(uint64, optional, tag = "4")]
    pub min_bytes: Option<u64>,
    /// Maximum UTF-8 byte length.
    #[prost(uint64, optional, tag = "5")]
    pub max_bytes: Option<u64>,
    /// Regex pattern (unsupported by static Rust codegen).
    #[prost(string, optional, tag = "6")]
    pub pattern: Option<String>,
    /// Required prefix.
    #[prost(string, optional, tag = "7")]
    pub prefix: Option<String>,
    /// Required suffix.
    #[prost(string, optional, tag = "8")]
    pub suffix: Option<String>,
    /// Required substring.
    #[prost(string, optional, tag = "9")]
    pub contains: Option<String>,
    /// Allowed string values.
    #[prost(string, repeated, tag = "10")]
    pub r#in: Vec<String>,
    /// Disallowed string values.
    #[prost(string, repeated, tag = "11")]
    pub not_in: Vec<String>,
    /// Email format check (unsupported).
    #[prost(bool, optional, tag = "12")]
    pub email: Option<bool>,
    /// Hostname format check (unsupported).
    #[prost(bool, optional, tag = "13")]
    pub hostname: Option<bool>,
    /// IP address format check (unsupported).
    #[prost(bool, optional, tag = "14")]
    pub ip: Option<bool>,
    /// IPv4 address format check (unsupported).
    #[prost(bool, optional, tag = "15")]
    pub ipv4: Option<bool>,
    /// IPv6 address format check (unsupported).
    #[prost(bool, optional, tag = "16")]
    pub ipv6: Option<bool>,
    /// URI format check (unsupported).
    #[prost(bool, optional, tag = "17")]
    pub uri: Option<bool>,
    /// URI reference format check (unsupported).
    #[prost(bool, optional, tag = "18")]
    pub uri_ref: Option<bool>,
    /// Exact Unicode scalar value count.
    #[prost(uint64, optional, tag = "19")]
    pub len: Option<u64>,
    /// Exact UTF-8 byte length.
    #[prost(uint64, optional, tag = "20")]
    pub len_bytes: Option<u64>,
    /// Address format check (unsupported).
    #[prost(bool, optional, tag = "21")]
    pub address: Option<bool>,
    /// UUID format check (unsupported).
    #[prost(bool, optional, tag = "22")]
    pub uuid: Option<bool>,
    /// Disallowed substring.
    #[prost(string, optional, tag = "23")]
    pub not_contains: Option<String>,
    /// Well-known regex format (unsupported).
    #[prost(int32, optional, tag = "24")]
    pub well_known_regex: Option<i32>,
    /// Trimmed UUID format check (unsupported).
    #[prost(bool, optional, tag = "33")]
    pub tuuid: Option<bool>,
}

/// `buf.validate.BytesRules`.
#[expect(
    clippy::len_without_is_empty,
    reason = "prost::Message derives a len() accessor for the protobuf `len` field"
)]
#[derive(Clone, PartialEq, Message)]
pub struct BytesRules {
    /// Exact constant byte sequence.
    #[prost(bytes = "vec", optional, tag = "1")]
    pub r#const: Option<Vec<u8>>,
    /// Minimum byte length.
    #[prost(uint64, optional, tag = "2")]
    pub min_len: Option<u64>,
    /// Maximum byte length.
    #[prost(uint64, optional, tag = "3")]
    pub max_len: Option<u64>,
    /// Regex pattern (unsupported).
    #[prost(string, optional, tag = "4")]
    pub pattern: Option<String>,
    /// Required byte prefix.
    #[prost(bytes = "vec", optional, tag = "5")]
    pub prefix: Option<Vec<u8>>,
    /// Required byte suffix.
    #[prost(bytes = "vec", optional, tag = "6")]
    pub suffix: Option<Vec<u8>>,
    /// Allowed byte sequences.
    #[prost(bytes = "vec", repeated, tag = "8")]
    pub r#in: Vec<Vec<u8>>,
    /// Disallowed byte sequences.
    #[prost(bytes = "vec", repeated, tag = "9")]
    pub not_in: Vec<Vec<u8>>,
    /// IP bytes check (unsupported).
    #[prost(bool, optional, tag = "10")]
    pub ip: Option<bool>,
    /// IPv4 bytes check (unsupported).
    #[prost(bool, optional, tag = "11")]
    pub ipv4: Option<bool>,
    /// IPv6 bytes check (unsupported).
    #[prost(bool, optional, tag = "12")]
    pub ipv6: Option<bool>,
    /// Exact byte length.
    #[prost(uint64, optional, tag = "13")]
    pub len: Option<u64>,
    /// UUID bytes check (unsupported).
    #[prost(bool, optional, tag = "14")]
    pub uuid: Option<bool>,
}

/// `buf.validate.RepeatedRules`.
#[derive(Clone, PartialEq, Message)]
pub struct RepeatedRules {
    /// Minimum number of elements.
    #[prost(uint64, optional, tag = "1")]
    pub min_items: Option<u64>,
    /// Maximum number of elements.
    #[prost(uint64, optional, tag = "2")]
    pub max_items: Option<u64>,
    /// Whether all items must be unique.
    #[prost(bool, optional, tag = "3")]
    pub unique: Option<bool>,
    /// Per-item validation rules.
    #[prost(message, optional, tag = "4")]
    pub items: Option<FieldRules>,
}

/// `buf.validate.MapRules`.
#[derive(Clone, PartialEq, Message)]
pub struct MapRules {
    /// Minimum number of entries.
    #[prost(uint64, optional, tag = "1")]
    pub min_pairs: Option<u64>,
    /// Maximum number of entries.
    #[prost(uint64, optional, tag = "2")]
    pub max_pairs: Option<u64>,
    /// Per-key validation rules.
    #[prost(message, optional, tag = "4")]
    pub keys: Option<FieldRules>,
    /// Per-value validation rules.
    #[prost(message, optional, tag = "5")]
    pub values: Option<FieldRules>,
}
