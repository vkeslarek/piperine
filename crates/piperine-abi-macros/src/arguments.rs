//! The arguments of the seventeen attributes, parsed against a closed set of keys per attribute: flags bare
//! (`structural`), fields `key = value`, lists `key(a, b)`, and an aspect as `aspect(index)`. The author's spans
//! are kept on every key and value, so an error lands on the token that is wrong. The macro knows no catalogue
//! of the contract: an aspect is any identifier here, and `rustc` judges the expression the expansion puts it in.

use proc_macro2::TokenStream;
use syn::ext::IdentExt;
use syn::parse::{ParseStream, Parser};
use syn::punctuated::Punctuated;
use syn::{Expr, Ident, Token};

use crate::authoring_error::AuthoringError;

/// The seventeen attributes: four entries and thirteen helpers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttributeName {
    /// Entry: on a struct of typed table indices.
    ShapeTables,
    /// Helper: a continuous pin field.
    ContinuousPin,
    /// Helper: a discrete pin field.
    DiscretePin,
    /// Helper: an event pin field.
    EventPin,
    /// Helper: a term field.
    Term,
    /// Helper: a limit field.
    Limit,
    /// Helper: a small-signal source field.
    SmallSignalSource,
    /// Helper: a crossing field.
    Crossing,
    /// Helper: an operating-point variable field.
    OperatingPointVariable,
    /// Helper: a trace field.
    Trace,
    /// Entry: on an inherent `impl` block.
    DeviceCode,
    /// Entry: on a method that is a function.
    Function,
    /// Entry: on a method that is a reaction.
    Reaction,
    /// Helper: a parameter that is one entry of `reads`.
    Read,
    /// Helper: a parameter that is one entry of `writes`.
    Write,
    /// Helper: a parameter that is the gradient of one write.
    Partials,
    /// Helper: a parameter that is a commit site.
    CommitSite,
}

/// How a key is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyShape {
    /// Bare: `structural`.
    Flag,
    /// A field: `key = value`.
    Field,
    /// A list: `key(a, b)`.
    List,
}

/// One key of an attribute.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeySpecification {
    /// The key as written.
    pub name: &'static str,
    /// How it is written.
    pub shape: KeyShape,
}

impl KeySpecification {
    /// A bare flag.
    const fn flag(name: &'static str) -> Self {
        Self { name, shape: KeyShape::Flag }
    }

    /// A `key = value` field.
    const fn field(name: &'static str) -> Self {
        Self { name, shape: KeyShape::Field }
    }

    /// A `key(a, b)` list.
    const fn list(name: &'static str) -> Self {
        Self { name, shape: KeyShape::List }
    }
}

impl AttributeName {
    /// Every attribute, in the order of the catalogue.
    pub const ALL: [AttributeName; 17] = [
        AttributeName::ShapeTables,
        AttributeName::ContinuousPin,
        AttributeName::DiscretePin,
        AttributeName::EventPin,
        AttributeName::Term,
        AttributeName::Limit,
        AttributeName::SmallSignalSource,
        AttributeName::Crossing,
        AttributeName::OperatingPointVariable,
        AttributeName::Trace,
        AttributeName::DeviceCode,
        AttributeName::Function,
        AttributeName::Reaction,
        AttributeName::Read,
        AttributeName::Write,
        AttributeName::Partials,
        AttributeName::CommitSite,
    ];

