//! A printed IR function compiled with the runtime and run: the program `rustc` builds from the
//! function texts and a `main`, written into a temp dir beside the runtime files that need no ABI
//! (`real.rs`, `int.rs`, `pin.rs`, `control.rs`, and the numbers library `real.rs` calls). Shared by the printer tests of control flow.

use std::path::Path;
use std::process::Command;

use piperine_transpile::Rustc;
use piperine_transpile::runtime::{CONTROL, INT, PIN, REAL, Runtime};

/// The `runtime.rs` of a probe: the runtime without `commits.rs`, which needs the ABI crate.
const ROOT: &str = "\
pub mod control;
pub mod integer;
pub mod numbers;
pub mod pin;
pub mod real;

#[allow(unused_imports)]
pub use control::{ControlDepth, ControlIndex, Panic, Trips};
#[allow(unused_imports)]
pub use pin::{Carried, LevelWords};
#[allow(unused_imports)]
pub use integer::{Integer, UnsignedInteger, Unwrap};
#[allow(unused_imports)]
pub use real::{RealDual, RuntimeReal};
";

/// One program to build and run.
pub struct Probe;

impl Probe {
    /// What the program made of `functions` (printed IR functions) and `main` (the text of a
    /// `fn main()`) writes to standard output; a build that fails or a run that fails is a panic
    /// of the test naming the compiler's or the program's standard error.
    pub fn run(functions: &[String], main: &str) -> String {
        let dir = tempfile::tempdir().expect("a temp dir");
        let root = dir.path();
        std::fs::create_dir_all(root.join("runtime")).expect("runtime dir");
        for (path, text) in [("runtime.rs", ROOT), ("runtime/real.rs", REAL), ("runtime/integer.rs", INT), ("runtime/pin.rs", PIN), ("runtime/control.rs", CONTROL)] {
            std::fs::write(root.join(path), text).expect("a runtime file");
        }
        std::fs::create_dir_all(root.join("runtime/numbers")).expect("numbers dir");
        for (path, text) in Runtime::files().into_iter().filter(|(path, _)| path.starts_with("runtime/numbers")) {
            std::fs::write(root.join(path), text).expect("a numbers file");
        }
        let program = format!("mod runtime;\n#[allow(unused_imports)]\nuse runtime::RuntimeReal;\n\n{}\n\n{main}\n", functions.join("\n\n"));
        std::fs::write(root.join("main.rs"), program).expect("main.rs");
        let compiler = std::env::var_os("PIPERINE_RUSTC").unwrap_or_else(|| "rustc".into());
        let built = Command::new(compiler)
            .args(Rustc::FLAGS)
            .args(["--crate-type", "bin", "--crate-name", "probe"])
            .arg(root.join("main.rs"))
            .arg("-o")
            .arg(root.join("probe"))
            .output()
            .expect("rustc runs");
        assert!(built.status.success(), "rustc failed:\n{}\n--- source ---\n{}", String::from_utf8_lossy(&built.stderr), Self::source(root));
        let ran = Command::new(root.join("probe")).output().expect("the program runs");
        assert!(ran.status.success(), "the program failed: {}", String::from_utf8_lossy(&ran.stderr));
        String::from_utf8_lossy(&ran.stdout).into_owned()
    }

    /// The program's text, for a failure message.
    fn source(root: &Path) -> String {
        std::fs::read_to_string(root.join("main.rs")).unwrap_or_default()
    }
}
