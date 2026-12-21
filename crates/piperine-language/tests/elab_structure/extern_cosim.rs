//! Scope: an `extern "cosim"` module at elaboration (Part III §8.5.7 to §8.5.11): its `#[link]`
//! resolved against the directory of the declaring source (`LinkTarget`, §8.5.9), a missing link or a relative one in a
//! source with no directory `E0372`; the module lowered into an external body, a bundle port flattened into its leaves in
//! field order and each listed param with its default.

use std::path::Path;

use piperine_ir::{CarrierRole, ExternalAbi, Ir, IrReal, TypeConstant, ValueType};
use piperine_language::elaboration::{Elaborator, ExternalLinkFault, LinkTarget};
use piperine_language::pom::{DeclarationId, Design, Reflect};

/// The designs of this module, each a virtual source at a path.
struct CosimDesign;

impl CosimDesign {
    /// The design of `src`, a virtual source at `path`, over the embedded standard library.
    fn at(path: &str, src: &str) -> Design {
        let design = Design::builder().source(path, src).build();
        assert!(design.diagnostics().is_empty(), "{:?}", design.diagnostics());
        design
    }

    /// The module named `name`.
    fn module(design: &Design, name: &str) -> DeclarationId {
        design.declarations().into_iter().find(|decl| decl.name() == Some(name)).unwrap_or_else(|| panic!("no item `{name}`")).id()
    }

    /// The `Ir` of elaborating `Top` of `design`, which must elaborate.
    fn elaborated(design: &Design) -> Ir {
        Elaborator::new(design).run("Top").unwrap_or_else(|found| panic!("the design elaborates: {:?}", found.iter().map(|d| (&d.diagnostic.code, &d.diagnostic.message)).collect::<Vec<_>>()))
    }

    /// The `(code, message, text at the span)` of each diagnostic of elaborating `Top` of `design`, from `src`.
    fn elaboration_errors(design: &Design, src: &str) -> Vec<(String, String, String)> {
        match Elaborator::new(design).run("Top") {
            Ok(_) => Vec::new(),
            Err(found) => found.iter().map(|d| (d.diagnostic.code.to_string(), d.diagnostic.message.clone(), src.get(d.diagnostic.span().range()).unwrap_or("").to_string())).collect(),
        }
    }
}

#[test]
fn link_path_resolves_against_the_declaring_directory() {
    // §8.5.9: a relative path is relative to the source file that declares the module; an absolute one is taken as it is;
    // `model` is the one key
    let src = "\
#[link(\"lib/libblink.so\", model = \"mcu\")]
extern \"cosim\" module Blink(out b: Bit<u8> = 0) { }
#[link(\"/opt/firmware/libplain.so\")]
extern \"cosim\" module Plain(out b: Bit<u8> = 0) { }
#[link(\"../shared/libup.so\")]
extern \"cosim\" module Up(out b: Bit<u8> = 0) { }
module Top() { signal a: Bit<u8>; signal b: Bit<u8>; signal c: Bit<u8>; let x = Blink(a); let y = Plain(b); let z = Up(c); }
";
    let design = CosimDesign::at("/designs/bench/top.msl", src);
    let blink = LinkTarget::of(&design, CosimDesign::module(&design, "Blink")).expect("the link resolves");
    assert_eq!(blink.library(), Path::new("/designs/bench/lib/libblink.so"), "relative to the directory of the declaring source");
    assert_eq!(blink.model(), Some("mcu"));
    let plain = LinkTarget::of(&design, CosimDesign::module(&design, "Plain")).expect("the link resolves");
    assert_eq!(plain.library(), Path::new("/opt/firmware/libplain.so"), "an absolute path is taken as it is");
    assert_eq!(plain.model(), None, "a link with no `model` names none");
    let up = LinkTarget::of(&design, CosimDesign::module(&design, "Up")).expect("the link resolves");
    assert_eq!(up.library(), Path::new("/designs/bench/../shared/libup.so"), "a `..` is joined as written, never normalised against the disk");
}

