//! Scope: name resolution over the POM: the built-in
//! table, namespace and module scopes, imports and the prelude, and the
//! resolution of every path in types, signatures and bodies, with the
//! binding errors `E0161`, `E0330` and `E0457`.

use piperine_language_fixtures::source_rebuild::SourceRebuild;
use piperine_language::pom::{DeclarationKind, LanguageItem, NumberFamily, PrimitiveType};
use piperine_language::types::Stage;
use piperine_language_fixtures::pom::PomSource;
use piperine_language_fixtures::prelude_design::PreludeDesign;

#[test]
fn every_primitive_name_resolves_to_its_declaration_in_std_core() {
    // NAME-01, NAME-02: a primitive is an intrinsic struct of `std::core` the prelude names; `uN`, `iN`, `fN`, `usize` and
    // `isize` are the prelude names of a family with their width (exception 7), and no other spelling is one.
    let names = [
        ("bool", PrimitiveType::Bool),
        ("Event", PrimitiveType::Event),
        ("str", PrimitiveType::Str),
        ("usize", PrimitiveType::Number { family: NumberFamily::Unsigned, width: Some(64) }),
        ("isize", PrimitiveType::Number { family: NumberFamily::Signed, width: Some(64) }),
        ("u1", PrimitiveType::Number { family: NumberFamily::Unsigned, width: Some(1) }),
        ("u8", PrimitiveType::Number { family: NumberFamily::Unsigned, width: Some(8) }),
        ("u128", PrimitiveType::Number { family: NumberFamily::Unsigned, width: Some(128) }),
        ("i1", PrimitiveType::Number { family: NumberFamily::Signed, width: Some(1) }),
        ("i64", PrimitiveType::Number { family: NumberFamily::Signed, width: Some(64) }),
        ("i128", PrimitiveType::Number { family: NumberFamily::Signed, width: Some(128) }),
        ("f16", PrimitiveType::Number { family: NumberFamily::Float, width: Some(16) }),
        ("f32", PrimitiveType::Number { family: NumberFamily::Float, width: Some(32) }),
        ("f64", PrimitiveType::Number { family: NumberFamily::Float, width: Some(64) }),
        ("f128", PrimitiveType::Number { family: NumberFamily::Float, width: Some(128) }),
    ];
    let src: String = names.iter().enumerate().map(|(index, (name, _))| format!("fn f{index}(a: {name}) {{}}\n")).collect();
    let design = PomSource::build(&src);
    assert!(design.diagnostics().is_empty(), "{:?}", design.diagnostics());
    for (name, primitive) in names {
        let resolution = NameResolutions::one(&design, name)[0];
        assert_eq!(design.language_items().primitive(resolution), Some(primitive), "{name}");
        let declaration = match resolution {
            PomResolution::Declaration(declaration) | PomResolution::PreludeFamily { declaration, .. } => declaration,
            other => panic!("`{name}` resolves to {other:?}"),
        };
        assert!(design.is_declared_in_std(declaration), "`{name}` is a declaration of `std`");
    }
    for name in ["u0", "u129", "i0", "i129", "f8", "f64x", "f", "u", "u01"] {
        let design = PomSource::build(&format!("fn probe(a: {name}) {{}}\n"));
        assert_eq!(PomSource::codes(&design), ["E0161"], "`{name}` names nothing");
        assert_eq!(NameResolutions::one(&design, name), [PomResolution::Unresolved], "{name}");
    }
}

#[test]
fn the_constants_are_declarations_of_std() {
    // STD-15 AC 1: the constants of §1 are items of `std::constants`, which the prelude names.
    let names = ["PI", "ELEMENTARY_CHARGE", "BOLTZMANN_CONSTANT", "PLANCK_CONSTANT", "SPEED_OF_LIGHT", "ELECTRIC_CONSTANT", "MAGNETIC_CONSTANT"];
    let src: String = names.iter().enumerate().map(|(index, name)| format!("const C{index}: f64 = {name};\n")).collect();
    let design = Design::builder().source("top.msl", &src).build();
    assert!(design.diagnostics().is_empty(), "{:?}", design.diagnostics());
    for name in names {
        let wanted = design.std_crate().find(&format!("constants::{name}")).unwrap_or_else(|| panic!("`{name}` is declared in `std::constants`"));
        assert_eq!(NameResolutions::one(&design, name), [PomResolution::Declaration(wanted.id())], "{name}");
    }
}

#[test]
fn the_names_the_language_gave_are_language_items() {
    // T144: the closed table of built-in names is gone; each name it held is a language item of `std::core`, found by its
    // path once, and `gnd` is the one keyword that names a value.
    let items = [
        (LanguageItem::Bool, "core::bool"),
        (LanguageItem::Str, "core::str"),
        (LanguageItem::Event, "core::Event"),
        (LanguageItem::UnsignedFamily, "core::UInt"),
        (LanguageItem::SignedFamily, "core::Int"),
        (LanguageItem::FloatFamily, "core::Float"),
        (LanguageItem::NatureBound, "core::Nature"),
        (LanguageItem::FnBound, "core::Fn"),
        (LanguageItem::ChangesChanged, "core::Changes::changed"),
        (LanguageItem::ChangesPrevious, "core::Changes::prev"),
        (LanguageItem::SharedOthers, "core::Shared::others"),
        (LanguageItem::ConservedInflow, "core::Conserved::inflow"),
    ];
    let design = Design::builder().source("top.msl", "").build();
    for (item, path) in items {
        assert_eq!(item.path(), path, "{item:?}");
        let declared = design.std_crate().find(path).unwrap_or_else(|| panic!("`{path}` is declared"));
        assert_eq!(design.language_items().declaration(item), Some(declared.id()), "{item:?}");
    }
    assert_eq!(PomResolution::GROUND_KEYWORD, "gnd");
}

#[test]
fn name01_ac1_resolve_name_model_keyword_appendix_declaration_crate() {
    // NAME-01 AC 1: every name of a model is a keyword of Appendix A or a declaration of a crate, `std` included: the
    // primitives, the bounds, the carrier methods and the core primitives are declarations of `std`, and `gnd` is the
    // keyword.
    let src = "\
nature Wire;
impl Discrete<bool> for Wire {}
module M(a: Wire, b: u8, s: str, e: Event, n: UInt<4>, x: f64) {
    let c = a.changed();
    let p = a.prev();
}
fn g<N: Nature, F: Fn(f64) -> f64>(node: N, f: F) -> usize { 0 }
analog for M { let r = gnd; }
";
    let design = PomSource::with_core(src);
    assert!(design.diagnostics().is_empty(), "{:?}", design.diagnostics());
    let mut seen = 0;
    for index in 0..design.path_count() {
        let path = design.path(PathId(index as u32));
        if design.is_declared_in_std(path.enclosing().id()) {
            continue;
        }
        for segment in path.segments() {
            let declaration = match segment.resolution {
                PomResolution::Declaration(declaration) | PomResolution::PreludeFamily { declaration, .. } => declaration,
                PomResolution::Ground => {
                    assert_eq!(segment.name.text, "gnd", "only the keyword `gnd` resolves to no declaration");
                    seen += 1;
                    continue;
                }
                other => panic!("`{}` resolves to {other:?}", segment.name.text),
            };
            assert!(design.declaration(declaration).name().is_some(), "{}", segment.name.text);
            seen += 1;
        }
    }
    assert!(seen > 10, "the model's paths were read: {seen}");
    for (name, item) in [("bool", LanguageItem::Bool), ("str", LanguageItem::Str), ("Event", LanguageItem::Event), ("UInt", LanguageItem::UnsignedFamily), ("Nature", LanguageItem::NatureBound), ("Fn", LanguageItem::FnBound)] {
        for segments in NameResolutions::resolutions(&design, name) {
            assert!(design.language_items().names(segments[0], item), "`{name}`: {segments:?}");
        }
    }
    for (call, item) in [("a.changed()", LanguageItem::ChangesChanged), ("a.prev()", LanguageItem::ChangesPrevious)] {
        let resolution = PreludeDesign::member_resolution(&design, call);
        assert!(design.language_items().names(resolution, item), "`{call}`: {resolution:?}");
    }
}

#[test]
fn name01_ac2_item_provided_engine_std_declare_extern_intrinsic() {
    // NAME-01 AC 2: an item the engine provides is declared in `std` as `extern "intrinsic"` with its full signature: the
    // primitive structs, the bounds, the core functions (`is_operating_point` among them) and modules, each found as its
    // language item.
    let design = Design::builder().source("top.msl", "").build();
    let intrinsic = [
        LanguageItem::Bool,
        LanguageItem::Str,
        LanguageItem::Event,
        LanguageItem::UnsignedFamily,
        LanguageItem::SignedFamily,
        LanguageItem::FloatFamily,
        LanguageItem::NatureBound,
        LanguageItem::FnBound,
        LanguageItem::Probe,
        LanguageItem::RecordFields,
        LanguageItem::Range,
        LanguageItem::Iterator,
    ];
    let engine_given = intrinsic.into_iter().chain(LanguageItem::all().filter(|item| item.is_core_function() || item.is_core_module()));
    let mut count = 0;
    for item in engine_given {
        let declaration = design.language_items().declaration(item).unwrap_or_else(|| panic!("`{}` is declared", item.path()));
        assert!(design.is_declared_in_std(declaration), "{item:?}");
        let is_intrinsic = match design.declaration_data(declaration).kind.clone() {
            DeclarationKind::Struct(data) => data.is_intrinsic(),
            DeclarationKind::Trait(data) => data.is_intrinsic(),
            DeclarationKind::Fn(data) => data.is_intrinsic(),
            DeclarationKind::Module(data) => data.is_intrinsic(),
            other => panic!("`{}` is a {other:?}", item.path()),
        };
        assert!(is_intrinsic, "`{}` is `extern \"intrinsic\"`", item.path());
        count += 1;
    }
    assert_eq!(count, 12 + 17 + 8, "the primitives and bounds, the 17 core functions, `panic` among them, and the 8 core modules");
    // the methods of the carrier traits are the trait's own, implemented `extern "intrinsic"` by the impls of `std/core.msl`
    for item in [LanguageItem::ChangesChanged, LanguageItem::ChangesPrevious, LanguageItem::SharedOthers, LanguageItem::ConservedInflow] {
        let declaration = design.language_items().declaration(item).unwrap_or_else(|| panic!("`{}` is declared", item.path()));
        let owner = design.declaration_data(declaration).parent.expect("a trait function has its trait");
        assert!(matches!(design.declaration_data(owner).kind.clone(), DeclarationKind::Trait(data) if data.is_intrinsic()), "{item:?}");
    }
}

#[test]
fn name01_ac5_local_item_binding_has_name_prelude_item() {
    // NAME-01 AC 5: a local item or binding named like a prelude item (`Nature`, `str`, `bool`, `u8`) shadows it, as any
    // import does: its uses name the local, and no code is reported.
    let src = "\
struct Nature {}
struct str {}
struct bool {}
struct u8 {}
fn items(a: Nature, b: str, c: bool, d: u8) {}
fn bindings() { let Nature = 1; let str = 2; let bool = 3; let u8 = 4; Nature; str; bool; u8; }
";
    let design = PomSource::build(src);
    assert!(design.diagnostics().is_empty(), "{:?}", design.diagnostics());
    for name in ["Nature", "str", "bool", "u8"] {
        let item = NameResolutions::declaration(&design, name);
        let local = NameResolutions::local(&design, "bindings", name);
        let uses = NameResolutions::resolutions(&design, name);
        assert_eq!(uses.len(), 2, "`{name}`: one type use, one value use");
        assert_eq!(uses[0], [item], "`{name}` in a signature is the local item");
        assert_eq!(uses[1], [local], "`{name}` as a value is the local binding");
        assert_eq!(design.language_items().primitive(item), None, "`{name}` is no primitive of std");
    }
}

#[test]
fn name02_ac2_model_writes_un_fn_usize_isize_resolve() {
    // NAME-02 AC 2: `uN`, `iN`, `fN`, `usize` and `isize` resolve, as a link, to the declaration of `UInt`, `Int` or `Float` with
    // their width (`usize` is `UInt<64>`, `isize` is `Int<64>`); the POM keeps the name as written.
    let names = [("u8", LanguageItem::UnsignedFamily, 8), ("i16", LanguageItem::SignedFamily, 16), ("f32", LanguageItem::FloatFamily, 32), ("usize", LanguageItem::UnsignedFamily, 64), ("isize", LanguageItem::SignedFamily, 64)];
    let src: String = names.iter().enumerate().map(|(index, (name, _, _))| format!("fn f{index}(a: {name}) {{}}\n")).collect();
    let design = PomSource::build(&src);
    assert!(design.diagnostics().is_empty(), "{:?}", design.diagnostics());
    for (name, item, width) in names {
        let family = design.language_items().declaration(item).expect("`std` declares the family");
        let resolutions = NameResolutions::resolutions(&design, name);
        assert_eq!(resolutions, [[PomResolution::PreludeFamily { declaration: family, width }]], "{name}");
        let written: Vec<_> = (0..design.path_count()).map(|i| design.path(PathId(i as u32))).filter(|p| !design.is_declared_in_std(p.enclosing().id())).flat_map(|p| p.segments().iter().map(|s| s.name.text.clone()).collect::<Vec<_>>()).collect();
        assert!(written.iter().any(|text| text == name), "the POM keeps `{name}` as written: {written:?}");
    }
    let shadowed = PomSource::build("struct u8 {}\nfn g(a: u8) {}\n");
    assert!(matches!(NameResolutions::one(&shadowed, "u8")[0], PomResolution::Declaration(_)), "a local `u8` wins over the family");
}

#[test]
fn a_probe_is_its_std_function_by_any_path() {
    // NAME-01 (T147): a probe is a call of the `std` function its path resolves to, written with any path, and has no class
    // of its own; a model's own function named `flow` is no probe.
    use piperine_language::pom::{BodyExpressionId, BodyExpressionKind, CallClass};
    let src = "fn probes<N: Nature>(n: N) { potential(n); std::core::solve::potential(n); std::core::solve::flow(n); }\nfn flow(x: f64) -> f64 { x }\nfn plain() -> f64 { flow(1.0) }\n";
    let design = PomSource::with_core(src);
    let calls: Vec<_> = (0..design.expression_count())
        .map(|i| design.expression(BodyExpressionId(i as u32)))
        .filter(|e| !e.enclosing().file().owning_crate().is_std() && matches!(e.kind(), BodyExpressionKind::Call { .. }))
        .collect();
    let probes: Vec<bool> = calls.iter().map(|call| design.call_is_probe(call.id())).collect();
    assert_eq!(probes, [true, true, true, false], "{:?}", design.diagnostics());
    for call in calls {
        let BodyExpressionKind::Call { class, .. } = call.kind() else { unreachable!() };
        assert_eq!(*class, CallClass::Function, "a probe is an ordinary call of its function");
    }
}

