//! Parsing and AST helpers for `upcheck` contract attributes.

use proc_macro2::{Spacing, Span, TokenStream, TokenTree};
use quote::{ToTokens, quote};
use syn::parse::discouraged::Speculative;
use syn::parse::{Parse, ParseStream, Parser};
use syn::visit_mut::{self, VisitMut};
use syn::{Attribute, Expr, ExprCall, Ident, Path, Token};

/// The kind of contract attached to an item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ContractKind {
    /// Precondition checked before the body runs.
    Requires,
    /// Postcondition checked after the body runs.
    Ensures,
    /// Invariant checked on entry, or on exit, or on both.
    Invariant,
}

/// When a contract check is active.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ContractMode {
    /// Always checked (unless overridden by build-wide `--cfg` flags).
    Always,
    /// Checked only under `debug_assertions`.
    Debug,
    /// Checked only under `cfg(test)`.
    Test,
    /// Checked only under formal verification (`--cfg upcheck_kani`); zero runtime cost.
    Verify,
}

/// Active runtime checking mode after filtering out verify-only contracts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum RuntimeMode {
    /// Always checked.
    Always,
    /// Checked only under `debug_assertions`.
    Debug,
    /// Checked only under `cfg(test)`.
    Test,
}

/// A parsed contract attribute: `cond` with an optional custom message/format args.
#[derive(Clone)]
pub(crate) struct ContractSpec {
    pub(crate) kind: ContractKind,
    pub(crate) mode: ContractMode,
    pub(crate) callee_check: bool,
    pub(crate) cond: Expr,
    pub(crate) cond_display: String,
    pub(crate) message: Option<TokenStream>,
}

/// Returns a compile error when `callee_check` is used on an unsupported attribute.
pub(crate) fn reject_callee_check(args: &ContractArgs) -> syn::Result<()> {
    if args.callee_check {
        return Err(syn::Error::new_spanned(
            &args.cond,
            "`callee_check` is only supported on runtime precondition attributes (`requires`, `debug_requires`, `test_requires`)",
        ));
    }
    Ok(())
}

/// Consumes a leading `<keyword>,` prefix from `input` and returns `true` when present.
pub(crate) fn parse_leading_keyword(input: ParseStream<'_>, keyword: &str) -> bool {
    let fork = input.fork();
    if fork.parse::<Ident>().is_ok_and(|ident| ident == keyword) && fork.parse::<Token![,]>().is_ok() {
        input.advance_to(&fork);
        true
    } else {
        false
    }
}

impl ContractSpec {
    pub(crate) fn from_args(kind: ContractKind, mode: ContractMode, args: ContractArgs) -> syn::Result<Self> {
        if kind != ContractKind::Requires || mode == ContractMode::Verify {
            reject_callee_check(&args)?;
        }
        Ok(Self {
            kind,
            mode,
            callee_check: args.callee_check,
            cond: args.cond,
            cond_display: args.cond_display,
            message: args.message,
        })
    }
}

/// Arguments to a contract attribute: optional `callee_check,` prefix, `expr` (supporting
/// `a -> b` implication and `a <-> b` biconditional), and optional `, "message", args...`.
pub(crate) struct ContractArgs {
    pub(crate) callee_check: bool,
    pub(crate) cond: Expr,
    pub(crate) cond_display: String,
    pub(crate) message: Option<TokenStream>,
}

/// Splits `tokens` at the first top-level `<->` (three adjacent punctuations `<`, `-`, `>`).
fn split_top_level_iff(tokens: TokenStream) -> Option<(TokenStream, TokenStream)> {
    let trees: Vec<TokenTree> = tokens.into_iter().collect();
    for (i, window) in trees.windows(3).enumerate() {
        if let [TokenTree::Punct(p1), TokenTree::Punct(p2), TokenTree::Punct(p3)] = window
            && p1.as_char() == '<'
            && p1.spacing() == Spacing::Joint
            && p2.as_char() == '-'
            && p2.spacing() == Spacing::Joint
            && p3.as_char() == '>'
        {
            let lhs: TokenStream = trees[..i].iter().cloned().collect();
            let rhs: TokenStream = trees[i + 3..].iter().cloned().collect();
            return Some((lhs, rhs));
        }
    }
    None
}

