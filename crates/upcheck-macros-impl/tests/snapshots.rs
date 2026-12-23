//! Snapshot tests for `upcheck-macros-impl` following the `oxidizer` pattern:
//! parse source text into `proc_macro2::TokenStream`, expand, parse back into `syn::File`,
//! format with `prettyplease`, and snapshot with `insta`.

#![expect(clippy::needless_raw_strings, reason = "raw strings keep embedded Rust test fixtures readable")]

use proc_macro2::TokenStream;
use upcheck_macros_impl::{
    ContractKind, ContractMode, ExpandOptions, contract_trait, debug_ensures, debug_invariant, debug_requires, ensures,
    expand_contract_trait_with_options, expand_contract_with_options, invariant, refined, refined_with_serde, requires, test_ensures,
    test_invariant, test_requires, unsafe_requires,
};

#[expect(clippy::panic, reason = "test helper fails loudly on invalid input")]
fn tokenize(source: &str) -> TokenStream {
    source
        .parse()
        .unwrap_or_else(|err| panic!("source must tokenize as Rust: {err}\n--- source ---\n{source}"))
}

#[expect(clippy::panic, reason = "test helper fails loudly on invalid macro output")]
fn render_expansion(tokens: &TokenStream) -> String {
    let file = syn::parse2::<syn::File>(tokens.clone())
        .unwrap_or_else(|err| panic!("expansion must parse as a Rust file: {err}\n--- tokens ---\n{tokens}"));
    prettyplease::unparse(&file)
}

#[test]
fn requires_and_ensures_free_fn() {
    let out = requires(
        tokenize("b != 0, \"divisor must be non-zero\""),
        tokenize(
            r#"
            #[ensures(ret <= a)]
            #[debug_ensures(ret == old(a) / old(b))]
            #[test_requires(a < 1000)]
            #[inline(never)]
            pub fn checked_div(a: u32, b: u32) -> u32 {
                a / b
            }
            "#,
        ),
    );
    insta::assert_snapshot!(render_expansion(&out));
}

#[test]
fn free_fn_generics_mut_ref_unsafe_async_trailing_comma() {
    let out = requires(
        tokenize("x > 0,"),
        tokenize(
            r#"
            #[ensures(*val == old(*val) + 1)]
            pub unsafe fn bump<'a, T: Copy, const N: usize>(val: &'a mut i32, x: i32, _arr: [T; N]) -> i32 {
                *val += 1;
                x
            }
            "#,
        ),
    );
    insta::assert_snapshot!(render_expansion(&out));

    let out_async = ensures(tokenize("ret > 0"), tokenize("pub async fn async_free(x: i32) -> i32 { x }"));
    insta::assert_snapshot!("free_fn_async", render_expansion(&out_async));
}

#[test]
fn method_and_special_body_shapes() {
    // Destructured parameter falls back to __call_body.
    let out_destruct = requires(tokenize("a + b > 0"), tokenize("fn pair((a, b): (i32, i32)) -> i32 { a + b }"));
    insta::assert_snapshot!("destructured_param", render_expansion(&out_destruct));

    // Method with &mut self, impl Trait return, async method, const method, and Self in body.
    let out_rpit = requires(
        tokenize("n > 0"),
        tokenize("fn items(&self, n: usize) -> impl Iterator<Item = usize> { 0..n }"),
    );
    insta::assert_snapshot!("method_rpit", render_expansion(&out_rpit));

    let out_async_method = requires(tokenize("self.ready"), tokenize("async fn run(&self) -> i32 { 1 }"));
    insta::assert_snapshot!("method_async", render_expansion(&out_async_method));

    let out_const_method = requires(tokenize("self.n > 0"), tokenize("const fn get(&self) -> usize { self.n }"));
    insta::assert_snapshot!("method_const", render_expansion(&out_const_method));

    let out_self_in_body = requires(tokenize("x > 0"), tokenize("fn make(x: i32) { let _ = Self::default(); }"));
    insta::assert_snapshot!("self_in_body", render_expansion(&out_self_in_body));

    // Self ONLY in signature (not in body) must still use __call_body.
    let out_self_in_sig = requires(tokenize("true"), tokenize("fn id(x: Self) -> Self { x }"));
    insta::assert_snapshot!("self_in_sig", render_expansion(&out_self_in_sig));

    // Standalone #[invariant] on &mut self method (must emit BOTH entry and exit checks).
    let out_standalone_inv = invariant(tokenize("self.ok"), tokenize("fn mutate(&mut self, x: i32) {}"));
    insta::assert_snapshot!("standalone_method_invariant", render_expansion(&out_standalone_inv));

    // Stacked #[ensures] each using `old(...)` to verify `start_index` offsets don't collide.
    let out_multi_old = ensures(
        tokenize("ret >= old(a)"),
        tokenize(
            r#"
            #[ensures(ret >= old(b))]
            fn max_ab(a: i32, b: i32) -> i32 { if a > b { a } else { b } }
            "#,
        ),
    );
    insta::assert_snapshot!("stacked_old_captures", render_expansion(&out_multi_old));
}

