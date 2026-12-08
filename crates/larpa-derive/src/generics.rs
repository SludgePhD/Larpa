use std::collections::HashSet;

use proc_macro2::TokenStream as TokenStream2;

/// Lexically checks whether `tokens` reference a generic parameter or `Self`.
///
/// This is a conservative approximation, since the derive macro has no name resolution. Macro
/// invocations are also treated as references when the type is generic, because they may expand
/// to a type that mentions one of its parameters.
pub(crate) fn mentions_generics(tokens: TokenStream2, generics: &syn::Generics) -> bool {
    let mut params = HashSet::new();
    let mut lifetimes = HashSet::new();
    for param in &generics.params {
        match param {
            syn::GenericParam::Type(param) => {
                params.insert(param.ident.to_string());
            }
            syn::GenericParam::Const(param) => {
                params.insert(param.ident.to_string());
            }
            syn::GenericParam::Lifetime(param) => {
                lifetimes.insert(param.lifetime.ident.to_string());
            }
        }
    }

    // Macros can hide references to generic parameters behind their expansion.
    let check_macros = !generics.params.is_empty();
    mentions_generics_inner(tokens, &params, &lifetimes, check_macros)
}

fn mentions_generics_inner(
    tokens: TokenStream2,
    params: &HashSet<String>,
    lifetimes: &HashSet<String>,
    check_macros: bool,
) -> bool {
    use proc_macro2::TokenTree;

    let mut after_apostrophe = false;
    for tt in tokens {
        match tt {
            TokenTree::Punct(punct) => {
                if punct.as_char() == '!' && check_macros {
                    return true;
                }
                after_apostrophe = punct.as_char() == '\'';
            }
            TokenTree::Ident(ident) => {
                let name = ident.to_string();
                let matches = if after_apostrophe {
                    lifetimes.contains(&name)
                } else {
                    name == "Self" || params.contains(&name)
                };
                if matches {
                    return true;
                }
                after_apostrophe = false;
            }
            TokenTree::Group(group) => {
                if mentions_generics_inner(group.stream(), params, lifetimes, check_macros) {
                    return true;
                }
                after_apostrophe = false;
            }
            TokenTree::Literal(_) => after_apostrophe = false,
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use quote::quote;

    use super::*;

    #[test]
    fn references_generic_parameters() {
        let generics = syn::parse2(quote!(<T, const N: usize, 'a>)).unwrap();
        assert!(mentions_generics(quote!(T), &generics));
        assert!(mentions_generics(quote!(Option<Vec<T>>), &generics));
        assert!(mentions_generics(quote!([u8; N]), &generics));
        assert!(mentions_generics(quote!(&'a str), &generics));
        assert!(mentions_generics(quote!((T, u8)), &generics));
        assert!(mentions_generics(quote!(some::Thing<T>), &generics));
    }

    #[test]
    fn ignores_concrete_types() {
        let generics = syn::parse2(quote!(<T, 'a>)).unwrap();
        assert!(!mentions_generics(quote!(u8), &generics));
        assert!(!mentions_generics(quote!(std::path::PathBuf), &generics));
        assert!(!mentions_generics(quote!(&str), &generics));
        assert!(!mentions_generics(quote!(fn(u8) -> u8), &generics));
        // A path segment that happens to have the same name as a lifetime parameter is not one.
        assert!(!mentions_generics(quote!(some::a::Thing), &generics));
    }

    #[test]
    fn references_self() {
        assert!(mentions_generics(
            quote!(Option<Box<Self>>),
            &syn::parse2(quote!()).unwrap()
        ));
    }

    #[test]
    fn macros_are_conservative_only_for_generic_types() {
        assert!(mentions_generics(
            quote!(my_macro!()),
            &syn::parse2(quote!(<T>)).unwrap()
        ));
        assert!(!mentions_generics(
            quote!(my_macro!()),
            &syn::parse2(quote!()).unwrap()
        ));
    }
}
