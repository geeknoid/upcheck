//! Expansion of `#[requires]`, `#[ensures]`, and `#[invariant]` attributes into
//! `#[inline(always)]` hoisted stubs with out-of-line bodies.

use proc_macro2::{Span, TokenStream};
use quote::{ToTokens, quote};
use syn::parse::{Parse, ParseStream, Parser};
use syn::visit::{self, Visit};
use syn::visit_mut::{self, VisitMut};
use syn::{
    Attribute, Block, Expr, FnArg, GenericArgument, GenericParam, Generics, Ident, ImplItem, ImplItemFn, Item, ItemImpl, Meta, Pat,
    PathArguments, ReturnType, Safety, Signature, Token, Type, TypeImplTrait, Visibility,
};

use crate::ExpandOptions;
use crate::kani::{expand_function_kani, process_sibling_modifies_attrs};
use crate::parse::{
    ContractArgs, ContractKind, ContractMode, ContractSpec, OldCapture, RuntimeMode, emit_old_binding, extract_contract_attrs,
    extract_old_captures, push_contract_doc_attrs, replace_self_ident,
};
use crate::struct_invariant::expand_struct_invariant;

/// Main entry point for `#[requires]`, `#[ensures]`, and `#[invariant]` (and `debug_*`/`test_*`/`verify_*`).
pub(crate) fn expand_contract(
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

enum InvariantTarget {
    Impl(ItemImpl),
    Fn(ImplItemFn),
}

impl Parse for InvariantTarget {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let fork = input.fork();
        let _ = fork.call(Attribute::parse_outer);
        let _ = fork.parse::<Token![unsafe]>();
        let _ = fork.parse::<Token![default]>();
        if fork.peek(Token![impl]) {
            Ok(Self::Impl(input.parse()?))
        } else {
            Ok(Self::Fn(input.parse()?))
        }
    }
}

fn is_struct_item(item: &TokenStream) -> bool {
    Parser::parse2(
        |input: ParseStream<'_>| {
            let _ = input.call(Attribute::parse_outer);
            let _ = input.parse::<Visibility>();
            let is_struct = input.peek(Token![struct]);
            let _: TokenStream = input.parse()?;
            Ok(is_struct)
        },
        item.clone(),
    )
    .unwrap_or(false)
}

fn expand_contract_inner(
    kind: ContractKind,
    mode: ContractMode,
    attr: TokenStream,
    item: TokenStream,
    options: ExpandOptions,
) -> syn::Result<TokenStream> {
    if kind == ContractKind::Invariant && is_struct_item(&item) {
        if mode != ContractMode::Always {
            return Err(syn::Error::new(
                Span::call_site(),
                "`#[debug_invariant]`, `#[test_invariant]`, and `#[verify_invariant]` cannot be applied to a `struct`; use `#[invariant(...)]`",
            ));
        }
        return expand_struct_invariant(attr, item, options.serde, options.kani);
    }

    let args: ContractArgs = syn::parse2(attr)?;
    let first_spec = ContractSpec::from_args(kind, mode, args)?;

    let mut func = if kind == ContractKind::Invariant {
        match syn::parse2::<InvariantTarget>(item)? {
            InvariantTarget::Impl(mut item_impl) => {
                return expand_impl_invariants(first_spec, &mut item_impl, options);
            }
            InvariantTarget::Fn(func) => func,
        }
    } else {
        syn::parse2::<ImplItemFn>(item)?
    };

    let mut specs = vec![first_spec];
    let sibling_specs = extract_contract_attrs(&mut func.attrs)?;
    specs.extend(sibling_specs);
    process_sibling_modifies_attrs(&mut func.attrs, options)?;

    if options.disable_contracts {
        return Ok(func.to_token_stream());
    }

    expand_function(&mut func, &specs, false, false, options)?;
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
        .is_some_and(|(path, _)| path.segments.last().is_some_and(|s| s.ident == "Drop"));

    if options.disable_contracts {
        for item in &mut item_impl.items {
            if let ImplItem::Fn(method) = item {
                let _ = extract_contract_attrs(&mut method.attrs)?;
                process_sibling_modifies_attrs(&mut method.attrs, options)?;
            }
        }
        return Ok(item_impl.to_token_stream());
    }

    let has_outer_generics = !item_impl.generics.params.is_empty();

    for item in &mut item_impl.items {
        if let ImplItem::Fn(method) = item {
            let mut method_specs = impl_invariants.clone();
            let own_specs = extract_contract_attrs(&mut method.attrs)?;
            method_specs.extend(own_specs);
            process_sibling_modifies_attrs(&mut method.attrs, options)?;
            expand_function(method, &method_specs, is_drop, has_outer_generics, options)?;
        }
    }

    Ok(item_impl.to_token_stream())
}

