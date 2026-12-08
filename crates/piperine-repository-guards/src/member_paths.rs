//! The members every workspace type declares, and the backticked `Type::member` paths of comments that name none of them.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use syn::visit::Visit;
use syn::{Fields, ImplItem, TraitItem, Type};

use crate::renamed_names::{SegmentKind, SourceSegments};
use crate::source_tree::SourceTree;

/// Every type, trait and type alias the workspace declares, with the members that any of its declarations or impls give it.
pub struct DeclaredMembers {
    members: BTreeMap<String, BTreeSet<String>>,
    traits: BTreeMap<String, BTreeSet<String>>,
    aliases: BTreeMap<String, BTreeSet<String>>,
    other_language_paths: BTreeSet<(String, String)>,
}

impl DeclaredMembers {
    /// Type names the workspace declares that a comment also uses for an external crate's type of the same name, each with
    /// the crate: such a name is not judged.
    const EXTERNAL_NAMES: [(&'static str, &'static str); 1] = [("Option", "std: `Option::unwrap_or_default` and the methods the MSL prelude mirrors")];

    /// MSL forms a comment writes as an example, with no MSL text that spells or declares them, each with its reason.
    const MSL_EXAMPLE_PATHS: [(&'static str, &'static str, &'static str); 5] = [
        ("Enum", "Variant", "the written form of any enum's variant, as a text override or the printer spells it"),
        ("Phase", "Data", "the pattern `Phase::Data(n)` of the grammar of patterns (`msl/ast.rs`)"),
        ("Point", "default", "the call `Point::default()` read through a type (App. H.8)"),
        ("Pair", "new", "the call of an associated function `Pair::new(a, b)` (`types/value/associated.rs`)"),
        ("Owner", "WIDTH", "the item `width` of `Repr` read through a type, `Owner` standing for any type"),
    ];

    /// The members a `#[derive]` of a standard trait gives a type.
    const DERIVED_MEMBERS: [(&'static str, &'static str); 3] = [("Default", "default"), ("Clone", "clone"), ("PartialEq", "eq")];

    /// Collects the declarations of every file of `tree` that parses, and the `Type::member` pairs that MSL spells or
    /// declares: in `msl_texts`, in raw-string literals and in the literals of test code (where the sources of MSL tests
    /// are written). A comment that cites such a pair cites MSL, not Rust.
    pub fn of(tree: &SourceTree, msl_texts: &[String]) -> DeclaredMembers {
        let mut other_language_paths: BTreeSet<(String, String)> = msl_texts.iter().flat_map(|text| MslItems::pairs_of(text)).collect();
        let mut collector = MemberCollector { members: BTreeMap::new(), traits: BTreeMap::new(), implemented: BTreeMap::new(), aliases: BTreeMap::new() };
        for file in tree.files() {
            if let Ok(syntax) = file.syntax() {
                collector.visit_file(syntax);
            }
            let segments = SourceSegments::of(file.text());
            let literals = segments.segments().iter().filter(|segment| segment.kind == SegmentKind::Literal && (file.is_test() || segment.text.starts_with(['r', 'b'])));
            other_language_paths.extend(literals.flat_map(|literal| MslItems::pairs_of(&MslItems::as_written(&literal.text))));
        }
        let mut members = collector.members;
        for (owner, traits) in &collector.implemented {
            let inherited: BTreeSet<String> = traits.iter().filter_map(|name| collector.traits.get(name)).flatten().cloned().collect();
            members.entry(owner.clone()).or_default().extend(inherited);
        }
        DeclaredMembers { members, traits: collector.traits, aliases: collector.aliases, other_language_paths }
    }

    /// Whether `owner` is a type, trait or alias of the workspace that the comment check judges.
    fn judges(&self, owner: &str) -> bool {
        (self.members.contains_key(owner) || self.traits.contains_key(owner) || self.aliases.contains_key(owner)) && !Self::EXTERNAL_NAMES.iter().any(|(name, _)| *name == owner)
    }

    /// Whether `member` is a field, variant, method, associated function, const or type of `owner`, through an alias too.
    fn has(&self, owner: &str, member: &str) -> bool {
        let mut owners = vec![owner.to_string()];
        let mut seen = BTreeSet::new();
        while let Some(name) = owners.pop() {
            if !seen.insert(name.clone()) {
                continue;
            }
            if self.members.get(&name).is_some_and(|members| members.contains(member)) || self.traits.get(&name).is_some_and(|members| members.contains(member)) {
                return true;
            }
            owners.extend(self.aliases.get(&name).into_iter().flatten().cloned());
        }
        false
    }

    /// Whether MSL text spells or declares `owner::member`, or a comment writes it as an MSL example.
    fn is_other_language(&self, owner: &str, member: &str) -> bool {
        self.other_language_paths.contains(&(owner.to_string(), member.to_string())) || Self::MSL_EXAMPLE_PATHS.iter().any(|(example_owner, example_member, _)| *example_owner == owner && *example_member == member)
    }

    /// One finding per backticked `Type::member` path of a comment of `tree` whose type the workspace declares and whose
    /// member none of its declarations or impls gives it: `file:line: `Type::member`: `Type` has no `member``.
    pub fn unresolved_paths(&self, tree: &SourceTree) -> Vec<String> {
        let mut found = Vec::new();
        for file in tree.files() {
            found.extend(self.unresolved_paths_in(file.path(), file.text()));
        }
        found
    }

    /// The findings of one file.
    fn unresolved_paths_in(&self, path: &Path, text: &str) -> Vec<String> {
        let mut found = Vec::new();
        for segment in SourceSegments::of(text).segments().iter().filter(|segment| segment.kind == SegmentKind::Comment) {
            for (offset, line) in segment.text.split('\n').enumerate() {
                for span in line.split('`').skip(1).step_by(2) {
                    for (owner, member) in Self::owner_member_pairs(span) {
                        if self.judges(&owner) && !self.has(&owner, &member) && !self.is_other_language(&owner, &member) {
                            found.push(format!("{}:{}: `{owner}::{member}`: `{owner}` has no `{member}`", path.display(), segment.line + offset));
                        }
                    }
                }
            }
        }
        found
    }

    /// The `Type::member` pairs of a span: in each path, the first segment that starts with a capital letter and the one
    /// after it, generic arguments skipped (`Vec::<T>::new`, `Frame<'d>::nodes`). `Self` is no type name.
    fn owner_member_pairs(span: &str) -> Vec<(String, String)> {
        let mut pairs = Vec::new();
        for path in Self::paths(span) {
            let Some(position) = path.iter().position(|segment| segment.starts_with(|first: char| first.is_ascii_uppercase())) else { continue };
            if path[position] != "Self" && position + 1 < path.len() {
                pairs.push((path[position].clone(), path[position + 1].clone()));
            }
        }
        pairs
    }

    /// The `::`-joined identifier paths of a span, each as its segments; a path of one segment is left out.
    fn paths(span: &str) -> Vec<Vec<String>> {
        let characters: Vec<char> = span.chars().collect();
        let mut paths = Vec::new();
        let mut current: Vec<String> = Vec::new();
        let mut at = 0;
        while at < characters.len() {
            if characters[at].is_alphabetic() || characters[at] == '_' {
                let start = at;
                while at < characters.len() && (characters[at].is_alphanumeric() || characters[at] == '_') {
                    at += 1;
                }
                current.push(characters[start..at].iter().collect());
                at = Self::after_generics(&characters, at);
                if characters.get(at) == Some(&':') && characters.get(at + 1) == Some(&':') {
                    at = Self::after_generics(&characters, at + 2);
                    continue;
                }
            } else {
                at += 1;
            }
            if current.len() > 1 {
                paths.push(std::mem::take(&mut current));
            }
            current.clear();
        }
        if current.len() > 1 {
            paths.push(current);
        }
        paths
    }

    /// The position after the balanced `<...>` that starts at `at`, or `at` when none does.
    fn after_generics(characters: &[char], at: usize) -> usize {
        if characters.get(at) != Some(&'<') {
            return at;
        }
        let mut depth = 0;
        for (offset, character) in characters[at..].iter().enumerate() {
            match character {
                '<' => depth += 1,
                '>' => {
                    depth -= 1;
                    if depth == 0 {
                        return at + offset + 1;
                    }
                }
                _ => {}
            }
        }
        at
    }
}

/// The `Type::member` pairs of MSL text: the paths it spells, the variants of the enums, the fields of the structs and
/// the functions and consts of the impls it declares.
struct MslItems {
    tokens: Vec<String>,
}

impl MslItems {
    /// The pairs of `text`.
    fn pairs_of(text: &str) -> BTreeSet<(String, String)> {
        let mut pairs: BTreeSet<(String, String)> = DeclaredMembers::owner_member_pairs(text).into_iter().collect();
        let items = MslItems { tokens: Self::tokens(text) };
        for (at, token) in items.tokens.iter().enumerate() {
            if let Some((owner, body)) = items.declaration_at(token, at) {
                pairs.extend(items.members_in(token, body).into_iter().map(|member| (owner.clone(), member)));
            }
        }
        pairs
    }