#[test]
fn name01_ac3_extern_intrinsic_stage_written_outside_std_report() {
    // NAME-01 AC 3: `extern "intrinsic"` on any item (a function, a module, a struct or a trait, every kind the grammar
    // lets carry an ABI string), with the `#[stage]` of the item or of its parameters, is one `E0125` per item outside
    // `std`, at the item's name; the same text in `std` is clean. Re-pinned 5 rows to 6: the trait row is new, since the
    // rule is one predicate over every intrinsic item, not a list of kinds (a trait was accepted silently before).
    let items = [
        ("extern \"intrinsic\" fn f(x: f64) -> f64;", "f"),
        ("#[stage(solve)]\nextern \"intrinsic\" fn g(#[stage(param)] x: f64) -> f64;", "g"),
        ("extern \"intrinsic\" fn h(#[stage(param)] x: f64) -> f64;", "h"),
        ("extern \"intrinsic\" module Mi(a: f64) -> f64 {}", "Mi"),
        ("extern \"intrinsic\" struct Si;", "Si"),
        ("extern \"intrinsic\" trait Ti {}", "Ti"),
    ];
    assert_eq!(items.len(), 6, "one row per kind and stage form");
    for (source, name) in items {
        let design = PomSource::build(&format!("{source}\n"));
        let found = PreludeDesign::with_code(&design, "E0125");
        assert_eq!(found.len(), 1, "`{name}`: {:?}", design.diagnostics());
        assert_eq!(PreludeDesign::primary_text(&design, found[0]), name);
        assert_eq!(design.diagnostics().len(), 1, "`{name}` reports once: {:?}", design.diagnostics());
    }
    let staged = PomSource::build("#[stage(solve)]\nextern \"intrinsic\" fn g(x: f64) -> f64;\n");
    let help = PreludeDesign::with_code(&staged, "E0125")[0].diagnostic.help.clone().unwrap_or_default();
    assert!(help.contains("#[stage]"), "{help}");
    let inside = PomSource::with_core("");
    assert!(PreludeDesign::with_code(&inside, "E0125").is_empty(), "{:?}", inside.diagnostics());
}

#[test]
fn name01_ac4_std_item_named_short_name_full_path() {
    // NAME-01 AC 4: a `std` item named by its short name, by its full path or through a re-export is one item:
    // `potential(n)`, `std::core::solve::potential(n)` and `m::reads(n)` are the one probe, `bool` and `std::core::bool`
    // the one type.
    let src = "\
mod m { pub use std::core::solve::potential as reads; }
fn short(a: bool) -> bool { a }
fn long(a: std::core::bool) -> std::core::bool { a }
module P(n: Electrical) {}
analog for P {
    let a = potential(n);
    let b = std::core::solve::potential(n);
    let c = m::reads(n);
}
";
    let design = PomSource::with_core(src);
    assert!(design.diagnostics().is_empty(), "{:?}", design.diagnostics());
    let potential = design.language_items().declaration(LanguageItem::Potential).expect("`potential` is declared");
    // `std::core::solve::potential` is written twice: in the `use` of `m` and in the call
    let long_paths = NameResolutions::resolutions(&design, "std::core::solve::potential");
    assert_eq!(long_paths.len(), 2);
    let called = [NameResolutions::one(&design, "potential")[0], *NameResolutions::one(&design, "m::reads").last().unwrap()];
    for resolution in called.into_iter().chain(long_paths.iter().map(|segments| *segments.last().unwrap())) {
        assert_eq!(resolution, PomResolution::Declaration(potential));
        assert_eq!(design.probe_role(resolution), Some(piperine_language::pom::ProbeRole::Potential));
    }
    let short = NameResolutions::resolutions(&design, "bool");
    let long = NameResolutions::resolutions(&design, "std::core::bool");
    assert_eq!((short.len(), long.len()), (2, 2));
    for resolution in short.iter().map(|segments| segments[0]).chain(long.iter().map(|segments| *segments.last().unwrap())) {
        assert_eq!(design.language_items().primitive(resolution), Some(PrimitiveType::Bool));
        assert_eq!(resolution, short[0][0]);
    }
}

use piperine_language::pom::{Design, DesignBuilder, PathId, Reflect, PomResolution};

/// Reads what paths, locals and patterns of a design resolve to.
struct NameResolutions;

impl NameResolutions {
    /// The per-segment resolutions of every path of the model (not of `std`) whose segments, joined by `::`,
    /// read `joined`, in arena order.
    fn resolutions(design: &Design, joined: &str) -> Vec<Vec<PomResolution>> {
        (0..design.path_count())
            .map(|i| design.path(PathId(i as u32)))
            .filter(|p| !design.is_declared_in_std(p.enclosing().id()))
            .filter(|p| p.segments().iter().map(|s| s.name.text.as_str()).collect::<Vec<_>>().join("::") == joined)
            .map(|p| p.segments().iter().map(|s| s.resolution).collect())
            .collect()
    }

    /// The single path written `joined`: its resolutions.
    fn one(design: &Design, joined: &str) -> Vec<PomResolution> {
        let mut all = NameResolutions::resolutions(design, joined);
        assert_eq!(all.len(), 1, "exactly one path `{joined}`");
        all.remove(0)
    }

    fn declaration(design: &Design, path: &str) -> PomResolution {
        PomResolution::Declaration(design.find(path).unwrap_or_else(|| panic!("`{path}` is declared")).id())
    }

    /// The `Binding` or `FnParam` declaration named `name` among the children of `owner`.
    fn local(design: &Design, owner: &str, name: &str) -> PomResolution {
        let owner = design.find(owner).unwrap_or_else(|| panic!("`{owner}` is declared"));
        let found = owner.children().into_iter().filter(|c| c.name() == Some(name) && matches!(c.kind().label(), "Binding" | "FnParam")).collect::<Vec<_>>();
        assert_eq!(found.len(), 1, "one local `{name}` in `{}`", owner.name().unwrap_or("-"));
        PomResolution::Declaration(found[0].id())
    }

    /// Every plain identifier pattern named `name`: its id, resolution and binding declaration.
    fn identifier_patterns(design: &Design, name: &str) -> Vec<(PatternId, PomResolution, piperine_language::pom::DeclarationId)> {
        (0..design.pattern_count())
            .filter_map(|i| {
                let id = PatternId(i as u32);
                if design.is_declared_in_std(design.pattern(id).enclosing().id()) {
                    return None;
                }
                match design.pattern(id).kind() {
                    BodyPatternKind::Identifier { name: n, resolution: res, binding, .. } if n.text == name => Some((id, *res, *binding)),
                    _ => None,
                }
            })
            .collect()
    }

    fn is_binding(design: &Design, binding: piperine_language::pom::DeclarationId) -> bool {
        design.declaration(binding).as_binding().expect("a Binding declaration").is_binding()
    }

    /// The function named `name`, in any crate of the design.
    fn function<'d>(design: &'d Design, name: &str) -> piperine_language::pom::ReflectedFunction<'d> {
        let all = design.crates().into_iter().flat_map(|c| c.declarations()).filter_map(|d| d.as_function());
        all.into_iter().find(|f| f.name() == Some(name)).unwrap_or_else(|| panic!("a function `{name}`"))
    }
}

/// Reads the library catalogue against the specification.
struct LibraryCatalogue;

impl LibraryCatalogue {
    /// The primitive a path of one segment resolved to, for every path spelled `name`.
    fn primitives(design: &Design, name: &str) -> Vec<Option<PrimitiveType>> {
        NameResolutions::resolutions(design, name)
            .into_iter()
            .map(|segments| match segments.as_slice() {
                [only] => design.language_items().primitive(*only),
                _ => None,
            })
            .collect()
    }

    /// The one trait of H.8 that `std::core` declares: the simulator reads it (§8.5.6).
    const CORE_TRAIT: &str = "InstanceMultiplicity";

    /// The first cell of every row of the table under the heading starting `heading` in Appendix H,
    /// without its backticks and generic arguments (`UInt<N>` gives `UInt`).
    fn appendix_methods_names(heading: &str) -> Vec<String> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/spec/appendix_h_library.md");
        let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let start = text.find(heading).unwrap_or_else(|| panic!("heading `{heading}`"));
        let body = &text[start + heading.len()..];
        let body = &body[..body.find("\n## ").unwrap_or(body.len())];
        body.lines()
            .filter(|l| l.starts_with("| `"))
            .map(|l| {
                let cell = l.trim_start_matches('|').split('|').next().unwrap().trim().trim_matches('`');
                // H.9 writes `Option<T>` as `T?` (§1.2.15): the row names the type `Option`
                if cell == "T?" { "Option".to_string() } else { cell.split('<').next().unwrap().to_string() }
            })
            .collect()
    }
}

/// Adds source items to the standard library of a design builder.
struct StdLibraryBuilder;

impl StdLibraryBuilder {
    /// `items` as the `pub` content of `std::prelude` (what `.prelude(name, items)` used to register), beside the
    /// library traits of `std/traits.msl`, the `Option` of `std/option.msl` and the `Iterator` of `std/sequences.msl` their
    /// signatures name and the primitives of `std/core.msl` with `Discrete` (`PomSource::primitives_under_traits`), which the prelude re-exports. It is a second std file so the fixture's own `//!` comments stay legal.
    fn std_lib(builder: DesignBuilder, items: &str) -> DesignBuilder {
        let traits = piperine_language::pom::StandardLibrary::file("std/traits.msl").expect("the embedded library declares its traits");
        let option = piperine_language::pom::StandardLibrary::file("std/option.msl").expect("the embedded library declares `Option`");
        let sequences = piperine_language::pom::StandardLibrary::file("std/sequences.msl").expect("the embedded library declares `Iterator`");
        builder
            .std_source("lib.msl", "pub mod prelude;\npub mod traits;\npub mod option;\npub mod sequences;\npub mod core;\n")
            .std_source("traits.msl", traits)
            .std_source("option.msl", option)
            .std_source("sequences.msl", sequences)
            .std_source("core.msl", PomSource::primitives_under_traits())
            .std_source("prelude.msl", format!("{items}\npub use crate::traits::*;\npub use crate::option::*;\npub use crate::option::Option::*;\npub use crate::sequences::*;\npub use crate::core::*;\n"))
    }
}

#[test]
fn a_model_item_named_like_a_core_primitive_of_std_shadows_it() {
    // §14 rule 1 (T109, S16): the functions and modules `std::core` declares are library items, so a model's own item of
    // the name is no `E0457` and is what its uses name, as for any import
    let src = "fn ddt(x: f64) -> f64 { x }\nmodule temperature() {}\nmod inner { struct bound_step {} }\nfn idt() {}\nfn f64x() {}\nstruct u8 {}\nfn user() -> f64 { ddt(1.0) }\n";
    let design = PomSource::with_core(src);
    assert!(PreludeDesign::with_code(&design, "E0457").is_empty(), "{:?}", design.diagnostics());
    let PomResolution::Declaration(called) = NameResolutions::one(&design, "ddt")[0] else { panic!("`ddt` resolves to a declaration") };
    assert_eq!(design.language_items().item(called), None, "the model's own `ddt`, not the one of `std::core`");
}

#[test]
fn continuation_variables_are_core_functions() {
    // Spec 14.4.7: `gmin()` and `source_scale()` are core environment functions, declared in `std::core::solve`.
    let design = PomSource::with_core("fn g() -> f64 { gmin() * source_scale() }");
    assert!(PreludeDesign::with_code(&design, "E0161").is_empty(), "{:?}", design.diagnostics());
    for (name, item) in [("gmin", LanguageItem::Gmin), ("source_scale", LanguageItem::SourceScale)] {
        let PomResolution::Declaration(declaration) = NameResolutions::one(&design, name)[0] else { panic!("`{name}` resolves to its declaration") };
        assert_eq!(design.language_items().item(declaration), Some(item), "{name}");
        assert_eq!(Stage::declared_by(&design, declaration), Some(Stage::Solve), "{name} reads the solve");
    }
}

#[test]
fn a_continuation_variable_of_a_model_shadows_the_core_one() {
    // §14 rule 1 (T109): `gmin` and `source_scale` are library items of `std::core::solve`; a model's own are no `E0457`
    let src = "fn gmin() -> f64 { 0.0 }\nmod inner { module source_scale() {} }\n";
    let design = PomSource::with_core(src);
    assert!(PreludeDesign::with_code(&design, "E0457").is_empty(), "{:?}", design.diagnostics());
}

#[test]
fn a_name_the_alternatives_of_a_body_let_bind_is_one_name() {
    // §1.6.8 with §8.2.11: each alternative binds the name, so it is defined once, by the declaration a read resolves to, that of the
    // last alternative; the pattern keeps both as they are written
    let design = PomSource::build("module M() { let ((a, _) | (_, a)) = (1, 2); let b = a; }");
    assert!(PreludeDesign::with_code(&design, "E0330").is_empty(), "{:?}", design.diagnostics());
    let module = design.module("M").expect("M");
    let written: Vec<_> = module.lets()[0].bindings().iter().map(|binding| binding.declaration().id()).collect();
    assert_eq!(written.len(), 2);
    assert_eq!(module.named("a").map(|binding| binding.declaration().id()), Some(written[1]));
    let PomResolution::Declaration(read) = NameResolutions::one(&design, "a")[0] else { panic!("`a` resolves to its declaration") };
    assert_eq!(read, written[1]);
    // a name twice in one alternative, whichever it is, and a name another item has stay `E0330`, reported once
    for items in ["let ((a, a) | (a, _)) = (1, 2);", "let ((a, _) | (a, a)) = (1, 2);", "let a = 3; let ((a, _) | (_, a)) = (1, 2);", "let ((a, _) | (_, a)) = (1, 2); signal a: f64;"] {
        let design = PomSource::build(&format!("module M() {{ {items} }}"));
        assert_eq!(PreludeDesign::with_code(&design, "E0330").len(), 1, "{items}: {:?}", design.diagnostics());
    }
}

