//! Implementation of `#[contract_trait]` for traits and trait implementations.

use proc_macro2::{Span, TokenStream};
use quote::{ToTokens, quote};
use syn::{FnArg, Ident, ImplItem, ItemImpl, ItemTrait, Pat, TraitItem, TraitItemFn};

use crate::ExpandOptions;
use crate::expand::{effective_mode, emit_check};
use crate::parse::{ContractKind, ContractSpec, OldCapture, extract_contract_attrs, extract_old_captures};

/// Expands `#[contract_trait]` on either a `trait` definition or an `impl Trait for Type` block.
pub fn expand_contract_trait(attr: TokenStream, item: TokenStream, options: ExpandOptions) -> TokenStream {
    match expand_contract_trait_inner(attr, item, options) {
        Ok(tokens) => tokens,
        Err(err) => err.to_compile_error(),
    }
}

fn expand_contract_trait_inner(attr: TokenStream, item: TokenStream, options: ExpandOptions) -> syn::Result<TokenStream> {
    if !attr.is_empty() {
        return Err(syn::Error::new_spanned(attr, "`#[contract_trait]` does not accept arguments"));
    }

    if let Ok(mut item_trait) = syn::parse2::<ItemTrait>(item.clone()) {
        return expand_trait_def(&mut item_trait, options);
    }

    if let Ok(mut item_impl) = syn::parse2::<ItemImpl>(item) {
        return expand_trait_impl(&mut item_impl);
    }

    Err(syn::Error::new(
        Span::call_site(),
        "`#[contract_trait]` may only be applied to a `trait` definition or a trait `impl` block",
    ))
}

fn hidden_trait_method_ident(ident: &Ident) -> Ident {
    Ident::new(&format!("__upcheck_trait_{ident}"), ident.span())
}

fn expand_trait_def(item_trait: &mut ItemTrait, options: ExpandOptions) -> syn::Result<TokenStream> {
    let mut new_items = Vec::new();

    for item in item_trait.items.drain(..) {
        match item {
            TraitItem::Fn(method) => {
                let (stub, hidden) = expand_trait_method(method, options)?;
                new_items.push(TraitItem::Fn(stub));
                new_items.push(TraitItem::Fn(hidden));
            }
            other => new_items.push(other),
        }
    }

    item_trait.items = new_items;
    Ok(item_trait.to_token_stream())
}

fn expand_trait_method(mut method: TraitItemFn, options: ExpandOptions) -> syn::Result<(TraitItemFn, TraitItemFn)> {
    let specs = extract_contract_attrs(&mut method.attrs)?;
    let hidden_ident = hidden_trait_method_ident(&method.sig.ident);

    let mut hidden_method = TraitItemFn {
        attrs: vec![syn::parse_quote!(#[doc(hidden)])],
        sig: method.sig.clone(),
        default: method.default.take(),
        semi_token: method.semi_token,
    };
    hidden_method.sig.ident = hidden_ident.clone();

    let call_expr = build_trait_forward_call(&mut method, &hidden_ident);
    let (pre_checks, old_bindings, post_checks) = collect_trait_checks(&method.sig.ident.to_string(), &specs, options)?;

    method.attrs.push(syn::parse_quote!(#[inline(always)]));
    method.attrs.push(syn::parse_quote!(#[allow(clippy::inline_always)]));
    method.semi_token = None;
    method.default = Some(if post_checks.is_empty() {
        syn::parse_quote!({
            #(#pre_checks)*
            #call_expr
        })
    } else {
        syn::parse_quote!({
            #(#pre_checks)*
            #(#old_bindings)*
            let ret = #call_expr;
            #(#post_checks)*
            ret
        })
    });

    Ok((method, hidden_method))
}

fn build_trait_forward_call(method: &mut TraitItemFn, hidden_ident: &Ident) -> TokenStream {
    let mut forward_args = Vec::with_capacity(method.sig.inputs.len());
    let mut has_self = false;

    for (idx, arg) in method.sig.inputs.iter_mut().enumerate() {
        match arg {
            FnArg::Receiver(_) => {
                has_self = true;
            }
            FnArg::Typed(pat_ty) => {
                let ident = if let Pat::Ident(pi) = pat_ty.pat.as_ref() {
                    pi.ident.clone()
                } else {
                    let generated = Ident::new(&format!("__upcheck_arg_{idx}"), Span::call_site());
                    *pat_ty.pat = syn::parse_quote!(#generated);
                    generated
                };
                let is_mut_ref = matches!(
                    pat_ty.ty.as_ref(),
                    syn::Type::Reference(r) if r.mutability.is_some()
                );
                if is_mut_ref {
                    forward_args.push(quote!(&mut *#ident));
                } else {
                    forward_args.push(quote!(#ident));
                }
            }
        }
    }

    let await_tok = method.sig.asyncness.as_ref().map(|_| quote!(.await));
    let call_expr = if has_self {
        quote!(self.#hidden_ident(#(#forward_args),*) #await_tok)
    } else {
        quote!(Self::#hidden_ident(#(#forward_args),*) #await_tok)
    };
    if method.sig.unsafety.is_some() {
        quote!(unsafe { #call_expr })
    } else {
        call_expr
    }
}

fn collect_trait_checks(
    fn_name: &str,
    specs: &[ContractSpec],
    options: ExpandOptions,
) -> syn::Result<(Vec<TokenStream>, Vec<TokenStream>, Vec<TokenStream>)> {
    let mut pre_checks = Vec::new();
    let mut post_checks = Vec::new();
    let mut old_captures: Vec<OldCapture> = Vec::new();

    if !options.disable_contracts {
        for spec in specs {
            let mode = effective_mode(spec.mode, options);
            match spec.kind {
                ContractKind::Requires | ContractKind::UnsafeRequires => {
                    pre_checks.push(emit_check(
                        mode,
                        &spec.cond,
                        spec.message.as_ref(),
                        "Pre-condition",
                        fn_name,
                        options,
                    ));
                }
                ContractKind::Ensures => {
                    let mut cond = spec.cond.clone();
                    let caps = extract_old_captures(&mut cond, old_captures.len())?;
                    old_captures.extend(caps);
                    post_checks.push(emit_check(mode, &cond, spec.message.as_ref(), "Post-condition", fn_name, options));
                }
                ContractKind::Invariant => {
                    pre_checks.push(emit_check(
                        mode,
                        &spec.cond,
                        spec.message.as_ref(),
                        "Invariant (entry)",
                        fn_name,
                        options,
                    ));
                    post_checks.push(emit_check(
                        mode,
                        &spec.cond,
                        spec.message.as_ref(),
                        "Invariant (exit)",
                        fn_name,
                        options,
                    ));
                }
            }
        }
    }

    let old_bindings: Vec<TokenStream> = old_captures
        .iter()
        .map(|cap| {
            let ident = &cap.ident;
            let expr = &cap.expr;
            quote! { let #ident = { #expr }; }
        })
        .collect();

    Ok((pre_checks, old_bindings, post_checks))
}

fn expand_trait_impl(item_impl: &mut ItemImpl) -> syn::Result<TokenStream> {
    if item_impl.trait_.is_none() {
        return Err(syn::Error::new_spanned(
            &item_impl.self_ty,
            "`#[contract_trait]` can only be applied to a trait `impl`, not an inherent `impl`",
        ));
    }

    for item in &mut item_impl.items {
        if let ImplItem::Fn(method) = item {
            method.sig.ident = hidden_trait_method_ident(&method.sig.ident);
        }
    }

    Ok(item_impl.to_token_stream())
}