    /// A literal's text with the escapes of a Rust string and of a format string undone, so the MSL it holds reads as written.
    fn as_written(literal: &str) -> String {
        literal.replace("\\n", "\n").replace("\\t", " ").replace("\\\"", "\"").replace("{{", "{").replace("}}", "}")
    }

    /// The identifiers and punctuation characters of `text`, whitespace dropped.
    fn tokens(text: &str) -> Vec<String> {
        let mut tokens = Vec::new();
        let mut current = String::new();
        for character in text.chars() {
            if character.is_alphanumeric() || character == '_' {
                current.push(character);
                continue;
            }
            if !current.is_empty() {
                tokens.push(std::mem::take(&mut current));
            }
            if !character.is_whitespace() {
                tokens.push(character.to_string());
            }
        }
        if !current.is_empty() {
            tokens.push(current);
        }
        tokens
    }

    /// For an `enum`, `struct` or `impl` keyword at `at`: the declared type and the position of the `{` of its body.
    fn declaration_at(&self, keyword: &str, at: usize) -> Option<(String, usize)> {
        if !matches!(keyword, "enum" | "struct" | "impl") {
            return None;
        }
        let mut owner = None;
        let mut depth = 0;
        for (position, token) in self.tokens.iter().enumerate().skip(at + 1) {
            match token.as_str() {
                "<" => depth += 1,
                ">" => depth -= 1,
                "{" if depth == 0 => return owner.map(|name| (name, position)),
                ";" | "(" | "}" | "=" if depth == 0 => return None,
                "for" if depth == 0 => owner = None,
                name if depth == 0 && name.starts_with(|first: char| first.is_ascii_uppercase()) => owner = Some(name.to_string()),
                _ => {}
            }
        }
        None
    }

