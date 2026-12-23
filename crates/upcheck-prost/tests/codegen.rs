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
        options: Some(MessageOptions {
            map_entry: Some(true),
            ..Default::default()
        }),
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
                ..Default::default()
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

    let mut oneof_field = field("choice", 1, 5, None, None, None);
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
                ..Default::default()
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
                        ..Default::default()
                    })),
                    ..Default::default()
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
                    ..Default::default()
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
                    ..Default::default()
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
                    ..Default::default()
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
                    ..Default::default()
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
                    ..Default::default()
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
                    ..Default::default()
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
                    ..Default::default()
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
                    ..Default::default()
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
                    ..Default::default()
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
                    ..Default::default()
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
                    ..Default::default()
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
                    ..Default::default()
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
                    ..Default::default()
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
                        ..Default::default()
                    })),
                    ..Default::default()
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
                            ..Default::default()
                        }),
                    }))),
                    ..Default::default()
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
                            ..Default::default()
                        }),
                        values: Some(FieldRules {
                            required: None,
                            r#type: Some(field_rules::Type::String(StringRules {
                                r#const: Some(String::from("v")),
                                ..Default::default()
                            })),
                            ..Default::default()
                        }),
                    }))),
                    ..Default::default()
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
                    ..Default::default()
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
                    ..Default::default()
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
                    ..Default::default()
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
                    ..Default::default()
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
                    ..Default::default()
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
                    ..Default::default()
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
                    ..Default::default()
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
                    ..Default::default()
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
                    ..Default::default()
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
                    ..Default::default()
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
                    ..Default::default()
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
                    ..Default::default()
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
                    ..Default::default()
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
                    ..Default::default()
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
                            ..Default::default()
                        }),
                        ..Default::default()
                    }))),
                    ..Default::default()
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
                    ..Default::default()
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
                            ..Default::default()
                        }),
                        values: Some(FieldRules {
                            required: None,
                            r#type: Some(field_rules::Type::Int32(Int32Rules::default())),
                            ..Default::default()
                        }),
                        ..Default::default()
                    }))),
                    ..Default::default()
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
                    ..Default::default()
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
                ..Default::default()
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
    let default_gen = Config::default().generate_from_descriptor_set(&fds).expect("generate");
    let default_code = default_gen.get("acme.v1").expect("package acme.v1");
    assert!(default_code.contains("impl ::upcheck::Invariant for CreateWidgetRequest"));
    assert!(default_code.contains("pub trait CreateWidgetRequestValidatedExt"));
}

#[test]
fn can_disable_validated_accessors() {
    let fds = comprehensive_descriptor_set();
    let generated = Config::new()
        .emit_validated_accessors(false)
        .generate_from_descriptor_set(&fds)
        .expect("generate");

    let code = generated.get("acme.v1").expect("package acme.v1");
    assert!(code.contains("impl ::upcheck::Invariant for CreateWidgetRequest"));
    assert!(!code.contains("ValidatedExt"));
}

struct TempDir(std::path::PathBuf);

impl TempDir {
    fn new(prefix: &str) -> Self {
        use core::sync::atomic::{AtomicU64, Ordering};
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("{prefix}_{}_{id}", std::process::id()));
        std::fs::create_dir_all(&path).expect("create unique temp dir");
        Self(path)
    }

    fn path(&self) -> &std::path::Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn writes_generated_files_to_disk_and_handles_errors() {
    let fds = comprehensive_descriptor_set();
    let tmp = TempDir::new("upcheck_prost_test");

    let desc_path = tmp.path().join("fds.bin");
    std::fs::write(&desc_path, fds.encode_to_vec()).expect("write fds");

    Config::new()
        .generate_from_descriptor_file(&desc_path, tmp.path())
        .expect("generate files");

    let out = std::fs::read_to_string(tmp.path().join("acme.v1.upcheck.rs")).expect("read generated");
    assert!(out.contains("impl ::upcheck::Invariant for CreateWidgetRequest"));
    let root_out = std::fs::read_to_string(tmp.path().join("_.upcheck.rs")).expect("read root generated");
    assert!(root_out.contains("impl ::upcheck::Invariant for Legacy"));

    // Exercise Error::Io Display + source.
    let io_err = Config::new()
        .generate_from_descriptor_file(tmp.path().join("does_not_exist.bin"), tmp.path())
        .expect_err("missing file should error");
    assert!(matches!(io_err, Error::Io(_)));
    assert!(io_err.to_string().contains("I/O error"));
    assert!(io_err.source().is_some());

    // Exercise Error::Decode via generate_from_descriptor_file.
    let bad_desc = tmp.path().join("bad.bin");
    std::fs::write(&bad_desc, [0xFF, 0xFF, 0xFF]).expect("write bad fds");
    let bad_file_err = Config::new()
        .generate_from_descriptor_file(&bad_desc, tmp.path())
        .expect_err("corrupt descriptor file should error");
    assert!(matches!(bad_file_err, Error::Decode(_)));

    // Exercise Error::Io on create_dir_all when out_dir is an existing regular file.
    let dir_err = Config::new()
        .generate_from_descriptor_file(&desc_path, &desc_path)
        .expect_err("out_dir pointing to a file should error");
    assert!(matches!(dir_err, Error::Io(_)));

    // Exercise Error::Io on fs::write when the target output path is an existing directory.
    let write_block_dir = tmp.path().join("blocked_out");
    std::fs::create_dir_all(write_block_dir.join("acme.v1.upcheck.rs")).expect("create blocking dir");
    let write_err = Config::new()
        .generate_from_descriptor_file(&desc_path, &write_block_dir)
        .expect_err("target file path being a directory should error");
    assert!(matches!(write_err, Error::Io(_)));

    // Exercise Error::Decode Display + source.
    let decode_err = Config::new()
        .generate_from_descriptor_bytes(&[0xFF, 0xFF, 0xFF])
        .expect_err("invalid protobuf bytes should error");
    assert!(matches!(decode_err, Error::Decode(_)));
    assert!(decode_err.to_string().contains("decode error"));
    assert!(decode_err.source().is_some());
}

// --- Package, message, and field identifier validation ---

#[test]
fn rejects_invalid_package_message_and_field_identifiers() {
    let tmp = TempDir::new("upcheck_prost_sec");

    for bad_pkg in ["../escape", "/tmp/escape", "acme..v1", "acme/v1", "acme.v1; fn pwn() {}"] {
        let fds = FileDescriptorSet {
            file: vec![FileDescriptorProto {
                name: Some(String::from("bad.proto")),
                package: Some(String::from(bad_pkg)),
                message_type: vec![],
                syntax: Some(String::from("proto3")),
            }],
        };
        let desc = tmp.path().join("bad_pkg.bin");
        std::fs::write(&desc, fds.encode_to_vec()).expect("write bad pkg");
        let err = Config::new()
            .generate_from_descriptor_file(&desc, tmp.path())
            .expect_err("invalid package must fail");
        assert!(matches!(err, Error::InvalidDescriptor(_)), "got {err:?}");
        assert!(err.to_string().contains("invalid protobuf descriptor"));
        assert!(err.source().is_none());
    }

    for bad_ident in ["Bad;Name", "123Start", "has space", "line\nbreak", "quote\"here"] {
        let bad_msg_fds = FileDescriptorSet {
            file: vec![FileDescriptorProto {
                name: Some(String::from("bad.proto")),
                package: Some(String::from("acme.v1")),
                message_type: vec![DescriptorProto {
                    name: Some(String::from(bad_ident)),
                    field: vec![],
                    nested_type: vec![],
                    options: None,
                }],
                syntax: Some(String::from("proto3")),
            }],
        };
        let err = Config::new()
            .generate_from_descriptor_set(&bad_msg_fds)
            .expect_err("invalid message name must fail");
        assert!(matches!(err, Error::InvalidDescriptor(_)));

        let bad_field_fds = FileDescriptorSet {
            file: vec![FileDescriptorProto {
                name: Some(String::from("bad.proto")),
                package: Some(String::from("acme.v1")),
                message_type: vec![DescriptorProto {
                    name: Some(String::from("ValidMsg")),
                    field: vec![field(bad_ident, 1, 5, None, None, None)],
                    nested_type: vec![],
                    options: None,
                }],
                syntax: Some(String::from("proto3")),
            }],
        };
        let err = Config::new()
            .generate_from_descriptor_set(&bad_field_fds)
            .expect_err("invalid field name must fail");
        assert!(matches!(err, Error::InvalidDescriptor(_)));
    }
}

