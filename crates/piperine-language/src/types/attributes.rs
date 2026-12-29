//! The attributes of a design against Appendix A.1's table: an attribute the table does not list,
//! or a listed one on the wrong kind of item, is `E0904` (`#[cfg(..)]` and `#[allow(..)]` included:
//! attributes are not an extension point).

use crate::msl::Span;
use crate::pom::{AttributeArgumentNode, AttributeInputNode, AttributeNode, BodyExpressionId, BodyExpressionKind, DeclarationId, DeclarationKind, Design, FileId, BodyStatementId, LanguageItem};

/// The kind of item an attribute of A.1's table may sit on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AttributeSite {
    /// A `struct` or an `enum`: `#[derive(..)]`.
    Type,
    /// An `enum`: `#[repr(uN)]`.
    Enum,
    /// An `extern "C" fn`: `#[derivative(..)]`.
    ExternFunction,
    /// An `extern` module: `#[link(..)]`.
    ExternModule,
    /// An `extern "intrinsic"` function or module, a method of an `extern "intrinsic"` trait, a parameter of one, or a
    /// trait: `#[stage(S)]` (outside `std` the item itself is `E0125`).
    IntrinsicItem,
    /// Where a doc comment attaches (A.4 rule 1): `#[doc = ".."]`, the form a doc comment stands for (A.1). A function
    /// parameter and `self` take no `#[doc]`, only the attributes whose row names them (`#[stage(S)]`).
    DocComment,
    /// A `mod` item of `std`: `#[on_demand]` (§3.6.2).
    StandardNamespace,
}

impl AttributeSite {
    /// Whether `decl` is an item of this kind.
    fn holds(self, design: &Design, decl: DeclarationId) -> bool {
        let kind = &design.declaration_data(decl).kind;
        match self {
            AttributeSite::Type => matches!(kind, DeclarationKind::Struct(_) | DeclarationKind::Enum(_)),
            AttributeSite::Enum => matches!(kind, DeclarationKind::Enum(_)),
            AttributeSite::ExternFunction => matches!(kind, DeclarationKind::Fn(f) if f.abi.is_some()),
            AttributeSite::ExternModule => matches!(kind, DeclarationKind::Module(m) if m.abi.is_some()),
            AttributeSite::IntrinsicItem => Self::is_intrinsic_item(kind) || matches!(kind, DeclarationKind::Trait(_)) || Self::is_method_of_intrinsic_trait(design, decl) || Self::is_parameter_of_intrinsic(design, decl),
            AttributeSite::DocComment => kind.takes_doc_comment(),
            AttributeSite::StandardNamespace => matches!(kind, DeclarationKind::Namespace(_)) && design.is_declared_in_std(decl),
        }
    }

    /// Whether `kind` is an `extern "intrinsic"` function or module.
    fn is_intrinsic_item(kind: &DeclarationKind) -> bool {
        matches!(kind, DeclarationKind::Fn(f) if f.is_intrinsic()) || matches!(kind, DeclarationKind::Module(m) if m.is_intrinsic())
    }

    /// Whether `decl` is a method declared in an `extern "intrinsic"` trait: the engine gives its body, and its declaration
    /// states its stage.
    fn is_method_of_intrinsic_trait(design: &Design, decl: DeclarationId) -> bool {
        let data = design.declaration_data(decl);
        matches!(data.kind, DeclarationKind::Fn(_)) && data.parent.is_some_and(|owner| matches!(design.declaration_data(owner).kind, DeclarationKind::Trait(_)) && design.declaration_data(owner).kind.is_intrinsic())
    }

    /// Whether `decl` is a parameter of an `extern "intrinsic"` function or a port of an `extern "intrinsic"` module
    /// (`#[stage(S)]` on a parameter, A.1).
    fn is_parameter_of_intrinsic(design: &Design, decl: DeclarationId) -> bool {
        let data = design.declaration_data(decl);
        let is_parameter = matches!(data.kind, DeclarationKind::FnParam(_) | DeclarationKind::Port(_));
        is_parameter && data.parent.is_some_and(|owner| Self::is_intrinsic_item(&design.declaration_data(owner).kind))
    }

