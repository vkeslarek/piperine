//! Test support for the expansions of the attributes: `ExpansionGolden` formats an expansion with `prettyplease`
//! and holds it to the file `tests/expansion/<name>.expanded.rs`, printing the first line that differs;
//! `ExpansionAudit` holds an expansion to the three rules that keep an attribute from being magic: it adds
//! inherent items to the author's type and nothing else, with no `unsafe`, no `static`, no trait implementation,
//! no new type, no macro definition, no lint attribute the author did not write, and no path outside
//! `::piperine_abi` and `::core`.

use std::collections::BTreeSet;
use std::path::PathBuf;

use proc_macro2::{TokenStream, TokenTree};
use quote::ToTokens;
use syn::visit::Visit;

/// The golden files of the expansions, in one directory.
#[derive(Clone, Debug)]
pub struct ExpansionGolden {
    directory: PathBuf,
}

impl ExpansionGolden {
    /// The goldens kept in `directory`.
    pub fn in_directory(directory: PathBuf) -> Self {
        Self { directory }
    }

    /// The goldens of the crate: `tests/expansion/`.
    pub fn of_the_crate() -> Self {
        Self::in_directory(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/expansion"))
    }

    /// The file that holds the expansion called `name`.
    pub fn path_of(&self, name: &str) -> PathBuf {
        self.directory.join(format!("{name}.expanded.rs"))
    }

    /// The expansion as formatted Rust, or why it is not Rust.
    pub fn format(expansion: &TokenStream) -> Result<String, String> {
        let file = syn::parse2::<syn::File>(expansion.clone()).map_err(|error| format!("the expansion is not Rust: {error}"))?;
        Ok(prettyplease::unparse(&file))
    }

    /// `Ok` when the formatted expansion equals the golden `name`; otherwise the first line that differs, or the
    /// missing file.
    pub fn compare(&self, name: &str, expansion: &TokenStream) -> Result<(), String> {
        let path = self.path_of(name);
        let expected = std::fs::read_to_string(&path).map_err(|error| format!("the golden {} is unreadable: {error}", path.display()))?;
        match Self::first_difference(&expected, &Self::format(expansion)?) {
            None => Ok(()),
            Some(difference) => Err(format!("the expansion `{name}` differs from {}: {difference}", path.display())),
        }
    }

    /// The first line at which two texts differ, with what each holds; `None` when they are equal.
    fn first_difference(expected: &str, found: &str) -> Option<String> {
        let (left, right): (Vec<&str>, Vec<&str>) = (expected.lines().collect(), found.lines().collect());
        (0..left.len().max(right.len())).find(|line| left.get(*line) != right.get(*line)).map(|line| {
            format!("line {}: expected {:?}, found {:?}", line + 1, left.get(line).unwrap_or(&"<end>"), right.get(line).unwrap_or(&"<end>"))
        })
    }
}

/// What the author wrote, against which an expansion is audited.
#[derive(Clone, Debug)]
pub struct ExpansionAudit {
    written: Authorship,
}

/// What one file declares and writes.
#[derive(Clone, Debug, Default)]
struct Authorship {
    declared_types: BTreeSet<String>,
    trait_implementations: BTreeSet<String>,
    attributes: BTreeSet<String>,
    paths: BTreeSet<String>,
}

impl Authorship {
    /// The text of a path as written: its segments joined, a leading `::` kept.
    fn path_text(path: &syn::Path) -> String {
        let segments: Vec<String> = path.segments.iter().map(|segment| segment.ident.to_string()).collect();
        format!("{}{}", if path.leading_colon.is_some() { "::" } else { "" }, segments.join("::"))
    }

    /// The text of any syntax node, as the token printer writes it.
    fn text(node: &impl ToTokens) -> String {
        node.to_token_stream().to_string()
    }

    /// The identity of a trait implementation: the type and the trait.
    fn implementation(item: &syn::ItemImpl) -> String {
        Self::text(&item.self_ty) + &Self::implemented_trait(item)
    }

