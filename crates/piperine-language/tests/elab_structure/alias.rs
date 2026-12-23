//! Scope: placements and templates through an alias (§8.6.5 to §8.6.10, §8.6.14, §8.6.15): the params bound in order, the
//! defaults, then each alias from the innermost target outwards, then the placement's block; an `Option` left out or unbound
//! by `None`; a function's template through a callable param; each refusal with its code, span and names; the instance
//! identical to the one written out in full but for the origins it records.

use piperine_ir::{Ir, ParamOrigin, TypeConstant};
use piperine_language::elaboration::Elaborator;
use piperine_language::pom::{Design, DesignDiagnostic};
use piperine_language_fixtures::elaboration::SourceElaboration;

/// The module the aliases of this target name, and its aliases.
struct AliasPlacements;

impl AliasPlacements {
    /// A capacitor of the process with three required params and one defaulted, its current reading each of them.
    const CAPACITOR: &'static str = "\
module SemiconductorCapacitor(a: Electrical, b: Electrical) {
    cj: f64;
    l: f64;
    w: f64;
    cjsw: f64 = 0.5;
}
analog for SemiconductorCapacitor { i(a, b) +> v(a, b) * (cj * l * w + cjsw); }
alias CMim = SemiconductorCapacitor { cj: 2m };
";

    /// The IR of `items` and a `Top` whose body is `body`.
    fn ir(items: &str, body: &str) -> Ir {
        SourceElaboration::ir(&Self::source(items, body), "Top")
    }

    /// The source of `items` and a `Top` with two nodes and `body`.
    fn source(items: &str, body: &str) -> String {
        format!("{}{items}\nmodule Top() {{\n    signal a: Electrical;\n    signal b: Electrical;\n{body}\n}}\n", Self::CAPACITOR)
    }

    /// The diagnostics of elaborating `items` and `Top`, as `(code, message, the text under the span)`.
    fn refused(items: &str, body: &str) -> Vec<(String, String, String)> {
        let src = Self::source(items, body);
        let design = Design::builder().source("top.msl", src.as_str()).build();
        let found: Vec<DesignDiagnostic> = match design.diagnostics() {
            [] => Elaborator::new(&design).run("Top").err().unwrap_or_default(),
            resolved => resolved.to_vec(),
        };
        found.iter().map(|d| (d.diagnostic.code.to_string(), d.diagnostic.message.clone(), src[d.diagnostic.span().range()].to_string())).collect()
    }

    /// The value of the param `name` of the instance at `path`.
    fn param(ir: &Ir, path: &str, name: &str) -> TypeConstant {
        let instance = ir.instance_at(path).unwrap_or_else(|| panic!("no instance {path}"));
        let index = instance.body().params().iter().position(|p| p.name == name).unwrap_or_else(|| panic!("no param {name}"));
        *instance.param(index).expect("a bound param")
    }

    /// The value of the `Option` param `name` of the instance at `path`: `None`, or `Some` of its part.
    fn option(ir: &Ir, path: &str, name: &str) -> Option<TypeConstant> {
        match Self::param(ir, path, name) {
            TypeConstant::Aggregate(id) => ir.aggregate(id).parts.first().copied(),
            other => panic!("not an option: {other:?}"),
        }
    }

    /// The real `value` as a param constant.
    fn real(value: f64) -> TypeConstant {
        TypeConstant::Real(piperine_ir::IrReal::new(value))
    }

    /// The printed IR without the origins of its instances: the text the written-out design prints.
    fn without_origins(ir: &Ir) -> String {
        ir.to_string().lines().map(|line| match line.find("  origins (") {
            Some(at) => format!("{}{}", &line[..at], &line[at + line[at..].find(')').unwrap() + 1..]),
            None => line.to_string(),
        }).collect::<Vec<_>>().join("\n")
    }
}

#[test]
fn a_placement_through_an_alias_binds_the_alias_then_its_own_block() {
    let ir = AliasPlacements::ir("", "    let c1 = CMim(a, b) { l: 2u, w: 3u };\n    let c2 = CMim(a, b) { l: 2u, w: 3u, cj: 3m };");
    assert_eq!(ir.instance_at("Top.c1").unwrap().body().name(), "SemiconductorCapacitor");
    assert_eq!(AliasPlacements::param(&ir, "Top.c1", "cj"), AliasPlacements::real(2e-3), "the alias's `cj`");
    assert_eq!(AliasPlacements::param(&ir, "Top.c2", "cj"), AliasPlacements::real(3e-3), "the placement's `cj` replaces the alias's");
    assert_eq!(AliasPlacements::param(&ir, "Top.c1", "l"), AliasPlacements::real(2e-6));
    assert_eq!(AliasPlacements::param(&ir, "Top.c1", "cjsw"), AliasPlacements::real(0.5), "the default");
}