/// How the function receives `self`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ReceiverKind {
    /// No `self` parameter (free function or associated function).
    None,
    /// Shared reference `&self`.
    Ref,
    /// Mutable reference `&mut self`.
    RefMut,
    /// By-value `self`.
    Owned,
}

pub(crate) fn classify_receiver(sig: &Signature) -> ReceiverKind {
    match sig.inputs.first() {
        Some(FnArg::Receiver(recv)) => match &recv.kind {
            syn::ReceiverKind::Reference(_, _, Some(_)) => ReceiverKind::RefMut,
            syn::ReceiverKind::Reference(_, _, None) => ReceiverKind::Ref,
            _ => ReceiverKind::Owned,
        },
        _ => ReceiverKind::None,
    }
}

/// Return shape for constructor invariant checking.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ConstructorReturn {
    /// Returns `Self`.
    DirectSelf,
    /// Returns `Option<Self>`.
    OptionSelf,
    /// Returns `Result<Self, _>`.
    ResultSelf,
    /// Something else.
    Other,
}

pub(crate) fn classify_constructor_return(output: &ReturnType) -> ConstructorReturn {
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
            && let PathArguments::AngleBracketed(args) = &last.arguments
            && let Some(GenericArgument::Type(Type::Path(inner))) = args.args.first()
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
/// wrapper stub plus an out-of-line body (or Kani verification attributes when `options.kani` is
/// set).
struct RuntimeChecks {
    pre_checks: Vec<TokenStream>,
    body_pre_checks: Vec<TokenStream>,
    post_checks: Vec<TokenStream>,
    old_captures: Vec<OldCapture>,
}

fn collect_runtime_checks(sig: &Signature, specs: &[ContractSpec], is_drop: bool, options: ExpandOptions) -> syn::Result<RuntimeChecks> {
    let fn_name = sig.ident.to_string();
    let receiver = classify_receiver(sig);
    let ctor_ret = classify_constructor_return(&sig.output);

    let mut pre_checks = Vec::new();
    let mut body_pre_checks = Vec::new();
    let mut post_checks = Vec::new();
    let mut old_captures = Vec::new();

    for spec in specs {
        let Some(mode) = effective_mode(spec.mode, options) else {
            continue;
        };
        match spec.kind {
            ContractKind::Requires => {
                let check = emit_check(
                    mode,
                    &spec.cond,
                    &spec.cond_display,
                    spec.message.as_ref(),
                    "Precondition",
                    &fn_name,
                    options,
                );
                if spec.callee_check {
                    body_pre_checks.push(check);
                } else {
                    pre_checks.push(check);
                }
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
                    is_drop,
                    &fn_name,
                    options,
                    &mut pre_checks,
                    &mut post_checks,
                );
            }
        }
    }

    Ok(RuntimeChecks {
        pre_checks,
        body_pre_checks,
        post_checks,
        old_captures,
    })
}

fn expand_function(
    func: &mut ImplItemFn,
    specs: &[ContractSpec],
    is_drop: bool,
    has_outer_generics: bool,
    options: ExpandOptions,
) -> syn::Result<()> {
    if options.kani {
        return expand_function_kani(func, specs, is_drop);
    }

    let RuntimeChecks {
        pre_checks,
        body_pre_checks,
        post_checks,
        old_captures,
    } = collect_runtime_checks(&func.sig, specs, is_drop, options)?;

    // When there are no hoisted wrapper checks (only `callee_check` preconditions, `verify_*`
    // contracts, or a static helper under an `#[invariant]` impl block), skip wrapping and
    // prepend any `callee_check` statements directly to the function body.
    if pre_checks.is_empty() && post_checks.is_empty() {
        if !body_pre_checks.is_empty() {
            push_contract_doc_attrs(&mut func.attrs, specs);
            func.block = prepend_body_checks(&func.block, &body_pre_checks);
        } else if specs.iter().any(|s| matches!(s.mode, ContractMode::Verify)) {
            push_contract_doc_attrs(&mut func.attrs, specs);
        }
        return Ok(());
    }

    let body_inline_attr = extract_inline_attr(&mut func.attrs);
    push_contract_doc_attrs(&mut func.attrs, specs);
    func.attrs.push(syn::parse_quote!(#[inline(always)]));
    func.attrs.push(syn::parse_quote!(#[allow(
        clippy::inline_always,
        reason = "hoists contract check into the call site for optimizer elimination"
    )]));

    let old_bindings: Vec<TokenStream> = old_captures.iter().map(emit_old_binding).collect();

    // When postconditions capture `old(...)` in the wrapper, evaluate `callee_check` preconditions
    // before `old(...)` so an invalid input reports the precondition violation instead of panicking
    // inside `old(...)`.
    let (wrapper_callee_checks, body_block) = if old_captures.is_empty() {
        (Vec::new(), prepend_body_checks(&func.block, &body_pre_checks))
    } else {
        (body_pre_checks, func.block.clone())
    };
    let body_call = build_body_call(&func.sig, &body_block, body_inline_attr.as_ref(), has_outer_generics);

    let new_block: Block = if post_checks.is_empty() {
        syn::parse_quote!({
            #(#pre_checks)*
            #body_call
        })
    } else {
        syn::parse_quote!({
            #(#pre_checks)*
            #(#wrapper_callee_checks)*
            #(#old_bindings)*
            let ret = #body_call;
            #(#post_checks)*
            ret
        })
    };

    func.block = new_block;
    Ok(())
}

