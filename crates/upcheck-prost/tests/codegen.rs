//! Tests for `upcheck-prost` descriptor decoding and Rust code generation.

use core::error::Error as _;

use prost::Message as _;
use upcheck_prost::descriptor::{
    BoolRules, BytesRules, DescriptorProto, DoubleRules, FieldDescriptorProto, FieldOptions, FieldRules, FileDescriptorProto,
    FileDescriptorSet, Fixed32Rules, Fixed64Rules, FloatRules, Int32Rules, Int64Rules, MapRules, MessageOptions, RepeatedRules,
    SFixed32Rules, SFixed64Rules, SInt32Rules, SInt64Rules, StringRules, UInt32Rules, UInt64Rules, field_rules,
};
use upcheck_prost::{Config, Error};

fn field(
    name: &str,
    label: i32,
    ty: i32,
    type_name: Option<&str>,
    rules: Option<FieldRules>,
    proto3_optional: Option<bool>,
) -> FieldDescriptorProto {
    FieldDescriptorProto {
        name: Some(String::from(name)),
        label: Some(label),
        r#type: Some(ty),
        type_name: type_name.map(String::from),
        options: rules.map(|r| FieldOptions { buf_validate: Some(r) }),
        oneof_index: proto3_optional.and_then(|o| o.then_some(0)),
        proto3_optional,
    }
}

