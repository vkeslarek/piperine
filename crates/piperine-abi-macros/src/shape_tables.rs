//! `#[shape_tables]`: on a struct whose fields are typed table indices, adds `declare`, which adds each field's
//! entry to a shape builder in field order and returns the struct of the indices it got back. Each field carries
//! one table attribute (`#[continuous_pin(...)]`, `#[discrete_pin(...)]`, `#[event_pin(...)]`); the field's name is
//! the entry's name unless `name = "…"` overrides it, and `linkage = …` is the `Linkage` constructor of the same
//! name. The expansion is the author's struct without the table attributes, and one inherent `impl` holding
//! `declare`; every path it writes starts at `::piperine_abi` or `::core`.
//!
//! Data path: the attribute and the struct → `ShapeTablesExpansion::parse` (one `TableEntry` per field, its
//! arguments checked against the closed key set of its table) → `ShapeTablesExpansion::expand` → the struct and
//! its `declare`.

use proc_macro2::{Span, TokenStream};
use quote::{quote, quote_spanned};
use syn::ext::IdentExt;
use syn::spanned::Spanned;
use syn::{Attribute, Expr, Fields, Ident, ItemStruct, LitStr, Meta};

use crate::arguments::{Argument, ArgumentValue, AttributeArguments, AttributeName};
use crate::authoring_error::AuthoringError;

/// The tables a field of a `#[shape_tables]` struct may be an entry of, in the order of the catalogue.
const TABLE_ATTRIBUTES: [AttributeName; 9] = [
    AttributeName::ContinuousPin,
    AttributeName::DiscretePin,
    AttributeName::EventPin,
    AttributeName::Term,
    AttributeName::Limit,
    AttributeName::SmallSignalSource,
    AttributeName::Crossing,
    AttributeName::OperatingPointVariable,
    AttributeName::Trace,
];

/// A `#[shape_tables]` struct, read: the author's struct without its table attributes, and one entry per field.
#[derive(Clone, Debug)]
pub struct ShapeTablesExpansion {
    item: ItemStruct,
    entries: Vec<TableEntry>,
}

/// One field of the struct: the entry it declares, as the statement that adds it to the builder.
#[derive(Clone, Debug)]
struct TableEntry {
    field: Ident,
    declaration: TokenStream,
}

impl ShapeTablesExpansion {
    /// Reads the struct `item` under the arguments `attribute` (which take no key). A field with no table
    /// attribute, a field with two, a key outside its table's closed set and a pin with no linkage are refused at
    /// the offending token.
    pub fn parse(attribute: TokenStream, item: TokenStream) -> syn::Result<Self> {
        AttributeArguments::parse(AttributeName::ShapeTables, attribute)?;
        let mut item: ItemStruct = syn::parse2(item)
            .map_err(|error| syn::Error::new(error.span(), "#[shape_tables] is on a struct whose fields are typed table indices"))?;
        let Fields::Named(fields) = &mut item.fields else {
            return Err(syn::Error::new(item.ident.span(), "#[shape_tables] is on a struct with named fields: each field is one entry"));
        };
        let mut entries = Vec::new();
        for field in fields.named.iter_mut() {
            let name = field.ident.clone().ok_or_else(|| syn::Error::new(field.span(), "a field of #[shape_tables] has a name"))?;
            let (attribute, arguments) = Self::table_attribute(&name, &mut field.attrs)?;
            entries.push(TableEntry::read(name, &attribute, arguments)?);
        }
        Ok(Self { item, entries })
    }

