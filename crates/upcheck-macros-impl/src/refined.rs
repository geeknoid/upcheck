//! Implementation of the `#[refined(...)]` newtype attribute macro.

use proc_macro2::{Span, TokenStream};
use quote::{ToTokens, quote};
use syn::parse::{Parse, ParseStream};
use syn::{Fields, GenericParam, Generics, Ident, ItemStruct, Lifetime, LifetimeParam, Token, Type};

use crate::parse::{ContractArgs, expr_display};

struct RefinedAttr {
    with_serde: bool,
    args: ContractArgs,
}

impl Parse for RefinedAttr {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let with_serde = if input.peek(Ident) && input.peek2(Token![,]) {
            let fork = input.fork();
            let ident: Ident = fork.parse()?;
            if ident == "serde" {
                let _ident: Ident = input.parse()?;
                let _comma: Token![,] = input.parse()?;
                true
            } else {
                false
            }
        } else {
            false
        };
        let args: ContractArgs = input.parse()?;
        Ok(Self { with_serde, args })
    }
}

/// Expands `#[refined(cond)]`, `#[refined(cond, "message")]`, or `#[refined(serde, cond, ...)]`
/// on a single-field tuple struct or a non-empty named struct.
pub fn expand_refined(attr: TokenStream, item: TokenStream, serde_enabled: bool) -> TokenStream {
    match expand_refined_inner(attr, item, serde_enabled) {
        Ok(tokens) => tokens,
        Err(err) => err.to_compile_error(),
    }
}

enum RefinedShape {
    SingleTuple(Type),
    Named(Vec<(Ident, Type)>),
}

fn classify_refined_struct(item_struct: &ItemStruct) -> syn::Result<RefinedShape> {
    match &item_struct.fields {
        Fields::Unnamed(fields) => {
            let mut iter = fields.unnamed.iter();
            if let (Some(field), None) = (iter.next(), iter.next()) {
                return Ok(RefinedShape::SingleTuple(field.ty.clone()));
            }
        }
        Fields::Named(fields) if !fields.named.is_empty() => {
            let named: Vec<(Ident, Type)> = fields
                .named
                .iter()
                .filter_map(|field| field.ident.as_ref().map(|id| (id.clone(), field.ty.clone())))
                .collect();
            return Ok(RefinedShape::Named(named));
        }
        _ => {}
    }

    Err(syn::Error::new_spanned(
        &item_struct.fields,
        "`#[refined]` requires a single-field tuple struct (e.g. `pub struct Port(u16);`) \
         or a non-empty named struct (e.g. `pub struct OrderedRange { start: u32, end: u32 }`)",
    ))
}