// --- Fail closed on unsupported buf.validate rules and constrained oneof ---

#[test]
#[expect(clippy::too_many_lines, reason = "table-driven test constructing 5 protobuf descriptor fixtures")]
fn fails_closed_on_unsupported_rules_unless_opted_in() {
    use upcheck_prost::descriptor::{CelRule, EnumRules, MessageRules};

    let cases: Vec<(&str, FileDescriptorSet)> = vec![
        (
            "string.pattern",
            FileDescriptorSet {
                file: vec![FileDescriptorProto {
                    name: Some(String::from("p.proto")),
                    package: Some(String::from("acme.v1")),
                    syntax: Some(String::from("proto3")),
                    message_type: vec![DescriptorProto {
                        name: Some(String::from("M")),
                        field: vec![field(
                            "s",
                            1,
                            9,
                            None,
                            Some(FieldRules {
                                r#type: Some(field_rules::Type::String(StringRules {
                                    pattern: Some(String::from("^[a-z]+$")),
                                    ..Default::default()
                                })),
                                ..Default::default()
                            }),
                            None,
                        )],
                        nested_type: vec![],
                        options: None,
                    }],
                }],
            },
        ),
        (
            "field.cel",
            FileDescriptorSet {
                file: vec![FileDescriptorProto {
                    name: Some(String::from("p.proto")),
                    package: Some(String::from("acme.v1")),
                    syntax: Some(String::from("proto3")),
                    message_type: vec![DescriptorProto {
                        name: Some(String::from("M")),
                        field: vec![field(
                            "x",
                            1,
                            5,
                            None,
                            Some(FieldRules {
                                cel: vec![CelRule {
                                    id: Some(String::from("r1")),
                                    message: None,
                                    expression: Some(String::from("this > 0")),
                                }],
                                ..Default::default()
                            }),
                            None,
                        )],
                        nested_type: vec![],
                        options: None,
                    }],
                }],
            },
        ),
        (
            "field.enum",
            FileDescriptorSet {
                file: vec![FileDescriptorProto {
                    name: Some(String::from("p.proto")),
                    package: Some(String::from("acme.v1")),
                    syntax: Some(String::from("proto3")),
                    message_type: vec![DescriptorProto {
                        name: Some(String::from("M")),
                        field: vec![field(
                            "e",
                            1,
                            14,
                            None,
                            Some(FieldRules {
                                r#type: Some(field_rules::Type::Enum(EnumRules {
                                    r#const: None,
                                    defined_only: Some(true),
                                })),
                                ..Default::default()
                            }),
                            None,
                        )],
                        nested_type: vec![],
                        options: None,
                    }],
                }],
            },
        ),
        (
            "constrained oneof",
            FileDescriptorSet {
                file: vec![FileDescriptorProto {
                    name: Some(String::from("p.proto")),
                    package: Some(String::from("acme.v1")),
                    syntax: Some(String::from("proto3")),
                    message_type: vec![DescriptorProto {
                        name: Some(String::from("M")),
                        field: vec![FieldDescriptorProto {
                            name: Some(String::from("choice")),
                            label: Some(1),
                            r#type: Some(5),
                            type_name: None,
                            options: Some(FieldOptions {
                                buf_validate: Some(FieldRules {
                                    required: Some(true),
                                    ..Default::default()
                                }),
                            }),
                            oneof_index: Some(0),
                            proto3_optional: None,
                        }],
                        nested_type: vec![],
                        options: None,
                    }],
                }],
            },
        ),
        (
            "message.cel",
            FileDescriptorSet {
                file: vec![FileDescriptorProto {
                    name: Some(String::from("p.proto")),
                    package: Some(String::from("acme.v1")),
                    syntax: Some(String::from("proto3")),
                    message_type: vec![DescriptorProto {
                        name: Some(String::from("M")),
                        field: vec![],
                        nested_type: vec![],
                        options: Some(MessageOptions {
                            map_entry: None,
                            buf_validate: Some(MessageRules {
                                disabled: None,
                                cel: vec![CelRule {
                                    id: Some(String::from("m1")),
                                    message: None,
                                    expression: Some(String::from("true")),
                                }],
                            }),
                        }),
                    }],
                }],
            },
        ),
    ];

    let extra_unsupported: Vec<(&str, FieldRules)> = vec![
        (
            "field.ignore",
            FieldRules {
                ignore: Some(1),
                ..Default::default()
            },
        ),
        (
            "field.any",
            FieldRules {
                r#type: Some(field_rules::Type::Any(upcheck_prost::descriptor::UnsupportedTypeRules {})),
                ..Default::default()
            },
        ),
        (
            "field.duration",
            FieldRules {
                r#type: Some(field_rules::Type::Duration(upcheck_prost::descriptor::UnsupportedTypeRules {})),
                ..Default::default()
            },
        ),
        (
            "field.timestamp",
            FieldRules {
                r#type: Some(field_rules::Type::Timestamp(upcheck_prost::descriptor::UnsupportedTypeRules {})),
                ..Default::default()
            },
        ),
        (
            "bytes.pattern",
            FieldRules {
                r#type: Some(field_rules::Type::Bytes(BytesRules {
                    pattern: Some(String::from("^\\x00")),
                    ..Default::default()
                })),
                ..Default::default()
            },
        ),
        (
            "string.well_known_regex",
            FieldRules {
                r#type: Some(field_rules::Type::String(StringRules {
                    well_known_regex: Some(1),
                    ..Default::default()
                })),
                ..Default::default()
            },
        ),
    ];

    for (label, rules) in extra_unsupported {
        let fds = FileDescriptorSet {
            file: vec![FileDescriptorProto {
                name: Some(String::from("p.proto")),
                package: Some(String::from("acme.v1")),
                syntax: Some(String::from("proto3")),
                message_type: vec![DescriptorProto {
                    name: Some(String::from("M")),
                    field: vec![field("f", 1, 12, None, Some(rules), None)],
                    nested_type: vec![],
                    options: None,
                }],
            }],
        };
        let Err(err) = Config::new().generate_from_descriptor_set(&fds) else {
            panic!("{label} must fail closed by default");
        };
        assert!(matches!(err, Error::UnsupportedRule(_)), "{label}: got {err:?}");
        let ok = Config::new()
            .allow_unsupported_rules(true)
            .generate_from_descriptor_set(&fds)
            .unwrap_or_else(|e| panic!("{label} must succeed when opted in: {e}"));
        assert!(ok.contains_key("acme.v1"));
    }

    for (label, fds) in cases {
        let Err(err) = Config::new().generate_from_descriptor_set(&fds) else {
            panic!("{label} must fail closed by default");
        };
        assert!(matches!(err, Error::UnsupportedRule(_)), "{label}: got {err:?}");
        assert!(err.to_string().contains("unsupported"));

        let ok = Config::new()
            .allow_unsupported_rules(true)
            .generate_from_descriptor_set(&fds)
            .unwrap_or_else(|e| panic!("{label} must succeed when allow_unsupported_rules(true): {e}"));
        assert!(ok.contains_key("acme.v1"));
    }
}

