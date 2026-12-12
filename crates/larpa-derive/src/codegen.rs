use proc_macro2::TokenStream as TokenStream2;
use quote::{ToTokens, format_ident, quote};
use syn::spanned::Spanned;

use crate::{
    Context, Input, Metadata,
    generics::mentions_generics,
    input::{
        Arg, ArgSource, DefaultValue, DiscoveryFn, SubcommandField, Variant, VariantKind,
        WrapperType,
    },
    respan::Respan,
};

pub struct Codegen<'a> {
    cx: &'a Context,
    input: &'a Input,
    meta: &'a Metadata,
    /// Name of the input type, converted to something snake_case compatible.
    snake_case: syn::Ident,
    private: TokenStream2,
    none: TokenStream2,
    some: TokenStream2,
}

impl<'a> Codegen<'a> {
    pub fn new(cx: &'a Context, input: &'a Input, meta: &'a Metadata) -> Self {
        let krate = &input.krate;
        let snake_case = syn::Ident::new(
            input.ident.to_string().to_lowercase().trim_matches('_'),
            input.ident.span(),
        );
        Self {
            cx,
            input,
            meta,
            snake_case,
            private: quote!(#krate::private),
            none: quote!(::core::option::Option::None),
            some: quote!(::core::option::Option::Some),
        }
    }

    fn none(&self) -> &TokenStream2 {
        &self.none
    }

    fn some<V: ToTokens>(&self, inner: V) -> TokenStream2 {
        let some = &self.some;
        quote!(#some(#inner))
    }

    pub fn derive(&mut self) -> syn::Result<TokenStream2> {
        let desc = self.build_command_desc()?;

        let private = &self.private;
        let ident = &self.input.ident;
        let (impl_generics, ty_generics, where_clause) = self.input.generics.split_for_impl();

        // Expects a variable `__self` of type `Self`.
        let validate = match &self.input.validate {
            Some(validator) => quote!(#private::validate(__cx, __self, #validator)),
            None => quote!( #private::Ok(__self) ),
        };

        // Unit test assertions are collected into this value.
        let mut unit_test = TokenStream2::new();

        // The actual parser body (one per variant, in case of `enum`s).
        let variant_bodies = self
            .input
            .variants
            .iter()
            .map(|v| self.build_variant_body(v, &mut unit_test))
            .collect::<Vec<_>>();

        let mut subcommand_impl = TokenStream2::new();
        let parse_body = if self.input.is_enum {
            let arms = variant_bodies.iter().enumerate().map(|(idx, body)| {
                let idx = syn::LitInt::new(&idx.to_string(), ident.span());
                quote! {
                    #idx => {
                        #body
                    },
                }
            });

            let fallback = match &self.input.fallback_variant {
                Some(var) => {
                    let name = &var.name;
                    quote! {
                        #ident::#name(__cx.drain(__cmd, __p))
                    }
                }
                None => quote!(return #private::Err(__cx.err_unknown_subcommand(__cmd))),
            };

            let enum_desc = self.build_enum_desc();
            let help_subcommand = if self.input.auto_help_subcommand {
                // The synthetic `help` subcommand is appended after all user-defined subcommands.
                let idx = syn::LitInt::new(&self.input.variants.len().to_string(), ident.span());
                quote! {
                    if __idx == #idx {
                        return #private::Err(#private::help_subcommand(__cx, __p));
                    }
                }
            } else {
                TokenStream2::new()
            };

            subcommand_impl = quote! {
                impl #impl_generics #private::Subcommands for #ident #ty_generics #where_clause {
                    const ENUM_DESC: #private::SubcommandEnumDesc = #enum_desc;

                    fn dispatch(
                        __cmd: &#private::OsStr,
                        __cx: &mut #private::Context,
                        __p: &mut #private::ParseState,
                    ) -> #private::Result<Self> {
                        let __self = match #private::find_subcommand(
                            &<Self as #private::Subcommands>::ENUM_DESC,
                            __cmd,
                        ) {
                            #private::Some((__idx, __desc)) => {
                                #help_subcommand
                                let mut __subcx = __cx.for_subcommand(__cmd, __desc);
                                let __cx = &mut __subcx;
                                match __idx {
                                    #(#arms)*
                                    _ => unreachable!("subcommand index out of bounds"),
                                }
                            }
                            #private::None => #fallback,
                        };
                        #validate
                    }
                }
            };

            // An `enum` is parsed like a `struct` with no fields whose argument list only
            // contains the synthetic `--help` flag, followed by an implicit required subcommand.
            // This gives `--help` on the containing command itself and preserves the usual
            // ordering of flags before the subcommand.
            quote! {
                let mut __subcmd: #private::Option<Self> = #private::None;
                let mut __set = |_: &mut _, _: &_, _| #private::Ok(());
                let mut __parse_subcommand = |
                    __cmd: &#private::OsStr,
                    __cx: &mut #private::Context,
                    __p: &mut #private::ParseState,
                | -> #private::Result<()> {
                    __subcmd = #private::Some(
                        <Self as #private::Subcommands>::dispatch(__cmd, __cx, __p)?
                    );
                    #private::Ok(())
                };