#[test]
fn a_path_in_the_pattern_of_a_body_let_is_no_member() {
    // §1 rule 14: a plain identifier that names a unit struct, a unit variant or a constant is a path in a `let` of a module body too, so
    // the module has no such name; `x @ p` and a name of no such item bind
    let items = "struct U; enum E { A, B(u32) } use E::*; const ZERO: u32 = 0; fn g() {}\n";
    let design = PomSource::build(&format!("{items}module M() {{ let (U, A, ZERO, g, B, x) = (1, 2, 3, 4, 5, 6); let (U, A) = (1, 2); let r = (U, A, ZERO, g, x); }}"));
    assert!(design.diagnostics().is_empty(), "{:?}", design.diagnostics());
    let module = design.module("M").expect("M");
    for (name, item) in [("U", "U"), ("A", "E::A"), ("ZERO", "ZERO")] {
        assert!(module.named(name).is_none(), "{name} names the item");
        assert!(NameResolutions::resolutions(&design, name).iter().all(|path| path == &[NameResolutions::declaration(&design, item)]), "{name}");
    }
    for name in ["g", "x"] {
        let bound = module.named(name).expect("a name of the module").declaration().id();
        assert_eq!(NameResolutions::one(&design, name), [PomResolution::Declaration(bound)], "{name}");
    }
    assert!(module.named("B").is_some(), "a variant with fields is no path pattern");
    // a member of the module or a variable of the `for` around hides the item, so the pattern binds
    let hidden = PomSource::build(&format!("{items}module M() {{ signal U: f64; let (U, x) = (1, 2); }}"));
    assert_eq!(PreludeDesign::with_code(&hidden, "E0330").len(), 1, "{:?}", hidden.diagnostics());
    let variable = PomSource::build(&format!("{items}module M() {{ for U in 0..2 {{ let (U, x) = (1, 2); }} }}"));
    assert!(variable.module("M").expect("M").named("U").is_some());
}

#[test]
fn duplicate_member_name_is_e0330() {
    let src = "module M(a: Electrical, a: Electrical) { p: f64 = 1.0; signal p: f64; let q = 1; let q = 2; }\nmodule N() { x: f64; signal y: f64; signal z: f64; }\n";
    let design = PomSource::build(src);
    let found = PreludeDesign::with_code(&design, "E0330");
    assert_eq!(found.len(), 3, "{found:?}");
    assert_eq!(PomSource::codes(&design).iter().filter(|c| *c == "E0330").count(), 3);
    let first = |name: &str, nth: usize| src.match_indices(name).nth(nth).unwrap().0;
    // Second `a`, second `p`, second `q`; each with a label at the first.
    let expected = [(first("a:", 1), first("a:", 0)), (first("p:", 1), first("p:", 0)), (first("q =", 1), first("q =", 0))];
    for (d, (second, label)) in found.iter().zip(expected) {
        assert_eq!(d.diagnostic.span().start as usize, second, "{d:?}");
        assert_eq!(d.diagnostic.secondary.len(), 1, "{d:?}");
        assert_eq!(d.diagnostic.secondary[0].0.start as usize, label, "{d:?}");
    }
}

#[test]
fn use_and_qualified_paths_resolve() {
    let src = "\
mod a {
    pub fn f() {}
    pub const K: u32 = 1;
    pub struct S {}
    pub mod deep { pub fn g() {} pub fn h() {} }
}
mod b {
    use super::a::f;
    use crate::a::K as Kay;
    use super::a::{S, deep};
    pub use super::a::deep::*;
    use self::f as ff;
    use Kay as K2;
}
mod c {
    use super::b::h;
}
use a::deep::g;
";
    let design = PomSource::build(src);
    assert!(PreludeDesign::with_code(&design, "E0161").is_empty(), "{:?}", design.diagnostics());
    let root = PomResolution::Declaration(design.root().id());
    let ns_a = NameResolutions::declaration(&design, "a");
    // Simple, with `super`: every segment resolves to what it names.
    assert_eq!(NameResolutions::one(&design, "super::a::f"), [root, ns_a, NameResolutions::declaration(&design, "a::f")]);
    // Alias, with `crate`.
    assert_eq!(NameResolutions::one(&design, "crate::a::K"), [root, ns_a, NameResolutions::declaration(&design, "a::K")]);
    // Group leaves, and a glob's prefix names the namespace it imports.
    assert_eq!(NameResolutions::one(&design, "super::a::S"), [root, ns_a, NameResolutions::declaration(&design, "a::S")]);
    let deep = [root, ns_a, NameResolutions::declaration(&design, "a::deep")];
    assert_eq!(NameResolutions::resolutions(&design, "super::a::deep"), [deep, deep]);
    // `self::` reaches an import of the same namespace; an alias is a name like any other.
    assert_eq!(NameResolutions::one(&design, "self::f"), [NameResolutions::declaration(&design, "b"), NameResolutions::declaration(&design, "a::f")]);
    assert_eq!(NameResolutions::one(&design, "Kay"), [NameResolutions::declaration(&design, "a::K")]);
    // A `pub use` glob re-exports: `b::h` reaches `a::deep::h` from `c`.
    assert_eq!(NameResolutions::one(&design, "super::b::h"), [root, NameResolutions::declaration(&design, "b"), NameResolutions::declaration(&design, "a::deep::h")]);
    // A path relative to the namespace that writes it.
    assert_eq!(NameResolutions::one(&design, "a::deep::g"), [ns_a, NameResolutions::declaration(&design, "a::deep"), NameResolutions::declaration(&design, "a::deep::g")]);
}

#[test]
fn prelude_source_items_are_visible_everywhere() {
    let prelude = "pub enum Mode { A, B }\npub struct Shared {}\nstruct Hidden {}\npub const LIMIT: u32 = 3;\n";
    let src = "use Mode::A;\nmod m { use Shared; mod deep { fn f(x: Shared) -> u32 { let y: Mode = Mode::B; LIMIT } } }\nuse Hidden;\n";
    let design = StdLibraryBuilder::std_lib(Design::builder(), prelude).source("top.msl", src).build();
    // From the root and from a nested namespace, without any `use` of the prelude.
    let mode = PomResolution::Declaration(
        (0..design.declaration_count()).map(|i| piperine_language::pom::DeclarationId(i as u32)).find(|d| design.declaration_data(*d).name.as_ref().is_some_and(|n| n.text == "Mode")).unwrap(),
    );
    let a = NameResolutions::one(&design, "Mode::A");
    assert_eq!(a[0], mode);
    assert!(matches!(a[1], PomResolution::Declaration(_)));
    // Names read in a signature, a type and a body of a nested namespace, with no `use`.
    let shared = PomResolution::Declaration((0..design.declaration_count()).map(|i| piperine_language::pom::DeclarationId(i as u32)).find(|d| design.declaration_data(*d).name.as_ref().is_some_and(|n| n.text == "Shared")).unwrap());
    assert_eq!(NameResolutions::resolutions(&design, "Shared"), [[shared], [shared]], "the `use` in `m` and the parameter type in `deep`");
    let limit = &NameResolutions::resolutions(&design, "LIMIT")[0];
    assert_eq!(limit.len(), 1);
    let PomResolution::Declaration(limit) = limit[0] else { panic!("LIMIT resolves") };
    assert_eq!(design.declaration_data(limit).kind.label(), "Const");
    assert_eq!(design.declaration_data(limit).file, design.files().iter().find(|f| f.name() == "prelude.msl").unwrap().id(), "the prelude's const, not a guess");
    assert_eq!(NameResolutions::resolutions(&design, "Mode"), [[mode]], "the type annotation");
    assert_eq!(NameResolutions::resolutions(&design, "Mode::B")[0][0], mode);
    // Only the `pub` items are visible: `Hidden` is not found.
    assert_eq!(NameResolutions::one(&design, "Hidden"), [PomResolution::Unresolved]);
    let missing = PreludeDesign::with_code(&design, "E0161");
    assert_eq!(missing.len(), 1, "{missing:?}");
    assert_eq!(PreludeDesign::primary_text(&design, missing[0]), "Hidden");
    // The same through the embedded library: its natures are there for the asking.
    let design = Design::builder().source("top.msl", "use Electrical;\nuse Bit;\n").build();
    // (Whether the library builds clean by itself is `embedded_std_builds_clean`'s question.)
    let root_file = design.root().file().id();
    assert!(design.diagnostics().iter().all(|d| d.file != root_file), "{:?}", design.diagnostics());
    for r in NameResolutions::resolutions(&design, "Electrical") {
        let PomResolution::Declaration(electrical) = r[0] else { panic!("Electrical resolves") };
        assert!(design.declaration_data(electrical).file != design.root().file().id());
    }
    assert!(design.root().file().id() == piperine_language::pom::FileId(0));
    assert!(design.files().last().unwrap().owning_crate().is_std());
}

#[test]
fn private_item_links_and_reports_e0161() {
    let src = "\
mod a {
    fn secret() {}
    pub fn open() {}
    mod inner { use super::secret; }
    use self::secret as s;
}
use a::secret;
use a::open;
use a::nothing;
";
    let design = PomSource::build(src);
    let errors = PreludeDesign::with_code(&design, "E0161");
    assert_eq!(errors.len(), 2, "{errors:?}");
    // The private item is linked, and one error says so at the import path.
    assert_eq!(NameResolutions::one(&design, "a::secret"), [NameResolutions::declaration(&design, "a"), NameResolutions::declaration(&design, "a::secret")]);
    assert!(errors[0].diagnostic.message.contains("private"), "{:?}", errors[0]);
    assert_eq!(PreludeDesign::primary_text(&design, errors[0]), "a::secret");
    // Absent is another error: nothing to link.
    assert_eq!(NameResolutions::one(&design, "a::nothing"), [NameResolutions::declaration(&design, "a"), PomResolution::Unresolved]);
    assert!(!errors[1].diagnostic.message.contains("private"), "{:?}", errors[1]);
    assert_eq!(PreludeDesign::primary_text(&design, errors[1]), "a::nothing");
    // The public one and the accesses from inside the declaring namespace are clean.
    assert_eq!(NameResolutions::one(&design, "a::open"), [NameResolutions::declaration(&design, "a"), NameResolutions::declaration(&design, "a::open")]);
    assert_eq!(NameResolutions::one(&design, "super::secret"), [NameResolutions::declaration(&design, "a"), NameResolutions::declaration(&design, "a::secret")]);
    assert_eq!(NameResolutions::one(&design, "self::secret"), [NameResolutions::declaration(&design, "a"), NameResolutions::declaration(&design, "a::secret")]);
}

#[test]
fn local_item_wins_over_glob() {
    let src = "\
mod a { pub fn dup() {} pub fn only() {} }
fn dup() {}
use a::*;
mod c { use super::dup as x; use super::only as y; }
";
    let design = PomSource::build(src);
    assert!(PreludeDesign::with_code(&design, "E0161").is_empty(), "{:?}", design.diagnostics());
    // The local `dup` is found, not the glob's; the glob still supplies what is not local.
    let root = PomResolution::Declaration(design.root().id());
    assert_eq!(NameResolutions::one(&design, "super::dup"), [root, NameResolutions::declaration(&design, "dup")]);
    assert_eq!(NameResolutions::one(&design, "super::only"), [root, NameResolutions::declaration(&design, "a::only")]);
}

#[test]
fn type_paths_resolve_to_declarations() {
    let src = "\
nature Volt; impl Potential<Voltage> for Volt {}
struct Pair { a: u8 }
enum Mode { A, B }
trait Tr {}
module Sub() {}
module M<N: Tr, const W: u32>(p: Volt, m: Mode, b: Pair, g: N) {
    signal s: [Sub; 2];
}
fn f<T: Tr>(x: T, t: Sub, w: Pair) -> Mode { x }
struct Holder<U: Tr = Pair> { u: U, e: Mode }
";
    let design = PomSource::with_core(src);
    assert!(PreludeDesign::with_code(&design, "E0161").is_empty(), "{:?}", design.diagnostics());
    let at = |path: &str, nth: usize| -> PomResolution { NameResolutions::resolutions(&design, path).remove(nth)[0] };
    assert_eq!(at("Volt", 0), NameResolutions::declaration(&design, "Volt"));
    assert_eq!(at("Mode", 0), NameResolutions::declaration(&design, "Mode"));
    assert_eq!(at("Pair", 0), NameResolutions::declaration(&design, "Pair"));
    // A trait as a bound, in a generic parameter list and a default.
    assert_eq!(NameResolutions::resolutions(&design, "Tr").len(), 3);
    assert!(NameResolutions::resolutions(&design, "Tr").iter().all(|r| r[0] == NameResolutions::declaration(&design, "Tr")));
    // A module is a type (section 3.4.5), also inside an array type.
    assert_eq!(NameResolutions::resolutions(&design, "Sub").len(), 2);
    assert!(NameResolutions::resolutions(&design, "Sub").iter().all(|r| r[0] == NameResolutions::declaration(&design, "Sub")));
    // A generic parameter resolves to its parameter declaration, not to an item.
    let n = design.module("M").unwrap().declaration().children().into_iter().find(|c| c.name() == Some("N")).unwrap();
    assert_eq!(NameResolutions::resolutions(&design, "N"), [[PomResolution::Declaration(n.id())]]);
    let t = design.find("f").unwrap().children().into_iter().find(|c| c.name() == Some("T")).unwrap();
    assert_eq!(NameResolutions::resolutions(&design, "T"), [[PomResolution::Declaration(t.id())]]);
    let u = design.find("Holder").unwrap().children().into_iter().find(|c| c.name() == Some("U")).unwrap();
    assert_eq!(NameResolutions::resolutions(&design, "U"), [[PomResolution::Declaration(u.id())]]);
    // Outside the declaration its generics are not names.
    let outside = PomSource::build("fn g<T>(x: T) {}\nfn h(y: T) {}");
    let errors = PreludeDesign::with_code(&outside, "E0161");
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(PreludeDesign::primary_text(&outside, errors[0]), "T");
}

#[test]
fn primitive_names_resolve_to_declarations_of_std_core() {
    let src = "fn f(a: f64, b: u8, d: [u128; 4]) {}\ntrait Tr<T: Nature> {}\n";
    let design = PomSource::build(src);
    assert!(PreludeDesign::with_code(&design, "E0161").is_empty(), "{:?}", design.diagnostics());
    let family = |item: LanguageItem| design.language_items().declaration(item).unwrap_or_else(|| panic!("`{}` is declared", item.path()));
    let wanted = [
        ("f64", PomResolution::PreludeFamily { declaration: family(LanguageItem::FloatFamily), width: 64 }),
        ("u8", PomResolution::PreludeFamily { declaration: family(LanguageItem::UnsignedFamily), width: 8 }),
        ("u128", PomResolution::PreludeFamily { declaration: family(LanguageItem::UnsignedFamily), width: 128 }),
        ("Nature", PomResolution::Declaration(family(LanguageItem::NatureBound))),
    ];
    for (name, resolution) in wanted {
        let all = NameResolutions::resolutions(&design, name);
        assert!(!all.is_empty(), "`{name}` is written");
        for r in all {
            assert_eq!(r[0], resolution, "{name}");
        }
    }
    // A declaration shadows the prelude; so does an import.
    // Core primitives are names of expressions too.
    let exprs = PomSource::with_core("fn g() -> f64 { noise(temperature()) }");
    assert!(PreludeDesign::with_code(&exprs, "E0161").is_empty(), "{:?}", exprs.diagnostics());
    // a core module is declared in `std::core::structure` (T107): the name resolves to its declaration
    let PomResolution::Declaration(noise) = NameResolutions::one(&exprs, "noise")[0] else { panic!("`noise` resolves to its declaration") };
    assert_eq!(exprs.language_items().item(noise), Some(LanguageItem::Noise));
    // a core function is declared in `std::core`: the name resolves to its declaration through the prelude
    let PomResolution::Declaration(temperature) = NameResolutions::one(&exprs, "temperature")[0] else { panic!("`temperature` resolves to its declaration") };
    assert_eq!(exprs.language_items().item(temperature), Some(LanguageItem::Temperature));
    let shadow = PomSource::build("struct Option {}\nmod m { pub struct f64 {} }\nuse m::f64;\nfn g(a: Option, b: f64) {}");
    assert!(PreludeDesign::with_code(&shadow, "E0161").is_empty(), "{:?}", shadow.diagnostics());
    assert_eq!(NameResolutions::one(&shadow, "Option"), [NameResolutions::declaration(&shadow, "Option")]);
    let imported = NameResolutions::resolutions(&shadow, "f64");
    assert_eq!(imported.last().unwrap(), &[NameResolutions::declaration(&shadow, "m::f64")]);
}

