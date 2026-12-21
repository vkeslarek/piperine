//! Scope: an `extern "cosim"` module at elaboration (Part III §8.5.7 to §8.5.11, `mcu-cosim` T4 and T5): its `#[link]`
//! resolved against the directory of the declaring source (`LinkTarget`, §8.5.9), a missing link or a relative one in a
//! source with no directory `E0372`.

use std::path::Path;

use piperine_language::elaboration::{Elaborator, LinkFault, LinkTarget};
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
    assert_eq!(LinkTarget::of(&design, CosimDesign::module(&design, "Core")), Err(LinkFault::Missing));
    let found: Vec<_> = CosimDesign::elaboration_errors(&design, absent).into_iter().filter(|(code, _, _)| code == "E0372").collect();
    assert_eq!(found.len(), 1, "one E0372: {found:?}");
    assert!(found[0].1.starts_with("the extern module `Core` has no `#[link(\"file\")]`"), "{}", found[0].1);
    assert!(found[0].2.starts_with("extern \"cosim\" module Core"), "at the module: {}", found[0].2);
    // a relative path in a source with no directory: E0372 at the `#[link]`, naming the path; the working directory is never read
    let relative = "#[link(\"lib/libcore.so\")]\nextern \"cosim\" module Core(out b: Bit<u8> = 0) { }\nmodule Top() { signal s: Bit<u8>; let c = Core(s); }\n";
    let design = CosimDesign::at("top.msl", relative);
    assert_eq!(LinkTarget::of(&design, CosimDesign::module(&design, "Core")), Err(LinkFault::NoDirectory { path: "lib/libcore.so".into() }));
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
    assert_eq!(LinkTarget::of(&design, CosimDesign::module(&design, "Core")), Err(LinkFault::UnknownArgument { written: "name = ..".into() }));
    let empty = "#[link(model = \"x\")]\nextern \"cosim\" module Core(out b: Bit<u8> = 0) { }\nmodule Top() { signal s: Bit<u8>; let c = Core(s); }\n";
    let design = CosimDesign::at("/designs/top.msl", empty);
    assert_eq!(LinkTarget::of(&design, CosimDesign::module(&design, "Core")), Err(LinkFault::NoFile));
}
