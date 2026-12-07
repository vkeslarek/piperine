//! `#[function]`: on a method of the device, adds the function's specification and the unpacking of its frame.
//! Each parameter after `&self` carries one ABI attribute; a `#[read(<aspect>(<index>))]` parameter is taken by
//! value and is the next entry of the function's reads (position is order). The expansion is the author's method
//! without the parameter attributes, then `<method>_specification`, which declares each read in parameter order
//! with the parameter's Rust type, and `<method>_from_frame`, which reads each from the frame by copy and calls
//! the method. Every path it writes starts at `::piperine_abi` or `::core`.
//!
//! Data path: the attribute and the method → `FunctionExpansion::parse` (the arguments of `#[function]`, the
//! method checked to be a plain `&self` method returning `Result<(), Fault>`, one `ReadParameter` per parameter)
//! → `FunctionExpansion::expand` → the method and its two companions.

use proc_macro2::{Span, TokenStream};
use quote::{format_ident, quote};
use syn::ext::IdentExt;
use syn::spanned::Spanned;
use syn::{Attribute, FnArg, GenericArgument, Ident, ImplItemFn, LitStr, Meta, Pat, PathArguments, ReturnType, Type};

use crate::arguments::{AttributeArguments, AttributeName};
use crate::authoring_error::{AuthoringError, ParameterMode, ReturnKind};
use crate::origin::OriginStamp;

/// The attributes that make a parameter of a function or a reaction one entry of one of its lists.
const PARAMETER_ATTRIBUTES: [AttributeName; 4] = [AttributeName::Read, AttributeName::Write, AttributeName::Partials, AttributeName::CommitSite];

/// A `#[function]` method, read: the author's method without its parameter attributes, the function's name and
/// where it was declared, and its reads in parameter order.
#[derive(Clone, Debug)]
pub struct FunctionExpansion {
    item: ImplItemFn,
    name: String,
    declared_at: Span,
    owns_limit_correction: bool,
    reads: Vec<ReadParameter>,
}

/// One `#[read]` parameter: its name, its Rust type, the `Read` it declares, and whether it is a whole array.
#[derive(Clone, Debug)]
struct ReadParameter {
    name: Ident,
    value_type: Type,
    read: TokenStream,
    whole_array: bool,
}

