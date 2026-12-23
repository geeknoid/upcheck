//! Expansion of `forall!` and `exists!` range quantifier macros.

use core::iter;

use proc_macro2::{TokenStream, TokenTree};
use quote::quote;
use syn::parse::{Parse, ParseStream};
use syn::{Expr, ExprRange, Ident, RangeLimits, Token, Type};

use crate::ExpandOptions;

struct QuantifierInput {
    ident: Ident,
    ty: Option<Type>,
    lo: Expr,
    hi: Expr,
    pred: Expr,
}

impl Parse for QuantifierInput {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let _open: Token![|] = input.parse()?;
        let ident: Ident = input.parse()?;
        let ty = if input.parse::<Token![:]>().is_ok() {
            Some(input.parse()?)
        } else {
            None
        };
        let _in_tok: Token![in] = input.parse()?;
        // Collect tokens until the closing `|` so `syn::Expr` does not treat `|` as bitwise OR.
        let mut range_tokens = TokenStream::new();
        while !input.peek(Token![|])
            && let Ok(tt) = input.parse::<TokenTree>()
        {
            range_tokens.extend(iter::once(tt));
        }
        let _close: Token![|] = input.parse()?;
        let range_expr: Expr = syn::parse2(range_tokens)?;
        let Expr::Range(ExprRange {
            start: Some(lo),
            end: Some(hi),
            limits: RangeLimits::HalfOpen(_),
            ..
        }) = range_expr
        else {
            return Err(syn::Error::new_spanned(range_expr, "quantifier expects a half-open range `lo..hi`"));
        };
        let pred: Expr = input.parse()?;
        Ok(Self {
            ident,
            ty,
            lo: *lo,
            hi: *hi,
            pred,
        })
    }
}

/// Expands `forall!(|x in lo..hi| pred)` and `exists!(|x in lo..hi| pred)`.
pub(crate) fn expand_quantifier(input: TokenStream, is_forall: bool, options: ExpandOptions) -> TokenStream {
    match expand_quantifier_inner(input, is_forall, options) {
        Ok(tokens) => tokens,
        Err(err) => err.to_compile_error(),
    }
}

fn expand_quantifier_inner(input: TokenStream, is_forall: bool, options: ExpandOptions) -> syn::Result<TokenStream> {
    let q: QuantifierInput = syn::parse2(input)?;
    let ident = &q.ident;
    let lo = &q.lo;
    let hi = &q.hi;
    let pred = &q.pred;

    if options.kani {
        let kani_macro = if is_forall {
            quote!(::kani::forall!)
        } else {
            quote!(::kani::exists!)
        };
        return Ok(q.ty.as_ref().map_or_else(
            || quote!(#kani_macro(|#ident in (#lo, #hi)| #pred)),
            |ty| quote!(#kani_macro(|#ident: #ty in (#lo, #hi)| #pred)),
        ));
    }

    let method = if is_forall { quote!(all) } else { quote!(any) };
    Ok(q.ty.as_ref().map_or_else(
        || quote!((#lo..#hi).#method(|#ident| #pred)),
        |ty| quote!((#lo..#hi).#method(|#ident: #ty| #pred)),
    ))
}