#[test]
fn an_alias_of_an_alias_replaces_and_adds() {
    let items = "alias Wide = CMim { cj: 5m, w: 4u };\nalias Long = Wide { l: 9u };\n";
    let ir = AliasPlacements::ir(items, "    let c = Long(a, b) { cjsw: 1.0 };\n    let d = Wide(a, b) { l: 7u };");
    assert_eq!(AliasPlacements::param(&ir, "Top.c", "cj"), AliasPlacements::real(5e-3), "Wide replaces CMim's `cj`");
    assert_eq!(AliasPlacements::param(&ir, "Top.c", "w"), AliasPlacements::real(4e-6), "Wide adds `w`");
    assert_eq!(AliasPlacements::param(&ir, "Top.c", "l"), AliasPlacements::real(9e-6), "Long adds `l`");
    assert_eq!(AliasPlacements::param(&ir, "Top.c", "cjsw"), AliasPlacements::real(1.0), "the placement adds `cjsw`");
    assert_eq!(AliasPlacements::param(&ir, "Top.d", "l"), AliasPlacements::real(7e-6));
}

#[test]
fn an_option_left_out_is_none_and_none_removes_what_an_alias_bound() {
    let items = "module Tc(a: Electrical, b: Electrical) {\n    tc: Option<f64>;\n}\nanalog for Tc { i(a, b) +> v(a, b) * if let Some(t) = tc { t } else { 1.0 }; }\nalias Hot = Tc { tc: 2.0 };\n";
    let through = AliasPlacements::ir(items, "    let left = Tc(a, b);\n    let bound = Hot(a, b);\n    let unbound = Hot(a, b) { tc: None };");
    let written = AliasPlacements::ir(items, "    let left = Tc(a, b);\n    let bound = Tc(a, b) { tc: 2.0 };\n    let unbound = Tc(a, b);");
    for path in ["Top.left", "Top.bound", "Top.unbound"] {
        assert_eq!(AliasPlacements::option(&through, path, "tc"), AliasPlacements::option(&written, path, "tc"), "{path}");
    }
    assert_eq!(AliasPlacements::option(&through, "Top.left", "tc"), None, "left out is `None`");
    assert_eq!(AliasPlacements::option(&through, "Top.bound", "tc"), Some(AliasPlacements::real(2.0)), "the alias's `Some(2.0)`");
    assert_eq!(AliasPlacements::option(&through, "Top.unbound", "tc"), None, "`None` un-binds the alias's `tc`");
}

#[test]
fn a_function_returning_an_alias_template_places_through_a_callable_param() {
    let items = "fn nch(w: f64) -> SemiconductorCapacitor { CMim { l: 1u, w: w } }\nmodule Bank<C: Fn(Electrical, Electrical)>(a: Electrical, b: Electrical) {\n    cell: C;\n    let c0 = cell(a, b);\n}\n";
    let ir = AliasPlacements::ir(items, "    let bank = Bank::<_>(a, b) { cell: nch(5u) };\n    let bare = Bank::<_>(a, b) { cell: CMim { l: 2u, w: 2u } };");
    assert_eq!(AliasPlacements::param(&ir, "Top.bank.c0", "cj"), AliasPlacements::real(2e-3), "the alias's binding travels with the template");
    assert_eq!(AliasPlacements::param(&ir, "Top.bank.c0", "w"), AliasPlacements::real(5e-6));
    assert_eq!(AliasPlacements::param(&ir, "Top.bare.c0", "cj"), AliasPlacements::real(2e-3));
}

