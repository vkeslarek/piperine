//! `#[reaction(triggering_events(..), irreversible)]`: on a method of the device, adds the reaction's
//! specification and the unpacking of its frame. Each parameter after `&self` carries one ABI attribute: a
//! `#[read(<aspect>(<index>))]` parameter is taken by value and is the next entry of `reads`; a
//! `#[commit_site(<aspect>(<index>), ..)]` parameter is a `CommitSiteHandle` and the next commit site. The
//! expansion is the author's method without the parameter attributes, then `<method>_specification`, which names
//! the triggering events, declares the reads and the commit sites in parameter order, and `<method>_from_frame`,
//! which reads each read from the frame by copy, takes each commit site, and calls the method. Every path it
//! writes starts at `::piperine_abi` or `::core`.
//!
//! Data path: the attribute and the method → `ReactionExpansion::parse` (the arguments of `#[reaction]`, the
//! method checked to be a plain `&self` method returning `Result<ReactionOutcome, Fault>`, one
//! `ReactionParameter` per parameter) → `ReactionExpansion::expand` → the method and its two companions.

mod parameter;

use proc_macro2::{Span, TokenStream};
use quote::{format_ident, quote};
use syn::ext::IdentExt;
use syn::{Expr, FnArg, Ident, ImplItemFn, Type};

use crate::arguments::{AttributeArguments, AttributeName};
use crate::authoring_error::{AuthoringError, ReturnKind};
use crate::origin::OriginStamp;
use crate::signature::MethodSignature;
use crate::tables::TablesParameter;
use parameter::ReactionParameter;

/// A `#[reaction]` method, read: the author's method without its parameter attributes, the reaction's name and
/// where it was declared, the events that trigger it and its parameters in order.
#[derive(Clone, Debug)]
pub struct ReactionExpansion {
    item: ImplItemFn,
    name: String,
    declared_at: Span,
    irreversible: bool,
    triggering_events: Vec<Expr>,
    tables: Option<Type>,
    parameters: Vec<ReactionParameter>,
}

impl ReactionExpansion {
    /// Reads the method `item` under the arguments `attribute` (`triggering_events(..)`, `irreversible`). A method
    /// that is not a plain `&self` method (E9), a return type other than `Result<ReactionOutcome, Fault>` (E8), no
    /// `triggering_events` (E7), a parameter with no ABI attribute (E1) or two (E2), a read taken by reference
    /// (E5), and a write or a gradient (E6) are refused at the offending token.
    pub fn parse(attribute: TokenStream, item: TokenStream) -> syn::Result<Self> {
        Self::parse_in(attribute, item, None)
    }

