//! `#[device_code(tables = T)]`: on an inherent `impl` of the device, expands each of its `#[function]` and
//! `#[reaction]` methods (so that their specifications take the `tables: &T` their index expressions are written
//! against) and adds, to the same `impl`, one index constant per function and per reaction in source order
//! (`const CURRENT: FunctionIndex`), `declare_code`, which adds every specification to a shape builder, and
//! `evaluate_function` and `run_reaction`, which call the unpacking of the function or reaction at an index. An
//! index that names none is a `Fault`, never a panic. Every path it writes starts at `::piperine_abi` or `::core`.
//!
//! Data path: the attribute and the `impl` → `DeviceCodeExpansion::parse` (the tables type, each code method
//! expanded by `FunctionExpansion` or `ReactionExpansion`) → `DeviceCodeExpansion::expand` → the `impl` with
//! its methods expanded and the four additions.

use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::ext::IdentExt;
use syn::spanned::Spanned;
use syn::{Attribute, Ident, ImplItem, ImplItemFn, ItemImpl, Meta, Type};

use crate::arguments::{AttributeArguments, AttributeName};
use crate::function::FunctionExpansion;
use crate::reaction::ReactionExpansion;

/// Which kind of code a method is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CodeKind {
    /// A `#[function]` method.
    Function,
    /// A `#[reaction]` method.
    Reaction,
}

impl CodeKind {
    /// The kind a method's attribute makes it, if it is one of the two.
    fn of(attribute: &Attribute) -> Option<Self> {
        let name = attribute.path().get_ident()?;
        if name == "function" {
            Some(Self::Function)
        } else if name == "reaction" {
            Some(Self::Reaction)
        } else {
            None
        }
    }
}

/// A `#[device_code]` impl, read: the impl with its code methods expanded, and the code methods in order.
#[derive(Clone, Debug)]
pub struct DeviceCodeExpansion {
    shell: ItemImpl,
    tables: Option<Type>,
    methods: Vec<CodeMethod>,
}

/// One method of the impl that is a function or a reaction: its name, its kind and what its expansion adds.
#[derive(Clone, Debug)]
struct CodeMethod {
    name: Ident,
    kind: CodeKind,
}