    /// The path of the trait an implementation is of, empty for an inherent one.
    fn implemented_trait(item: &syn::ItemImpl) -> String {
        item.trait_.as_ref().map(|(_, path, _)| Self::path_text(path)).unwrap_or_default()
    }
}

impl<'ast> Visit<'ast> for Authorship {
    fn visit_item_struct(&mut self, item: &'ast syn::ItemStruct) {
        self.declared_types.insert(item.ident.to_string());
        syn::visit::visit_item_struct(self, item);
    }

    fn visit_item_enum(&mut self, item: &'ast syn::ItemEnum) {
        self.declared_types.insert(item.ident.to_string());
        syn::visit::visit_item_enum(self, item);
    }

    fn visit_item_union(&mut self, item: &'ast syn::ItemUnion) {
        self.declared_types.insert(item.ident.to_string());
        syn::visit::visit_item_union(self, item);
    }

    fn visit_item_type(&mut self, item: &'ast syn::ItemType) {
        self.declared_types.insert(item.ident.to_string());
        syn::visit::visit_item_type(self, item);
    }

    fn visit_item_trait(&mut self, item: &'ast syn::ItemTrait) {
        self.declared_types.insert(item.ident.to_string());
        syn::visit::visit_item_trait(self, item);
    }

    fn visit_item_impl(&mut self, item: &'ast syn::ItemImpl) {
        if item.trait_.is_some() {
            self.trait_implementations.insert(Self::implementation(item));
        }
        syn::visit::visit_item_impl(self, item);
    }

    fn visit_attribute(&mut self, attribute: &'ast syn::Attribute) {
        self.attributes.insert(Self::text(attribute));
        syn::visit::visit_attribute(self, attribute);
    }

    fn visit_path(&mut self, path: &'ast syn::Path) {
        self.paths.insert(Self::path_text(path));
        syn::visit::visit_path(self, path);
    }
}

/// Collects what an expansion holds that the author did not write.
struct Addition<'a> {
    author: &'a Authorship,
    violations: Vec<String>,
}

impl<'ast> Visit<'ast> for Addition<'_> {
    fn visit_item_static(&mut self, item: &'ast syn::ItemStatic) {
        self.violations.push(format!("a `static` item `{}`", item.ident));
        syn::visit::visit_item_static(self, item);
    }

    fn visit_item_macro(&mut self, item: &'ast syn::ItemMacro) {
        if item.mac.path.is_ident("macro_rules") {
            self.violations.push("a macro definition".to_string());
        }
        syn::visit::visit_item_macro(self, item);
    }

    fn visit_item_struct(&mut self, item: &'ast syn::ItemStruct) {
        self.new_type(&item.ident);
        syn::visit::visit_item_struct(self, item);
    }

    fn visit_item_enum(&mut self, item: &'ast syn::ItemEnum) {
        self.new_type(&item.ident);
        syn::visit::visit_item_enum(self, item);
    }

    fn visit_item_union(&mut self, item: &'ast syn::ItemUnion) {
        self.new_type(&item.ident);
        syn::visit::visit_item_union(self, item);
    }

    fn visit_item_type(&mut self, item: &'ast syn::ItemType) {
        self.new_type(&item.ident);
        syn::visit::visit_item_type(self, item);
    }

    fn visit_item_trait(&mut self, item: &'ast syn::ItemTrait) {
        self.new_type(&item.ident);
        syn::visit::visit_item_trait(self, item);
    }

    fn visit_item_impl(&mut self, item: &'ast syn::ItemImpl) {
        if item.trait_.is_some() && !self.author.trait_implementations.contains(&Authorship::implementation(item)) {
            self.violations.push(format!("a trait implementation `{}`", Authorship::implemented_trait(item)));
        }
        syn::visit::visit_item_impl(self, item);
    }

    fn visit_attribute(&mut self, attribute: &'ast syn::Attribute) {
        let lint = attribute.path().is_ident("allow") || attribute.path().is_ident("expect");
        if lint && !self.author.attributes.contains(&Authorship::text(attribute)) {
            self.violations.push(format!("a lint attribute `{}` the author did not write", Authorship::text(attribute)));
        }
        syn::visit::visit_attribute(self, attribute);
    }

    fn visit_path(&mut self, path: &'ast syn::Path) {
        let text = Authorship::path_text(path);
        if !self.author.paths.contains(&text) && !Self::is_inside_the_allowed_crates(path) && Self::names_another_crate_or_module(path) {
            self.violations.push(format!("a path `{text}` outside ::piperine_abi and ::core"));
        }
        syn::visit::visit_path(self, path);
    }
}

