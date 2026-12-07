//! The parameters of a `#[reaction]` method, each read from its one ABI attribute: a `#[read]` taken by value, as
//! in a function, and a `#[commit_site]` taken as a `CommitSiteHandle`, the one place the reaction commits. A
//! `#[write]` or a `#[partials]` is a function's and is refused (E6).

use proc_macro2::TokenStream;
use quote::quote;
use syn::{Expr, Ident, Pat, PatType, Type};

use crate::arguments::AttributeName;
use crate::authoring_error::AuthoringError;
use crate::function::parameter::{FunctionParameter, ParameterAttribute, ReadParameter};

/// One parameter of a reaction after `&self`, as its ABI attribute makes it.
#[derive(Clone, Debug)]
pub enum ReactionParameter {
    /// The next entry of `reads`.
    Read(ReadParameter),
    /// The next commit site.
    CommitSite(CommitSiteParameter),
}

/// A `#[commit_site]` parameter: its name, the target it commits to, and the promises of the site.
#[derive(Clone, Debug)]
pub struct CommitSiteParameter {
    name: Ident,
    target: TokenStream,
    offset: Option<Expr>,
    length: Option<Expr>,
    minimum_delay: Option<Expr>,
    replaces_pending: bool,
}

impl ReactionParameter {
    /// The parameter `parameter`, its ABI attribute taken out of its attributes. A parameter with none is E1, with
    /// two E2, a write or a gradient in a reaction E6; a read by reference is E5.
    pub fn of(parameter: &mut PatType) -> syn::Result<Self> {
        let attribute = ParameterAttribute::take(parameter)?;
        let value_type = parameter.ty.as_ref();
        match attribute.role {
            AttributeName::Read => ReadParameter::of(&parameter.pat, value_type, &attribute).map(Self::Read),
            AttributeName::CommitSite => CommitSiteParameter::of(&parameter.pat, value_type, &attribute).map(Self::CommitSite),
            _ => Err(AuthoringError::MisplacedAttribute { span: attribute.span() }.to_parse_error()),
        }
    }

    /// The argument the unpacking passes the method for it: a read or a commit site, by value.
    pub fn argument(&self) -> TokenStream {
        let name = match self {
            ReactionParameter::Read(read) => read.name(),
            ReactionParameter::CommitSite(site) => &site.name,
        };
        quote!(#name)
    }
}

impl CommitSiteParameter {
    /// The commit site a `#[commit_site(<aspect>(<index>), offset = n, length = n, minimum_delay = s,
    /// replaces_pending)]` parameter declares. A site on a discrete pin names its `length`; the number of bytes of
    /// the pin is the layout's, which the macro does not know.
    fn of(pattern: &Pat, _value_type: &Type, attribute: &ParameterAttribute) -> syn::Result<Self> {
        let name = FunctionParameter::name_of(pattern)?;
        let arguments = attribute.arguments()?;
        let Some((aspect, index)) = arguments.aspect() else {
            return Err(syn::Error::new(attribute.span(), "a commit site names its target: #[commit_site(<aspect>(<index>))]"));
        };
        if aspect == "discrete_pin_value" && arguments.field("length").is_none() {
            return Err(syn::Error::new(aspect.span(), "a commit site of a discrete pin names the bytes it may write: length = n"));
        }
        let target = quote!(::piperine_abi::shape::specification::Write::#aspect(#index));
        Ok(Self {
            name,
            target,
            offset: arguments.field("offset").cloned(),
            length: arguments.field("length").cloned(),
            minimum_delay: arguments.field("minimum_delay").cloned(),
            replaces_pending: arguments.has_flag("replaces_pending"),
        })
    }

    /// The statement of `<method>_specification` that declares this commit site.
    pub fn declaration(&self, specification: &Ident) -> TokenStream {
        let target = &self.target;
        let offset = self.offset.as_ref().map_or_else(|| quote!(0), |offset| quote!(#offset));
        let length = self.length.as_ref().map_or_else(|| quote!(0), |length| quote!(#length));
        let replaces = self.replaces_pending.then(|| quote!(.replaces_pending()));
        let delay = self.minimum_delay.as_ref().map(|delay| quote!(.minimum_delay(#delay)));
        quote! {
            #specification.commit_site(::piperine_abi::shape::specification::CommitSiteSpecification::new(#target, #offset, #length) #replaces #delay);
        }
    }

    /// The statement of `<method>_from_frame` that takes this commit site, the `position`th, from the frame.
    pub fn frame_site(&self, frame: &Ident, position: usize) -> TokenStream {
        let name = &self.name;
        let position = u32::try_from(position).unwrap_or(u32::MAX);
        quote!(let #name = #frame.commit_site(::piperine_abi::shape::index::CommitSiteIndex::at(#position));)
    }
}