#[test]
fn self_type_resolves() {
    let src = "\
struct S { a: u8 }
trait Tr { fn make() -> Self; }
impl S { fn dup(self) -> Self { self } }
impl Tr for S { fn make() -> Self { S { a: 1 } } }
";
    let design = PomSource::build(src);
    assert!(PreludeDesign::with_code(&design, "E0161").is_empty(), "{:?}", design.diagnostics());
    // In arena order: the trait's `Self`, then the inherent impl's, then the trait impl's.
    let selfs = NameResolutions::resolutions(&design, "Self");
    assert_eq!(selfs.len(), 3);
    assert_eq!(selfs[0], [NameResolutions::declaration(&design, "Tr")]);
    assert_eq!(selfs[1], [NameResolutions::declaration(&design, "S")]);
    assert_eq!(selfs[2], [NameResolutions::declaration(&design, "S")]);
    // The impl's own header: the trait and the self type.
    assert_eq!(NameResolutions::resolutions(&design, "Tr").len(), 1);
    assert_eq!(NameResolutions::resolutions(&design, "Tr")[0], [NameResolutions::declaration(&design, "Tr")]);
    // `Self` outside an impl or a trait names nothing.
    let stray = PomSource::build("fn f() -> Self {}");
    assert_eq!(PreludeDesign::with_code(&stray, "E0161").len(), 1);
}

#[test]
fn shadowed_local_resolves_to_previous_binding() {
    let design = PomSource::build("fn f() -> u32 { let x = 1; let x = x + 1; x }");
    assert!(PreludeDesign::with_code(&design, "E0161").is_empty(), "{:?}", design.diagnostics());
    let bindings: Vec<_> = design.find("f").unwrap().children().into_iter().filter(|c| c.name() == Some("x")).map(|c| c.id()).collect();
    assert_eq!(bindings.len(), 2);
    // In source order: the right-hand `x` is the first local, the tail `x` the second.
    assert_eq!(NameResolutions::resolutions(&design, "x"), [[PomResolution::Declaration(bindings[0])], [PomResolution::Declaration(bindings[1])]]);
}

#[test]
fn binders_scope_their_names() {
    let src = "\
fn f(p: u32, opt: Option<u32>) -> u32 {
    let g = |c| c + 1;
    let m = match opt { Some(a) => a, None => 0 };
    for i in 0..p { i; }
    if let Some(q) = opt { q; }
    while let Some(w) = opt { w; }
    c; a; i; q; w;
    p
}
";
    let design = PomSource::with_traits(src);
    // Each binder's name resolves inside its scope and not after it.
    for name in ["c", "a", "i", "q", "w"] {
        assert_eq!(NameResolutions::resolutions(&design, name), [[NameResolutions::local(&design, "f", name)], [PomResolution::Unresolved]], "`{name}`");
    }
    let outside = PreludeDesign::with_code(&design, "E0161");
    let texts: Vec<_> = outside.iter().map(|d| PreludeDesign::primary_text(&design, d)).collect();
    assert_eq!(texts, ["c", "a", "i", "q", "w"]);
    // Function parameters are names of the whole body, and of nothing outside it.
    assert!(NameResolutions::resolutions(&design, "p").iter().all(|r| r[0] == NameResolutions::local(&design, "f", "p")));
    assert!(NameResolutions::resolutions(&design, "opt").iter().all(|r| r[0] == NameResolutions::local(&design, "f", "opt")));
    // `Some(a)` names the variant `std/option.msl` declares (T111, S6).
    let some = design.language_items().declaration(LanguageItem::OptionSome).expect("`Some` is declared");
    assert!(NameResolutions::resolutions(&design, "Some").iter().all(|r| r[0] == PomResolution::Declaration(some)));
    // Items of a function body are names of that body; an inner item sees no local of the outer one.
    let nested = PomSource::build("fn outer() { let x = 1; fn inner() -> u32 { x } inner(); helper(); fn helper() {} }");
    let errors = PreludeDesign::with_code(&nested, "E0161");
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(PreludeDesign::primary_text(&nested, errors[0]), "x");
}

#[test]
fn unresolved_path_is_one_e0161() {
    let src = "fn f() -> u32 { missing + 1 }\nstruct S { a: Nope }\nconst K: u32 = gone::far;\n";
    let design = PomSource::build(src);
    // The build completed: the declarations are all there.
    assert!(design.find("f").is_some() && design.find("S").is_some() && design.find("K").is_some());
    let errors = PreludeDesign::with_code(&design, "E0161");
    let texts: Vec<_> = errors.iter().map(|d| PreludeDesign::primary_text(&design, d)).collect();
    assert_eq!(texts, ["missing", "Nope", "gone::far"]);
    assert_eq!(NameResolutions::one(&design, "missing"), [PomResolution::Unresolved]);
    assert_eq!(NameResolutions::one(&design, "gone::far"), [PomResolution::Unresolved, PomResolution::Unresolved]);
    // The same path read twice is two paths, so two errors.
    let twice = PomSource::build("fn g() { nope; nope; }");
    assert_eq!(PreludeDesign::with_code(&twice, "E0161").len(), 2);
}

#[test]
fn diagnostics_are_ordered() {
    let src = "\
fn a() { first_missing; }
module M() { x: f64; x: f64; }
use nowhere::x;
fn gnd() {}
mod nofile;
";
    let prelude = "pub fn pf() { prelude_missing; }\n";
    let design = StdLibraryBuilder::std_lib(Design::builder(), prelude).source("top.msl", src).build();
    let found: Vec<(u32, usize, String)> = design.diagnostics().iter().map(|d| (d.file.0, d.diagnostic.span().start, d.diagnostic.code.to_string())).collect();
    let mut sorted = found.clone();
    sorted.sort();
    assert_eq!(found, sorted, "ordered by file, then offset, then code");
    // Nothing is lost by the ordering: the root's errors, then the library's, one of each code.
    let codes: Vec<&str> = found.iter().map(|(_, _, c)| c.as_str()).collect();
    assert_eq!(codes, ["E0161", "E0330", "E0161", "E0903", "E0161", "E0161"]);
    assert!(found[..5].iter().all(|(f, _, _)| *f == 0));
    assert!(found[5].0 > 0, "the library's file is numbered after the project's");
}

#[test]
fn block_reads_resolve_to_module_members() {
    let src = "\
module M<G: u32>() {
    pin: f64;
    rp: f64 = 1.0;
    signal sg: f64;
    let lt = 2.0;
    for k in 0..2 { signal gs: f64; }
}
analog<G> for M<G> {
    pin; rp; sg; lt; gs; G;
}
";
    let design = PomSource::build(src);
    assert!(PreludeDesign::with_code(&design, "E0161").is_empty(), "{:?}", design.diagnostics());
    let m = design.module("M").unwrap();
    let child = |name: &str| {
        let found = m.declaration().children().into_iter().find(|c| c.name() == Some(name)).or_else(|| {
            let generation = m.declaration().children().into_iter().find(|c| c.kind().label() == "Generation")?;
            generation.children().into_iter().find(|c| c.name() == Some(name))
        });
        PomResolution::Declaration(found.unwrap_or_else(|| panic!("member `{name}`")).id())
    };
    // The block reads a port, a param, a signal, a body `let`, a signal in a generation and a generic.
    for (read, declared) in [("pin", "pin"), ("rp", "rp"), ("sg", "sg"), ("gs", "gs")] {
        assert_eq!(NameResolutions::resolutions(&design, read), [[child(declared)]], "`{read}`");
    }
    // `G` is written twice: in the target `M<G>` and in the body.
    assert_eq!(NameResolutions::resolutions(&design, "G"), [[child("G")], [child("G")]]);
    assert_eq!(NameResolutions::resolutions(&design, "lt").len(), 1);
    let PomResolution::Declaration(lt) = NameResolutions::resolutions(&design, "lt")[0][0] else { panic!("`lt` resolves") };
    assert_eq!(design.declaration_data(lt).kind.label(), "Binding");
    // The `G` of `analog<G> for M<G>` is the module's generic by position.
    let g = child("G");
    let target = design.root().children().into_iter().find_map(|c| c.as_behavior()).unwrap().target();
    let piperine_language::pom::GenericArgumentsNode::Angle { arguments: args, .. } = target.segments()[0].arguments.as_ref().unwrap() else { panic!("angle args") };
    let piperine_language::pom::GenericArgumentNode::Type(arg) = &args[0] else { panic!("a type argument") };
    let piperine_language::pom::BodyTypeKind::Path(arg_path) = &design.value_type(*arg).kind() else { panic!("a path") };
    assert_eq!(design.path(*arg_path).segments()[0].resolution, g);
    // Names of one module are no names of another.
    let other = PomSource::build("module A() { signal a: f64; }\nmodule B() { signal b: f64; }\nanalog for B { a; }");
    let errors = PreludeDesign::with_code(&other, "E0161");
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(PreludeDesign::primary_text(&other, errors[0]), "a");
}

#[test]
fn body_names_are_order_independent() {
    let src = "\
module M() {
    pin: f64;
    let a = b + 1.0;
    let b = 2.0;
    early: f64 = late;
    late: f64 = pin;
    signal s: f64 = later_sig;
    signal later_sig: f64;
    for k in 0..2 { signal g: f64 = tail; }
    tail: f64 = 1.0;
}
";
    let design = PomSource::build(src);
    assert!(PreludeDesign::with_code(&design, "E0161").is_empty(), "{:?}", design.diagnostics());
    let m = design.module("M").unwrap();
    let named = |name: &str| m.declaration().children().into_iter().find(|c| c.name() == Some(name)).map(|c| PomResolution::Declaration(c.id())).unwrap();
    // Read before the declaration: the parameter, the signal and the let binding.
    assert_eq!(NameResolutions::resolutions(&design, "late"), [[named("late")]]);
    assert_eq!(NameResolutions::resolutions(&design, "later_sig"), [[named("later_sig")]]);
    assert_eq!(NameResolutions::resolutions(&design, "tail"), [[named("tail")]]);
    let let_b = design.declaration_data(m.declaration().children().into_iter().find(|c| c.kind().label() == "Let" && c.children().iter().any(|x| x.name() == Some("b"))).unwrap().id()).children[0];
    assert_eq!(NameResolutions::resolutions(&design, "b"), [[PomResolution::Declaration(let_b)]]);
    assert_eq!(NameResolutions::resolutions(&design, "pin"), [[named("pin")]]);
    // A generation's loop variable is a name of the generation only.
    let loopvar = PomSource::build("module L() { for k in 0..2 { signal g: f64 = k; } early: f64 = k; }");
    let errors = PreludeDesign::with_code(&loopvar, "E0161");
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(PreludeDesign::primary_text(&loopvar, errors[0]), "k");
}

#[test]
fn associated_paths_resolve_to_variant_const_fn() {
    let src = "\
enum Mode { A, B(u8) }
trait Tr { const X: u32; fn run() -> u32; }
struct S {}
impl S { const K: u32 = 1; fn make() -> u32 { Self::K } }
impl Tr for S { const X: u32 = 3; fn run() -> u32 { 4 } }
impl Mode { fn first() -> Mode { Mode::A } }
fn f() -> u32 { Mode::B(1); S::K + S::make() + S::X + Tr::run() }
";
    let design = PomSource::build(src);
    assert!(PreludeDesign::with_code(&design, "E0161").is_empty(), "{:?}", design.diagnostics());
    let inner = |outer: &str, name: &str| -> PomResolution {
        let owner = design.find(outer).unwrap_or_else(|| panic!("`{outer}`"));
        let impls: Vec<_> = (0..design.declaration_count())
            .map(|i| piperine_language::pom::DeclarationId(i as u32))
            .filter(|d| design.declaration_data(*d).kind.label() == "Impl" || *d == owner.id())
            .collect();
        let found = impls.iter().flat_map(|i| design.declaration_data(*i).children.clone()).find(|c| design.declaration_data(*c).name.as_ref().is_some_and(|n| n.text == name) && !matches!(design.declaration_data(*c).kind.label(), "Binding"));
        PomResolution::Declaration(found.unwrap_or_else(|| panic!("`{name}` in an impl of `{outer}`")))
    };
    // A variant of an enum, with the enum as the first segment.
    let mode = NameResolutions::declaration(&design, "Mode");
    let variant = |n: &str| PomResolution::Declaration(design.declaration_data(design.find("Mode").unwrap().id()).children.iter().copied().find(|c| design.declaration_data(*c).name.as_ref().is_some_and(|x| x.text == n)).unwrap());
    assert_eq!(NameResolutions::resolutions(&design, "Mode::A"), [[mode, variant("A")]]);
    assert_eq!(NameResolutions::resolutions(&design, "Mode::B"), [[mode, variant("B")]]);
    // An associated const or fn of an impl of the type, inherent or of a trait.
    let s = NameResolutions::declaration(&design, "S");
    assert_eq!(NameResolutions::resolutions(&design, "S::K"), [[s, inner("S", "K")]]);
    assert_eq!(NameResolutions::resolutions(&design, "S::make"), [[s, inner("S", "make")]]);
    // The const of `impl Tr for S`, not the trait's declaration.
    assert_eq!(NameResolutions::resolutions(&design, "S::X"), [[s, inner("S", "X")]]);
    assert_ne!(inner("S", "X"), inner("Tr", "X"));
    // `Self::K` in an impl: Self is the struct, K its const.
    assert_eq!(NameResolutions::resolutions(&design, "Self::K"), [[s, inner("S", "K")]]);
    // `Trait::item` names the trait's own item.
    let tr = design.find("Tr").unwrap();
    let trait_run = tr.children().into_iter().find(|c| c.name() == Some("run")).unwrap();
    assert_eq!(NameResolutions::resolutions(&design, "Tr::run"), [[NameResolutions::declaration(&design, "Tr"), PomResolution::Declaration(trait_run.id())]]);
    // An item the type does not have is one error at the whole path.
    let missing = PomSource::build("struct S {}\nenum E { A }\nfn f() { S::nope; E::B; }");
    let errors = PreludeDesign::with_code(&missing, "E0161");
    let at: Vec<_> = errors.iter().map(|d| PreludeDesign::primary_text(&missing, d)).collect();
    assert_eq!(at, ["S::nope", "E::B"]);
    assert_eq!(NameResolutions::one(&missing, "S::nope"), [NameResolutions::declaration(&missing, "S"), PomResolution::Unresolved]);
}

