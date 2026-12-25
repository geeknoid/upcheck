//! Implementation of `#[invariant(...)]` on structs (validated newtypes and multi-field structs).

use proc_macro2::{Span, TokenStream};
use quote::{ToTokens, quote};
use syn::parse::{Parse, ParseStream};
use syn::{Fields, GenericParam, Generics, Ident, ItemStruct, Lifetime, LifetimeParam, Type};

use crate::parse::{ContractArgs, format_doc_code_span, parse_leading_keyword, reject_callee_check};

struct StructInvariantAttr {
    with_serde: bool,
    args: ContractArgs,
}

impl Parse for StructInvariantAttr {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let with_serde = parse_leading_keyword(input, "serde");
        let args: ContractArgs = input.parse()?;
        Ok(Self { with_serde, args })
    }
}

enum StructShape {
    SingleTuple(Box<Type>),
    Named(Vec<(Ident, Type)>),
}

fn classify_struct(item_struct: &ItemStruct) -> syn::Result<StructShape> {
    match &item_struct.fields {
        Fields::Unnamed(fields) => {
            let mut iter = fields.unnamed.iter();
            if let (Some(field), None) = (iter.next(), iter.next()) {
                return Ok(StructShape::SingleTuple(Box::new(field.ty.clone())));
            }
        }
        Fields::Named(fields) if !fields.named.is_empty() => {
            let named: Vec<(Ident, Type)> = fields
                .named
                .iter()
                .filter_map(|field| field.ident.as_ref().map(|id| (id.clone(), field.ty.clone())))
                .collect();
            return Ok(StructShape::Named(named));
        }
        _ => {}
    }

    Err(syn::Error::new_spanned(
        &item_struct.fields,
        "`#[invariant]` on a struct requires a single-field tuple struct (e.g. `pub struct Port(u16);`) \
         or a non-empty named struct (e.g. `pub struct OrderedRange { start: u32, end: u32 }`)",
    ))
}