    /// The members written at the top level of the body that opens at `body`: a variant, a field, or an `fn` or `const`.
    /// Angle brackets are not counted: a body's `->` and `<` would unbalance them, and a type's generic arguments hold no
    /// `name:` of their own.
    fn members_in(&self, keyword: &str, body: usize) -> Vec<String> {
        let mut members = Vec::new();
        let mut depth = 0;
        for (position, token) in self.tokens.iter().enumerate().skip(body) {
            match token.as_str() {
                "{" | "(" | "[" => depth += 1,
                "}" | ")" | "]" => depth -= 1,
                _ => {}
            }
            if depth == 0 {
                break;
            }
            let previous = self.tokens[position - 1].as_str();
            let next = self.tokens.get(position + 1).map(String::as_str);
            let member = match keyword {
                "enum" => depth == 1 && matches!(previous, "{" | ",") && token.starts_with(|first: char| first.is_ascii_uppercase()),
                "struct" => depth == 1 && next == Some(":") && self.tokens.get(position + 2).map(String::as_str) != Some(":"),
                _ => depth == 1 && matches!(previous, "fn" | "const" | "type"),
            };
            if member {
                members.push(token.clone());
            }
        }
        members
    }
}

/// The walk over one file's syntax that records each declared type's members.
struct MemberCollector {
    members: BTreeMap<String, BTreeSet<String>>,
    traits: BTreeMap<String, BTreeSet<String>>,
    implemented: BTreeMap<String, BTreeSet<String>>,
    aliases: BTreeMap<String, BTreeSet<String>>,
}

impl MemberCollector {
    /// The last segment of the path a type names, looking through references; `None` for any other type.
    fn type_name(ty: &Type) -> Option<String> {
        match ty {
            Type::Path(path) => path.path.segments.last().map(|segment| segment.ident.to_string()),
            Type::Reference(reference) => Self::type_name(&reference.elem),
            Type::Paren(paren) => Self::type_name(&paren.elem),
            Type::Group(group) => Self::type_name(&group.elem),
            _ => None,
        }
    }