#[test]
fn embedded_std_builds_clean() {
    // The embedded library beside an empty root: no diagnostics, a sound design.
    let design = Design::builder().source("top.msl", "").build();
    assert!(design.diagnostics().is_empty(), "{:?}", design.diagnostics());
    assert!(design.check().is_empty());
    // It declares what the spec says the prelude does.
    let std = design.std_crate();
    for name in ["carriers::Bit", "carriers::Electrical", "carriers::Thermal", "carriers::VSignal"] {
        assert!(std.find(name).and_then(|d| d.as_nature()).is_some(), "nature `{name}`");
    }
    for name in ["analog::idt", "analog::above", "analog::transition"] {
        assert!(std.find(name).and_then(|d| d.as_module()).is_some(), "module `{name}`");
    }
    // The module `idt` is named by its own block, and `transition` has its digital block.
    assert_eq!(std.find("analog::idt").unwrap().as_module().unwrap().behaviors().len(), 1);
    assert_eq!(std.find("analog::transition").unwrap().as_module().unwrap().digital_blocks().len(), 1);
}

/// A `use` in a block is an item of that block, visible
/// in the whole block (Rust scoping), and an unresolvable one is one E0161.
#[test]
fn use_in_a_block_resolves_with_block_scope() {
    let src = "\
mod a { pub fn x() {} pub const K: u32 = 1; pub mod deep { pub fn g() {} } pub enum E { P } }
fn f() { early(); use a::x as early; use a::K as Kay; use a::deep::*; use a::E::*; Kay; g(); P; }
fn k() { { use a::x as y; } y(); }
fn h() { use a::nothing; }
";
    let design = PomSource::build(src);
    let (ns_a, x) = (NameResolutions::declaration(&design, "a"), NameResolutions::declaration(&design, "a::x"));
    // Used before the `use` item in the same block: the item is block-wide.
    assert_eq!(NameResolutions::one(&design, "early"), [x]);
    assert_eq!(NameResolutions::resolutions(&design, "a::x"), [[ns_a, x], [ns_a, x]]);
    assert_eq!(NameResolutions::one(&design, "Kay"), [NameResolutions::declaration(&design, "a::K")]);
    assert_eq!(NameResolutions::one(&design, "g"), [NameResolutions::declaration(&design, "a::deep::g")]);
    let e = design.declaration_data(design.find("a::E").unwrap().id()).children[0];
    assert_eq!(NameResolutions::one(&design, "P"), [PomResolution::Declaration(e)]);
    // The name does not leave the block that imports it.
    assert_eq!(NameResolutions::one(&design, "y"), [PomResolution::Unresolved]);
    assert_eq!(NameResolutions::one(&design, "a::nothing"), [ns_a, PomResolution::Unresolved]);
    let errors = PreludeDesign::with_code(&design, "E0161");
    let at: Vec<&str> = errors.iter().map(|d| PreludeDesign::primary_text(&design, d)).collect();
    assert_eq!(at, ["y", "a::nothing"], "{errors:?}");
}

#[test]
fn raw_identifier_names_drop_the_prefix() {
    // POL-10 AC 4: `signal r#out: Bit;` is named `out`; the read `r#out`
    // resolves to it; `r#out` and `out`-less lookups agree; to_ast restores
    // the prefix.
    let src = "nature Bit; impl Discrete<bool> for Bit {}\nmodule M() {\n    signal r#out: Bit;\n    let x = r#out;\n}\n";
    let design = PomSource::with_core(src);
    assert!(PreludeDesign::with_code(&design, "E0161").is_empty(), "{:?}", PomSource::codes(&design));
    let m = design.module("M").expect("module M");
    let sig = m.signal("out").expect("the signal is named `out`");
    assert_eq!(sig.name(), Some("out"));
    let read = NameResolutions::one(&design, "out");
    assert!(matches!(read[0], PomResolution::Declaration(d) if d == sig.declaration().id()), "{read:?}");
    let parsed = piperine_language::msl::parser::SourceParser::parse(src).file;
    assert_eq!(design.files()[0].to_ast(), parsed);
    assert_eq!(format!("{:?}", design.files()[0].to_ast()), format!("{parsed:?}"));
}

#[test]
fn module_with_a_bad_port_still_resolves() {
    // POL-16 AC 4: the module with a parse error in one port is still found,
    // a placement of it is an instance, and neither E0161 nor E0401 appears.
    let src = "\
module M(in a: ) { b: bool; signal s: bool; }
module Top() {
    signal x: bool;
    signal y: bool;
    let m = M(x);
}
";
    let design = PomSource::build(src);
    let module = design.module("M").expect("`M` is in the design");
    assert_eq!(module.name(), Some("M"));
    let top = design.module("Top").unwrap();
    let instances = top.instances();
    assert_eq!(instances.len(), 1, "{:?}", design.diagnostics());
    assert_eq!(instances[0].module(), Some(module));
    assert!(PreludeDesign::with_code(&design, "E0161").is_empty(), "{:?}", design.diagnostics());
    assert!(PreludeDesign::with_code(&design, "E0401").is_empty(), "{:?}", design.diagnostics());
}

#[test]
fn str_is_a_builtin_type() {
    let design = PomSource::build("const S: str = \"x\";\n");
    assert!(design.diagnostics().is_empty(), "{:?}", design.diagnostics());
    assert_eq!(LibraryCatalogue::primitives(&design, "str"), [Some(PrimitiveType::Str)]);
}

#[test]
fn gnd_is_a_builtin_node() {
    let src = "\
module M() { p: f64; let a = gnd; }
analog for M { let b = gnd; }
digital for M { on at(1.0) { let c = gnd; } }
";
    let design = PomSource::with_core(src);
    assert!(design.diagnostics().is_empty(), "{:?}", design.diagnostics());
    let resolutions: Vec<Vec<PomResolution>> = NameResolutions::resolutions(&design, "gnd");
    assert_eq!(resolutions, vec![vec![PomResolution::Ground]; 3]);
}

#[test]
fn multiplicity_and_dtemp_are_ordinary_names() {
    // GN-25 AC 3 (generics phase D, replaces the three implicit-param tests): `m` and `dtemp` are no built-in rows; a
    // module's own param named `m` resolves to its declaration, and the bare name with no declaration is `E0161`, in a
    // module as anywhere else
    let declared = PomSource::build("module M() { m: f64; let a = m; }\n");
    assert!(declared.diagnostics().is_empty(), "{:?}", declared.diagnostics());
    assert!(matches!(NameResolutions::one(&declared, "m")[0], PomResolution::Declaration(_)), "{:?}", NameResolutions::one(&declared, "m"));
    let design = PomSource::build("module N() { let b = dtemp; let c = m; }\n");
    let found = PreludeDesign::with_code(&design, "E0161");
    let at: Vec<&str> = found.iter().map(|d| PreludeDesign::primary_text(&design, d)).collect();
    assert_eq!(at, ["dtemp", "m"], "{:?}", design.diagnostics());
    assert_eq!(NameResolutions::one(&design, "dtemp"), [PomResolution::Unresolved]);
}

#[test]
fn core_names_cannot_be_redeclared() {
    // §14 rule 1 (S16): `gnd` is a keyword, so no item takes it; `Nature` and `str` are declarations of `std::core` and
    // shadow like any prelude name.
    let design = PomSource::build("trait Nature {}\nstruct str {}\n");
    assert!(design.diagnostics().is_empty(), "{:?}", design.diagnostics());
    let design = PomSource::build("fn gnd() {}\n");
    let found = PreludeDesign::with_code(&design, "E0903");
    let at: Vec<&str> = found.iter().map(|d| PreludeDesign::primary_text(&design, d)).collect();
    assert_eq!(at, ["gnd"], "{:?}", design.diagnostics());
}

#[test]
fn name05_ac2_item_any_kind_port_signal_let_param() {
    // NAME-05 AC 2, §6 rule 1: `gnd` is a keyword, so an item of any kind, a port, a signal, a `let`, a function or
    // closure parameter, a loop variable, a pattern binding, an import's local name and a generic parameter named `gnd`
    // are `E0903` at the word; `r#gnd` is the name
    let forms = [
        "const gnd: f64 = 1.0;",
        "struct gnd {}",
        "enum gnd {}",
        "use a::b as gnd;",
        "fn f<const gnd: usize>() {}",
        "module G<const gnd: usize>() {}",
        "fn f<gnd>() {}",
        "trait gnd {}",
        "mod gnd;",
        "fn gnd() {}",
        "fn f(gnd: f64) {}",
        "module gnd(p: f64) {}",
        "module M(gnd: f64) {}",
        "module M() { signal gnd: Bit = false; }",
        "fn f() { let gnd = 1.0; }",
        "fn f() { for gnd in 0..3 {} }",
        "fn f() { let g = |gnd: f64| 1.0; }",
        "fn f() { match 1 { gnd => {} } }",
        "struct Fields { gnd: f64 }",
        "enum Variants { gnd }",
    ];
    for src in forms {
        let design = PomSource::build(src);
        let found = PreludeDesign::with_code(&design, "E0903");
        let at: Vec<&str> = found.iter().map(|d| PreludeDesign::primary_text(&design, d)).collect();
        assert_eq!(at, ["gnd"], "{src}: {:?}", design.diagnostics());
    }
    let raw = PomSource::build("struct Fields { r#gnd: f64 }\nenum Variants { r#gnd }\nfn f(r#gnd: f64) -> f64 { r#gnd }\n");
    assert!(raw.diagnostics().is_empty(), "{:?}", raw.diagnostics());
    let read = NameResolutions::one(&raw, "gnd");
    assert!(matches!(read.last(), Some(PomResolution::Declaration(_))), "`r#gnd` is a name, not the reference node: {read:?}");
}

#[test]
fn name05_import_or_glob_never_shadows_the_reference_node() {
    // §6 rule 1: a glob over an enum with a variant `r#gnd` brings the variant in under its name, and a bare `gnd` stays
    // the reference node
    for source in ["enum E { r#gnd, b }\nuse E::*;\nfn r() { let x = gnd; }\n", "enum E { r#gnd, b }\nfn r() { use E::*; let x = gnd; }\n"] {
        let built = PomSource::build(source);
        assert!(built.diagnostics().is_empty(), "{source}: {:?}", built.diagnostics());
        let read = NameResolutions::one(&built, "gnd");
        assert!(matches!(read.last(), Some(PomResolution::Ground)), "{source}: {read:?}");
    }
}

#[test]
fn embedded_std_declares_no_core_name() {
    let design = Design::builder().source("top.msl", "").build();
    for namespace in design.std_crate().root().submodules() {
        for item in namespace.items() {
            if let Some(name) = item.name() {
                assert!(!["gnd", "m", "dtemp"].contains(&name), "std declares `{name}`");
            }
        }
    }
    assert!(design.diagnostics().is_empty(), "{:?}", design.diagnostics());
}

// ---- the catalogue of Appendix H (POL-02) ------------------------------------------------------

/// The operator traits of Appendix H.10, declared in `std/traits.msl`: their table's first cell is prose, not the trait's name.
const OPERATOR_TRAITS: [&str; 6] = ["BitAnd", "BitOr", "BitXor", "Not", "Shl", "Shr"];

#[test]
fn catalogue_traits_and_types_resolve() {
    let mut traits = LibraryCatalogue::appendix_methods_names("## H.8");
    // `InstanceMultiplicity` is a trait of `std::core`, resolved over the whole core
    traits.retain(|name| name != LibraryCatalogue::CORE_TRAIT);
    let over_core = PomSource::with_core(&format!("fn t<T: {}>(a: T) {{}}\n", LibraryCatalogue::CORE_TRAIT));
    let declared = over_core.std_crate().find(&format!("core::{}", LibraryCatalogue::CORE_TRAIT)).expect("the trait is declared in `std::core`").id();
    assert_eq!(NameResolutions::resolutions(&over_core, LibraryCatalogue::CORE_TRAIT).last().map(|segments| segments.to_vec()), Some(vec![PomResolution::Declaration(declared)]));
    let types = LibraryCatalogue::appendix_methods_names("## H.9");
    assert!(traits.len() >= 7 && types.len() >= 6, "{traits:?} {types:?}");
    // A derive name resolves like a bound: to the trait it names, a library trait of `std/traits.msl` or the model's own (D2).
    let derived = PomSource::with_traits("#[derive(Default)]\nstruct S { a: f64 }\n#[derive(PartialOrd, Debug, Hash, PartialEq, Repr)]\nstruct U;\ntrait Mine {}\n#[derive(Mine)]\nstruct V;\n");
    assert!(derived.diagnostics().is_empty(), "{:?}", derived.diagnostics());
    for (item, want) in [("S", vec!["Default"]), ("U", vec!["PartialOrd", "Debug", "Hash", "PartialEq", "Repr"]), ("V", vec!["Mine"])] {
        let decl = derived.find(item).unwrap();
        let attr = decl.attribute("derive").unwrap();
        let got: Vec<_> = attr.paths().iter().map(|p| (p.segments()[0].name.text.clone(), p.segments()[0].resolution)).collect();
        assert_eq!(got.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>(), want);
        for (name, res) in got {
            let wanted = if name == "Mine" { derived.find("Mine") } else { derived.std_crate().find(&format!("traits::{name}")) };
            assert_eq!(res, PomResolution::Declaration(wanted.unwrap().id()), "{name}");
        }
    }
    // Anything else is E0161 at the name: an unknown word, a type, a value.
    for name in ["Bogus", "Iterator", "Option", "PI"] {
        let src = format!("#[derive(PartialEq, {name})]\nstruct S;\n");
        let bad = PomSource::with_traits(&src);
        let at = src.find(name).unwrap();
        let found: Vec<_> = bad.diagnostics().iter().map(|d| (d.diagnostic.code.to_string(), d.diagnostic.span().start)).collect();
        assert_eq!(found, vec![("E0161".to_string(), at)], "derive({name})");
    }
    let mut src = String::new();
    for (i, t) in traits.iter().enumerate() {
        src.push_str(&format!("fn t{i}<T: {t}>(a: T) {{}}\n"));
    }
    for (i, t) in types.iter().enumerate() {
        let written = if matches!(t.as_str(), "UInt" | "Int" | "Float" | "Option") { format!("{t}<f64>") } else { t.clone() };
        src.push_str(&format!("fn y{i}(a: {written}) {{}}\n"));
    }
    let design = PomSource::with_traits(&src);
    assert!(design.diagnostics().is_empty(), "{:?}", design.diagnostics());
    for t in &traits {
        let declared = design.std_crate().find(&format!("traits::{t}")).unwrap_or_else(|| panic!("`{t}` is declared in std"));
        let found = NameResolutions::resolutions(&design, t);
        assert!(!found.is_empty() && found.iter().all(|segments| segments.as_slice() == [PomResolution::Declaration(declared.id())]), "trait `{t}`: {found:?}");
    }
    // `Option` is the enum of `std/option.msl` (T111, S6); the other types of H.9 are the primitive structs of `std::core`
    let option = design.std_crate().find("option::Option").expect("`Option` is declared").id();
    assert!(NameResolutions::resolutions(&design, "Option").iter().all(|segments| segments.as_slice() == [PomResolution::Declaration(option)]));
    for t in types.iter().filter(|t| t.as_str() != "Option") {
        let kinds = LibraryCatalogue::primitives(&design, t);
        assert!(!kinds.is_empty() && kinds.iter().all(Option::is_some), "type `{t}`: {kinds:?}");
    }
}

