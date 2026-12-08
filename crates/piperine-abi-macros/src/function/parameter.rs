//! The parameters of a `#[function]` method, each read from its one ABI attribute: a `#[read]` taken by value, a
//! `#[write]` taken as `&mut T`, and a `#[partials(of = w, against(r, …))]` taken as `&mut [f64; N]`, the gradient
//! of one write against reads. Each knows the statement of the specification that declares it and the statements
//! of the frame's unpacking that read it, give it a buffer or store what the method put there.

use std::collections::BTreeSet;

use proc_macro2::{Span, TokenStream};
use quote::quote;
use syn::ext::IdentExt;
use syn::spanned::Spanned;
use syn::{Attribute, Expr, Ident, Lit, Meta, Pat, PatType, Type};

use crate::arguments::{AttributeArguments, AttributeName};
use crate::authoring_error::{AuthoringError, GradientList, ParameterMode};

/// The attributes that make a parameter of a function or a reaction one entry of one of its lists.
const PARAMETER_ATTRIBUTES: [AttributeName; 4] = [AttributeName::Read, AttributeName::Write, AttributeName::Partials, AttributeName::CommitSite];

/// One parameter of a function after `&self`, as its ABI attribute makes it.
#[derive(Clone, Debug)]
pub enum FunctionParameter {
    /// The next entry of `reads`.
    Read(ReadParameter),
    /// The next entry of `writes`.
    Write(WriteParameter),
    /// The next entries of `partials`: the gradient of one write.
    Gradient(GradientParameter),
}

/// A `#[read]` parameter: its name, its Rust type, the `Read` it declares, and whether it is a whole array.
#[derive(Clone, Debug)]
pub struct ReadParameter {
    name: Ident,
    value_type: Type,
    read: TokenStream,
    whole_array: bool,
}

/// A `#[write]` parameter: its name, the `T` of its `&mut T`, and the `Write` it declares.
#[derive(Clone, Debug)]
pub struct WriteParameter {
    name: Ident,
    value_type: Type,
    write: TokenStream,
}

/// A `#[partials]` parameter: its name, the `N` of its `&mut [f64; N]`, the write it is the gradient of, the reads
/// it is taken against in order, and the span of its attribute.
#[derive(Clone, Debug)]
pub struct GradientParameter {
    name: Ident,
    length: Expr,
    of: GradientEntry,
    against: Vec<GradientEntry>,
}

/// One end of a partial as a gradient names it: a parameter, and the byte inside its layout (`name[byte_offset]`).
#[derive(Clone, Debug)]
struct GradientEntry {
    name: Ident,
    offset: Option<Expr>,
}

/// The one ABI attribute of a parameter, taken out of its attributes.
pub(crate) struct ParameterAttribute {
    attribute: Attribute,
    /// Which attribute it is.
    pub(crate) role: AttributeName,
}

impl FunctionParameter {
    /// The parameter `parameter`, its ABI attribute taken out of its attributes. A parameter with none is E1, with
    /// two E2, a commit site in a function E6; a read by reference, and a write or a gradient that is not a
    /// `&mut`, are E5.
    pub fn of(parameter: &mut PatType) -> syn::Result<Self> {
        let attribute = ParameterAttribute::take(parameter)?;
        let value_type = parameter.ty.as_ref();
        match attribute.role {
            AttributeName::Read => ReadParameter::of(&parameter.pat, value_type, &attribute).map(Self::Read),
            AttributeName::Write => WriteParameter::of(&parameter.pat, value_type, &attribute).map(Self::Write),
            AttributeName::Partials => GradientParameter::of(&parameter.pat, value_type, &attribute).map(Self::Gradient),
            _ => Err(AuthoringError::MisplacedAttribute { span: attribute.attribute.span() }.to_parse_error()),
        }
    }

    /// The parameter's name.
    pub fn name(&self) -> &Ident {
        match self {
            FunctionParameter::Read(read) => &read.name,
            FunctionParameter::Write(write) => &write.name,
            FunctionParameter::Gradient(gradient) => &gradient.name,
        }
    }