impl Addition<'_> {
    /// Records a type the author did not declare.
    fn new_type(&mut self, name: &syn::Ident) {
        if !self.author.declared_types.contains(&name.to_string()) {
            self.violations.push(format!("a new type `{name}`"));
        }
    }

    /// Whether the path starts at `::piperine_abi` or `::core`.
    fn is_inside_the_allowed_crates(path: &syn::Path) -> bool {
        let first = path.segments.first().map(|segment| segment.ident.to_string());
        path.leading_colon.is_some() && matches!(first.as_deref(), Some("piperine_abi" | "core"))
    }

    /// Whether the path reaches outside the author's own names: absolute, or a module path other than `Self::x`.
    fn names_another_crate_or_module(path: &syn::Path) -> bool {
        let first = path.segments.first().map(|segment| segment.ident.to_string());
        path.leading_colon.is_some() || (path.segments.len() > 1 && first.as_deref() != Some("Self"))
    }
}

impl ExpansionAudit {
    /// The audit of expansions of `author`'s item.
    pub fn of(author: &TokenStream) -> Result<Self, String> {
        let file = syn::parse2::<syn::File>(author.clone()).map_err(|error| format!("the author's item is not Rust: {error}"))?;
        let mut written = Authorship::default();
        written.visit_file(&file);
        Ok(Self { written })
    }

    /// Everything in `expansion` that the three rules forbid, one line each; empty when it is clean.
    pub fn violations(&self, expansion: &TokenStream) -> Result<Vec<String>, String> {
        let file = syn::parse2::<syn::File>(expansion.clone()).map_err(|error| format!("the expansion is not Rust: {error}"))?;
        let mut addition = Addition { author: &self.written, violations: Vec::new() };
        addition.visit_file(&file);
        if Self::holds_unsafe(expansion) {
            addition.violations.push("an `unsafe` token".to_string());
        }
        Ok(addition.violations)
    }