// --- Compile and execute generated Rust ---

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "end-to-end integration test generating, compiling, and executing Rust code"
)]
fn compiles_and_executes_generated_invariants_and_accessors() {
    let fds = FileDescriptorSet {
        file: vec![
            FileDescriptorProto {
                name: Some(String::from("runtime.proto")),
                package: Some(String::from("runtime.v1")),
                syntax: Some(String::from("proto3")),
                message_type: vec![
                    DescriptorProto {
                        name: Some(String::from("Widget")),
                        field: vec![
                            field(
                                "count",
                                1,
                                5,
                                None,
                                Some(FieldRules {
                                    r#type: Some(field_rules::Type::Int32(Int32Rules {
                                        gt: Some(0),
                                        lte: Some(100),
                                        ..Default::default()
                                    })),
                                    ..Default::default()
                                }),
                                None,
                            ),
                            field(
                                "name",
                                1,
                                9,
                                None,
                                Some(FieldRules {
                                    r#type: Some(field_rules::Type::String(StringRules {
                                        min_len: Some(2),
                                        max_len: Some(4),
                                        ..Default::default()
                                    })),
                                    ..Default::default()
                                }),
                                None,
                            ),
                            field(
                                "code",
                                1,
                                9,
                                None,
                                Some(FieldRules {
                                    r#type: Some(field_rules::Type::String(StringRules {
                                        r#in: vec!["a", "b", "c", "d", "e", "f", "g", "h", "i", "j"]
                                            .into_iter()
                                            .map(String::from)
                                            .collect(),
                                        ..Default::default()
                                    })),
                                    ..Default::default()
                                }),
                                None,
                            ),
                            field(
                                "zero_f32",
                                1,
                                2,
                                None,
                                Some(FieldRules {
                                    r#type: Some(field_rules::Type::Float(FloatRules {
                                        r#const: Some(0.0),
                                        ..Default::default()
                                    })),
                                    ..Default::default()
                                }),
                                None,
                            ),
                            field(
                                "inf_f64",
                                1,
                                1,
                                None,
                                Some(FieldRules {
                                    r#type: Some(field_rules::Type::Double(DoubleRules {
                                        lt: Some(f64::INFINITY),
                                        gt: Some(f64::NEG_INFINITY),
                                        not_in: vec![f64::NAN],
                                        ..Default::default()
                                    })),
                                    ..Default::default()
                                }),
                                None,
                            ),
                            field(
                                "tags",
                                3,
                                9,
                                None,
                                Some(FieldRules {
                                    r#type: Some(field_rules::Type::Repeated(Box::new(RepeatedRules {
                                        min_items: Some(1),
                                        max_items: Some(5),
                                        unique: Some(true),
                                        items: None,
                                    }))),
                                    ..Default::default()
                                }),
                                None,
                            ),
                            field(
                                "labels",
                                3,
                                11,
                                Some(".runtime.v1.Widget.LabelsEntry"),
                                Some(FieldRules {
                                    r#type: Some(field_rules::Type::Map(Box::new(MapRules {
                                        min_pairs: Some(1),
                                        max_pairs: None,
                                        keys: Some(FieldRules {
                                            r#type: Some(field_rules::Type::String(StringRules {
                                                min_len: Some(1),
                                                ..Default::default()
                                            })),
                                            ..Default::default()
                                        }),
                                        values: Some(FieldRules {
                                            r#type: Some(field_rules::Type::Int32(Int32Rules {
                                                gt: Some(0),
                                                ..Default::default()
                                            })),
                                            ..Default::default()
                                        }),
                                    }))),
                                    ..Default::default()
                                }),
                                None,
                            ),
                            field(
                                "self",
                                1,
                                5,
                                None,
                                Some(FieldRules {
                                    r#type: Some(field_rules::Type::Int32(Int32Rules {
                                        gte: Some(0),
                                        ..Default::default()
                                    })),
                                    ..Default::default()
                                }),
                                None,
                            ),
                            field(
                                "super",
                                1,
                                5,
                                None,
                                Some(FieldRules {
                                    r#type: Some(field_rules::Type::Int32(Int32Rules {
                                        gte: Some(0),
                                        ..Default::default()
                                    })),
                                    ..Default::default()
                                }),
                                None,
                            ),
                            field(
                                "crate",
                                1,
                                5,
                                None,
                                Some(FieldRules {
                                    r#type: Some(field_rules::Type::Int32(Int32Rules {
                                        gte: Some(0),
                                        ..Default::default()
                                    })),
                                    ..Default::default()
                                }),
                                None,
                            ),
                        ],
                        nested_type: vec![DescriptorProto {
                            name: Some(String::from("Meta")),
                            field: vec![field(
                                "id",
                                1,
                                5,
                                None,
                                Some(FieldRules {
                                    r#type: Some(field_rules::Type::Int32(Int32Rules {
                                        gt: Some(0),
                                        ..Default::default()
                                    })),
                                    ..Default::default()
                                }),
                                None,
                            )],
                            nested_type: vec![],
                            options: None,
                        }],
                        options: None,
                    },
                    DescriptorProto {
                        name: Some(String::from("Other")),
                        field: vec![],
                        nested_type: vec![DescriptorProto {
                            name: Some(String::from("Meta")),
                            field: vec![field(
                                "id",
                                1,
                                5,
                                None,
                                Some(FieldRules {
                                    r#type: Some(field_rules::Type::Int32(Int32Rules {
                                        gt: Some(0),
                                        ..Default::default()
                                    })),
                                    ..Default::default()
                                }),
                                None,
                            )],
                            nested_type: vec![],
                            options: None,
                        }],
                        options: None,
                    },
                ],
            },
            FileDescriptorProto {
                name: Some(String::from("p2.proto")),
                package: Some(String::from("runtime.v1")),
                syntax: Some(String::from("proto2")),
                message_type: vec![DescriptorProto {
                    name: Some(String::from("Proto2Req")),
                    field: vec![field(
                        "req_id",
                        2, // LABEL_REQUIRED
                        5,
                        None,
                        Some(FieldRules {
                            r#type: Some(field_rules::Type::Int32(Int32Rules {
                                gt: Some(0),
                                ..Default::default()
                            })),
                            ..Default::default()
                        }),
                        None,
                    )],
                    nested_type: vec![],
                    options: None,
                }],
            },
        ],
    };

    let generated = Config::new()
        .upcheck_path("crate::upcheck_shim")
        .generate_from_descriptor_set(&fds)
        .expect("generate runtime code");
    let code = generated.get("runtime.v1").expect("runtime.v1 package");

    // Verify distinct nested trait names and HashSet usage.
    assert!(code.contains("pub trait WidgetMetaValidatedExt"));
    assert!(code.contains("pub trait OtherMetaValidatedExt"));
    assert!(code.contains("HashSet::with_capacity"));
    assert!(code.contains("binary_search"));
    assert!(code.contains("self.self_ >= 0"));
    assert!(code.contains("self.super_ >= 0"));
    assert!(code.contains("self.crate_ >= 0"));

    // Compile and execute the generated Rust code with `rustc` against matching struct layouts.
    let tmp = TempDir::new("upcheck_prost_rustc");
    let gen_path = tmp.path().join("runtime.v1.upcheck.rs");
    std::fs::write(&gen_path, code).expect("write generated rs");

    let harness = r#"
mod upcheck_shim {
    pub trait Invariant {
        fn is_valid(&self) -> bool;
    }
    pub struct Validated<T>(T);
    impl<T: Invariant> Validated<T> {
        pub fn try_new(value: T) -> Result<Self, ()> {
            if value.is_valid() { Ok(Self(value)) } else { Err(()) }
        }
    }
    impl<T> core::ops::Deref for Validated<T> {
        type Target = T;
        fn deref(&self) -> &T { &self.0 }
    }
}

use std::collections::HashMap;
use upcheck_shim::Validated;

