//! Helpers shared by the `pom_*` targets (`#[path]`-included, never a target
//! itself): build a design from one source text, list its diagnostic codes.

use piperine_language::pom::{Design, DesignBuilder, StandardLibrary};

/// A design built from one source text and the codes of its diagnostics.
pub struct PomSource;

impl PomSource {
    /// A design of one in-memory root file named `top.msl`, over an empty standard library: the
    /// targets that use it test lowering, resolution and structure, not the library's content.
    pub fn build(src: &str) -> Design {
        Design::builder().std_source("lib.msl", "pub mod prelude;\n").std_source("prelude.msl", "").source("top.msl", src).build()
    }

    /// The same, over a standard library of the library traits, the `Option` their signatures name and the methods of the
    /// numbers, the arrays, ranges and iterators (`std/traits.msl`, `std/option.msl`, `std/numbers.msl` and
    /// `std/sequences.msl`, re-exported by the prelude with `Option`'s variants): a source that names `Repr`, `PartialEq` or
    /// another library trait in a bound, a derive or an `impl`, writes an `Option` or calls a method of Appendix H
    /// (`x.sqrt()`, `a.iter()`).
    pub fn with_traits(src: &str) -> Design {
        let traits = StandardLibrary::file("std/traits.msl").expect("the embedded library declares its traits");
        let option = StandardLibrary::file("std/option.msl").expect("the embedded library declares `Option`");
        let numbers = StandardLibrary::file("std/numbers.msl").expect("the embedded library declares the methods of the numbers");
        let sequences = StandardLibrary::file("std/sequences.msl").expect("the embedded library declares the sequences");
        Design::builder()
            .std_source("lib.msl", "pub mod prelude;\npub mod traits;\npub mod option;\npub mod numbers;\npub mod sequences;\n")
            .std_source("traits.msl", traits)
            .std_source("option.msl", option)
            .std_source("numbers.msl", numbers)
            .std_source("sequences.msl", sequences)
            .std_source("prelude.msl", "pub use crate::traits::*;\npub use crate::option::*;\npub use crate::option::Option::*;\npub use crate::sequences::*;\n")
            .source("top.msl", src)
            .build()
    }

    /// The same, over a standard library of the library traits, `Option`, the methods of Appendix H and the core primitives
    /// and the carriers (`std/traits.msl`, `std/option.msl`, `std/numbers.msl`, `std/sequences.msl`, `std/core.msl` and
    /// `std/carriers.msl`, re-exported by the prelude): a source that calls `now()`, `temperature()`, `potential(a, b)`,
    /// `ddx` or another core function of §14, places `ddt`, `cross` or another core module, reads `settle`, names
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
            .std_source("prelude.msl", "pub use crate::traits::*;\npub use crate::option::*;\npub use crate::option::Option::*;\npub use crate::sequences::*;\npub use crate::core::*;\npub use crate::core::solve::*;\npub use crate::core::analog::*;\npub use crate::core::structure::*;\npub use crate::carriers::*;\n")
    }

    /// The code of every diagnostic of the design, in order.
    pub fn codes(design: &Design) -> Vec<String> {
        design.diagnostics().iter().map(|d| d.diagnostic.code.to_string()).collect()
    }
}