impl FunctionExpansion {
    /// Reads the method `item` under the arguments `attribute` (`name = "…"`, `owns_limit_correction`). A method
    /// that is not a plain `&self` method (E9), a return type other than `Result<(), Fault>` (E8), a parameter
    /// with no ABI attribute (E1) or two (E2), and a read taken by reference (E5) are refused at the offending
    /// token.
    pub fn parse(attribute: TokenStream, item: TokenStream) -> syn::Result<Self> {
        let arguments = AttributeArguments::parse(AttributeName::Function, attribute)?;
        let mut item: ImplItemFn =
            syn::parse2(item).map_err(|error| syn::Error::new(error.span(), "#[function] is on a method of the device"))?;
        FunctionSignature::check(&item)?;
        let name = match arguments.field("name") {
            Some(written) => syn::parse2::<LitStr>(quote!(#written))
                .map_err(|_| syn::Error::new(written.span(), "`name` is a string literal: name = \"…\""))?
                .value(),
            None => item.sig.ident.unraw().to_string(),
        };
        let mut reads = Vec::new();
        for argument in item.sig.inputs.iter_mut() {
            if let FnArg::Typed(parameter) = argument {
                let attribute = ParameterAttribute::take(parameter)?;
                reads.push(ReadParameter::read(parameter, &attribute)?);
            }
        }
        let declared_at = item.sig.ident.span();
        Ok(Self { item, name, declared_at, owns_limit_correction: arguments.has_flag("owns_limit_correction"), reads })
    }

    /// The tokens of an attribute call: the expansion, or the error with the author's method.
    pub fn expand_or_refuse(attribute: TokenStream, item: TokenStream) -> TokenStream {
        match Self::parse(attribute, item.clone()) {
            Ok(expansion) => expansion.expand(),
            Err(error) => {
                let refused = error.to_compile_error();
                quote!(#refused #item)
            }
        }
    }

    /// The author's method without its parameter attributes, its specification and the unpacking of its frame.
    pub fn expand(&self) -> TokenStream {
        let item = &self.item;
        let specification = self.specification();
        let from_frame = self.from_frame();
        quote! {
            #item
            #specification
            #from_frame
        }
    }

    /// `<method>_specification`: the function's name and origin, and each read in parameter order.
    fn specification(&self) -> TokenStream {
        let method = &self.item.sig.ident;
        let visibility = &self.item.vis;
        let name = &self.name;
        let origin = OriginStamp::of(self.declared_at).expression();
        let specification = Self::specification_variable();
        let reads = self.reads.iter().map(|read| read.declaration(&specification));
        let documentation = format!(" What `{}` reads, writes and differentiates.", method.unraw());
        let correction = self.owns_limit_correction.then(|| quote!(#specification.owns_limit_correction();));
        let function = format_ident!("{}_specification", method.unraw());
        quote! {
            #[doc = #documentation]
            #visibility fn #function() -> ::piperine_abi::shape::specification::FunctionSpecification<'static> {
                let mut #specification = ::piperine_abi::shape::specification::FunctionSpecification::new(#name).origin(#origin);
                #(#reads)*
                #correction
                #specification
            }
        }
    }

    /// `<method>_from_frame`: each read taken from the frame by copy, in parameter order, and the method called.
    fn from_frame(&self) -> TokenStream {
        let method = &self.item.sig.ident;
        let visibility = &self.item.vis;
        let frame = Ident::new("frame", Span::mixed_site());
        let frame_reads = self.reads.iter().enumerate().map(|(position, read)| read.frame_read(&frame, position));
        let names = self.reads.iter().map(|read| &read.name);
        let documentation = format!(" Unpacks the frame of `{}` and calls it.", method.unraw());
        let function = format_ident!("{}_from_frame", method.unraw());
        quote! {
            #[doc = #documentation]
            #visibility fn #function(&self, #frame: &mut ::piperine_abi::lens::FunctionFrameLens<'_>) -> ::core::result::Result<(), ::piperine_abi::device::Fault> {
                #(#frame_reads)*
                self.#method(#(#names),*)
            }
        }
    }

    /// The specification being built, named so that no parameter of the author's can shadow it.
    fn specification_variable() -> Ident {
        Ident::new("specification", Span::mixed_site())
    }
}

/// The checks of a method's signature that `rustc` cannot make for the attribute.
struct FunctionSignature;

impl FunctionSignature {
    /// A plain method (E9) that returns `Result<(), Fault>` (E8).
    fn check(item: &ImplItemFn) -> syn::Result<()> {
        Self::plain(item)?;
        Self::returns_unit_result(&item.sig.output, item.sig.paren_token.span.close())
    }

    /// No `async`, no `unsafe`, no generic and a `&self` receiver: else E9, at the offending token.
    fn plain(item: &ImplItemFn) -> syn::Result<()> {
        let signature = &item.sig;
        let refused = |span: Span| AuthoringError::NotAPlainMethod { span }.to_parse_error();
        if let Some(token) = &signature.asyncness {
            return Err(refused(token.span));
        }
        if let Some(token) = &signature.unsafety {
            return Err(refused(token.span));
        }
        if !signature.generics.params.is_empty() || signature.generics.where_clause.is_some() {
            return Err(refused(signature.generics.span()));
        }
        match signature.receiver() {
            Some(receiver) if receiver.reference.is_some() && receiver.mutability.is_none() && receiver.colon_token.is_none() => Ok(()),
            Some(receiver) => Err(refused(receiver.span())),
            None => Err(refused(signature.ident.span())),
        }
    }

    /// The return type `Result<(), Fault>`, written with any path to either: else E8, at the return type (or, when
    /// none is written, just after the parameters).
    fn returns_unit_result(output: &ReturnType, after_parameters: Span) -> syn::Result<()> {
        let refused = |span: Span| AuthoringError::WrongReturnType { kind: ReturnKind::Function, span }.to_parse_error();
        let ReturnType::Type(_, written) = output else {
            return Err(refused(after_parameters));
        };
        match Self::result_arguments(written) {
            Some([Type::Tuple(unit), fault]) if unit.elems.is_empty() && Self::last_segment_is(&fault, "Fault") => Ok(()),
            _ => Err(refused(written.span())),
        }
    }

    /// The two type arguments of a `Result<A, B>`, if `written` is one.
    fn result_arguments(written: &Type) -> Option<[Type; 2]> {
        let Type::Path(path) = written else { return None };
        let last = path.path.segments.last()?;
        let PathArguments::AngleBracketed(arguments) = &last.arguments else { return None };
        let types: Vec<Type> = arguments
            .args
            .iter()
            .filter_map(|argument| match argument {
                GenericArgument::Type(value) => Some(value.clone()),
                _ => None,
            })
            .collect();
        (last.ident == "Result").then_some(())?;
        types.try_into().ok()
    }

    /// Whether `written` is a path whose last segment is `name`.
    fn last_segment_is(written: &Type, name: &str) -> bool {
        matches!(written, Type::Path(path) if path.path.segments.last().is_some_and(|segment| segment.ident == name))
    }
}

/// The one ABI attribute of a parameter, taken out of its attributes.
struct ParameterAttribute {
    attribute: Attribute,
    role: AttributeName,
}

impl ParameterAttribute {
    /// Takes the one ABI attribute out of the parameter's attributes; the other attributes stay. No ABI attribute
    /// is E1, at the parameter's name; two are E2, at the second.
    fn take(parameter: &mut syn::PatType) -> syn::Result<Self> {
        let (abi, others): (Vec<Attribute>, Vec<Attribute>) = parameter.attrs.drain(..).partition(|attribute| Self::role_of(attribute).is_some());
        parameter.attrs = others;
        let name = ReadParameter::name_text(&parameter.pat);
        match abi.as_slice() {
            [] => Err(AuthoringError::ParameterWithoutAttribute { name, span: parameter.pat.span() }.to_parse_error()),
            [attribute] => {
                let role = Self::role_of(attribute).ok_or_else(|| syn::Error::new(attribute.span(), "not an ABI attribute"))?;
                Ok(Self { attribute: attribute.clone(), role })
            }
            [_, second, ..] => Err(AuthoringError::ParameterWithTwoAttributes { name, span: second.span() }.to_parse_error()),
        }
    }

    /// The ABI attribute an attribute is, if it is one of the four of a parameter.
    fn role_of(attribute: &Attribute) -> Option<AttributeName> {
        let named = AttributeName::named(&attribute.path().get_ident()?.to_string())?;
        PARAMETER_ATTRIBUTES.contains(&named).then_some(named)
    }

    /// The arguments of the attribute: none when it is bare, the tokens inside its parentheses otherwise.
    fn arguments(&self) -> syn::Result<AttributeArguments> {
        let tokens = match &self.attribute.meta {
            Meta::Path(_) => TokenStream::new(),
            Meta::List(list) => list.tokens.clone(),
            Meta::NameValue(value) => {
                let name = self.role.name();
                return Err(syn::Error::new(value.eq_token.span, format!("#[{name}] takes its keys in parentheses: #[{name}(...)]")));
            }
        };
        AttributeArguments::parse(self.role, tokens)
    }
}

impl ReadParameter {
    /// The read the parameter declares. A commit site in a function is E6; a write and a gradient are refused by
    /// name until their expansion is written; a read by reference is E5, at its type.
    fn read(parameter: &syn::PatType, attribute: &ParameterAttribute) -> syn::Result<Self> {
        match attribute.role {
            AttributeName::Read => {}
            AttributeName::CommitSite => return Err(AuthoringError::MisplacedAttribute { span: attribute.attribute.span() }.to_parse_error()),
            other => {
                return Err(syn::Error::new(attribute.attribute.span(), format!("#[{}] on a function parameter is not supported yet", other.name())));
            }
        }
        if let Type::Reference(reference) = parameter.ty.as_ref() {
            return Err(AuthoringError::WrongParameterMode { mode: ParameterMode::ReadIsReference, span: reference.span() }.to_parse_error());
        }
        let Pat::Ident(pattern) = parameter.pat.as_ref() else {
            return Err(syn::Error::new(parameter.pat.span(), "a parameter of an ABI function is a name"));
        };
        let arguments = attribute.arguments()?;
        let Some((aspect, index)) = arguments.aspect() else {
            return Err(syn::Error::new(attribute.attribute.span(), "a read names its aspect: #[read(<aspect>(<index>))]"));
        };
        let whole_array = arguments.has_flag("whole_array");
        let element = match (arguments.field("element"), whole_array) {
            (Some(element), false) => quote!(.element(#element)),
            (Some(element), true) => return Err(syn::Error::new(element.span(), "a read is of one element or of the whole array, not both")),
            (None, _) => TokenStream::new(),
        };
        let read = quote!(::piperine_abi::shape::specification::Read::#aspect(#index) #element);
        Ok(Self { name: pattern.ident.clone(), value_type: parameter.ty.as_ref().clone(), read, whole_array })
    }

    /// The name of a parameter's pattern, as an error names it.
    fn name_text(pattern: &Pat) -> String {
        match pattern {
            Pat::Ident(pattern) => pattern.ident.unraw().to_string(),
            other => quote!(#other).to_string(),
        }
    }

    /// The statement of `<method>_specification` that declares this read.
    fn declaration(&self, specification: &Ident) -> TokenStream {
        let read = &self.read;
        let value_type = &self.value_type;
        if self.whole_array {
            quote!(#specification.read_array(#read);)
        } else {
            quote!(#specification.read::<#value_type>(#read);)
        }
    }

    /// The statement of `<method>_from_frame` that takes this read, the `position`th, from the frame.
    fn frame_read(&self, frame: &Ident, position: usize) -> TokenStream {
        let name = &self.name;
        let value_type = &self.value_type;
        let position = u32::try_from(position).unwrap_or(u32::MAX);
        let at = quote!(::piperine_abi::shape::index::ReadPosition::at(#position));
        if self.whole_array {
            quote!(let #name: #value_type = #frame.array(#at)?;)
        } else {
            quote!(let #name = #frame.read::<#value_type>(#at)?;)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::expansion_golden::{ExpansionAudit, ExpansionGolden};

    /// Methods written as source, read by the expansion.
    struct Written;

    impl Written {
        /// The tokens of `source`.
        fn tokens(source: &str) -> TokenStream {
            source.parse().expect("tokens")
        }

        /// The expansion of the method `source` under `#[function(<attribute>)]`, inside the `impl` of its device.
        fn expansion(attribute: &str, source: &str) -> TokenStream {
            let expansion = FunctionExpansion::parse(Self::tokens(attribute), Self::tokens(source)).expect("the method is read").expand();
            quote!(impl Gate { #expansion })
        }

        /// The error the method `source` is refused with.
        fn refusal(source: &str) -> syn::Error {
            FunctionExpansion::parse(TokenStream::new(), Self::tokens(source)).expect_err("the method is refused")
        }

        /// The message, line and column (from one) of the error the method `source` is refused with.
        fn refused_at(source: &str) -> (String, usize, usize) {
            let error = Self::refusal(source);
            let start = error.span().start();
            (error.to_string(), start.line, start.column + 1)
        }
    }

    /// A function with three reads: a continuous pin, one element of a discrete pin, and a whole array.
    const SENSE: &str = r#"
        /// Whether the input is above the threshold of the selected channel.
        fn sense(
            &self,
            #[read(continuous_pin_value(Self::INPUT))] input: f64,
            #[read(discrete_pin_value(Self::THRESHOLD), element = 2)] threshold: f64,
            #[read(discrete_pin_value(Self::MEMORY), whole_array)] memory: ArrayView,
        ) -> Result<(), Fault> {
            self.compare(input, threshold, memory)
        }
    "#;

    #[test]
    fn the_expansion_of_a_function_with_three_reads_equals_its_golden_and_passes_the_audit() {
        let expansion = Written::expansion("name = \"sense:input\", owns_limit_correction", SENSE);
        assert_eq!(ExpansionGolden::of_the_crate().compare("function_reads", &expansion), Ok(()));
        let author = Written::tokens(SENSE);
        let audit = ExpansionAudit::of(&quote!(impl Gate { #author })).expect("the author's method");
        assert_eq!(audit.violations(&expansion), Ok(Vec::new()));
    }

    #[test]
    fn the_function_is_named_after_its_method_unless_a_name_is_given() {
        let named = |attribute: &str| FunctionExpansion::parse(Written::tokens(attribute), Written::tokens(SENSE)).expect("read").name;
        assert_eq!(named(""), "sense");
        assert_eq!(named("name = \"sense:input\""), "sense:input");
        let refused = FunctionExpansion::parse(Written::tokens("name = sense"), Written::tokens(SENSE)).expect_err("not a literal");
        assert_eq!(refused.to_string(), "`name` is a string literal: name = \"…\"");
    }

    #[test]
    fn a_parameter_with_no_abi_attribute_is_refused_at_its_name() {
        let source = "fn sense(&self,\n    input: f64) -> Result<(), Fault> { Ok(()) }";
        let message = "`input` is neither read nor written: add #[read(...)], #[write(...)], #[partials(...)] or #[commit_site(...)]";
        assert_eq!(Written::refused_at(source), (message.to_string(), 2, 5));
    }

    #[test]
    fn a_parameter_with_two_abi_attributes_is_refused_at_the_second() {
        let source = "fn sense(&self,\n    #[read(continuous_pin_value(Self::A))]\n      #[read(continuous_pin_value(Self::B))] input: f64) -> Result<(), Fault> { Ok(()) }";
        assert_eq!(Written::refused_at(source), ("`input` has two ABI attributes; a parameter is one entry of one list".to_string(), 3, 7));
    }

    #[test]
    fn a_read_taken_by_reference_is_refused_at_its_type() {
        let source = "fn sense(&self, #[read(continuous_pin_value(Self::A))] input:\n  &f64) -> Result<(), Fault> { Ok(()) }";
        assert_eq!(Written::refused_at(source), ("a read is taken by value: the frame gives no alignment (ABI §8.1)".to_string(), 2, 3));
    }

    #[test]
    fn a_return_type_other_than_a_unit_result_is_refused_at_it() {
        let message = "a function returns Result<(), Fault>".to_string();
        assert_eq!(Written::refused_at("fn sense(&self) ->\n   f64 { 0.0 }"), (message.clone(), 2, 4));
        assert_eq!(Written::refused_at("fn sense(&self) ->\n Result<f64, Fault> { Ok(0.0) }"), (message.clone(), 2, 2));
        assert_eq!(Written::refused_at("fn sense(&self) -> Result<(), String> { Ok(()) }"), (message.clone(), 1, 20));
        assert_eq!(Written::refused_at("fn sense(&self) { }"), (message, 1, 15));
        assert!(FunctionExpansion::parse(TokenStream::new(), Written::tokens("fn sense(&self) -> core::result::Result<(), piperine_abi::device::Fault> { Ok(()) }")).is_ok());
    }

    #[test]
    fn a_method_that_is_not_plain_is_refused_at_what_makes_it_so() {
        let message = "an ABI function is a plain method taking &self".to_string();
        assert_eq!(Written::refused_at("fn sense() -> Result<(), Fault> { Ok(()) }"), (message.clone(), 1, 4));
        assert_eq!(Written::refused_at("fn sense(&mut self) -> Result<(), Fault> { Ok(()) }"), (message.clone(), 1, 10));
        assert_eq!(Written::refused_at("fn sense(self) -> Result<(), Fault> { Ok(()) }"), (message.clone(), 1, 10));
        assert_eq!(Written::refused_at("async fn sense(&self) -> Result<(), Fault> { Ok(()) }"), (message.clone(), 1, 1));
        assert_eq!(Written::refused_at("unsafe fn sense(&self) -> Result<(), Fault> { Ok(()) }"), (message.clone(), 1, 1));
        assert_eq!(Written::refused_at("fn sense<T>(&self) -> Result<(), Fault> { Ok(()) }"), (message, 1, 9));
    }

    #[test]
    fn a_commit_site_in_a_function_is_misplaced() {
        let source = "fn sense(&self, #[commit_site(discrete_pin_value(Self::Q))] q: CommitSiteHandle<'_>) -> Result<(), Fault> { Ok(()) }";
        assert_eq!(Written::refused_at(source), ("a function writes, a reaction commits (ABI §7)".to_string(), 1, 17));
    }

    #[test]
    fn a_read_names_its_aspect_and_one_element_or_the_whole_array() {
        let bare = Written::refusal("fn sense(&self, #[read] input: f64) -> Result<(), Fault> { Ok(()) }");
        assert_eq!(bare.to_string(), "a read names its aspect: #[read(<aspect>(<index>))]");
        let both = Written::refusal("fn sense(&self, #[read(discrete_pin_value(Self::M), element = 1, whole_array)] m: ArrayView) -> Result<(), Fault> { Ok(()) }");
        assert_eq!(both.to_string(), "a read is of one element or of the whole array, not both");
        let unknown = Written::refusal("fn sense(&self, #[read(discrete_pin_value(Self::M), colour = 1)] m: f64) -> Result<(), Fault> { Ok(()) }");
        assert_eq!(unknown.to_string(), "unknown key `colour`; `read` takes: <aspect>(<index>), element, whole_array");
    }

    #[test]
    fn a_refused_method_is_emitted_with_its_error() {
        let refused = FunctionExpansion::expand_or_refuse(TokenStream::new(), Written::tokens("fn sense(&self) -> f64 { 0.0 }")).to_string();
        assert!(refused.contains("compile_error") && refused.contains("fn sense"), "{refused}");
    }
}