    /// How the kind reads in a message.
    fn describe(self) -> &'static str {
        match self {
            AttributeSite::Type => "a `struct` or an `enum`",
            AttributeSite::Enum => "an `enum`",
            AttributeSite::ExternFunction => "an `extern \"C\" fn`",
            AttributeSite::ExternModule => "an `extern` module",
            AttributeSite::IntrinsicItem => "an `extern \"intrinsic\"` function, module or trait method, a parameter of one, or a trait",
            AttributeSite::DocComment => "a node that takes a doc comment (A.4 rule 1)",
            AttributeSite::StandardNamespace => "a `mod` item of `std`",
        }
    }
}

/// The input an attribute of A.1's table is written with (its "Form" column).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AttributeForm {
    /// A parenthesized list of paths.
    Paths,
    /// A parenthesized list.
    Listed,
    /// `= "..."`.
    Assigned,
    /// The name alone.
    Bare,
}

impl AttributeForm {
    /// Whether `input` is written in this form.
    fn holds(self, input: &AttributeInputNode) -> bool {
        match (self, input) {
            (AttributeForm::Paths, AttributeInputNode::List(arguments)) => arguments.iter().all(|argument| matches!(argument, AttributeArgumentNode::Path(_))),
            (AttributeForm::Listed, AttributeInputNode::List(_)) | (AttributeForm::Assigned, AttributeInputNode::Eq(_)) | (AttributeForm::Bare, AttributeInputNode::None) => true,
            _ => false,
        }
    }

    /// How the form of the attribute `name` reads in a message.
    fn describe(self, name: &str) -> String {
        match self {
            AttributeForm::Paths => format!("`#[{name}(a, b)]`, a parenthesized list of paths"),
            AttributeForm::Listed => format!("`#[{name}(..)]`, its arguments in parentheses"),
            AttributeForm::Assigned => format!("`#[{name} = \"..\"]`, `=` and a string"),
            AttributeForm::Bare => format!("`#[{name}]`, the name alone"),
        }
    }
}

/// Appendix A.1's table of recognized attributes, as data: each attribute name with the one kind of
/// item it may sit on and the form of its input.
pub(crate) struct AttributeCatalogue;

impl AttributeCatalogue {
    /// The rows of A.1's table.
    const ROWS: [(&'static str, AttributeSite, AttributeForm); 7] = [
        ("derive", AttributeSite::Type, AttributeForm::Paths),
        ("repr", AttributeSite::Enum, AttributeForm::Listed),
        ("derivative", AttributeSite::ExternFunction, AttributeForm::Paths),
        ("link", AttributeSite::ExternModule, AttributeForm::Listed),
        ("doc", AttributeSite::DocComment, AttributeForm::Assigned),
        ("stage", AttributeSite::IntrinsicItem, AttributeForm::Listed),
        ("on_demand", AttributeSite::StandardNamespace, AttributeForm::Bare),
    ];

    /// The kind of item the attribute `name` may sit on, or `None` when A.1 does not list it.
    fn site(name: &str) -> Option<AttributeSite> {
        Self::ROWS.iter().find(|(row, _, _)| *row == name).map(|(_, site, _)| *site)
    }

    /// Whether the attribute `name` holds the text of a doc comment.
    pub(crate) fn is_documentation(name: &str) -> bool {
        matches!(Self::site(name), Some(AttributeSite::DocComment))
    }

    /// The fault of the input of the attribute `name`, when its row states another form.
    fn form_fault(name: &str, input: &AttributeInputNode) -> Option<String> {
        let form = Self::ROWS.iter().find(|(row, _, _)| *row == name).map(|(_, _, form)| *form)?;
        (!form.holds(input)).then(|| format!("`#[{name}]` is written {}: this is not a form A.1 lists for it", form.describe(name)))
    }
}

/// Where an attribute is written: on the item it belongs to, on a statement of a body, or on an arm of a `match` (B.3.7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AttributeLocation {
    /// On a declaration.
    Item,
    /// On a statement of a body.
    Statement,
    /// On an arm of a `match` expression: `match_arm ::= attrs pat ..`.
    MatchArm,
}

/// An attribute on an item that A.1 does not allow it on, or one A.1 does not list: where it is and what is wrong.
pub(super) struct MisplacedAttribute {
    /// The file the attribute is written in.
    pub(super) file: FileId,
    /// Where the attribute is written.
    pub(super) span: Span,
    /// What is wrong with it (`E0904`).
    pub(super) message: String,
}