fn expand_refined_inner(attr: TokenStream, item: TokenStream, serde_enabled: bool) -> syn::Result<TokenStream> {
    let parsed: RefinedAttr = syn::parse2(attr)?;
    if parsed.with_serde && !serde_enabled {
        return Err(syn::Error::new(
            Span::call_site(),
            "`#[refined(serde, ...)]` requires the `serde` feature on `upcheck`",
        ));
    }
    let args = parsed.args;
    let emit_serde = parsed.with_serde;
    let item_struct: ItemStruct = syn::parse2(item)?;
    let shape = classify_refined_struct(&item_struct)?;

    let cond = &args.cond;
    let cond_str = expr_display(cond);
    let type_name_str = item_struct.ident.to_string();

    let message_opt = args.message.as_ref().map_or_else(
        || quote!(::core::option::Option::None),
        |msg| quote!(::core::option::Option::Some(#msg)),
    );
    let panic_msg = args.message.as_ref().map_or_else(
        || {
            let default_msg = format!("Invariant of `{type_name_str}` violated: {cond_str}");
            quote!(#default_msg)
        },
        |msg| quote!(#msg),
    );

    let struct_ident = &item_struct.ident;
    let (impl_generics, ty_generics, where_clause) = item_struct.generics.split_for_impl();

    let (impl_body, serde_impls) = match shape {
        RefinedShape::SingleTuple(inner_ty) => (
            expand_single_tuple(&item_struct, &inner_ty, &type_name_str, &cond_str, &message_opt, &panic_msg),
            if emit_serde {
                expand_single_tuple_serde(&item_struct, &inner_ty)
            } else {
                TokenStream::new()
            },
        ),
        RefinedShape::Named(fields) => (
            expand_named_struct(&item_struct, &fields, &type_name_str, &cond_str, &message_opt, &panic_msg),
            if emit_serde {
                expand_named_struct_serde(&item_struct, &fields)
            } else {
                TokenStream::new()
            },
        ),
    };

    let expanded = quote! {
        #item_struct

        impl #impl_generics ::upcheck::Invariant for #struct_ident #ty_generics #where_clause {
            #[inline(always)]
            #[allow(clippy::inline_always)]
            fn is_valid(&self) -> bool {
                #cond
            }
        }

        #impl_body
        #serde_impls
    };

    Ok(expanded.to_token_stream())
}

fn expand_single_tuple(
    item_struct: &ItemStruct,
    inner_ty: &Type,
    type_name_str: &str,
    cond_str: &str,
    message_opt: &TokenStream,
    panic_msg: &TokenStream,
) -> TokenStream {
    let struct_ident = &item_struct.ident;
    let vis = &item_struct.vis;
    let (impl_generics, ty_generics, where_clause) = item_struct.generics.split_for_impl();

    quote! {
        impl #impl_generics #struct_ident #ty_generics #where_clause {
            /// Attempts to construct a validated instance, returning a [`::upcheck::Violation`]
            /// if the refinement invariant does not hold.
            #[inline(always)]
            #[allow(clippy::inline_always)]
            #vis fn try_new(value: #inner_ty) -> ::core::result::Result<Self, ::upcheck::Violation> {
                let candidate = Self(value);
                if <Self as ::upcheck::Invariant>::is_valid(&candidate) {
                    ::core::result::Result::Ok(candidate)
                } else {
                    ::core::result::Result::Err(::upcheck::Violation::new(
                        #type_name_str,
                        #cond_str,
                        #message_opt,
                    ))
                }
            }

            /// Constructs a validated instance, panicking at the call site if the refinement
            /// invariant does not hold.
            #[inline(always)]
            #[allow(clippy::inline_always)]
            #vis fn new(value: #inner_ty) -> Self {
                let candidate = Self(value);
                ::core::assert!(
                    <Self as ::upcheck::Invariant>::is_valid(&candidate),
                    #panic_msg
                );
                candidate
            }

            /// Returns a shared reference to the inner value.
            #[inline]
            #vis const fn get(&self) -> &#inner_ty {
                &self.0
            }

            /// Consumes the wrapper and returns the inner value.
            #[inline]
            #vis fn into_inner(self) -> #inner_ty {
                self.0
            }
        }

        impl #impl_generics ::core::convert::TryFrom<#inner_ty> for #struct_ident #ty_generics #where_clause {
            type Error = ::upcheck::Violation;

            #[inline]
            fn try_from(value: #inner_ty) -> ::core::result::Result<Self, Self::Error> {
                Self::try_new(value)
            }
        }

        impl #impl_generics ::core::convert::AsRef<#inner_ty> for #struct_ident #ty_generics #where_clause {
            #[inline]
            fn as_ref(&self) -> &#inner_ty {
                &self.0
            }
        }

        impl #impl_generics ::core::ops::Deref for #struct_ident #ty_generics #where_clause {
            type Target = #inner_ty;

            #[inline]
            fn deref(&self) -> &Self::Target {
                &self.0
            }
        }
    }
}

fn expand_named_struct(
    item_struct: &ItemStruct,
    fields: &[(Ident, Type)],
    type_name_str: &str,
    cond_str: &str,
    message_opt: &TokenStream,
    panic_msg: &TokenStream,
) -> TokenStream {
    let struct_ident = &item_struct.ident;
    let vis = &item_struct.vis;
    let (impl_generics, ty_generics, where_clause) = item_struct.generics.split_for_impl();

    let params: Vec<TokenStream> = fields.iter().map(|(id, ty)| quote!(#id: #ty)).collect();
    let field_names: Vec<&Ident> = fields.iter().map(|(id, _)| id).collect();
    let getters: Vec<TokenStream> = fields
        .iter()
        .map(|(id, ty)| {
            let doc = format!("Returns a shared reference to the `{id}` field.");
            quote! {
                #[doc = #doc]
                #[inline]
                #vis const fn #id(&self) -> &#ty {
                    &self.#id
                }
            }
        })
        .collect();

    quote! {
        impl #impl_generics #struct_ident #ty_generics #where_clause {
            /// Attempts to construct a validated instance, returning a [`::upcheck::Violation`]
            /// if the refinement invariant does not hold.
            #[inline(always)]
            #[allow(clippy::inline_always)]
            #vis fn try_new(#(#params),*) -> ::core::result::Result<Self, ::upcheck::Violation> {
                let candidate = Self { #(#field_names),* };
                if <Self as ::upcheck::Invariant>::is_valid(&candidate) {
                    ::core::result::Result::Ok(candidate)
                } else {
                    ::core::result::Result::Err(::upcheck::Violation::new(
                        #type_name_str,
                        #cond_str,
                        #message_opt,
                    ))
                }
            }

            /// Constructs a validated instance, panicking at the call site if the refinement
            /// invariant does not hold.
            #[inline(always)]
            #[allow(clippy::inline_always)]
            #vis fn new(#(#params),*) -> Self {
                let candidate = Self { #(#field_names),* };
                ::core::assert!(
                    <Self as ::upcheck::Invariant>::is_valid(&candidate),
                    #panic_msg
                );
                candidate
            }

            #(#getters)*
        }
    }
}