    /// The tokens of an attribute call: the expansion, or the error with the author's struct.
    pub fn expand_or_refuse(attribute: TokenStream, item: TokenStream) -> TokenStream {
        match Self::parse(attribute, item.clone()) {
            Ok(expansion) => expansion.expand(),
            Err(error) => {
                let refused = error.to_compile_error();
                quote!(#refused #item)
            }
        }
    }

    /// The author's struct without its table attributes, and the inherent `impl` that holds `declare`.
    pub fn expand(&self) -> TokenStream {
        let item = &self.item;
        let name = &item.ident;
        let visibility = &item.vis;
        let (implementation_generics, type_generics, where_clause) = item.generics.split_for_impl();
        let shape = TableEntry::builder();
        let declarations = self.entries.iter().map(|entry| &entry.declaration);
        let fields = self.entries.iter().map(|entry| &entry.field);
        quote! {
            #item
            impl #implementation_generics #name #type_generics #where_clause {
                #[doc = " Adds the entry of each field to `shape`, in field order, and returns where each one is."]
                #visibility fn declare(#shape: &mut ::piperine_abi::shape::builder::ShapeBuilder<'_>) -> Self {
                    #(#declarations)*
                    Self { #(#fields),* }
                }
            }
        }
    }

    /// Takes the one table attribute out of `attributes` and parses its arguments; the other attributes stay.
    fn table_attribute(field: &Ident, attributes: &mut Vec<Attribute>) -> syn::Result<(Attribute, AttributeArguments)> {
        let (tables, others): (Vec<Attribute>, Vec<Attribute>) = attributes.drain(..).partition(|attribute| Self::table_of(attribute).is_some());
        *attributes = others;
        let name = field.unraw().to_string();
        match tables.as_slice() {
            [] => Err(AuthoringError::FieldWithoutTable { name, span: field.span() }.to_parse_error()),
            [table] => Ok((table.clone(), Self::arguments_of(table)?)),
            [_, second, ..] => Err(AuthoringError::FieldWithTwoTables { name, span: second.span() }.to_parse_error()),
        }
    }

    /// The table an attribute names, if it is one of the nine table attributes.
    fn table_of(attribute: &Attribute) -> Option<AttributeName> {
        let named = AttributeName::named(&attribute.path().get_ident()?.to_string())?;
        TABLE_ATTRIBUTES.contains(&named).then_some(named)
    }

    /// The arguments of a table attribute: none when it is bare, the tokens inside its parentheses otherwise.
    fn arguments_of(attribute: &Attribute) -> syn::Result<AttributeArguments> {
        let table = Self::table_of(attribute).ok_or_else(|| syn::Error::new(attribute.span(), "not a table attribute"))?;
        let tokens = match &attribute.meta {
            Meta::Path(_) => TokenStream::new(),
            Meta::List(list) => list.tokens.clone(),
            Meta::NameValue(value) => {
                return Err(syn::Error::new(value.eq_token.span, format!("#[{}] takes its keys in parentheses: #[{}(...)]", table.name(), table.name())));
            }
        };
        AttributeArguments::parse(table, tokens)
    }
}

impl TableEntry {
    /// The builder `declare` takes, named so that no field of the author's can shadow it.
    fn builder() -> Ident {
        Ident::new("shape", Span::mixed_site())
    }

    /// The entry of the field `field` under the table attribute `attribute`.
    fn read(field: Ident, attribute: &Attribute, arguments: AttributeArguments) -> syn::Result<Self> {
        let declaration = match arguments.attribute() {
            AttributeName::ContinuousPin => Self::continuous_pin(&field, attribute, &arguments)?,
            AttributeName::DiscretePin => Self::discrete_pin(&field, attribute, &arguments)?,
            AttributeName::EventPin => Self::event_pin(&field, attribute, &arguments)?,
            other => {
                return Err(syn::Error::new(attribute.span(), format!("#[shape_tables] does not declare a #[{}] field yet", other.name())));
            }
        };
        Ok(Self { field, declaration })
    }

    /// `let field = shape.continuous_pin(ContinuousPinSpecification::new(name, linkage) …);`
    fn continuous_pin(field: &Ident, attribute: &Attribute, arguments: &AttributeArguments) -> syn::Result<TokenStream> {
        let name = Self::entry_name(field, arguments);
        let linkage = Self::linkage(attribute, arguments)?;
        let calls = Self::builder_calls(arguments);
        let shape = Self::builder();
        Ok(quote! {
            let #field = #shape.continuous_pin(
                ::piperine_abi::shape::specification::ContinuousPinSpecification::new(#name, #linkage) #(#calls)*
            );
        })
    }

