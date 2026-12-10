//! Scope: the `alias` item of §8.6 as text: it parses at namespace scope in every form the grammar of B.3.2 derives, the tree keeps
//! what was written (name, generics, target, the block or its absence), the printer and the formatter write it back, `alias`
//! stays an identifier wherever no identifier follows it (A.1), an alias in a module body, a block or a function body is `E0383`
//! at the alias, and a broken alias names what it expected.

use piperine_language::msl::ast::{AliasDeclaration, File, GenericArguments, Item, ItemKind, ModuleItemKind, SyntaxExpressionKind};
use piperine_language::msl::format::Formatter;
use piperine_language::msl::parser::SourceParser;
use piperine_language::msl::{Diagnostic, SyntaxPrinter};

/// The sources of the aliases of §8.6 and of the feature's interface review, each a whole file.
struct AliasSources;

impl AliasSources {
    /// The three examples of §8.6, as the specification writes them.
    const SPECIFICATION: [&str; 3] = [
        "/// The metal-insulator-metal capacitor of the process.\npub alias CMim = SemiconductorCapacitor { cj: 2m, cjsw: 0.1n };\n\nmodule Filter(a: Electrical, b: Electrical) {\n    let c1 = CMim(a, b) { l: 10u, w: 10u };\n    let c2 = CMim(a, b) { l: 10u, w: 10u, cj: 2.2m };\n}\n",
        "/// The process's n-channel card, and a long-channel card built on it.\npub alias Nch = Mos1 { vto: 0.7, kp: 110u, gamma: 0.4 };\npub alias NchLong = Nch { l: 10u, lambda: 0.01 };\n\n/// A FIFO with its threshold set; the word type is left to the placement.\npub alias Fifo8<T: Repr> = AsyncFifo::<T, 3> { almost_full: 6 };\n",
        "pub fn nch(l: f64, w: f64) -> Mos1 {\n    let vto = if l < 1u { 0.65 } else { 0.7 };\n    Nch { l: l, w: w, vto: vto }\n}\n\nmodule Mirror(d1: Electrical, d2: Electrical, s: Electrical) {\n    let m1 = NchLong(d1, d1, s, s) { w: 4u };\n    let m2 = nch(2u, 4u)(d2, d1, s, s);\n}\n",
    ];

    /// Cards of the interface review (`interface-review.md` §2.5 and the family sections): enum paths as values, a block
    /// over several lines, an alias of an alias.
    const INTERFACE_REVIEW: [&str; 4] = [
        "pub alias D1N4148 = Diode { is: 2.52n, rs: 0.568, n: 1.752, cjo: 4p, mj: 0.4, tt: 20n, bv: 100.0, ibv: 100u };\nalias D1N4148_HOT = D1N4148 { tnom: 85.0 };\n",
        "pub alias NCH = Mos1 { polarity: MosfetPolarity::Nmos, vto: 0.75, kp: 110u, gamma: 0.4, phi: 0.7, lambda: 0.04,\n    tox: 15n };\n",
        "pub alias NCH_SLOW = NCH { vth0: 0.44, u0: 0.032 };\npub alias NCH_FAST = NCH { vth0: 0.36, u0: 0.038 };\n",
        "pub alias RPoly = SemiconductorResistor { rsh: 1k, narrow: 40n, short: 20n, tc1: -0.9m, kf: 2e-25, af: 2.0 };\n",
    ];

    /// The forms of the grammar one by one: no block, an empty block, a shorthand field, a trailing comma, generics, a path
    /// across namespaces, an attribute, inside an inline `mod`.
    const FORMS: [&str; 8] = [
        "alias Plain = Resistor;\n",
        "alias Empty = Resistor {};\n",
        "const r: f64 = 1k;\nalias Short = Resistor { r };\n",
        "alias Trailing = Resistor { r: 1k, };\n",
        "alias Generic<T: Repr, const D: u32> = Fifo<T, D> { depth: D };\n",
        "alias Far = crate::cells::Resistor { r: 2k };\n",
        "#[doc = \"x\"]\npub alias Attributed = Resistor { r: 1k };\n",
        "mod cells {\n    pub alias Inside = super::Resistor { r: 1k };\n}\n",
    ];
}

/// Parsing, printing and formatting of one source.
struct AliasText;

impl AliasText {
    /// `src` parsed as a file, with no diagnostic.
    fn parsed(src: &str) -> File {
        let parsed = SourceParser::parse(src);
        assert!(parsed.diagnostics.is_empty(), "{src}: {:?}", parsed.diagnostics);
        parsed.file
    }