fn with_extra_where(generics: &Generics, extra: &[TokenStream]) -> TokenStream {
    let mut predicates: Vec<TokenStream> = generics
        .where_clause
        .as_ref()
        .map(|wc| wc.predicates.iter().map(ToTokens::to_token_stream).collect())
        .unwrap_or_default();
    predicates.extend(extra.iter().cloned());
    quote!(where #(#predicates),*)
}

fn de_generics(generics: &Generics) -> Generics {
    let mut de = generics.clone();
    let de_lt = Lifetime::new("'__upcheck_de", Span::call_site());
    de.params.insert(0, GenericParam::Lifetime(LifetimeParam::new(de_lt)));
    de
}

fn expand_single_tuple_serde(item_struct: &ItemStruct, inner_ty: &Type) -> TokenStream {
    let struct_ident = &item_struct.ident;
    let (impl_generics, ty_generics, _) = item_struct.generics.split_for_impl();
    let ser_where = with_extra_where(&item_struct.generics, &[quote!(#inner_ty: ::upcheck::__private::serde::Serialize)]);

    let de_gen = de_generics(&item_struct.generics);
    let (de_impl_generics, _, _) = de_gen.split_for_impl();
    let de_where = with_extra_where(
        &item_struct.generics,
        &[quote!(#inner_ty: ::upcheck::__private::serde::Deserialize<'__upcheck_de>)],
    );

    quote! {
        impl #impl_generics ::upcheck::__private::serde::Serialize for #struct_ident #ty_generics #ser_where {
            fn serialize<__S>(&self, serializer: __S) -> ::core::result::Result<__S::Ok, __S::Error>
            where
                __S: ::upcheck::__private::serde::Serializer,
            {
                ::upcheck::__private::serde::Serialize::serialize(&self.0, serializer)
            }
        }

        impl #de_impl_generics ::upcheck::__private::serde::Deserialize<'__upcheck_de> for #struct_ident #ty_generics #de_where {
            fn deserialize<__D>(deserializer: __D) -> ::core::result::Result<Self, __D::Error>
            where
                __D: ::upcheck::__private::serde::Deserializer<'__upcheck_de>,
            {
                let value = <#inner_ty as ::upcheck::__private::serde::Deserialize<'__upcheck_de>>::deserialize(deserializer)?;
                Self::try_new(value).map_err(::upcheck::__private::serde::de::Error::custom)
            }
        }
    }
}

fn expand_named_struct_serde(item_struct: &ItemStruct, fields: &[(Ident, Type)]) -> TokenStream {
    let struct_ident = &item_struct.ident;
    let struct_name = struct_ident.to_string();
    let field_count = fields.len();
    let (impl_generics, ty_generics, _) = item_struct.generics.split_for_impl();

    let ser_bounds: Vec<TokenStream> = fields
        .iter()
        .map(|(_, ty)| quote!(#ty: ::upcheck::__private::serde::Serialize))
        .collect();
    let ser_where = with_extra_where(&item_struct.generics, &ser_bounds);

    let ser_fields: Vec<TokenStream> = fields
        .iter()
        .map(|(id, _)| {
            let name = id.to_string();
            quote! {
                ::upcheck::__private::serde::ser::SerializeStruct::serialize_field(&mut state, #name, &self.#id)?;
            }
        })
        .collect();

    let de_gen = de_generics(&item_struct.generics);
    let (de_impl_generics, _, _) = de_gen.split_for_impl();
    let de_bounds: Vec<TokenStream> = fields
        .iter()
        .map(|(_, ty)| quote!(#ty: ::upcheck::__private::serde::Deserialize<'__upcheck_de>))
        .collect();
    let de_where = with_extra_where(&item_struct.generics, &de_bounds);

    let raw_fields: Vec<TokenStream> = fields.iter().map(|(id, ty)| quote!(#id: #ty)).collect();
    let raw_args: Vec<TokenStream> = fields.iter().map(|(id, _)| quote!(raw.#id)).collect();
    let raw_generics = &item_struct.generics;

    quote! {
        impl #impl_generics ::upcheck::__private::serde::Serialize for #struct_ident #ty_generics #ser_where {
            fn serialize<__S>(&self, serializer: __S) -> ::core::result::Result<__S::Ok, __S::Error>
            where
                __S: ::upcheck::__private::serde::Serializer,
            {
                let mut state = ::upcheck::__private::serde::Serializer::serialize_struct(
                    serializer,
                    #struct_name,
                    #field_count,
                )?;
                #(#ser_fields)*
                ::upcheck::__private::serde::ser::SerializeStruct::end(state)
            }
        }

        impl #de_impl_generics ::upcheck::__private::serde::Deserialize<'__upcheck_de> for #struct_ident #ty_generics #de_where {
            fn deserialize<__D>(deserializer: __D) -> ::core::result::Result<Self, __D::Error>
            where
                __D: ::upcheck::__private::serde::Deserializer<'__upcheck_de>,
            {
                #[derive(::upcheck::__private::serde::Deserialize)]
                #[serde(crate = "::upcheck::__private::serde")]
                struct __UpcheckRaw #raw_generics {
                    #(#raw_fields,)*
                }

                let raw = <__UpcheckRaw #ty_generics as ::upcheck::__private::serde::Deserialize<'__upcheck_de>>::deserialize(deserializer)?;
                Self::try_new(#(#raw_args),*).map_err(::upcheck::__private::serde::de::Error::custom)
            }
        }
    }
}