#[test]
fn missing_link_is_e0372() {
    // §8.5.9: `#[link]` is required (E0372 at the module)
    let absent = "extern \"cosim\" module Core(out b: Bit<u8> = 0) { }\nmodule Top() { signal s: Bit<u8>; let c = Core(s); }\n";
    let design = CosimDesign::at("/designs/top.msl", absent);
    assert_eq!(LinkTarget::of(&design, CosimDesign::module(&design, "Core")), Err(ExternalLinkFault::Missing));
    let found: Vec<_> = CosimDesign::elaboration_errors(&design, absent).into_iter().filter(|(code, _, _)| code == "E0372").collect();
    assert_eq!(found.len(), 1, "one E0372: {found:?}");
    assert!(found[0].1.starts_with("the extern module `Core` has no `#[link(\"file\")]`"), "{}", found[0].1);
    assert!(found[0].2.starts_with("extern \"cosim\" module Core"), "at the module: {}", found[0].2);
    // a relative path in a source with no directory: E0372 at the `#[link]`, naming the path; the working directory is never read
    let relative = "#[link(\"lib/libcore.so\")]\nextern \"cosim\" module Core(out b: Bit<u8> = 0) { }\nmodule Top() { signal s: Bit<u8>; let c = Core(s); }\n";
    let design = CosimDesign::at("top.msl", relative);
    assert_eq!(LinkTarget::of(&design, CosimDesign::module(&design, "Core")), Err(ExternalLinkFault::NoDirectory { path: "lib/libcore.so".into() }));
    let found: Vec<_> = CosimDesign::elaboration_errors(&design, relative).into_iter().filter(|(code, _, _)| code == "E0372").collect();
    assert_eq!(found.len(), 1, "one E0372: {found:?}");
    assert!(found[0].1.contains("`lib/libcore.so`") && found[0].1.contains("no directory"), "{}", found[0].1);
    assert_eq!(found[0].2, "#[link(\"lib/libcore.so\")]", "at the `#[link]`");
    // an absolute path needs no directory
    let absolute = "#[link(\"/opt/libcore.so\")]\nextern \"cosim\" module Core(out b: Bit<u8> = 0) { }\nmodule Top() { signal s: Bit<u8>; let c = Core(s); }\n";
    let design = CosimDesign::at("top.msl", absolute);
    assert!(LinkTarget::of(&design, CosimDesign::module(&design, "Core")).is_ok());
    // a link with another key, or with no file
    let keyed = "#[link(\"/opt/libcore.so\", name = \"x\")]\nextern \"cosim\" module Core(out b: Bit<u8> = 0) { }\nmodule Top() { signal s: Bit<u8>; let c = Core(s); }\n";
    let design = CosimDesign::at("/designs/top.msl", keyed);
    assert_eq!(LinkTarget::of(&design, CosimDesign::module(&design, "Core")), Err(ExternalLinkFault::UnknownArgument { written: "name = ..".into() }));
    let empty = "#[link(model = \"x\")]\nextern \"cosim\" module Core(out b: Bit<u8> = 0) { }\nmodule Top() { signal s: Bit<u8>; let c = Core(s); }\n";
    let design = CosimDesign::at("/designs/top.msl", empty);
    assert_eq!(LinkTarget::of(&design, CosimDesign::module(&design, "Core")), Err(ExternalLinkFault::NoFile));
    // an empty file names none: it would resolve to the source's directory
    let blank = "#[link(\"\")]\nextern \"cosim\" module Core(out b: Bit<u8> = 0) { }\nmodule Top() { signal s: Bit<u8>; let c = Core(s); }\n";
    let design = CosimDesign::at("/designs/top.msl", blank);
    assert_eq!(LinkTarget::of(&design, CosimDesign::module(&design, "Core")), Err(ExternalLinkFault::NoFile));
    let found: Vec<_> = CosimDesign::elaboration_errors(&design, blank).into_iter().filter(|(code, _, _)| code == "E0372").collect();
    assert_eq!(found.len(), 1, "one E0372: {found:?}");
    assert!(found[0].1.starts_with("the `#[link]` of `Core` names no file"), "{}", found[0].1);
    assert_eq!(found[0].2, "#[link(\"\")]", "at the `#[link]`");
    // two links: one E0372 at the second, naming both files; neither is bound
    let twice = "#[link(\"a.so\")]\n#[link(\"b.so\")]\nextern \"cosim\" module Core(out b: Bit<u8> = 0) { }\nmodule Top() { signal s: Bit<u8>; let c = Core(s); }\n";
    let design = CosimDesign::at("/designs/top.msl", twice);
    assert_eq!(LinkTarget::of(&design, CosimDesign::module(&design, "Core")), Err(ExternalLinkFault::Repeated { first: "a.so".into(), second: "b.so".into() }));
    let found: Vec<_> = CosimDesign::elaboration_errors(&design, twice).into_iter().filter(|(code, _, _)| code == "E0372").collect();
    assert_eq!(found.len(), 1, "one E0372: {found:?}");
    assert_eq!(found[0].1, "the extern module `Core` has two `#[link]`s, `a.so` and `b.so`: one module runs from one library (§8.5.9)");
    assert_eq!(found[0].2, "#[link(\"b.so\")]", "at the second `#[link]`");
}