#[test]
fn all_mode_entry_points() {
    let f = "fn f(x: i32) -> i32 { x }";
    let m = "fn m(&mut self) {}";

    let _ = render_expansion(&debug_requires(tokenize("x > 0"), tokenize(f)));
    let _ = render_expansion(&test_requires(tokenize("x > 0"), tokenize(f)));
    let _ = render_expansion(&debug_ensures(tokenize("ret > 0"), tokenize(f)));
    let _ = render_expansion(&test_ensures(tokenize("ret > 0"), tokenize(f)));
    let _ = render_expansion(&invariant(tokenize("self.ok"), tokenize(m)));
    let _ = render_expansion(&debug_invariant(tokenize("self.ok"), tokenize(m)));
    let _ = render_expansion(&test_invariant(tokenize("self.ok"), tokenize(m)));

    // Qualified path & unrecognized non-contract sibling attr.
    let out = requires(
        tokenize("x > 0"),
        tokenize(
            r#"
            #[upcheck::debug_requires(x < 10)]
            #[upcheck::test_requires(x < 20)]
            #[upcheck::ensures(ret > 0)]
            #[upcheck::debug_ensures(ret < 10)]
            #[upcheck::test_ensures(ret < 20)]
            #[upcheck::invariant(true)]
            #[upcheck::debug_invariant(true)]
            #[upcheck::test_invariant(true)]
            #[allow(dead_code)]
            fn qualified(x: i32) -> i32 { x }
            "#,
        ),
    );
    insta::assert_snapshot!(render_expansion(&out));
}

#[test]
fn impl_block_invariants_and_drop() {
    let out = invariant(
        tokenize("self.len <= self.cap"),
        tokenize(
            r#"
            #[debug_invariant(self.cap > 0)]
            impl Buf {
                const MAX: usize = 100;

                pub fn new(cap: usize) -> Self {
                    Self { len: 0, cap }
                }

                pub fn try_new(cap: usize) -> Option<Self> {
                    Some(Self { len: 0, cap })
                }

                pub fn try_res(cap: usize) -> Result<Self, ()> {
                    Ok(Self { len: 0, cap })
                }

                pub fn many(cap: usize) -> Vec<Self> {
                    vec![Self { len: 0, cap }]
                }

                pub fn helper() -> usize {
                    Self::MAX
                }

                pub fn len(&self, _extra: usize) -> usize {
                    self.len
                }

                #[requires(delta > 0)]
                pub fn grow(&mut self, delta: usize) {
                    self.cap += delta;
                }

                pub fn into_self(self) -> Self {
                    self
                }
            }
            "#,
        ),
    );
    insta::assert_snapshot!("impl_invariants", render_expansion(&out));

    let out_drop = invariant(
        tokenize("self.len <= self.cap"),
        tokenize(
            r#"
            impl Drop for Buf {
                fn drop(&mut self) {}
            }
            "#,
        ),
    );
    insta::assert_snapshot!("impl_drop_invariant", render_expansion(&out_drop));
}