    /// The attribute as written after `#[`.
    pub const fn name(self) -> &'static str {
        match self {
            AttributeName::ShapeTables => "shape_tables",
            AttributeName::ContinuousPin => "continuous_pin",
            AttributeName::DiscretePin => "discrete_pin",
            AttributeName::EventPin => "event_pin",
            AttributeName::Term => "term",
            AttributeName::Limit => "limit",
            AttributeName::SmallSignalSource => "small_signal_source",
            AttributeName::Crossing => "crossing",
            AttributeName::OperatingPointVariable => "operating_point_variable",
            AttributeName::Trace => "trace",
            AttributeName::DeviceCode => "device_code",
            AttributeName::Function => "function",
            AttributeName::Reaction => "reaction",
            AttributeName::Read => "read",
            AttributeName::Write => "write",
            AttributeName::Partials => "partials",
            AttributeName::CommitSite => "commit_site",
        }
    }

    /// The attribute named `name`, if it is one of the seventeen.
    pub fn named(name: &str) -> Option<AttributeName> {
        Self::ALL.into_iter().find(|attribute| attribute.name() == name)
    }

    /// Whether the attribute is one of the four macros, not a helper that sits beside the author's declarations.
    #[cfg(test)]
    pub const fn is_macro(self) -> bool {
        matches!(self, AttributeName::ShapeTables | AttributeName::DeviceCode | AttributeName::Function | AttributeName::Reaction)
    }

    /// Whether the first argument is an aspect written `aspect(index)`.
    pub const fn takes_aspect(self) -> bool {
        matches!(self, AttributeName::Read | AttributeName::Write | AttributeName::CommitSite)
    }

    /// The closed set of keys the attribute takes besides its aspect.
    pub fn keys(self) -> Vec<KeySpecification> {
        let name = KeySpecification::field("name");
        match self {
            AttributeName::ShapeTables => vec![],
            AttributeName::ContinuousPin => vec![
                name,
                KeySpecification::field("linkage"),
                KeySpecification::field("unit"),
                KeySpecification::field("hold_potential"),
                KeySpecification::field("potential_tolerance"),
                KeySpecification::field("flow_tolerance"),
            ],
            AttributeName::DiscretePin => vec![
                name,
                KeySpecification::field("linkage"),
                KeySpecification::field("layout"),
                KeySpecification::field("unit"),
                KeySpecification::field("initial_value"),
                KeySpecification::field("element_count"),
                KeySpecification::flag("untracked"),
                KeySpecification::flag("record_stream"),
                KeySpecification::flag("relaxed_loop_allowed"),
                KeySpecification::flag("structural"),
                KeySpecification::flag("where_condition"),
            ],
            AttributeName::EventPin => vec![name, KeySpecification::field("linkage")],
            AttributeName::Term => vec![
                name,
                KeySpecification::field("operator"),
                KeySpecification::field("positive"),
                KeySpecification::field("negative"),
                KeySpecification::field("state_tolerance"),
                KeySpecification::field("maximum_delay"),
                KeySpecification::field("compaction_relative_tolerance"),
                KeySpecification::field("compaction_absolute_tolerance"),
                KeySpecification::field("interpolation"),
            ],
            AttributeName::Limit => vec![name],
            AttributeName::SmallSignalSource => vec![name, KeySpecification::field("kind")],
            AttributeName::Crossing => vec![
                name,
                KeySpecification::field("event_pin"),
                KeySpecification::field("time_tolerance"),
                KeySpecification::field("value_tolerance"),
            ],
            AttributeName::OperatingPointVariable | AttributeName::Trace => vec![name, KeySpecification::field("layout")],
            AttributeName::DeviceCode => vec![KeySpecification::field("tables")],
            AttributeName::Function => vec![name, KeySpecification::flag("owns_limit_correction")],
            AttributeName::Reaction => vec![KeySpecification::list("triggering_events"), KeySpecification::flag("irreversible")],
            AttributeName::Read => vec![KeySpecification::field("element"), KeySpecification::flag("whole_array")],
            AttributeName::Write => vec![],
            AttributeName::Partials => vec![KeySpecification::field("of"), KeySpecification::list("against")],
            AttributeName::CommitSite => vec![
                KeySpecification::field("offset"),
                KeySpecification::field("length"),
                KeySpecification::field("minimum_delay"),
                KeySpecification::flag("replaces_pending"),
            ],
        }
    }

    /// The keys as the error of an unknown key lists them: the aspect form first, then each key by name.
    pub fn allowed_keys(self) -> String {
        let aspect = self.takes_aspect().then(|| "<aspect>(<index>)".to_string());
        let named = self.keys().into_iter().map(|key| key.name.to_string());
        let all: Vec<String> = aspect.into_iter().chain(named).collect();
        if all.is_empty() { "no arguments".to_string() } else { all.join(", ") }
    }
}

/// The value of one argument, with the author's tokens.
#[derive(Clone, Debug)]
pub enum ArgumentValue {
    /// A bare flag.
    Flag,
    /// The expression of `key = value`.
    Field(Expr),
    /// The expressions of `key(a, b)`.
    List(Vec<Expr>),
    /// An aspect and its index: `aspect(index)`.
    Aspect {
        /// The aspect, as written.
        aspect: Ident,
        /// The index expression.
        index: Expr,
    },
}