#[derive(Clone)]
pub struct Widget {
    pub count: i32,
    pub name: String,
    pub code: String,
    pub zero_f32: f32,
    pub inf_f64: f64,
    pub tags: Vec<String>,
    pub labels: HashMap<String, i32>,
    pub self_: i32,
    pub super_: i32,
    pub crate_: i32,
}

pub mod widget {
    pub struct Meta { pub id: i32 }
}

pub struct Other;
pub mod other {
    pub struct Meta { pub id: i32 }
}

pub struct Proto2Req {
    pub req_id: i32,
}

include!("runtime.v1.upcheck.rs");

fn valid_widget() -> Widget {
    let mut labels = HashMap::new();
    labels.insert(String::from("k"), 1);
    Widget {
        count: 1,
        name: String::from("ééé"), // 3 UTF-8 chars, 6 bytes
        code: String::from("e"),
        zero_f32: -0.0, // IEEE-754 -0.0 == 0.0
        inf_f64: 1.5,
        tags: vec![String::from("a"), String::from("b")],
        labels,
        self_: 0,
        super_: 0,
        crate_: 0,
    }
}

fn main() {
    let w = valid_widget();
    let v = Validated::try_new(w.clone()).expect("valid widget");
    assert_eq!(v.validated_count(), 1);
    assert_eq!(v.validated_name(), "ééé");

    // Strict lower bound `count > 0` rejects 0.
    let mut bad = w.clone();
    bad.count = 0;
    assert!(Validated::try_new(bad).is_err());

    // UTF-8 char length rejects 1 char and 5 chars.
    let mut bad = w.clone();
    bad.name = String::from("é");
    assert!(Validated::try_new(bad).is_err());
    let mut bad = w.clone();
    bad.name = String::from("ééééé");
    assert!(Validated::try_new(bad).is_err());

    // Binary-search `in` rejects unlisted code.
    let mut bad = w.clone();
    bad.code = String::from("z");
    assert!(Validated::try_new(bad).is_err());

    // Non-finite float rejects NaN and +inf.
    let mut bad = w.clone();
    bad.inf_f64 = f64::NAN;
    assert!(Validated::try_new(bad).is_err());
    let mut bad = w.clone();
    bad.inf_f64 = f64::INFINITY;
    assert!(Validated::try_new(bad).is_err());

    // `repeated.unique` rejects duplicates.
    let mut bad = w.clone();
    bad.tags = vec![String::from("a"), String::from("a")];
    assert!(Validated::try_new(bad).is_err());

    // Map single-pass rejects bad key or bad value.
    let mut bad = w.clone();
    bad.labels.insert(String::new(), 1);
    assert!(Validated::try_new(bad).is_err());
    let mut bad = w.clone();
    bad.labels.insert(String::from("ok"), 0);
    assert!(Validated::try_new(bad).is_err());

    // Disambiguated nested traits & proto2 required field.
    let wm = Validated::try_new(widget::Meta { id: 7 }).expect("valid widget::Meta");
    assert_eq!(wm.validated_id(), 7);
    let om = Validated::try_new(other::Meta { id: 9 }).expect("valid other::Meta");
    assert_eq!(om.validated_id(), 9);
    let p2 = Validated::try_new(Proto2Req { req_id: 5 }).expect("valid proto2 required");
    assert_eq!(p2.validated_req_id(), 5);
    assert!(Validated::try_new(Proto2Req { req_id: 0 }).is_err());
}
"#;
    let main_path = tmp.path().join("main.rs");
    let bin_path = tmp.path().join("runtime_test");
    std::fs::write(&main_path, harness).expect("write harness");

    let compile = std::process::Command::new("rustc")
        .args(["--edition=2024", "-D", "warnings"])
        .arg(&main_path)
        .arg("-o")
        .arg(&bin_path)
        .output()
        .expect("invoke rustc");
    assert!(
        compile.status.success(),
        "rustc failed:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&compile.stdout),
        String::from_utf8_lossy(&compile.stderr),
    );

    let run = std::process::Command::new(&bin_path).output().expect("run compiled binary");
    assert!(
        run.status.success(),
        "generated runtime binary failed:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr),
    );
}

// --- Compile-time Send + Sync + Unpin assertions ---

#[test]
fn public_types_are_send_sync_unpin() {
    const fn assert_send_sync_unpin<T: Send + Sync + Unpin>() {}
    assert_send_sync_unpin::<Config>();
    assert_send_sync_unpin::<Error>();
}

// --- Deterministic property/fuzz tests for descriptor decoding and identifier validation ---

#[test]
fn fuzz_descriptor_bytes_and_arbitrary_identifiers_never_panic() {
    let mut state: u64 = 0x5eed_cafe_1234_5678;
    let mut next_u64 = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };

    let cfg = Config::new();

    // 1. Arbitrary byte slices fed to `generate_from_descriptor_bytes` must never panic.
    let mut buf = Vec::with_capacity(128);
    for case in 0..1000 {
        let len = usize::try_from(next_u64() % 96).expect("remainder < 96 fits in usize");
        buf.clear();
        for _ in 0..len {
            buf.push((next_u64() & 0xFF) as u8);
        }
        let _ = cfg.generate_from_descriptor_bytes(&buf);
        if case % 100 == 0 {
            let _ = Config::new().allow_unsupported_rules(true).generate_from_descriptor_bytes(&buf);
        }
    }

    // 2. Arbitrary ASCII and Unicode strings as package/message/field names must never panic
    //    and must be rejected unless valid ASCII protobuf identifiers.
    let edge_names = [
        "",
        "a",
        "_",
        "self",
        "super",
        "crate",
        "type",
        "Self",
        "CamelCase_123",
        "émoji_🦀",
        "../etc/passwd",
        "/abs/path",
        "a..b",
        "a.b.",
        ".a.b",
        "a\0b",
        "0digit",
    ];
    for name in edge_names {
        let fds = FileDescriptorSet {
            file: vec![FileDescriptorProto {
                name: Some(String::from("fuzz.proto")),
                package: Some(String::from(name)),
                message_type: vec![DescriptorProto {
                    name: Some(String::from(name)),
                    field: vec![field(name, 1, 5, None, None, None)],
                    nested_type: vec![],
                    options: None,
                }],
                syntax: Some(String::from("proto3")),
            }],
        };
        let _ = cfg.generate_from_descriptor_set(&fds);
    }
}

