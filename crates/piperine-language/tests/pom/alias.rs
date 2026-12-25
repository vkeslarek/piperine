//! Scope: the `alias` item in the object model (§8.6): an alias is an item as written, with its generics, target and
//! bindings; an alias of an alias of a module is three items, each reached from the one before; a placement keeps the
//! head it was written with; the design rebuilds its tree and its JSON with aliases present.

use piperine_language_fixtures::source_rebuild::SourceRebuild;
use piperine_language::msl::parser::SourceParser;
use piperine_language::pom::{Design, Reflect};

/// The sources of this target: a module, an alias of it, an alias of that alias, and placements through each.
struct AliasDesigns;

impl AliasDesigns {
    /// Three items: the module `Mos`, `Nch` that binds its model, `NchLong` that binds its length.
    const CHAIN: &'static str = "\
pub module Mos() {
    d: f64 = 1.0;
    g: f64 = 2.0;
    model: f64;
    l: f64 = 1u;
    w: f64 = 1u;
}

/// an n-channel device
pub alias Nch = Mos { model: 1.0 };
alias NchLong = Nch { l: 10u };
alias Bare = Mos;

module Top() {
    let a = NchLong() { w: 4u };
    let b = Mos() { model: 2.0 };
}
";

    /// A generic alias as written: its generic parameter and the target's arguments.
    const GENERIC: &'static str = "\
module Fifo<T, const N: u32>() {
    x: f64 = 0.0;
    almost_full: u32 = 1;
}

alias Fifo8<T> = Fifo::<T, 3> { almost_full: 6 };
";

    fn design(src: &str) -> Design {
        Design::builder().source("top.msl", src).build()
    }
}

#[test]
fn an_alias_of_an_alias_of_a_module_is_three_items_each_walkable_to_the_next() {
    let design = AliasDesigns::design(AliasDesigns::CHAIN);
    let (module, nch, long) = (design.module("Mos").unwrap(), design.alias("Nch").unwrap(), design.alias("NchLong").unwrap());
    assert_eq!(design.aliases(), vec![nch, long, design.alias("Bare").unwrap()], "each alias is one item of its file, in source order");
    assert_eq!(long.target(), Some(nch.declaration()), "NchLong's target is the alias Nch, not its module");
    assert_eq!(nch.target(), Some(module.declaration()), "Nch's target is the module");
    assert_eq!(long.target_path().text(), "Nch");
    assert_eq!(long.chain(), vec![long, nch]);
    assert_eq!(long.module(), Some(module));
    assert_eq!(nch.module(), Some(module));
}

#[test]
fn an_alias_keeps_its_own_bindings_docs_and_visibility_as_written() {
    let design = AliasDesigns::design(AliasDesigns::CHAIN);
    let (nch, long, bare) = (design.alias("Nch").unwrap(), design.alias("NchLong").unwrap(), design.alias("Bare").unwrap());
    let written = |a: piperine_language::pom::ReflectedAlias<'_>| a.bindings().iter().map(|b| format!("{}: {}", b.name(), b.value().text())).collect::<Vec<_>>();
    assert_eq!(written(nch), ["model: 1.0"]);
    assert_eq!(written(long), ["l: 10u"], "an alias of an alias holds only its own block, not its target's");
    assert!(bare.bindings().is_empty());
    assert!(nch.is_pub() && !long.is_pub());
    assert_eq!(nch.docs().iter().map(|d| d.text.trim()).collect::<Vec<_>>(), ["an n-channel device"]);
    assert_eq!(nch.declaration().kind().label(), "Alias");
    assert_eq!(nch.qualified_name(), "Nch");
}

#[test]
fn a_generic_alias_holds_its_generics_and_its_target_arguments_as_written() {
    let design = AliasDesigns::design(AliasDesigns::GENERIC);
    let fifo8 = design.alias("Fifo8").unwrap();
    let generics: Vec<_> = fifo8.generics().iter().filter_map(|g| Reflect::name(*g)).collect();
    assert_eq!(generics, ["T"]);
    assert_eq!(fifo8.target_path().text(), "Fifo::<T, 3>");
    assert_eq!(fifo8.module(), design.module("Fifo"));
}

#[test]
fn an_instance_placed_through_an_alias_names_that_alias() {
    let design = AliasDesigns::design(AliasDesigns::CHAIN);
    let top = design.module("Top").unwrap();
    let (through, direct) = (top.instance("a").unwrap(), top.instance("b").unwrap());
    let long = design.alias("NchLong").unwrap();
    assert_eq!(through.head(), Some(long.declaration()), "the head as written is the alias");
    assert_eq!(through.alias(), Some(long));
    assert_eq!(through.callee().text(), "NchLong");
    assert_eq!(through.param_bindings().iter().map(|b| b.name()).collect::<Vec<_>>(), ["w"], "the placement's block is its own, the alias's bindings stay on the alias");
    assert_eq!(direct.head(), Some(design.module("Mos").unwrap().declaration()), "a placement by the module's name names the module");
    assert_eq!(direct.alias(), None);
}

#[test]
fn a_design_with_aliases_rebuilds_its_tree_and_its_json() {
    for src in [AliasDesigns::CHAIN, AliasDesigns::GENERIC] {
        let design = AliasDesigns::design(src);
        assert!(design.check().is_empty(), "{:?}", design.check());
        let parsed = SourceParser::parse(src).file;
        assert_eq!(format!("{:#?}", design.files()[0].to_ast()), format!("{parsed:#?}"), "the tree rebuilt from the design is the parsed one, spans included");
        let json = serde_json::to_string(&design).expect("a design serializes");
        let back = Design::from_json(&json).expect("the JSON of a design with aliases reads back");
        assert_eq!(back.dump(), design.dump());
        assert_eq!(back.alias("NchLong").map(|a| a.bindings().len()), design.alias("NchLong").map(|a| a.bindings().len()));
    }
}

#[test]
fn call05_ac6_store_pom_only_bindings_alias_wrote_chain() {
    // CALL-05 AC 6 (§8.6.5): each alias stores the bindings of its own block; what a placement through it binds is a walk of
    // the chain, the innermost block first
    let design = AliasDesigns::design(AliasDesigns::CHAIN);
    let (nch, long) = (design.alias("Nch").unwrap(), design.alias("NchLong").unwrap());
    assert_eq!(long.bindings().iter().map(|b| b.name()).collect::<Vec<_>>(), ["l"], "the target's binding is not copied into the alias");
    assert_eq!(nch.bindings().iter().map(|b| b.name()).collect::<Vec<_>>(), ["model"]);
    let walked: Vec<&str> = design.alias_bindings(long.declaration().id()).iter().map(|field| field.name.text.as_str()).collect();
    assert_eq!(walked, ["model", "l"]);
    assert_eq!(long.chain(), vec![long, nch]);
}