    /// Records the members the standard derives of `attributes` give `owner`.
    fn record_derives(&mut self, owner: &str, attributes: &[syn::Attribute]) {
        for attribute in attributes.iter().filter(|attribute| attribute.path().is_ident("derive")) {
            let Ok(derived) = attribute.parse_args_with(syn::punctuated::Punctuated::<syn::Path, syn::Token![,]>::parse_terminated) else { continue };
            for path in derived {
                let name = path.segments.last().map(|segment| segment.ident.to_string()).unwrap_or_default();
                let given = DeclaredMembers::DERIVED_MEMBERS.iter().filter(|(trait_name, _)| *trait_name == name).map(|(_, member)| member.to_string());
                self.members.entry(owner.to_string()).or_default().extend(given);
            }
        }
    }

    /// Records the field names of a struct or union under `owner`.
    fn record_fields(&mut self, owner: &str, fields: &Fields) {
        let members = self.members.entry(owner.to_string()).or_default();
        for (position, field) in fields.iter().enumerate() {
            members.insert(field.ident.as_ref().map_or_else(|| position.to_string(), ToString::to_string));
        }
    }
}

impl<'ast> Visit<'ast> for MemberCollector {
    fn visit_item_struct(&mut self, node: &'ast syn::ItemStruct) {
        self.record_fields(&node.ident.to_string(), &node.fields);
        self.record_derives(&node.ident.to_string(), &node.attrs);
        syn::visit::visit_item_struct(self, node);
    }

    fn visit_item_union(&mut self, node: &'ast syn::ItemUnion) {
        let owner = node.ident.to_string();
        let members = self.members.entry(owner).or_default();
        members.extend(node.fields.named.iter().filter_map(|field| field.ident.as_ref().map(ToString::to_string)));
        syn::visit::visit_item_union(self, node);
    }

    fn visit_item_enum(&mut self, node: &'ast syn::ItemEnum) {
        let members = self.members.entry(node.ident.to_string()).or_default();
        members.extend(node.variants.iter().map(|variant| variant.ident.to_string()));
        self.record_derives(&node.ident.to_string(), &node.attrs);
        syn::visit::visit_item_enum(self, node);
    }

    fn visit_item_trait(&mut self, node: &'ast syn::ItemTrait) {
        let members = self.traits.entry(node.ident.to_string()).or_default();
        for item in &node.items {
            match item {
                TraitItem::Fn(function) => members.insert(function.sig.ident.to_string()),
                TraitItem::Const(constant) => members.insert(constant.ident.to_string()),
                TraitItem::Type(associated) => members.insert(associated.ident.to_string()),
                _ => false,
            };
        }
        syn::visit::visit_item_trait(self, node);
    }

    fn visit_item_type(&mut self, node: &'ast syn::ItemType) {
        let aliased = self.aliases.entry(node.ident.to_string()).or_default();
        aliased.extend(Self::type_name(&node.ty));
        syn::visit::visit_item_type(self, node);
    }