#[test]
fn expand_options_disable_debug_and_log() {
    let item = r#"
        #[ensures(ret > 0)]
        fn f(x: i32) -> i32 { x }
    "#;

    let disabled = expand_contract_with_options(
        ContractKind::Requires,
        ContractMode::Always,
        tokenize("x > 0"),
        tokenize(item),
        ExpandOptions {
            disable_contracts: true,
            override_debug: false,
            override_log: false,
        },
    );
    insta::assert_snapshot!("opt_disable_fn", render_expansion(&disabled));

    let disabled_impl = expand_contract_with_options(
        ContractKind::Invariant,
        ContractMode::Always,
        tokenize("self.ok"),
        tokenize(
            r#"
            impl S {
                const X: i32 = 1;
                #[requires(a > 0)]
                fn m(&self, a: i32) {}
            }
            "#,
        ),
        ExpandOptions {
            disable_contracts: true,
            override_debug: false,
            override_log: false,
        },
    );
    insta::assert_snapshot!("opt_disable_impl", render_expansion(&disabled_impl));

    let debug_override = expand_contract_with_options(
        ContractKind::Requires,
        ContractMode::Always,
        tokenize("x > 0"),
        tokenize(item),
        ExpandOptions {
            disable_contracts: false,
            override_debug: true,
            override_log: false,
        },
    );
    insta::assert_snapshot!("opt_override_debug", render_expansion(&debug_override));

    let log_always = expand_contract_with_options(
        ContractKind::Requires,
        ContractMode::Always,
        tokenize("x > 0"),
        tokenize(
            r#"
            #[debug_requires(x < 10)]
            #[test_requires(x < 20)]
            fn f(x: i32) -> i32 { x }
            "#,
        ),
        ExpandOptions {
            disable_contracts: false,
            override_debug: false,
            override_log: true,
        },
    );
    insta::assert_snapshot!("opt_override_log", render_expansion(&log_always));

    let inv_override = expand_contract_with_options(
        ContractKind::Invariant,
        ContractMode::Always,
        tokenize("self.ok"),
        tokenize("impl S { fn new() -> Self { Self } fn bump(&mut self) {} }"),
        ExpandOptions {
            disable_contracts: false,
            override_debug: true,
            override_log: true,
        },
    );
    insta::assert_snapshot!("opt_impl_invariant_overrides", render_expansion(&inv_override));
}

#[test]
fn contract_trait_def_and_impl() {
    let out_trait = contract_trait(
        tokenize(""),
        tokenize(
            r#"
            pub trait Repo {
                type Item;

                #[requires(x > 0)]
                #[ensures(ret == old(x) + 1)]
                #[invariant(self.ok())]
                fn update(&mut self, x: i32, (a, b): (i32, i32), out: &mut i32) -> i32;

                #[requires(n > 0)]
                fn create(n: usize) -> Self;

                unsafe fn raw(&self);

                async fn fetch(&self) -> i32 {
                    1
                }
            }
            "#,
        ),
    );
    insta::assert_snapshot!("contract_trait_def", render_expansion(&out_trait));

    let out_disabled = expand_contract_trait_with_options(
        tokenize(""),
        tokenize(
            r#"
            pub trait Simple {
                #[requires(x > 0)]
                fn f(&self, x: i32) -> i32;
            }
            "#,
        ),
        ExpandOptions {
            disable_contracts: true,
            override_debug: false,
            override_log: false,
        },
    );
    insta::assert_snapshot!("contract_trait_disabled", render_expansion(&out_disabled));

    let out_impl = contract_trait(
        tokenize(""),
        tokenize(
            r#"
            impl Repo for MyRepo {
                type Item = i32;
                fn update(&mut self, x: i32, (a, b): (i32, i32), out: &mut i32) -> i32 {
                    *out = a + b;
                    x + 1
                }
            }
            "#,
        ),
    );
    insta::assert_snapshot!("contract_trait_impl", render_expansion(&out_impl));
}

