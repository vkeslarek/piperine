//! Writes `PIPERINE_TRANSPILER_VERSION`: the SHA-256 of every source file that decides the text of a generated design.
//! The cache of built designs is keyed by the design and this version, so that a run whose library is in the cache never
//! writes the text again, and a change of the transpiler never finds a library an earlier one wrote.

use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

/// The sources that decide the text of a generated design, as directories beside this crate. `piperine-abi` is not
/// here: its files are parts of the key by themselves (`AbiSource`).
struct PrintingSources;

impl PrintingSources {
    /// The crates whose code writes the text: the IR and its partials, the plans, the numbers elaboration and the
    /// printer share, and this crate.
    const CRATES: [&'static str; 4] = ["piperine-ir", "piperine-numbers", "piperine-plan", "piperine-transpile"];

    /// Every `.rs` file under `directory`, in path order.
    fn files(directory: &Path) -> Vec<PathBuf> {
        let mut found = Vec::new();
        let entries = std::fs::read_dir(directory).unwrap_or_else(|error| panic!("{}: {error}", directory.display()));
        for entry in entries {
            let path = entry.unwrap_or_else(|error| panic!("{}: {error}", directory.display())).path();
            if path.is_dir() {
                found.extend(Self::files(&path));
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                found.push(path);
            }
        }
        found.sort();
        found
    }

    /// The hash over the name and the bytes of every file, each length-prefixed.
    fn version(crates: &Path) -> String {
        let mut hash = Sha256::new();
        for name in Self::CRATES {
            let root = crates.join(name).join("src");
            println!("cargo:rerun-if-changed={}", root.display());
            for file in Self::files(&root) {
                let relative = file.strip_prefix(crates).unwrap_or(&file).to_string_lossy().into_owned();
                let bytes = std::fs::read(&file).unwrap_or_else(|error| panic!("{}: {error}", file.display()));
                for part in [relative.as_bytes(), &bytes] {
                    hash.update((part.len() as u64).to_le_bytes());
                    hash.update(part);
                }
            }
        }
        hash.finalize().iter().map(|byte| format!("{byte:02x}")).collect()
    }
}

/// Hands the crate the version of the sources that write a design's text.
fn main() {
    let manifest = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default();
    let crates = Path::new(&manifest).parent().map(Path::to_path_buf).unwrap_or_default();
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rustc-env=PIPERINE_TRANSPILER_VERSION={}", PrintingSources::version(&crates));
}
