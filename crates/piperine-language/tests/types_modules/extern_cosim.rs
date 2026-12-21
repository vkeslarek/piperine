//! Scope: the ports of an `extern "cosim"` module (Part III §8.5.11, `mcu-cosim` T3): each is a carrier of a one-driver
//! discrete nature, an array of them, or a bundle all of whose leaves are such (D9), `in` or `out`; any other is `E0374` at
//! the port's type. A `"cosim"` module is placed as an ordinary module.

use piperine_language_fixtures::checked::CheckedSource;

/// The sources of this module.
struct CosimSources;

impl CosimSources {
    /// The `E0374` diagnostics of `src`, each as the text it points at and its message.
    fn e0374(src: &str) -> Vec<(String, String)> {
        let found = CheckedSource::standard_expected_diagnostics(src);
        found.iter().filter(|d| d.diagnostic.code == "E0374").map(|d| (CheckedSource::snippet(src, d).to_string(), d.diagnostic.message.clone())).collect()
    }
}

#[test]
fn port_kind_outside_the_abi_is_e0374() {
    // an `Electrical` port: a node, no carrier
    let node = "#[link(\"lib/libx.so\")]\nextern \"cosim\" module X(p: Electrical) { }\nmodule Top() { signal a: Electrical; let x = X(a); }";
    let found = CosimSources::e0374(node);
    assert_eq!(found.len(), 1, "one E0374: {found:?}");
    assert_eq!(found[0].0, "Electrical", "at the port's type");
    assert!(found[0].1.starts_with("the port `p` is no carrier: ") && found[0].1.contains("§8.5.11"), "{}", found[0].1);
    // a port with no direction that an ordinary module may have: a carrier of a resolved nature, which many modules drive
    let line = "nature Line; impl Discrete<Driven> for Line {}\nimpl Resolve<Driven> for Line { fn resolve<const N: usize>(d: [Driven; N]) -> Driven { Driven::strongest(d) } }\n";
    let resolved = format!("{line}#[link(\"lib/libx.so\")]\nextern \"cosim\" module X(s: Line) {{ }}\nmodule Top() {{ signal w: Line; let x = X(w); }}");
    let found = CosimSources::e0374(&resolved);
    assert_eq!(found.len(), 1, "one E0374: {found:?}");
    assert_eq!(found[0].0, "Line");
    assert!(found[0].1.starts_with("the port `s` is a carrier of a nature that is not one-driver discrete: "), "{}", found[0].1);
    // a discrete port with no direction is `E0310` of §8.1.5 at its type, the one diagnostic of that construct
    let undirected = "#[link(\"lib/libx.so\")]\nextern \"cosim\" module X(a: Bit<u8>) { }\nmodule Top() { signal s: Bit<u8> = 0; let x = X(s); }";
    let found = CheckedSource::standard_expected_diagnostics(undirected);
    let at_type: Vec<&str> = found.iter().filter(|d| CheckedSource::snippet(undirected, d) == "Bit<u8>").map(|d| d.diagnostic.code.as_ref()).collect();
    assert_eq!(at_type, ["E0310"], "one diagnostic at the port's type, the rule every module follows: {found:?}");
    // a bundle with one continuous leaf: the error names the leaf
    let mixed = "struct Mixed { out d: Bit<u8>, pad: Electrical }\n#[link(\"lib/libx.so\")]\nextern \"cosim\" module X(io: Mixed) { }\nmodule Top() { signal m: Mixed; let x = X(m); }";
    let found = CosimSources::e0374(mixed);
    assert_eq!(found.len(), 1, "one E0374: {found:?}");
    assert_eq!(found[0].0, "Mixed", "at the bundle port's type");
    assert!(found[0].1.starts_with("the field `pad` of the bundle port `io` is no carrier: "), "{}", found[0].1);
    // an array of arrays of carriers
    let nested = "#[link(\"lib/libx.so\")]\nextern \"cosim\" module X(out a: [[Bit<u8>; 2]; 2]) { }\nmodule Top() { signal s: [[Bit<u8>; 2]; 2]; let x = X(s); }";
    let found = CosimSources::e0374(nested);
    assert_eq!(found.len(), 1, "one E0374: {found:?}");
    assert!(found[0].1.starts_with("the port `a` is an array of arrays: "), "{}", found[0].1);
}

#[test]
fn bundle_of_directed_discrete_leaves_is_accepted() {
    // D9: a bundle of directed one-driver leaves (arrays and a nested bundle among them), seen as a producer or through
    // `flip`, beside a plain `out` port and a listed param; placed as an ordinary module, it checks clean
    let src = "\
struct Inner { out a: Bit<u8> = 0, in b: Bit<u32> = 0 }
struct Io { out drive: [Bit<u8>; 16] = [2; 16], in level: [Bit<u8>; 16] = [0; 16], inner: Inner }
#[link(\"lib/libcore.so\")]
extern \"cosim\" module Core(io: Io, out x: Bit<u8> = 0) { cost: f64 = 1.0; }
#[link(\"lib/libcore.so\", model = \"mirror\")]
extern \"cosim\" module Mirror(io: flip Io) { }
module Top() { signal io: Io; signal x: Bit<u8>; let core = Core(io, x) { cost: 2.0 }; let mirror = Mirror(io); }
";
    CheckedSource::assert_standard_top_clean(src, "Top");
}
