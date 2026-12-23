//! Implementation of `#[contract_trait]` for traits and trait implementations.

use proc_macro2::{Span, TokenStream};
use quote::{ToTokens, quote};
use syn::parse::{Parse, ParseStream};
use syn::{
    Attribute, FnArg, Ident, ImplItem, ItemImpl, ItemTrait, Pat, Safety, Signature, Token, TraitItem, TraitItemFn, Type, Visibility,
};

use crate::ExpandOptions;
use crate::expand::{
    build_turbofish, classify_constructor_return, classify_receiver, contains_impl_trait, effective_mode, emit_check, emit_invariant_checks,
};
use crate::kani::{collect_kani_inline_checks, process_sibling_modifies_attrs};
use crate::parse::{
    ContractKind, ContractSpec, OldCapture, emit_old_binding, extract_contract_attrs, extract_old_captures, push_contract_doc_attrs,
};

/// Expands `#[contract_trait]` on either a `trait` definition or an `impl Trait for Type` block.
pub(crate) fn expand_contract_trait(attr: TokenStream, item: TokenStream, options: ExpandOptions) -> TokenStream {
    match expand_contract_trait_inner(attr, item, options) {
        Ok(tokens) => tokens,
        Err(err) => err.to_compile_error(),
    }
}

enum ContractTraitTarget {
    Trait(ItemTrait),
    Impl(ItemImpl),
}

impl Parse for ContractTraitTarget {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let fork = input.fork();
        let _ = fork.call(Attribute::parse_outer);
        let _ = fork.parse::<Visibility>();
        let _ = fork.parse::<Token![unsafe]>();
        let _ = fork.parse::<Token![auto]>();
        if fork.peek(Token![trait]) {
            return Ok(Self::Trait(input.parse()?));
        }

        let fork = input.fork();
        let _ = fork.call(Attribute::parse_outer);
        let _ = fork.parse::<Token![unsafe]>();
        let _ = fork.parse::<Token![default]>();
        if fork.peek(Token![impl]) {
            return Ok(Self::Impl(input.parse()?));
        }

        Err(syn::Error::new(
            Span::call_site(),
            "`#[contract_trait]` may only be applied to a `trait` definition or a trait `impl` block",
        ))
    }
}

