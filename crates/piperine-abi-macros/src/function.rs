//! `#[function]`: on a method of the device, adds the function's specification and the unpacking of its frame.
//! Each parameter after `&self` carries one ABI attribute: a `#[read(<aspect>(<index>))]` parameter is taken by
//! value and is the next entry of `reads`; a `#[write(<aspect>(<index>))]` parameter is a `&mut T` and the next
//! entry of `writes`; a `#[partials(of = w, against(r, …))]` parameter is a `&mut [f64; N]`, the gradient of the
//! write `w` against the reads listed, and the next `N` entries of `partials` (position is order). The expansion
//! is the author's method without the parameter attributes, then `<method>_specification`, which declares the
//! reads and writes in parameter order with their Rust types and then each gradient's partials, and
//! `<method>_from_frame`, which reads each read from the frame by copy, gives each write and gradient a buffer,
//! calls the method, and stores the writes and the partials. Every path it writes starts at `::piperine_abi` or
//! `::core`.
//!
//! Data path: the attribute and the method → `FunctionExpansion::parse` (the arguments of `#[function]`, the
//! method checked to be a plain `&self` method returning `Result<(), Fault>`, one `FunctionParameter` per
//! parameter, each gradient's names checked against the reads and writes) → `FunctionExpansion::expand` → the
//! method and its two companions.

mod parameter;

use std::collections::BTreeSet;

use proc_macro2::{Span, TokenStream};
use quote::{format_ident, quote};
use syn::ext::IdentExt;
use syn::spanned::Spanned;
use syn::{FnArg, GenericArgument, Ident, ImplItemFn, LitStr, PathArguments, ReturnType, Type};

use crate::arguments::{AttributeArguments, AttributeName};
use crate::authoring_error::{AuthoringError, ReturnKind};
use crate::origin::OriginStamp;
use parameter::FunctionParameter;

/// A `#[function]` method, read: the author's method without its parameter attributes, the function's name and
/// where it was declared, and its parameters in order.
#[derive(Clone, Debug)]
pub struct FunctionExpansion {
    item: ImplItemFn,
    name: String,
    declared_at: Span,
    owns_limit_correction: bool,
    parameters: Vec<FunctionParameter>,
}

impl FunctionExpansion {
    /// Reads the method `item` under the arguments `attribute` (`name = "…"`, `owns_limit_correction`). A method
    /// that is not a plain `&self` method (E9), a return type other than `Result<(), Fault>` (E8), a parameter
    /// with no ABI attribute (E1) or two (E2), a gradient that names no write or read of the function (E3) or
    /// whose length is not the number of reads it lists (E4), a read taken by reference or a write that is not a
    /// `&mut` (E5), and a commit site (E6) are refused at the offending token.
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
        let mut parameters = Vec::new();
        for argument in item.sig.inputs.iter_mut() {
            if let FnArg::Typed(parameter) = argument {
                parameters.push(FunctionParameter::of(parameter)?);
            }
        }
        let declared_at = item.sig.ident.span();
        let expansion = Self { item, name, declared_at, owns_limit_correction: arguments.has_flag("owns_limit_correction"), parameters };
        expansion.check_each_gradient()?;
        Ok(expansion)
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

    /// E3 for each gradient: its write is a `#[write]` parameter of this function and its reads `#[read]` ones.
    fn check_each_gradient(&self) -> syn::Result<()> {
        let function = self.item.sig.ident.unraw().to_string();
        let reads: BTreeSet<String> = self.reads().map(|read| read.name().to_string()).collect();
        let writes: BTreeSet<String> = self.writes().map(|write| write.name().to_string()).collect();
        self.each_gradient().try_for_each(|gradient| gradient.check_names(&function, &reads, &writes))
    }