/// One argument: its key as the author wrote it (with its span) and its value.
#[derive(Clone, Debug)]
pub struct Argument {
    /// The key, or for an aspect the aspect itself.
    pub key: Ident,
    /// The value.
    pub value: ArgumentValue,
}

/// The arguments of one attribute, in the order written.
#[derive(Clone, Debug)]
pub struct AttributeArguments {
    attribute: AttributeName,
    arguments: Vec<Argument>,
}

impl AttributeArguments {
    /// Parses the tokens between the parentheses of `attribute` (none when the attribute is bare) against its
    /// closed key set. An unknown key is error E10, with the allowed keys, at the key's span.
    pub fn parse(attribute: AttributeName, tokens: TokenStream) -> syn::Result<Self> {
        let arguments = (|input: ParseStream| Self::read(attribute, input)).parse2(tokens)?;
        Ok(Self { attribute, arguments })
    }

    /// The attribute the arguments belong to.
    pub fn attribute(&self) -> AttributeName {
        self.attribute
    }

    /// Every argument, in the order written.
    pub fn arguments(&self) -> &[Argument] {
        &self.arguments
    }

    /// The argument with the key `key`.
    pub fn get(&self, key: &str) -> Option<&Argument> {
        self.arguments.iter().find(|argument| argument.key == key && !matches!(argument.value, ArgumentValue::Aspect { .. }))
    }

    /// Whether the flag `key` is written.
    pub fn has_flag(&self, key: &str) -> bool {
        matches!(self.get(key), Some(Argument { value: ArgumentValue::Flag, .. }))
    }

    /// The expression of the field `key`, if written.
    pub fn field(&self, key: &str) -> Option<&Expr> {
        match self.get(key)?.value {
            ArgumentValue::Field(ref expression) => Some(expression),
            _ => None,
        }
    }

    /// The expressions of the list `key`, if written.
    pub fn list(&self, key: &str) -> Option<&[Expr]> {
        match self.get(key)?.value {
            ArgumentValue::List(ref expressions) => Some(expressions),
            _ => None,
        }
    }

    /// The aspect and its index, if the attribute was given one.
    pub fn aspect(&self) -> Option<(&Ident, &Expr)> {
        self.arguments.iter().find_map(|argument| match &argument.value {
            ArgumentValue::Aspect { aspect, index } => Some((aspect, index)),
            _ => None,
        })
    }

    /// Reads every argument of the attribute.
    fn read(attribute: AttributeName, input: ParseStream) -> syn::Result<Vec<Argument>> {
        let mut arguments: Vec<Argument> = Vec::new();
        while !input.is_empty() {
            let argument = Self::read_one(attribute, input, &arguments)?;
            arguments.push(argument);
            if !input.is_empty() {
                input.parse::<Token![,]>()?;
            }
        }
        Ok(arguments)
    }

    /// Reads one argument and checks it against the closed set of the attribute and the arguments before it.
    fn read_one(attribute: AttributeName, input: ParseStream, before: &[Argument]) -> syn::Result<Argument> {
        let key = Ident::parse_any(input)?;
        let Some(specification) = attribute.keys().into_iter().find(|specification| key == specification.name) else {
            return Self::read_aspect(attribute, input, key, before);
        };
        if before.iter().any(|argument| argument.key == key) {
            return Err(syn::Error::new(key.span(), format!("`{key}` is written twice in #[{}]", attribute.name())));
        }
        let value = match specification.shape {
            KeyShape::Flag => ArgumentValue::Flag,
            KeyShape::Field => Self::read_field(&key, input)?,
            KeyShape::List => Self::read_list(&key, input)?,
        };
        Ok(Argument { key, value })
    }

    /// `key = value`, or the error that the key takes a value.
    fn read_field(key: &Ident, input: ParseStream) -> syn::Result<ArgumentValue> {
        if !input.peek(Token![=]) {
            return Err(syn::Error::new(key.span(), format!("`{key}` takes a value: {key} = ...")));
        }
        input.parse::<Token![=]>()?;
        Ok(ArgumentValue::Field(input.parse()?))
    }

    /// `key(a, b)`, or the error that the key takes a list.
    fn read_list(key: &Ident, input: ParseStream) -> syn::Result<ArgumentValue> {
        if !input.peek(syn::token::Paren) {
            return Err(syn::Error::new(key.span(), format!("`{key}` takes a list: {key}(...)")));
        }
        let content;
        syn::parenthesized!(content in input);
        let expressions = Punctuated::<Expr, Token![,]>::parse_terminated(&content)?;
        Ok(ArgumentValue::List(expressions.into_iter().collect()))
    }