    /// `let field = shape.discrete_pin(DiscretePinSpecification::new(name, &layout, linkage) …);`
    fn discrete_pin(field: &Ident, attribute: &Attribute, arguments: &AttributeArguments) -> syn::Result<TokenStream> {
        let name = Self::entry_name(field, arguments);
        let linkage = Self::linkage(attribute, arguments)?;
        let layout = arguments
            .field("layout")
            .ok_or_else(|| syn::Error::new(attribute.span(), "a discrete pin names the layout of its net: #[discrete_pin(layout = ...)]"))?;
        let calls = Self::builder_calls(arguments);
        let shape = Self::builder();
        Ok(quote! {
            let #field = #shape.discrete_pin(
                ::piperine_abi::shape::specification::DiscretePinSpecification::new(#name, &#layout, #linkage) #(#calls)*
            );
        })
    }

    /// `let field = shape.event_pin(EventPinSpecification::new(name, linkage));`
    fn event_pin(field: &Ident, attribute: &Attribute, arguments: &AttributeArguments) -> syn::Result<TokenStream> {
        let name = Self::entry_name(field, arguments);
        let linkage = Self::linkage(attribute, arguments)?;
        let shape = Self::builder();
        Ok(quote! {
            let #field = #shape.event_pin(::piperine_abi::shape::specification::EventPinSpecification::new(#name, #linkage));
        })
    }