#[test]
fn refined_struct_with_and_without_message() {
    let out_msg = refined(tokenize("self.0 > 0, \"port must be non-zero\""), tokenize("pub struct Port(u16);"));
    insta::assert_snapshot!("refined_with_msg", render_expansion(&out_msg));

    let out_plain = refined(tokenize("self.0 <= 100"), tokenize("pub struct Percentage<T: PartialOrd<u8>>(T);"));
    insta::assert_snapshot!("refined_plain", render_expansion(&out_plain));

    let out_named = refined(
        tokenize("self.start <= self.end, \"start must not exceed end\""),
        tokenize("pub struct OrderedRange<T: PartialOrd> { start: T, end: T }"),
    );
    insta::assert_snapshot!("refined_named_struct", render_expansion(&out_named));

    let out_tuple_serde = refined_with_serde(
        tokenize("serde, self.0 > 0, \"port must be non-zero\""),
        tokenize("pub struct Port(u16);"),
        true,
    );
    insta::assert_snapshot!("refined_tuple_serde", render_expansion(&out_tuple_serde));

    let out_named_serde = refined_with_serde(
        tokenize("serde, self.start <= self.end"),
        tokenize("pub struct OrderedRange<T> where T: PartialOrd { start: T, end: T }"),
        true,
    );
    insta::assert_snapshot!("refined_named_serde", render_expansion(&out_named_serde));

    // Non-serde identifier followed by comma (e.g. `ok, "msg"`) must parse as condition + msg.
    let out_ident_cond = refined_with_serde(tokenize("ok, \"must be ok\""), tokenize("pub struct Flag(bool);"), true);
    assert!(!out_ident_cond.to_string().contains("Serialize"));

    // Non-ident expression followed by comma and bare `serde` ident without comma.
    let out_expr_comma = refined_with_serde(tokenize("1 + 1 == 2, \"math\""), tokenize("pub struct Always(u8);"), true);
    assert!(!out_expr_comma.to_string().contains("Serialize"));

    let out_bare_serde = refined_with_serde(tokenize("serde"), tokenize("pub struct Bare(bool);"), true);
    assert!(!out_bare_serde.to_string().contains("Serialize"));

    // Requesting `serde` when feature is disabled produces a clear compile error.
    let err_no_serde = refined_with_serde(tokenize("serde, self.0 > 0"), tokenize("pub struct Port(u16);"), false);
    assert!(err_no_serde.to_string().contains("requires the `serde` feature"));
}

#[test]
fn unsafe_requires_free_fn_method_and_overrides() {
    let out_free = unsafe_requires(
        tokenize("idx < slice.len()"),
        tokenize(
            r#"
            #[inline(never)]
            pub fn get_item(slice: &[u64], idx: usize) -> u64 {
                slice[idx]
            }
            "#,
        ),
    );
    insta::assert_snapshot!("unsafe_requires_free_fn", render_expansion(&out_free));

    let out_stacked = requires(
        tokenize("!slice.is_empty()"),
        tokenize(
            r#"
            #[unsafe_requires(idx < slice.len())]
            pub fn get_stacked(&self, slice: &[u64], idx: usize) -> u64 {
                slice[idx]
            }
            "#,
        ),
    );
    insta::assert_snapshot!("unsafe_requires_stacked_method", render_expansion(&out_stacked));

    // When override_debug or override_log is enabled, assert_unchecked MUST NOT be emitted.
    let out_debug = expand_contract_with_options(
        ContractKind::UnsafeRequires,
        ContractMode::Always,
        tokenize("idx < slice.len()"),
        tokenize("fn f(slice: &[u64], idx: usize) -> u64 { slice[idx] }"),
        ExpandOptions {
            disable_contracts: false,
            override_debug: true,
            override_log: false,
        },
    );
    assert!(!out_debug.to_string().contains("assert_unchecked"));

    let out_log = expand_contract_with_options(
        ContractKind::UnsafeRequires,
        ContractMode::Always,
        tokenize("idx < slice.len()"),
        tokenize("fn f(slice: &[u64], idx: usize) -> u64 { slice[idx] }"),
        ExpandOptions {
            disable_contracts: false,
            override_debug: false,
            override_log: true,
        },
    );
    assert!(!out_log.to_string().contains("assert_unchecked"));
}