    /// A key that is not in the closed set: the aspect of an attribute that takes one, else error E10.
    fn read_aspect(attribute: AttributeName, input: ParseStream, key: Ident, before: &[Argument]) -> syn::Result<Argument> {
        let aspect_taken = before.iter().any(|argument| matches!(argument.value, ArgumentValue::Aspect { .. }));
        if attribute.takes_aspect() && !aspect_taken && input.peek(syn::token::Paren) {
            let content;
            syn::parenthesized!(content in input);
            let index: Expr = content.parse()?;
            return Ok(Argument { value: ArgumentValue::Aspect { aspect: key.clone(), index }, key });
        }
        Err(AuthoringError::UnknownKey { key: key.to_string(), attribute: attribute.name(), allowed: attribute.allowed_keys(), span: key.span() }.to_parse_error())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The arguments of `attribute` written as `source`.
    struct Written;

    impl Written {
        fn parse(attribute: AttributeName, source: &str) -> syn::Result<AttributeArguments> {
            AttributeArguments::parse(attribute, source.parse().expect("tokens"))
        }

        fn message(attribute: AttributeName, source: &str) -> String {
            Self::parse(attribute, source).expect_err("the arguments are refused").to_string()
        }
    }

    /// The table of the attributes of the specification (`docs/abi/annex_e_rust_authoring.md`), read as data:
    /// one row per attribute with its kind, its aspect form and its keys, each as the text writes it.
    struct SpecificationTable {
        rows: Vec<SpecificationRow>,
    }

    /// One row of the table of the attributes.
    #[derive(Debug, PartialEq, Eq)]
    struct SpecificationRow {
        name: String,
        is_macro: bool,
        takes_aspect: bool,
        keys: Vec<(String, KeyShape)>,
    }

    impl SpecificationTable {
        /// The heading that opens the table in the specification.
        const HEADING: &'static str = "### E.4.2 The table of the attributes";

        /// The table of the specification file.
        fn read() -> SpecificationTable {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/abi/annex_e_rust_authoring.md");
            Self::of(&std::fs::read_to_string(path).expect("the specification of the Rust authoring surface"))
        }

        /// The table under the heading in `text`: the rows up to the next heading.
        fn of(text: &str) -> SpecificationTable {
            let section = text.split(Self::HEADING).nth(1).unwrap_or("");
            let section = section.split("\n#").next().unwrap_or("");
            let rows = section.lines().filter(|line| line.starts_with("| `")).map(SpecificationRow::parse).collect();
            SpecificationTable { rows }
        }

        /// What the specification and the crate disagree on, one line each: an attribute or a key in one and not the other.
        fn differences(&self) -> Vec<String> {
            let crate_rows: Vec<SpecificationRow> = AttributeName::ALL.iter().map(|attribute| SpecificationRow::of_crate(*attribute)).collect();
            let mut found = Vec::new();
            for row in &crate_rows {
                match self.rows.iter().find(|written| written.name == row.name) {
                    None => found.push(format!("`{}` is in the crate and not in the specification", row.name)),
                    Some(written) if written != row => found.push(format!("`{}` differs: the specification has {written:?}, the crate {row:?}", row.name)),
                    Some(_) => {}
                }
            }
            for written in &self.rows {
                if !crate_rows.iter().any(|row| row.name == written.name) {
                    found.push(format!("`{}` is in the specification and not in the crate", written.name));
                }
            }
            found
        }
    }

    impl SpecificationRow {
        /// The row of an attribute as the crate has it.
        fn of_crate(attribute: AttributeName) -> SpecificationRow {
            SpecificationRow {
                name: attribute.name().to_string(),
                is_macro: attribute.is_macro(),
                takes_aspect: attribute.takes_aspect(),
                keys: attribute.keys().into_iter().map(|key| (key.name.to_string(), key.shape)).collect(),
            }
        }

        /// A row of the table: `| `name` | kind | on | keys | generates |`; a key is a flag when bare, a field as
        /// `key = …` and a list as `key(…)`; `<aspect>(<index>)` is the aspect form.
        fn parse(line: &str) -> SpecificationRow {
            let cells: Vec<&str> = line.split('|').map(str::trim).collect();
            let quoted = |cell: &str| cell.split('`').skip(1).step_by(2).map(str::to_string).collect::<Vec<String>>();
            let name = quoted(cells[1]).remove(0);
            let written = quoted(cells[4]);
            let takes_aspect = written.iter().any(|token| token.starts_with('<'));
            let keys = written.iter().filter(|token| !token.starts_with('<')).map(|token| Self::key(token)).collect();
            SpecificationRow { name, is_macro: cells[2] == "entry", takes_aspect, keys }
        }

        /// The key and its shape that one written token stands for.
        fn key(token: &str) -> (String, KeyShape) {
            if let Some((name, _)) = token.split_once(" = ") {
                (name.to_string(), KeyShape::Field)
            } else if let Some((name, _)) = token.split_once('(') {
                (name.to_string(), KeyShape::List)
            } else {
                (token.to_string(), KeyShape::Flag)
            }
        }
    }

    #[test]
    fn the_specification_lists_the_attributes_and_keys_of_the_crate() {
        assert_eq!(SpecificationTable::read().differences(), Vec::<String>::new(), "the specification and the crate agree on every attribute and key");
        let violating = SpecificationTable::of("### E.4.2 The table of the attributes\n\n| `limit` | helper | a field | `name = …`, `colour = …` | one |\n| `ghost` | helper | a field | | one |\n");
        let found = violating.differences();
        assert!(found.iter().any(|line| line.starts_with("`limit` differs")), "a key only the specification has: {found:?}");
        assert!(found.contains(&"`ghost` is in the specification and not in the crate".to_string()));
        assert!(found.contains(&"`trace` is in the crate and not in the specification".to_string()));
        let shape = SpecificationTable::of("### E.4.2 The table of the attributes\n\n| `event_pin` | helper | a field | `name = …`, `linkage` | one |\n");
        assert!(shape.differences().iter().any(|line| line.starts_with("`event_pin` differs")), "a flag where the crate has a field");
    }

    #[test]
    fn the_catalogue_is_four_macros_and_thirteen_helpers() {
        let macros: Vec<&str> = AttributeName::ALL.iter().filter(|attribute| attribute.is_macro()).map(|attribute| attribute.name()).collect();
        let helpers: Vec<&str> = AttributeName::ALL.iter().filter(|attribute| !attribute.is_macro()).map(|attribute| attribute.name()).collect();
        assert_eq!(macros, ["shape_tables", "device_code", "function", "reaction"]);
        assert_eq!(
            helpers,
            [
                "continuous_pin",
                "discrete_pin",
                "event_pin",
                "term",
                "limit",
                "small_signal_source",
                "crossing",
                "operating_point_variable",
                "trace",
                "read",
                "write",
                "partials",
                "commit_site"
            ]
        );
    }

    #[test]
    fn each_attribute_lists_its_closed_keys() {
        let keys = |attribute: AttributeName| attribute.keys().into_iter().map(|key| key.name).collect::<Vec<_>>();
        assert!(keys(AttributeName::ShapeTables).is_empty() && keys(AttributeName::Write).is_empty());
        assert_eq!(keys(AttributeName::ContinuousPin), ["name", "linkage", "unit", "hold_potential", "potential_tolerance", "flow_tolerance"]);
        assert_eq!(
            keys(AttributeName::DiscretePin),
            [
                "name",
                "linkage",
                "layout",
                "unit",
                "initial_value",
                "element_count",
                "untracked",
                "record_stream",
                "relaxed_loop_allowed",
                "structural",
                "where_condition"
            ]
        );
        assert_eq!(keys(AttributeName::EventPin), ["name", "linkage"]);
        assert_eq!(keys(AttributeName::Term), ["name", "operator", "positive", "negative", "state_tolerance", "maximum_delay", "compaction_relative_tolerance", "compaction_absolute_tolerance", "interpolation"]);
        assert_eq!(keys(AttributeName::Limit), ["name"]);
        assert_eq!(keys(AttributeName::SmallSignalSource), ["name", "kind"]);
        assert_eq!(keys(AttributeName::Crossing), ["name", "event_pin", "time_tolerance", "value_tolerance"]);
        assert_eq!(keys(AttributeName::OperatingPointVariable), ["name", "layout"]);
        assert_eq!(keys(AttributeName::Trace), ["name", "layout"]);
        assert_eq!(keys(AttributeName::DeviceCode), ["tables"]);
        assert_eq!(keys(AttributeName::Function), ["name", "owns_limit_correction"]);
        assert_eq!(keys(AttributeName::Reaction), ["triggering_events", "irreversible"]);
        assert_eq!(keys(AttributeName::Read), ["element", "whole_array"]);
        assert_eq!(keys(AttributeName::Partials), ["of", "against"]);
        assert_eq!(keys(AttributeName::CommitSite), ["offset", "length", "minimum_delay", "replaces_pending"]);
    }

    #[test]
    fn an_attribute_is_found_by_its_name() {
        assert_eq!(AttributeName::named("commit_site"), Some(AttributeName::CommitSite));
        assert_eq!(AttributeName::named("commit"), None);
        assert!(AttributeName::ALL.iter().all(|attribute| AttributeName::named(attribute.name()) == Some(*attribute)));
    }

    #[test]
    fn an_unknown_key_is_refused_with_the_allowed_keys() {
        assert_eq!(
            Written::message(AttributeName::EventPin, "colour = red"),
            "unknown key `colour`; `event_pin` takes: name, linkage"
        );
        assert_eq!(
            Written::message(AttributeName::Read, "colour = red"),
            "unknown key `colour`; `read` takes: <aspect>(<index>), element, whole_array"
        );
        assert_eq!(Written::message(AttributeName::Limit, "unit = V"), "unknown key `unit`; `limit` takes: name");
        assert_eq!(Written::message(AttributeName::ShapeTables, "x"), "unknown key `x`; `shape_tables` takes: no arguments");
    }

    #[test]
    fn flags_are_bare_and_fields_take_values() {
        let pin = Written::parse(AttributeName::DiscretePin, "linkage = Linkage::parameter(), layout = F64, structural, element_count = 4").expect("parses");
        assert!(pin.has_flag("structural") && !pin.has_flag("untracked"));
        assert!(pin.field("linkage").is_some() && pin.field("layout").is_some() && pin.field("element_count").is_some());
        assert!(pin.field("unit").is_none() && pin.field("structural").is_none());
        assert_eq!(pin.arguments().len(), 4);
        assert_eq!(pin.attribute(), AttributeName::DiscretePin);
    }

    #[test]
    fn a_flag_that_is_given_a_value_and_a_field_that_is_not_are_refused() {
        assert!(Written::message(AttributeName::Term, "operator").contains("takes a value"));
        assert!(Written::message(AttributeName::Reaction, "triggering_events").contains("takes a list"));
        assert!(Written::parse(AttributeName::Function, "owns_limit_correction = true").is_err());
    }

    #[test]
    fn an_aspect_is_written_as_a_call_and_keeps_its_index() {
        let read = Written::parse(AttributeName::Read, "continuous_pin_value(tables.p), element = 2").expect("parses");
        let (aspect, index) = read.aspect().expect("the aspect");
        assert_eq!(aspect.to_string(), "continuous_pin_value");
        assert_eq!(quote::quote!(#index).to_string(), "tables . p");
        assert!(read.field("element").is_some());
        let whole = Written::parse(AttributeName::Read, "discrete_pin_value(tables.memory), whole_array").expect("parses");
        assert!(whole.has_flag("whole_array"));
    }

    #[test]
    fn an_aspect_is_refused_by_an_attribute_that_takes_none_and_given_once() {
        assert!(Written::message(AttributeName::Term, "term_value(x)").contains("unknown key `term_value`"));
        assert!(Written::message(AttributeName::Write, "term_value(a), term_delay(b)").contains("unknown key `term_delay`"));
    }

    #[test]
    fn a_list_keeps_every_expression() {
        let reaction = Written::parse(AttributeName::Reaction, "triggering_events(tables.clock, tables.reset), irreversible").expect("parses");
        assert_eq!(reaction.list("triggering_events").map(<[Expr]>::len), Some(2));
        assert!(reaction.has_flag("irreversible"));
        let partials = Written::parse(AttributeName::Partials, "of = i, against(p, n, r[8])").expect("parses");
        assert_eq!(partials.list("against").map(<[Expr]>::len), Some(3));
    }

    #[test]
    fn a_key_written_twice_is_refused() {
        assert!(Written::message(AttributeName::Function, "name = \"a\", name = \"b\"").contains("written twice"));
    }

    #[test]
    fn no_arguments_parse_to_none_written() {
        let bare = Written::parse(AttributeName::Limit, "").expect("parses");
        assert!(bare.arguments().is_empty() && bare.aspect().is_none());
    }
}