fn prepend_body_checks(orig_block: &Block, body_checks: &[TokenStream]) -> Block {
    let stmts = &orig_block.stmts;
    syn::parse_quote!({
        #(#body_checks)*
        #(#stmts)*
    })
}

#[expect(
    clippy::too_many_arguments,
    reason = "internal helper passing already-classified function metadata"
)]
pub(crate) fn emit_invariant_checks(
    spec: &ContractSpec,
    mode: RuntimeMode,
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
                &spec.cond_display,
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
                &spec.cond_display,
                spec.message.as_ref(),
                "Invariant (entry)",
                fn_name,
                options,
            ));
            if !is_drop {
                post_checks.push(emit_check(
                    mode,
                    &spec.cond,
                    &spec.cond_display,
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
                &spec.cond_display,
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
    mode: RuntimeMode,
    ctor_ret: ConstructorReturn,
    fn_name: &str,
    options: ExpandOptions,
    post_checks: &mut Vec<TokenStream>,
) {
    let ret_ident = Ident::new("__upcheck_ret", Span::call_site());
    let ret_cond = replace_self_ident(&spec.cond, &ret_ident);
    let check = emit_check(
        mode,
        &ret_cond,
        &spec.cond_display,
        spec.message.as_ref(),
        "Invariant (exit)",
        fn_name,
        options,
    );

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

/// Applies crate-level feature overrides to a contract mode, returning `None` for verify-only
/// contracts that emit no runtime check.
pub(crate) const fn effective_mode(mode: ContractMode, options: ExpandOptions) -> Option<RuntimeMode> {
    match mode {
        ContractMode::Always if options.override_debug => Some(RuntimeMode::Debug),
        ContractMode::Always => Some(RuntimeMode::Always),
        ContractMode::Debug => Some(RuntimeMode::Debug),
        ContractMode::Test => Some(RuntimeMode::Test),
        ContractMode::Verify => None,
    }
}

/// Emits a single contract check statement.
pub(crate) fn emit_check(
    mode: RuntimeMode,
    cond: &Expr,
    cond_display: &str,
    message: Option<&TokenStream>,
    label: &str,
    fn_name: &str,
    options: ExpandOptions,
) -> TokenStream {
    let default_msg = format!("{label} of `{fn_name}` violated: {cond_display}");
    let msg_tokens = message.map_or_else(|| quote!(#default_msg), |m| quote!(#m));

    if options.override_log {
        let log_stmt = quote! {
            if !(#cond) {
                ::upcheck::__private::log_violation(::core::format_args!(#msg_tokens));
            }
        };
        return match mode {
            RuntimeMode::Always => log_stmt,
            RuntimeMode::Debug => quote! {
                #[cfg(debug_assertions)]
                {
                    #log_stmt
                }
            },
            RuntimeMode::Test => quote! {
                #[cfg(test)]
                {
                    #log_stmt
                }
            },
        };
    }

    match mode {
        RuntimeMode::Always => quote! {
            ::core::assert!(#cond, #msg_tokens);
        },
        RuntimeMode::Debug => quote! {
            #[cfg(debug_assertions)]
            {
                ::core::debug_assert!(#cond, #msg_tokens);
            }
        },
        RuntimeMode::Test => quote! {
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
fn collect_nested_fn_args(sig: &Signature, block: &Block, has_outer_generics: bool) -> Option<Vec<TokenStream>> {
    if has_outer_generics {
        return None;
    }

    let has_explicit_type_or_const_generics = sig
        .generics
        .params
        .iter()
        .any(|p| matches!(p, GenericParam::Type(_) | GenericParam::Const(_)));

    let mut call_args = Vec::with_capacity(sig.inputs.len());
    for arg in &sig.inputs {
        let FnArg::Typed(pat_ty) = arg else {
            return None;
        };
        let Pat::Ident(pat_ident) = pat_ty.pat.as_ref() else {
            return None;
        };
        if pat_ident.by_ref.is_some() {
            return None;
        }
        if has_explicit_type_or_const_generics && contains_impl_trait(&pat_ty.ty) {
            return None;
        }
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

fn contains_self_type(sig: &Signature, block: &Block) -> bool {
    struct SelfFinder {
        found: bool,
    }

    impl<'ast> Visit<'ast> for SelfFinder {
        fn visit_ident(&mut self, i: &'ast Ident) {
            if i == "Self" {
                self.found = true;
            }
        }
    }

    let mut finder = SelfFinder { found: false };
    finder.visit_signature(sig);
    finder.visit_block(block);
    finder.found
}

pub(crate) fn contains_impl_trait(ty: &Type) -> bool {
    struct ImplTraitFinder {
        found: bool,
    }

    impl<'ast> Visit<'ast> for ImplTraitFinder {
        fn visit_type_impl_trait(&mut self, _: &'ast TypeImplTrait) {
            self.found = true;
        }
    }

    let mut finder = ImplTraitFinder { found: false };
    visit::visit_type(&mut finder, ty);
    finder.found
}

/// Rewrites top-level `return` expressions in `block` to `break '__upcheck_body` so early returns
/// inside a `const fn` fallback block still execute postconditions and exit invariants.
pub(crate) fn rewrite_const_returns(block: &Block) -> Block {
    struct ReturnRewriter;

    impl VisitMut for ReturnRewriter {
        fn visit_item_mut(&mut self, _: &mut Item) {
            // Do not rewrite returns inside nested items (e.g. inner `fn`).
        }

        fn visit_expr_mut(&mut self, i: &mut Expr) {
            match i {
                Expr::Closure(_) | Expr::Async(_) | Expr::Const(_) => {}
                Expr::Return(ret) => {
                    if let Some(val) = &mut ret.expr {
                        self.visit_expr_mut(val);
                        *i = syn::parse_quote!(break '__upcheck_body #val);
                    } else {
                        *i = syn::parse_quote!(break '__upcheck_body);
                    }
                }
                _ => visit_mut::visit_expr_mut(self, i),
            }
        }
    }

    let mut rewritten = block.clone();
    ReturnRewriter.visit_block_mut(&mut rewritten);
    rewritten
}

/// Builds the expression that invokes the out-of-line body.
fn build_body_call(sig: &Signature, block: &Block, body_inline_attr: Option<&Attribute>, has_outer_generics: bool) -> TokenStream {
    if let Some(call_args) = collect_nested_fn_args(sig, block, has_outer_generics) {
        return build_nested_fn_call(sig, block, body_inline_attr, &call_args);
    }

    if sig.asyncness.is_some() {
        return quote! {
            (async { #block }).await
        };
    }

    if sig.constness.is_some() {
        let rewritten = rewrite_const_returns(block);
        let stmts = &rewritten.stmts;
        return quote! {
            '__upcheck_body: {
                #(#stmts)*
            }
        };
    }

    let ret_annotation = match &sig.output {
        ReturnType::Type(_, ty) if !contains_impl_trait(ty) => quote!(-> #ty),
        ReturnType::Default | ReturnType::Type(_, _) => quote!(),
    };

    let helper = call_body_helper(body_inline_attr);
    quote! {
        ::upcheck::__private::#helper(|| #ret_annotation { #block })
    }
}

/// Selects the `__private::__call_body*` trampoline matching the user's `#[inline(...)]` attribute.
fn call_body_helper(body_inline_attr: Option<&Attribute>) -> Ident {
    let name = match body_inline_attr.map(|attr| &attr.meta) {
        Some(Meta::Path(_)) => "__call_body_inline",
        Some(Meta::List(list)) if list.tokens.to_string().trim() == "always" => "__call_body_always",
        Some(Meta::List(list)) if list.tokens.to_string().trim() == "never" => "__call_body_never",
        _ => "__call_body",
    };
    Ident::new(name, Span::call_site())
}

/// Generates a nested `fn __upcheck_body<...>(...) -> ... { #block }` and calls it.
fn build_nested_fn_call(sig: &Signature, block: &Block, body_inline_attr: Option<&Attribute>, call_args: &[TokenStream]) -> TokenStream {
    let mut inner_sig = sig.clone();
    let body_ident = Ident::new("__upcheck_body", Span::call_site());
    inner_sig.ident = body_ident.clone();

    let turbofish = build_turbofish(&sig.generics);
    let await_tok = sig.asyncness.as_ref().map(|_| quote!(.await));
    let call_expr = quote!(#body_ident #turbofish (#(#call_args),*) #await_tok);

    let wrapped_call = if matches!(sig.safety, Safety::Unsafe(_)) {
        quote! {
            #[allow(
                clippy::undocumented_unsafe_blocks,
                reason = "forwarding call inside unsafe fn contract wrapper"
            )]
            unsafe { #call_expr }
        }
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

pub(crate) fn build_turbofish(generics: &Generics) -> TokenStream {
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
