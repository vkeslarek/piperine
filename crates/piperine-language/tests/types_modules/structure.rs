//! The typing of each `analog-structure` form and its codes (feature `analog-structure`, part III
//! §8.3): feedback through an instance, then, as the tasks land, a continuous argument read
//! by a callee's definition and `inst.name`. Every source is a few lines checked
//! over the embedded standard library; every expectation is the rule cited at its assertion.

use piperine_language::pom::{Design, BodyExpressionId};
use piperine_language::types::{CheckedType, Types};
use piperine_language_fixtures::checked::CheckedSource;

/// A module whose result reads only its own carrier, so it goes through an unknown (§8.3.5).
const INTEG: &str = "module Integ(x: f64, ic: f64) -> f64 {\n    signal s: Bit<f64> = 0.0;\n    s\n}\n";
/// A module whose result depends directly on its input (§8.3.5).
const TWICE: &str = "module twice(x: f64) -> f64 { 2.0 * x }\n";

#[test]
fn feedback_through_an_unknown_of_a_module_is_accepted() {
    // AS-10 AC 3 (§8.3.5): `let y = Integ(-y / 1m, 1.0);` reads its own result in its arguments, and
    // the result reads only the module's own carrier, so the cycle has an unknown in it: it types,
    // `y` as the declared result type `f64`, with no `P0001`. A nested placement that goes through an
    // unknown keeps the cycle legal even when another result on it depends directly (`twice`).
    for body in ["let y = Integ(-y / 1m, 1.0);", "let y = Integ(twice(y), 1.0);", "let y = (Integ(y, 1.0));"] {
        let src = format!("{TWICE}{INTEG}module Top() {{ {body} }}");
        let design = CheckedSource::standard_design_of(&src);
        let types = Types::check(&design, "Top").unwrap_or_else(|d| panic!("{body}: {:?}", d.iter().map(|d| (&d.diagnostic.code, &d.diagnostic.message)).collect::<Vec<_>>()));
        let reads: Vec<BodyExpressionId> = (0..design.expression_count()).map(|i| BodyExpressionId(i as u32)).filter(|e| types.value_type(*e).is_some() && src[design.expression_node(*e).span.range()] == *"y").collect();
        assert!(!reads.is_empty() && reads.iter().all(|e| types.value_type(*e) == Some(&CheckedType::F64)), "{body}: `y` reads as the declared result type f64");
    }
}

#[test]
fn a_cycle_with_a_direct_dependence_at_every_result_is_e0353() {
    // AS-10 AC 2 (§8.3.5, §8.3.6): a cycle in which every result depends directly on its input has no
    // unknown in it: `E0353` at the read, naming the cycle's names (`y`, the placed modules; a core
    // module's result always depends directly).
    for (body, cycle) in [
        ("let y = twice(y);", "y -> twice -> y"),
        ("let y = noise(y, None);", "y -> a core primitive -> y"),
        ("let y = twice(1.0 + twice(y));", "y -> twice -> twice -> y"),
        ("let y = noise(twice(y), None);", "y -> a core primitive -> twice -> y"),
    ] {
        let src = format!("{TWICE}module Top() {{ {body} }}");
        let found = CheckedSource::standard_expected_diagnostics(&src);
        let codes: Vec<&str> = found.iter().map(|d| &*d.diagnostic.code).collect();
        assert_eq!(codes, ["E0353"], "{body}");
        assert!(found[0].diagnostic.message.contains(cycle), "{body}: the message names `{cycle}`: {}", found[0].diagnostic.message);
    }
}

/// A module that drives its `out` carrier with a definition reading its value input `x` (§8.2.5).
const HOLD: &str = "module Hold(x: f64, out q: Bit<f64>) { q = x; }\n";

