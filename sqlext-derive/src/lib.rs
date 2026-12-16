use proc_macro::TokenStream;
use proc_macro2::Span;
use quote::quote;
use syn::spanned::Spanned;
use syn::{GenericParam, Ident, Lifetime, Meta, TypeParam, parse_quote};

#[proc_macro_derive(ToRow, attributes(sqlext))]
pub fn derive_torow(input: TokenStream) -> TokenStream {
    match derive_torow_impl(input) {
        Ok(tokens) => tokens.into(),
        Err(err) => err.into_compile_error().into(),
    }
}

/// Struct-level `#[sqlext(...)]` options.
#[derive(Default)]
struct StructOpts {
    table: Option<String>,
}

/// Field-level `#[sqlext(...)]` options.
#[derive(Default)]
struct FieldOpts {
    skip: bool,
    pkey: bool,
    column: Option<String>,
}

/// Errors if `seen` is already set, so each option can be given only once.
fn once(seen: bool, meta: &syn::meta::ParseNestedMeta<'_>, name: &str) -> syn::Result<()> {
    if seen {
        return Err(meta.error(format!("duplicate `sqlext({name})` attribute")));
    }
    Ok(())
}

/// Returns the `#[sqlext(...)]` list, or errors on `#[sqlext]` and `#[sqlext = ...]`.
fn sqlext_list(attr: &syn::Attribute) -> syn::Result<&syn::MetaList> {
    match &attr.meta {
        Meta::List(list) => Ok(list),
        other => Err(syn::Error::new_spanned(
            other,
            "expected `#[sqlext(...)]` with a list of options",
        )),
    }
}

fn parse_struct_opts(attrs: &[syn::Attribute]) -> syn::Result<StructOpts> {
    let mut opts = StructOpts::default();

    for attr in attrs.iter().filter(|a| a.path().is_ident("sqlext")) {
        sqlext_list(attr)?.parse_nested_meta(|meta| {
            if meta.path.is_ident("table") {
                once(opts.table.is_some(), &meta, "table")?;
                opts.table = Some(meta.value()?.parse::<syn::LitStr>()?.value());
                return Ok(());
            }

            Err(meta.error("unknown `sqlext` attribute"))
        })?;
    }

    Ok(opts)
}

fn parse_field_opts(field: &syn::Field) -> syn::Result<FieldOpts> {
    let mut opts = FieldOpts::default();
    let mut skip_span = None;

    for attr in field.attrs.iter().filter(|a| a.path().is_ident("sqlext")) {
        sqlext_list(attr)?.parse_nested_meta(|meta| {
            if meta.path.is_ident("skip") {
                once(opts.skip, &meta, "skip")?;
                opts.skip = true;
                skip_span = Some(meta.path.span());
                return Ok(());
            }

            if meta.path.is_ident("pkey") {
                once(opts.pkey, &meta, "pkey")?;
                opts.pkey = true;
                return Ok(());
            }

            if meta.path.is_ident("column") {
                once(opts.column.is_some(), &meta, "column")?;
                opts.column = Some(meta.value()?.parse::<syn::LitStr>()?.value());
                return Ok(());
            }

            Err(meta.error("unknown `sqlext` attribute"))
        })?;
    }

    if let Some(span) = skip_span
        && (opts.pkey || opts.column.is_some())
    {
        return Err(syn::Error::new(
            span,
            "`sqlext(skip)` cannot be combined with `pkey` or `column`",
        ));
    }

    Ok(opts)
}

/// The impl's generics: the struct's own, plus the database type parameter
/// `db`, bounded so that every bound field type can be encoded for it.
fn impl_generics(
    generics: &syn::Generics,
    bound_types: &[&syn::Type],
    db: &Ident,
    q: &Lifetime,
) -> syn::Generics {
    let mut generics = generics.clone();
    generics
        .params
        .push(GenericParam::Type(TypeParam::from(db.clone())));

    let where_clause = generics.make_where_clause();
    where_clause
        .predicates
        .push(parse_quote! { #db: ::sqlext::sqlx::Database });
    for ty in bound_types {
        where_clause.predicates.push(parse_quote! {
            for<#q> #ty: ::sqlext::sqlx::Encode<#q, #db> + ::sqlext::sqlx::Type<#db>
        });
    }

    generics
}

fn derive_torow_impl(input: TokenStream) -> syn::Result<proc_macro2::TokenStream> {
    let input = syn::parse::<syn::DeriveInput>(input)?;
    let name = &input.ident;

    let struct_opts = parse_struct_opts(&input.attrs)?;

    let syn::Data::Struct(data) = &input.data else {
        return Err(syn::Error::new_spanned(name, "ToRow only supports structs"));
    };
    let syn::Fields::Named(fields) = &data.fields else {
        return Err(syn::Error::new_spanned(
            name,
            "ToRow only supports structs with named fields",
        ));
    };

    let mut columns = Vec::new();
    let mut pkey_columns = Vec::new();
    let mut data_columns = Vec::new();

    let mut binds = Vec::new();
    let mut pkey_binds = Vec::new();
    let mut data_binds = Vec::new();

    let mut bound_types = Vec::new();

    for field in &fields.named {
        let ident = field
            .ident
            .as_ref()
            .ok_or_else(|| syn::Error::new_spanned(field, "ToRow requires named fields"))?;

        let opts = parse_field_opts(field)?;
        if opts.skip {
            continue;
        }

        let column = opts.column.unwrap_or_else(|| ident.to_string());
        let bind = quote! { query = query.bind(&self.#ident); };

        columns.push(column.clone());
        binds.push(bind.clone());

        if opts.pkey {
            pkey_columns.push(column);
            pkey_binds.push(bind);
        } else {
            data_columns.push(column);
            data_binds.push(bind);
        }

        bound_types.push(&field.ty);
    }

    let table_name = struct_opts
        .table
        .unwrap_or_else(|| name.to_string().to_lowercase());

    // Names that can't clash with the user's own generic parameters.
    let db = Ident::new("__SqlextDb", Span::call_site());
    let q = Lifetime::new("'__sqlext_q", Span::call_site());

    // The struct's own generics, for `for #name<...>`.
    let (_, ty_generics, _) = input.generics.split_for_impl();

    let impl_generics = impl_generics(&input.generics, &bound_types, &db, &q);
    let (impl_generics, _, where_clause) = impl_generics.split_for_impl();

    let query_ty = quote! {
        ::sqlext::sqlx::query::Query<
            #q,
            #db,
            <#db as ::sqlext::sqlx::Database>::Arguments<#q>,
        >
    };

    Ok(quote! {
        impl #impl_generics ::sqlext::ToRow<#db> for #name #ty_generics #where_clause {
            fn table_name() -> &'static str {
                #table_name
            }

            fn columns() -> &'static [&'static str] {
                &[#(#columns),*]
            }

            fn pkey_columns() -> &'static [&'static str] {
                &[#(#pkey_columns),*]
            }

            fn data_columns() -> &'static [&'static str] {
                &[#(#data_columns),*]
            }

            #[allow(unused_mut)]
            fn bind<#q>(&#q self, mut query: #query_ty) -> #query_ty {
                #(#binds)*
                query
            }

            #[allow(unused_mut)]
            fn pkey_bind<#q>(&#q self, mut query: #query_ty) -> #query_ty {
                #(#pkey_binds)*
                query
            }

            #[allow(unused_mut)]
            fn data_bind<#q>(&#q self, mut query: #query_ty) -> #query_ty {
                #(#data_binds)*
                query
            }
        }
    })
}