#[test]
fn error_diagnostics() {
    // Bad attr syntax.
    let err1 = requires(tokenize("???"), tokenize("fn f() {}"));
    assert!(err1.to_string().contains("compile_error"));

    // Bad item syntax.
    let err2 = requires(tokenize("true"), tokenize("struct NotAFn;"));
    assert!(err2.to_string().contains("compile_error"));

    // Bad old(...) arity.
    let err3 = ensures(tokenize("old(a, b) > 0"), tokenize("fn f(a: i32, b: i32) {}"));
    assert!(err3.to_string().contains("expects exactly one expression argument"));

    // Non-invariant attribute stacked on impl block.
    let err4 = invariant(tokenize("self.ok"), tokenize("#[requires(true)] impl S { fn f(&self) {} }"));
    assert!(err4.to_string().contains("only `#[invariant]` attributes"));

    // contract_trait errors.
    let err5 = contract_trait(tokenize("unexpected"), tokenize("trait T {}"));
    assert!(err5.to_string().contains("does not accept arguments"));

    let err6 = contract_trait(tokenize(""), tokenize("impl S {}"));
    assert!(err6.to_string().contains("not an inherent `impl`"));

    let err7 = contract_trait(tokenize(""), tokenize("struct S;"));
    assert!(err7.to_string().contains("may only be applied to a `trait`"));

    // refined errors.
    let err8 = refined(tokenize("true"), tokenize("struct Empty {}"));
    assert!(err8.to_string().contains("non-empty named struct"));

    let err_unit = refined(tokenize("true"), tokenize("struct Unit;"));
    assert!(err_unit.to_string().contains("single-field tuple struct"));

    let err9 = refined(tokenize("true"), tokenize("struct Pair(u8, u8);"));
    assert!(err9.to_string().contains("single-field tuple struct"));

    let err10 = refined(tokenize("???"), tokenize("struct Port(u16);"));
    assert!(err10.to_string().contains("compile_error"));

    assert!(
        refined(tokenize("self.0 > 0"), tokenize("fn not_a_struct() {}"))
            .to_string()
            .contains("compile_error")
    );
    assert!(
        requires(tokenize("true"), tokenize("#[ensures(???)] fn f() {}"))
            .to_string()
            .contains("compile_error")
    );
    assert!(
        invariant(tokenize("self.ok"), tokenize("#[invariant(???)] impl S {}"))
            .to_string()
            .contains("compile_error")
    );
    assert!(
        invariant(tokenize("self.ok"), tokenize("impl S { #[requires(???)] fn f(&self) {} }"))
            .to_string()
            .contains("compile_error")
    );
    assert!(
        expand_contract_with_options(
            ContractKind::Invariant,
            ContractMode::Always,
            tokenize("self.ok"),
            tokenize("impl S { #[requires(???)] fn f(&self) {} }"),
            ExpandOptions {
                disable_contracts: true,
                override_debug: false,
                override_log: false,
            },
        )
        .to_string()
        .contains("compile_error")
    );
    assert!(
        invariant(tokenize("self.ok"), tokenize("impl S { #[ensures(old(a, b))] fn f(&self) {} }"))
            .to_string()
            .contains("expects exactly one expression argument")
    );
    assert!(
        contract_trait(tokenize(""), tokenize("trait T { #[requires(???)] fn f(&self); }"))
            .to_string()
            .contains("compile_error")
    );
    assert!(
        contract_trait(tokenize(""), tokenize("trait T { #[ensures(old(a, b))] fn f(&self); }"))
            .to_string()
            .contains("expects exactly one expression argument")
    );
}