#[test]
fn the_library_traits_and_types_match_the_appendix() {
    use std::collections::BTreeSet;
    let own = |names: &[&str]| -> BTreeSet<String> { names.iter().map(|s| s.to_string()).collect() };
    // Traits: `Nature` and `Fn`, the language's own bounds, are intrinsic traits of `std::core`; Appendix H's list, `Repr`,
    // `Resolve` and the operator traits are declared in `std/traits.msl`.
    let design = PomSource::with_traits("");
    for (name, item) in [("Nature", LanguageItem::NatureBound), ("Fn", LanguageItem::FnBound)] {
        let found = design.std_crate().find(&format!("core::{name}")).unwrap_or_else(|| panic!("`{name}` is declared in `std::core`"));
        assert!(found.as_trait().is_some(), "`{name}` is a trait");
        assert_eq!(design.language_items().item(found.id()), Some(item), "{name}");
    }
    let mut declared: BTreeSet<String> = LibraryCatalogue::appendix_methods_names("## H.8").into_iter().collect();
    assert!(declared.remove(LibraryCatalogue::CORE_TRAIT), "H.8 has the trait of `std::core`");
    let core = PomSource::with_core("");
    assert!(core.std_crate().find(&format!("core::{}", LibraryCatalogue::CORE_TRAIT)).is_some_and(|found| found.as_trait().is_some()), "a trait of `std::core`");
    declared.extend(own(&["Repr", "Resolve"]));
    declared.extend(own(&OPERATOR_TRAITS));
    for name in &declared {
        let found = design.std_crate().find(&format!("traits::{name}")).unwrap_or_else(|| panic!("`{name}` is declared in std"));
        assert!(found.as_trait().is_some(), "`{name}` is a trait");
    }
    // Types: every H.9 type but `Option` is a primitive struct of `std::core` (`Option` is the enum of `std/option.msl`).
    assert!(design.std_crate().find("option::Option").is_some_and(|option| option.as_enum().is_some()), "`Option` is an enum of std");
    let catalogue: BTreeSet<String> = LibraryCatalogue::appendix_methods_names("## H.9").into_iter().filter(|name| name != "Option").collect();
    assert_eq!(catalogue, own(&["bool", "UInt", "Int", "Float", "str"]));
    for name in &catalogue {
        let found = design.std_crate().find(&format!("core::{name}")).unwrap_or_else(|| panic!("`{name}` is declared in `std::core`"));
        assert!(design.language_items().item(found.id()).and_then(LanguageItem::primitive_type).is_some(), "`{name}` is a primitive");
    }
}

// ---- `use a::{self}` and leaf spans (POL-17) ---------------------------------------------------

#[test]
fn use_self_imports_the_namespace() {
    let src = "mod a { pub const K: f64 = 1.0; }\nuse a::{self, K};\nconst Z: f64 = a::K + K;\n";
    let design = PomSource::build(src);
    assert!(design.diagnostics().is_empty(), "{:?}", design.diagnostics());
    let k = NameResolutions::declaration(&design, "a::K");
    let ns_a = NameResolutions::declaration(&design, "a");
    // The `a::K` of the import and the one of the expression, and the bare `K`.
    for path in NameResolutions::resolutions(&design, "a::K") {
        assert_eq!(path, [ns_a, k]);
    }
    assert_eq!(NameResolutions::one(&design, "K"), [k]);
}

#[test]
fn use_self_with_alias_and_nesting() {
    let src = "\
mod a { pub const K: f64 = 1.0; pub mod n { pub const J: f64 = 2.0; } }
use a::{self as aa, n::{self, J as JJ}};
const Z: f64 = aa::K + n::J + JJ;
";
    let design = PomSource::build(src);
    assert!(design.diagnostics().is_empty(), "{:?}", design.diagnostics());
    assert_eq!(NameResolutions::one(&design, "aa::K"), [NameResolutions::declaration(&design, "a"), NameResolutions::declaration(&design, "a::K")]);
    assert_eq!(NameResolutions::one(&design, "JJ"), [NameResolutions::declaration(&design, "a::n::J")]);
    for path in NameResolutions::resolutions(&design, "n::J") {
        assert_eq!(path, [NameResolutions::declaration(&design, "a::n"), NameResolutions::declaration(&design, "a::n::J")]);
    }
}

#[test]
fn use_leaf_text_is_its_own_segments() {
    let src = "mod a { pub mod c { pub fn d() {} } pub fn b() {} pub mod e {} }\nuse a::{b, c::d, e::*, self as s};\nuse a::b as bb;\n";
    let design = PomSource::build(src);
    let uses: Vec<_> = design.root().children().into_iter().filter_map(|c| c.as_use()).collect();
    let leaves: Vec<_> = uses.iter().flat_map(|u| u.imports()).map(|i| (i.path.text(), &src[i.path.span().range()])).collect();
    assert_eq!(leaves, [("b", "b"), ("c::d", "c::d"), ("e", "e"), ("self", "self"), ("a::b", "a::b")].to_vec());
    for (text, _) in &leaves {
        assert!(!text.contains(['{', '}', ',']), "{text}");
    }
}

// ---- members of `Repr` and of built-in bounds (POL-17) -----------------------------------------

#[test]
fn repr_members_resolve_through_a_bound() {
    let src = "fn cast<A: Repr, B: Repr>(a: A) -> B where A::WIDTH == B::WIDTH { B::decode(a.encode()).unwrap() }\n";
    let design = PomSource::with_traits(src);
    assert!(design.diagnostics().is_empty(), "{:?}", design.diagnostics());
    // each member is the item of `std`'s `Repr`, read through the bound
    let item = |path: &str| PomResolution::Declaration(design.std_crate().find(path).unwrap_or_else(|| panic!("`{path}` in std")).id());
    let res = NameResolutions::one(&design, "B::decode");
    assert!(matches!(res[0], PomResolution::Declaration(_)), "B::decode: {res:?}");
    assert_eq!(res[1], item("traits::Repr::decode"));
    for width in NameResolutions::resolutions(&design, "A::WIDTH").into_iter().chain(NameResolutions::resolutions(&design, "B::WIDTH")) {
        assert_eq!(width[1], item("traits::Repr::WIDTH"), "{width:?}");
    }
}

#[test]
fn unknown_repr_member_is_e0161() {
    let src = "fn f<A: Repr>(a: A) { A::NOPE; }\n";
    let design = PomSource::with_traits(src);
    let found = PreludeDesign::with_code(&design, "E0161");
    assert_eq!(found.len(), 1, "{:?}", design.diagnostics());
    assert_eq!(design.diagnostics().len(), 1);
    assert_eq!(PreludeDesign::primary_text(&design, found[0]), "A::NOPE");
    assert_eq!(NameResolutions::one(&design, "A::NOPE")[1], PomResolution::Unresolved);
}

#[test]
fn member_through_a_builtin_bound_is_deferred() {
    use piperine_language::pom::DeferReason;
    let src = "trait Tr { fn run() {} }\nfn f<T: PartialOrd>(a: T) { T::foo; }\nfn g<T: Repr + PartialEq>(a: T) { T::foo; T::WIDTH; }\nfn h<T: Tr>() { T::run(); }\n";
    let design = PomSource::with_traits(src);
    assert!(design.diagnostics().is_empty(), "{:?}", design.diagnostics());
    let foo = NameResolutions::resolutions(&design, "T::foo");
    assert_eq!(foo.len(), 2);
    for res in &foo {
        assert_eq!(res[1], PomResolution::Deferred(DeferReason::BuiltinTraitMember));
    }
    // A member `Repr` has still resolves, beside another library bound.
    assert_eq!(NameResolutions::one(&design, "T::WIDTH")[1], PomResolution::Declaration(design.std_crate().find("traits::Repr::WIDTH").unwrap().id()));
    // A user trait bound resolves to the trait's own item.
    assert_eq!(NameResolutions::one(&design, "T::run")[1], NameResolutions::declaration(&design, "Tr::run"));
}

// ---- E0162: one name per table per namespace (POL-04) ------------------------------------------

#[test]
fn duplicate_item_is_e0162_and_both_are_kept() {
    let src = "module M() {}\nmodule M() {}\nstruct N;\nconst N: f64 = 1.0;\nmod a {}\nmod a {}\nstruct T { x: f64 }\nenum T { A }\n";
    let design = PomSource::build(src);
    let found = PreludeDesign::with_code(&design, "E0162");
    let at: Vec<(&str, usize)> = found.iter().map(|d| (PreludeDesign::primary_text(&design, d), d.diagnostic.span().start as usize)).collect();
    let nth = |needle: &str, n: usize| src.match_indices(needle).nth(n).unwrap().0;
    assert_eq!(at, [("M", nth("M()", 1)), ("N", nth("N:", 0)), ("a", nth("a {}", 1)), ("T", nth("enum T", 0) + 5)], "{:?}", design.diagnostics());
    assert_eq!(design.diagnostics().len(), 4, "{:?}", design.diagnostics());
    // Every declaration stays, and the name is the first one.
    assert_eq!(design.root().children().len(), 8);
    let first = design.root().children()[0].id();
    assert_eq!(design.find("M").map(|d| d.id()), Some(first));
}

#[test]
fn import_colliding_with_an_item_is_e0162() {
    let src = "\
mod a { pub const K: f64 = 1.0; }
mod b { pub const K: f64 = 2.0; }
const K: f64 = 0.0;
use a::K;
mod m { use super::a::K; use super::b::K; }
mod n { pub const J: f64 = 1.0; use super::a::K as J; }
";
    let design = PomSource::build(src);
    let found = PreludeDesign::with_code(&design, "E0162");
    let at: Vec<&str> = found.iter().map(|d| PreludeDesign::primary_text(&design, d)).collect();
    assert_eq!(at, ["a::K", "super::b::K", "super::a::K"], "{:?}", design.diagnostics());
    assert_eq!(design.diagnostics().len(), 3, "{:?}", design.diagnostics());
}

#[test]
fn ambiguous_glob_is_e0162_only_when_used() {
    let src = "\
mod a { pub const K: f64 = 1.0; }
mod b { pub const K: f64 = 2.0; }
mod idle { use super::a::*; use super::b::*; }
mod busy { use super::a::*; use super::b::*; const Z: f64 = K; }
";
    let design = PomSource::build(src);
    let found = PreludeDesign::with_code(&design, "E0162");
    assert_eq!(found.len(), 1, "{:?}", design.diagnostics());
    assert_eq!(PreludeDesign::primary_text(&design, found[0]), "K");
    assert_eq!(found[0].diagnostic.span().start as usize, src.rfind("K;").unwrap());
    assert_eq!(design.diagnostics().len(), 1, "no E0161 beside it: {:?}", design.diagnostics());
    assert_eq!(NameResolutions::one(&design, "K"), [PomResolution::Unresolved]);
}

#[test]
fn two_globs_of_one_declaration_are_clean() {
    let src = "\
mod a { pub const K: f64 = 1.0; }
mod u { pub use super::a::*; }
mod v { use super::a::*; use super::u::*; const Z: f64 = K; }
";
    let design = PomSource::build(src);
    assert!(design.diagnostics().is_empty(), "{:?}", design.diagnostics());
    assert_eq!(NameResolutions::one(&design, "K"), [NameResolutions::declaration(&design, "a::K")]);
}

#[test]
fn two_functions_of_one_name_stay_e0143() {
    let design = PomSource::build("fn f() {}\nfn f() {}\n");
    assert_eq!(PomSource::codes(&design), ["E0143"]);
}

#[test]
fn one_name_in_two_tables_is_clean() {
    let design = PomSource::build("struct S { a: f64 }\nfn S() {}\n");
    assert!(design.diagnostics().is_empty(), "{:?}", design.diagnostics());
}

// ---- identifier patterns that name a constant (POL-06) -----------------------------------------

use piperine_language::pom::{PatternId, BodyPatternKind, ReflectedReference};

#[test]
fn identifier_pattern_naming_none_is_a_path() {
    let src = "fn f(o: Option<u32>) -> Option<u32> { match o { None => None, Some(x) => Some(x) } }\n";
    let design = PomSource::with_traits(src);
    assert!(design.diagnostics().is_empty(), "{:?}", design.diagnostics());
    let found = NameResolutions::identifier_patterns(&design, "None");
    assert_eq!(found.len(), 1);
    let (_, res, binding) = found[0];
    // `None` is the unit variant `std/option.msl` declares (T111, S6)
    let none = PomResolution::Declaration(design.language_items().declaration(LanguageItem::OptionNone).expect("`None` is declared"));
    assert_eq!(res, none);
    assert!(!NameResolutions::is_binding(&design, binding));
    // The arm's scope holds no name `None`: the body's `None` is the variant too.
    assert_eq!(NameResolutions::one(&design, "None"), [none]);
    // `x` stays a binding.
    assert!(NameResolutions::is_binding(&design, NameResolutions::identifier_patterns(&design, "x")[0].2));
}

#[test]
fn identifier_pattern_naming_a_const_variant_or_unit_struct_is_a_path() {
    let src = "\
const ZERO: u32 = 0;
enum E { A, B(u32) }
struct U;
use E::*;
fn f(n: u32, e: E, u: U, a: Option<u32>) -> u32 {
    let p = match n { ZERO => 1, _ => 2 };
    let q = match e { A => 1, B(_) => 2 };
    let r = match u { U => 1 };
    let s = match a { None => 1, _ => 2 };
    p + q + r + s
}
";
    let design = PomSource::with_traits(src);
    assert!(design.diagnostics().is_empty(), "{:?}", design.diagnostics());
    for (name, expected) in [
        ("ZERO", NameResolutions::declaration(&design, "ZERO")),
        ("A", NameResolutions::declaration(&design, "E::A")),
        ("U", NameResolutions::declaration(&design, "U")),
        ("None", PomResolution::Declaration(design.language_items().declaration(LanguageItem::OptionNone).expect("`None` is declared"))),
    ] {
        let found = NameResolutions::identifier_patterns(&design, name);
        assert_eq!(found.len(), 1, "{name}");
        let (id, res, binding) = found[0];
        assert_eq!(res, expected, "{name}");
        assert!(!NameResolutions::is_binding(&design, binding), "{name}");
        if let PomResolution::Declaration(d) = res {
            let referenced = design.declaration(d).references().iter().any(|r| matches!(r, ReflectedReference::Pattern(p) if p.id() == id));
            assert!(referenced, "{name} is listed in references()");
        }
    }
}