#[test]
fn each_refusal_has_its_code_its_span_and_the_names_the_rule_lists() {
    let unknown = AliasPlacements::refused("alias Bad = SemiconductorCapacitor { cj: 1m, area: 2.0 };\n", "");
    assert!(unknown.iter().any(|(code, message, at)| code == "E0320" && message == "no param `area` in `SemiconductorCapacitor`" && at == "area"), "{unknown:?}");
    let twice = AliasPlacements::refused("alias Bad = SemiconductorCapacitor { cj: 1m, cj: 2m };\n", "");
    assert!(twice.iter().any(|(code, _, at)| code == "E0320" && at == "cj"), "{twice:?}");
    let unbound = AliasPlacements::refused("", "    let c = CMim(a, b) { l: 2u };");
    assert!(unbound.iter().any(|(code, message, at)| code == "E0319" && message.contains("`w`") && message.contains("`SemiconductorCapacitor`") && message.contains("the alias `CMim`") && at.starts_with("CMim(a, b)")), "{unbound:?}");
    let template = AliasPlacements::refused("", "    cell: SemiconductorCapacitor = CMim { l: 1u };");
    assert!(template.iter().any(|(code, message, at)| code == "E0319" && message.contains("`w`") && message.contains("the alias `CMim`") && at == "CMim { l: 1u }"), "{template:?}");
    let dynamic = AliasPlacements::refused("alias Warm = SemiconductorCapacitor { cj: now() };\n", "    let c = Warm(a, b) { l: 1u, w: 1u };");
    // re-pinned: `now()` reads the solve, so a bound value (row 8 of T1) is `E0321`; `E0323` is the code of an `analysis`-stage read
    assert!(dynamic.iter().any(|(code, _, at)| code == "E0321" && at == "now()"), "a bound value is a const expression: {dynamic:?}");
    // P5.5: a template value takes a block, which binds it again; what the template bound and the block leaves stays
    let value = AliasPlacements::ir("const T: SemiconductorCapacitor = CMim { l: 3.0, w: 1.0 };\n", "    let c = T(a, b) { l: 2.0 };");
    assert_eq!(AliasPlacements::param(&value, "Top.c", "l"), AliasPlacements::real(2.0));
    assert_eq!(AliasPlacements::param(&value, "Top.c", "w"), AliasPlacements::real(1.0));
    let ranged = "module Ranged(a: Electrical, b: Electrical) {\n    r: f64 where r > 0.0;\n}\nanalog for Ranged { i(a, b) +> v(a, b) / r; }\nalias Negative = Ranged { r: -1.0 };\n";
    let false_where = AliasPlacements::refused(ranged, "    let fine = Negative(a, b) { r: 1.0 };\n    let wrong = Negative(a, b);");
    assert_eq!(false_where.iter().filter(|(code, _, _)| code == "E0317").count(), 1, "only the instance whose final `r` is negative: {false_where:?}");
    assert!(false_where.iter().any(|(code, message, _)| code == "E0317" && message.contains("`Top.wrong.r`")), "{false_where:?}");
}

#[test]
fn the_instance_is_the_one_written_out_in_full_but_for_its_origins() {
    let items = "alias Wide = CMim { w: 4u };\n";
    let through = AliasPlacements::ir(items, "    let c = Wide(a, b) { l: 2u };");
    let written = AliasPlacements::ir(items, "    let c = SemiconductorCapacitor(a, b) { cj: 2m, w: 4u, l: 2u };");
    assert_eq!(AliasPlacements::without_origins(&through), AliasPlacements::without_origins(&written));
    let origins = through.instance_at("Top.c").unwrap().param_origins().to_vec();
    assert_eq!(origins, [ParamOrigin::Alias("CMim".to_string()), ParamOrigin::Placement, ParamOrigin::Alias("Wide".to_string()), ParamOrigin::Default], "cj, l, w, cjsw");
    assert_eq!(written.instance_at("Top.c").unwrap().param_origins(), [ParamOrigin::Placement, ParamOrigin::Placement, ParamOrigin::Placement, ParamOrigin::Default], "an instance placed by the module's name records its placement's block and the defaults");
    assert_eq!(written.instance_at("Top.c").unwrap().alias(), None, "and no alias");
    assert_eq!(through.instance_at("Top.c").unwrap().alias(), Some("Wide"), "the head as written");
    assert!(!written.to_string().contains("origins ("), "no alias bound a param, so the printed IR shows none");
    assert!(through.to_string().contains("origins (cj = alias CMim, l = placement, w = alias Wide, cjsw = default)"), "{through}");
}

#[test]
fn the_origins_round_trip_through_the_serialized_ir() {
    let through = AliasPlacements::ir("", "    let c = CMim(a, b) { l: 2u, w: 3u };");
    let json = serde_json::to_string(&through).expect("the IR serializes");
    let back: Ir = serde_json::from_str(&json).expect("the IR reads back");
    assert_eq!(back.to_string(), through.to_string());
    assert_eq!(back.instance_at("Top.c").unwrap().param_origins(), through.instance_at("Top.c").unwrap().param_origins());
    assert!(back.check().is_empty(), "{:?}", back.check());
}