fn expand_contract_trait_inner(attr: TokenStream, item: TokenStream, options: ExpandOptions) -> syn::Result<TokenStream> {
    if !attr.is_empty() {
        return Err(syn::Error::new_spanned(attr, "`#[contract_trait]` does not accept arguments"));
    }

    match syn::parse2::<ContractTraitTarget>(item)? {
        ContractTraitTarget::Trait(mut item_trait) => expand_trait_def(&mut item_trait, options),
        ContractTraitTarget::Impl(mut item_impl) => expand_trait_impl(&mut item_impl),
    }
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
    process_sibling_modifies_attrs(&mut method.attrs, options)?;
    let hidden_ident = hidden_trait_method_ident(&method.sig.ident);

    let mut hidden_method = TraitItemFn {
        attrs: vec![syn::parse_quote!(#[doc(hidden)])],
        modifiers: method.modifiers.clone(),
        sig: method.sig.clone(),
        default: method.default.take(),
        semi_token: method.semi_token,
    };
    hidden_method.sig.ident = hidden_ident.clone();

    let call_expr = build_trait_forward_call(&mut method, &hidden_ident);
    let (pre_checks, old_bindings, post_checks) = collect_trait_checks(&method.sig, &specs, options)?;

    push_contract_doc_attrs(&mut method.attrs, &specs);
    method.attrs.push(syn::parse_quote!(#[inline(always)]));
    method.attrs.push(syn::parse_quote!(#[allow(
        clippy::inline_always,
        reason = "hoists trait contract check into the call site for optimizer elimination"
    )]));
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
    let mut has_impl_trait_arg = false;

    for (idx, arg) in method.sig.inputs.iter_mut().enumerate() {
        match arg {
            FnArg::Receiver(_) => {
                has_self = true;
            }
            FnArg::Typed(pat_ty) => {
                if contains_impl_trait(&pat_ty.ty) {
                    has_impl_trait_arg = true;
                }
                let ident = if let Pat::Ident(pi) = pat_ty.pat.as_ref()
                    && pi.by_ref.is_none()
                {
                    pi.ident.clone()
                } else {
                    let generated = Ident::new(&format!("__upcheck_arg_{idx}"), Span::call_site());
                    *pat_ty.pat = syn::parse_quote!(#generated);
                    generated
                };
                let is_mut_ref = matches!(
                    pat_ty.ty.as_ref(),
                    Type::Reference(r) if r.mutability.is_some()
                );
                if is_mut_ref {
                    forward_args.push(quote!(&mut *#ident));
                } else {
                    forward_args.push(quote!(#ident));
                }
            }
        }
    }

    let turbofish = if has_impl_trait_arg {
        TokenStream::new()
    } else {
        build_turbofish(&method.sig.generics)
    };
    let await_tok = method.sig.asyncness.as_ref().map(|_| quote!(.await));
    let call_expr = if has_self {
        quote!(self.#hidden_ident #turbofish (#(#forward_args),*) #await_tok)
    } else {
        quote!(Self::#hidden_ident #turbofish (#(#forward_args),*) #await_tok)
    };
    if matches!(method.sig.safety, Safety::Unsafe(_)) {
        quote! {
            #[allow(
                clippy::undocumented_unsafe_blocks,
                reason = "forwarding call inside unsafe trait method contract wrapper"
            )]
            unsafe { #call_expr }
        }
    } else {
        call_expr
    }
}

fn collect_trait_checks(
    sig: &Signature,
    specs: &[ContractSpec],
    options: ExpandOptions,
) -> syn::Result<(Vec<TokenStream>, Vec<TokenStream>, Vec<TokenStream>)> {
    let fn_name = sig.ident.to_string();
    let receiver = classify_receiver(sig);
    let ctor_ret = classify_constructor_return(&sig.output);

    let mut pre_checks = Vec::new();
    let mut post_checks = Vec::new();
    let mut old_captures: Vec<OldCapture> = Vec::new();

    for spec in specs {
        if spec.callee_check {
            return Err(syn::Error::new_spanned(
                &spec.cond,
                "`callee_check` is not supported on `#[contract_trait]` methods",
            ));
        }
    }

    if !options.disable_contracts {
        if options.kani {
            return collect_kani_inline_checks(specs, receiver, ctor_ret, false, &fn_name);
        }
        for spec in specs {
            let Some(mode) = effective_mode(spec.mode, options) else {
                continue;
            };
            match spec.kind {
                ContractKind::Requires => {
                    pre_checks.push(emit_check(
                        mode,
                        &spec.cond,
                        &spec.cond_display,
                        spec.message.as_ref(),
                        "Precondition",
                        &fn_name,
                        options,
                    ));
                }
                ContractKind::Ensures => {
                    let mut cond = spec.cond.clone();
                    let caps = extract_old_captures(&mut cond, old_captures.len(), mode)?;
                    old_captures.extend(caps);
                    post_checks.push(emit_check(
                        mode,
                        &cond,
                        &spec.cond_display,
                        spec.message.as_ref(),
                        "Postcondition",
                        &fn_name,
                        options,
                    ));
                }
                ContractKind::Invariant => {
                    emit_invariant_checks(
                        spec,
                        mode,
                        receiver,
                        ctor_ret,
                        false,
                        &fn_name,
                        options,
                        &mut pre_checks,
                        &mut post_checks,
                    );
                }
            }
        }
    }

    let old_bindings: Vec<TokenStream> = old_captures.iter().map(emit_old_binding).collect();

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