impl AttributeCatalogue {
    /// One walk over every attribute of the design: each declaration's, each statement's and each `match` arm's. An attribute
    /// A.1 does not list, or one on the wrong kind of item, is `E0904` naming both.
    pub(super) fn misplaced(design: &Design) -> Vec<MisplacedAttribute> {
        let mut misplaced = Vec::new();
        for index in 0..design.declaration_count() {
            let decl = DeclarationId(index as u32);
            for attr in &design.declaration_data(decl).meta.attributes {
                misplaced.extend(Self::fault_of(design, decl, attr, AttributeLocation::Item));
                misplaced.extend(Self::record_value_derived(design, decl, attr));
            }
        }
        for index in 0..design.statement_count() {
            let node = design.statement_node(BodyStatementId(index as u32));
            for attr in &node.meta.attributes {
                misplaced.extend(Self::fault_of(design, node.owner, attr, AttributeLocation::Statement));
            }
        }
        for index in 0..design.expression_count() {
            let node = design.expression_node(BodyExpressionId(index as u32));
            let BodyExpressionKind::Match { arms, .. } = &node.kind else { continue };
            for attr in arms.iter().flat_map(|arm| &arm.meta.attributes) {
                misplaced.extend(Self::fault_of(design, node.owner, attr, AttributeLocation::MatchArm));
            }
        }
        misplaced
    }

    /// `RecordValue` written in the `#[derive(..)]` of `owner` (P1.12): no derive gives it, a tuple, an array, a struct and an
    /// enum have it when every part does (§3.2.13). One fault for each time it is written.
    fn record_value_derived(design: &Design, owner: DeclarationId, attr: &AttributeNode) -> Vec<MisplacedAttribute> {
        let AttributeInputNode::List(arguments) = &attr.input else { return Vec::new() };
        if !matches!(design.path_node(attr.path).segments.as_slice(), [only] if only.name.text == crate::msl::words::AttributeWord::DERIVE) {
            return Vec::new();
        }
        let file = design.declaration_data(owner).file;
        let owner_name = design.declaration_data(owner).name.as_ref().map_or_else(|| "an item".to_string(), |n| format!("`{}`", n.text));
        let written = arguments.iter().filter_map(|argument| match argument {
            AttributeArgumentNode::Path(path) => Some(design.path_node(*path)),
            _ => None,
        });
        written
            .filter(|path| path.segments.last().is_some_and(|segment| design.language_items().names(segment.resolution, LanguageItem::RecordValue)))
            .map(|path| MisplacedAttribute { file, span: path.span, message: format!("`RecordValue` is written in the `#[derive(..)]` of {owner_name}, and no derive gives it: a type has it when every part of it does (§3.2.13, A.1)") })
            .collect()
    }

    /// What is wrong with one attribute of `owner`, or of a statement or a `match` arm in it (by `location`), when something is.
    fn fault_of(design: &Design, owner: DeclarationId, attr: &AttributeNode, location: AttributeLocation) -> Option<MisplacedAttribute> {
        let path = design.path_node(attr.path);
        let name = path.segments.iter().map(|s| s.name.text.as_str()).collect::<Vec<_>>().join("::");
        let file = design.declaration_data(owner).file;
        let owner_name = design.declaration_data(owner).name.as_ref().map_or_else(|| "an item".to_string(), |n| format!("`{}`", n.text));
        let message = match Self::site(&name) {
            None => format!("the attribute `#[{name}]` is not one A.1 lists: attributes are not an extension point"),
            Some(site) if location == AttributeLocation::Item && !site.holds(design, owner) => format!("the attribute `#[{name}]` sits on {owner_name}, but A.1 allows it only on {}", site.describe()),
            Some(AttributeSite::DocComment) => Self::form_fault(&name, &attr.input)?,
            Some(site) if location == AttributeLocation::Statement => format!("the attribute `#[{name}]` sits on a statement of {owner_name}, but A.1 allows it only on {}", site.describe()),
            Some(site) if location == AttributeLocation::MatchArm => format!("the attribute `#[{name}]` sits on an arm of a `match` in {owner_name}, but A.1 allows it only on {}", site.describe()),
            Some(_) => Self::form_fault(&name, &attr.input)?,
        };
        Some(MisplacedAttribute { file, span: attr.span, message })
    }
}