#[expect(clippy::too_many_lines, reason = "fixture builds a comprehensive multi-field protobuf descriptor")]
fn comprehensive_descriptor_set() -> FileDescriptorSet {
    let map_entry = DescriptorProto {
        name: Some(String::from("LabelsEntry")),
        field: vec![],
        nested_type: vec![],
        options: Some(MessageOptions { map_entry: Some(true) }),
    };

    let nested_msg = DescriptorProto {
        name: Some(String::from("sub_detail")),
        field: vec![field(
            "code",
            1,
            5,
            None,
            Some(FieldRules {
                required: Some(true),
                r#type: Some(field_rules::Type::Int32(Int32Rules {
                    r#const: Some(7),
                    lt: Some(10),
                    lte: Some(10),
                    gt: Some(0),
                    gte: Some(1),
                    r#in: vec![7, 8],
                    not_in: vec![9],
                })),
            }),
            None,
        )],
        nested_type: vec![],
        options: None,
    };

    let unnamed_msg = DescriptorProto {
        name: None,
        field: vec![],
        nested_type: vec![],
        options: None,
    };

    let empty_msg = DescriptorProto {
        name: Some(String::from("Empty")),
        field: vec![],
        nested_type: vec![],
        options: None,
    };

    let mut oneof_field = field(
        "choice",
        1,
        5,
        None,
        Some(FieldRules {
            required: Some(true),
            r#type: None,
        }),
        None,
    );
    oneof_field.oneof_index = Some(0);

    let untyped_field = FieldDescriptorProto {
        name: Some(String::from("untyped")),
        label: Some(1),
        r#type: None,
        type_name: None,
        options: Some(FieldOptions {
            buf_validate: Some(FieldRules {
                required: None,
                r#type: Some(field_rules::Type::Int32(Int32Rules {
                    gt: Some(0),
                    ..Default::default()
                })),
            }),
        }),
        oneof_index: None,
        proto3_optional: None,
    };

    let unnamed_field = FieldDescriptorProto {
        name: None,
        label: Some(1),
        r#type: Some(5),
        type_name: None,
        options: None,
        oneof_index: None,
        proto3_optional: None,
    };

    let main_msg = DescriptorProto {
        name: Some(String::from("CreateWidgetRequest")),
        field: vec![
            unnamed_field,
            oneof_field,
            untyped_field,
            field("notes", 1, 9, None, None, None),
            field(
                "name",
                1,
                9,
                None,
                Some(FieldRules {
                    required: Some(true),
                    r#type: Some(field_rules::Type::String(StringRules {
                        r#const: Some(String::from("w_abc")),
                        len: Some(5),
                        min_len: Some(3),
                        max_len: Some(32),
                        len_bytes: Some(5),
                        min_bytes: Some(3),
                        max_bytes: Some(32),
                        prefix: Some(String::from("w_")),
                        suffix: Some(String::from("c")),
                        contains: Some(String::from("a")),
                        not_contains: Some(String::from("z")),
                        r#in: vec![String::from("w_abc")],
                        not_in: vec![String::from("bad")],
                    })),
                }),
                None,
            ),
            field(
                "count",
                1,
                5,
                None,
                Some(FieldRules {
                    required: Some(true),
                    r#type: Some(field_rules::Type::Int32(Int32Rules {
                        gt: Some(0),
                        lte: Some(100),
                        ..Default::default()
                    })),
                }),
                None,
            ),
            field(
                "i64_v",
                1,
                3,
                None,
                Some(FieldRules {
                    required: None,
                    r#type: Some(field_rules::Type::Int64(Int64Rules {
                        gte: Some(1),
                        ..Default::default()
                    })),
                }),
                None,
            ),
            field(
                "u32_v",
                1,
                13,
                None,
                Some(FieldRules {
                    required: None,
                    r#type: Some(field_rules::Type::Uint32(UInt32Rules {
                        gte: Some(1),
                        ..Default::default()
                    })),
                }),
                None,
            ),
            field(
                "u64_v",
                1,
                4,
                None,
                Some(FieldRules {
                    required: None,
                    r#type: Some(field_rules::Type::Uint64(UInt64Rules {
                        gte: Some(1),
                        ..Default::default()
                    })),
                }),
                None,
            ),
            field(
                "s32_v",
                1,
                17,
                None,
                Some(FieldRules {
                    required: None,
                    r#type: Some(field_rules::Type::Sint32(SInt32Rules {
                        gte: Some(1),
                        ..Default::default()
                    })),
                }),
                None,
            ),
            field(
                "s64_v",
                1,
                18,
                None,
                Some(FieldRules {
                    required: None,
                    r#type: Some(field_rules::Type::Sint64(SInt64Rules {
                        gte: Some(1),
                        ..Default::default()
                    })),
                }),
                None,
            ),
            field(
                "f32_v",
                1,
                7,
                None,
                Some(FieldRules {
                    required: None,
                    r#type: Some(field_rules::Type::Fixed32(Fixed32Rules {
                        gte: Some(1),
                        ..Default::default()
                    })),
                }),
                None,
            ),
            field(
                "f64_v",
                1,
                6,
                None,
                Some(FieldRules {
                    required: None,
                    r#type: Some(field_rules::Type::Fixed64(Fixed64Rules {
                        gte: Some(1),
                        ..Default::default()
                    })),
                }),
                None,
            ),
            field(
                "sf32_v",
                1,
                15,
                None,
                Some(FieldRules {
                    required: None,
                    r#type: Some(field_rules::Type::Sfixed32(SFixed32Rules {
                        gte: Some(1),
                        ..Default::default()
                    })),
                }),
                None,
            ),
            field(
                "sf64_v",
                1,
                16,
                None,
                Some(FieldRules {
                    required: None,
                    r#type: Some(field_rules::Type::Sfixed64(SFixed64Rules {
                        gte: Some(1),
                        ..Default::default()
                    })),
                }),
                None,
            ),
            field(
                "weight",
                1,
                2,
                None,
                Some(FieldRules {
                    required: Some(true),
                    r#type: Some(field_rules::Type::Float(FloatRules {
                        r#const: Some(1.5),
                        lt: Some(10.0),
                        lte: Some(10.0),
                        gt: Some(0.0),
                        gte: Some(0.0),
                        r#in: vec![1.5],
                        not_in: vec![2.0],
                        finite: Some(true),
                    })),
                }),
                None,
            ),
            field(
                "ratio",
                1,
                1,
                None,
                Some(FieldRules {
                    required: None,
                    r#type: Some(field_rules::Type::Double(DoubleRules {
                        r#const: Some(0.5),
                        lt: Some(1.0),
                        lte: Some(1.0),
                        gt: Some(0.0),
                        gte: Some(0.0),
                        r#in: vec![0.5],
                        not_in: vec![0.9],
                        finite: Some(true),
                    })),
                }),
                None,
            ),
            field(
                "active",
                1,
                8,
                None,
                Some(FieldRules {
                    required: Some(true),
                    r#type: Some(field_rules::Type::Bool(BoolRules { r#const: Some(true) })),
                }),
                None,
            ),
            field(
                "token",
                1,
                12,
                None,
                Some(FieldRules {
                    required: None,
                    r#type: Some(field_rules::Type::Bytes(BytesRules {
                        r#const: Some(vec![1, 2]),
                        len: Some(2),
                        min_len: Some(1),
                        max_len: Some(4),
                        prefix: Some(vec![1]),
                        suffix: Some(vec![2]),
                        r#in: vec![vec![1, 2]],
                        not_in: vec![vec![3]],
                    })),
                }),
                None,
            ),
            field(
                "tags",
                3,
                9,
                None,
                Some(FieldRules {
                    required: Some(true),
                    r#type: Some(field_rules::Type::Repeated(Box::new(RepeatedRules {
                        min_items: Some(1),
                        max_items: Some(5),
                        unique: Some(true),
                        items: Some(FieldRules {
                            required: None,
                            r#type: Some(field_rules::Type::String(StringRules {
                                r#const: Some(String::from("ok")),
                                min_len: Some(1),
                                ..Default::default()
                            })),
                        }),
                    }))),
                }),
                None,
            ),
            field(
                "labels",
                3,
                11,
                Some(".acme.v1.CreateWidgetRequest.LabelsEntry"),
                Some(FieldRules {
                    required: Some(true),
                    r#type: Some(field_rules::Type::Map(Box::new(MapRules {
                        min_pairs: Some(1),
                        max_pairs: Some(10),
                        keys: Some(FieldRules {
                            required: None,
                            r#type: Some(field_rules::Type::String(StringRules {
                                r#const: Some(String::from("k")),
                                min_len: Some(1),
                                ..Default::default()
                            })),
                        }),
                        values: Some(FieldRules {
                            required: None,
                            r#type: Some(field_rules::Type::String(StringRules {
                                r#const: Some(String::from("v")),
                                ..Default::default()
                            })),
                        }),
                    }))),
                }),
                None,
            ),
            // Repeated message with no type_name (exercises non-map repeated message path).
            field(
                "extras",
                3,
                11,
                None,
                Some(FieldRules {
                    required: Some(true),
                    r#type: None,
                }),
                None,
            ),
            // Optional message field with required = true.
            field(
                "detail",
                1,
                11,
                Some(".acme.v1.CreateWidgetRequest.sub_detail"),
                Some(FieldRules {
                    required: Some(true),
                    r#type: None,
                }),
                None,
            ),
            // proto3 optional string field with const rule (exercises is_ref_slice=false).
            field(
                "opt_label",
                1,
                9,
                None,
                Some(FieldRules {
                    required: None,
                    r#type: Some(field_rules::Type::String(StringRules {
                        r#const: Some(String::from("lbl")),
                        ..Default::default()
                    })),
                }),
                Some(true),
            ),
            // proto3 optional scalar field with rule.
            field(
                "opt_count",
                1,
                5,
                None,
                Some(FieldRules {
                    required: None,
                    r#type: Some(field_rules::Type::Int32(Int32Rules {
                        gt: Some(0),
                        ..Default::default()
                    })),
                }),
                Some(true),
            ),
            // Non-scalar enum field (unknown to accessor builder) with required = true.
            field(
                "kind",
                1,
                14,
                None,
                Some(FieldRules {
                    required: Some(true),
                    r#type: None,
                }),
                None,
            ),
            // Rust keyword field name & camelCase starting with 1 lowercase letter (`aB`).
            field(
                "type",
                1,
                9,
                None,
                Some(FieldRules {
                    required: Some(true),
                    r#type: None,
                }),
                None,
            ),
            field(
                "aB",
                1,
                5,
                None,
                Some(FieldRules {
                    required: Some(true),
                    r#type: None,
                }),
                None,
            ),
        ],
        nested_type: vec![map_entry, nested_msg],
        options: None,
    };

    // Proto2 file with empty package to cover proto2 optionality, empty rules, and `_.upcheck.rs`.
    let proto2_msg = DescriptorProto {
        name: Some(String::from("Legacy")),
        field: vec![
            field(
                "opt_val",
                1,
                5,
                None,
                Some(FieldRules {
                    required: Some(true),
                    r#type: Some(field_rules::Type::Int32(Int32Rules {
                        gte: Some(0),
                        ..Default::default()
                    })),
                }),
                None,
            ),
            field(
                "opt_empty_rules",
                1,
                5,
                None,
                Some(FieldRules {
                    required: None,
                    r#type: Some(field_rules::Type::Int32(Int32Rules::default())),
                }),
                None,
            ),
            field(
                "empty_float",
                1,
                2,
                None,
                Some(FieldRules {
                    required: None,
                    r#type: Some(field_rules::Type::Float(FloatRules::default())),
                }),
                None,
            ),
            field(
                "empty_double",
                1,
                1,
                None,
                Some(FieldRules {
                    required: None,
                    r#type: Some(field_rules::Type::Double(DoubleRules::default())),
                }),
                None,
            ),
            field(
                "empty_bool",
                1,
                8,
                None,
                Some(FieldRules {
                    required: None,
                    r#type: Some(field_rules::Type::Bool(BoolRules::default())),
                }),
                None,
            ),
            field(
                "empty_string",
                1,
                9,
                None,
                Some(FieldRules {
                    required: None,
                    r#type: Some(field_rules::Type::String(StringRules::default())),
                }),
                None,
            ),
            field(
                "empty_bytes",
                1,
                12,
                None,
                Some(FieldRules {
                    required: None,
                    r#type: Some(field_rules::Type::Bytes(BytesRules::default())),
                }),
                None,
            ),
            field(
                "empty_repeated",
                3,
                9,
                None,
                Some(FieldRules {
                    required: None,
                    r#type: Some(field_rules::Type::Repeated(Box::new(RepeatedRules {
                        items: Some(FieldRules {
                            required: None,
                            r#type: Some(field_rules::Type::String(StringRules::default())),
                        }),
                        ..Default::default()
                    }))),
                }),
                None,
            ),
            field(
                "empty_repeated_none",
                3,
                9,
                None,
                Some(FieldRules {
                    required: None,
                    r#type: Some(field_rules::Type::Repeated(Box::default())),
                }),
                None,
            ),
            field(
                "empty_map",
                3,
                11,
                None,
                Some(FieldRules {
                    required: None,
                    r#type: Some(field_rules::Type::Map(Box::new(MapRules {
                        keys: Some(FieldRules {
                            required: None,
                            r#type: Some(field_rules::Type::String(StringRules::default())),
                        }),
                        values: Some(FieldRules {
                            required: None,
                            r#type: Some(field_rules::Type::Int32(Int32Rules::default())),
                        }),
                        ..Default::default()
                    }))),
                }),
                None,
            ),
            field(
                "empty_map_none",
                3,
                11,
                None,
                Some(FieldRules {
                    required: None,
                    r#type: Some(field_rules::Type::Map(Box::default())),
                }),
                None,
            ),
        ],
        nested_type: vec![],
        options: None,
    };

    // Proto3 message with empty scalar rules (exercises accessor builder returning None).
    let empty_rules_proto3 = DescriptorProto {
        name: Some(String::from("EmptyRules")),
        field: vec![field(
            "x",
            1,
            5,
            None,
            Some(FieldRules {
                required: None,
                r#type: Some(field_rules::Type::Int32(Int32Rules::default())),
            }),
            None,
        )],
        nested_type: vec![],
        options: None,
    };

    FileDescriptorSet {
        file: vec![
            FileDescriptorProto {
                name: Some(String::from("acme/v1/widget.proto")),
                package: Some(String::from("acme.v1")),
                message_type: vec![main_msg, empty_msg, empty_rules_proto3, unnamed_msg],
                syntax: Some(String::from("proto3")),
            },
            FileDescriptorProto {
                name: Some(String::from("legacy.proto")),
                package: None,
                message_type: vec![proto2_msg],
                syntax: Some(String::from("proto2")),
            },
        ],
    }
}