    /// The argument the unpacking passes the method for it: a read by value, a write or a gradient as `&mut`.
    pub fn argument(&self) -> TokenStream {
        let name = self.name();
        match self {
            FunctionParameter::Read(_) => quote!(#name),
            FunctionParameter::Write(_) | FunctionParameter::Gradient(_) => quote!(&mut #name),
        }
    }

    /// The name of a parameter's pattern, which must be a plain name.
    pub(crate) fn name_of(pattern: &Pat) -> syn::Result<Ident> {
        match pattern {
            Pat::Ident(pattern) => Ok(pattern.ident.clone()),
            other => Err(syn::Error::new(other.span(), "a parameter of an ABI function is a name")),
        }
    }

    /// The name of a parameter's pattern, as an error names it.
    fn name_text(pattern: &Pat) -> String {
        match pattern {
            Pat::Ident(pattern) => pattern.ident.unraw().to_string(),
            other => quote!(#other).to_string(),
        }
    }
}

impl ParameterAttribute {
    /// Takes the one ABI attribute out of the parameter's attributes; the other attributes stay. No ABI attribute
    /// is E1, at the parameter's name; two are E2, at the second.
    pub(crate) fn take(parameter: &mut PatType) -> syn::Result<Self> {
        let (abi, others): (Vec<Attribute>, Vec<Attribute>) = parameter.attrs.drain(..).partition(|attribute| Self::role_of(attribute).is_some());
        parameter.attrs = others;
        let name = FunctionParameter::name_text(&parameter.pat);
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
    pub(crate) fn role_of(attribute: &Attribute) -> Option<AttributeName> {
        let named = AttributeName::named(&attribute.path().get_ident()?.to_string())?;
        PARAMETER_ATTRIBUTES.contains(&named).then_some(named)
    }

    /// The arguments of the attribute: none when it is bare, the tokens inside its parentheses otherwise.
    pub(crate) fn arguments(&self) -> syn::Result<AttributeArguments> {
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

    /// The span of the attribute.
    pub(crate) fn span(&self) -> Span {
        self.attribute.span()
    }

    /// The type a write or a gradient fills: the `T` of a `&mut T`, else E5 at the type.
    fn filled_type(value_type: &Type) -> syn::Result<&Type> {
        match value_type {
            Type::Reference(reference) if reference.mutability.is_some() => Ok(reference.elem.as_ref()),
            other => Err(AuthoringError::WrongParameterMode { mode: ParameterMode::WriteNotMutableReference, span: other.span() }.to_parse_error()),
        }
    }
}

impl ReadParameter {
    /// The read a `#[read(<aspect>(<index>), element = n | whole_array)]` parameter declares; a reference is E5.
    pub(crate) fn of(pattern: &Pat, value_type: &Type, attribute: &ParameterAttribute) -> syn::Result<Self> {
        if let Type::Reference(reference) = value_type {
            return Err(AuthoringError::WrongParameterMode { mode: ParameterMode::ReadIsReference, span: reference.span() }.to_parse_error());
        }
        let name = FunctionParameter::name_of(pattern)?;
        let arguments = attribute.arguments()?;
        let Some((aspect, index)) = arguments.aspect() else {
            return Err(syn::Error::new(attribute.span(), "a read names its aspect: #[read(<aspect>(<index>))]"));
        };
        let whole_array = arguments.has_flag("whole_array");
        let element = match (arguments.field("element"), whole_array) {
            (Some(element), false) => quote!(.element(#element)),
            (Some(element), true) => return Err(syn::Error::new(element.span(), "a read is of one element or of the whole array, not both")),
            (None, _) => TokenStream::new(),
        };
        let read = quote!(::piperine_abi::shape::specification::Read::#aspect(#index) #element);
        Ok(Self { name, value_type: value_type.clone(), read, whole_array })
    }

    /// The statement of `<method>_specification` that declares this read, its position bound to the parameter's
    /// name when a gradient names it (`bound`).
    pub fn declaration(&self, specification: &Ident, bound: bool) -> TokenStream {
        let read = &self.read;
        let value_type = &self.value_type;
        let call = if self.whole_array { quote!(#specification.read_array(#read)) } else { quote!(#specification.read::<#value_type>(#read)) };
        Self::bound_or_not(&self.name, call, bound)
    }

    /// `let name = call;` when the position is used, else `call;`.
    fn bound_or_not(name: &Ident, call: TokenStream, bound: bool) -> TokenStream {
        if bound { quote!(let #name = #call;) } else { quote!(#call;) }
    }

    /// The statement of `<method>_from_frame` that takes this read, the `position`th, from the frame.
    pub fn frame_read(&self, frame: &Ident, position: usize) -> TokenStream {
        let name = &self.name;
        let value_type = &self.value_type;
        let at = PositionTokens::read(position);
        if self.whole_array {
            quote!(let #name: #value_type = #frame.array(#at)?;)
        } else {
            quote!(let #name = #frame.read::<#value_type>(#at)?;)
        }
    }

    /// The parameter's name.
    pub fn name(&self) -> &Ident {
        &self.name
    }
}

impl WriteParameter {
    /// The write a `#[write(<aspect>(<index>))]` parameter declares; a type that is not `&mut T` is E5.
    fn of(pattern: &Pat, value_type: &Type, attribute: &ParameterAttribute) -> syn::Result<Self> {
        let filled = ParameterAttribute::filled_type(value_type)?.clone();
        let name = FunctionParameter::name_of(pattern)?;
        let arguments = attribute.arguments()?;
        let Some((aspect, index)) = arguments.aspect() else {
            return Err(syn::Error::new(attribute.span(), "a write names its aspect: #[write(<aspect>(<index>))]"));
        };
        let write = quote!(::piperine_abi::shape::specification::Write::#aspect(#index));
        Ok(Self { name, value_type: filled, write })
    }

    /// The statement of `<method>_specification` that declares this write, its position bound to the parameter's
    /// name when a gradient is of it (`bound`).
    pub fn declaration(&self, specification: &Ident, bound: bool) -> TokenStream {
        let write = &self.write;
        let value_type = &self.value_type;
        ReadParameter::bound_or_not(&self.name, quote!(#specification.write::<#value_type>(#write)), bound)
    }

    /// The buffer the method fills: the default of its type.
    pub fn buffer(&self) -> TokenStream {
        let name = &self.name;
        let value_type = &self.value_type;
        quote!(let mut #name = <#value_type as ::core::default::Default>::default();)
    }

    /// The statement that stores the filled buffer as the `position`th write of the frame.
    pub fn frame_write(&self, frame: &Ident, position: usize) -> TokenStream {
        let name = &self.name;
        let at = PositionTokens::write(position);
        quote!(#frame.write(#at, &#name)?;)
    }

    /// The parameter's name.
    pub fn name(&self) -> &Ident {
        &self.name
    }
}

impl GradientParameter {
    /// The gradient a `#[partials(of = w, against(r, …))]` parameter is. A type that is not `&mut` is E5; an array
    /// whose length differs from the reads it lists is E4.
    fn of(pattern: &Pat, value_type: &Type, attribute: &ParameterAttribute) -> syn::Result<Self> {
        let filled = ParameterAttribute::filled_type(value_type)?;
        let Type::Array(array) = filled else {
            return Err(syn::Error::new(filled.span(), "a gradient is a `&mut [f64; N]`: one real per read it lists"));
        };
        let name = FunctionParameter::name_of(pattern)?;
        let arguments = attribute.arguments()?;
        let (Some(of), Some(against)) = (arguments.field("of"), arguments.list("against")) else {
            return Err(syn::Error::new(attribute.span(), "a gradient names its write and its reads: #[partials(of = w, against(r, ...))]"));
        };
        let of = GradientEntry::parse(of)?;
        let against = against.iter().map(GradientEntry::parse).collect::<syn::Result<Vec<_>>>()?;
        let gradient = Self { name, length: array.len.clone(), of, against };
        gradient.check_length(attribute.span())?;
        Ok(gradient)
    }

    /// E4: a length written as a literal that is not the number of reads listed.
    fn check_length(&self, span: Span) -> syn::Result<()> {
        let Expr::Lit(literal) = &self.length else { return Ok(()) };
        let Lit::Int(held) = &literal.lit else { return Ok(()) };
        let held: usize = held.base10_parse()?;
        if held == self.against.len() {
            return Ok(());
        }
        let write = self.of.name.unraw().to_string();
        Err(AuthoringError::GradientLengthMismatch { write, listed: self.against.len(), held, span }.to_parse_error())
    }

    /// E3: the write is a `#[write]` parameter of the function and each read a `#[read]` parameter of it.
    pub fn check_names(&self, function: &str, reads: &BTreeSet<String>, writes: &BTreeSet<String>) -> syn::Result<()> {
        let unknown = |entry: &GradientEntry, list: GradientList| {
            AuthoringError::UnknownGradientTarget { name: entry.name.unraw().to_string(), function: function.to_string(), list, span: entry.name.span() }.to_parse_error()
        };
        if !writes.contains(&self.of.name.to_string()) {
            return Err(unknown(&self.of, GradientList::Write));
        }
        match self.against.iter().find(|entry| !reads.contains(&entry.name.to_string())) {
            Some(entry) => Err(unknown(entry, GradientList::Read)),
            None => Ok(()),
        }
    }

    /// The name of the write the gradient is of.
    pub fn write_name(&self) -> &Ident {
        &self.of.name
    }

    /// The names of the reads the gradient is taken against.
    pub fn read_names(&self) -> impl Iterator<Item = &Ident> {
        self.against.iter().map(|entry| &entry.name)
    }

    /// The statements of `<method>_specification` that declare one partial per read listed, in order.
    pub fn declarations(&self, specification: &Ident) -> Vec<TokenStream> {
        let write = &self.of.name;
        self.against
            .iter()
            .map(|read| {
                let read_name = &read.name;
                match (&self.of.offset, &read.offset) {
                    (None, None) => quote!(#specification.partial(#write, #read_name);),
                    (write_offset, read_offset) => {
                        let write_offset = GradientEntry::offset_tokens(write_offset);
                        let read_offset = GradientEntry::offset_tokens(read_offset);
                        quote!(#specification.partial_at(#write, #write_offset, #read_name, #read_offset);)
                    }
                }
            })
            .collect()
    }

    /// The buffer the method fills: `N` zeros.
    pub fn buffer(&self) -> TokenStream {
        let name = &self.name;
        let length = &self.length;
        quote!(let mut #name = [0.0_f64; #length];)
    }

    /// The parameter's name.
    pub fn name(&self) -> &Ident {
        &self.name
    }

    /// The length of the gradient, as written.
    pub fn length(&self) -> &Expr {
        &self.length
    }
}

impl GradientEntry {
    /// `name` or `name[byte_offset]`.
    fn parse(written: &Expr) -> syn::Result<Self> {
        let (target, offset) = match written {
            Expr::Index(index) => (index.expr.as_ref(), Some(index.index.as_ref().clone())),
            other => (other, None),
        };
        match target {
            Expr::Path(path) if path.qself.is_none() => match path.path.get_ident() {
                Some(name) => Ok(Self { name: name.clone(), offset }),
                None => Err(Self::refused(target.span())),
            },
            other => Err(Self::refused(other.span())),
        }
    }

    /// The error of an entry that is neither form.
    fn refused(span: Span) -> syn::Error {
        syn::Error::new(span, "an entry of a gradient is a parameter's name, or `name[byte_offset]`")
    }

    /// The byte offset as an argument: 0 when none is written.
    fn offset_tokens(offset: &Option<Expr>) -> TokenStream {
        match offset {
            Some(offset) => quote!(#offset),
            None => quote!(0),
        }
    }
}

/// The tokens of a position of a function's frame.
struct PositionTokens;

impl PositionTokens {
    /// `ReadPosition::at(position)`.
    fn read(position: usize) -> TokenStream {
        let position = u32::try_from(position).unwrap_or(u32::MAX);
        quote!(::piperine_abi::shape::index::ReadPosition::at(#position))
    }

    /// `WritePosition::at(position)`.
    fn write(position: usize) -> TokenStream {
        let position = u32::try_from(position).unwrap_or(u32::MAX);
        quote!(::piperine_abi::shape::index::WritePosition::at(#position))
    }
}
