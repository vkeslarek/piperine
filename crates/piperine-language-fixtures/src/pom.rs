//! Helpers shared by the `pom_*` targets (`#[path]`-included, never a target
//! itself): build a design from one source text, list its diagnostic codes.

use piperine_language::pom::{Design, DesignBuilder, StandardLibrary};

/// A design built from one source text and the codes of its diagnostics.
pub struct PomSource;

impl PomSource {
    /// A design of one in-memory root file named `top.msl`, over a standard library of the primitives alone (the
    /// declarations [`PomSource::primitives`] reads from `std/core.msl`, re-exported by the prelude): the targets that use
    /// it test lowering, resolution and structure, not the library's content.
    pub fn build(src: &str) -> Design {
        PomSource::primitive_library(Design::builder()).source("top.msl", src).build()
    }

    /// The [`PomSource::primitives`] as the inline namespace `core` of a library's root file (`pub mod core { .. }`), for a
    /// test library whose files are counted or named.
    pub fn inline_core() -> String {
        format!("pub mod core {{\n{}}}\n", PomSource::primitives())
    }

    /// `builder` with the smallest standard library a model can name a type in: a prelude that re-exports the
    /// [`PomSource::primitives`] of its namespace `core`, and nothing else.
    pub fn primitive_library(builder: DesignBuilder) -> DesignBuilder {
        builder.std_source("lib.msl", "pub mod prelude;\npub mod core;\n").std_source("core.msl", PomSource::primitives()).std_source("prelude.msl", "pub use crate::core::*;\n")
    }

    /// The declarations of `std/core.msl` that name the primitives, each with its doc comment: the intrinsic structs
    /// (`bool`, `str`, `Event`, `UInt`, `Int`, `Float`) and the bounds `Nature` and `Fn`. A name a model writes resolves to
    /// a declaration, so a test library that has no `std/core.msl` holds these to write `f64` or `T: Nature`.
    pub fn primitives() -> String {
        let core = StandardLibrary::file("std/core.msl").expect("the embedded library declares its core");
        let is_primitive = |line: &str| line.starts_with("pub extern \"intrinsic\" struct ") || line == "pub extern \"intrinsic\" trait Nature {}" || line == "pub extern \"intrinsic\" trait Fn {}";
        let lines: Vec<&str> = core.lines().collect();
        let mut text = String::new();
        for index in (0..lines.len()).filter(|index| is_primitive(lines[*index])) {
            let docs = lines[..index].iter().rev().take_while(|earlier| earlier.starts_with("///")).count();
            for doc in &lines[index - docs..=index] {
                text.push_str(doc);
                text.push('\n');
            }
            text.push('\n');
        }
        text
    }

    /// [`PomSource::primitives`] and `Discrete` of `std/core.msl`, the supertrait of the library's `Resolve`: the core of a test
    /// library that declares the library traits and no `std/core.msl`.
    pub fn primitives_under_traits() -> String {
        let core = StandardLibrary::file("std/core.msl").expect("the embedded library declares its core");
        let discrete = core.lines().find(|line| line.starts_with("pub trait Discrete<")).expect("the core declares `Discrete`");
        format!("{}{discrete}\n", PomSource::primitives())
    }

    /// The same, over a standard library of the library traits, the `Option` their signatures name and the methods of the
    /// numbers, the arrays, ranges and iterators (`std/traits.msl`, `std/option.msl`, `std/numbers.msl` and
    /// `std/sequences.msl`, re-exported by the prelude with `Option`'s variants, beside [`PomSource::primitives`]): a source that names `Repr`, `PartialEq` or
    /// another library trait in a bound, a derive or an `impl`, writes an `Option` or calls a method of Appendix H
    /// (`x.sqrt()`, `a.iter()`).
    pub fn with_traits(src: &str) -> Design {
        let traits = StandardLibrary::file("std/traits.msl").expect("the embedded library declares its traits");
        let option = StandardLibrary::file("std/option.msl").expect("the embedded library declares `Option`");
        let numbers = StandardLibrary::file("std/numbers.msl").expect("the embedded library declares the methods of the numbers");
        let sequences = StandardLibrary::file("std/sequences.msl").expect("the embedded library declares the sequences");
        Design::builder()
            .std_source("lib.msl", "pub mod prelude;\npub mod traits;\npub mod option;\npub mod numbers;\npub mod sequences;\npub mod core;\n")
            .std_source("traits.msl", traits)
            .std_source("option.msl", option)
            .std_source("numbers.msl", numbers)
            .std_source("sequences.msl", sequences)
            .std_source("core.msl", PomSource::primitives_under_traits())
            .std_source("prelude.msl", "pub use crate::traits::*;\npub use crate::option::*;\npub use crate::option::Option::*;\npub use crate::sequences::*;\npub use crate::numbers::*;\npub use crate::core::*;\n")
            .source("top.msl", src)
            .build()
    }

    /// The same, over a standard library of the library traits, `Option`, the methods of Appendix H and the core primitives
    /// and the carriers (`std/traits.msl`, `std/option.msl`, `std/numbers.msl`, `std/sequences.msl`, `std/core.msl` and
    /// `std/carriers.msl`, re-exported by the prelude): a source that calls `now()`, `temperature()`, `potential(a, b)`,
    /// `ddx` or another core function of §14, reads `ddt` or another function over a carrier, places `noise` or another core module, reads `settle`, names
    /// `Analysis`, or writes a nature over the quantities of `std` and reads it with `v` or `i`.
    pub fn with_core(src: &str) -> Design {
        PomSource::core_library(Design::builder(), "").source("top.msl", src).build()
    }

    /// `builder` over the standard library of [`PomSource::with_core`], its `lib.msl` ending with `items`: a test that
    /// gives the root crate its own files, or puts an item of its own in `std`.
    pub fn core_library(builder: DesignBuilder, items: &str) -> DesignBuilder {
        let traits = StandardLibrary::file("std/traits.msl").expect("the embedded library declares its traits");
        let option = StandardLibrary::file("std/option.msl").expect("the embedded library declares `Option`");
        let numbers = StandardLibrary::file("std/numbers.msl").expect("the embedded library declares the methods of the numbers");
        let sequences = StandardLibrary::file("std/sequences.msl").expect("the embedded library declares the sequences");
        let core = StandardLibrary::file("std/core.msl").expect("the embedded library declares its core functions");
        let carriers = StandardLibrary::file("std/carriers.msl").expect("the embedded library declares its carriers");
        builder
            .std_source("lib.msl", format!("pub mod prelude;\npub mod traits;\npub mod option;\npub mod numbers;\npub mod sequences;\npub mod core;\npub mod carriers;\n{items}"))
            .std_source("traits.msl", traits)
            .std_source("option.msl", option)
            .std_source("numbers.msl", numbers)
            .std_source("sequences.msl", sequences)
            .std_source("core.msl", core)
            .std_source("carriers.msl", carriers)
            .std_source("prelude.msl", "pub use crate::traits::*;\npub use crate::option::*;\npub use crate::option::Option::*;\npub use crate::sequences::*;\npub use crate::numbers::*;\npub use crate::core::*;\npub use crate::core::solve::*;\npub use crate::core::analog::*;\npub use crate::core::structure::*;\npub use crate::carriers::*;\n")
    }

    /// The code of every diagnostic of the design, in order.
    pub fn codes(design: &Design) -> Vec<String> {
        design.diagnostics().iter().map(|d| d.diagnostic.code.to_string()).collect()
    }
}