#[test]
fn bundle_port_flattens_in_field_order() {
    // §8.5.11 (D9), §7 rule 14: a bundle port stands for its leaves in field order, a nested bundle's leaves in its place,
    // each `in` or `out` as the view gives it, an array leaf one array carrier; a plain port follows in port order
    let src = "\
struct Inner { out a: Bit<u8> = 0, in b: Bit<u32> = 0 }
struct Io { out drive: [Bit<u8>; 16] = [2; 16], in level: [Bit<u8>; 16] = [0; 16], inner: Inner, out dac: [Bit<u32>; 2] = [0; 2] }
#[link(\"lib/libcore.so\", model = \"mcu\")]
extern \"cosim\" module Core(io: Io, out x: Bit<u8> = 7) { }
module Top() { signal io: Io; signal x: Bit<u8>; let core = Core(io, x); }
";
    let design = CosimDesign::at("/designs/bench/top.msl", src);
    let ir = CosimDesign::elaborated(&design);
    assert_eq!(ir.check(), vec![], "the IR checks clean");
    let body = ir.bodies().find(|body| body.name() == "Core").expect("the body of `Core`");
    let external = body.external().expect("the body is an external body");
    assert_eq!(external.abi, ExternalAbi::Cosim);
    assert_eq!(external.library, Path::new("/designs/bench/lib/libcore.so"), "the resolved library");
    assert_eq!(external.model.as_deref(), Some("mcu"));
    let carriers: Vec<(&str, CarrierRole, ValueType, Option<u64>, Option<TypeConstant>)> =
        body.carriers().iter().map(|carrier| (carrier.name.as_str(), carrier.role.clone(), carrier.value_type.clone(), carrier.count, carrier.initial_value)).collect();
    let roles: Vec<(&str, CarrierRole, Option<u64>)> = carriers.iter().map(|(name, role, _, count, _)| (*name, role.clone(), *count)).collect();
    assert_eq!(
        roles,
        [
            ("io.drive", CarrierRole::Out, Some(16)),
            ("io.level", CarrierRole::In, Some(16)),
            ("io.inner.a", CarrierRole::Out, None),
            ("io.inner.b", CarrierRole::In, None),
            ("io.dac", CarrierRole::Out, Some(2)),
            ("x", CarrierRole::Out, None),
        ],
        "the leaves in field order, the nested bundle's in its place, then the plain port"
    );
    assert_eq!(carriers[0].2, ValueType::UnsignedInteger(8), "a `Bit<u8>` leaf carries a `u8`");
    assert_eq!(carriers[3].2, ValueType::UnsignedInteger(32), "a `Bit<u32>` leaf carries a `u32`");
    assert_eq!(carriers[5].4, Some(TypeConstant::Integer(7)), "an `out` port keeps its initial value");
    assert!(body.analog().is_none() && body.children().is_empty() && body.nodes().is_empty(), "an external body has no behavior, child or node");
}

#[test]
fn listed_params_are_lowered_with_their_defaults() {
    // §8.5.10, EXT-11: each param the body lists is a param of the external body, in order, with its type and default
    let src = "\
#[link(\"/opt/libcore.so\")]
extern \"cosim\" module Core(out x: Bit<u8> = 0) { call_cost: f64 = 1u; loop_cost: f64 = 2u; watchdog: f64; bits: u8 = 12; }
module Top() { signal x: Bit<u8>; let core = Core(x) { watchdog: 10.0, call_cost: 3u }; }
";
    let design = CosimDesign::at("/designs/top.msl", src);
    let ir = CosimDesign::elaborated(&design);
    let body = ir.bodies().find(|body| body.name() == "Core").expect("the body of `Core`");
    assert_eq!(body.external().map(|external| external.model.clone()), Some(None), "an external body with no model");
    let params: Vec<(&str, ValueType, Option<TypeConstant>)> = body.params().iter().map(|param| (param.name.as_str(), param.value_type.clone(), param.default)).collect();
    assert_eq!(
        params,
        [
            ("call_cost", ValueType::F64, Some(TypeConstant::Real(IrReal::new(1e-6)))),
            ("loop_cost", ValueType::F64, Some(TypeConstant::Real(IrReal::new(2e-6)))),
            ("watchdog", ValueType::F64, None),
            ("bits", ValueType::UnsignedInteger(8), Some(TypeConstant::Integer(12))),
        ],
        "the listed params in order, each with its type and default"
    );
    let core = ir.instances().find(|instance| instance.path() == "Top.core").expect("the instance `Top.core`");
    assert_eq!(core.body().name(), "Core", "the placement binds the external body");
}