#[test]
fn roundtrips_descriptor_and_generates_invariants_and_accessors() {
    let fds = comprehensive_descriptor_set();
    let encoded = fds.encode_to_vec();

    let generated = Config::default()
        .upcheck_path("::my_upcheck")
        .generate_from_descriptor_bytes(&encoded)
        .expect("decode and generate");

    let code = generated.get("acme.v1").expect("package acme.v1");
    insta::assert_snapshot!("codegen_acme_v1", code);

    let root_pkg = generated.get("").expect("empty package");
    insta::assert_snapshot!("codegen_root_pkg", root_pkg);

    // Also verify Config::default() directly (default upcheck_path and emit_validated_accessors).
    let default_gen = Config::default().generate_from_descriptor_set(&fds);
    let default_code = default_gen.get("acme.v1").expect("package acme.v1");
    assert!(default_code.contains("impl ::upcheck::Invariant for CreateWidgetRequest"));
    assert!(default_code.contains("pub trait CreateWidgetRequestValidatedExt"));
}

#[test]
fn can_disable_validated_accessors() {
    let fds = comprehensive_descriptor_set();
    let generated = Config::new().emit_validated_accessors(false).generate_from_descriptor_set(&fds);

    let code = generated.get("acme.v1").expect("package acme.v1");
    assert!(code.contains("impl ::upcheck::Invariant for CreateWidgetRequest"));
    assert!(!code.contains("ValidatedExt"));
}