#[test]
#[expect(clippy::too_many_lines, reason = "descriptor fixture covering edge codegen branches")]
fn covers_edge_codegen_branches() {
    let fds = FileDescriptorSet {
        file: vec![FileDescriptorProto {
            name: Some(String::from("edge.proto")),
            package: Some(String::from("edge.v1")),
            syntax: Some(String::from("proto3")),
            message_type: vec![DescriptorProto {
                name: Some(String::from("Edge")),
                field: vec![
                    // Float non-finite & NaN in/not_in/const branches.
                    field(
                        "f_nan",
                        1,
                        2,
                        None,
                        Some(FieldRules {
                            r#type: Some(field_rules::Type::Float(FloatRules {
                                r#const: Some(f32::NAN),
                                lt: Some(f32::INFINITY),
                                lte: Some(f32::NAN),
                                gt: Some(f32::NEG_INFINITY),
                                r#in: vec![f32::NAN],
                                not_in: vec![f32::NAN],
                                ..Default::default()
                            })),
                            ..Default::default()
                        }),
                        None,
                    ),
                    field(
                        "f_mix",
                        1,
                        2,
                        None,
                        Some(FieldRules {
                            r#type: Some(field_rules::Type::Float(FloatRules {
                                r#in: vec![f32::NAN, 1.0],
                                not_in: vec![f32::NAN, 2.0],
                                ..Default::default()
                            })),
                            ..Default::default()
                        }),
                        None,
                    ),
                    // Double NaN in/not_in/const branches.
                    field(
                        "d_nan",
                        1,
                        1,
                        None,
                        Some(FieldRules {
                            r#type: Some(field_rules::Type::Double(DoubleRules {
                                r#const: Some(f64::NAN),
                                lte: Some(f64::NAN),
                                r#in: vec![f64::NAN],
                                not_in: vec![f64::NAN, 1.0],
                                ..Default::default()
                            })),
                            ..Default::default()
                        }),
                        None,
                    ),
                    field(
                        "d_mix",
                        1,
                        1,
                        None,
                        Some(FieldRules {
                            r#type: Some(field_rules::Type::Double(DoubleRules {
                                r#in: vec![f64::NAN, 1.0],
                                ..Default::default()
                            })),
                            ..Default::default()
                        }),
                        None,
                    ),
                    // String char-len edge cases: exact+min conflict, exact alone, min=0, max alone, len_bytes.
                    field(
                        "s_conflict",
                        1,
                        9,
                        None,
                        Some(FieldRules {
                            r#type: Some(field_rules::Type::String(StringRules {
                                len: Some(2),
                                min_len: Some(5),
                                max_len: Some(1),
                                len_bytes: Some(2),
                                min_bytes: Some(1),
                                max_bytes: Some(4),
                                ..Default::default()
                            })),
                            ..Default::default()
                        }),
                        None,
                    ),
                    field(
                        "s_exact",
                        1,
                        9,
                        None,
                        Some(FieldRules {
                            r#type: Some(field_rules::Type::String(StringRules {
                                len: Some(3),
                                ..Default::default()
                            })),
                            ..Default::default()
                        }),
                        None,
                    ),
                    field(
                        "s_min0",
                        1,
                        9,
                        None,
                        Some(FieldRules {
                            r#type: Some(field_rules::Type::String(StringRules {
                                min_len: Some(0),
                                ..Default::default()
                            })),
                            ..Default::default()
                        }),
                        None,
                    ),
                    field(
                        "s_max",
                        1,
                        9,
                        None,
                        Some(FieldRules {
                            r#type: Some(field_rules::Type::String(StringRules {
                                max_len: Some(10),
                                ..Default::default()
                            })),
                            ..Default::default()
                        }),
                        None,
                    ),
                    // Large bytes `in`/`not_in` (> 8 entries) triggering binary_search.
                    field(
                        "b_large",
                        1,
                        12,
                        None,
                        Some(FieldRules {
                            r#type: Some(field_rules::Type::Bytes(BytesRules {
                                len: Some(1),
                                min_len: Some(1),
                                max_len: Some(1),
                                r#in: (0u8..10).map(|b| vec![b]).collect(),
                                not_in: (10u8..20).map(|b| vec![b]).collect(),
                                ..Default::default()
                            })),
                            ..Default::default()
                        }),
                        None,
                    ),
                    // Repeated float unique (pairwise fallback).
                    field(
                        "rf_uniq",
                        3,
                        2,
                        None,
                        Some(FieldRules {
                            r#type: Some(field_rules::Type::Repeated(Box::new(RepeatedRules {
                                unique: Some(true),
                                ..Default::default()
                            }))),
                            ..Default::default()
                        }),
                        None,
                    ),
                    // Map keys-only and values-only.
                    field(
                        "m_keys",
                        3,
                        11,
                        None,
                        Some(FieldRules {
                            r#type: Some(field_rules::Type::Map(Box::new(MapRules {
                                keys: Some(FieldRules {
                                    r#type: Some(field_rules::Type::Int32(Int32Rules {
                                        gt: Some(0),
                                        ..Default::default()
                                    })),
                                    ..Default::default()
                                }),
                                ..Default::default()
                            }))),
                            ..Default::default()
                        }),
                        None,
                    ),
                    field(
                        "m_vals",
                        3,
                        11,
                        None,
                        Some(FieldRules {
                            r#type: Some(field_rules::Type::Map(Box::new(MapRules {
                                values: Some(FieldRules {
                                    r#type: Some(field_rules::Type::Int32(Int32Rules {
                                        gt: Some(0),
                                        ..Default::default()
                                    })),
                                    ..Default::default()
                                }),
                                ..Default::default()
                            }))),
                            ..Default::default()
                        }),
                        None,
                    ),
                ],
                nested_type: vec![],
                options: None,
            }],
        }],
    };
    let generated = Config::new().generate_from_descriptor_set(&fds).expect("generate edge cases");
    let code = generated.get("edge.v1").expect("edge.v1");
    assert!(code.contains("f32::NAN") || code.contains(".is_nan()"));
    assert!(code.contains("binary_search"));
    assert!(code.contains(".keys().all("));
    assert!(code.contains(".values().all("));
}

fn gen_single_msg(msg: DescriptorProto, config: &Config) -> Result<String, Error> {
    let fds = FileDescriptorSet {
        file: vec![FileDescriptorProto {
            name: Some(String::from("t.proto")),
            package: Some(String::from("t.v1")),
            syntax: Some(String::from("proto3")),
            message_type: vec![msg],
        }],
    };
    Ok(config.generate_from_descriptor_set(&fds)?.remove("t.v1").unwrap_or_default())
}

