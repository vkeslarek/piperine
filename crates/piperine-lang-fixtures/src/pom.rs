//! Helpers shared by the `pom_*` targets (`#[path]`-included, never a target
//! itself): build a design from one source text, list its diagnostic codes.

use piperine_lang::pom::{Design, StandardLibrary};

/// A design built from one source text and the codes of its diagnostics.
pub struct PomSource;

impl PomSource {
    /// A design of one in-memory root file named `top.msl`, over an empty standard library: the
    /// targets that use it test lowering, resolution and structure, not the library's content.
    pub fn build(src: &str) -> Design {
        Design::builder().std_source("lib.msl", "pub mod prelude;\n").std_source("prelude.msl", "").source("top.msl", src).build()
    }

    /// The same, over a standard library of the library traits alone (`std/traits.msl`, re-exported by the prelude):
    /// a source that names `Repr`, `PartialEq` or another library trait in a bound, a derive or an `impl`.
    pub fn with_traits(src: &str) -> Design {
        let traits = StandardLibrary::file("std/traits.msl").expect("the embedded library declares its traits");
        Design::builder()
            .std_source("lib.msl", "pub mod prelude;\npub mod traits;\n")
            .std_source("traits.msl", traits)
            .std_source("prelude.msl", "pub use crate::traits::*;\n")
            .source("top.msl", src)
            .build()
    }

    /// The code of every diagnostic of the design, in order.
    pub fn codes(design: &Design) -> Vec<String> {
        design.diagnostics().iter().map(|d| d.diagnostic.code.to_string()).collect()
    }
}