#[test]
fn a_continuous_argument_read_by_a_callee_definition_is_e0336() {
    // AS-08 AC 4 (§8.3.9, §8.2.5), re-pinned by CALL-06 AC 1: `Hold` lists the value input `x` in the port list of a module with
    // no result and drives `out q`, so a device cannot have a result and `x` is `E0324` at its type. The call is still judged:
    // a probe passed as `x` is read by the definition `q = x`, so `E0336` at the call, naming the input `x`, as before. The
    // rule for a definition that reads the solve is held by `types_analog/analog.rs` and `types_carriers/carriers.rs`; a call of a module with a result takes no definition, so the operand form has no `E0336`.
    // Re-pinned: the judge reports the argument as the position of row 12 of T1, at the argument and no longer at the call, and
    // its message names the position and the chain (`it reads .. through ..`) in place of the input's name. Re-pinned by lane
    // 5e: one rule makes the argument of every value input a limited position of the callee reads a position of that row
    // (`input_positions.rs`), and its message names the input and the position it is read at.
    for (items, call, argument) in [
        (HOLD, "Hold(v(a), q)", "v(a)"),
        ("module Hold(x: f64, out q: Bit<f64>) { let y = x * 2.0; q = y; }\n", "Hold(v(a), q)", "v(a)"),
        (HOLD, "Hold(now(), q)", "now()"),
    ] {
        let src = format!("{items}module Top(a: Electrical) {{ signal q: Bit<f64>; let h = {call}; }}");
        let found = CheckedSource::standard_expected_diagnostics(&src);
        let codes: Vec<&str> = found.iter().map(|d| &*d.diagnostic.code).collect();
        assert_eq!(codes, ["E0324", "E0336"], "{call}: {:?}", found.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
        assert_eq!(CheckedSource::snippet(&src, &found[0]), "f64", "the first error is at the type of the port");
        assert_eq!(&src[found[1].diagnostic.span().range()], argument, "the second is at the argument of the call {call}");
        assert!(found[1].diagnostic.message.contains("the argument of the value input `x`, read as a definition in the callee") && found[1].diagnostic.message.contains("row 12"), "{call}: it names the position: {}", found[1].diagnostic.message);
    }
}

#[test]
fn a_discrete_argument_for_a_devices_value_input_is_e0324() {
    // AS-08 AC 4, the other side, re-pinned by CALL-06 AC 1: a device that lists a value type is `E0324` whatever it is given, a
    // literal, a param, a carrier or a probe; the call has no other error, and the declaration is the one.
    for call in ["Hold(2.0, q)", "Hold(k * 2.0, q)", "Hold(c, q)"] {
        let src = format!("{HOLD}module Top(a: Electrical, in c: Bit<f64>) {{ k: f64 = 1.0; signal q: Bit<f64>; let h = {call}; }}");
        let found = CheckedSource::standard_expected_diagnostics(&src);
        assert_eq!(CheckedSource::codes(&found), ["E0324"], "{call}: {:?}", CheckedSource::messages(&found));
    }
    let src = "module Probe(x: f64, p: Electrical) { }\nanalog for Probe { v(p) +> x; }\nmodule Top(a: Electrical) { let h = Probe(v(a), a); }";
    let found = CheckedSource::standard_expected_diagnostics(src);
    assert_eq!(CheckedSource::codes(&found), ["E0324"], "{:?}", CheckedSource::messages(&found));
}

/// A child with a `pub` node, carrier, param and `let`, and an item of each that is not `pub`.
const CELL: &str = "module Cell(a: Electrical) {\n    pub signal mid: Electrical;\n    pub signal state: Bit<u8> = 0;\n    pub r: f64 = 2.0;\n    pub let e = r * 2.0;\n    hidden: f64 = 1.0;\n    signal inner: Electrical;\n}\n";

#[test]
fn instance_name_types_as_the_pub_item() {
    // AS-11 AC 1 to 4 (§8.2.8): `c.mid` is the child's node (a probe takes it), `c.state` the child's
    // carrier of `Bit<u8>` (read by `known_or`, it is a `u8`), `c.r` the child's param (an `f64`) and
    // `c.e` the child's `let` (the type of its value, an `f64`): each types as the item itself.
    let src = format!("{CELL}module Top(a: Electrical) {{\n    let c = Cell(a);\n    let z = c.r;\n    let w = c.e;\n}}\nanalog for Top {{ v(a) +> v(c.mid) + (c.state as f64) + z + w; }}");
    let design = CheckedSource::standard_design_of(&src);
    let types = Types::check(&design, "Top").unwrap_or_else(|d| panic!("{:?}", d.iter().map(|d| (&d.diagnostic.code, &d.diagnostic.message)).collect::<Vec<_>>()));
    let typed_as = |text: &str| -> Vec<Option<CheckedType>> { (0..design.expression_count()).map(|i| BodyExpressionId(i as u32)).filter(|e| src.get(design.expression_node(*e).span.range()) == Some(text) && matches!(design.expression_node(*e).kind, piperine_language::pom::BodyExpressionKind::Field { .. })).map(|e| types.value_type(e).cloned()).collect() };
    assert!(!typed_as("c.r").is_empty(), "the read of `c.r` is in the design");
    assert!(typed_as("c.r").iter().all(|t| *t == Some(CheckedType::F64)), "the param `r` reads as f64");
    assert!(typed_as("c.e").iter().all(|t| *t == Some(CheckedType::F64)), "the let `e` reads as f64");
    assert!(typed_as("c.mid").iter().all(|t| matches!(t, Some(CheckedType::Node(_)))), "the node `mid` reads as a node");
    assert!(typed_as("c.state").iter().all(|t| *t == Some(CheckedType::UnsignedInteger(8))), "the carrier `state` reads as its value, a u8");
}

#[test]
fn instance_name_of_an_item_that_is_not_pub_is_e0343() {
    // AS-11 AC 5 (§8.2.8): `hidden` is a param and `inner` a node of `Cell`, neither `pub`: each read
    // is `E0343` naming the item, at the item's name.
    for item in ["hidden", "inner"] {
        let src = format!("{CELL}module Top(a: Electrical) {{ let c = Cell(a); let z = c.{item}; }}");
        let design = Design::builder().source("top.msl", &src).build();
        let found: Vec<_> = design.diagnostics().iter().filter(|d| &*d.diagnostic.code == "E0343").collect();
        assert_eq!(found.len(), 1, "{item}: {:?}", design.diagnostics().iter().map(|d| (&d.diagnostic.code, &d.diagnostic.message)).collect::<Vec<_>>());
        assert_eq!(&src[found[0].diagnostic.span().range()], item, "the error is at the item's name");
        assert!(found[0].diagnostic.message.contains(&format!("`{item}`")), "{item}: it names the item: {}", found[0].diagnostic.message);
    }
}

#[test]
fn a_commit_to_a_childs_carrier_is_e0222() {
    // AS-11 AC 6 (§8.2.10): a parent never writes a child's drive: `c.state <- 1` in a reaction and the
    // definition `c.state = 1` are each `E0222` at the place, naming the carrier.
    for (item, behavior) in [("", "digital for Top { on at(1m) { c.state <- 1; } }"), ("c.state = 1;", "")] {
        let body = format!("{item}{behavior}");
        let src = format!("{CELL}module Top(a: Electrical) {{ let c = Cell(a); {item} }}\n{behavior}");
        let found = CheckedSource::standard_expected_diagnostics(&src);
        let codes: Vec<&str> = found.iter().map(|d| &*d.diagnostic.code).collect();
        assert_eq!(codes, ["E0222"], "{body}: {:?}", found.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
        assert_eq!(&src[found[0].diagnostic.span().range()], "c.state", "the error is at the place");
        assert!(found[0].diagnostic.message.contains("carrier of an instance"), "{body}: {}", found[0].diagnostic.message);
    }
}

#[test]
fn a_parent_may_drive_a_childs_pub_resolved_signal() {
    // RN-03 edge case (§5.2.2): a resolved carrier has several drivers, so a definition and a commit of `h.w` in the
    // parent are accepted, where a one-driver carrier is `E0222` (`a_commit_to_a_childs_carrier_is_e0222`)
    let nature = "nature Sum; impl Discrete<f64> for Sum {}\nimpl Resolve<f64> for Sum { fn resolve<const N: usize>(d: [f64; N]) -> f64 { d.iter().sum() } }\n";
    let holder = "module Holder(fed: Sum) { pub signal w: Sum; }\n";
    let accepted = format!("{nature}{holder}module Top() {{ signal s: Sum; let h = Holder(s); h.w = 2.0; }}\ndigital for Top {{ on at(1m) {{ h.w <- 3.0; }} }}");
    let design = CheckedSource::standard_design_of(&accepted);
    let checked = Types::check(&design, "Top");
    assert!(checked.is_ok(), "a drive of `h.w` is accepted: {:?}", checked.err().map(|found| found.iter().map(|d| (d.diagnostic.code.to_string(), d.diagnostic.message.clone())).collect::<Vec<_>>()));
}

#[test]
fn inflow_of_a_node_that_is_not_a_port_is_e0243() {
    // AS-13 AC 4 (§6 rule 5): `inflow()` measures the flow entering the module at a port of a nature with
    // `flow`; an internal node `x` is no port: `E0243` at the call.
    let src = "module Top(a: Electrical) { signal x: Electrical; }\nanalog for Top { v(a) +> x.inflow(); }";
    let found = CheckedSource::standard_expected_diagnostics(src);
    let codes: Vec<&str> = found.iter().map(|d| &*d.diagnostic.code).collect();
    assert_eq!(codes, ["E0243"], "{:?}", found.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
    assert_eq!(&src[found[0].diagnostic.span().range()], "x.inflow()", "the error is at the call");
}

#[test]
fn inflow_on_the_left_of_a_contribution_is_e0410() {
    // AS-13 AC 5: `p.inflow()` is a value, not a branch quantity: on the left of `+>` it is `E0410`.
    let src = "module Top(a: Electrical) {}\nanalog for Top { a.inflow() +> 1.0; }";
    let found = CheckedSource::standard_expected_diagnostics(src);
    let codes: Vec<&str> = found.iter().map(|d| &*d.diagnostic.code).collect();
    assert_eq!(codes, ["E0410"], "{:?}", found.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
}

#[test]
fn changed_and_prev_of_a_param_type_as_an_event_and_the_params_type() {
    // AS-14 (§5.3.1): `r.changed()` is an `Event`, an event position takes it, and `r.prev()` is the
    // param's own type: an `f64`, not flagged, so an `analog` block may add it to a probe.
    let src = "module Top(a: Electrical) { r: f64 = 2.0; }\nanalog for Top { v(a) +> r.prev(); }\ndigital for Top { on r.changed() { emit(\"c\", p: r.prev()); } }";
    let design = CheckedSource::standard_design_of(src);
    let types = Types::check(&design, "Top").unwrap_or_else(|d| panic!("{:?}", d.iter().map(|d| (&d.diagnostic.code, &d.diagnostic.message)).collect::<Vec<_>>()));
    let typed_as = |text: &str| -> Vec<Option<CheckedType>> { (0..design.expression_count()).map(|i| BodyExpressionId(i as u32)).filter(|e| src.get(design.expression_node(*e).span.range()) == Some(text) && types.value_type(*e).is_some()).map(|e| types.value_type(e).cloned()).collect() };
    assert!(typed_as("r.changed()").iter().all(|t| *t == Some(CheckedType::Event)), "an event");
    assert!(!typed_as("r.prev()").is_empty() && typed_as("r.prev()").iter().all(|t| *t == Some(CheckedType::F64)), "the param's type");
}

#[test]
fn an_initial_value_that_reads_a_carrier_is_e0210() {
    // AS-15 AC 3 (§5.1.5): an initial value is over params and constants: a carrier or a probe in it is
    // `E0210` at the read, for a node and for a carrier alike; a param is accepted.
    for (init, read) in [("signal a: Electrical = c;", "c"), ("signal b: Bit<f64> = c;", "c"), ("signal a: Electrical = v(x);", "v(x)")] {
        let src = format!("module Top(in c: Bit<f64>, x: Electrical) {{ {init} }}");
        let found = CheckedSource::standard_expected_diagnostics(&src);
        let codes: Vec<&str> = found.iter().map(|d| &*d.diagnostic.code).collect();
        assert_eq!(codes, ["E0210"], "{init}: {:?}", found.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
        assert!(src.get(found[0].diagnostic.span().range()).is_some_and(|t| t.contains(read)), "{init}: the error is at the read of `{read}`");
    }
    for init in ["signal a: Electrical = k0;", "signal b: Bit<f64> = k0 * 2.0;"] {
        let src = format!("module Top() {{ k0: f64 = 1.0; {init} }}");
        Types::check(&CheckedSource::standard_design_of(&src), "Top").unwrap_or_else(|d| panic!("{init}: {:?}", d.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>()));
    }
}

#[test]
fn an_attribute_a1_does_not_list_is_e0904() {
    // A.1: an attribute outside the table is `E0904`, `#[cfg]` and `#[allow]` included.
    for attribute in ["#[cfg(test)]", "#[allow(dead_code)]", "#[inline]"] {
        let src = format!("{attribute}\nmodule Top() {{ }}");
        let d = CheckedSource::standard_expected_diagnostics(&src);
        assert_eq!(d.iter().map(|d| d.diagnostic.code.to_string()).collect::<Vec<_>>(), ["E0904"], "{attribute}");
        assert!(d[0].diagnostic.message.contains(&attribute[2..attribute.find('(').unwrap_or(attribute.len() - 1)]), "{}", d[0].diagnostic.message);
    }
}

#[test]
fn a_listed_attribute_on_the_wrong_item_is_e0904() {
    // A.1: `#[link]` is for an `extern` module, `#[repr(uN)]` for an `enum`, `#[derive]` for a type.
    for (attribute, item) in [("#[link(\"x.osdi\")]", "fn f() { }"), ("#[repr(u2)]", "struct S { x: f64 }"), ("#[derive(Repr)]", "fn g() { }")] {
        let src = format!("{attribute}\n{item}\nmodule Top() {{ }}");
        let d = CheckedSource::standard_expected_diagnostics(&src);
        assert_eq!(d.iter().map(|d| d.diagnostic.code.to_string()).collect::<Vec<_>>(), ["E0904"], "{attribute}");
        assert!(d[0].diagnostic.message.contains("A.1 allows it only on"), "{}", d[0].diagnostic.message);
    }
}

#[test]
fn an_attribute_on_a_match_arm_is_checked() {
    // B.3.7 and A.4 rule 1: the attributes of a `match` arm go through the check a declaration's and a statement's do: one A.1 does
    // not list, and one whose row names no arm (`#[inline]`, `#[derive]`), is `E0904`; a doc comment or `#[doc]` on an arm is clean
    for attribute in ["#[bogus]", "#[inline]", "#[derive(Repr)]"] {
        let src = format!("fn f(a: i32) -> f64 {{ match a {{ {attribute} 0 => 1.0, _ => 2.0 }} }}\nmodule Top() {{ let v = f(0); }}");
        let found = CheckedSource::standard_expected_diagnostics(&src);
        assert_eq!(found.iter().map(|d| d.diagnostic.code.to_string()).collect::<Vec<_>>(), ["E0904"], "{attribute}");
        let named = if attribute.starts_with("#[derive") { "sits on an arm of a `match`" } else { "is not one A.1 lists" };
        assert!(found[0].diagnostic.message.contains(named), "{}", found[0].diagnostic.message);
    }
    for written in ["#[doc = \"x\"]", "/// x"] {
        let src = format!("fn f(a: i32) -> f64 {{ match a {{ {written}\n 0 => 1.0, _ => 2.0 }} }}\nmodule Top() {{ let v = f(0); }}");
        CheckedSource::assert_standard_top_clean(&src, "Top");
    }
}

#[test]
fn an_attribute_other_than_stage_on_a_parameter_is_e0904() {
    // A.1, B.3.6: a parameter takes `#[stage(S)]` alone, and only on an `extern "intrinsic"` item; any other attribute
    // on a parameter is `E0904` (a doc comment there is `E0900`, at parse).
    for attribute in ["#[inline]", "#[stage(param)]", "#[doc = \"x\"]"] {
        let src = format!("fn f({attribute} x: f64) -> f64 {{ x }}\nmodule Top() {{ }}");
        let codes = CheckedSource::standard_expected_diagnostics(&src).iter().map(|d| d.diagnostic.code.to_string()).collect::<Vec<_>>();
        assert_eq!(codes, ["E0904"], "{attribute}");
    }
}

#[test]
fn an_attribute_other_than_stage_on_a_port_is_e0904() {
    // A.1, B.3.6: a port of a module that is not `extern "intrinsic"` takes no `#[stage(S)]`, and no attribute but `#[doc]`.
    for attribute in ["#[inline]", "#[stage(param)]"] {
        let src = format!("module Top({attribute} x: Electrical) {{ }}");
        let codes = CheckedSource::standard_expected_diagnostics(&src).iter().map(|d| d.diagnostic.code.to_string()).collect::<Vec<_>>();
        assert_eq!(codes, ["E0904"], "{attribute}");
    }
}

#[test]
fn doc_stands_where_a_doc_comment_attaches() {
    // A.1, A.4 rule 1: `#[doc]` and `///` stand on a port, a struct field and an enum variant alike; a function parameter takes neither.
    for written in ["#[doc = \"x\"]", "/// x"] {
        let src = format!("struct S {{ {written}\n a: f64 }}\nenum E {{ {written}\n A, B }}\nmodule Top({written}\n x: Electrical) {{ }}");
        CheckedSource::assert_standard_top_clean(&src, "Top");
    }
}