#[test]
fn other_identifier_patterns_stay_bindings() {
    let src = "\
enum E { A, B(u32) }
use E::*;
fn g() {}
fn f(o: Option<u32>, e: E) -> u32 {
    let local = 1;
    let a = match o { Some(y) => y, m => 0 };
    let b = match e { r => 0 };
    let c = match local { whole @ 1 => whole, nothing => nothing, g => 0, B => 0, local => local };
    a + b + c
}
";
    let design = PomSource::with_traits(src);
    assert!(design.diagnostics().is_empty(), "{:?}", design.diagnostics());
    for name in ["y", "m", "r", "whole", "nothing", "g", "B", "local"] {
        for (_, res, binding) in NameResolutions::identifier_patterns(&design, name) {
            assert_eq!(res, PomResolution::Unresolved, "{name}");
            assert!(NameResolutions::is_binding(&design, binding), "{name}");
        }
    }
    // A later use resolves to the binding the pattern made.
    for name in ["whole", "nothing", "local"] {
        let (_, _, binding) = *NameResolutions::identifier_patterns(&design, name).last().unwrap();
        let uses = NameResolutions::resolutions(&design, name);
        assert_eq!(uses.last().unwrap(), &[PomResolution::Declaration(binding)], "{name}");
    }
}

// ---- a misplaced signal declares nothing (POL-14) ----------------------------------------------

#[test]
fn misplaced_signal_declares_nothing() {
    let src = "\
module M() { signal ok: f64; }
analog for M { signal s: f64; let x = s; }
digital for M { on at(1.0) { signal t: f64; let y = t; } }
fn f() { signal u: f64; let z = u; }
";
    let design = PomSource::with_core(src);
    // The parser reports each misplaced `signal`; each later use is an unresolved name.
    assert_eq!(PreludeDesign::with_code(&design, "E0404").len(), 2, "{:?}", design.diagnostics());
    assert_eq!(PreludeDesign::with_code(&design, "E0121").len(), 1, "{:?}", design.diagnostics());
    let missing: Vec<&str> = PreludeDesign::with_code(&design, "E0161").iter().map(|d| PreludeDesign::primary_text(&design, d)).collect();
    assert_eq!(missing, ["s", "t", "u"], "{:?}", design.diagnostics());
    for name in ["s", "t", "u"] {
        assert_eq!(NameResolutions::one(&design, name), [PomResolution::Unresolved], "{name}");
    }
    // No module lists them; the declarations stay in the tree with no module.
    let signals: Vec<_> = design.module("M").unwrap().signals().iter().map(|s| s.name().unwrap().to_string()).collect();
    assert_eq!(signals, ["ok"]);
    for name in ["s", "t", "u"] {
        let kept = design.declarations().into_iter().filter_map(|d| d.as_signal()).find(|s| s.name() == Some(name)).unwrap_or_else(|| panic!("signal `{name}` stays"));
        assert!(kept.module().is_none(), "{name}");
    }
}

#[test]
fn duplicate_items_in_a_block_are_e0162() {
    // D5: a block holds items as a namespace does; one name twice in one table is E0162 at the
    // later name (two `fn` of one name included: the parser's E0143 covers namespaces only).
    let src = "fn f() { fn g() {} fn g() {} struct S; struct S; const A: u8 = 1; const A: u8 = 2; }\n";
    let design = PomSource::build(src);
    let found = PreludeDesign::with_code(&design, "E0162");
    let at: Vec<(&str, usize)> = found.iter().map(|d| (PreludeDesign::primary_text(&design, d), d.diagnostic.span().start as usize)).collect();
    let nth = |needle: &str, n: usize| src.match_indices(needle).nth(n).unwrap().0;
    assert_eq!(at, [("g", nth("g()", 1)), ("S", nth("S;", 1)), ("A", nth("A:", 1))], "{:?}", design.diagnostics());
    assert_eq!(design.diagnostics().len(), 3, "{:?}", design.diagnostics());
    // Different tables, different blocks and shadowing an outer item are clean.
    for clean in [
        "fn f() { struct S { a: u8 } fn S() {} }",
        "fn f() { fn g() {} } fn h() { fn g() {} }",
        "fn g() {} fn f() { fn g() {} }",
        "fn f() { fn g() {} { fn g() {} } }",
    ] {
        let design = PomSource::build(clean);
        assert!(design.diagnostics().is_empty(), "{clean}: {:?}", design.diagnostics());
    }
}

const INTRINSIC: &str = "pub extern \"intrinsic\" fn pnjlim(new: f64, old: f64, nvt: f64, vcrit: f64) -> f64;\n";

#[test]
fn intrinsic_fn_is_accepted_in_std() {
    // STD-04 AC 1: no diagnostic for an `extern "intrinsic" fn` of the crate `std`.
    let design = StdLibraryBuilder::std_lib(Design::builder(), INTRINSIC).source("top.msl", "").build();
    assert!(design.diagnostics().is_empty(), "{:?}", design.diagnostics());
}

#[test]
fn intrinsic_fn_outside_std_is_e0125() {
    // STD-04 AC 2: E0125 at the function's name, with a help line.
    let src = "extern \"intrinsic\" fn f(x: f64) -> f64;\n";
    let design = PomSource::build(src);
    let found = PreludeDesign::with_code(&design, "E0125");
    assert_eq!(found.len(), 1, "{:?}", design.diagnostics());
    assert_eq!(PreludeDesign::primary_text(&design, found[0]), "f");
    assert_eq!(found[0].diagnostic.span().start as usize, src.find("f(").unwrap());
    assert!(found[0].diagnostic.help.as_deref().is_some_and(|h| h.contains("only the standard library declares intrinsic functions")), "{:?}", found[0].diagnostic.help);
    assert_eq!(design.diagnostics().len(), 1, "{:?}", design.diagnostics());
}

#[test]
fn intrinsic_fn_with_a_body_is_e0125() {
    // STD-04 AC 3: a body is wrong even in `std`.
    let std_src = "pub extern \"intrinsic\" fn f(x: f64) -> f64 { x }\n";
    let design = StdLibraryBuilder::std_lib(Design::builder(), std_src).source("top.msl", "").build();
    let found = PreludeDesign::with_code(&design, "E0125");
    assert_eq!(found.len(), 1, "{:?}", design.diagnostics());
    assert_eq!(found[0].diagnostic.span().start as usize, std_src.find("f(").unwrap());
    assert_eq!(design.diagnostics().len(), 1, "{:?}", design.diagnostics());
}

#[test]
fn is_intrinsic_reads_the_abi() {
    // STD-04 AC 4.
    let design = StdLibraryBuilder::std_lib(Design::builder(), &format!("{INTRINSIC}pub fn plain(x: f64) -> f64 {{ x }}\n"))
        .source("top.msl", "extern \"C\" fn c(x: f64) -> f64;\n")
        .build();
    assert!(NameResolutions::function(&design, "pnjlim").is_intrinsic());
    assert!(!NameResolutions::function(&design, "plain").is_intrinsic());
    assert!(!NameResolutions::function(&design, "c").is_intrinsic());
}

#[test]
fn extern_abi_fn_is_not_intrinsic() {
    // STD-04 AC 5: no diagnostic, and not intrinsic.
    let design = PomSource::build("extern \"C\" fn g(x: f64) -> f64;\n");
    assert!(design.diagnostics().is_empty(), "{:?}", design.diagnostics());
    assert_eq!(NameResolutions::function(&design, "g").abi(), Some("C"));
    assert!(!NameResolutions::function(&design, "g").is_intrinsic());
}

#[test]
fn a_call_to_an_intrinsic_resolves() {
    // STD-04 AC 6: the call is `CallClass::Function` and the callee is the std declaration.
    use piperine_language::pom::{CallClass, BodyExpressionId, BodyExpressionKind};
    let design = StdLibraryBuilder::std_lib(Design::builder(), INTRINSIC).source("top.msl", "fn g(a: f64) -> f64 { pnjlim(a, a, a, a) }\n").build();
    assert!(design.diagnostics().is_empty(), "{:?}", design.diagnostics());
    let call = (0..design.expression_count())
        .map(|i| design.expression(BodyExpressionId(i as u32)))
        .find(|e| !e.enclosing().file().owning_crate().is_std() && matches!(e.kind(), BodyExpressionKind::Call { .. }))
        .expect("the call");
    let BodyExpressionKind::Call { class, callee, .. } = call.kind() else { unreachable!() };
    assert_eq!(*class, CallClass::Function);
    let target = NameResolutions::function(&design, "pnjlim").declaration().id();
    assert_eq!(design.expression(*callee).resolution(), PomResolution::Declaration(target));
}

#[test]
fn self_assoc_resolves_through_repr_supertrait() {
    // STD-05 AC 1: `Self::WIDTH` in `trait Known: Repr` is the item `WIDTH` of `std`'s `Repr`.
    let design = PomSource::with_traits("trait Known: Repr { fn w(self) -> u32 { Self::WIDTH } }\n");
    assert!(design.diagnostics().is_empty(), "{:?}", design.diagnostics());
    let member = design.std_crate().find("traits::Repr::WIDTH").expect("`Repr::WIDTH` is declared in std").id();
    // the model's own path comes first; `Repr` itself writes `Self::WIDTH` twice in `std/traits.msl`
    let res = NameResolutions::resolutions(&design, "Self::WIDTH").remove(0);
    assert_eq!(res, [NameResolutions::declaration(&design, "Known"), PomResolution::Declaration(member)]);
}

#[test]
fn self_assoc_resolves_through_a_user_supertrait() {
    // STD-05 AC 2.
    let design = PomSource::build("trait Base { const K: u32 = 1; }\ntrait Sub: Base { fn k(self) -> u32 { Self::K } }\n");
    assert!(design.diagnostics().is_empty(), "{:?}", design.diagnostics());
    assert_eq!(NameResolutions::one(&design, "Self::K"), [NameResolutions::declaration(&design, "Sub"), NameResolutions::declaration(&design, "Base::K")]);
}

#[test]
fn self_assoc_missing_everywhere_is_e0161() {
    // STD-05 AC 3: E0161 at the path, for a Repr supertrait and for a user one.
    for src in [
        "trait Known: Repr { fn w(self) -> u32 { Self::NOPE } }\n",
        "trait Base { const K: u32 = 1; }\ntrait Sub: Base { fn k(self) -> u32 { Self::NOPE } }\n",
        "trait Alone { fn k(self) -> u32 { Self::NOPE } }\n",
    ] {
        let design = PomSource::with_traits(src);
        let found = PreludeDesign::with_code(&design, "E0161");
        assert_eq!(found.len(), 1, "{src}: {:?}", design.diagnostics());
        assert_eq!(PreludeDesign::primary_text(&design, found[0]), "Self::NOPE", "{src}");
        assert_eq!(design.diagnostics().len(), 1, "{src}: {:?}", design.diagnostics());
    }
}

const BLANKET: &str = "\
trait Known { fn known(self) -> bool; }
impl<T: Repr> Known for T { fn known(self) -> bool { true } }
nature Lvl; impl Discrete<f64> for Lvl {}
";

#[test]
fn blanket_method_resolves_on_a_carrier() {
    // STD-06 AC 1: no built-in, no nature impl, a blanket `impl<T: Repr> Known for T`.
    let design = PomSource::with_core(&format!("{BLANKET}module M(p: Lvl) {{ let a = p.known(); }}\n"));
    assert!(design.diagnostics().is_empty(), "{:?}", design.diagnostics());
    assert_eq!(PreludeDesign::member_resolution(&design, "p.known()"), NameResolutions::declaration(&design, "Known::known"));
    // An unbounded blanket `impl<T> Known for T` reads the same.
    let unbounded = PomSource::with_core("trait Known { fn known(self) -> bool; }\nimpl<T> Known for T { fn known(self) -> bool { true } }\nnature Lvl; impl Discrete<f64> for Lvl {}\nmodule M(p: Lvl) { let a = p.known(); }\n");
    assert_eq!(PreludeDesign::member_resolution(&unbounded, "p.known()"), NameResolutions::declaration(&unbounded, "Known::known"));
}

#[test]
fn a_blanket_trait_out_of_scope_never_links() {
    // STD-06 AC 1: only a trait visible at the call links: declared in, imported into, or
    // (for `std`) re-exported by the prelude of the call's namespace. Another namespace's trait,
    // private or `pub` but not imported, is not in scope.
    let body = |vis: &str| format!("mod a {{ {vis}trait Hidden {{ fn zz(self) -> bool; }} impl<T: Repr> Hidden for T {{ fn zz(self) -> bool {{ true }} }} }}\nnature Lvl; impl Discrete<f64> for Lvl {{}}\n");
    for vis in ["", "pub "] {
        let design = PomSource::with_core(&format!("{}module M(p: Lvl) {{ let x = p.zz(); }}\n", body(vis)));
        assert_eq!(PreludeDesign::member_resolution(&design, "p.zz()"), PomResolution::Unresolved, "`{vis}trait` of another namespace, not imported");
    }
    // Imported by name or by glob: in scope.
    let named = PomSource::with_core(&format!("{}use a::Hidden;\nmodule M(p: Lvl) {{ let x = p.zz(); }}\n", body("pub ")));
    assert_eq!(PreludeDesign::member_resolution(&named, "p.zz()"), NameResolutions::declaration(&named, "a::Hidden::zz"));
    let glob = PomSource::with_core(&format!("{}use a::*;\nmodule M(p: Lvl) {{ let x = p.zz(); }}\n", body("pub ")));
    assert_eq!(PreludeDesign::member_resolution(&glob, "p.zz()"), NameResolutions::declaration(&glob, "a::Hidden::zz"));
    // Declared in the namespace of the call, though the call sits in a nested module's namespace
    // that did not import it: not in scope there.
    let nested = PomSource::with_core(&format!("{}mod b {{ module M(p: super::Lvl) {{ let x = p.zz(); }} }}\n", body("pub ")));
    assert_eq!(PreludeDesign::member_resolution(&nested, "p.zz()"), PomResolution::Unresolved);
}