    /// The entry's name: `name = …` when written, else the field's own name.
    fn entry_name(field: &Ident, arguments: &AttributeArguments) -> TokenStream {
        match arguments.field("name") {
            Some(name) => quote!(#name),
            None => {
                let name = LitStr::new(&field.unraw().to_string(), field.span());
                quote!(#name)
            }
        }
    }

    /// The linkage the attribute writes, as `Linkage` constructors; a pin with none is refused at the attribute.
    fn linkage(attribute: &Attribute, arguments: &AttributeArguments) -> syn::Result<TokenStream> {
        let linkage = arguments
            .field("linkage")
            .ok_or_else(|| syn::Error::new(attribute.span(), format!("a pin names its linkage: #[{}(linkage = ...)]", arguments.attribute().name())))?;
        LinkageExpression::of(linkage)
    }

    /// One builder call per written key that refines the specification, in the order written: a flag sets its
    /// `DiscretePinFlag`, `initial_value` is the bytes of a constant, any other key is the method of its name.
    fn builder_calls(arguments: &AttributeArguments) -> Vec<TokenStream> {
        arguments.arguments().iter().filter(|argument| !matches!(argument.key.to_string().as_str(), "name" | "linkage" | "layout")).map(Self::builder_call).collect()
    }

    /// The builder call of one key.
    fn builder_call(argument: &Argument) -> TokenStream {
        let key = &argument.key;
        match &argument.value {
            ArgumentValue::Flag => {
                let flag = Ident::new(&SnakeCase::to_camel_case(&key.to_string()), key.span());
                quote_spanned!(key.span()=> .flag(::piperine_abi::shape::specification::DiscretePinFlag::#flag))
            }
            ArgumentValue::Field(value) if key == "initial_value" => {
                quote_spanned!(key.span()=> .initial_value(::piperine_abi::raw::PlainOldData::as_bytes(&const { #value })))
            }
            ArgumentValue::Field(value) => quote_spanned!(key.span()=> .#key(#value)),
            ArgumentValue::List(values) => quote_spanned!(key.span()=> .#key(#(#values),*)),
            ArgumentValue::Aspect { aspect, index } => quote_spanned!(aspect.span()=> .#aspect(#index)),
        }
    }
}

/// The linkage an author writes, mapped to the `Linkage` constructors: `parameter` is `Linkage::parameter()`,
/// `port(0)` is `Linkage::port(0)`, and a method after it (`port(0).optional()`) stays a method of the linkage.
/// The macro knows no list of constructors: a name that is none is `rustc`'s error at the author's token.
struct LinkageExpression;

impl LinkageExpression {
    /// The constructor call of `written`, or the error that it is not one.
    fn of(written: &Expr) -> syn::Result<TokenStream> {
        match written {
            Expr::Path(path) if path.qself.is_none() => {
                let constructor = Self::constructor(&path.path)?;
                Ok(quote_spanned!(constructor.span()=> ::piperine_abi::shape::specification::Linkage::#constructor()))
            }
            Expr::Call(call) => {
                let Expr::Path(path) = call.func.as_ref() else { return Err(Self::refused(written)) };
                let constructor = Self::constructor(&path.path)?;
                let arguments = call.args.iter();
                Ok(quote_spanned!(constructor.span()=> ::piperine_abi::shape::specification::Linkage::#constructor(#(#arguments),*)))
            }
            Expr::MethodCall(call) => {
                let receiver = Self::of(&call.receiver)?;
                let method = &call.method;
                let arguments = call.args.iter();
                Ok(quote_spanned!(method.span()=> #receiver.#method(#(#arguments),*)))
            }
            other => Err(Self::refused(other)),
        }
    }

    /// The constructor a path names: one identifier.
    fn constructor(path: &syn::Path) -> syn::Result<Ident> {
        path.get_ident().cloned().ok_or_else(|| syn::Error::new(path.span(), "a linkage is one constructor of Linkage: `port(0)`, `parameter`, `private`, …"))
    }

    /// The error that `written` is no linkage.
    fn refused(written: &Expr) -> syn::Error {
        syn::Error::new(written.span(), "a linkage is one constructor of Linkage: `port(0)`, `parameter`, `private`, …, and `.optional()` after it")
    }
}

/// A key written in snake case, turned into the variant of the same name.
struct SnakeCase;

impl SnakeCase {
    /// `relaxed_loop_allowed` → `RelaxedLoopAllowed`.
    fn to_camel_case(snake: &str) -> String {
        snake
            .split('_')
            .map(|word| {
                let mut characters = word.chars();
                characters.next().map(|first| first.to_uppercase().chain(characters).collect::<String>()).unwrap_or_default()
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::expansion_golden::{ExpansionAudit, ExpansionGolden};

    /// Structs written as source, read by the expansion.
    struct Written;

    impl Written {
        /// The tokens of `source`.
        fn tokens(source: &str) -> TokenStream {
            source.parse().expect("tokens")
        }

        /// The expansion of the struct `source` under a bare `#[shape_tables]`.
        fn expansion(source: &str) -> TokenStream {
            ShapeTablesExpansion::parse(TokenStream::new(), Self::tokens(source)).expect("the struct is read").expand()
        }

        /// The error the struct `source` is refused with.
        fn refusal(source: &str) -> syn::Error {
            ShapeTablesExpansion::parse(TokenStream::new(), Self::tokens(source)).expect_err("the struct is refused")
        }

        /// The source text the span of `error` covers.
        fn covered_text(error: &syn::Error) -> String {
            error.span().source_text().unwrap_or_default()
        }
    }

    /// Three pins, one of each table, with their linkage and the keys of a discrete pin.
    const PINS: &str = r#"
        /// Where each pin of a gate is.
        pub struct GateTables {
            /// The input.
            #[continuous_pin(linkage = port(0), unit = "V", potential_tolerance = 1.0e-6)]
            input: ContinuousPinIndex,
            #[discrete_pin(linkage = parameter.optional(), layout = F64, initial_value = 1.0e3_f64, structural)]
            threshold: DiscretePinIndex,
            #[event_pin(name = "clock", linkage = start)]
            trigger: EventPinIndex,
        }
    "#;

    #[test]
    fn the_expansion_of_three_pins_equals_its_golden_and_passes_the_audit() {
        let expansion = Written::expansion(PINS);
        assert_eq!(ExpansionGolden::of_the_crate().compare("pins", &expansion), Ok(()));
        let audit = ExpansionAudit::of(&Written::tokens(PINS)).expect("the author's struct");
        assert_eq!(audit.violations(&expansion), Ok(Vec::new()));
    }

    #[test]
    fn a_field_with_no_table_attribute_is_refused_at_the_field() {
        let refused = Written::refusal("struct Tables { #[continuous_pin(linkage = port(0))] p: ContinuousPinIndex, n: ContinuousPinIndex }");
        assert!(refused.to_string().starts_with("`n` is in no table: add #[continuous_pin(...)]"), "{refused}");
        let at_the_field = AuthoringError::FieldWithoutTable { name: "n".into(), span: Span::call_site() };
        assert_eq!(at_the_field.number(), "E1");
        assert_eq!(refused.to_string(), at_the_field.to_string());
        assert_eq!(Written::covered_text(&refused), "n");
    }

    #[test]
    fn a_field_with_two_table_attributes_is_refused_at_the_second() {
        let refused = Written::refusal("struct Tables { #[event_pin(linkage = start)] #[event_pin(linkage = settle)] e: EventPinIndex }");
        assert_eq!(refused.to_string(), "`e` has two table attributes; a field is one entry of one table");
        assert_eq!(Written::covered_text(&refused), "#[event_pin(linkage = settle)]");
    }

    #[test]
    fn a_pin_with_no_linkage_and_a_discrete_pin_with_no_layout_are_refused() {
        let no_linkage = Written::refusal("struct Tables { #[continuous_pin] p: ContinuousPinIndex }");
        assert_eq!(no_linkage.to_string(), "a pin names its linkage: #[continuous_pin(linkage = ...)]");
        let no_layout = Written::refusal("struct Tables { #[discrete_pin(linkage = parameter)] r: DiscretePinIndex }");
        assert_eq!(no_layout.to_string(), "a discrete pin names the layout of its net: #[discrete_pin(layout = ...)]");
    }

    #[test]
    fn a_key_outside_the_table_is_refused_at_the_key() {
        let refused = Written::refusal("struct Tables { #[event_pin(linkage = start, unit = \"V\")] e: EventPinIndex }");
        assert_eq!(refused.to_string(), "unknown key `unit`; `event_pin` takes: name, linkage");
        assert_eq!(Written::covered_text(&refused), "unit");
    }

    #[test]
    fn a_linkage_that_is_no_constructor_is_refused_at_it() {
        let refused = Written::refusal("struct Tables { #[event_pin(linkage = 3 + 4)] e: EventPinIndex }");
        assert!(refused.to_string().starts_with("a linkage is one constructor of Linkage"), "{refused}");
        assert_eq!(Written::covered_text(&refused), "3 + 4");
    }

    #[test]
    fn what_is_no_struct_of_named_fields_and_an_argument_of_the_entry_are_refused() {
        assert!(Written::refusal("enum Tables { A }").to_string().contains("on a struct"));
        assert!(Written::refusal("struct Tables(ContinuousPinIndex);").to_string().contains("named fields"));
        let keyed = ShapeTablesExpansion::parse(Written::tokens("tables = Other"), Written::tokens("struct Tables {}")).expect_err("no key");
        assert_eq!(keyed.to_string(), "unknown key `tables`; `shape_tables` takes: no arguments");
    }

    #[test]
    fn a_table_the_expansion_does_not_declare_yet_is_refused_by_name() {
        let refused = Written::refusal("struct Tables { #[limit] l: LimitIndex }");
        assert_eq!(refused.to_string(), "#[shape_tables] does not declare a #[limit] field yet");
    }

    #[test]
    fn a_refused_struct_is_emitted_with_its_error() {
        let refused = ShapeTablesExpansion::expand_or_refuse(TokenStream::new(), Written::tokens("struct Tables { n: ContinuousPinIndex }")).to_string();
        assert!(refused.contains("compile_error") && refused.contains("struct Tables"), "{refused}");
    }

    #[test]
    fn a_flag_names_the_variant_of_the_same_words() {
        assert_eq!(SnakeCase::to_camel_case("relaxed_loop_allowed"), "RelaxedLoopAllowed");
        assert_eq!(SnakeCase::to_camel_case("structural"), "Structural");
    }
}