/// Expands `#[invariant(cond)]`, `#[invariant(cond, "message")]`, or `#[invariant(serde, cond, ...)]`
/// on a single-field tuple struct or a non-empty named struct.
pub(crate) fn expand_struct_invariant(
    attr: TokenStream,
    item: TokenStream,
    serde_enabled: bool,
    emit_kani: bool,
) -> syn::Result<TokenStream> {
    let parsed: StructInvariantAttr = syn::parse2(attr)?;
    if parsed.with_serde && !serde_enabled {
        return Err(syn::Error::new(
            Span::call_site(),
            "`#[invariant(serde, ...)]` requires the `serde` feature on `upcheck`",
        ));
    }
    let args = parsed.args;
    reject_callee_check(&args)?;
    let emit_serde = parsed.with_serde;
    let mut item_struct: ItemStruct = syn::parse2(item)?;
    let shape = classify_struct(&item_struct)?;

    let cond = &args.cond;
    let cond_str = args.cond_display;
    let type_name_str = item_struct.ident.to_string();

    let doc_code = format_doc_code_span(&cond_str);
    let doc_line = format!(" - {doc_code}");
    item_struct.attrs.push(syn::parse_quote!(#[doc = ""]));
    item_struct.attrs.push(syn::parse_quote!(#[doc = " # Contracts"]));
    item_struct.attrs.push(syn::parse_quote!(#[doc = ""]));
    item_struct.attrs.push(syn::parse_quote!(#[doc = " This type maintains:"]));
    item_struct.attrs.push(syn::parse_quote!(#[doc = ""]));
    item_struct.attrs.push(syn::parse_quote!(#[doc = #doc_line]));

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

    let (impl_body, serde_impls, kani_impl) = match shape {
        StructShape::SingleTuple(inner_ty) => (
            expand_single_tuple(&item_struct, &inner_ty, &type_name_str, &cond_str, &message_opt, &panic_msg),
            if emit_serde {
                expand_single_tuple_serde(&item_struct, &inner_ty)
            } else {
                TokenStream::new()
            },
            if emit_kani {
                expand_kani_impls(
                    &item_struct,
                    &[quote!(#inner_ty: ::kani::Arbitrary)],
                    &quote!(Self(<#inner_ty as ::kani::Arbitrary>::any())),
                )
            } else {
                TokenStream::new()
            },
        ),
        StructShape::Named(fields) => (
            expand_named_struct(&item_struct, &fields, &type_name_str, &cond_str, &message_opt, &panic_msg),
            if emit_serde {
                expand_named_struct_serde(&item_struct, &fields)
            } else {
                TokenStream::new()
            },
            if emit_kani {
                let kani_bounds: Vec<TokenStream> = fields.iter().map(|(_, ty)| quote!(#ty: ::kani::Arbitrary)).collect();
                let field_inits: Vec<TokenStream> = fields
                    .iter()
                    .map(|(id, ty)| quote!(#id: <#ty as ::kani::Arbitrary>::any()))
                    .collect();
                expand_kani_impls(&item_struct, &kani_bounds, &quote!(Self { #(#field_inits),* }))
            } else {
                TokenStream::new()
            },
        ),
    };

    let expanded = quote! {
        #item_struct

        #[allow(
            single_use_lifetimes,
            reason = "macro-generated impl forwards struct lifetimes verbatim"
        )]
        impl #impl_generics ::upcheck::Invariant for #struct_ident #ty_generics #where_clause {
            #[inline(always)]
            #[allow(
                clippy::inline_always,
                reason = "hoists invariant check into the call site for optimizer elimination"
            )]
            fn is_valid(&self) -> bool {
                #cond
            }
        }

        #impl_body
        #serde_impls
        #kani_impl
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
        #[allow(
            single_use_lifetimes,
            reason = "macro-generated impl forwards struct lifetimes verbatim"
        )]
        impl #impl_generics #struct_ident #ty_generics #where_clause {
            /// Attempts to construct a validated instance, returning a [`::upcheck::Violation`]
            /// if the refinement invariant does not hold.
            ///
            /// # Errors
            ///
            /// Returns [`::upcheck::Violation`] if the refinement invariant evaluates to `false`.
            #[inline(always)]
            #[allow(
                clippy::inline_always,
                reason = "hoists invariant check into the call site for optimizer elimination"
            )]
            #vis fn try_new(value: #inner_ty) -> ::core::result::Result<Self, ::upcheck::Violation> {
                let candidate = Self(value);
                if <Self as ::upcheck::Invariant>::is_valid(&candidate) {
                    ::core::result::Result::Ok(candidate)
                } else {
                    ::core::result::Result::Err(::upcheck::Violation::from_static(const {
                        &::upcheck::ViolationDetail::new(
                            #type_name_str,
                            #cond_str,
                            #message_opt,
                        )
                    }))
                }
            }

            /// Constructs a validated instance, panicking at the call site if the refinement
            /// invariant does not hold.
            ///
            /// # Panics
            ///
            /// Panics if the refinement invariant evaluates to `false`.
            #[inline(always)]
            #[allow(
                clippy::inline_always,
                reason = "hoists invariant check into the call site for optimizer elimination"
            )]
            #vis fn new(value: #inner_ty) -> Self {
                let candidate = Self(value);
                ::core::assert!(
                    <Self as ::upcheck::Invariant>::is_valid(&candidate),
                    #panic_msg
                );
                candidate
            }

            /// Returns a shared reference to the inner value.
            ///
            /// Implemented as an associated function to avoid shadowing methods named `get` on
            /// the inner type through [`::core::ops::Deref`].
            #[inline]
            #vis const fn get(this: &Self) -> &#inner_ty {
                &this.0
            }

            /// Consumes the wrapper and returns the inner value.
            ///
            /// Implemented as an associated function to avoid shadowing methods named `into_inner`
            /// on the inner type through [`::core::ops::Deref`].
            #[inline]
            #vis fn into_inner(this: Self) -> #inner_ty {
                this.0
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
        #[allow(
            single_use_lifetimes,
            reason = "macro-generated impl forwards struct lifetimes verbatim"
        )]
        impl #impl_generics #struct_ident #ty_generics #where_clause {
            /// Attempts to construct a validated instance, returning a [`::upcheck::Violation`]
            /// if the refinement invariant does not hold.
            ///
            /// # Errors
            ///
            /// Returns [`::upcheck::Violation`] if the refinement invariant evaluates to `false`.
            #[inline(always)]
            #[allow(
                clippy::inline_always,
                reason = "hoists invariant check into the call site for optimizer elimination"
            )]
            #vis fn try_new(#(#params),*) -> ::core::result::Result<Self, ::upcheck::Violation> {
                let candidate = Self { #(#field_names),* };
                if <Self as ::upcheck::Invariant>::is_valid(&candidate) {
                    ::core::result::Result::Ok(candidate)
                } else {
                    ::core::result::Result::Err(::upcheck::Violation::from_static(const {
                        &::upcheck::ViolationDetail::new(
                            #type_name_str,
                            #cond_str,
                            #message_opt,
                        )
                    }))
                }
            }

            /// Constructs a validated instance, panicking at the call site if the refinement
            /// invariant does not hold.
            ///
            /// # Panics
            ///
            /// Panics if the refinement invariant evaluates to `false`.
            #[inline(always)]
            #[allow(
                clippy::inline_always,
                reason = "hoists invariant check into the call site for optimizer elimination"
            )]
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
        .map_or_else(Vec::new, |wc| wc.predicates.iter().map(ToTokens::to_token_stream).collect());
    predicates.extend(extra.iter().cloned());
    quote!(where #(#predicates),*)
}

fn de_generics(generics: &Generics) -> Generics {
    let mut de = generics.clone();
    let de_lt = Lifetime::new("'__upcheck_de", Span::call_site());
    let mut de_lt_param = LifetimeParam::new(de_lt);
    for param in &generics.params {
        if let GenericParam::Lifetime(lt) = param {
            de_lt_param.bounds.push(lt.lifetime.clone());
        }
    }
    de.params.insert(0, GenericParam::Lifetime(de_lt_param));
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
        #[allow(
            single_use_lifetimes,
            reason = "macro-generated impl forwards struct lifetimes verbatim"
        )]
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
    let ser = expand_named_struct_serialize(item_struct, fields);
    let de = expand_named_struct_deserialize(item_struct, fields);
    quote! {
        #ser
        #de
    }
}

fn expand_named_struct_serialize(item_struct: &ItemStruct, fields: &[(Ident, Type)]) -> TokenStream {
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

    quote! {
        #[allow(
            single_use_lifetimes,
            reason = "macro-generated impl forwards struct lifetimes verbatim"
        )]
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
    }
}

struct NamedVisitorHelpers {
    field_name_strs: Vec<String>,
    field_variants: Vec<Ident>,
    field_vars: Vec<Ident>,
    field_match_arms: Vec<TokenStream>,
    seq_reads: Vec<TokenStream>,
    map_inits: Vec<TokenStream>,
    map_arms: Vec<TokenStream>,
    map_unwraps: Vec<TokenStream>,
}

fn build_named_visitor_helpers(fields: &[(Ident, Type)]) -> NamedVisitorHelpers {
    let field_name_strs: Vec<String> = fields.iter().map(|(id, _)| id.to_string()).collect();
    let field_variants: Vec<Ident> = (0..fields.len())
        .map(|idx| Ident::new(&format!("__Field{idx}"), Span::call_site()))
        .collect();
    let field_vars: Vec<Ident> = (0..fields.len())
        .map(|idx| Ident::new(&format!("__upcheck_f_{idx}"), Span::call_site()))
        .collect();
    let field_tys: Vec<&Type> = fields.iter().map(|(_, ty)| ty).collect();
    let field_match_arms: Vec<TokenStream> = field_name_strs
        .iter()
        .zip(&field_variants)
        .map(|(name, variant)| quote!(#name => ::core::result::Result::Ok(__UpcheckField::#variant),))
        .collect();
    let seq_reads: Vec<TokenStream> = field_vars
        .iter()
        .zip(&field_tys)
        .enumerate()
        .map(|(idx, (var, ty))| {
            quote! {
                let #var: #ty = match ::upcheck::__private::serde::de::SeqAccess::next_element(&mut seq)? {
                    ::core::option::Option::Some(v) => v,
                    ::core::option::Option::None => {
                        return ::core::result::Result::Err(
                            ::upcheck::__private::serde::de::Error::invalid_length(#idx, &self)
                        );
                    }
                };
            }
        })
        .collect();
    let map_inits: Vec<TokenStream> = field_vars
        .iter()
        .zip(&field_tys)
        .map(|(var, ty)| quote!(let mut #var: ::core::option::Option<#ty> = ::core::option::Option::None;))
        .collect();
    let map_arms: Vec<TokenStream> = field_variants
        .iter()
        .zip(&field_vars)
        .zip(&field_name_strs)
        .map(|((variant, var), name)| {
            quote! {
                __UpcheckField::#variant => {
                    if #var.is_some() {
                        return ::core::result::Result::Err(
                            ::upcheck::__private::serde::de::Error::duplicate_field(#name)
                        );
                    }
                    #var = ::core::option::Option::Some(
                        ::upcheck::__private::serde::de::MapAccess::next_value(&mut map)?
                    );
                }
            }
        })
        .collect();
    let map_unwraps: Vec<TokenStream> = field_vars
        .iter()
        .zip(&field_name_strs)
        .map(|(var, name)| {
            quote! {
                let #var = #var.ok_or_else(|| ::upcheck::__private::serde::de::Error::missing_field(#name))?;
            }
        })
        .collect();
    NamedVisitorHelpers {
        field_name_strs,
        field_variants,
        field_vars,
        field_match_arms,
        seq_reads,
        map_inits,
        map_arms,
        map_unwraps,
    }
}

fn emit_field_deserializer(field_variants: &[Ident], field_match_arms: &[TokenStream]) -> TokenStream {
    quote! {
        enum __UpcheckField {
            #(#field_variants,)*
            __Ignore,
        }

        struct __UpcheckFieldVisitor;

        impl<'__de> ::upcheck::__private::serde::de::Visitor<'__de> for __UpcheckFieldVisitor {
            type Value = __UpcheckField;

            fn expecting(&self, formatter: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                formatter.write_str("field identifier")
            }

            fn visit_str<__E>(self, value: &str) -> ::core::result::Result<__UpcheckField, __E>
            where
                __E: ::upcheck::__private::serde::de::Error,
            {
                match value {
                    #(#field_match_arms)*
                    _ => ::core::result::Result::Ok(__UpcheckField::__Ignore),
                }
            }
        }

        impl<'__de> ::upcheck::__private::serde::Deserialize<'__de> for __UpcheckField {
            fn deserialize<__FD>(deserializer: __FD) -> ::core::result::Result<Self, __FD::Error>
            where
                __FD: ::upcheck::__private::serde::Deserializer<'__de>,
            {
                ::upcheck::__private::serde::Deserializer::deserialize_identifier(
                    deserializer,
                    __UpcheckFieldVisitor,
                )
            }
        }
    }
}

fn expand_named_struct_deserialize(item_struct: &ItemStruct, fields: &[(Ident, Type)]) -> TokenStream {
    let struct_ident = &item_struct.ident;
    let struct_name = struct_ident.to_string();
    let (impl_generics, ty_generics, where_clause) = item_struct.generics.split_for_impl();

    let de_gen = de_generics(&item_struct.generics);
    let (de_impl_generics, _, _) = de_gen.split_for_impl();
    let de_bounds: Vec<TokenStream> = fields
        .iter()
        .map(|(_, ty)| quote!(#ty: ::upcheck::__private::serde::Deserialize<'__upcheck_de>))
        .collect();
    let de_where = with_extra_where(&item_struct.generics, &de_bounds);

    let NamedVisitorHelpers {
        field_name_strs,
        field_variants,
        field_vars,
        field_match_arms,
        seq_reads,
        map_inits,
        map_arms,
        map_unwraps,
    } = build_named_visitor_helpers(fields);
    let field_de = emit_field_deserializer(&field_variants, &field_match_arms);
    let expecting_msg = format!("struct {struct_name}");

    quote! {
        impl #de_impl_generics ::upcheck::__private::serde::Deserialize<'__upcheck_de> for #struct_ident #ty_generics #de_where {
            fn deserialize<__D>(deserializer: __D) -> ::core::result::Result<Self, __D::Error>
            where
                __D: ::upcheck::__private::serde::Deserializer<'__upcheck_de>,
            {
                const FIELDS: &[&str] = &[#(#field_name_strs),*];

                #field_de

                struct __UpcheckVisitor #impl_generics (::core::marker::PhantomData<fn() -> #struct_ident #ty_generics>) #where_clause;

                impl #de_impl_generics ::upcheck::__private::serde::de::Visitor<'__upcheck_de> for __UpcheckVisitor #ty_generics #de_where {
                    type Value = #struct_ident #ty_generics;

                    fn expecting(&self, formatter: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                        formatter.write_str(#expecting_msg)
                    }

                    fn visit_seq<__A>(self, mut seq: __A) -> ::core::result::Result<Self::Value, __A::Error>
                    where
                        __A: ::upcheck::__private::serde::de::SeqAccess<'__upcheck_de>,
                    {
                        #(#seq_reads)*
                        Self::Value::try_new(#(#field_vars),*).map_err(::upcheck::__private::serde::de::Error::custom)
                    }

                    fn visit_map<__A>(self, mut map: __A) -> ::core::result::Result<Self::Value, __A::Error>
                    where
                        __A: ::upcheck::__private::serde::de::MapAccess<'__upcheck_de>,
                    {
                        #(#map_inits)*
                        while let ::core::option::Option::Some(key) =
                            ::upcheck::__private::serde::de::MapAccess::next_key::<__UpcheckField>(&mut map)?
                        {
                            match key {
                                #(#map_arms)*
                                __UpcheckField::__Ignore => {
                                    let _ = ::upcheck::__private::serde::de::MapAccess::next_value::<
                                        ::upcheck::__private::serde::de::IgnoredAny,
                                    >(&mut map)?;
                                }
                            }
                        }
                        #(#map_unwraps)*
                        Self::Value::try_new(#(#field_vars),*).map_err(::upcheck::__private::serde::de::Error::custom)
                    }
                }

                ::upcheck::__private::serde::Deserializer::deserialize_struct(
                    deserializer,
                    #struct_name,
                    FIELDS,
                    __UpcheckVisitor(::core::marker::PhantomData),
                )
            }
        }
    }
}

fn expand_kani_impls(item_struct: &ItemStruct, kani_bounds: &[TokenStream], candidate_expr: &TokenStream) -> TokenStream {
    let struct_ident = &item_struct.ident;
    let (impl_generics, ty_generics, where_clause) = item_struct.generics.split_for_impl();
    let kani_where = with_extra_where(&item_struct.generics, kani_bounds);

    quote! {
        #[allow(
            single_use_lifetimes,
            reason = "macro-generated impl forwards struct lifetimes verbatim"
        )]
        impl #impl_generics ::kani::Invariant for #struct_ident #ty_generics #where_clause {
            fn is_safe(&self) -> bool {
                <Self as ::upcheck::Invariant>::is_valid(self)
            }
        }

        #[allow(
            single_use_lifetimes,
            reason = "macro-generated impl forwards struct lifetimes verbatim"
        )]
        impl #impl_generics ::kani::Arbitrary for #struct_ident #ty_generics #kani_where {
            fn any() -> Self {
                let candidate = #candidate_expr;
                ::kani::assume(<Self as ::upcheck::Invariant>::is_valid(&candidate));
                candidate
            }
        }
    }
}