#[test]
fn a_local_item_named_like_a_prelude_trait_keeps_its_methods() {
    // N1: the trait is in scope through the prelude although a model item takes its name; the
    // check is by the trait's declaration, not by the text `Known`.
    let std = "pub trait Known { fn known(self) -> bool; fn known_or(self, d: bool) -> bool; fn is_known(self) -> bool; }\n\
        impl<T: Repr> Known for T { fn known(self) -> bool { true } fn known_or(self, d: bool) -> bool { true } fn is_known(self) -> bool { true } }\n";
    for item in ["struct Known { x: f64 }", "module Known() {}"] {
        let design = StdLibraryBuilder::std_lib(Design::builder(), std).source("top.msl", &format!("nature Lvl; impl Discrete<f64> for Lvl {{}}\n{item}\nmodule M(p: Lvl) {{ let a = p.known(); let b = p.known_or(true); let c = p.is_known(); }}\n")).build();
        for call in ["p.known()", "p.known_or(true)", "p.is_known()"] {
            let want = PomResolution::Declaration(design.std_crate().find(&format!("prelude::Known::{}", &call[2..call.find('(').unwrap()])).expect("std declares it").id());
            assert_eq!(PreludeDesign::member_resolution(&design, call), want, "{item}: {call}");
        }
    }
}

#[test]
fn a_trait_imported_under_an_alias_is_in_scope() {
    // N2: `use a::Hidden as H;` binds `H`, and the trait's methods are in scope all the same.
    let src = format!("{}use a::Hidden as H;\nmodule M(p: Lvl) {{ let x = p.zz(); }}\n", "mod a { pub trait Hidden { fn zz(self) -> bool; } impl<T: Repr> Hidden for T { fn zz(self) -> bool { true } } }\nnature Lvl; impl Discrete<f64> for Lvl {}\n");
    let design = PomSource::with_core(&src);
    assert_eq!(PreludeDesign::member_resolution(&design, "p.zz()"), NameResolutions::declaration(&design, "a::Hidden::zz"));
}

#[test]
fn two_visible_blankets_keep_declaration_order() {
    // G.67: no ambiguity code exists; with two visible blanket traits of one method name the first
    // in declaration order links, silently.
    let design = PomSource::with_core(
        "trait A { fn zz(self) -> bool; }\ntrait B { fn zz(self) -> bool; }\nimpl<T: Repr> A for T { fn zz(self) -> bool { true } }\nimpl<T: Repr> B for T { fn zz(self) -> bool { false } }\nnature Lvl; impl Discrete<f64> for Lvl {}\nmodule M(p: Lvl) { let x = p.zz(); }\n",
    );
    assert!(design.diagnostics().is_empty(), "{:?}", design.diagnostics());
    assert_eq!(PreludeDesign::member_resolution(&design, "p.zz()"), NameResolutions::declaration(&design, "A::zz"));
}

#[test]
fn blanket_method_resolves_on_self_in_a_nature_impl() {
    // STD-06 AC 2.
    let design = PomSource::with_core(&format!("{BLANKET}impl Lvl {{ fn again(self) -> bool {{ self.known() }} }}\n"));
    assert!(design.diagnostics().is_empty(), "{:?}", design.diagnostics());
    assert_eq!(PreludeDesign::member_resolution(&design, "self.known()"), NameResolutions::declaration(&design, "Known::known"));
}

#[test]
fn a_nature_impl_wins_over_a_blanket() {
    // STD-06 AC 3.
    let design = PomSource::with_core(&format!("{BLANKET}impl Lvl {{ fn known(self) -> bool {{ false }} }}\nmodule M(p: Lvl) {{ let a = p.known(); }}\n"));
    assert!(design.diagnostics().is_empty(), "{:?}", design.diagnostics());
    assert_eq!(PreludeDesign::member_resolution(&design, "p.known()"), NameResolutions::declaration(&design, "impl Lvl.known"));
}

#[test]
fn an_unlinked_member_keeps_its_slot() {
    // STD-06 AC 4: no rule links it; a known receiver stays `Unresolved`, any other `Deferred`.
    let src = format!(
        "{BLANKET}trait Other {{ fn other(self) -> bool; }}\nimpl<T: Other> Known2 for T {{ fn two(self) -> bool {{ true }} }}\ntrait Known2 {{ fn two(self) -> bool; }}\n\
         fn f(v: f64) -> bool {{ v.known() }}\nmodule M(p: Lvl) {{ let a = p.nothing(); let b = p.two(); }}\n"
    );
    let design = PomSource::with_core(&src);
    assert!(design.diagnostics().is_empty(), "{:?}", design.diagnostics());
    // A name no trait has.
    assert_eq!(PreludeDesign::member_resolution(&design, "p.nothing()"), PomResolution::Unresolved);
    // A blanket bounded by any trait is a candidate (§3.7.8): the type check's one lookup confirms its bound or refuses it.
    assert!(matches!(PreludeDesign::member_resolution(&design, "p.two()"), PomResolution::Declaration(found) if design.declaration_data(found).name.as_ref().is_some_and(|name| name.text == "two")));
    // A value receiver needs its type: no trait solving.
    assert_eq!(PreludeDesign::member_resolution(&design, "v.known()"), PomResolution::Deferred(piperine_language::pom::DeferReason::ReceiverTypeUnknown));
}

#[test]
fn a_blanket_call_is_a_reference_of_the_trait_method() {
    // STD-06 AC 5: `known`, `known_or` and `is_known` calls are listed by `references()`.
    let src = "\
trait Known { fn known(self) -> bool; fn known_or(self, d: f64) -> f64; fn is_known(self) -> bool; }
impl<T: Repr> Known for T { fn known(self) -> bool { true } fn known_or(self, d: f64) -> f64 { d } fn is_known(self) -> bool { true } }
nature Lvl; impl Discrete<f64> for Lvl {}
module M(p: Lvl) { let a = p.known(); let b = p.known_or(1.0); let c = p.is_known(); }
";
    let design = PomSource::with_core(src);
    assert!(design.diagnostics().is_empty(), "{:?}", design.diagnostics());
    for (method, call) in [("known", "p.known()"), ("known_or", "p.known_or(1.0)"), ("is_known", "p.is_known()")] {
        let refs = design.find(&format!("Known::{method}")).expect(method).references();
        let texts: Vec<String> = refs.iter().filter_map(|r| if let piperine_language::pom::ReflectedReference::Member(e) = r { Some(e.text().to_string()) } else { None }).collect();
        assert_eq!(texts, [call], "{method}");
    }
}

#[test]
fn boltzmann_constant_resolves_to_std_constants() {
    // STD-15 AC 2: a model naming `BOLTZMANN_CONSTANT` reaches the constant of `std::constants`.
    let design = Design::builder().source("top.msl", "const X: f64 = BOLTZMANN_CONSTANT;\n").build();
    assert!(PreludeDesign::with_code(&design, "E0161").is_empty(), "{:?}", design.diagnostics());
    let all = NameResolutions::resolutions(&design, "BOLTZMANN_CONSTANT");
    assert!(!all.is_empty(), "`BOLTZMANN_CONSTANT` is written");
    for r in all {
        let PomResolution::Declaration(id) = r[0] else { panic!("BOLTZMANN_CONSTANT resolves to a declaration") };
        let item = design.declaration(id);
        assert_eq!(item.qualified_name(), "constants::BOLTZMANN_CONSTANT");
        assert!(item.owning_crate().is_std());
    }
}

#[test]
fn a_model_constant_hides_the_prelude_constant() {
    // STD-15 AC 5: a namespace item named like a prelude constant is not E0457 and wins.
    // Built over the embedded std, where the prelude really carries `Q` and `PI`.
    let src = "const Q: f64 = 1.0;\nconst Y: f64 = Q;\nmod m { const PI: f64 = 3.0; const Z: f64 = PI; }\n";
    let design = Design::builder().source("top.msl", src).build();
    assert!(PreludeDesign::with_code(&design, "E0457").is_empty(), "{:?}", design.diagnostics());
    assert!(design.diagnostics().is_empty(), "{:?}", design.diagnostics());
    let in_root = |res: PomResolution| match res {
        PomResolution::Declaration(id) => design.files()[design.declaration_data(id).file.index()].text() == src,
        _ => false,
    };
    // The std declares its own `Q`/`PI` paths too: the root's use is the one resolving into the root.
    let hits = |name: &str| NameResolutions::resolutions(&design, name).iter().filter(|p| in_root(p[0])).count();
    assert_eq!(hits("Q"), 1, "the root's `Q` resolves to the root declaration, not the prelude's");
    assert_eq!(hits("PI"), 1, "the root's `PI` resolves to `m::PI`, not the prelude's");
}

#[test]
fn a_body_let_gives_its_module_only_the_names_of_its_own_pattern() {
    // msl-digital T66 (verification F8): a module-body `let` contributes to its module's members
    // the names its own pattern binds (`p`, `q`, `a`, `b`), which later `let`s read. A name bound
    // inside its value - a `match` arm's `Some(v)`, an `if let Some(w)` - belongs to that arm
    // alone: read in the arm it resolves to the arm's binding, read in another `let` it is no
    // member and is `E0161`.
    let src = "module M() {\n\
               o: Option<f64> = None;\n\
               let (p, q) = (1.0, 2.0);\n\
               let a = match o { Some(v) => v + 1.0, None => 0.5 };\n\
               let b = if let Some(w) = o { w * 2.0 } else { 0.0 };\n\
               let c = p + q + a + b;\n\
               let d = v;\n\
               let e = w;\n\
               }\n";
    let design = PomSource::with_traits(src);
    let errors = PreludeDesign::with_code(&design, "E0161");
    let names: Vec<&str> = errors.iter().map(|d| PreludeDesign::primary_text(&design, d)).collect();
    assert_eq!(names, ["v", "w"], "{:?}", design.diagnostics());
    let module = design.module("M").expect("M").declaration();
    let bindings: Vec<&str> = module.children().into_iter().flat_map(|l| l.children()).filter_map(|b| b.name()).collect();
    for name in ["p", "q", "a", "b", "c", "d", "e"] {
        assert!(bindings.contains(&name), "`{name}` is a binding of the body: {bindings:?}");
        // `c` reads `p`, `q`, `a` and `b` as the module's own bindings
        if ["p", "q", "a", "b"].contains(&name) {
            let binding = module.children().into_iter().flat_map(|l| l.children()).find(|b| b.name() == Some(name)).expect(name).id();
            assert_eq!(NameResolutions::one(&design, name), [PomResolution::Declaration(binding)], "`{name}` in `c`");
        }
    }
    // inside its arm, `v` and `w` resolve to the arm's own binding, not to a member
    for name in ["v", "w"] {
        let all = NameResolutions::resolutions(&design, name);
        assert_eq!(all.len(), 2, "`{name}` is read in its arm and in a later `let`");
        let PomResolution::Declaration(binding) = all[0][0] else { panic!("`{name}` in its arm resolves: {:?}", all[0]) };
        assert_eq!(design.declaration(binding).name(), Some(name));
        assert_eq!(all[1], [PomResolution::Unresolved], "`{name}` in a later `let` is no member");
    }
}

#[test]
fn name14_ac3_model_names_q_k_b_eps0_e() {
    // NAME-14 AC 3: the four short names are no longer constants of the prelude. Re-pinned (simplification wave, finding 55): the
    // unresolved name has no help of its own that names the replacement.
    for (old, new) in [("Q", "ELEMENTARY_CHARGE"), ("K_B", "BOLTZMANN_CONSTANT"), ("EPS0", "ELECTRIC_CONSTANT"), ("E", "EULER_NUMBER")] {
        let design = Design::builder().source("top.msl", format!("const X: f64 = {old};\n")).build();
        let found: Vec<_> = design.diagnostics().iter().filter(|d| d.diagnostic.code == "E0161").collect();
        assert_eq!(found.len(), 1, "`{old}` is unresolved: {:?}", design.diagnostics());
        let help = found[0].diagnostic.help.clone().unwrap_or_default();
        assert!(!help.contains(new), "the help of `{old}` does not name `{new}`: {help}");
    }
}

#[test]
fn diag04_ac4_extern_declaration_has_wrong_abi_string_signature() {
    // DIAG-04 AC 4 (§3 rule 10): an ABI string other than `"C"` and `"intrinsic"`, and a non-scalar type in the signature
    // of an `extern "C" fn`, are `E0125`; a scalar signature is not
    for src in ["extern \"D\" fn f(x: f64) -> f64;", "extern \"C\" fn g(x: [f64; 2]) -> f64;", "extern \"C\" fn h(x: f64) -> (f64, f64);"] {
        let design = PomSource::with_core(&format!("{src}\nmodule Top() {{ }}\n"));
        assert_eq!(PomSource::codes(&design), ["E0125"], "{src}");
    }
    let design = PomSource::with_core("extern \"C\" fn k(x: f64, n: u32, b: bool) -> f64;\nmodule Top() { }\n");
    assert!(PomSource::codes(&design).is_empty(), "{:?}", PomSource::codes(&design));
}

#[test]
fn an_unresolved_name_says_what_the_author_likely_meant() {
    // one rule for every unresolved name: a public item not imported, a method called as a function, a near name
    for (body, help) in [
        ("module Top() { signal a: Electrical; let r = Resistor(a, gnd); }", "`Resistor` is not in scope here: add `use std::spice::passive::Resistor;`"),
        ("module Top() { } analog for Top { let y = exp(1.0); }", "`exp` is a method: write it after a value, `x.exp(..)`"),
        ("module Top() { } analog for Top { let y = logical_or(1.0); }", "`logical_or` is a method: write it after a value, `x.logical_or(..)`"),
        ("module Top() { } analog for Top { let y = len(1.0); }", "`len` is a method: write it after a value, `x.len(..)`"),
        ("module Top() { signal mid: Electrical; signal a: Electrical = mdi; }", "did you mean `mid`?"),
        // a name of the prelude needs no `use`, and a variant is a name of its enum
        ("module Top() { signal a: Electrcal; }", "did you mean `Electrical`?"),
        ("enum Mode { Fast, Slow }\nmodule Top() { m: Mode = Mode::Fsat; }", "did you mean `Fast`?"),
        // a private item is not offered where it can not be named
        ("mod power { pub module Stage(p: Electrical) { } module Stagg(p: Electrical) { } }\nmodule Top() { signal a: Electrical; let x = power::Stagge(a); }", "did you mean `Stage`?"),
    ] {
        let design = Design::builder().source("top.msl", body).build();
        let helps: Vec<String> = design.diagnostics().iter().filter(|found| found.diagnostic.code == "E0161").filter_map(|found| found.diagnostic.help.clone()).collect();
        assert_eq!(helps, [help], "{body}: {:?}", design.diagnostics());
    }

    // past the limit the design is told once that the rest has no suggestion
    let many = format!("module Top() {{ {} }}", (0..40).map(|i| format!("signal a{i}: Electrical = zz{i};")).collect::<String>());
    let design = Design::builder().source("top.msl", many).build();
    let helps: Vec<String> = design.diagnostics().iter().filter_map(|found| found.diagnostic.help.clone()).filter(|help| help.starts_with("only the first")).collect();
    assert_eq!(helps.len(), 1, "{:?}", design.diagnostics());
}