#[test]
fn writes_generated_files_to_disk_and_handles_errors() {
    let fds = comprehensive_descriptor_set();
    let tmp = std::env::temp_dir().join("upcheck_prost_test");
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).expect("create temp dir");

    let desc_path = tmp.join("fds.bin");
    std::fs::write(&desc_path, fds.encode_to_vec()).expect("write fds");

    Config::new()
        .generate_from_descriptor_file(&desc_path, &tmp)
        .expect("generate files");

    let out = std::fs::read_to_string(tmp.join("acme.v1.upcheck.rs")).expect("read generated");
    assert!(out.contains("impl ::upcheck::Invariant for CreateWidgetRequest"));
    let root_out = std::fs::read_to_string(tmp.join("_.upcheck.rs")).expect("read root generated");
    assert!(root_out.contains("impl ::upcheck::Invariant for Legacy"));

    // Exercise Error::Io Display + source.
    let io_err = Config::new()
        .generate_from_descriptor_file(tmp.join("does_not_exist.bin"), &tmp)
        .expect_err("missing file should error");
    assert!(matches!(io_err, Error::Io(_)));
    assert!(io_err.to_string().contains("I/O error"));
    assert!(io_err.source().is_some());

    // Exercise Error::Decode via generate_from_descriptor_file.
    let bad_desc = tmp.join("bad.bin");
    std::fs::write(&bad_desc, [0xFF, 0xFF, 0xFF]).expect("write bad fds");
    let bad_file_err = Config::new()
        .generate_from_descriptor_file(&bad_desc, &tmp)
        .expect_err("corrupt descriptor file should error");
    assert!(matches!(bad_file_err, Error::Decode(_)));

    // Exercise Error::Io on create_dir_all when out_dir is an existing regular file.
    let dir_err = Config::new()
        .generate_from_descriptor_file(&desc_path, &desc_path)
        .expect_err("out_dir pointing to a file should error");
    assert!(matches!(dir_err, Error::Io(_)));

    // Exercise Error::Decode Display + source.
    let decode_err = Config::new()
        .generate_from_descriptor_bytes(&[0xFF, 0xFF, 0xFF])
        .expect_err("invalid protobuf bytes should error");
    assert!(matches!(decode_err, Error::Decode(_)));
    assert!(decode_err.to_string().contains("decode error"));
    assert!(decode_err.source().is_some());

    let _ = std::fs::remove_dir_all(&tmp);
}