impl DeviceCodeExpansion {
    /// Reads the `impl` `item` under the arguments `attribute` (`tables = T`). Whatever is not an inherent `impl`
    /// is refused, and so is every error of a method's own expansion, at its token.
    pub fn parse(attribute: TokenStream, item: TokenStream) -> syn::Result<Self> {
        let arguments = AttributeArguments::parse(AttributeName::DeviceCode, attribute)?;
        let tables = match arguments.field("tables") {
            Some(written) => Some(syn::parse2::<Type>(quote!(#written)).map_err(|_| syn::Error::new(written.span(), "`tables` is a type: tables = ResistorTables"))?),
            None => None,
        };
        let mut shell: ItemImpl =
            syn::parse2(item).map_err(|error| syn::Error::new(error.span(), "#[device_code] is on an inherent impl block of the device"))?;
        if let Some((_, path, _)) = &shell.trait_ {
            return Err(syn::Error::new(path.span(), "#[device_code] is on an inherent impl block of the device, not on a trait implementation"));
        }
        let mut methods = Vec::new();
        let mut items = Vec::new();
        for item in std::mem::take(&mut shell.items) {
            items.push(Self::expanded(item, &tables, &mut methods)?);
        }
        shell.items = items;
        Ok(Self { shell, tables, methods })
    }

    /// The tokens of an attribute call: the expansion, or the error with the author's impl.
    pub fn expand_or_refuse(attribute: TokenStream, item: TokenStream) -> TokenStream {
        match Self::parse(attribute, item.clone()) {
            Ok(expansion) => expansion.expand(),
            Err(error) => {
                let refused = error.to_compile_error();
                quote!(#refused #item)
            }
        }
    }

    /// The impl with its methods expanded and the index constants, `declare_code`, `evaluate_function` and
    /// `run_reaction` added to it.
    pub fn expand(&self) -> TokenStream {
        let mut shell = self.shell.clone();
        let additions = [self.constants(), self.declare_code(), self.evaluate_function(), self.run_reaction()];
        shell.items.extend(additions.into_iter().map(ImplItem::Verbatim));
        quote!(#shell)
    }

    /// The item `item`: a code method becomes its expansion, anything else stays as written.
    fn expanded(item: ImplItem, tables: &Option<Type>, methods: &mut Vec<CodeMethod>) -> syn::Result<ImplItem> {
        let ImplItem::Fn(mut method) = item else { return Ok(item) };
        let Some((position, kind)) = method.attrs.iter().enumerate().find_map(|(position, attribute)| CodeKind::of(attribute).map(|kind| (position, kind))) else {
            return Ok(ImplItem::Fn(method));
        };
        let attribute = method.attrs.remove(position);
        let arguments = match &attribute.meta {
            Meta::List(list) => list.tokens.clone(),
            _ => TokenStream::new(),
        };
        methods.push(CodeMethod { name: method.sig.ident.clone(), kind });
        Ok(ImplItem::Verbatim(Self::expansion_of(kind, arguments, &method, tables)?))
    }

    /// The expansion of the method `method` as a `kind`.
    fn expansion_of(kind: CodeKind, arguments: TokenStream, method: &ImplItemFn, tables: &Option<Type>) -> syn::Result<TokenStream> {
        let written = quote!(#method);
        match kind {
            CodeKind::Function => Ok(FunctionExpansion::parse_in(arguments, written, tables.clone())?.expand()),
            CodeKind::Reaction => Ok(ReactionExpansion::parse_in(arguments, written, tables.clone())?.expand()),
        }
    }

    /// The methods of one kind, in source order.
    fn of_kind(&self, kind: CodeKind) -> impl Iterator<Item = &CodeMethod> {
        self.methods.iter().filter(move |method| method.kind == kind)
    }

    /// One index constant per function and per reaction: the position of its specification in its table.
    fn constants(&self) -> TokenStream {
        let functions = self.of_kind(CodeKind::Function).enumerate().map(|(position, method)| {
            Self::constant(method, position, quote!(FunctionIndex), "functions")
        });
        let reactions = self.of_kind(CodeKind::Reaction).enumerate().map(|(position, method)| {
            Self::constant(method, position, quote!(ReactionIndex), "reactions")
        });
        quote!(#(#functions)* #(#reactions)*)
    }

    /// `const NAME: <index type> = <index type>::at(position);`, its name the method's in upper case.
    fn constant(method: &CodeMethod, position: usize, index: TokenStream, table: &str) -> TokenStream {
        let name = Ident::new(&method.name.unraw().to_string().to_uppercase(), method.name.span());
        let position = u32::try_from(position).unwrap_or(u32::MAX);
        let documentation = format!(" The position of `{}` in the {table} of the shape.", method.name.unraw());
        quote! {
            #[doc = #documentation]
            const #name: ::piperine_abi::shape::index::#index = ::piperine_abi::shape::index::#index::at(#position);
        }
    }

    /// `declare_code`: adds every specification, functions first, each in source order, to a shape builder.
    fn declare_code(&self) -> TokenStream {
        let argument = self.tables.as_ref().map(|_| quote!(tables));
        let functions = self.of_kind(CodeKind::Function).map(|method| {
            let specification = format_ident!("{}_specification", method.name.unraw());
            quote!(shape.function(Self::#specification(#argument));)
        });
        let reactions = self.of_kind(CodeKind::Reaction).map(|method| {
            let specification = format_ident!("{}_specification", method.name.unraw());
            quote!(shape.reaction(Self::#specification(#argument));)
        });
        let parameter = self.tables.as_ref().map(|tables| quote!(, tables: &#tables));
        quote! {
            /// Adds the code of the device to `shape`.
            fn declare_code(shape: &mut ::piperine_abi::shape::builder::ShapeBuilder #parameter) {
                #(#functions)*
                #(#reactions)*
            }
        }
    }

    /// `evaluate_function`: calls the unpacking of the function at an index; an index that names none is a fault.
    fn evaluate_function(&self) -> TokenStream {
        let arms = self.of_kind(CodeKind::Function).map(|method| Self::arm(method));
        quote! {
            /// Runs the function at `function`; an index that names none is a fault.
            fn evaluate_function(&self, function: ::piperine_abi::shape::index::FunctionIndex, frame: &mut ::piperine_abi::lens::FunctionFrameLens<'_>)
                -> ::core::result::Result<(), ::piperine_abi::device::Fault> {
                match function {
                    #(#arms)*
                    other => ::core::result::Result::Err(::piperine_abi::device::Fault::unknown_function(other)),
                }
            }
        }
    }

    /// `run_reaction`: calls the unpacking of the reaction at an index; an index that names none is a fault.
    fn run_reaction(&self) -> TokenStream {
        let arms = self.of_kind(CodeKind::Reaction).map(|method| Self::arm(method));
        quote! {
            /// Runs the reaction at `reaction`; an index that names none is a fault.
            fn run_reaction(&self, reaction: ::piperine_abi::shape::index::ReactionIndex, frame: &mut ::piperine_abi::lens::ReactionFrameLens<'_>)
                -> ::core::result::Result<::piperine_abi::device::ReactionOutcome, ::piperine_abi::device::Fault> {
                match reaction {
                    #(#arms)*
                    other => ::core::result::Result::Err(::piperine_abi::device::Fault::unknown_reaction(other)),
                }
            }
        }
    }

    /// `Self::NAME => self.<method>_from_frame(frame),`.
    fn arm(method: &CodeMethod) -> TokenStream {
        let name = Ident::new(&method.name.unraw().to_string().to_uppercase(), method.name.span());
        let unpacking = format_ident!("{}_from_frame", method.name.unraw());
        quote!(Self::#name => self.#unpacking(frame),)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::expansion_golden::{ExpansionAudit, ExpansionGolden};

    /// An impl written as source, read by the expansion.
    struct Written;

    impl Written {
        /// The tokens of `source`.
        fn tokens(source: &str) -> TokenStream {
            source.parse().expect("tokens")
        }

        /// The message, line and column (from one) of the error the impl `source` is refused with.
        fn refused_at(attribute: &str, source: &str) -> (String, usize, usize) {
            let error = DeviceCodeExpansion::parse(Self::tokens(attribute), Self::tokens(source)).expect_err("the impl is refused");
            let start = error.span().start();
            (error.to_string(), start.line, start.column + 1)
        }
    }

    /// Two functions and one reaction.
    const GATE: &str = r#"
        impl Gate {
            /// The level of the inputs.
            #[function]
            fn level(
                &self,
                #[read(discrete_pin_value(tables.a))] a: u8,
                #[write(discrete_pin_value(tables.y))] y: &mut u8,
            ) -> Result<(), Fault> {
                *y = a;
                Ok(())
            }

            /// A constant that is no code.
            const WIDTH: usize = 1;

            #[function(name = "edge")]
            fn change(
                &self,
                #[read(discrete_pin_changed(tables.a))] changed: u8,
                #[write(event_pin_fired(tables.rise))] rise: &mut u8,
            ) -> Result<(), Fault> {
                *rise = changed;
                Ok(())
            }

            /// Counts the rising edges.
            #[reaction(triggering_events(tables.rise))]
            fn count(
                &self,
                #[read(discrete_pin_value(tables.a))] a: u8,
                #[commit_site(discrete_pin_value(tables.y), length = 1)] y: CommitSiteHandle<'_, '_>,
            ) -> Result<ReactionOutcome, Fault> {
                y.commit(&a, 0.0)?;
                Ok(ReactionOutcome::Continue)
            }
        }
    "#;

    #[test]
    fn the_expansion_of_an_impl_with_two_functions_and_a_reaction_equals_its_golden_and_passes_the_audit() {
        let expansion = DeviceCodeExpansion::parse(Written::tokens("tables = GateTables"), Written::tokens(GATE)).expect("read").expand();
        assert_eq!(ExpansionGolden::of_the_crate().compare("device_code_gate", &expansion), Ok(()));
        let audit = ExpansionAudit::of(&Written::tokens(GATE)).expect("the author's impl");
        assert_eq!(audit.violations(&expansion), Ok(Vec::new()));
    }

    #[test]
    fn the_index_constants_count_functions_and_reactions_apart_in_source_order() {
        let expansion = DeviceCodeExpansion::parse(Written::tokens("tables = GateTables"), Written::tokens(GATE)).expect("read").expand().to_string();
        for expected in ["const LEVEL : :: piperine_abi :: shape :: index :: FunctionIndex = :: piperine_abi :: shape :: index :: FunctionIndex :: at (0u32)",
            "const CHANGE : :: piperine_abi :: shape :: index :: FunctionIndex = :: piperine_abi :: shape :: index :: FunctionIndex :: at (1u32)",
            "const COUNT : :: piperine_abi :: shape :: index :: ReactionIndex = :: piperine_abi :: shape :: index :: ReactionIndex :: at (0u32)"] {
            assert!(expansion.contains(expected), "`{expected}` not in {expansion}");
        }
        assert!(expansion.contains("const WIDTH : usize = 1 ;"), "the author's constant stays");
    }

    #[test]
    fn a_device_without_tables_declares_its_code_from_nothing() {
        let source = "impl Gate { #[function] fn level(&self, #[write(term_value(Self::I))] i: &mut f64) -> Result<(), Fault> { Ok(()) } }";
        let expansion = DeviceCodeExpansion::parse(TokenStream::new(), Written::tokens(source)).expect("read").expand().to_string();
        assert!(expansion.contains("fn level_specification () ->"), "{expansion}");
        assert!(expansion.contains("fn declare_code (shape : & mut :: piperine_abi :: shape :: builder :: ShapeBuilder) { shape . function (Self :: level_specification ()) ;"), "{expansion}");
    }

    #[test]
    fn an_index_that_names_no_code_is_a_fault_arm_not_a_panic() {
        let expansion = DeviceCodeExpansion::parse(Written::tokens("tables = GateTables"), Written::tokens(GATE)).expect("read").expand().to_string();
        assert!(expansion.contains("other => :: core :: result :: Result :: Err (:: piperine_abi :: device :: Fault :: unknown_function (other))"));
        assert!(expansion.contains("other => :: core :: result :: Result :: Err (:: piperine_abi :: device :: Fault :: unknown_reaction (other))"));
        assert!(!expansion.contains("panic") && !expansion.contains("unreachable") && !expansion.contains("unwrap"));
    }

    #[test]
    fn what_is_not_an_inherent_impl_is_refused_at_what_makes_it_so() {
        assert_eq!(Written::refused_at("", "impl DeviceImplementation for Gate { }").0, "#[device_code] is on an inherent impl block of the device, not on a trait implementation");
        assert_eq!(Written::refused_at("", "struct Gate;").0, "#[device_code] is on an inherent impl block of the device");
        assert_eq!(Written::refused_at("tables = 3", "impl Gate { }").0, "`tables` is a type: tables = ResistorTables");
    }

    #[test]
    fn an_error_of_a_method_is_refused_at_its_own_token() {
        let source = "impl Gate {\n  #[function]\n  fn level(&self,\n     a: u8) -> Result<(), Fault> { Ok(()) }\n}";
        let message = "`a` is neither read nor written: add #[read(...)], #[write(...)], #[partials(...)] or #[commit_site(...)]";
        assert_eq!(Written::refused_at("", source), (message.to_string(), 4, 6));
    }

    #[test]
    fn a_refused_impl_is_emitted_with_its_error() {
        let refused = DeviceCodeExpansion::expand_or_refuse(TokenStream::new(), Written::tokens("impl DeviceImplementation for Gate { }")).to_string();
        assert!(refused.contains("compile_error") && refused.contains("impl DeviceImplementation for Gate"), "{refused}");
    }
}