    /// The diagnostics of `src` parsed as a file.
    fn diagnostics(src: &str) -> Vec<Diagnostic> {
        SourceParser::parse(src).diagnostics
    }

    /// The alias items of a file, inline `mod`s included, in source order.
    fn aliases(items: &[Item]) -> Vec<&AliasDeclaration> {
        let mut out = Vec::new();
        for item in items {
            match &item.kind {
                ItemKind::Alias(alias) => out.push(alias),
                ItemKind::Mod(m) => out.extend(Self::aliases(m.items.as_deref().unwrap_or(&[]))),
                _ => {}
            }
        }
        out
    }

    /// The only alias of `src`.
    fn only_alias(src: &str) -> AliasDeclaration {
        let file = Self::parsed(src);
        let aliases = Self::aliases(&file.items);
        assert_eq!(aliases.len(), 1, "{src}: one alias");
        aliases[0].clone()
    }

    /// `src` printed, parsed again to the same tree, and printed again to the same text.
    fn printed(src: &str) -> String {
        let first = Self::parsed(src);
        let text = SyntaxPrinter::print(&first);
        let second = Self::parsed(&text);
        assert!(first == second, "{src}: the printed text parses to another tree:\n{text}");
        assert_eq!(text, SyntaxPrinter::print(&second), "{src}: printing is not idempotent");
        text
    }

    /// The text of `span` in `src`.
    fn at(src: &str, diagnostic: &Diagnostic) -> String {
        src[diagnostic.primary.0.start..diagnostic.primary.0.end].to_string()
    }
}

#[test]
fn every_alias_of_the_specification_and_the_design_parses_and_prints_back() {
    for src in AliasSources::SPECIFICATION.iter().chain(AliasSources::INTERFACE_REVIEW.iter()).chain(AliasSources::FORMS.iter()) {
        let text = AliasText::printed(src);
        assert_eq!(text.matches("alias ").count(), src.matches("alias ").count(), "{src}: the printed text keeps every alias:\n{text}");
    }
}

#[test]
fn the_tree_keeps_the_alias_as_written() {
    let card = AliasText::only_alias("pub alias CMim = SemiconductorCapacitor { cj: 2m, cjsw: 0.1n };");
    assert_eq!(card.name.name, "CMim");
    assert!(card.generics.is_none());
    assert_eq!(card.target.segments.iter().map(|s| s.identifier.name.as_str()).collect::<Vec<_>>(), ["SemiconductorCapacitor"]);
    let bindings = card.bindings.expect("a block");
    assert_eq!(bindings.iter().map(|b| b.name.name.as_str()).collect::<Vec<_>>(), ["cj", "cjsw"], "the bindings in order");
    assert!(bindings.iter().all(|b| !b.shorthand));

    let plain = AliasText::only_alias("alias Plain = Resistor;");
    assert!(plain.bindings.is_none(), "no block is not an empty block");
    let empty = AliasText::only_alias("alias Empty = Resistor {};");
    assert_eq!(empty.bindings.map(|b| b.len()), Some(0), "an empty block is kept");

    let short = AliasText::only_alias("alias Short = Resistor { r };");
    let field = &short.bindings.expect("a block")[0];
    assert!(field.shorthand, "`{{ r }}` is kept as a shorthand field");
    assert!(matches!(&field.value.kind, SyntaxExpressionKind::Path(p) if p.segments[0].identifier.name == "r"));

    let generic = AliasText::only_alias("alias Fifo8<T: Repr> = AsyncFifo::<T, 3> { almost_full: 6 };");
    assert_eq!(generic.generics.expect("generics").params.len(), 1);
    let Some(GenericArguments::Angle { arguments, after_double_colon, .. }) = &generic.target.segments[0].arguments else {
        panic!("the target's generic arguments are kept: {:?}", generic.target)
    };
    assert_eq!(arguments.len(), 2);
    assert!(*after_double_colon, "the turbofish is kept as written");

    let file = AliasText::parsed("/// The card.\npub alias D = Diode { is: 1f };");
    assert!(file.items[0].public, "`pub` is kept");
    assert_eq!(file.items[0].meta.docs.len(), 1, "the doc comment is the alias's");
}