    /// Whether the token stream holds the keyword `unsafe` anywhere, nested groups included.
    fn holds_unsafe(tokens: &TokenStream) -> bool {
        tokens.clone().into_iter().any(|tree| match tree {
            TokenTree::Ident(ident) => ident == "unsafe",
            TokenTree::Group(group) => Self::holds_unsafe(&group.stream()),
            _ => false,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Token streams written as source.
    struct Source;

    impl Source {
        fn tokens(text: &str) -> TokenStream {
            text.parse().expect("tokens")
        }

        /// The violations of `expansion` over the author's `author`.
        fn audit(author: &str, expansion: &str) -> Vec<String> {
            ExpansionAudit::of(&Self::tokens(author)).expect("the author's item").violations(&Self::tokens(expansion)).expect("the expansion")
        }
    }

    const AUTHOR: &str = "struct Tables { p: u32 } impl Tables { fn current(&self) {} }";

    #[test]
    fn a_clean_expansion_passes_the_audit() {
        let clean = "struct Tables { p: u32 } impl Tables { fn current(&self) {} const CURRENT: u32 = 0; \
                     fn specification() -> ::piperine_abi::shape::specification::FunctionSpecification<'static> { ::core::unreachable!() } }";
        assert_eq!(Source::audit(AUTHOR, clean), Vec::<String>::new());
    }

    #[test]
    fn an_unsafe_token_is_a_violation() {
        let violating = "struct Tables { p: u32 } impl Tables { fn f() { unsafe { } } }";
        assert_eq!(Source::audit(AUTHOR, violating), ["an `unsafe` token"]);
    }

    #[test]
    fn a_static_item_is_a_violation_and_a_static_lifetime_is_not() {
        assert_eq!(Source::audit(AUTHOR, "struct Tables { p: u32 } static LAST: u32 = 0;"), ["a `static` item `LAST`"]);
        assert!(Source::audit(AUTHOR, "struct Tables { p: u32 } impl Tables { const NAME: &'static str = \"t\"; }").is_empty());
    }

    #[test]
    fn a_trait_implementation_the_author_did_not_write_is_a_violation() {
        let violating = "struct Tables { p: u32 } impl Clone for Tables { fn clone(&self) -> Self { loop {} } }";
        assert_eq!(Source::audit(AUTHOR, violating), ["a trait implementation `Clone`"]);
        assert!(Source::audit(violating, violating).is_empty(), "the author's own implementation is the author's");
    }

    #[test]
    fn a_new_type_is_a_violation() {
        assert_eq!(Source::audit(AUTHOR, "struct Tables { p: u32 } struct Helper;"), ["a new type `Helper`"]);
        assert_eq!(Source::audit(AUTHOR, "struct Tables { p: u32 } enum Kind { A }"), ["a new type `Kind`"]);
        assert_eq!(Source::audit(AUTHOR, "struct Tables { p: u32 } trait Extra {}"), ["a new type `Extra`"]);
    }

    #[test]
    fn a_macro_definition_is_a_violation() {
        let violating = "struct Tables { p: u32 } macro_rules! helper { () => {}; }";
        assert_eq!(Source::audit(AUTHOR, violating), ["a macro definition"]);
    }

    #[test]
    fn a_lint_attribute_the_author_did_not_write_is_a_violation() {
        let violating = "struct Tables { p: u32 } impl Tables { #[allow(dead_code)] fn f() {} }";
        assert_eq!(Source::audit(AUTHOR, violating), ["a lint attribute `# [allow (dead_code)]` the author did not write"]);
        let written = "struct Tables { p: u32 } impl Tables { #[expect(dead_code)] fn f() {} }";
        assert!(Source::audit(written, written).is_empty(), "a lint attribute the author wrote stays");
    }

    #[test]
    fn a_path_outside_the_abi_and_core_is_a_violation() {
        let violating = "struct Tables { p: u32 } impl Tables { fn f() { ::std::process::exit(0) } }";
        assert_eq!(Source::audit(AUTHOR, violating), ["a path `::std::process::exit` outside ::piperine_abi and ::core"]);
        let relative = "struct Tables { p: u32 } impl Tables { fn f() { other::run() } }";
        assert_eq!(Source::audit(AUTHOR, relative), ["a path `other::run` outside ::piperine_abi and ::core"]);
        assert!(Source::audit(AUTHOR, "struct Tables { p: u32 } impl Tables { fn f() -> u32 { Self::NAME } }").is_empty());
    }

    #[test]
    fn a_golden_equal_to_the_formatted_expansion_passes() {
        assert_eq!(ExpansionGolden::of_the_crate().compare("probe", &Source::tokens("struct Tables { pin: u32 }")), Ok(()));
    }

    #[test]
    fn a_golden_that_differs_names_the_first_line() {
        let refused = ExpansionGolden::of_the_crate().compare("probe", &Source::tokens("struct Tables { other: u32 }")).expect_err("differs");
        assert!(refused.contains("line 2: expected \"    pin: u32,\", found \"    other: u32,\""), "{refused}");
        let longer = ExpansionGolden::of_the_crate().compare("probe", &Source::tokens("struct Tables { pin: u32 } struct Tables2;")).expect_err("differs");
        assert!(longer.contains("line 4"), "{longer}");
    }

    #[test]
    fn a_missing_golden_and_an_expansion_that_is_no_rust_are_refused() {
        let golden = ExpansionGolden::of_the_crate();
        let missing = golden.compare("absent", &Source::tokens("struct A;")).expect_err("no file");
        assert!(missing.contains("absent.expanded.rs"), "{missing}");
        assert!(golden.compare("probe", &Source::tokens("1 +")).expect_err("no Rust").contains("not Rust"));
        assert!(golden.path_of("resistor").ends_with("tests/expansion/resistor.expanded.rs"));
    }
}
