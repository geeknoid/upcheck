//! Kani verification lowering for contracts and `#[modifies(...)]` attributes.

use proc_macro2::{Span, TokenStream};
use quote::{ToTokens, quote};
use syn::{Attribute, Expr, FnArg, Ident, ImplItemFn, Signature, Type};

use crate::ExpandOptions;
use crate::expand::{ConstructorReturn, ReceiverKind, classify_constructor_return, classify_receiver, rewrite_const_returns};
use crate::parse::{
    ContractKind, ContractSpec, RuntimeMode, emit_old_binding, extract_old_captures, is_upcheck_modifies_attr, push_contract_doc_attrs,
    replace_ident_with_expr, replace_self_ident,
};

/// Main entry point for `#[modifies(...)]`.
///
/// At runtime this is a no-op; under `--cfg upcheck_kani` (when contracts are not disabled) it
/// lowers to `#[::kani::modifies(...)]`.
pub(crate) fn expand_modifies(attr: &TokenStream, item: TokenStream, options: ExpandOptions) -> TokenStream {
    match expand_modifies_inner(attr, item, options) {
        Ok(tokens) => tokens,
        Err(err) => err.to_compile_error(),
    }
}

fn expand_modifies_inner(attr: &TokenStream, item: TokenStream, options: ExpandOptions) -> syn::Result<TokenStream> {
    if attr.is_empty() {
        return Err(syn::Error::new(
            Span::call_site(),
            "`#[modifies(...)]` requires at least one target expression",
        ));
    }
    let mut func: ImplItemFn = syn::parse2(item)?;
    if options.kani && !options.disable_contracts {
        func.attrs.push(syn::parse_quote!(#[::kani::modifies(#attr)]));
    }
    Ok(func.to_token_stream())
}

/// Lowers or strips sibling `#[modifies(...)]` attributes on `attrs`.
pub(crate) fn process_sibling_modifies_attrs(attrs: &mut Vec<Attribute>, options: ExpandOptions) -> syn::Result<()> {
    let mut out = Vec::with_capacity(attrs.len());
    for attr in attrs.drain(..) {
        if is_upcheck_modifies_attr(attr.path()) {
            let args: TokenStream = attr.parse_args()?;
            if args.is_empty() {
                return Err(syn::Error::new_spanned(
                    attr,
                    "`#[modifies(...)]` requires at least one target expression",
                ));
            }
            if options.kani && !options.disable_contracts {
                out.push(syn::parse_quote!(#[::kani::modifies(#args)]));
            }
        } else {
            out.push(attr);
        }
    }
    *attrs = out;
    Ok(())
}

fn has_mut_ref_param(sig: &Signature) -> bool {
    sig.inputs.iter().any(|arg| match arg {
        FnArg::Receiver(recv) => matches!(recv.kind, syn::ReceiverKind::Reference(_, _, Some(_))),
        FnArg::Typed(pat_ty) => matches!(pat_ty.ty.as_ref(), Type::Reference(r) if r.mutability.is_some()),
    })
}

fn has_kani_modifies_attr(attrs: &[Attribute]) -> bool {
    attrs
        .iter()
        .any(|attr| attr.path().segments.last().is_some_and(|seg| seg.ident == "modifies"))
}

/// Lowers contracts for Kani (`--cfg upcheck_kani`):
/// - For functions without `&mut` parameters (or with an explicit `#[kani::modifies]`), emits
///   native `#[kani::requires(...)]` and `#[kani::ensures(|__upcheck_ret| ...)]` directly on the
///   un-hoisted function.
/// - For `&mut` functions without `#[kani::modifies]`, emits `::kani::assume(...)` on entry and
///   `::kani::assert(...)` on exit around the body without hoisting.
pub(crate) fn expand_function_kani(func: &mut ImplItemFn, specs: &[ContractSpec], is_drop: bool) -> syn::Result<()> {
    let receiver = classify_receiver(&func.sig);
    let ctor_ret = classify_constructor_return(&func.sig.output);
    let use_native_attrs = !has_mut_ref_param(&func.sig) || has_kani_modifies_attr(&func.attrs);

    if use_native_attrs {
        expand_function_kani_attrs(func, specs, receiver, ctor_ret, is_drop);
        return Ok(());
    }

    expand_function_kani_inline(func, specs, receiver, ctor_ret, is_drop)
}

fn expand_function_kani_attrs(
    func: &mut ImplItemFn,
    specs: &[ContractSpec],
    receiver: ReceiverKind,
    ctor_ret: ConstructorReturn,
    is_drop: bool,
) {
    let ret_deref: Expr = syn::parse_quote!((*__upcheck_ret));
    let mut kani_attrs: Vec<Attribute> = Vec::new();

    for spec in specs {
        match spec.kind {
            ContractKind::Requires => {
                let cond = &spec.cond;
                kani_attrs.push(syn::parse_quote!(#[::kani::requires(#cond)]));
            }
            ContractKind::Ensures => {
                let rewritten = replace_ident_with_expr(&spec.cond, "ret", &ret_deref);
                kani_attrs.push(syn::parse_quote!(#[::kani::ensures(|__upcheck_ret| #rewritten)]));
            }
            ContractKind::Invariant => {
                let cond = &spec.cond;
                if matches!(receiver, ReceiverKind::Ref | ReceiverKind::RefMut | ReceiverKind::Owned) {
                    kani_attrs.push(syn::parse_quote!(#[::kani::requires(#cond)]));
                }
                if matches!(receiver, ReceiverKind::RefMut) && !is_drop {
                    kani_attrs.push(syn::parse_quote!(#[::kani::ensures(|_| #cond)]));
                } else if matches!(receiver, ReceiverKind::Owned | ReceiverKind::None) {
                    let ret_ident = Ident::new("__upcheck_val", Span::call_site());
                    let ret_cond = replace_self_ident(cond, &ret_ident);
                    match ctor_ret {
                        ConstructorReturn::DirectSelf => {
                            kani_attrs.push(syn::parse_quote!(
                                #[::kani::ensures(|__upcheck_ret| { let #ret_ident = __upcheck_ret; #ret_cond })]
                            ));
                        }
                        ConstructorReturn::OptionSelf => {
                            kani_attrs.push(syn::parse_quote!(
                                #[::kani::ensures(|__upcheck_ret| match __upcheck_ret {
                                    ::core::option::Option::Some(#ret_ident) => #ret_cond,
                                    ::core::option::Option::None => true,
                                })]
                            ));
                        }
                        ConstructorReturn::ResultSelf => {
                            kani_attrs.push(syn::parse_quote!(
                                #[::kani::ensures(|__upcheck_ret| match __upcheck_ret {
                                    ::core::result::Result::Ok(#ret_ident) => #ret_cond,
                                    ::core::result::Result::Err(_) => true,
                                })]
                            ));
                        }
                        ConstructorReturn::Other => {}
                    }
                }
            }
        }
    }

    if !kani_attrs.is_empty() {
        push_contract_doc_attrs(&mut func.attrs, specs);
        func.attrs.extend(kani_attrs);
    }
}

/// Collects inline Kani `::kani::assume` preconditions, `old(...)` bindings, and `::kani::assert`
/// postconditions for a function or trait method.
pub(crate) fn collect_kani_inline_checks(
    specs: &[ContractSpec],
    receiver: ReceiverKind,
    ctor_ret: ConstructorReturn,
    is_drop: bool,
    fn_name: &str,
) -> syn::Result<(Vec<TokenStream>, Vec<TokenStream>, Vec<TokenStream>)> {
    let mut pre_assumes = Vec::new();
    let mut post_asserts = Vec::new();
    let mut old_captures = Vec::new();

    for spec in specs {
        match spec.kind {
            ContractKind::Requires => {
                let cond = &spec.cond;
                pre_assumes.push(quote! { ::kani::assume(#cond); });
            }
            ContractKind::Ensures => {
                let mut cond = spec.cond.clone();
                let caps = extract_old_captures(&mut cond, old_captures.len(), RuntimeMode::Always)?;
                old_captures.extend(caps);
                let msg = format!("Postcondition of `{fn_name}` violated: {}", spec.cond_display);
                post_asserts.push(quote! { ::kani::assert(#cond, #msg); });
            }
            ContractKind::Invariant => {
                let cond = &spec.cond;
                if matches!(receiver, ReceiverKind::Ref | ReceiverKind::RefMut | ReceiverKind::Owned) {
                    pre_assumes.push(quote! { ::kani::assume(#cond); });
                }
                if matches!(receiver, ReceiverKind::RefMut) && !is_drop {
                    let msg = format!("Invariant (exit) of `{fn_name}` violated: {}", spec.cond_display);
                    post_asserts.push(quote! { ::kani::assert(#cond, #msg); });
                } else if matches!(receiver, ReceiverKind::Owned | ReceiverKind::None) {
                    let ret_ident = Ident::new("__upcheck_ret", Span::call_site());
                    let ret_cond = replace_self_ident(cond, &ret_ident);
                    let msg = format!("Invariant (exit) of `{fn_name}` violated: {}", spec.cond_display);
                    match ctor_ret {
                        ConstructorReturn::DirectSelf => {
                            post_asserts.push(quote! { { let #ret_ident = &ret; ::kani::assert(#ret_cond, #msg); } });
                        }
                        ConstructorReturn::OptionSelf => {
                            post_asserts.push(quote! {
                                if let ::core::option::Option::Some(ref #ret_ident) = ret {
                                    ::kani::assert(#ret_cond, #msg);
                                }
                            });
                        }
                        ConstructorReturn::ResultSelf => {
                            post_asserts.push(quote! {
                                if let ::core::result::Result::Ok(ref #ret_ident) = ret {
                                    ::kani::assert(#ret_cond, #msg);
                                }
                            });
                        }
                        ConstructorReturn::Other => {}
                    }
                }
            }
        }
    }

    let old_bindings: Vec<TokenStream> = old_captures.iter().map(emit_old_binding).collect();
    Ok((pre_assumes, old_bindings, post_asserts))
}

fn expand_function_kani_inline(
    func: &mut ImplItemFn,
    specs: &[ContractSpec],
    receiver: ReceiverKind,
    ctor_ret: ConstructorReturn,
    is_drop: bool,
) -> syn::Result<()> {
    let fn_name = func.sig.ident.to_string();
    let (pre_assumes, old_bindings, post_asserts) = collect_kani_inline_checks(specs, receiver, ctor_ret, is_drop, &fn_name)?;

    if pre_assumes.is_empty() && post_asserts.is_empty() {
        return Ok(());
    }

    push_contract_doc_attrs(&mut func.attrs, specs);
    let rewritten_body = rewrite_const_returns(&func.block);
    let stmts = &rewritten_body.stmts;

    func.block = if post_asserts.is_empty() {
        syn::parse_quote!({
            #(#pre_assumes)*
            #(#stmts)*
        })
    } else {
        syn::parse_quote!({
            #(#pre_assumes)*
            #(#old_bindings)*
            let ret = '__upcheck_body: {
                #(#stmts)*
            };
            #(#post_asserts)*
            ret
        })
    };

    Ok(())
}
