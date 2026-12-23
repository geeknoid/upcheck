//! Expansion of `#[requires]`, `#[ensures]`, and `#[invariant]` attributes into
//! `#[inline(always)]` hoisted stubs with out-of-line bodies.

use proc_macro2::{Span, TokenStream};
use quote::{ToTokens, quote};
use syn::visit_mut::VisitMut;
use syn::{Attribute, Expr, FnArg, GenericParam, Ident, ImplItem, ImplItemFn, ItemImpl, Pat, ReturnType, Signature, Type};

use crate::ExpandOptions;
use crate::parse::{
    ContractArgs, ContractKind, ContractMode, ContractSpec, OldCapture, expr_display, extract_contract_attrs, extract_old_captures,
    replace_self_ident,
};

/// Main entry point for `#[requires]`, `#[ensures]`, and `#[invariant]` (and `debug_*`/`test_*`).
pub fn expand_contract(
    kind: ContractKind,
    mode: ContractMode,
    attr: TokenStream,
    item: TokenStream,
    options: ExpandOptions,
) -> TokenStream {
    match expand_contract_inner(kind, mode, attr, item, options) {
        Ok(tokens) => tokens,
        Err(err) => err.to_compile_error(),
    }
}

fn expand_contract_inner(
    kind: ContractKind,
    mode: ContractMode,
    attr: TokenStream,
    item: TokenStream,
    options: ExpandOptions,
) -> syn::Result<TokenStream> {
    let args: ContractArgs = syn::parse2(attr)?;
    let first_spec = ContractSpec {
        kind,
        mode,
        cond: args.cond,
        message: args.message,
    };

    // An `#[invariant]` attribute may be placed on an `impl` block.
    if kind == ContractKind::Invariant
        && let Ok(mut item_impl) = syn::parse2::<ItemImpl>(item.clone())
    {
        return expand_impl_invariants(first_spec, &mut item_impl, options);
    }

    // Parse as `ImplItemFn`, which accepts both free functions and methods (with or without `self`).
    let mut func: ImplItemFn = syn::parse2(item)?;
    let mut specs = vec![first_spec];
    let sibling_specs = extract_contract_attrs(&mut func.attrs)?;
    specs.extend(sibling_specs);

    if options.disable_contracts {
        return Ok(func.to_token_stream());
    }

    expand_function(&mut func, &specs, false, options)?;
    Ok(func.to_token_stream())
}

/// Expands `#[invariant]` attributes placed on an `impl` block across all methods in that block.
fn expand_impl_invariants(first_spec: ContractSpec, item_impl: &mut ItemImpl, options: ExpandOptions) -> syn::Result<TokenStream> {
    let mut impl_invariants = vec![first_spec];
    let sibling_specs = extract_contract_attrs(&mut item_impl.attrs)?;
    for spec in sibling_specs {
        if spec.kind != ContractKind::Invariant {
            return Err(syn::Error::new_spanned(
                spec.cond,
                "only `#[invariant]` attributes may be placed on an `impl` block",
            ));
        }
        impl_invariants.push(spec);
    }

    let is_drop = item_impl
        .trait_
        .as_ref()
        .is_some_and(|(_, path, _)| path.segments.last().is_some_and(|s| s.ident == "Drop"));

    if options.disable_contracts {
        for item in &mut item_impl.items {
            if let ImplItem::Fn(method) = item {
                let _ = extract_contract_attrs(&mut method.attrs)?;
            }
        }
        return Ok(item_impl.to_token_stream());
    }

    for item in &mut item_impl.items {
        if let ImplItem::Fn(method) = item {
            let mut method_specs = impl_invariants.clone();
            let own_specs = extract_contract_attrs(&mut method.attrs)?;
            method_specs.extend(own_specs);
            expand_function(method, &method_specs, is_drop, options)?;
        }
    }

    Ok(item_impl.to_token_stream())
}

/// How the function receives `self`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ReceiverKind {
    /// No `self` parameter (free function or associated function).
    None,
    /// Shared reference `&self`.
    Ref,
    /// Mutable reference `&mut self`.
    RefMut,
    /// By-value `self`.
    Owned,
}

fn classify_receiver(sig: &Signature) -> ReceiverKind {
    match sig.inputs.first() {
        Some(FnArg::Receiver(recv)) => {
            if recv.reference.is_some() {
                if recv.mutability.is_some() {
                    ReceiverKind::RefMut
                } else {
                    ReceiverKind::Ref
                }
            } else {
                ReceiverKind::Owned
            }
        }
        _ => ReceiverKind::None,
    }
}