#[test]
fn the_formatter_leaves_a_formatted_alias_unchanged() {
    for src in AliasSources::SPECIFICATION.iter().chain(AliasSources::FORMS.iter()) {
        let once = Formatter::format(src).unwrap_or_else(|d| panic!("{src}: {d:?}"));
        assert_eq!(once.matches("alias ").count(), src.matches("alias ").count(), "{src}: the formatted text keeps every alias:\n{once}");
        assert_eq!(Formatter::check(&once), Ok(true), "{src}: the formatted text is formatted:\n{once}");
        assert_eq!(Formatter::format(&once).as_deref(), Ok(once.as_str()), "{src}: formatting twice changes nothing");
    }
    let tidy = "/// The card.\npub alias CMim = SemiconductorCapacitor { cj: 2m, cjsw: 0.1n };\n";
    assert_eq!(Formatter::format(tidy).as_deref(), Ok(tidy), "a formatted alias is left as it is");
}

#[test]
fn alias_stays_an_identifier_where_no_identifier_follows_it() {
    let module = AliasText::parsed("module M(alias: Electrical) {\n    alias_count: u32 = 1;\n    alias: f64 = 1.0;\n    signal s: Bit;\n    let x = alias * 2.0;\n}\n");
    let ItemKind::Module(m) = &module.items[0].kind else { panic!("a module") };
    assert_eq!(m.ports[0].name.name, "alias", "a port named `alias`");
    assert!(matches!(&m.body[1].kind, ModuleItemKind::Param { name, .. } if name.name == "alias"), "a param named `alias`");

    let signal = AliasText::parsed("module S() {\n    signal alias: Bit;\n    alias = true;\n}\n");
    let ItemKind::Module(m) = &signal.items[0].kind else { panic!("a module") };
    assert!(matches!(&m.body[0].kind, ModuleItemKind::Signal { name, .. } if name.name == "alias"), "a signal named `alias`");
    assert!(matches!(&m.body[1].kind, ModuleItemKind::Definition { .. }), "a definition of `alias`");

    let local = AliasText::parsed("fn f(alias: f64) -> f64 {\n    let alias = alias + 1.0;\n    alias\n}\n");
    assert!(matches!(&local.items[0].kind, ItemKind::Fn(f) if f.name.name == "f"));

    let renamed = AliasText::parsed("use a::b as alias;\nfn alias() {}\n");
    assert!(matches!(&renamed.items[0].kind, ItemKind::Use(_)));
    assert!(matches!(&renamed.items[1].kind, ItemKind::Fn(f) if f.name.name == "alias"), "a function named `alias`");
    for src in ["use a::b as alias;\n", "module M(alias: Electrical) {}\n"] {
        AliasText::printed(src);
    }
}

#[test]
fn an_alias_out_of_namespace_scope_is_e0383_at_the_alias() {
    let cases = [
        ("module Top() {\n    alias Local = Resistor { r: 1k };\n}\n", "a module body"),
        ("module Top() {\n    pub alias Local = Resistor { r: 1k };\n}\n", "a module body"),
        ("const C: f64 = {\n    alias Local = Resistor { r: 1k };\n    1.0\n};\n", "a block"),
        ("fn f() -> f64 {\n    alias Local = Resistor { r: 1k };\n    1.0\n}\n", "a function body"),
    ];
    for (src, place) in cases {
        let diagnostics = AliasText::diagnostics(src);
        let refusals: Vec<&Diagnostic> = diagnostics.iter().filter(|d| d.code == "E0383").collect();
        assert_eq!(refusals.len(), 1, "{src}: one E0383 in {diagnostics:?}");
        assert_eq!(refusals[0].message, format!("an alias declared in {place}"), "{src}");
        let text = AliasText::at(src, refusals[0]);
        assert!(text.contains("alias Local = Resistor { r: 1k };"), "{src}: the span is the alias item, not `{text}`");
        assert!(diagnostics.iter().all(|d| d.code == "E0383"), "{src}: no other diagnostic, {diagnostics:?}");
    }
    assert!(AliasText::diagnostics("mod m { alias Local = Resistor { r: 1k }; }").is_empty(), "an inline `mod` is a namespace");
}

#[test]
fn a_broken_alias_names_what_it_expected() {
    let cases = [
        ("alias A = Resistor { r: 1k }\nmodule M() {}\n", "`;`"),
        ("alias A Resistor { r: 1k };\n", "`=`"),
        ("alias A = ;\n", "expected path"),
    ];
    for (src, expected) in cases {
        let diagnostics = AliasText::diagnostics(src);
        assert!(!diagnostics.is_empty(), "{src}: a broken alias is an error");
        let said = diagnostics.iter().map(|d| format!("{} {}", d.message, d.primary.1)).collect::<Vec<_>>().join(" | ");
        assert!(said.contains(expected), "{src}: the error names {expected}: {said}");
    }
}