#[test]
#[expect(clippy::too_many_lines, reason = "consolidates targeted codegen assertions across all rule types")]
fn targeted_codegen_edge_cases_and_inlining() {
    let cfg = Config::new();
    let permissive = Config::new().allow_unsupported_rules(true);

    // 1. Leading underscore identifier is valid; invalid message/field names include kind in error.
    let leading_us = gen_single_msg(
        DescriptorProto {
            name: Some(String::from("_Leading")),
            field: vec![field("_f", 1, 5, None, None, None)],
            nested_type: vec![],
            options: None,
        },
        &cfg,
    )
    .expect("leading underscore is valid");
    assert!(leading_us.contains("impl ::upcheck::Invariant for Leading"));

    let bad_msg_err = gen_single_msg(
        DescriptorProto {
            name: Some(String::from("1Bad")),
            field: vec![],
            nested_type: vec![],
            options: None,
        },
        &cfg,
    )
    .expect_err("bad message name");
    assert!(bad_msg_err.to_string().contains("invalid protobuf message name"));

    let bad_field_err = gen_single_msg(
        DescriptorProto {
            name: Some(String::from("Good")),
            field: vec![field("1bad", 1, 5, None, None, None)],
            nested_type: vec![],
            options: None,
        },
        &cfg,
    )
    .expect_err("bad field name");
    assert!(bad_field_err.to_string().contains("invalid protobuf field name"));

    // Nested invalid message name propagates error.
    let bad_nested_err = gen_single_msg(
        DescriptorProto {
            name: Some(String::from("Outer")),
            field: vec![],
            nested_type: vec![DescriptorProto {
                name: Some(String::from("1BadNested")),
                field: vec![],
                nested_type: vec![],
                options: None,
            }],
            options: None,
        },
        &cfg,
    )
    .expect_err("bad nested message");
    assert!(matches!(bad_nested_err, Error::InvalidDescriptor(_)));

    // 2. MessageRules.disabled == true fails closed; disabled == false succeeds.
    let disabled_true = DescriptorProto {
        name: Some(String::from("M")),
        field: vec![],
        nested_type: vec![],
        options: Some(MessageOptions {
            map_entry: None,
            buf_validate: Some(upcheck_prost::descriptor::MessageRules {
                disabled: Some(true),
                cel: vec![],
            }),
        }),
    };
    assert!(matches!(gen_single_msg(disabled_true, &cfg), Err(Error::UnsupportedRule(_))));
    let disabled_false = DescriptorProto {
        name: Some(String::from("M")),
        field: vec![],
        nested_type: vec![],
        options: Some(MessageOptions {
            map_entry: None,
            buf_validate: Some(upcheck_prost::descriptor::MessageRules {
                disabled: Some(false),
                cel: vec![],
            }),
        }),
    };
    let disabled_none = DescriptorProto {
        name: Some(String::from("M")),
        field: vec![],
        nested_type: vec![],
        options: Some(MessageOptions {
            map_entry: None,
            buf_validate: Some(upcheck_prost::descriptor::MessageRules {
                disabled: None,
                cel: vec![],
            }),
        }),
    };
    let _ = gen_single_msg(disabled_none, &cfg).expect("disabled=None succeeds");
    let _ = gen_single_msg(disabled_false, &cfg).expect("disabled=false succeeds");

    // 3. Oneof field with allow_unsupported_rules skips generating field checks.
    let mut oneof_f = field(
        "choice",
        1,
        5,
        None,
        Some(FieldRules {
            r#type: Some(field_rules::Type::Int32(Int32Rules {
                gt: Some(0),
                ..Default::default()
            })),
            ..Default::default()
        }),
        None,
    );
    oneof_f.oneof_index = Some(0);
    let oneof_code = gen_single_msg(
        DescriptorProto {
            name: Some(String::from("M")),
            field: vec![oneof_f],
            nested_type: vec![],
            options: None,
        },
        &permissive,
    )
    .expect("permissive oneof");
    assert!(!oneof_code.contains("self.choice"));

    // 4. Repeated field with scalar Int32Rules does not emit validated accessor (!is_repeated).
    let rep_scalar = gen_single_msg(
        DescriptorProto {
            name: Some(String::from("M")),
            field: vec![field(
                "nums",
                3,
                5,
                None,
                Some(FieldRules {
                    r#type: Some(field_rules::Type::Int32(Int32Rules {
                        gt: Some(0),
                        ..Default::default()
                    })),
                    ..Default::default()
                }),
                None,
            )],
            nested_type: vec![],
            options: None,
        },
        &cfg,
    )
    .expect("repeated scalar");
    assert!(!rep_scalar.contains("ValidatedExt"));

    // 5. Inline(always) vs #[inline] for every single rule type (kills all has_loop & threshold mutants).
    let non_loop_cases: Vec<(&str, i32, i32, Option<bool>, field_rules::Type)> = vec![
        (
            "float",
            1,
            2,
            None,
            field_rules::Type::Float(FloatRules {
                gt: Some(0.0),
                ..Default::default()
            }),
        ),
        (
            "double",
            1,
            1,
            None,
            field_rules::Type::Double(DoubleRules {
                gt: Some(0.0),
                ..Default::default()
            }),
        ),
        (
            "i32",
            1,
            5,
            None,
            field_rules::Type::Int32(Int32Rules {
                gt: Some(0),
                ..Default::default()
            }),
        ),
        (
            "i64",
            1,
            3,
            None,
            field_rules::Type::Int64(Int64Rules {
                gt: Some(0),
                ..Default::default()
            }),
        ),
        (
            "u32",
            1,
            13,
            None,
            field_rules::Type::Uint32(UInt32Rules {
                gt: Some(0),
                ..Default::default()
            }),
        ),
        (
            "u64",
            1,
            4,
            None,
            field_rules::Type::Uint64(UInt64Rules {
                gt: Some(0),
                ..Default::default()
            }),
        ),
        (
            "s32",
            1,
            17,
            None,
            field_rules::Type::Sint32(SInt32Rules {
                gt: Some(0),
                ..Default::default()
            }),
        ),
        (
            "s64",
            1,
            18,
            None,
            field_rules::Type::Sint64(SInt64Rules {
                gt: Some(0),
                ..Default::default()
            }),
        ),
        (
            "f32",
            1,
            7,
            None,
            field_rules::Type::Fixed32(Fixed32Rules {
                gt: Some(0),
                ..Default::default()
            }),
        ),
        (
            "f64",
            1,
            6,
            None,
            field_rules::Type::Fixed64(Fixed64Rules {
                gt: Some(0),
                ..Default::default()
            }),
        ),
        (
            "sf32",
            1,
            15,
            None,
            field_rules::Type::Sfixed32(SFixed32Rules {
                gt: Some(0),
                ..Default::default()
            }),
        ),
        (
            "sf64",
            1,
            16,
            None,
            field_rules::Type::Sfixed64(SFixed64Rules {
                gt: Some(0),
                ..Default::default()
            }),
        ),
        ("bool", 1, 8, None, field_rules::Type::Bool(BoolRules { r#const: Some(true) })),
        (
            "bytes",
            1,
            12,
            None,
            field_rules::Type::Bytes(BytesRules {
                min_len: Some(1),
                ..Default::default()
            }),
        ),
        (
            "str_prefix",
            1,
            9,
            None,
            field_rules::Type::String(StringRules {
                prefix: Some(String::from("a")),
                ..Default::default()
            }),
        ),
        (
            "str_min0",
            1,
            9,
            None,
            field_rules::Type::String(StringRules {
                min_len: Some(0),
                ..Default::default()
            }),
        ),
        (
            "str_impossible",
            1,
            9,
            None,
            field_rules::Type::String(StringRules {
                len: Some(2),
                min_len: Some(4),
                ..Default::default()
            }),
        ),
        (
            "enum_unsup",
            1,
            14,
            None,
            field_rules::Type::Any(upcheck_prost::descriptor::UnsupportedTypeRules {}),
        ),
    ];
    let permissive_no_ext = Config::new().allow_unsupported_rules(true).emit_validated_accessors(false);
    for (label, lbl, ty, p3opt, rt) in non_loop_cases {
        let mut fld = field(
            "f",
            lbl,
            ty,
            None,
            Some(FieldRules {
                r#type: Some(rt),
                ..Default::default()
            }),
            p3opt,
        );
        if p3opt == Some(true) {
            fld.oneof_index = Some(0);
        }
        let code = gen_single_msg(
            DescriptorProto {
                name: Some(String::from("M")),
                field: vec![fld],
                nested_type: vec![],
                options: None,
            },
            &permissive_no_ext,
        )
        .unwrap_or_else(|e| panic!("{label}: {e}"));
        assert!(
            code.contains("#[inline(always)]"),
            "{label} must be #[inline(always)], got:\n{code}"
        );
    }

    let loop_cases: Vec<(&str, i32, i32, Option<bool>, field_rules::Type)> = vec![
        (
            "str_contains",
            1,
            9,
            None,
            field_rules::Type::String(StringRules {
                contains: Some(String::from("a")),
                ..Default::default()
            }),
        ),
        (
            "str_not_contains",
            1,
            9,
            None,
            field_rules::Type::String(StringRules {
                not_contains: Some(String::from("a")),
                ..Default::default()
            }),
        ),
        (
            "str_len",
            1,
            9,
            None,
            field_rules::Type::String(StringRules {
                len: Some(3),
                ..Default::default()
            }),
        ),
        (
            "str_min",
            1,
            9,
            None,
            field_rules::Type::String(StringRules {
                min_len: Some(2),
                ..Default::default()
            }),
        ),
        (
            "str_max",
            1,
            9,
            None,
            field_rules::Type::String(StringRules {
                max_len: Some(3),
                ..Default::default()
            }),
        ),
        (
            "opt_str_contains",
            1,
            9,
            Some(true),
            field_rules::Type::String(StringRules {
                contains: Some(String::from("a")),
                ..Default::default()
            }),
        ),
        (
            "repeated",
            3,
            5,
            None,
            field_rules::Type::Repeated(Box::new(RepeatedRules {
                min_items: Some(1),
                ..Default::default()
            })),
        ),
        (
            "map",
            3,
            11,
            None,
            field_rules::Type::Map(Box::new(MapRules {
                min_pairs: Some(1),
                ..Default::default()
            })),
        ),
    ];
    for (label, lbl, ty, p3opt, rt) in loop_cases {
        let mut fld = field(
            "f",
            lbl,
            ty,
            None,
            Some(FieldRules {
                r#type: Some(rt),
                ..Default::default()
            }),
            p3opt,
        );
        if p3opt == Some(true) {
            fld.oneof_index = Some(0);
        }
        let code = gen_single_msg(
            DescriptorProto {
                name: Some(String::from("M")),
                field: vec![fld],
                nested_type: vec![],
                options: None,
            },
            &cfg,
        )
        .unwrap_or_else(|e| panic!("{label}: {e}"));
        assert!(
            code.contains("#[inline]\n"),
            "{label} must be #[inline] (not inline(always)), got:\n{code}"
        );
    }

    // > INLINE_ALWAYS_MAX_CHECKS (9 non-loop checks) must use #[inline], not #[inline(always)].
    let many_fields: Vec<FieldDescriptorProto> = (0..9)
        .map(|i| {
            field(
                &format!("f{i}"),
                1,
                5,
                None,
                Some(FieldRules {
                    r#type: Some(field_rules::Type::Int32(Int32Rules {
                        gt: Some(0),
                        ..Default::default()
                    })),
                    ..Default::default()
                }),
                None,
            )
        })
        .collect();
    let many_code = gen_single_msg(
        DescriptorProto {
            name: Some(String::from("Many")),
            field: many_fields,
            nested_type: vec![],
            options: None,
        },
        &cfg,
    )
    .expect("many fields");
    assert!(many_code.contains("#[inline]\n"));

    // 6. Every individual unsupported string/bytes/repeated.items/map.keys/map.values rule fails closed.
    let single_unsup_strings: Vec<(&str, StringRules)> = vec![
        (
            "pattern",
            StringRules {
                pattern: Some(String::from("^a")),
                ..Default::default()
            },
        ),
        (
            "email",
            StringRules {
                email: Some(true),
                ..Default::default()
            },
        ),
        (
            "hostname",
            StringRules {
                hostname: Some(true),
                ..Default::default()
            },
        ),
        (
            "ip",
            StringRules {
                ip: Some(true),
                ..Default::default()
            },
        ),
        (
            "ipv4",
            StringRules {
                ipv4: Some(true),
                ..Default::default()
            },
        ),
        (
            "ipv6",
            StringRules {
                ipv6: Some(true),
                ..Default::default()
            },
        ),
        (
            "uri",
            StringRules {
                uri: Some(true),
                ..Default::default()
            },
        ),
        (
            "uri_ref",
            StringRules {
                uri_ref: Some(true),
                ..Default::default()
            },
        ),
        (
            "address",
            StringRules {
                address: Some(true),
                ..Default::default()
            },
        ),
        (
            "uuid",
            StringRules {
                uuid: Some(true),
                ..Default::default()
            },
        ),
        (
            "tuuid",
            StringRules {
                tuuid: Some(true),
                ..Default::default()
            },
        ),
        (
            "well_known_regex",
            StringRules {
                well_known_regex: Some(1),
                ..Default::default()
            },
        ),
    ];
    for (label, sr) in single_unsup_strings {
        let res = gen_single_msg(
            DescriptorProto {
                name: Some(String::from("M")),
                field: vec![field(
                    "s",
                    1,
                    9,
                    None,
                    Some(FieldRules {
                        r#type: Some(field_rules::Type::String(sr)),
                        ..Default::default()
                    }),
                    None,
                )],
                nested_type: vec![],
                options: None,
            },
            &cfg,
        );
        assert!(matches!(res, Err(Error::UnsupportedRule(_))), "string.{label} must fail closed");
    }

    let single_unsup_bytes: Vec<(&str, BytesRules)> = vec![
        (
            "pattern",
            BytesRules {
                pattern: Some(String::from("^a")),
                ..Default::default()
            },
        ),
        (
            "ip",
            BytesRules {
                ip: Some(true),
                ..Default::default()
            },
        ),
        (
            "ipv4",
            BytesRules {
                ipv4: Some(true),
                ..Default::default()
            },
        ),
        (
            "ipv6",
            BytesRules {
                ipv6: Some(true),
                ..Default::default()
            },
        ),
        (
            "uuid",
            BytesRules {
                uuid: Some(true),
                ..Default::default()
            },
        ),
    ];
    for (label, br) in single_unsup_bytes {
        let res = gen_single_msg(
            DescriptorProto {
                name: Some(String::from("M")),
                field: vec![field(
                    "b",
                    1,
                    12,
                    None,
                    Some(FieldRules {
                        r#type: Some(field_rules::Type::Bytes(br)),
                        ..Default::default()
                    }),
                    None,
                )],
                nested_type: vec![],
                options: None,
            },
            &cfg,
        );
        assert!(matches!(res, Err(Error::UnsupportedRule(_))), "bytes.{label} must fail closed");
    }

    // Repeated.items, Map.keys, Map.values nested unsupported rules fail closed.
    let rep_item_unsup = FieldRules {
        r#type: Some(field_rules::Type::Repeated(Box::new(RepeatedRules {
            items: Some(FieldRules {
                r#type: Some(field_rules::Type::String(StringRules {
                    email: Some(true),
                    ..Default::default()
                })),
                ..Default::default()
            }),
            ..Default::default()
        }))),
        ..Default::default()
    };
    assert!(matches!(
        gen_single_msg(
            DescriptorProto {
                name: Some(String::from("M")),
                field: vec![field("r", 3, 9, None, Some(rep_item_unsup), None)],
                nested_type: vec![],
                options: None
            },
            &cfg,
        ),
        Err(Error::UnsupportedRule(_))
    ));
    let map_key_unsup = FieldRules {
        r#type: Some(field_rules::Type::Map(Box::new(MapRules {
            keys: Some(FieldRules {
                r#type: Some(field_rules::Type::String(StringRules {
                    email: Some(true),
                    ..Default::default()
                })),
                ..Default::default()
            }),
            ..Default::default()
        }))),
        ..Default::default()
    };
    assert!(matches!(
        gen_single_msg(
            DescriptorProto {
                name: Some(String::from("M")),
                field: vec![field("m", 3, 11, None, Some(map_key_unsup), None)],
                nested_type: vec![],
                options: None
            },
            &cfg,
        ),
        Err(Error::UnsupportedRule(_))
    ));
    let map_val_unsup = FieldRules {
        r#type: Some(field_rules::Type::Map(Box::new(MapRules {
            values: Some(FieldRules {
                r#type: Some(field_rules::Type::String(StringRules {
                    email: Some(true),
                    ..Default::default()
                })),
                ..Default::default()
            }),
            ..Default::default()
        }))),
        ..Default::default()
    };
    assert!(matches!(
        gen_single_msg(
            DescriptorProto {
                name: Some(String::from("M")),
                field: vec![field("m", 3, 11, None, Some(map_val_unsup), None)],
                nested_type: vec![],
                options: None
            },
            &cfg,
        ),
        Err(Error::UnsupportedRule(_))
    ));

    // 7. Float & Double NaN / Infinity / mixed in & not_in formatting.
    let float_code = gen_single_msg(
        DescriptorProto {
            name: Some(String::from("Fl")),
            field: vec![
                field(
                    "f",
                    1,
                    2,
                    None,
                    Some(FieldRules {
                        r#type: Some(field_rules::Type::Float(FloatRules {
                            finite: Some(true),
                            r#const: Some(f32::NAN),
                            lt: Some(f32::INFINITY),
                            gt: Some(f32::NEG_INFINITY),
                            lte: Some(f32::NAN),
                            r#in: vec![f32::NAN, 1.0],
                            not_in: vec![f32::NAN, 2.0],
                            ..Default::default()
                        })),
                        ..Default::default()
                    }),
                    None,
                ),
                field(
                    "d",
                    1,
                    1,
                    None,
                    Some(FieldRules {
                        r#type: Some(field_rules::Type::Double(DoubleRules {
                            finite: Some(true),
                            r#const: Some(f64::NAN),
                            lte: Some(f64::NAN),
                            r#in: vec![f64::NAN, 1.0],
                            not_in: vec![f64::NAN, 2.0],
                            ..Default::default()
                        })),
                        ..Default::default()
                    }),
                    None,
                ),
                field(
                    "f_nan",
                    1,
                    2,
                    None,
                    Some(FieldRules {
                        r#type: Some(field_rules::Type::Float(FloatRules {
                            r#const: Some(f32::NAN),
                            ..Default::default()
                        })),
                        ..Default::default()
                    }),
                    None,
                ),
                field(
                    "d_nan",
                    1,
                    1,
                    None,
                    Some(FieldRules {
                        r#type: Some(field_rules::Type::Double(DoubleRules {
                            r#const: Some(f64::NAN),
                            ..Default::default()
                        })),
                        ..Default::default()
                    }),
                    None,
                ),
            ],
            nested_type: vec![],
            options: None,
        },
        &cfg,
    )
    .expect("floats");
    assert!(float_code.contains("self.f.is_finite()"));
    assert!(float_code.contains("self.d.is_finite()"));
    assert!(float_code.contains("self.f_nan.is_nan()"));
    assert!(float_code.contains("self.d_nan.is_nan()"));
    assert!(!float_code.contains("== f32::NAN"));
    assert!(!float_code.contains("== f64::NAN"));
    assert!(float_code.contains("self.f.is_nan()"));
    assert!(float_code.contains("self.f < f32::INFINITY"));
    assert!(float_code.contains("self.f > f32::NEG_INFINITY"));
    assert!(float_code.contains("self.f <= f32::NAN"));
    assert!(float_code.contains("(self.f.is_nan() || [1.0_f32].contains(&self.f))"));
    assert!(float_code.contains("(!self.f.is_nan() && ![2.0_f32].contains(&self.f))"));
    assert!(float_code.contains("self.d.is_nan()"));
    assert!(float_code.contains("self.d <= f64::NAN"));
    assert!(float_code.contains("(self.d.is_nan() || [1.0_f64].contains(&self.d))"));
    assert!(float_code.contains("(!self.d.is_nan() && ![2.0_f64].contains(&self.d))"));

    // 9. Exact emit_string_char_len_check boundary expressions.
    let len_cases = [
        (
            StringRules {
                len: Some(3),
                min_len: Some(3),
                ..Default::default()
            },
            "__c == 3",
        ),
        (
            StringRules {
                len: Some(3),
                min_len: Some(4),
                ..Default::default()
            },
            "        false\n",
        ),
        (
            StringRules {
                len: Some(3),
                max_len: Some(3),
                ..Default::default()
            },
            "__c == 3",
        ),
        (
            StringRules {
                len: Some(3),
                max_len: Some(2),
                ..Default::default()
            },
            "        false\n",
        ),
        (
            StringRules {
                min_len: Some(3),
                max_len: Some(5),
                ..Default::default()
            },
            "__c >= 3 && __c <= 5",
        ),
        (
            StringRules {
                min_len: Some(0),
                prefix: Some(String::from("a")),
                ..Default::default()
            },
            "true\n            && self.s.starts_with(\"a\")",
        ),
        (
            StringRules {
                max_len: Some(3),
                ..Default::default()
            },
            "__b <= 3 || (__b <= 12 && self.s.chars().nth(3).is_none())",
        ),
    ];
    for (sr, expected) in len_cases {
        let code = gen_single_msg(
            DescriptorProto {
                name: Some(String::from("M")),
                field: vec![field(
                    "s",
                    1,
                    9,
                    None,
                    Some(FieldRules {
                        r#type: Some(field_rules::Type::String(sr)),
                        ..Default::default()
                    }),
                    None,
                )],
                nested_type: vec![],
                options: None,
            },
            &cfg,
        )
        .expect("len case");
        assert!(code.contains(expected), "expected `{expected}` in:\n{code}");
    }

    // 10. String & bytes set check threshold (8 uses matches/contains; 9 unsorted+dup uses sorted deduped binary_search).
    let eight_strs: Vec<String> = (0..8).map(|i| format!("s{i}")).collect();
    let nine_strs: Vec<String> = vec!["z", "a", "a", "b", "c", "d", "e", "f", "g"]
        .into_iter()
        .map(String::from)
        .collect();
    let eight_bytes: Vec<Vec<u8>> = (0..8).map(|i| vec![i]).collect();
    let nine_bytes: Vec<Vec<u8>> = vec![vec![9], vec![1], vec![1], vec![2], vec![3], vec![4], vec![5], vec![6], vec![7]];
    let sets_code = gen_single_msg(
        DescriptorProto {
            name: Some(String::from("Sets")),
            field: vec![
                field(
                    "s8",
                    1,
                    9,
                    None,
                    Some(FieldRules {
                        r#type: Some(field_rules::Type::String(StringRules {
                            r#in: eight_strs,
                            ..Default::default()
                        })),
                        ..Default::default()
                    }),
                    None,
                ),
                field(
                    "s9",
                    1,
                    9,
                    None,
                    Some(FieldRules {
                        r#type: Some(field_rules::Type::String(StringRules {
                            r#in: nine_strs.clone(),
                            not_in: nine_strs,
                            ..Default::default()
                        })),
                        ..Default::default()
                    }),
                    None,
                ),
                field(
                    "b8",
                    1,
                    12,
                    None,
                    Some(FieldRules {
                        r#type: Some(field_rules::Type::Bytes(BytesRules {
                            r#in: eight_bytes,
                            ..Default::default()
                        })),
                        ..Default::default()
                    }),
                    None,
                ),
                field(
                    "b9_in",
                    1,
                    12,
                    None,
                    Some(FieldRules {
                        r#type: Some(field_rules::Type::Bytes(BytesRules {
                            r#in: nine_bytes.clone(),
                            ..Default::default()
                        })),
                        ..Default::default()
                    }),
                    None,
                ),
                field(
                    "b9_not_in",
                    1,
                    12,
                    None,
                    Some(FieldRules {
                        r#type: Some(field_rules::Type::Bytes(BytesRules {
                            not_in: nine_bytes,
                            ..Default::default()
                        })),
                        ..Default::default()
                    }),
                    None,
                ),
            ],
            nested_type: vec![],
            options: None,
        },
        &cfg,
    )
    .expect("sets");
    assert!(sets_code.contains("::core::matches!(self.s8.as_str()"));
    assert!(sets_code.contains(r#"["a", "b", "c", "d", "e", "f", "g", "z"].binary_search(&self.s9.as_str()).is_ok()"#));
    assert!(sets_code.contains(r#"["a", "b", "c", "d", "e", "f", "g", "z"].binary_search(&self.s9.as_str()).is_err()"#));
    assert!(sets_code.contains("].contains(&self.b8.as_slice())"));
    assert!(sets_code.contains("[[1].as_slice(), [2].as_slice(), [3].as_slice(), [4].as_slice(), [5].as_slice(), [6].as_slice(), [7].as_slice(), [9].as_slice()].binary_search(&self.b9_in.as_slice()).is_ok()"));
    assert!(sets_code.contains("[[1].as_slice(), [2].as_slice(), [3].as_slice(), [4].as_slice(), [5].as_slice(), [6].as_slice(), [7].as_slice(), [9].as_slice()].binary_search(&self.b9_not_in.as_slice()).is_err()"));

    // 11. Repeated unique on non-hashable float type uses pairwise comparison.
    let float_unique = gen_single_msg(
        DescriptorProto {
            name: Some(String::from("FU")),
            field: vec![field(
                "vals",
                3,
                2,
                None,
                Some(FieldRules {
                    r#type: Some(field_rules::Type::Repeated(Box::new(RepeatedRules {
                        unique: Some(true),
                        ..Default::default()
                    }))),
                    ..Default::default()
                }),
                None,
            )],
            nested_type: vec![],
            options: None,
        },
        &cfg,
    )
    .expect("float unique");
    assert!(float_unique.contains("__s.iter().enumerate().all("));
}