/// Return shape for constructor invariant checking.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ConstructorReturn {
    /// Returns `Self`.
    DirectSelf,
    /// Returns `Option<Self>`.
    OptionSelf,
    /// Returns `Result<Self, _>`.
    ResultSelf,
    /// Something else.
    Other,
}

fn classify_constructor_return(output: &ReturnType) -> ConstructorReturn {
    let ReturnType::Type(_, ty) = output else {
        return ConstructorReturn::Other;
    };
    if let Type::Path(tp) = ty.as_ref()
        && tp.qself.is_none()
    {
        if tp.path.is_ident("Self") {
            return ConstructorReturn::DirectSelf;
        }
        if let Some(last) = tp.path.segments.last()
            && let syn::PathArguments::AngleBracketed(args) = &last.arguments
            && let Some(syn::GenericArgument::Type(Type::Path(inner))) = args.args.first()
            && inner.qself.is_none()
            && inner.path.is_ident("Self")
        {
            if last.ident == "Option" {
                return ConstructorReturn::OptionSelf;
            }
            if last.ident == "Result" {
                return ConstructorReturn::ResultSelf;
            }
        }
    }
    ConstructorReturn::Other
}

/// Expands a single function or method with the collected `specs` into an `#[inline(always)]`
/// wrapper stub plus an out-of-line body.
pub fn expand_function(func: &mut ImplItemFn, specs: &[ContractSpec], is_drop: bool, options: ExpandOptions) -> syn::Result<()> {
    let fn_name = func.sig.ident.to_string();
    let receiver = classify_receiver(&func.sig);
    let ctor_ret = classify_constructor_return(&func.sig.output);

    let mut pre_checks = Vec::new();
    let mut body_assumes = Vec::new();
    let mut post_checks = Vec::new();
    let mut old_captures: Vec<OldCapture> = Vec::new();

    for spec in specs {
        let mode = effective_mode(spec.mode, options);
        match spec.kind {
            ContractKind::Requires => {
                pre_checks.push(emit_check(
                    mode,
                    &spec.cond,
                    spec.message.as_ref(),
                    "Pre-condition",
                    &fn_name,
                    options,
                ));
            }
            ContractKind::UnsafeRequires => {
                pre_checks.push(emit_check(
                    mode,
                    &spec.cond,
                    spec.message.as_ref(),
                    "Pre-condition",
                    &fn_name,
                    options,
                ));
                if matches!(mode, ContractMode::Always) && !options.override_log {
                    let cond = &spec.cond;
                    body_assumes.push(quote! {
                        #[allow(clippy::undocumented_unsafe_blocks)]
                        unsafe {
                            ::core::hint::assert_unchecked(#cond);
                        }
                    });
                }
            }
            ContractKind::Ensures => {
                let mut cond = spec.cond.clone();
                let caps = extract_old_captures(&mut cond, old_captures.len())?;
                old_captures.extend(caps);
                post_checks.push(emit_check(mode, &cond, spec.message.as_ref(), "Post-condition", &fn_name, options));
            }
            ContractKind::Invariant => {
                emit_invariant_checks(
                    spec,
                    mode,
                    receiver,
                    ctor_ret,
                    is_drop,
                    &fn_name,
                    options,
                    &mut pre_checks,
                    &mut post_checks,
                );
            }
        }
    }

    // If an invariant was attached to a static helper that doesn't return Self and has no
    // preconditions/postconditions, skip wrapping.
    if pre_checks.is_empty() && post_checks.is_empty() {
        return Ok(());
    }

    let body_inline_attr = extract_inline_attr(&mut func.attrs);
    func.attrs.push(syn::parse_quote!(#[inline(always)]));
    func.attrs.push(syn::parse_quote!(#[allow(clippy::inline_always)]));

    let old_bindings: Vec<TokenStream> = old_captures
        .iter()
        .map(|cap| {
            let ident = &cap.ident;
            let expr = &cap.expr;
            quote! { let #ident = { #expr }; }
        })
        .collect();

    let body_block = prepend_body_assumes(&func.block, &body_assumes);
    let body_call = build_body_call(&func.sig, &body_block, body_inline_attr.as_ref());

    let new_block: syn::Block = if post_checks.is_empty() {
        syn::parse_quote!({
            #(#pre_checks)*
            #body_call
        })
    } else {
        syn::parse_quote!({
            #(#pre_checks)*
            #(#old_bindings)*
            let ret = #body_call;
            #(#post_checks)*
            ret
        })
    };

    func.block = new_block;
    Ok(())
}

fn prepend_body_assumes(orig_block: &syn::Block, body_assumes: &[TokenStream]) -> syn::Block {
    if body_assumes.is_empty() {
        orig_block.clone()
    } else {
        let stmts = &orig_block.stmts;
        syn::parse_quote!({
            #(#body_assumes)*
            #(#stmts)*
        })
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "internal helper passing already-classified function metadata"
)]
fn emit_invariant_checks(
    spec: &ContractSpec,
    mode: ContractMode,
    receiver: ReceiverKind,
    ctor_ret: ConstructorReturn,
    is_drop: bool,
    fn_name: &str,
    options: ExpandOptions,
    pre_checks: &mut Vec<TokenStream>,
    post_checks: &mut Vec<TokenStream>,
) {
    match receiver {
        ReceiverKind::Ref => {
            pre_checks.push(emit_check(
                mode,
                &spec.cond,
                spec.message.as_ref(),
                "Invariant (entry)",
                fn_name,
                options,
            ));
        }
        ReceiverKind::RefMut => {
            pre_checks.push(emit_check(
                mode,
                &spec.cond,
                spec.message.as_ref(),
                "Invariant (entry)",
                fn_name,
                options,
            ));
            if !is_drop {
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
        ReceiverKind::Owned => {
            pre_checks.push(emit_check(
                mode,
                &spec.cond,
                spec.message.as_ref(),
                "Invariant (entry)",
                fn_name,
                options,
            ));
            emit_constructor_exit_invariant(spec, mode, ctor_ret, fn_name, options, post_checks);
        }
        ReceiverKind::None => {
            emit_constructor_exit_invariant(spec, mode, ctor_ret, fn_name, options, post_checks);
        }
    }
}

fn emit_constructor_exit_invariant(
    spec: &ContractSpec,
    mode: ContractMode,
    ctor_ret: ConstructorReturn,
    fn_name: &str,
    options: ExpandOptions,
    post_checks: &mut Vec<TokenStream>,
) {
    let ret_ident = Ident::new("__upcheck_ret", Span::call_site());
    let ret_cond = replace_self_ident(&spec.cond, &ret_ident);
    let check = emit_check(mode, &ret_cond, spec.message.as_ref(), "Invariant (exit)", fn_name, options);

    match ctor_ret {
        ConstructorReturn::DirectSelf => {
            post_checks.push(quote! {
                {
                    let #ret_ident = &ret;
                    #check
                }
            });
        }
        ConstructorReturn::OptionSelf => {
            post_checks.push(quote! {
                if let ::core::option::Option::Some(ref #ret_ident) = ret {
                    #check
                }
            });
        }
        ConstructorReturn::ResultSelf => {
            post_checks.push(quote! {
                if let ::core::result::Result::Ok(ref #ret_ident) = ret {
                    #check
                }
            });
        }
        ConstructorReturn::Other => {}
    }
}

/// Applies crate-level feature overrides to a contract mode.
pub const fn effective_mode(mode: ContractMode, options: ExpandOptions) -> ContractMode {
    if options.override_debug && matches!(mode, ContractMode::Always) {
        ContractMode::Debug
    } else {
        mode
    }
}

/// Emits a single contract check statement.
pub fn emit_check(
    mode: ContractMode,
    cond: &Expr,
    message: Option<&TokenStream>,
    label: &str,
    fn_name: &str,
    options: ExpandOptions,
) -> TokenStream {
    let default_msg = format!("{label} of `{fn_name}` violated: {}", expr_display(cond));
    let msg_tokens = message.map_or_else(|| quote!(#default_msg), |m| quote!(#m));

    if options.override_log {
        let log_stmt = quote! {
            if !(#cond) {
                ::upcheck::__private::log_violation(::core::format_args!(#msg_tokens));
            }
        };
        return match mode {
            ContractMode::Always => log_stmt,
            ContractMode::Debug => quote! {
                if ::core::cfg!(debug_assertions) {
                    #log_stmt
                }
            },
            ContractMode::Test => quote! {
                #[cfg(test)]
                {
                    #log_stmt
                }
            },
        };
    }

    match mode {
        ContractMode::Always => quote! {
            ::core::assert!(#cond, #msg_tokens);
        },
        ContractMode::Debug => quote! {
            ::core::debug_assert!(#cond, #msg_tokens);
        },
        ContractMode::Test => quote! {
            #[cfg(test)]
            {
                ::core::assert!(#cond, #msg_tokens);
            }
        },
    }
}

/// Removes any existing `#[inline]` / `#[inline(...)]` attribute from `attrs` and returns it
/// so it can be placed on the inner body function if applicable.
fn extract_inline_attr(attrs: &mut Vec<Attribute>) -> Option<Attribute> {
    let mut found = None;
    attrs.retain(|attr| {
        if attr.path().is_ident("inline") {
            found = Some(attr.clone());
            false
        } else {
            true
        }
    });
    found
}

/// Collects forwarding argument expressions if a nested `fn __upcheck_body` can be used safely.
fn collect_nested_fn_args(sig: &Signature, block: &syn::Block) -> Option<Vec<TokenStream>> {
    let mut call_args = Vec::with_capacity(sig.inputs.len());
    for arg in &sig.inputs {
        let FnArg::Typed(pat_ty) = arg else {
            return None;
        };
        let Pat::Ident(pat_ident) = pat_ty.pat.as_ref() else {
            return None;
        };
        let ident = &pat_ident.ident;
        let is_mut_ref = matches!(pat_ty.ty.as_ref(), Type::Reference(r) if r.mutability.is_some());
        if is_mut_ref {
            call_args.push(quote!(&mut *#ident));
        } else {
            call_args.push(quote!(#ident));
        }
    }

    if contains_self_type(sig, block) {
        return None;
    }

    Some(call_args)
}

fn contains_self_type(sig: &Signature, block: &syn::Block) -> bool {
    struct SelfFinder {
        found: bool,
    }

    impl VisitMut for SelfFinder {
        fn visit_ident_mut(&mut self, i: &mut Ident) {
            if i == "Self" {
                self.found = true;
            }
        }
    }

    let mut finder = SelfFinder { found: false };
    let mut sig_clone = sig.clone();
    finder.visit_signature_mut(&mut sig_clone);
    if finder.found {
        return true;
    }
    let mut block_clone = block.clone();
    finder.visit_block_mut(&mut block_clone);
    finder.found
}

fn contains_impl_trait(ty: &Type) -> bool {
    struct ImplTraitFinder {
        found: bool,
    }

    impl VisitMut for ImplTraitFinder {
        fn visit_type_impl_trait_mut(&mut self, _: &mut syn::TypeImplTrait) {
            self.found = true;
        }
    }

    let mut finder = ImplTraitFinder { found: false };
    let mut cloned = ty.clone();
    finder.visit_type_mut(&mut cloned);
    finder.found
}

/// Builds the expression that invokes the out-of-line body.
fn build_body_call(sig: &Signature, block: &syn::Block, body_inline_attr: Option<&Attribute>) -> TokenStream {
    if let Some(call_args) = collect_nested_fn_args(sig, block) {
        return build_nested_fn_call(sig, block, body_inline_attr, &call_args);
    }

    if sig.asyncness.is_some() {
        return quote! {
            ::upcheck::__private::__call_async(async { #block }).await
        };
    }

    if sig.constness.is_some() {
        return quote! { { #block } };
    }

    let ret_annotation = match &sig.output {
        ReturnType::Type(_, ty) if !contains_impl_trait(ty) => quote!(-> #ty),
        ReturnType::Default | ReturnType::Type(_, _) => quote!(),
    };

    quote! {
        ::upcheck::__private::__call_body(|| #ret_annotation { #block })
    }
}

/// Generates a nested `fn __upcheck_body<...>(...) -> ... { #block }` and calls it.
fn build_nested_fn_call(
    sig: &Signature,
    block: &syn::Block,
    body_inline_attr: Option<&Attribute>,
    call_args: &[TokenStream],
) -> TokenStream {
    let mut inner_sig = sig.clone();
    let body_ident = Ident::new("__upcheck_body", Span::call_site());
    inner_sig.ident = body_ident.clone();

    let turbofish = build_turbofish(&sig.generics);
    let await_tok = sig.asyncness.as_ref().map(|_| quote!(.await));
    let call_expr = quote!(#body_ident #turbofish (#(#call_args),*) #await_tok);

    let wrapped_call = if sig.unsafety.is_some() {
        quote!(unsafe { #call_expr })
    } else {
        call_expr
    };

    let inline_tokens = body_inline_attr.map_or_else(TokenStream::new, ToTokens::to_token_stream);

    quote! {
        {
            #inline_tokens
            #inner_sig #block
            #wrapped_call
        }
    }
}

fn build_turbofish(generics: &syn::Generics) -> TokenStream {
    let args: Vec<TokenStream> = generics
        .params
        .iter()
        .filter_map(|param| match param {
            GenericParam::Type(tp) => {
                let ident = &tp.ident;
                Some(quote!(#ident))
            }
            GenericParam::Const(cp) => {
                let ident = &cp.ident;
                Some(quote!(#ident))
            }
            GenericParam::Lifetime(_) => None,
        })
        .collect();

    if args.is_empty() {
        TokenStream::new()
    } else {
        quote!(::<#(#args),*>)
    }
}
