//! Parsing and AST helpers for `upcheck` contract attributes.

use proc_macro2::{Span, TokenStream};
use quote::ToTokens;
use syn::parse::{Parse, ParseStream};
use syn::visit_mut::{self, VisitMut};
use syn::{Attribute, Expr, ExprCall, Ident, Path, Token};

/// The kind of contract attached to an item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContractKind {
    /// Precondition checked before the body executes.
    Requires,
    /// Precondition checked in the stub and assumed via `core::hint::assert_unchecked` inside the body.
    UnsafeRequires,
    /// Postcondition checked after the body executes.
    Ensures,
    /// Invariant checked on entry and/or exit.
    Invariant,
}

/// When a contract check is active.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContractMode {
    /// Always checked (unless overridden by crate features).
    Always,
    /// Checked only under `debug_assertions`.
    Debug,
    /// Checked only under `cfg(test)`.
    Test,
}

/// A parsed contract attribute: `cond` with an optional custom message/format args.
#[derive(Clone)]
pub struct ContractSpec {
    pub kind: ContractKind,
    pub mode: ContractMode,
    pub cond: Expr,
    pub message: Option<TokenStream>,
}

/// Arguments to a contract attribute: `expr` or `expr, "message", args...`.
pub struct ContractArgs {
    pub cond: Expr,
    pub message: Option<TokenStream>,
}

impl Parse for ContractArgs {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let cond: Expr = input.parse()?;
        let message = if input.peek(Token![,]) {
            let _comma: Token![,] = input.parse()?;
            if input.is_empty() {
                None
            } else {
                Some(input.parse::<TokenStream>()?)
            }
        } else {
            None
        };
        Ok(Self { cond, message })
    }
}

/// Recognizes an `upcheck` contract attribute path and returns its kind and mode.
pub fn classify_attr_path(path: &Path) -> Option<(ContractKind, ContractMode)> {
    let segment = path.segments.last()?;
    let ident_str = segment.ident.to_string();
    match ident_str.as_str() {
        "requires" => Some((ContractKind::Requires, ContractMode::Always)),
        "unsafe_requires" => Some((ContractKind::UnsafeRequires, ContractMode::Always)),
        "debug_requires" => Some((ContractKind::Requires, ContractMode::Debug)),
        "test_requires" => Some((ContractKind::Requires, ContractMode::Test)),
        "ensures" => Some((ContractKind::Ensures, ContractMode::Always)),
        "debug_ensures" => Some((ContractKind::Ensures, ContractMode::Debug)),
        "test_ensures" => Some((ContractKind::Ensures, ContractMode::Test)),
        "invariant" => Some((ContractKind::Invariant, ContractMode::Always)),
        "debug_invariant" => Some((ContractKind::Invariant, ContractMode::Debug)),
        "test_invariant" => Some((ContractKind::Invariant, ContractMode::Test)),
        _ => None,
    }
}

/// Extracts all sibling `upcheck` contract attributes from `attrs`, leaving non-contract
/// attributes in `attrs`.
pub fn extract_contract_attrs(attrs: &mut Vec<Attribute>) -> syn::Result<Vec<ContractSpec>> {
    let mut specs = Vec::new();
    let mut remaining = Vec::with_capacity(attrs.len());

    for attr in attrs.drain(..) {
        if let Some((kind, mode)) = classify_attr_path(attr.path()) {
            let args: ContractArgs = attr.parse_args()?;
            specs.push(ContractSpec {
                kind,
                mode,
                cond: args.cond,
                message: args.message,
            });
        } else {
            remaining.push(attr);
        }
    }

    *attrs = remaining;
    Ok(specs)
}

/// A captured `old(expr)` binding from a postcondition.
pub struct OldCapture {
    pub ident: Ident,
    pub expr: Expr,
}

/// Visitor that extracts `old(expr)` calls in a postcondition and replaces them with
/// generated temporary identifiers.
struct OldExtractor {
    captures: Vec<OldCapture>,
    start_index: usize,
    error: Option<syn::Error>,
}

impl VisitMut for OldExtractor {
    fn visit_expr_mut(&mut self, i: &mut Expr) {
        if let Expr::Call(ExprCall { func, args, .. }) = i
            && let Expr::Path(path_expr) = func.as_ref()
            && path_expr.qself.is_none()
            && path_expr.path.is_ident("old")
        {
            if let Some(inner) = args.first()
                && args.len() == 1
            {
                let idx = self.start_index + self.captures.len();
                let ident = Ident::new(&format!("__upcheck_old_{idx}"), Span::call_site());
                self.captures.push(OldCapture {
                    ident: ident.clone(),
                    expr: inner.clone(),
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
pub fn extract_old_captures(expr: &mut Expr, start_index: usize) -> syn::Result<Vec<OldCapture>> {
    let mut visitor = OldExtractor {
        captures: Vec::new(),
        start_index,
        error: None,
    };
    visitor.visit_expr_mut(expr);
    if let Some(err) = visitor.error {
        return Err(err);
    }
    Ok(visitor.captures)
}

/// Substitutes `self` with `replacement` inside an expression (used for constructor invariants).
pub fn replace_self_ident(expr: &Expr, replacement: &Ident) -> Expr {
    struct SelfReplacer<'a> {
        replacement: &'a Ident,
    }

    impl VisitMut for SelfReplacer<'_> {
        fn visit_ident_mut(&mut self, i: &mut Ident) {
            if i == "self" {
                *i = self.replacement.clone();
            }
        }
    }

    let mut cloned = expr.clone();
    let mut replacer = SelfReplacer { replacement };
    replacer.visit_expr_mut(&mut cloned);
    cloned
}

/// Formats an expression as a compact string for default assertion messages.
pub fn expr_display(expr: &Expr) -> String {
    expr.to_token_stream().to_string()
}