                #private::parse_command_args(
                    &mut *__cx,
                    __p,
                    &mut __set,
                    #private::Some(&mut __parse_subcommand),
                )?;

                match __subcmd {
                    #private::Some(__cmd) => __cmd,
                    #private::None => return #private::Err(__cx.err_missing_subcommand()),
                }
            }
        } else {
            // structs don't require initial dispatch, we can just parse their only variant
            // directly.
            variant_bodies
                .into_iter()
                .next()
                .expect("a `struct` has exactly one variant")
        };

        let mut ancillary = TokenStream2::new();
        self.cx.attr_refs(private, |path| {
            ancillary.extend(quote! {
                let _ = #path;
            });
        });

        let unit_tests = if self.input.emit_tests && !unit_test.is_empty() {
            let content = &unit_test;
            let test_name = format_ident!("larpa_{}_tests", self.snake_case);
            quote! {
                #[test]
                fn #test_name() {
                    use #private::prelude::*;
                    let __cx = &mut #private::dummy_context();
                    #content
                }
            }
        } else {
            TokenStream2::new()
        };

        Ok(quote! {
            const _: () = {
                // Imports traits needed for the autoref-based value conversion.
                // `prelude` has to reexport all traits using `Trait as _` to avoid name collisions.
                use #private::prelude::*;

                impl #impl_generics #private::CommandInternal for #ident #ty_generics #where_clause {
                    fn parse(__cx: &mut #private::Context, __p: &mut #private::ParseState) -> #private::Result<Self> {
                        #ancillary

                        let __self = { #parse_body };
                        #validate
                    }
                }
                impl #impl_generics #private::Command for #ident #ty_generics #where_clause {
                    const DESC: #private::CommandDesc = #desc;
                }
                #subcommand_impl
            };
            #unit_tests
        })
    }

    /// Builds the parsing body for one command or enum variant.
    ///
    /// The body assumes that `__cx` and `__p` are in scope, evaluates to a block body of type
    /// `Self`.
    fn build_variant_body(&self, variant: &Variant, unit_test: &mut TokenStream2) -> TokenStream2 {
        let private = &self.private;
        let ident = &self.input.ident;

        if let VariantKind::Wrapped(ty) = &variant.kind {
            // `Variant(Subcommand)` forwards to the inner type's implementation.
            let name = &variant.ident;
            return quote! {
                #ident::#name(<#ty as #private::CommandInternal>::parse(__cx, __p)?)
            };
        }

        // We're only interested in non-synthetic args here.
        let user_args = &variant.args.user_args;

        let mut slot_locals = TokenStream2::new();
        let mut set_args = Vec::new();

        for (idx, arg) in variant.args.user_args.iter().enumerate() {
            let name = &arg.field_name;
            let inner_ty = &arg.inner_type;

            // `inverse_of` fields have no storage of their own; they unset their target instead.
            if let Some(target) = &arg.inverse_of {
                let target = user_args
                    .iter()
                    .find(|arg| arg.field_name == *target)
                    .expect("`inverse_of` target must exist");
                let target_name = &target.field_name;
                let target_ty = &target.inner_type;

                set_args.push(quote! {
                    #idx => {
                        <#target_ty as #private::InvertibleFlag>::unset(&mut #target_name, __cx);
                        #private::Ok(())
                    },
                });
                continue;
            }

            if arg.is_flag() {
                slot_locals.extend(quote! {
                    let mut #name: #inner_ty = #private::Default::default();
                });

                set_args.push(quote! {
                    #idx => {
                        <#inner_ty as #private::FlagInternal>::set(&mut #name, __cx);
                        #private::Ok(())
                    },
                });
            } else {
                let (slot_ty, initial_value) = match arg.wrapper_type {
                    Some(WrapperType::Vec) => (
                        quote!(#private::Vec<#inner_ty>),
                        quote!(#private::Vec::new()),
                    ),
                    _ => (quote!(#private::Option<#inner_ty>), quote!(#private::None)),
                };

                slot_locals.extend(quote! {
                    let mut #name: #slot_ty = #initial_value;
                });

                let convert = self.build_convert(arg, quote!(__raw), quote!(__cx));

                let insert = if arg.wrapper_type == Some(WrapperType::Vec) {
                    quote! {
                        let __value = #convert
                            .map_err(|e| __cx.err_value(__raw, e, __arg))?;
                        #name.push(__value);
                    }
                } else {
                    quote! {
                        let __value = #convert
                            .map_err(|e| __cx.err_value(__raw, e, __arg))?;
                        if #name.is_some() {
                            return #private::Err(__cx.err_duplicate(__arg));
                        }
                        #name = #private::Some(__value);
                    }
                };

                // Point trait-resolution errors at the field type instead of at the generated
                // closure.
                let processor = quote! {{
                    #insert
                    #private::Ok(())
                }}
                .respan(inner_ty.span());

                set_args.push(quote!(#idx => #processor,));
            }
        }

        let setter_decl = if user_args.is_empty() {
            quote! {
                let mut __set = |_: &mut _, _: &_, _| #private::Ok(());
            }
        } else {
            quote! {
                let mut __set = |
                    __cx: &mut #private::Context,
                    __raw: &#private::OsStr,
                    __arg: usize
                | -> ::core::result::Result<(), #private::Error> {
                    match __arg {
                        #(#set_args)*
                        _ => unreachable!("invalid argument index"),
                    }
                };
            }
        };

        let (subcommand_local, subcommand_slot) = if let Some(cmd) = &variant.args.subcommand {
            let field = &cmd.ident;
            let ty = &cmd.cmd_type;
            (
                quote! {
                    let mut #field: #private::Option<#ty> = #private::None;
                },
                quote! {
                    #private::Some(&mut |__cmd: &#private::OsStr, __cx: &mut #private::Context, __p: &mut #private::ParseState| -> #private::Result<()> {
                        #field = #private::Some(<#ty as #private::Subcommands>::dispatch(__cmd, __cx, __p)?);
                        #private::Ok(())
                    })
                },
            )
        } else {
            (TokenStream2::new(), quote!(#private::None))
        };

        let finalize = self.build_finalize(variant, unit_test);

        quote! {
            #slot_locals
            #subcommand_local
            #setter_decl

            #private::parse_command_args(__cx, __p, &mut __set, #subcommand_slot)?;

            #finalize
        }
    }

    /// Builds an expression that converts a raw argument value into the argument's inner type.
    ///
    /// If the argument has a `#[larpa(parse_fn = "…")]` attribute, the user-provided function is
    /// called instead of going through the regular `Converter` (autoref specialization) path.
    ///
    /// The expression evaluates to a `Result` with the value parse error; the caller is responsible
    /// for mapping the error into an error tied to the argument index.
    fn build_convert(&self, arg: &Arg, raw: TokenStream2, cx: TokenStream2) -> TokenStream2 {
        let private = &self.private;
        let inner_ty = &arg.inner_type;
        match &arg.parse_fn {
            Some(path) => quote!(#private::parse_with(#raw, #path)),
            None => quote! {
                (&&&&#private::Converter::<#inner_ty>::new()).convert(#raw, #cx)
            },
        }
    }

    /// Tests are free items that cannot mention any generics of the deriving type
    /// (including `Self`), so we can't test arguments that do that.
    fn arg_default_testable(&self, arg: &Arg) -> bool {
        let mut tokens = TokenStream2::new();
        arg.inner_type.to_tokens(&mut tokens);
        if let Some(parse_fn) = &arg.parse_fn {
            // `parse_fn = "parse::<Self>"` also prevents testing.
            parse_fn.to_tokens(&mut tokens);
        }
        !mentions_generics(tokens, &self.input.generics)
    }

    /// Builds the code that constructs the final value from the slots.
    ///
    /// Returns a block body (sequence of statements, tail expression).
    fn build_finalize(&self, variant: &Variant, unit_test: &mut TokenStream2) -> TokenStream2 {
        let private = &self.private;
        let ident = &self.input.ident;
        let variant_ident = &variant.ident;
        let varname = if self.input.is_enum {
            quote!(#ident::#variant_ident)
        } else {
            quote!(#ident)
        };

        // Fields using `inverse_of` are normally never read by the program, so inject a fake use
        // of their *target* fields to silence the `dead_code` lint.
        let mut alive_fields = Vec::new();

        let fields = variant
            .args
            .user_args
            .iter()
            .enumerate()
            .map(|(idx, arg)| {
                let name = &arg.field_name;

                let value = if arg.inverse_of.is_some() {
                    // The inverse field itself is not stored; only its target is affected.
                    quote!(())
                } else if arg.is_flag() {
                    quote!(#name)
                } else {
                    // Validate that every declared choice can actually be parsed into the target
                    // type, mirroring the generated test for custom default values.
                    if let Some(choices) = &arg.choices
                        && self.arg_default_testable(arg)
                    {
                        for choice in choices {
                            let raw = quote!(#private::OsStr::new(#choice));
                            let convert_test = self.build_convert(arg, raw, quote!(__cx));
                            unit_test.extend(quote! {
                                (#convert_test).unwrap();
                            });
                        }
                    }

                    let slot = quote!(#name);

                    if arg.required {
                        // If the argument is mandatory, but its intermediate value is `None`,
                        // raise an error.
                        if arg.wrapper_type == Some(WrapperType::Vec) {
                            quote! {
                                if #slot.is_empty() {
                                    return #private::Err(__cx.err_missing_arg(#idx));
                                } else {
                                    #slot
                                }
                            }
                        } else {
                            quote!((#slot).ok_or(__cx.err_missing_arg(#idx))?)
                        }
                    } else if let Some(default) = &arg.default {
                        match default {
                            DefaultValue::Default => {
                                quote!(#slot.unwrap_or_else(#private::Default::default))
                            }
                            DefaultValue::String(s) => {
                                // The specified string is a string literal and not parsed as an
                                // expression. This is to allow inclusion of the non-standard
                                // default value in generated `--help` output.
                                let raw = quote!(#private::OsStr::new(#s));

                                // Emit a unit test that ensures the specified string parses into
                                // the target type, using the same value conversion path as
                                // command-line arguments.
                                if self.arg_default_testable(arg) {
                                    let convert_test =
                                        self.build_convert(arg, raw.clone(), quote!(__cx));
                                    unit_test.extend(quote! {
                                        (#convert_test).unwrap();
                                    });
                                }

                                // Only convert the default value if the argument was not
                                // provided on the command line.
                                let convert =
                                    self.build_convert(arg, raw.clone(), quote!(&mut *__cx));
                                quote! {
                                    match #slot {
                                        #private::Some(__value) => __value,
                                        #private::None => (#convert)
                                            .map_err(|e| __cx.err_value(#raw, e, #idx))?,
                                    }
                                }
                            }
                        }
                    } else {
                        slot
                    }
                };

                if let Some(target) = &arg.inverse_of {
                    alive_fields.push(target.clone());
                }

                quote!(#name: #value)
            })
            .chain(variant.args.subcommand.as_ref().map(|cmd| {
                let name = &cmd.ident;
                if cmd.is_optional {
                    quote!(#name: #name)
                } else {
                    quote!(#name: #name.ok_or(__cx.err_missing_subcommand())?)
                }
            }))
            .collect::<Vec<_>>();

        let alive = if alive_fields.is_empty() {
            TokenStream2::new()
        } else {
            quote! {
                // Mark all fields as used.
                if let #varname { #(#alive_fields,)* .. } = &__out {
                    #(let _ = #alive_fields;)*
                }
            }
        };

        quote! {
            let __out = #varname {
                #(#fields),*
            };

            #alive

            __out
        }
    }

    fn build_command_desc(&self) -> syn::Result<TokenStream2> {
        let Some(canonical_name) = self
            .input
            .canonical_name
            .as_deref()
            .or_else(|| self.meta.canonical_name())
        else {
            return Err(syn::Error::new(
                self.input.ident.span(),
                "`CARGO_BIN_NAME` and `CARGO_PKG_NAME` are unset; \
                 `#[larpa(name = \"…\")]` is required on this type",
            ));
        };

        let private = &self.private;
        let description = match self
            .input
            .description
            .as_deref()
            .or(self.meta.pkg_description.as_deref())
        {
            Some(desc) => &self.some(desc),
            None => self.none(),
        };
        let version = match &self.input.version {
            Some(v) => &self.some(v),
            None => match &self.meta.pkg_version {
                Some(v) => &self.some(v),
                None => self.none(),
            },
        };
        let authors = match &self.meta.pkg_authors {
            Some(auth) => &self.some(auth),
            None => self.none(),
        };
        let license = match &self.input.license {
            Some(lic) => &self.some(lic),
            None => self.none(),
        };
        let homepage = match &self.input.homepage {
            Some(v) => &self.some(v),
            None => self.none(),
        };
        let repository = match &self.input.repository {
            Some(v) => &self.some(v),
            None => self.none(),
        };
        let version_formatter = match &self.input.version_fmt {
            Some(fmt) => {
                let fmt = fmt.to_token_stream();
                quote!(#private::Some(#fmt))
            }
            None => quote!(#private::None),
        };

        // Only the top-level command gets this metadata; subcommands would just duplicate the
        // static data.
        let info = quote! {
            #private::Some(&#private::CommandInfo {
                version: #version,
                authors: #authors,
                license: #license,
                homepage: #homepage,
                repository: #repository,
                version_formatter: #version_formatter,
            })
        };

        let common = if self.input.is_enum {
            let args = match &self.input.enum_help_arg {
                Some(arg) => {
                    let arg = self.build_arg_desc(arg);
                    quote!(&[#arg])
                }
                None => quote!(&[]),
            };

            quote! {
                args: #args,
                subcommand_optional: false,
                subcommands: #private::Some(&<Self as #private::Subcommands>::ENUM_DESC),
            }
        } else {
            self.build_desc_common(&self.input.variants[0])
        };

        Ok(quote! {
            #private::command_desc(#private::CommandDescImpl(&#private::CommandDescInner {
                canonical_name: #canonical_name,
                description: #description,
                #common
                info: #info,
            }))
        })
    }

    fn build_enum_desc(&self) -> TokenStream2 {
        assert!(self.input.is_enum);

        let private = &self.private;
        let mut descs = self
            .input
            .variants
            .iter()
            .map(|v| self.build_subcommand_desc(v))
            .collect::<Vec<_>>();
        if self.input.auto_help_subcommand {
            descs.push(self.build_help_subcommand_desc());
        }

        let has_fallback = self.input.fallback_variant.is_some();
        let discover_subcommands = if let Some(var) = &self.input.fallback_variant {
            match &var.discovery {
                Some(DiscoveryFn::Custom(path)) => quote!(#private::Some(#path)),
                Some(DiscoveryFn::Default) => {
                    quote!(#private::Some(#private::discover::discover_subcommands))
                }
                None => quote!(#private::None),
            }
        } else {
            quote!(#private::None)
        };

        quote! {
            #private::SubcommandEnumDesc {
                has_fallback: #has_fallback,
                discover_subcommands: #discover_subcommands,
                subcommands: &[ #(#private::subcommand_desc(#descs)),* ],
            }
        }
    }

    fn build_subcommand_desc(&self, variant: &Variant) -> TokenStream2 {
        let description = match variant.description.as_deref() {
            Some(desc) => &self.some(desc),
            None => self.none(),
        };

        let name = &variant.subcommand_name;

        let common = self.build_desc_common(variant);
        let private = &self.private;
        quote! {
            #private::CommandDescImpl(&#private::CommandDescInner {
                canonical_name: #name,
                description: #description,
                #common
                info: #private::None,
            })
        }
    }

    /// Builds the descriptor for the synthetic `help` subcommand.
    fn build_help_subcommand_desc(&self) -> TokenStream2 {
        let private = &self.private;
        let description = self.some("Print help information.");
        quote! {
            #private::CommandDescImpl(&#private::CommandDescInner {
                canonical_name: "help",
                description: #description,
                args: &[],
                subcommand_optional: false,
                subcommands: #private::None,
                info: #private::None,
            })
        }
    }

    /// Builds the `CommandDescInner` fields common to subcommands and top-level commands.
    fn build_desc_common(&self, variant: &Variant) -> TokenStream2 {
        let private = &self.private;

        if let VariantKind::Wrapped(ty) = &variant.kind {
            // Take the fields from the wrapped `Command`.
            return quote! {
                args: const { #private::command_desc_impl(<#ty as #private::Command>::DESC).0.args },
                subcommand_optional: const { #private::command_desc_impl(<#ty as #private::Command>::DESC).0.subcommand_optional },
                subcommands: const { #private::command_desc_impl(<#ty as #private::Command>::DESC).0.subcommands },
            };
        }

        let args = self.build_args(variant);

        let mut subcommand_optional = false;
        let subcommands = match &variant.args.subcommand {
            Some(SubcommandField {
                cmd_type,
                is_optional,
                ..
            }) => {
                subcommand_optional = *is_optional;
                quote! {
                    #private::Some(&<#cmd_type as #private::Subcommands>::ENUM_DESC)
                }
            }
            None => quote!(#private::None),
        };

        quote! {
            args: #args,
            subcommand_optional: #subcommand_optional,
            subcommands: #subcommands,
        }
    }

    /// Builds the expression for the argument list of a variant.
    fn build_args(&self, variant: &Variant) -> TokenStream2 {
        let user_args = &variant.args.user_args;
        let synth_args = &variant.args.synth_args;

        let descs = user_args
            .iter()
            .chain(synth_args.iter())
            .map(|arg| self.build_arg_desc(arg))
            .collect::<Vec<_>>();

        quote!(&[ #(#descs),* ])
    }

    fn build_arg_desc(&self, arg: &Arg) -> TokenStream2 {
        let private = &self.private;
        let description = match arg.description.as_deref() {
            Some(desc) => &self.some(desc),
            None => self.none(),
        };
        let short = match arg.short() {
            Some(short) => &self.some(short),
            None => self.none(),
        };
        let long = match arg.long() {
            Some(long) => &self.some(long),
            None => self.none(),
        };
        let value_name = if arg.is_flag() {
            self.none()
        } else {
            &self.some(&arg.value_name)
        };
        let custom_default = if let Some(DefaultValue::String(s)) = &arg.default {
            &self.some(s)
        } else {
            self.none()
        };

        let choices = arg
            .choices
            .as_ref()
            .map(|choices| {
                // If `#[larpa(choices = […])]` is used, prefer that.
                self.some(quote!(|| &[ #(#choices),* ]))
            })
            .unwrap_or_else(|| {
                if arg.is_flag() {
                    self.none().clone()
                } else {
                    // Otherwise, use the choices from the type's `ArgValue` impl, if any.
                    let inner_ty = &arg.inner_type;
                    self.some(quote!(|| (&&&&#private::Converter::<#inner_ty>::new()).choices()))
                }
            });
        let optional = arg.is_optional();
        let repeating = arg.repeating;

        let source = match arg.source {
            ArgSource::User => quote!( #private::ArgSource::User ),
            ArgSource::AutoHelp => quote!( #private::ArgSource::AutoHelp ),
        };
        quote! {
            #private::argument_desc(#private::ArgumentDescImpl {
                description: #description,
                name: #private::argument_name(#private::ArgumentNameImpl {
                    short: #short,
                    long: #long,
                    value_name: #value_name,
                }),
                custom_default: #custom_default,
                choices: #choices,
                optional: #optional,
                repeating: #repeating,
                source: #source,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Metadata;

    fn all_args_default_testable(input: TokenStream2) -> bool {
        let input: syn::DeriveInput = syn::parse2(input).unwrap();
        let mut cx = Context::default();
        let input = Input::parse(&mut cx, &input).unwrap();
        let meta = Metadata::get();
        let cg = Codegen::new(&cx, &input, &meta);
        input
            .variants
            .iter()
            .flat_map(|v| &v.args.user_args)
            .all(|arg| cg.arg_default_testable(arg))
    }

    #[test]
    fn default_testable() {
        assert!(all_args_default_testable(quote! {
            struct MyCmd<'a, T, const N: usize>;
        }));
        assert!(all_args_default_testable(quote! {
            struct MyCmd<'a, T, const N: usize> {
                count: u8,
                list: Vec<&'static str>,
            }
        }));

        // Usage of any generic parameter should not be testable.
        assert!(!all_args_default_testable(quote! {
            struct MyCmd<'a, T, const N: usize> {
                value: T,
            }
        }));
        assert!(!all_args_default_testable(quote! {
            struct MyCmd<'a, T, const N: usize> {
                list: Vec<&'a str>,
            }
        }));
        assert!(!all_args_default_testable(quote! {
            struct MyCmd<'a, T, const N: usize> {
                array: [u8; N],
            }
        }));
        assert!(!all_args_default_testable(quote! {
            struct MyCmd<'a, T, const N: usize> {
                this: Box<Self>,
            }
        }));
        assert!(!all_args_default_testable(quote! {
            struct MyCmd {
                this: Box<Self>,
            }
        }));

        // `parse_fn` can also mention generics to make the default conversion non-testable
        assert!(!all_args_default_testable(quote! {
            struct MyCmd {
                #[larpa(parse_fn = "parse_hex::<Self>")]
                n: u8,
            }
        }));
    }
}
