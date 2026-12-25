//! Snapshot tests for `upcheck_macros_impl` following the `oxidizer` pattern:
//! parse source text into `proc_macro2::TokenStream`, expand, parse back into `syn::File`,
//! format with `prettyplease`, and snapshot with `insta`.

#![expect(clippy::needless_raw_strings, reason = "raw strings keep embedded Rust test fixtures readable")]

use proc_macro2::TokenStream;
use upcheck_macros_impl::{
    ContractKind, ContractMode, ExpandOptions, contract_trait, debug_ensures, debug_invariant, debug_requires, ensures, exists,
    expand_contract_trait_with_options, expand_contract_with_options, forall, invariant, modifies, modifies_with_options,
    quantifier_with_options, requires, test_ensures, test_invariant, test_requires, verify_ensures, verify_invariant, verify_requires,
};

fn invariant_with_options(attr: TokenStream, item: TokenStream, serde: bool, kani: bool) -> TokenStream {
    expand_contract_with_options(
        ContractKind::Invariant,
        ContractMode::Always,
        attr,
        item,
        ExpandOptions {
            serde,
            kani,
            ..ExpandOptions::default()
        },
    )
}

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

    let dbg_req = render_expansion(&debug_requires(tokenize("x > 0"), tokenize(f)));
    assert!(dbg_req.contains("#[cfg(debug_assertions)]"));
    assert!(dbg_req.contains("::core::debug_assert!"));

    let tst_req = render_expansion(&test_requires(tokenize("x > 0"), tokenize(f)));
    assert!(tst_req.contains("#[cfg(test)]"));
    assert!(tst_req.contains("::core::assert!"));

    let dbg_ens = render_expansion(&debug_ensures(tokenize("ret > 0"), tokenize(f)));
    assert!(dbg_ens.contains("#[cfg(debug_assertions)]"));
    assert!(dbg_ens.contains("::core::debug_assert!"));

    let tst_ens = render_expansion(&test_ensures(tokenize("ret > 0"), tokenize(f)));
    assert!(tst_ens.contains("#[cfg(test)]"));
    assert!(tst_ens.contains("::core::assert!"));

    let inv = render_expansion(&invariant(tokenize("self.ok"), tokenize(m)));
    assert!(inv.contains("::core::assert!"));
    assert!(!inv.contains("#[cfg(test)]"));

    let dbg_inv = render_expansion(&debug_invariant(tokenize("self.ok"), tokenize(m)));
    assert!(dbg_inv.contains("#[cfg(debug_assertions)]"));
    assert!(dbg_inv.contains("::core::debug_assert!"));

    let tst_inv = render_expansion(&test_invariant(tokenize("self.ok"), tokenize(m)));
    assert!(tst_inv.contains("#[cfg(test)]"));
    assert!(tst_inv.contains("::core::assert!"));

    // `old(...)` bindings are gated by contract mode in `debug_ensures` and `test_ensures`.
    let dbg_old = render_expansion(&debug_ensures(tokenize("ret == old(x)"), tokenize(f)));
    assert!(dbg_old.contains("#[cfg(debug_assertions)]\n    let __upcheck_old_0"));

    let tst_old = render_expansion(&test_ensures(tokenize("ret == old(x)"), tokenize(f)));
    assert!(tst_old.contains("#[cfg(test)]\n    let __upcheck_old_0"));

    // `self::` module paths are preserved in constructor invariants.
    let self_path = render_expansion(&invariant(
        tokenize("self::is_valid(self.value)"),
        tokenize("impl Foo { fn new(value: i32) -> Self { Self { value } } }"),
    ));
    assert!(self_path.contains("self::is_valid(__upcheck_ret.value)"));

    // `#[invariant(serde, ...)]` on a lifetime-parameterized named struct.
    let lt_serde = render_expansion(&invariant_with_options(
        tokenize("serde, !self.name.is_empty()"),
        tokenize("pub struct Label<'a> { name: &'a str }"),
        true,
        false,
    ));
    assert!(lt_serde.contains("impl<'__upcheck_de: 'a, 'a>"));
    assert!(lt_serde.contains("Deserialize<'__upcheck_de>"));
    assert!(lt_serde.contains("# Contracts"));
    assert!(lt_serde.contains("This type maintains:"));
    assert!(lt_serde.contains("- `! self . name . is_empty ()`"));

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
fn implication_doc_and_edge_cases() {
    // Implication `->` operator (right-associative) and closure `->` preservation.
    let imp = render_expansion(&ensures(
        tokenize("a -> b -> ret > 0"),
        tokenize("fn f(a: bool, b: bool) -> i32 { 1 }"),
    ));
    assert!(imp.contains("! (a) || (! (b) || (ret > 0))"));
    assert!(imp.contains("This function guarantees:"));
    assert!(imp.contains("- `a -> b -> ret > 0`"));

    let closure_imp = render_expansion(&ensures(
        tokenize("(|x: i32| -> i32 { x })(n) > 0 -> ret > 0"),
        tokenize("fn g(n: i32) -> i32 { n }"),
    ));
    assert!(closure_imp.contains("-> i32"));
    assert!(closure_imp.contains("|| (ret > 0)"));

    // Backtick escaping in injected doc comments.
    let backtick_doc = render_expansion(&requires(tokenize("s != \"`\""), tokenize("fn h(s: &str) {}")));
    assert!(backtick_doc.contains("`` s != \"`\" ``"));

    // Cover unsafe/default impl & trait parsing branches, const fn bare return / nested item / closure,
    // and `impl Trait` arg forwarding in `#[contract_trait]`.
    let unsafe_impl = render_expansion(&invariant(tokenize("true"), tokenize("unsafe impl Send for Foo {}")));
    assert!(unsafe_impl.contains("unsafe impl Send for Foo"));
    let default_impl = render_expansion(&invariant(tokenize("true"), tokenize("default impl Foo {}")));
    assert!(default_impl.contains("default impl Foo"));
    let const_bare_ret = render_expansion(&ensures(
        tokenize("true"),
        tokenize(
            r#"
            const fn m(&self, flag: bool) {
                fn inner() { return; }
                let _c = || { return; };
                if flag { return; }
            }
            "#,
        ),
    ));
    assert!(const_bare_ret.contains("break '__upcheck_body;"));

    let unsafe_trait = render_expansion(&contract_trait(
        tokenize(""),
        tokenize("pub unsafe trait UnsafeT { #[requires(true)] fn f<T>(&self, x: impl Copy); }"),
    ));
    assert!(unsafe_trait.contains("pub unsafe trait UnsafeT"));
    let auto_trait = render_expansion(&contract_trait(tokenize(""), tokenize("pub auto trait AutoT {}")));
    assert!(auto_trait.contains("pub auto trait AutoT"));
    let ct_unsafe_impl = render_expansion(&contract_trait(tokenize(""), tokenize("unsafe impl UnsafeT for Foo {}")));
    assert!(ct_unsafe_impl.contains("unsafe impl UnsafeT for Foo"));
    let ct_default_impl = render_expansion(&contract_trait(tokenize(""), tokenize("default impl T for Foo {}")));
    assert!(ct_default_impl.contains("default impl T for Foo"));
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
            ..ExpandOptions::default()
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
            ..ExpandOptions::default()
        },
    );
    insta::assert_snapshot!("opt_disable_impl", render_expansion(&disabled_impl));

    let debug_override = expand_contract_with_options(
        ContractKind::Requires,
        ContractMode::Always,
        tokenize("x > 0"),
        tokenize(item),
        ExpandOptions {
            override_debug: true,
            ..ExpandOptions::default()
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
            override_log: true,
            ..ExpandOptions::default()
        },
    );
    insta::assert_snapshot!("opt_override_log", render_expansion(&log_always));

    let inv_override = expand_contract_with_options(
        ContractKind::Invariant,
        ContractMode::Always,
        tokenize("self.ok"),
        tokenize("impl S { fn new() -> Self { Self } fn bump(&mut self) {} }"),
        ExpandOptions {
            override_debug: true,
            override_log: true,
            ..ExpandOptions::default()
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
            ..ExpandOptions::default()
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
    let out_msg = invariant(tokenize("self.0 > 0, \"port must be non-zero\""), tokenize("pub struct Port(u16);"));
    insta::assert_snapshot!("refined_with_msg", render_expansion(&out_msg));

    let out_plain = invariant(tokenize("self.0 <= 100"), tokenize("pub struct Percentage<T: PartialOrd<u8>>(T);"));
    insta::assert_snapshot!("refined_plain", render_expansion(&out_plain));

    let out_named = invariant(
        tokenize("self.start <= self.end, \"start must not exceed end\""),
        tokenize("pub struct OrderedRange<T: PartialOrd> { start: T, end: T }"),
    );
    insta::assert_snapshot!("refined_named_struct", render_expansion(&out_named));

    let out_tuple_serde = invariant_with_options(
        tokenize("serde, self.0 > 0, \"port must be non-zero\""),
        tokenize("pub struct Port(u16);"),
        true,
        false,
    );
    insta::assert_snapshot!("refined_tuple_serde", render_expansion(&out_tuple_serde));

    let out_named_serde = invariant_with_options(
        tokenize("serde, self.start <= self.end"),
        tokenize("pub struct OrderedRange<T> where T: PartialOrd { start: T, end: T }"),
        true,
        false,
    );
    insta::assert_snapshot!("refined_named_serde", render_expansion(&out_named_serde));

    // Non-serde identifier followed by comma (e.g. `ok, "msg"`) must parse as condition + msg.
    let out_ident_cond = invariant_with_options(tokenize("ok, \"must be ok\""), tokenize("pub struct Flag(bool);"), true, false);
    assert!(!out_ident_cond.to_string().contains("Serialize"));

    // Non-ident expression followed by comma and bare `serde` ident without comma.
    let out_expr_comma = invariant_with_options(tokenize("1 + 1 == 2, \"math\""), tokenize("pub struct Always(u8);"), true, false);
    assert!(!out_expr_comma.to_string().contains("Serialize"));

    let out_bare_serde = invariant_with_options(tokenize("serde"), tokenize("pub struct Bare(bool);"), true, false);
    assert!(!out_bare_serde.to_string().contains("Serialize"));

    // Requesting `serde` when feature is disabled produces a clear compile error.
    let err_no_serde = invariant_with_options(tokenize("serde, self.0 > 0"), tokenize("pub struct Port(u16);"), false, false);
    assert!(err_no_serde.to_string().contains("requires the `serde` feature"));
}

#[test]
fn callee_check_free_fn_method_and_overrides() {
    let out_free = render_expansion(&requires(
        tokenize("callee_check, idx < slice.len()"),
        tokenize(
            r#"
            #[inline(never)]
            pub fn get_item(slice: &[u64], idx: usize) -> u64 {
                slice[idx]
            }
            "#,
        ),
    ));
    assert!(out_free.contains("#[inline(never)]"), "got:\n{out_free}");
    assert!(!out_free.contains("inline(always)"), "got:\n{out_free}");
    assert!(!out_free.contains("__upcheck_body"), "got:\n{out_free}");
    assert!(out_free.contains("::core::assert!"), "got:\n{out_free}");
    assert!(out_free.contains("idx < slice.len()"), "got:\n{out_free}");
    assert!(out_free.contains(" # Contracts"), "got:\n{out_free}");
    assert!(out_free.contains("- `idx < slice . len ()`"), "got:\n{out_free}");

    // Stacked hoisted + callee_check keeps hoisted check in wrapper and callee_check inside body.
    let out_stacked = render_expansion(&requires(
        tokenize("!slice.is_empty()"),
        tokenize(
            r#"
            #[requires(callee_check, idx < slice.len(), "index out of bounds")]
            pub fn get_stacked(&self, slice: &[u64], idx: usize) -> u64 {
                slice[idx]
            }
            "#,
        ),
    ));
    assert!(out_stacked.contains("inline(always)"), "got:\n{out_stacked}");
    assert!(out_stacked.contains("::upcheck::__private::__call_body("), "got:\n{out_stacked}");
    assert!(out_stacked.contains("! slice.is_empty()"), "got:\n{out_stacked}");
    assert!(out_stacked.contains("\"index out of bounds\""), "got:\n{out_stacked}");

    // Non-keyword identifier before comma still parses as condition + custom message.
    let ident_msg = render_expansion(&requires(
        tokenize("ready, \"must be ready\""),
        tokenize("fn run(ready: bool) { let _ = ready; }"),
    ));
    assert!(ident_msg.contains("::core::assert!(ready, \"must be ready\")"), "got:\n{ident_msg}");

    // Override modes on callee_check: override_debug, override_log, disable_contracts.
    let out_debug = render_expansion(&expand_contract_with_options(
        ContractKind::Requires,
        ContractMode::Always,
        tokenize("callee_check, idx < slice.len()"),
        tokenize("fn f(slice: &[u64], idx: usize) -> u64 { slice[idx] }"),
        ExpandOptions {
            override_debug: true,
            ..ExpandOptions::default()
        },
    ));
    assert!(out_debug.contains("debug_assert!"), "got:\n{out_debug}");
    assert!(!out_debug.contains("inline(always)"), "got:\n{out_debug}");

    let out_log = render_expansion(&expand_contract_with_options(
        ContractKind::Requires,
        ContractMode::Always,
        tokenize("callee_check, idx < slice.len()"),
        tokenize("fn f(slice: &[u64], idx: usize) -> u64 { slice[idx] }"),
        ExpandOptions {
            override_log: true,
            ..ExpandOptions::default()
        },
    ));
    assert!(out_log.contains("log_violation"), "got:\n{out_log}");
    assert!(!out_log.contains("inline(always)"), "got:\n{out_log}");

    let out_disabled = render_expansion(&expand_contract_with_options(
        ContractKind::Requires,
        ContractMode::Always,
        tokenize("callee_check, idx < slice.len()"),
        tokenize("fn f(slice: &[u64], idx: usize) -> u64 { slice[idx] }"),
        ExpandOptions {
            disable_contracts: true,
            ..ExpandOptions::default()
        },
    ));
    assert!(!out_disabled.contains("assert!"), "got:\n{out_disabled}");
}

#[test]
fn callee_check_rejects_unsupported_targets() {
    // Reject `callee_check` on ensures, invariant, verify_requires, and contract_trait.
    assert!(
        ensures(tokenize("callee_check, ret > 0"), tokenize("fn f() -> i32 { 1 }"))
            .to_string()
            .contains(
                "`callee_check` is only supported on runtime precondition attributes (`requires`, `debug_requires`, `test_requires`)"
            )
    );
    assert!(
        invariant(tokenize("callee_check, self.ok()"), tokenize("fn f(&self) {}"))
            .to_string()
            .contains(
                "`callee_check` is only supported on runtime precondition attributes (`requires`, `debug_requires`, `test_requires`)"
            )
    );
    assert!(
        verify_requires(tokenize("callee_check, x > 0"), tokenize("fn f(x: i32) {}"))
            .to_string()
            .contains(
                "`callee_check` is only supported on runtime precondition attributes (`requires`, `debug_requires`, `test_requires`)"
            )
    );
    assert!(
        requires(
            tokenize("x > 0"),
            tokenize("#[ensures(callee_check, ret > 0)] fn f(x: i32) -> i32 { x }"),
        )
        .to_string()
        .contains("`callee_check` is only supported on runtime precondition attributes (`requires`, `debug_requires`, `test_requires`)")
    );
    assert!(
        requires(tokenize("self.0 > 0"), tokenize("struct Port(u16);"))
            .to_string()
            .contains("compile_error")
    );
    assert!(
        contract_trait(
            tokenize(""),
            tokenize("pub trait T { #[requires(callee_check, x > 0)] fn f(&self, x: i32); }"),
        )
        .to_string()
        .contains("`callee_check` is not supported on `#[contract_trait]` methods")
    );
    assert!(
        expand_contract_trait_with_options(
            tokenize(""),
            tokenize("pub trait T { #[requires(callee_check, x > 0)] fn f(&self, x: i32); }"),
            ExpandOptions {
                disable_contracts: true,
                ..ExpandOptions::default()
            },
        )
        .to_string()
        .contains("`callee_check` is not supported on `#[contract_trait]` methods")
    );
    assert!(
        expand_contract_trait_with_options(
            tokenize(""),
            tokenize("pub trait T { #[requires(callee_check, x > 0)] fn f(&self, x: i32); }"),
            ExpandOptions {
                kani: true,
                ..ExpandOptions::default()
            },
        )
        .to_string()
        .contains("`callee_check` is not supported on `#[contract_trait]` methods")
    );

    // callee_check combined with old(...) runs before old(...) capture in the wrapper.
    let callee_with_old = render_expansion(&requires(
        tokenize("callee_check, idx < slice.len()"),
        tokenize(
            r#"
            #[ensures(slice[idx] == old(slice[idx]) + 1)]
            fn inc_slot(slice: &mut [u64], idx: usize) {
                slice[idx] += 1;
            }
            "#,
        ),
    ));
    let pre_pos = callee_with_old.find("Precondition of `inc_slot`").expect("precondition present");
    let old_pos = callee_with_old.find("let __upcheck_old_0").expect("old capture present");
    assert!(pre_pos < old_pos, "precondition must precede old capture:\n{callee_with_old}");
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

    // struct invariant errors.
    let err8 = invariant(tokenize("true"), tokenize("struct Empty {}"));
    assert!(err8.to_string().contains("non-empty named struct"));

    let err_unit = invariant(tokenize("true"), tokenize("struct Unit;"));
    assert!(err_unit.to_string().contains("single-field tuple struct"));

    let err9 = invariant(tokenize("true"), tokenize("struct Pair(u8, u8);"));
    assert!(err9.to_string().contains("single-field tuple struct"));

    let err10 = invariant(tokenize("???"), tokenize("struct Port(u16);"));
    assert!(err10.to_string().contains("compile_error"));

    assert!(
        invariant(tokenize("self.0 > 0"), tokenize("struct ???"))
            .to_string()
            .contains("compile_error")
    );
    assert!(
        invariant(tokenize("callee_check, self.0 > 0"), tokenize("struct Port(u16);"))
            .to_string()
            .contains("compile_error")
    );
    assert!(
        debug_invariant(tokenize("self.0 > 0"), tokenize("struct Port(u16);"))
            .to_string()
            .contains("cannot be applied to a `struct`")
    );
    assert!(
        test_invariant(tokenize("self.0 > 0"), tokenize("struct Port(u16);"))
            .to_string()
            .contains("cannot be applied to a `struct`")
    );
    assert!(
        verify_invariant(tokenize("self.0 > 0"), tokenize("struct Port(u16);"))
            .to_string()
            .contains("cannot be applied to a `struct`")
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
                ..ExpandOptions::default()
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

#[test]
#[expect(clippy::too_many_lines, reason = "exercises all Kani lowering shapes in one test")]
fn kani_mode_lowering_contracts_invariants_and_refined() {
    let kani_opts = ExpandOptions {
        kani: true,
        ..ExpandOptions::default()
    };

    // 1. Free function with #[requires(callee_check, ...)], #[requires], and #[ensures] lowers to
    //    native Kani attributes directly on the un-hoisted function (no __upcheck_body).
    let free_fn = expand_contract_with_options(
        ContractKind::Requires,
        ContractMode::Always,
        tokenize("callee_check, b != 0"),
        tokenize(
            r#"
            #[requires(a >= b)]
            #[ensures(ret <= a)]
            pub fn checked_div(a: u32, b: u32) -> u32 {
                a / b
            }
            "#,
        ),
        kani_opts,
    );
    let free_rendered = render_expansion(&free_fn);
    assert!(free_rendered.contains("::kani::requires("));
    assert!(free_rendered.contains("b != 0"));
    assert!(free_rendered.contains("a >= b"));
    assert!(free_rendered.contains("::kani::ensures("));
    assert!(free_rendered.contains("__upcheck_ret"));
    assert!(!free_rendered.contains("__upcheck_body"));
    assert!(!free_rendered.contains("inline(always)"));

    // 2. &mut function without #[kani::modifies] lowers to ::kani::assume / ::kani::assert.
    let mut_fn = expand_contract_with_options(
        ContractKind::Requires,
        ContractMode::Always,
        tokenize("*x < u32::MAX"),
        tokenize(
            r#"
            #[ensures(*x == old(*x) + 1)]
            pub fn inc(x: &mut u32) {
                *x += 1;
            }
            "#,
        ),
        kani_opts,
    );
    let mut_rendered = render_expansion(&mut_fn);
    assert!(mut_rendered.contains("::kani::assume(*x < u32::MAX);"));
    assert!(mut_rendered.contains("::kani::assert("));
    assert!(mut_rendered.contains("__upcheck_old_0"));

    // 3. &mut method with explicit #[kani::modifies] uses native Kani attributes; constructors
    //    and &self methods use native attributes too.
    let impl_kani = expand_contract_with_options(
        ContractKind::Invariant,
        ContractMode::Always,
        tokenize("self.value <= self.max"),
        tokenize(
            r#"
            impl Counter {
                pub fn new(max: u32) -> Self { Self { value: 0, max } }
                pub fn try_new(max: u32) -> Option<Self> { Some(Self { value: 0, max }) }
                pub fn try_res(max: u32) -> Result<Self, ()> { Ok(Self { value: 0, max }) }
                pub fn helper() -> u32 { 0 }
                pub fn get(&self) -> u32 { self.value }
                #[kani::modifies(self)]
                pub fn bump_mod(&mut self) { self.value += 1; }
                pub fn bump_inline(&mut self) { self.value += 1; }
                #[requires(self.value > 0)]
                pub fn read_mut(&mut self) -> u32 { self.value }
            }
            "#,
        ),
        kani_opts,
    );
    let impl_rendered = render_expansion(&impl_kani);
    assert!(impl_rendered.contains("::kani::ensures("));
    assert!(impl_rendered.contains("self . value <= self . max") || impl_rendered.contains("self.value <= self.max"));
    assert!(impl_rendered.contains("::kani::assume(self.value <= self.max);"));

    // 4. &mut method with #[invariant] on Drop (no exit check).
    let drop_kani = expand_contract_with_options(
        ContractKind::Invariant,
        ContractMode::Always,
        tokenize("self.ok"),
        tokenize(
            r#"
            impl Drop for Guard {
                fn drop(&mut self) {}
            }
            "#,
        ),
        kani_opts,
    );
    let drop_rendered = render_expansion(&drop_kani);
    assert!(drop_rendered.contains("::kani::assume(self.ok);"));
    assert!(!drop_rendered.contains("::kani::assert("));

    // 5. &mut constructors returning Self / Option<Self> / Result<Self, _> / () without modifies.
    let mut_ctors = expand_contract_with_options(
        ContractKind::Invariant,
        ContractMode::Always,
        tokenize("self.ok"),
        tokenize(
            r#"
            impl Guard {
                fn a(flag: &mut bool) -> Self { Self { ok: *flag } }
                fn b(flag: &mut bool) -> Option<Self> { Some(Self { ok: *flag }) }
                fn c(flag: &mut bool) -> Result<Self, ()> { Ok(Self { ok: *flag }) }
                fn d(_flag: &mut bool) {}
            }
            "#,
        ),
        kani_opts,
    );
    let mut_ctors_rendered = render_expansion(&mut_ctors);
    assert!(mut_ctors_rendered.contains("::kani::assert("));

    // 6. #[invariant] on struct with kani = true emits `impl ::kani::Arbitrary`.
    let tuple_kani = render_expansion(&invariant_with_options(
        tokenize("self.0 > 0"),
        tokenize("pub struct Port(u16);"),
        false,
        true,
    ));
    assert!(tuple_kani.contains("impl ::kani::Arbitrary for Port"));
    assert!(tuple_kani.contains("impl ::kani::Invariant for Port"));
    assert!(tuple_kani.contains("::kani::assume(<Self as ::upcheck::Invariant>::is_valid(&candidate))"));

    let named_kani = render_expansion(&invariant_with_options(
        tokenize("self.start <= self.end"),
        tokenize("pub struct Range<T: PartialOrd> { start: T, end: T }"),
        false,
        true,
    ));
    assert!(named_kani.contains("impl<T: PartialOrd> ::kani::Arbitrary for Range<T>"));
    assert!(named_kani.contains("impl<T: PartialOrd> ::kani::Invariant for Range<T>"));
    assert!(named_kani.contains("T: ::kani::Arbitrary"));
}

#[test]
#[expect(clippy::too_many_lines, reason = "covers five new DbC/Kani macro features in one test")]
fn verifies_modifies_verify_mode_biconditional_and_quantifiers() {
    let kani_opts = ExpandOptions {
        kani: true,
        ..ExpandOptions::default()
    };
    let disabled_opts = ExpandOptions {
        disable_contracts: true,
        ..ExpandOptions::default()
    };

    // 1. Standalone #[modifies] at runtime, under Kani, when disabled, and empty error.
    let mod_rt = render_expansion(&modifies(tokenize("x"), tokenize("fn f(x: &mut i32) { *x += 1; }")));
    assert!(!mod_rt.contains("modifies"));
    let mod_kani = render_expansion(&modifies_with_options(
        tokenize("x"),
        tokenize("fn f(x: &mut i32) { *x += 1; }"),
        kani_opts,
    ));
    assert!(mod_kani.contains("::kani::modifies(x)"));
    assert!(modifies(tokenize(""), tokenize("fn f() {}")).to_string().contains("compile_error"));

    // 2. Sibling #[modifies] stacked with #[requires]/#[ensures]/#[invariant] and disabled.
    let stacked_kani = render_expansion(&expand_contract_with_options(
        ContractKind::Requires,
        ContractMode::Always,
        tokenize("*x > 0"),
        tokenize("#[modifies(x)] #[ensures(*x > 0)] fn f(x: &mut i32) { *x += 1; }"),
        kani_opts,
    ));
    assert!(stacked_kani.contains("::kani::modifies(x)"));
    assert!(stacked_kani.contains("::kani::ensures("));

    let stacked_rt = render_expansion(&requires(
        tokenize("*x > 0"),
        tokenize("#[modifies(x)] #[ensures(*x > 0)] fn f(x: &mut i32) { *x += 1; }"),
    ));
    assert!(!stacked_rt.contains("modifies"));

    let stacked_disabled_impl = render_expansion(&expand_contract_with_options(
        ContractKind::Invariant,
        ContractMode::Always,
        tokenize("true"),
        tokenize("impl S { #[modifies(self)] fn f(&mut self) {} }"),
        disabled_opts,
    ));
    assert!(!stacked_disabled_impl.contains("modifies"));

    assert!(
        requires(tokenize("true"), tokenize("#[modifies()] fn f() {}"))
            .to_string()
            .contains("compile_error")
    );

    // 3. Verify-only entry points emit doc comments and zero runtime checks.
    let vr = render_expansion(&verify_requires(tokenize("x > 0"), tokenize("fn f(x: i32) -> i32 { x }")));
    assert!(vr.contains("This function requires:"));
    assert!(vr.contains("- `x > 0`"));
    assert!(!vr.contains("assert!"));
    let ve = render_expansion(&verify_ensures(tokenize("ret > 0"), tokenize("fn f(x: i32) -> i32 { x }")));
    assert!(ve.contains("This function guarantees:"));
    assert!(ve.contains("- `ret > 0`"));
    assert!(!ve.contains("assert!"));
    let vi = render_expansion(&verify_invariant(tokenize("self.ok"), tokenize("fn m(&mut self) {}")));
    assert!(vi.contains("This function maintains:"));
    assert!(vi.contains("- `self . ok`"));
    assert!(!vi.contains("assert!"));

    // Verify-only on trait method skips runtime check, and sibling #[verify_invariant] is parsed.
    let vt = render_expansion(&contract_trait(
        tokenize(""),
        tokenize(
            "trait T { #[verify_requires(x > 0)] #[verify_ensures(ret > 0)] #[verify_invariant(self.ok)] fn f(&self, x: i32) -> i32; }",
        ),
    ));
    assert!(vt.contains("This function requires:"));
    assert!(vt.contains("This function guarantees:"));
    assert!(vt.contains("This function maintains:"));
    assert!(!vt.contains("assert!"));

    // 4. Biconditional `<->` and unexpected trailing token diagnostic.
    let iff = render_expansion(&ensures(
        tokenize("a < b <-> ret > 0"),
        tokenize("fn f(a: i32, b: i32) -> i32 { 1 }"),
    ));
    assert!(iff.contains("(a < b) == (ret > 0)"));
    assert!(iff.contains("- `a < b <-> ret > 0`"));
    assert!(
        requires(tokenize("a b"), tokenize("fn f() {}"))
            .to_string()
            .contains("compile_error")
    );

    // 5. Quantifiers `forall!` and `exists!` at runtime, under Kani, typed/untyped, and invalid range error.
    let fa_rt = forall(tokenize("|i in 0..n| slice[i] > 0")).to_string();
    assert!(fa_rt.contains("all"));
    let ex_rt = exists(tokenize("|i: usize in 0..n| slice[i] == 0")).to_string();
    assert!(ex_rt.contains("any"));

    let fa_kani = quantifier_with_options(tokenize("|i in 0..n| slice[i] > 0"), true, kani_opts).to_string();
    assert!(fa_kani.contains(":: kani :: forall !"));
    let ex_kani = quantifier_with_options(tokenize("|i: usize in 0..n| slice[i] == 0"), false, kani_opts).to_string();
    assert!(ex_kani.contains(":: kani :: exists !"));

    assert!(forall(tokenize("|i in 0..=n| true")).to_string().contains("compile_error"));

    // 6. Early return with a value inside a `const fn` method rewrites to `break '__upcheck_body val`.
    let const_ret = render_expansion(&ensures(
        tokenize("ret >= 0"),
        tokenize("const fn clamp(&self, x: i32) -> i32 { if x < 0 { return 0; } x }"),
    ));
    assert!(const_ret.contains("break '__upcheck_body 0"));

    // 7. #[invariant] on struct with both serde and kani enabled, plus bare `serde` ident expression.
    let refined_both = render_expansion(&invariant_with_options(
        tokenize("serde, self.0 > 0"),
        tokenize("pub struct Port(u16);"),
        true,
        true,
    ));
    assert!(refined_both.contains("Serialize"));
    assert!(refined_both.contains("::kani::Invariant"));
    let refined_ident_only = render_expansion(&invariant_with_options(
        tokenize("serde"),
        tokenize("pub struct Flag(bool);"),
        true,
        false,
    ));
    assert!(!refined_ident_only.contains("Serialize"));
}

#[test]
#[expect(clippy::too_many_lines, reason = "consolidates targeted macro expansion edge cases")]
fn targeted_macro_edge_cases_and_kani_lowering() {
    let kani_opts = ExpandOptions {
        kani: true,
        ..ExpandOptions::default()
    };
    let kani_disabled_opts = ExpandOptions {
        kani: true,
        disable_contracts: true,
        ..ExpandOptions::default()
    };
    let disabled_opts = ExpandOptions {
        disable_contracts: true,
        ..ExpandOptions::default()
    };

    // parse.rs: implication/biconditional parse errors and exact trailing-token message.
    assert!(
        requires(tokenize("a ->"), tokenize("fn f() {}"))
            .to_string()
            .contains("compile_error")
    );
    assert!(
        requires(tokenize("<-> b"), tokenize("fn f() {}"))
            .to_string()
            .contains("compile_error")
    );
    assert!(
        requires(tokenize("a <->"), tokenize("fn f() {}"))
            .to_string()
            .contains("compile_error")
    );
    assert!(
        requires(tokenize("a b"), tokenize("fn f() {}"))
            .to_string()
            .contains("unexpected token in contract expression")
    );

    // parse.rs: is_upcheck_modifies_attr path classification.
    let keep_kani_mod = render_expansion(&requires(tokenize("true"), tokenize("#[kani::modifies(x)] fn f(x: &mut i32) {}")));
    assert!(keep_kani_mod.contains("#[kani::modifies(x)]"));
    let keep_deep_kani_mod = render_expansion(&requires(
        tokenize("true"),
        tokenize("#[a::kani::modifies(x)] fn f(x: &mut i32) {}"),
    ));
    assert!(keep_deep_kani_mod.contains("#[a::kani::modifies(x)]"));
    let strip_upcheck_mod = render_expansion(&requires(
        tokenize("true"),
        tokenize("#[upcheck::modifies(x)] fn f(x: &mut i32) {}"),
    ));
    assert!(!strip_upcheck_mod.contains("modifies"));
    let strip_deep_mod = render_expansion(&requires(tokenize("true"), tokenize("#[a::b::modifies(x)] fn f(x: &mut i32) {}")));
    assert!(!strip_deep_mod.contains("modifies"));

    // trait_contract.rs: malformed trait/impl, turbofish with/without impl Trait, verify + runtime.
    assert!(
        contract_trait(tokenize(""), tokenize("trait {}"))
            .to_string()
            .contains("compile_error")
    );
    assert!(
        contract_trait(tokenize(""), tokenize("impl {}"))
            .to_string()
            .contains("compile_error")
    );
    let trait_generics = render_expansion(&contract_trait(
        tokenize(""),
        tokenize(
            r#"
            pub trait G {
                #[verify_requires(x > 0)]
                #[requires(x < 100)]
                fn checked(&self, x: i32);
                fn generic_impl<T>(&self, x: impl Into<T>);
                fn generic_plain<T>(&self, x: T);
            }
            "#,
        ),
    ));
    assert!(trait_generics.contains("::core::assert!(x < 100"));
    assert!(trait_generics.contains("self.__upcheck_trait_generic_impl(x)"));
    assert!(trait_generics.contains("self.__upcheck_trait_generic_plain::<T>(x)"));

    // expand.rs: modifies diagnostics, invalid item, and disabled Kani.
    assert!(
        modifies(tokenize(""), tokenize("fn f() {}"))
            .to_string()
            .contains("requires at least one target expression")
    );
    assert!(
        modifies(tokenize("x"), tokenize("struct NotAFn;"))
            .to_string()
            .contains("compile_error")
    );
    let mod_kani_disabled = render_expansion(&modifies_with_options(
        tokenize("x"),
        tokenize("fn f(x: &mut i32) {}"),
        kani_disabled_opts,
    ));
    assert!(!mod_kani_disabled.contains("modifies"));

    // expand.rs: sibling modifies diagnostics and disabled Kani.
    assert!(
        requires(tokenize("true"), tokenize("#[modifies] fn f() {}"))
            .to_string()
            .contains("compile_error")
    );
    assert!(
        requires(tokenize("true"), tokenize("#[modifies()] fn f() {}"))
            .to_string()
            .contains("requires at least one target expression")
    );
    let sibling_kani_disabled = render_expansion(&expand_contract_with_options(
        ContractKind::Requires,
        ContractMode::Always,
        tokenize("true"),
        tokenize("#[modifies(x)] fn f(x: &mut i32) {}"),
        kani_disabled_opts,
    ));
    assert!(!sibling_kani_disabled.contains("modifies"));
    assert!(
        expand_contract_with_options(
            ContractKind::Invariant,
            ContractMode::Always,
            tokenize("true"),
            tokenize("impl S { #[modifies()] fn f(&mut self) {} }"),
            disabled_opts,
        )
        .to_string()
        .contains("compile_error")
    );
    assert!(
        invariant(tokenize("true"), tokenize("impl S { #[modifies()] fn f(&mut self) {} }"))
            .to_string()
            .contains("compile_error")
    );

    // expand.rs: quantifier parse errors.
    for bad_q in [
        "i in 0..n| true",
        "|123 in 0..n| true",
        "|i: in 0..n| true",
        "|i 0..n| true",
        "|i in 0..n",
        "|i in +| true",
        "|i in 0..n|",
    ] {
        assert!(
            forall(tokenize(bad_q)).to_string().contains("compile_error"),
            "expected error for {bad_q}"
        );
    }
    assert!(
        forall(tokenize("|i in 0..=n| true"))
            .to_string()
            .contains("quantifier expects a half-open range")
    );

    // expand.rs: InvariantTarget / expand_contract_inner diagnostics.
    assert!(
        invariant(tokenize("true"), tokenize("impl {}"))
            .to_string()
            .contains("compile_error")
    );
    assert!(invariant(tokenize("true"), tokenize("fn {}")).to_string().contains("compile_error"));
    assert!(
        requires(tokenize("true"), tokenize("impl S {}"))
            .to_string()
            .contains("compile_error")
    );

    // expand.rs: outer generics fallback, &self returning Self, verify + runtime continue, any vs all.
    let outer_gen = render_expansion(&invariant(
        tokenize("true"),
        tokenize("impl<T> S<T> { #[requires(true)] fn assoc(x: T) -> T { x } }"),
    ));
    assert!(!outer_gen.contains("fn __upcheck_body"));

    let ref_returning_self = render_expansion(&invariant(
        tokenize("self.ok"),
        tokenize("impl S { fn clone_self(&self) -> Self { Self } }"),
    ));
    assert!(ref_returning_self.contains("Invariant (entry)"));
    assert!(!ref_returning_self.contains("Invariant (exit)"));

    let verify_then_runtime = render_expansion(&verify_requires(
        tokenize("x > 0"),
        tokenize("#[requires(x < 10)] fn f(x: i32) -> i32 { x }"),
    ));
    assert!(verify_then_runtime.contains("::core::assert!(x < 10"));

    let inv_plus_verify = render_expansion(&invariant(
        tokenize("self.ok"),
        tokenize("#[verify_requires(x > 0)] fn assoc(x: i32) -> i32 { x }"),
    ));
    assert!(inv_plus_verify.contains("This function requires:"));
    assert!(inv_plus_verify.contains("- `x > 0`"));

    // expand.rs: collect_nested_fn_args, build_turbofish, rewrite_const_returns.
    let by_ref = render_expansion(&requires(tokenize("*x > 0"), tokenize("fn f(ref x: i32) -> i32 { *x }")));
    assert!(!by_ref.contains("fn __upcheck_body"));

    let gen_impl = render_expansion(&requires(tokenize("true"), tokenize("fn f<'a, T>(x: impl Into<&'a T>) {}")));
    assert!(!gen_impl.contains("fn __upcheck_body"));

    let life_impl = render_expansion(&requires(tokenize("true"), tokenize("fn f<'a>(x: impl Into<&'a str>) {}")));
    assert!(life_impl.contains("fn __upcheck_body"));

    let life_only_raw = requires(tokenize("true"), tokenize("fn f<'a>(x: &'a i32) -> &'a i32 { x }"));
    let life_only = render_expansion(&life_only_raw);
    assert!(life_only.contains("fn __upcheck_body"));
    assert!(!life_only_raw.to_string().contains(":: < >"));
    assert!(!life_only.contains("::<>"));

    let nested_const_ret = render_expansion(&ensures(
        tokenize("ret >= 0"),
        tokenize("const fn f(&self, b: bool) -> i32 { let _ = || { return 1; }; if b { return (if b { return 0; } else { 1 }); } 2 }"),
    ));
    assert!(nested_const_ret.contains("return 1;"));
    assert!(nested_const_ret.contains("break '__upcheck_body 0"));
    assert!(nested_const_ret.contains("break '__upcheck_body (if b"));

    // expand.rs: Kani native vs inline lowering (mut ref detection, Drop, constructors, old, helper).
    let kani_mixed_params = render_expansion(&expand_contract_with_options(
        ContractKind::Requires,
        ContractMode::Always,
        tokenize("a > 0"),
        tokenize("fn f(a: i32, b: &mut i32) { *b += a; }"),
        kani_opts,
    ));
    assert!(kani_mixed_params.contains("::kani::assume(a > 0)"));
    assert!(!kani_mixed_params.contains("let ret = '__upcheck_body"));

    let kani_native_ret = render_expansion(&expand_contract_with_options(
        ContractKind::Ensures,
        ContractMode::Always,
        tokenize("ret > 0"),
        tokenize("fn f(x: i32) -> i32 { x }"),
        kani_opts,
    ));
    assert!(
        kani_native_ret.contains("#[::kani::ensures(|__upcheck_ret|(*__upcheck_ret)>0)]"),
        "got:\n{kani_native_ret}"
    );

    let kani_native_drop = render_expansion(&expand_contract_with_options(
        ContractKind::Invariant,
        ContractMode::Always,
        tokenize("self.ok"),
        tokenize("impl Drop for S { #[modifies(self)] fn drop(&mut self) {} }"),
        kani_opts,
    ));
    assert!(kani_native_drop.contains("::kani::requires(self.ok)"));
    assert!(!kani_native_drop.contains("::kani::ensures"));

    let kani_native_impl = render_expansion(&expand_contract_with_options(
        ContractKind::Invariant,
        ContractMode::Always,
        tokenize("self.ok"),
        tokenize(
            r#"
            impl S {
                fn get(&self) -> i32 { 0 }
                fn clone_self(&self) -> Self { Self }
                #[modifies(self)]
                fn inc(&mut self) {}
                fn mk() -> Self { Self }
                fn try_mk() -> Option<Self> { Some(Self) }
                fn res_mk() -> Result<Self, ()> { Ok(Self) }
                fn helper() -> i32 { 0 }
            }
            "#,
        ),
        kani_opts,
    ));
    let (before_clone_self, _) = kani_native_impl.split_once("fn clone_self").expect("clone_self present");
    let clone_self_attrs = before_clone_self.rsplit_once('}').expect("prev fn").1;
    assert!(clone_self_attrs.contains("::kani::requires(self.ok)"));
    assert!(!clone_self_attrs.contains("::kani::ensures"));
    assert!(kani_native_impl.contains("::kani::requires(self.ok)"), "got:\n{kani_native_impl}");
    assert!(kani_native_impl.contains("::kani::ensures(|_|self.ok)"), "got:\n{kani_native_impl}");
    assert!(
        kani_native_impl.contains("__upcheck_val = __upcheck_ret;__upcheck_val.ok"),
        "got:\n{kani_native_impl}"
    );
    assert!(
        kani_native_impl.contains("::core::option::Option::Some(__upcheck_val)"),
        "got:\n{kani_native_impl}"
    );
    assert!(
        kani_native_impl.contains("::core::result::Result::Ok(__upcheck_val)"),
        "got:\n{kani_native_impl}"
    );
    assert!(!kani_native_impl.contains("fn helper() -> i32 {\n        0\n    }\n}\n\n///"));
    // Verify `helper` has no doc comment or kani attribute attached right above it.
    let (before_helper, _) = kani_native_impl.split_once("fn helper()").expect("helper present");
    let after_prev_fn = before_helper.rsplit_once('}').expect("prev fn").1;
    assert!(!after_prev_fn.contains("# Contracts"));
    assert!(!after_prev_fn.contains("::kani::"));

    // Inline Kani: bad old(...) error, valid old(...), Drop, constructors, helper.
    assert!(
        expand_contract_with_options(
            ContractKind::Ensures,
            ContractMode::Always,
            tokenize("old(a, b) > 0"),
            tokenize("fn bad(x: &mut i32) {}"),
            kani_opts,
        )
        .to_string()
        .contains("compile_error")
    );
    let kani_inline_old = render_expansion(&expand_contract_with_options(
        ContractKind::Ensures,
        ContractMode::Always,
        tokenize("*x == old(*x) + 1"),
        tokenize("fn inc(x: &mut i32) { *x += 1; }"),
        kani_opts,
    ));
    assert!(kani_inline_old.contains("let __upcheck_old_0 = { *x };"), "got:\n{kani_inline_old}");
    assert!(kani_inline_old.contains("::kani::assert"), "got:\n{kani_inline_old}");
    assert!(kani_inline_old.contains("*x == __upcheck_old_0 + 1"), "got:\n{kani_inline_old}");

    let kani_inline_drop = render_expansion(&expand_contract_with_options(
        ContractKind::Invariant,
        ContractMode::Always,
        tokenize("self.ok"),
        tokenize("impl Drop for S { fn drop(&mut self) {} }"),
        kani_opts,
    ));
    assert!(kani_inline_drop.contains("::kani::assume(self.ok)"));
    assert!(!kani_inline_drop.contains("::kani::assert"));

    let kani_inline_impl = render_expansion(&expand_contract_with_options(
        ContractKind::Invariant,
        ContractMode::Always,
        tokenize("self.ok"),
        tokenize(
            r#"
            impl S {
                fn inc(&mut self) {}
                fn clone_with(&self, x: &mut i32) -> Self { *x += 1; Self }
                fn mk(x: &mut i32) -> Self { Self }
                fn try_mk(x: &mut i32) -> Option<Self> { Some(Self) }
                fn res_mk(x: &mut i32) -> Result<Self, ()> { Ok(Self) }
                fn helper(x: &mut i32) -> i32 { 0 }
            }
            "#,
        ),
        kani_opts,
    ));
    let (_, after_clone_with) = kani_inline_impl.split_once("fn clone_with").expect("clone_with present");
    let clone_with_body = after_clone_with.split_once("fn mk").expect("mk present").0;
    assert!(clone_with_body.contains("::kani::assume(self.ok)"));
    assert!(!clone_with_body.contains("::kani::assert"));
    assert!(kani_inline_impl.contains("# Contracts"));
    assert!(kani_inline_impl.contains("::kani::assume(self.ok);"), "got:\n{kani_inline_impl}");
    assert!(kani_inline_impl.contains("::kani::assert"), "got:\n{kani_inline_impl}");
    assert!(
        kani_inline_impl.contains("Invariant (exit) of `inc` violated"),
        "got:\n{kani_inline_impl}"
    );
    assert!(kani_inline_impl.contains("let __upcheck_ret = &ret;"));
    assert!(kani_inline_impl.contains("::core::option::Option::Some(ref __upcheck_ret) = ret"));
    assert!(kani_inline_impl.contains("::core::result::Result::Ok(ref __upcheck_ret) = ret"));
    let (before_inline_helper, _) = kani_inline_impl
        .split_once("fn helper(x: &mut i32)")
        .expect("inline helper present");
    let after_prev_inline = before_inline_helper.rsplit_once('}').expect("prev fn").1;
    assert!(!after_prev_inline.contains("# Contracts"));

    // Trait contracts under Kani lower active and verify_* attributes to ::kani::assume/assert,
    // and process sibling #[modifies(...)] attributes.
    let trait_kani = render_expansion(&expand_contract_trait_with_options(
        tokenize(""),
        tokenize(
            r#"
            pub trait Counter {
                #[modifies(self)]
                #[verify_requires(delta > 0)]
                #[verify_ensures(ret == old(self.val()) + delta)]
                #[verify_invariant(self.ok())]
                fn add(&mut self, delta: u32) -> u32;
            }
            "#,
        ),
        kani_opts,
    ));
    assert!(trait_kani.contains("::kani::modifies(self)"), "got:\n{trait_kani}");
    assert!(trait_kani.contains("::kani::assume(delta > 0);"), "got:\n{trait_kani}");
    assert!(trait_kani.contains("::kani::assume(self.ok());"), "got:\n{trait_kani}");
    assert!(trait_kani.contains("let __upcheck_old_0 = { self.val() };"), "got:\n{trait_kani}");
    assert!(trait_kani.contains("::kani::assert(self.ok()"), "got:\n{trait_kani}");
    assert!(!trait_kani.contains("::core::assert!"), "got:\n{trait_kani}");

    let trait_mod_rt = render_expansion(&contract_trait(
        tokenize(""),
        tokenize("pub trait T { #[modifies(self)] #[requires(x > 0)] fn bump(&mut self, x: i32); }"),
    ));
    assert!(!trait_mod_rt.contains("modifies"));
    assert!(
        contract_trait(tokenize(""), tokenize("pub trait T { #[modifies()] fn bump(&mut self); }"))
            .to_string()
            .contains("compile_error")
    );

    // Default runtime failure messages preserve `->`, `<->`, and `old(...)` verbatim.
    let impl_msg = render_expansion(&requires(tokenize("a -> b"), tokenize("fn f(a: bool, b: bool) {}")));
    assert!(impl_msg.contains("Precondition of `f` violated: a -> b"), "got:\n{impl_msg}");
    let iff_msg = render_expansion(&ensures(tokenize("a <-> ret"), tokenize("fn f(a: bool) -> bool { a }")));
    assert!(iff_msg.contains("Postcondition of `f` violated: a <-> ret"), "got:\n{iff_msg}");
    let old_msg = render_expansion(&ensures(tokenize("*x == old(*x) + 1"), tokenize("fn f(x: &mut i32) { *x += 1; }")));
    assert!(
        old_msg.contains("Postcondition of `f` violated: * x == old (* x) + 1"),
        "got:\n{old_msg}"
    );
}

#[test]
fn method_inline_attrs_route_to_matching_call_body_helper() {
    let default_out = render_expansion(&requires(tokenize("x > 0"), tokenize("fn m(&self, x: i32) -> i32 { x }")));
    assert!(default_out.contains("::upcheck::__private::__call_body("), "got:\n{default_out}");
    assert!(!default_out.contains("__call_body_"), "got:\n{default_out}");

    let inline_out = render_expansion(&requires(tokenize("x > 0"), tokenize("#[inline] fn m(&self, x: i32) -> i32 { x }")));
    assert!(
        inline_out.contains("::upcheck::__private::__call_body_inline("),
        "got:\n{inline_out}"
    );

    let always_out = render_expansion(&requires(
        tokenize("x > 0"),
        tokenize("#[inline(always)] fn m(&self, x: i32) -> i32 { x }"),
    ));
    assert!(
        always_out.contains("::upcheck::__private::__call_body_always("),
        "got:\n{always_out}"
    );

    let never_out = render_expansion(&requires(
        tokenize("x > 0"),
        tokenize("#[inline(never)] fn m(&self, x: i32) -> i32 { x }"),
    ));
    assert!(never_out.contains("::upcheck::__private::__call_body_never("), "got:\n{never_out}");

    let fallback_out = render_expansion(&requires(
        tokenize("x > 0"),
        tokenize("#[inline(unknown)] fn m(&self, x: i32) -> i32 { x }"),
    ));
    assert!(fallback_out.contains("::upcheck::__private::__call_body("), "got:\n{fallback_out}");
    assert!(!fallback_out.contains("__call_body_"), "got:\n{fallback_out}");
}
