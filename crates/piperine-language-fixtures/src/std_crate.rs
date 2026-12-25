//! A `std`-like crate: a standard library written in a test, over which a model is built and checked.

use piperine_language::pom::{Design, StandardLibrary};
use piperine_language::types::Types;

use crate::pom::PomSource;

/// A standard library of two files, `lib.msl` and `prelude.msl`, plus the namespaces a test adds, and the root crate
/// that uses it.
pub struct StdCrate {
    /// The items the prelude of the standard library declares.
    prelude: String,
    /// The namespaces of the standard library beside its prelude, each as its name and the text of its file.
    namespaces: Vec<(String, String)>,
    /// The text of the root crate.
    root: String,
}

impl StdCrate {
    /// A standard library whose prelude is `prelude`, and a root crate `root`. The library has the primitives of
    /// `std/core.msl` ([`PomSource::primitives`]) in its namespace `core`, re-exported by the prelude: a name a model
    /// writes, `f64` or `bool` among them, resolves to a declaration.
    pub fn declaring(prelude: &str, root: &str) -> Self {
        Self { prelude: format!("pub use crate::core::*;\n{prelude}"), namespaces: vec![("core".to_string(), PomSource::primitives())], root: root.to_string() }
    }

    /// The same crates, the standard library also declaring the `pub` namespace `name` of the items `text` (its file
    /// `<name>.msl`, named by a `pub mod` of the root of the standard library). A namespace of the same name is replaced.
    pub fn with_namespace(mut self, name: &str, text: &str) -> Self {
        self.namespaces.retain(|(held, _)| held != name);
        self.namespaces.push((name.to_string(), text.to_string()));
        self
    }

    /// The same crates, the standard library also declaring the library traits of the embedded one, the `Option` their
    /// signatures name and the methods of Appendix H (its namespaces `traits`, `option`, `numbers` and `sequences`,
    /// re-exported by the prelude with `Option`'s variants), which a bound, a derive, an optional value or a method names.
    pub fn with_traits(mut self) -> Self {
        let traits = StandardLibrary::file("std/traits.msl").expect("the embedded library declares its traits");
        let option = StandardLibrary::file("std/option.msl").expect("the embedded library declares `Option`");
        let numbers = StandardLibrary::file("std/numbers.msl").expect("the embedded library declares the methods of the numbers");
        let sequences = StandardLibrary::file("std/sequences.msl").expect("the embedded library declares the sequences");
        // `Resolve` has the supertrait `Discrete` of the core: a core of the primitives alone takes it too
        if self.namespaces.iter().any(|(name, text)| name == "core" && *text == PomSource::primitives()) {
            self = self.with_namespace("core", &PomSource::primitives_under_traits());
        }
        self.prelude.push_str("\npub use crate::traits::*;\npub use crate::option::*;\npub use crate::option::Option::*;\npub use crate::sequences::*;\npub use crate::numbers::*;\n");
        self.with_namespace("traits", traits).with_namespace("option", option).with_namespace("numbers", numbers).with_namespace("sequences", sequences)
    }

    /// The same, with the core of the standard library and its carriers (`std/core.msl`, `std/carriers.msl`) over the
    /// library traits: a prelude that declares a nature writes the impls of its capabilities. The whole `std/core.msl`
    /// takes the place of its primitives.
    pub fn with_core(self) -> Self {
        let core = StandardLibrary::file("std/core.msl").expect("the embedded library declares its core");
        let carriers = StandardLibrary::file("std/carriers.msl").expect("the embedded library declares its carriers");
        let mut with = self.with_traits().with_namespace("core", core).with_namespace("carriers", carriers);
        with.prelude.push_str("pub use crate::core::solve::*;\npub use crate::core::analog::*;\npub use crate::core::structure::*;\npub use crate::carriers::*;\n");
        with
    }

    /// The design of the two crates.
    pub fn design(&self) -> Design {
        let library: String = self.namespaces.iter().map(|(name, _)| format!("pub mod {name};\n")).chain(["pub mod prelude;\n".to_string()]).collect();
        let builder = Design::builder().std_source("lib.msl", library).std_source("prelude.msl", self.prelude.clone());
        let builder = self.namespaces.iter().fold(builder, |builder, (name, text)| builder.std_source(format!("{name}.msl"), text.clone()));
        builder.source("top.msl", self.root.clone()).build()
    }

    /// The `(code, message)` of every diagnostic of the design, then of the check of its module `Top`; empty when both pass.
    pub fn findings(&self) -> Vec<(String, String)> {
        let design = self.design();
        let mut found: Vec<(String, String)> = design.diagnostics().iter().map(|d| (d.diagnostic.code.to_string(), d.diagnostic.message.clone())).collect();
        if found.is_empty()
            && let Err(refused) = Types::check(&design, "Top")
        {
            found.extend(refused.iter().map(|d| (d.diagnostic.code.to_string(), d.diagnostic.message.clone())));
        }
        found
    }

    /// The codes of [`StdCrate::findings`], in order.
    pub fn codes(&self) -> Vec<String> {
        self.findings().into_iter().map(|(code, _)| code).collect()
    }
}