    /// `<method>_specification`: the function's name and origin, the reads and writes in parameter order, each
    /// gradient's partials, and the ownership of the limit correction.
    fn specification(&self) -> TokenStream {
        let method = &self.item.sig.ident;
        let visibility = &self.item.vis;
        let name = &self.name;
        let origin = OriginStamp::of(self.declared_at).expression();
        let specification = Self::specification_variable();
        let named_reads: BTreeSet<String> = self.each_gradient().flat_map(|gradient| gradient.read_names()).map(Ident::to_string).collect();
        let named_writes: BTreeSet<String> = self.each_gradient().map(|gradient| gradient.write_name().to_string()).collect();
        let entries = self.parameters.iter().filter_map(|parameter| match parameter {
            FunctionParameter::Read(read) => Some(read.declaration(&specification, named_reads.contains(&read.name().to_string()))),
            FunctionParameter::Write(write) => Some(write.declaration(&specification, named_writes.contains(&write.name().to_string()))),
            FunctionParameter::Gradient(_) => None,
        });
        let partials = self.each_gradient().flat_map(|gradient| gradient.declarations(&specification));
        let documentation = format!(" What `{}` reads, writes and differentiates.", method.unraw());
        let correction = self.owns_limit_correction.then(|| quote!(#specification.owns_limit_correction();));
        let function = format_ident!("{}_specification", method.unraw());
        quote! {
            #[doc = #documentation]
            #visibility fn #function() -> ::piperine_abi::shape::specification::FunctionSpecification<'static> {
                let mut #specification = ::piperine_abi::shape::specification::FunctionSpecification::new(#name).origin(#origin);
                #(#entries)*
                #(#partials)*
                #correction
                #specification
            }
        }
    }

    /// `<method>_from_frame`: each read taken from the frame by copy, a buffer for each write and gradient, the
    /// method called, then the writes and the partials stored.
    fn from_frame(&self) -> TokenStream {
        let method = &self.item.sig.ident;
        let visibility = &self.item.vis;
        let frame = Ident::new("frame", Span::mixed_site());
        let frame_reads = self.reads().enumerate().map(|(position, read)| read.frame_read(&frame, position));
        let write_buffers = self.writes().map(|write| write.buffer());
        let gradient_buffers = self.each_gradient().map(|gradient| gradient.buffer());
        let arguments = self.parameters.iter().map(FunctionParameter::argument);
        let call = quote!(self.#method(#(#arguments),*));
        let stored = self.stored_results(&frame);
        let documentation = format!(" Unpacks the frame of `{}`, calls it and stores its results.", method.unraw());
        let function = format_ident!("{}_from_frame", method.unraw());
        let body = match stored {
            None => quote!(#call),
            Some(stored) => quote!(#call?; #stored),
        };
        quote! {
            #[doc = #documentation]
            #visibility fn #function(&self, #frame: &mut ::piperine_abi::lens::FunctionFrameLens<'_>) -> ::core::result::Result<(), ::piperine_abi::device::Fault> {
                #(#frame_reads)*
                #(#write_buffers)*
                #(#gradient_buffers)*
                #body
            }
        }
    }

    /// What follows the call: each write stored, then the partials, ending in the result of the unpacking. `None`
    /// when the function writes nothing, so the method's own result is the result.
    fn stored_results(&self, frame: &Ident) -> Option<TokenStream> {
        let writes: Vec<TokenStream> = self.writes().enumerate().map(|(position, write)| write.frame_write(frame, position)).collect();
        let listed: Vec<_> = self.each_gradient().collect();
        let partials = match listed.as_slice() {
            [] if writes.is_empty() => return None,
            [] => quote!(::core::result::Result::Ok(())),
            [gradient] => {
                let name = gradient.name();
                quote!(#frame.partials(&#name))
            }
            several => Self::partials_of_each_gradient(frame, several),
        };
        Some(quote!(#(#writes)* #partials))
    }

    /// The partials of several gradients, each given in turn after the ones of the gradients before it.
    fn partials_of_each_gradient(frame: &Ident, listed: &[&parameter::GradientParameter]) -> TokenStream {
        let index = Ident::new("index", Span::mixed_site());
        let value = Ident::new("value", Span::mixed_site());
        let mut before: Vec<TokenStream> = Vec::new();
        let mut loops = Vec::new();
        for gradient in listed {
            let name = gradient.name();
            let start = quote!(0usize #(+ #before)*);
            loops.push(quote! {
                for (#index, #value) in #name.into_iter().enumerate() {
                    #frame.partial(#start + #index, #value)?;
                }
            });
            let length = gradient.length();
            before.push(quote!((#length)));
        }
        quote!(#(#loops)* ::core::result::Result::Ok(()))
    }

    /// The `#[read]` parameters, in order.
    fn reads(&self) -> impl Iterator<Item = &parameter::ReadParameter> {
        self.parameters.iter().filter_map(|parameter| match parameter {
            FunctionParameter::Read(read) => Some(read),
            _ => None,
        })
    }

    /// The `#[write]` parameters, in order.
    fn writes(&self) -> impl Iterator<Item = &parameter::WriteParameter> {
        self.parameters.iter().filter_map(|parameter| match parameter {
            FunctionParameter::Write(write) => Some(write),
            _ => None,
        })
    }

    /// The `#[partials]` parameters, in order.
    fn each_gradient(&self) -> impl Iterator<Item = &parameter::GradientParameter> {
        self.parameters.iter().filter_map(|parameter| match parameter {
            FunctionParameter::Gradient(gradient) => Some(gradient),
            _ => None,
        })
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

    /// The resistor of design.md: three reads, one write and its gradient against the three reads.
    const CURRENT: &str = r#"
        /// The current through the resistor and its gradient against `p`, `n` and `r`.
        fn current(
            &self,
            #[read(continuous_pin_value(Self::P))] p: f64,
            #[read(continuous_pin_value(Self::N))] n: f64,
            #[read(discrete_pin_value(Self::R))] r: f64,
            #[write(term_value(Self::I))] i: &mut f64,
            #[partials(of = i, against(p, n, r))] gradient: &mut [f64; 3],
        ) -> Result<(), Fault> {
            let v = p - n;
            *i = v / r;
            *gradient = [1.0 / r, -1.0 / r, -v / (r * r)];
            Ok(())
        }
    "#;

    #[test]
    fn the_expansion_of_the_resistor_current_equals_its_golden_and_passes_the_audit() {
        let expansion = Written::expansion("", CURRENT);
        assert_eq!(ExpansionGolden::of_the_crate().compare("function_current", &expansion), Ok(()));
        let author = Written::tokens(CURRENT);
        let audit = ExpansionAudit::of(&quote!(impl Gate { #author })).expect("the author's method");
        assert_eq!(audit.violations(&expansion), Ok(Vec::new()));
    }

    /// Two writes, each with its gradient, one at a byte inside a layout and one against a byte inside a read.
    const PAIR: &str = r#"
        fn pair(
            &self,
            #[read(continuous_pin_value(Self::A))] a: f64,
            #[read(discrete_pin_value(Self::STATE))] state: Pair,
            #[write(term_value(Self::X))] x: &mut f64,
            #[partials(of = x, against(a, state[8]))] dx: &mut [f64; 2],
            #[write(discrete_pin_value(Self::Y))] y: &mut Pair,
            #[partials(of = y[8], against(a))] dy: &mut [f64; 1],
        ) -> Result<(), Fault> {
            Ok(())
        }
    "#;

    #[test]
    fn the_partials_of_each_gradient_are_declared_and_given_in_parameter_order() {
        let expansion = ExpansionGolden::format(&Written::expansion("", PAIR)).expect("Rust");
        let lines: Vec<&str> = expansion.lines().map(str::trim).collect();
        let text = lines.join(" ");
        for expected in [
            "let a = specification",
            "let state = specification",
            "let x = specification",
            "let y = specification",
            "specification.partial(x, a);",
            "specification.partial_at(x, 0, state, 8);",
            "specification.partial_at(y, 8, a, 0);",
            "let mut x = <f64 as ::core::default::Default>::default();",
            "let mut dx = [0.0_f64; 2];",
            "self.pair(a, state, &mut x, &mut dx, &mut y, &mut dy)?;",
            "frame.write(::piperine_abi::shape::index::WritePosition::at(1u32), &y)?;",
            "frame.partial(0usize + index, value)?;",
            "frame.partial(0usize + (2) + index, value)?;",
        ] {
            assert!(text.contains(expected), "`{expected}` not in:\n{expansion}");
        }
        assert!(text.find("specification.partial(x, a);") > text.find("let y = specification"), "the partials follow every read and write");
    }

    #[test]
    fn a_write_or_a_gradient_that_is_not_a_mutable_reference_is_refused_at_its_type() {
        let message = "a write is a `&mut T`: the function fills it".to_string();
        let write = "fn f(&self, #[write(term_value(Self::I))] i:\n  f64) -> Result<(), Fault> { Ok(()) }";
        assert_eq!(Written::refused_at(write), (message.clone(), 2, 3));
        let shared = "fn f(&self, #[write(term_value(Self::I))] i: &f64) -> Result<(), Fault> { Ok(()) }";
        assert_eq!(Written::refused_at(shared), (message.clone(), 1, 46));
        let gradient = "fn f(&self, #[read(continuous_pin_value(Self::A))] a: f64, #[write(term_value(Self::I))] i: &mut f64,\n #[partials(of = i, against(a))] g: [f64; 1]) -> Result<(), Fault> { Ok(()) }";
        assert_eq!(Written::refused_at(gradient), (message, 2, 37));
    }

    #[test]
    fn a_gradient_naming_no_write_or_read_of_the_function_is_refused_at_the_name() {
        let header = "fn current(&self, #[read(continuous_pin_value(Self::A))] a: f64, #[write(term_value(Self::I))] i: &mut f64,\n";
        let of_read = format!("{header} #[partials(of = a, against(a))] g: &mut [f64; 1]) -> Result<(), Fault> {{ Ok(()) }}");
        assert_eq!(Written::refused_at(&of_read), ("`a` is not a #[write] parameter of `current`".to_string(), 2, 18));
        let against_write = format!("{header} #[partials(of = i, against(a, i))] g: &mut [f64; 2]) -> Result<(), Fault> {{ Ok(()) }}");
        assert_eq!(Written::refused_at(&against_write), ("`i` is not a #[read] parameter of `current`".to_string(), 2, 32));
        let unknown = format!("{header} #[partials(of = i, against(b))] g: &mut [f64; 1]) -> Result<(), Fault> {{ Ok(()) }}");
        assert_eq!(Written::refused_at(&unknown), ("`b` is not a #[read] parameter of `current`".to_string(), 2, 29));
    }

    #[test]
    fn a_gradient_whose_length_is_not_the_reads_it_lists_is_refused_at_its_attribute() {
        let source = "fn current(&self, #[read(continuous_pin_value(Self::A))] a: f64, #[write(term_value(Self::I))] i: &mut f64,\n   #[partials(of = i, against(a))] g: &mut [f64; 3]) -> Result<(), Fault> { Ok(()) }";
        assert_eq!(Written::refused_at(source), ("the gradient of `i` lists 1 reads and its type holds 3".to_string(), 2, 4));
    }

    #[test]
    fn the_attributes_the_author_wrote_on_the_method_stay_on_it_and_on_nothing_generated() {
        let source = r#"
            /// The current.
            #[expect(clippy::too_many_arguments, reason = "the gradient is one array, the reads are the terminals")]
            fn current(&self, #[read(continuous_pin_value(Self::A))] a: f64, #[write(term_value(Self::I))] i: &mut f64) -> Result<(), Fault> {
                *i = a;
                Ok(())
            }
        "#;
        let file: syn::File = syn::parse2(Written::expansion("", source)).expect("Rust");
        let syn::Item::Impl(implementation) = &file.items[0] else { panic!("one impl") };
        let methods: Vec<&syn::ImplItemFn> = implementation.items.iter().filter_map(|item| match item { syn::ImplItem::Fn(method) => Some(method), _ => None }).collect();
        assert_eq!(methods.len(), 3);
        let written: Vec<String> = methods[0].attrs.iter().map(|attribute| quote!(#attribute).to_string()).collect();
        let original: syn::ImplItemFn = syn::parse2(Written::tokens(source)).expect("the method");
        let expected: Vec<String> = original.attrs.iter().map(|attribute| quote!(#attribute).to_string()).collect();
        assert_eq!(written, expected, "the author's attributes, unchanged and in order");
        for generated in &methods[1..] {
            assert!(generated.attrs.iter().all(|attribute| attribute.path().is_ident("doc")), "{}: only its own doc", generated.sig.ident);
            assert!(generated.attrs.iter().all(|attribute| !quote!(#attribute).to_string().contains("The current")));
        }
    }

    #[test]
    fn a_refused_method_is_emitted_with_its_error() {
        let refused = FunctionExpansion::expand_or_refuse(TokenStream::new(), Written::tokens("fn sense(&self) -> f64 { 0.0 }")).to_string();
        assert!(refused.contains("compile_error") && refused.contains("fn sense"), "{refused}");
    }
}