/// Splits `tokens` at the first top-level `,` into `(condition_tokens, optional_message_tokens)`.
fn split_top_level_comma(tokens: TokenStream) -> (TokenStream, Option<TokenStream>) {
    let trees: Vec<TokenTree> = tokens.into_iter().collect();
    for (idx, tree) in trees.iter().enumerate() {
        if let TokenTree::Punct(p) = tree
            && p.as_char() == ','
        {
            let cond: TokenStream = trees[..idx].iter().cloned().collect();
            let rest: TokenStream = trees[idx + 1..].iter().cloned().collect();
            let msg = if rest.is_empty() { None } else { Some(rest) };
            return (cond, msg);
        }
    }
    (trees.into_iter().collect(), None)
}

fn parse_implication_expr(input: ParseStream<'_>) -> syn::Result<(Expr, String)> {
    let lhs: Expr = input.parse()?;
    let lhs_str = expr_display(&lhs);
    if input.parse::<Token![->]>().is_ok() {
        let (rhs, rhs_str) = parse_implication_expr(input)?;
        let rewritten: Expr = syn::parse_quote!(!(#lhs) || (#rhs));
        Ok((rewritten, format!("{lhs_str} -> {rhs_str}")))
    } else {
        Ok((lhs, lhs_str))
    }
}

fn parse_contract_expr(tokens: TokenStream) -> syn::Result<(Expr, String)> {
    if let Some((lhs_tokens, rhs_tokens)) = split_top_level_iff(tokens.clone()) {
        let (lhs, lhs_str) = parse_contract_expr(lhs_tokens)?;
        let (rhs, rhs_str) = parse_contract_expr(rhs_tokens)?;
        let rewritten: Expr = syn::parse_quote!((#lhs) == (#rhs));
        return Ok((rewritten, format!("{lhs_str} <-> {rhs_str}")));
    }
    Parser::parse2(
        |input: ParseStream<'_>| {
            let pair = parse_implication_expr(input)?;
            if !input.is_empty() {
                return Err(input.error("unexpected token in contract expression"));
            }
            Ok(pair)
        },
        tokens,
    )
}

impl Parse for ContractArgs {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let callee_check = parse_leading_keyword(input, "callee_check");
        // #[gamma::skip(try.propagate_to_unwrap, tag = "equivalent", reason = "parsing remaining ParseStream into TokenStream is infallible")]
        let all: TokenStream = input.parse()?;
        let (cond_tokens, message) = split_top_level_comma(all);
        let (cond, cond_display) = parse_contract_expr(cond_tokens)?;
        Ok(Self {
            callee_check,
            cond,
            cond_display,
            message,
        })
    }
}

/// Recognizes an `upcheck` contract attribute path and returns its kind and mode.
fn classify_attr_path(path: &Path) -> Option<(ContractKind, ContractMode)> {
    // #[gamma::skip(try.propagate_to_unwrap, tag = "equivalent", reason = "syn::Attribute paths always contain at least one segment")]
    let segment = path.segments.last()?;
    match segment.ident.to_string().as_str() {
        "requires" => Some((ContractKind::Requires, ContractMode::Always)),
        "debug_requires" => Some((ContractKind::Requires, ContractMode::Debug)),
        "test_requires" => Some((ContractKind::Requires, ContractMode::Test)),
        "verify_requires" => Some((ContractKind::Requires, ContractMode::Verify)),
        "ensures" => Some((ContractKind::Ensures, ContractMode::Always)),
        "debug_ensures" => Some((ContractKind::Ensures, ContractMode::Debug)),
        "test_ensures" => Some((ContractKind::Ensures, ContractMode::Test)),
        "verify_ensures" => Some((ContractKind::Ensures, ContractMode::Verify)),
        "invariant" => Some((ContractKind::Invariant, ContractMode::Always)),
        "debug_invariant" => Some((ContractKind::Invariant, ContractMode::Debug)),
        "test_invariant" => Some((ContractKind::Invariant, ContractMode::Test)),
        "verify_invariant" => Some((ContractKind::Invariant, ContractMode::Verify)),
        _ => None,
    }
}

/// Returns `true` if `path` names `modifies` (e.g. `#[modifies(...)]` or `#[upcheck::modifies(...)]`)
/// and not `#[kani::modifies(...)]`.
pub(crate) fn is_upcheck_modifies_attr(path: &Path) -> bool {
    if path.segments.last().is_none_or(|last| last.ident != "modifies") {
        return false;
    }
    let is_kani_prefixed = path.segments.len() >= 2 && path.segments[path.segments.len() - 2].ident == "kani";
    !is_kani_prefixed
}

/// Extracts all sibling `upcheck` contract attributes from `attrs`, leaving non-contract
/// attributes in `attrs`.
pub(crate) fn extract_contract_attrs(attrs: &mut Vec<Attribute>) -> syn::Result<Vec<ContractSpec>> {
    let mut specs = Vec::new();
    let mut remaining = Vec::with_capacity(attrs.len());

    for attr in attrs.drain(..) {
        if let Some((kind, mode)) = classify_attr_path(attr.path()) {
            let args: ContractArgs = attr.parse_args()?;
            specs.push(ContractSpec::from_args(kind, mode, args)?);
        } else {
            remaining.push(attr);
        }
    }

    *attrs = remaining;
    Ok(specs)
}

/// A captured `old(expr)` binding from a postcondition.
pub(crate) struct OldCapture {
    ident: Ident,
    expr: Expr,
    mode: RuntimeMode,
}

/// Visitor that extracts `old(expr)` calls in a postcondition and replaces them with
/// generated temporary identifiers.
struct OldExtractor {
    captures: Vec<OldCapture>,
    start_index: usize,
    mode: RuntimeMode,
    error: Option<syn::Error>,
}

impl VisitMut for OldExtractor {
    fn visit_expr_mut(&mut self, i: &mut Expr) {
        if let Expr::Call(ExprCall { func, args, .. }) = i
            && let Expr::Path(path_expr) = func.as_ref()
            && path_expr.qself.is_none()
            && path_expr.path.is_ident("old")
        {
            // #[gamma::skip(iter.first_to_last, tag = "equivalent", reason = "args.len() == 1 so first() and last() return the same element")]
            if let Some(inner) = args.first()
                && args.len() == 1
            {
                let idx = self.start_index + self.captures.len();
                let ident = Ident::new(&format!("__upcheck_old_{idx}"), Span::call_site());
                self.captures.push(OldCapture {
                    ident: ident.clone(),
                    expr: inner.clone(),
                    mode: self.mode,
                });
                *i = syn::parse_quote!(#ident);
            } else {
                self.error = Some(syn::Error::new_spanned(func, "`old(...)` expects exactly one expression argument"));
            }
            return;
        }
        visit_mut::visit_expr_mut(self, i);
    }
}

/// Extracts all `old(...)` expressions from `expr`, rewriting them to temporary identifiers.
pub(crate) fn extract_old_captures(expr: &mut Expr, start_index: usize, mode: RuntimeMode) -> syn::Result<Vec<OldCapture>> {
    let mut visitor = OldExtractor {
        captures: Vec::new(),
        start_index,
        mode,
        error: None,
    };
    visitor.visit_expr_mut(expr);
    if let Some(err) = visitor.error {
        return Err(err);
    }
    Ok(visitor.captures)
}

/// Emits a mode-gated `let __upcheck_old_N = { #expr };` binding.
pub(crate) fn emit_old_binding(cap: &OldCapture) -> TokenStream {
    let ident = &cap.ident;
    let expr = &cap.expr;
    match cap.mode {
        RuntimeMode::Always => quote! { let #ident = { #expr }; },
        RuntimeMode::Debug => quote! {
            #[cfg(debug_assertions)]
            let #ident = { #expr };
        },
        RuntimeMode::Test => quote! {
            #[cfg(test)]
            let #ident = { #expr };
        },
    }
}

/// Substitutes standalone identifier expressions matching `target` with `replacement` inside an
/// expression, preserving module paths such as `self::...`.
pub(crate) fn replace_ident_with_expr(expr: &Expr, target: &str, replacement: &Expr) -> Expr {
    struct IdentReplacer<'a> {
        target: &'a str,
        replacement: &'a Expr,
    }

    impl VisitMut for IdentReplacer<'_> {
        fn visit_expr_mut(&mut self, i: &mut Expr) {
            if let Expr::Path(path_expr) = i
                && path_expr.qself.is_none()
                && path_expr.path.is_ident(self.target)
            {
                *i = self.replacement.clone();
                return;
            }
            visit_mut::visit_expr_mut(self, i);
        }
    }

    let mut cloned = expr.clone();
    let mut replacer = IdentReplacer { target, replacement };
    replacer.visit_expr_mut(&mut cloned);
    cloned
}

/// Substitutes standalone `self` expressions with `replacement` inside an expression
/// (used for constructor invariants), preserving `self::...` module paths.
pub(crate) fn replace_self_ident(expr: &Expr, replacement: &Ident) -> Expr {
    let rep_expr: Expr = syn::parse_quote!(#replacement);
    replace_ident_with_expr(expr, "self", &rep_expr)
}

/// Formats an expression as a compact string for default assertion messages.
fn expr_display(expr: &Expr) -> String {
    expr.to_token_stream().to_string()
}

/// Formats a contract expression as a rustdoc code span, using double backticks if the expression
/// itself contains a backtick.
pub(crate) fn format_doc_code_span(text: &str) -> String {
    if text.contains('`') {
        format!("`` {text} ``")
    } else {
        format!("`{text}`")
    }
}

fn push_doc_section(attrs: &mut Vec<Attribute>, lead: &str, items: &[&str]) {
    if items.is_empty() {
        return;
    }
    attrs.push(syn::parse_quote!(#[doc = ""]));
    attrs.push(syn::parse_quote!(#[doc = #lead]));
    attrs.push(syn::parse_quote!(#[doc = ""]));
    for item in items {
        let code = format_doc_code_span(item);
        let line = format!(" - {code}");
        attrs.push(syn::parse_quote!(#[doc = #line]));
    }
}

/// Appends a `# Contracts` rustdoc section to `attrs` for a slice of `ContractSpec` items.
pub(crate) fn push_contract_doc_attrs(attrs: &mut Vec<Attribute>, specs: &[ContractSpec]) {
    if specs.is_empty() {
        return;
    }

    let mut requires = Vec::new();
    let mut ensures = Vec::new();
    let mut invariants = Vec::new();
    for spec in specs {
        match spec.kind {
            ContractKind::Requires => requires.push(spec.cond_display.as_str()),
            ContractKind::Ensures => ensures.push(spec.cond_display.as_str()),
            ContractKind::Invariant => invariants.push(spec.cond_display.as_str()),
        }
    }

    attrs.push(syn::parse_quote!(#[doc = ""]));
    attrs.push(syn::parse_quote!(#[doc = " # Contracts"]));
    push_doc_section(attrs, " This function requires:", &requires);
    push_doc_section(attrs, " This function guarantees:", &ensures);
    push_doc_section(attrs, " This function maintains:", &invariants);
}