    fn visit_item_impl(&mut self, node: &'ast syn::ItemImpl) {
        if let Some(owner) = Self::type_name(&node.self_ty) {
            if let Some((_, path, _)) = &node.trait_ {
                self.implemented.entry(owner.clone()).or_default().extend(path.segments.last().map(|segment| segment.ident.to_string()));
            }
            let members = self.members.entry(owner).or_default();
            for item in &node.items {
                match item {
                    ImplItem::Fn(function) => members.insert(function.sig.ident.to_string()),
                    ImplItem::Const(constant) => members.insert(constant.ident.to_string()),
                    ImplItem::Type(associated) => members.insert(associated.ident.to_string()),
                    _ => false,
                };
            }
        }
        syn::visit::visit_item_impl(self, node);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_member_the_type_does_not_have_is_found_and_fields_variants_methods_and_trait_members_resolve() {
        let source = "struct Lowering { values: Values }\nstruct Values { pending: u32 }\nenum Kind { Plain }\ntrait Named { fn name(&self); }\nimpl Named for Lowering { fn name(&self) {} }\nimpl Values { const LIMIT: u32 = 1; fn take(&self) {} }\ntype Alias = Values;\n\
            /// `Lowering::values`, `Values::pending`, `Kind::Plain`, `Lowering::name`, `Values::LIMIT`, [`Values::take()`], `Alias::pending`, `Vec::<u8>::new`, `Self::other`\n\
            /// `Lowering::pending` and `crate::Kind::Missing`\nfn f() {}\n";
        let tree = SourceTree::of_sources(&[("crates/demo/src/a.rs", source)]);
        assert_eq!(
            DeclaredMembers::of(&tree, &[]).unresolved_paths(&tree),
            vec!["crates/demo/src/a.rs:9: `Lowering::pending`: `Lowering` has no `pending`".to_string(), "crates/demo/src/a.rs:9: `Kind::Missing`: `Kind` has no `Missing`".to_string()]
        );
    }

    #[test]
    fn a_path_skips_generic_arguments_and_judges_its_first_type_segment() {
        assert_eq!(DeclaredMembers::owner_member_pairs("raw::Frame<'d>::nodes(x)"), vec![("Frame".to_string(), "nodes".to_string())]);
        assert_eq!(DeclaredMembers::owner_member_pairs("Kind::Plain::field and `lonely`"), vec![("Kind".to_string(), "Plain".to_string())]);
        assert!(DeclaredMembers::owner_member_pairs("module::function").is_empty());
    }

    #[test]
    fn msl_text_declares_and_spells_pairs_and_a_derive_gives_its_member() {
        let msl = "#[derive(Repr)]\\nenum Mode { Idle, Run(u8) }\\nstruct Pair<T> { in a: T, b: Option<T> }\\nimpl<T> Repr for Pair<T> { const WIDTH: u32 = 2; fn f(x: f64) -> f64 { x } }\\nlet m = Phase::Data(1);";
        let pairs = MslItems::pairs_of(&MslItems::as_written(msl));
        let expected = [("Mode", "Idle"), ("Mode", "Run"), ("Pair", "a"), ("Pair", "b"), ("Pair", "WIDTH"), ("Pair", "f"), ("Phase", "Data")];
        assert_eq!(pairs, expected.iter().map(|(owner, member)| (owner.to_string(), member.to_string())).collect());
        let rust = "#[derive(Default)]\nstruct Gains { k: f64 }\nenum Mode { Fast }\n/// `Gains::default()`, `Mode::Fast`\n/// `Mode::Idle` is MSL's, `Mode::Slow` is no one's\nfn f() {}\nconst SOURCE: &str = \"enum Mode { Idle }\";\n";
        let tree = SourceTree::of_sources(&[("crates/demo/tests/a.rs", rust)]);
        assert_eq!(DeclaredMembers::of(&tree, &[]).unresolved_paths(&tree), vec!["crates/demo/tests/a.rs:5: `Mode::Slow`: `Mode` has no `Slow`".to_string()]);
    }
}
