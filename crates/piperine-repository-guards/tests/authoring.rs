//! The two dependency rules of the device authoring crate: `piperine-abi-macros` depends on `syn`,
//! `quote` and `proc-macro2` and on no crate of the tree, and `piperine-abi` has no dependency at all, so
//! it neither depends on the macro crate nor re-exports it.

use piperine_repository_guards::SourceTree;

/// The name of the authoring crate.
const AUTHORING: &str = "piperine-abi-macros";
/// The name of the contract crate.
const ABI: &str = "piperine-abi";
/// The only crates the authoring crate may depend on.
const ALLOWED_DEPENDENCIES: [&str; 3] = ["syn", "quote", "proc-macro2"];

/// The dependencies a manifest declares, read as data so a violating manifest can be tested.
struct ManifestDependencies;

impl ManifestDependencies {
    /// The names declared in the `[dependencies]` section of `manifest`.
    fn names(manifest: &str) -> Vec<String> {
        SourceTree::manifest_section(manifest, "dependencies")
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
            .filter_map(|line| line.split_once('=').map(|(name, _)| name.trim().to_string()))
            .collect()
    }

    /// The dependencies the authoring crate declares that are not one of the three it may.
    fn names_not_allowed(manifest: &str) -> Vec<String> {
        Self::names(manifest).into_iter().filter(|name| !ALLOWED_DEPENDENCIES.contains(&name.as_str())).collect()
    }
}

#[test]
fn the_authoring_macros_depend_on_no_crate_of_the_tree() {
    let excess = ManifestDependencies::names_not_allowed(&SourceTree::crate_manifest(AUTHORING));
    assert!(excess.is_empty(), "{AUTHORING} depends on {excess:?}");
    let planted = "[dependencies]\nsyn = \"2\"\npiperine-abi = { path = \"../piperine-abi\" }\n";
    assert_eq!(ManifestDependencies::names_not_allowed(planted), ["piperine-abi"], "a planted dependency on the tree is not caught");
    assert!(ManifestDependencies::names_not_allowed("[dependencies]\nsyn = \"2\"\nquote = \"1\"\nproc-macro2 = \"1\"\n").is_empty());
}

#[test]
fn the_abi_crate_has_no_dependency() {
    let manifest = SourceTree::crate_manifest(ABI);
    let names = ManifestDependencies::names(&manifest);
    assert!(names.is_empty(), "{ABI} depends on {names:?}");
    assert!(!manifest.contains(AUTHORING), "{ABI} names {AUTHORING} in its manifest");
    assert_eq!(ManifestDependencies::names("[dependencies]\npiperine-abi-macros = { path = \"../x\" }\n"), ["piperine-abi-macros"]);
}
