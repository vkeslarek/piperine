//! Scope: chapter 23 of the Book, "Host programs: Python and Rust" (feature `python-host`, PYH-15.2): the
//! same five simulations shown three ways. The shell listings are held by `piperine-cli`'s Book test; the
//! Rust listings are compiled against the `piperine` crate and run here, and what each prints is the text
//! the chapter shows; the Python listings are run by the installed-package `pytest` of `piperine-python`
//! (`tests/test_book.py`), and this module holds that that test names every scenario the Book shows.

use crate::support;

use std::path::{Path, PathBuf};
use std::process::Command;

use piperine_parity::compile_cache::CompileCache;
use support::book::Book;

/// The scenarios of the chapter: a listing carries `data-host-run`, the text it must print `data-host-output`.
struct Scenarios;

impl Scenarios {
    /// `(scenario, listing text)` of every block of `language` that carries `data-host-run`, in order.
    fn listings(book: &Book, language: &str) -> Vec<(String, String)> {
        book.blocks().iter().filter(|block| block.language() == language).filter_map(|block| block.attribute("data-host-run").map(|name| (name.to_string(), block.text().to_string()))).collect()
    }

    /// The text the scenario `name` must print: its `data-host-output` block.
    fn expected(book: &Book, name: &str) -> String {
        book.blocks().iter().find(|block| block.attribute("data-host-output") == Some(name)).unwrap_or_else(|| panic!("no output block for the scenario `{name}`")).text().to_string()
    }
}

/// A Rust program built and run as a user of the `piperine` crate would.
struct RustProgram;

impl RustProgram {
    /// The repository root, where the `piperine` crate lives.
    fn repository() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
    }

    /// The target directory of this test run: the one the test binary lives in, so the crates the Book's
    /// other tests built are reused.
    fn target() -> PathBuf {
        let exe = std::env::current_exe().expect("the test binary's path");
        exe.ancestors().nth(3).expect("a target directory above the test binary").to_path_buf()
    }

    /// Builds `source` as the `main` of a package that depends on `piperine`, runs it in a directory
    /// holding a copy of `examples/rc` as `rc`, and returns what it printed.
    fn run(name: &str, source: &str) -> String {
        let work = tempfile::Builder::new().prefix("piperine-host-").tempdir().expect("a work directory");
        let package = work.path().join("program");
        std::fs::create_dir_all(package.join("src")).expect("a package directory");
        let manifest = format!("[package]\nname = \"book_{name}\"\nversion = \"0.0.0\"\nedition = \"2021\"\n\n[dependencies]\npiperine = {{ path = \"{}\" }}\n\n[workspace]\n", Self::repository().display());
        std::fs::write(package.join("Cargo.toml"), manifest).expect("a manifest");
        std::fs::write(package.join("src/main.rs"), source).expect("a source");
        std::fs::copy(Self::repository().join("Cargo.lock"), package.join("Cargo.lock")).expect("the lockfile");
        Self::copy(&Self::repository().join("examples/rc"), &work.path().join("rc"));
        let output = Command::new(env!("CARGO"))
            .args(["run", "--quiet", "--offline", "--manifest-path"])
            .arg(package.join("Cargo.toml"))
            .current_dir(work.path())
            .env("CARGO_TARGET_DIR", Self::target())
            .env("PIPERINE_CACHE_DIR", CompileCache::shared().path())
            .env_remove("PIPERINE_BACKEND")
            .output()
            .expect("cargo runs");
        assert!(output.status.success(), "the Rust listing `{name}` fails:\n{}", String::from_utf8_lossy(&output.stderr));
        String::from_utf8_lossy(&output.stdout).into_owned()
    }

    /// Copies the directory `from` to `to`.
    fn copy(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).expect("a directory");
        for entry in std::fs::read_dir(from).expect("a readable directory") {
            let entry = entry.expect("an entry");
            let target = to.join(entry.file_name());
            if entry.path().is_dir() {
                Self::copy(&entry.path(), &target);
            } else {
                std::fs::copy(entry.path(), &target).expect("a file");
            }
        }
    }
}

#[test]
fn the_rust_listings_build_and_print_what_the_chapter_shows() {
    // host#4, host#9, host#14, host#19 and host#24 (the Rust listings) and host#5, host#10, host#15, host#20
    // and host#25 (the text each prints), held by building and running each as a user of `piperine`
    let book = Book::read();
    let listings = Scenarios::listings(&book, "rust");
    assert_eq!(listings.iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>(), ["a", "b", "c", "d", "e"], "the chapter shows five scenarios in Rust");
    for (name, source) in listings {
        let printed = RustProgram::run(&name, &source);
        assert_eq!(printed.trim_end(), Scenarios::expected(&book, &name).trim_end(), "the Rust listing `{name}` prints what the chapter shows");
    }
}

#[test]
fn the_python_listings_are_the_ones_the_installed_package_tests_run() {
    // host#3, host#8, host#13, host#18 and host#23 (the Python listings): `piperine-python`'s
    // `tests/test_book.py` runs every `data-host-run` listing of the chapter with the installed package and
    // compares what it prints to the chapter's text; here the Book shows the same five scenarios, in the
    // order the Rust listings have, and that test reads the Book rather than copying it
    let book = Book::read();
    let python: Vec<String> = Scenarios::listings(&book, "python").into_iter().map(|(name, _)| name).collect();
    let rust: Vec<String> = Scenarios::listings(&book, "rust").into_iter().map(|(name, _)| name).collect();
    assert_eq!(python, rust, "every scenario has its Python and its Rust listing");
    let test = std::fs::read_to_string(RustProgram::repository().join("crates/piperine-python/tests/test_book.py")).expect("the Python Book test");
    assert!(test.contains("data-host-run") && test.contains("data-host-output") && test.contains("content.html"), "the Python test reads the Book's own listings:\n{test}");
}