    /// As [`parse`](Self::parse), for a method of an `impl` under `#[device_code(tables = T)]`: the specification
    /// takes the `tables: &T` its index expressions are written against.
    pub fn parse_in(attribute: TokenStream, item: TokenStream, tables: Option<Type>) -> syn::Result<Self> {
        let first_token = attribute.clone().into_iter().next().map(|token| token.span());
        let arguments = AttributeArguments::parse(AttributeName::Reaction, attribute)?;
        let mut item: ImplItemFn =
            syn::parse2(item).map_err(|error| syn::Error::new(error.span(), "#[reaction] is on a method of the device"))?;
        MethodSignature::check(&item, ReturnKind::Reaction)?;
        let declared_at = item.sig.ident.span();
        let Some(events) = arguments.list("triggering_events") else {
            return Err(AuthoringError::ReactionWithoutTriggeringEvents { span: first_token.unwrap_or(declared_at) }.to_parse_error());
        };
        let triggering_events = events.to_vec();
        let mut parameters = Vec::new();
        for argument in item.sig.inputs.iter_mut() {
            if let FnArg::Typed(parameter) = argument {
                parameters.push(ReactionParameter::of(parameter)?);
            }
        }
        let name = item.sig.ident.unraw().to_string();
        Ok(Self { item, name, declared_at, irreversible: arguments.has_flag("irreversible"), triggering_events, tables, parameters })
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

    /// `<method>_specification`: the reaction's name and origin, the events that trigger it, its reads and commit
    /// sites in parameter order, and whether it is irreversible.
    fn specification(&self) -> TokenStream {
        let method = &self.item.sig.ident;
        let visibility = &self.item.vis;
        let name = &self.name;
        let origin = OriginStamp::of(self.declared_at).expression();
        let specification = Ident::new("specification", Span::mixed_site());
        let events = self.triggering_events.iter().map(|event| quote!(#specification.triggered_by(#event);));
        let irreversible = self.irreversible.then(|| quote!(#specification.irreversible();));
        let entries = self.parameters.iter().map(|parameter| match parameter {
            ReactionParameter::Read(read) => read.declaration(&specification, false),
            ReactionParameter::CommitSite(site) => site.declaration(&specification),
        });
        let documentation = format!(" What `{}` is triggered by, reads and commits to.", method.unraw());
        let function = format_ident!("{}_specification", method.unraw());
        let tables = TablesParameter::of(self.tables.as_ref());
        quote! {
            #[doc = #documentation]
            #visibility fn #function(#tables) -> ::piperine_abi::shape::specification::ReactionSpecification<'static> {
                let mut #specification = ::piperine_abi::shape::specification::ReactionSpecification::new(#name).origin(#origin);
                #(#events)*
                #irreversible
                #(#entries)*
                #specification
            }
        }
    }

    /// `<method>_from_frame`: each read taken from the frame by copy, each commit site taken, the method called.
    fn from_frame(&self) -> TokenStream {
        let method = &self.item.sig.ident;
        let visibility = &self.item.vis;
        let frame = Ident::new("frame", Span::mixed_site());
        let reads = self.parameters.iter().filter_map(|parameter| match parameter {
            ReactionParameter::Read(read) => Some(read),
            ReactionParameter::CommitSite(_) => None,
        });
        let frame_reads = reads.enumerate().map(|(position, read)| read.frame_read(&frame, position));
        let sites = self.parameters.iter().filter_map(|parameter| match parameter {
            ReactionParameter::CommitSite(site) => Some(site),
            ReactionParameter::Read(_) => None,
        });
        let frame_sites = sites.enumerate().map(|(position, site)| site.frame_site(&frame, position));
        let arguments = self.parameters.iter().map(ReactionParameter::argument);
        let documentation = format!(" Unpacks the frame of `{}` and calls it.", method.unraw());
        let function = format_ident!("{}_from_frame", method.unraw());
        quote! {
            #[doc = #documentation]
            #visibility fn #function(&self, #frame: &mut ::piperine_abi::lens::ReactionFrameLens<'_>)
                -> ::core::result::Result<::piperine_abi::device::ReactionOutcome, ::piperine_abi::device::Fault> {
                #(#frame_reads)*
                #(#frame_sites)*
                self.#method(#(#arguments),*)
            }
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

        /// The expansion of the method `source` under `#[reaction(<attribute>)]`, inside the `impl` of its device.
        fn expansion(attribute: &str, source: &str) -> TokenStream {
            let expansion = ReactionExpansion::parse(Self::tokens(attribute), Self::tokens(source)).expect("the method is read").expand();
            quote!(impl FlipFlop { #expansion })
        }

        /// The message, line and column (from one) of the error the method `source` is refused with under `attribute`.
        fn refused_at(attribute: &str, source: &str) -> (String, usize, usize) {
            let error = ReactionExpansion::parse(Self::tokens(attribute), Self::tokens(source)).expect_err("the method is refused");
            let start = error.span().start();
            (error.to_string(), start.line, start.column + 1)
        }
    }

    /// The flip-flop's `capture`: on the rising edge, read `d` and commit it to `q`.
    const CAPTURE: &str = r#"
        /// Captures `d` into `q` on the rising edge of the clock.
        fn capture(
            &self,
            #[read(discrete_pin_value(Self::D))] d: u8,
            #[commit_site(discrete_pin_value(Self::Q), length = 1, minimum_delay = Self::LEAST, replaces_pending)] q: CommitSiteHandle<'_, '_>,
        ) -> Result<ReactionOutcome, Fault> {
            q.commit(&d, 0.0)?;
            Ok(ReactionOutcome::Continue)
        }
    "#;

    #[test]
    fn the_expansion_of_the_flip_flop_capture_equals_its_golden_and_passes_the_audit() {
        let expansion = Written::expansion("triggering_events(Self::RISE), irreversible", CAPTURE);
        assert_eq!(ExpansionGolden::of_the_crate().compare("reaction_capture", &expansion), Ok(()));
        let author = Written::tokens(CAPTURE);
        let audit = ExpansionAudit::of(&quote!(impl FlipFlop { #author })).expect("the author's method");
        assert_eq!(audit.violations(&expansion), Ok(Vec::new()));
    }

    #[test]
    fn an_event_pin_commit_site_names_no_bytes() {
        let source = "fn done(&self, #[commit_site(event_pin_fired(Self::DONE))] done: CommitSiteHandle<'_, '_>) -> Result<ReactionOutcome, Fault> { done.fire(0.0)?; Ok(ReactionOutcome::Continue) }";
        let text = Written::expansion("triggering_events(Self::GO)", source).to_string();
        assert!(text.contains("CommitSiteSpecification :: new (:: piperine_abi :: shape :: specification :: Write :: event_pin_fired (Self :: DONE) , 0 , 0)"), "{text}");
    }

    #[test]
    fn a_reaction_with_no_triggering_events_is_refused_at_its_attribute_or_its_name() {
        let message = "a reaction names the event pins that trigger it: #[reaction(triggering_events(...))]".to_string();
        let source = "fn capture(&self) -> Result<ReactionOutcome, Fault> { Ok(ReactionOutcome::Continue) }";
        assert_eq!(Written::refused_at("", source), (message.clone(), 1, 4));
        assert_eq!(Written::refused_at("irreversible", source), (message, 1, 1));
    }

    #[test]
    fn a_write_or_a_gradient_in_a_reaction_is_misplaced() {
        let message = "a function writes, a reaction commits (ABI §7)".to_string();
        let write = "fn capture(&self,\n  #[write(term_value(Self::I))] i: &mut f64) -> Result<ReactionOutcome, Fault> { Ok(ReactionOutcome::Continue) }";
        assert_eq!(Written::refused_at("triggering_events(Self::RISE)", write), (message.clone(), 2, 3));
        let gradient = "fn capture(&self, #[partials(of = i, against(a))] g: &mut [f64; 1]) -> Result<ReactionOutcome, Fault> { Ok(ReactionOutcome::Continue) }";
        assert_eq!(Written::refused_at("triggering_events(Self::RISE)", gradient), (message, 1, 19));
    }

    #[test]
    fn a_return_type_other_than_a_reaction_outcome_is_refused_at_it() {
        let message = "a reaction returns Result<ReactionOutcome, Fault>".to_string();
        assert_eq!(Written::refused_at("triggering_events(Self::RISE)", "fn capture(&self) ->\n Result<(), Fault> { Ok(()) }"), (message.clone(), 2, 2));
        assert_eq!(Written::refused_at("triggering_events(Self::RISE)", "fn capture(&self) { }"), (message, 1, 17));
    }

    #[test]
    fn a_commit_site_of_a_discrete_pin_names_its_length() {
        let source = "fn capture(&self, #[commit_site(discrete_pin_value(Self::Q))] q: CommitSiteHandle<'_, '_>) -> Result<ReactionOutcome, Fault> { Ok(ReactionOutcome::Continue) }";
        let (message, line, column) = Written::refused_at("triggering_events(Self::RISE)", source);
        assert_eq!((message.as_str(), line, column), ("a commit site of a discrete pin names the bytes it may write: length = n", 1, 33));
    }

    #[test]
    fn a_reaction_parameter_with_no_abi_attribute_is_refused_at_its_name() {
        let source = "fn capture(&self,\n    d: u8) -> Result<ReactionOutcome, Fault> { Ok(ReactionOutcome::Continue) }";
        let message = "`d` is neither read nor written: add #[read(...)], #[write(...)], #[partials(...)] or #[commit_site(...)]";
        assert_eq!(Written::refused_at("triggering_events(Self::RISE)", source), (message.to_string(), 2, 5));
    }

    #[test]
    fn a_refused_reaction_is_emitted_with_its_error() {
        let refused = ReactionExpansion::expand_or_refuse(TokenStream::new(), Written::tokens("fn capture(&self) { }")).to_string();
        assert!(refused.contains("compile_error") && refused.contains("fn capture"), "{refused}");
    }
}
