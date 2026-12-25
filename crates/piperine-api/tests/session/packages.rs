//! `Packages`: `add`, `remove`, `update` and `root` on packages in temporary directories, a git dependency being a local
//! repository made with the `git` program.

use std::path::{Path, PathBuf};
use std::process::Command;

use piperine_api::{Failure, GitRef, ManifestSource, Packages, Resolution};

/// Packages under one temporary directory: `app`, which the operations edit, and what it depends on.
struct PackageFamily {
    _directory: tempfile::TempDir,
    base: PathBuf,
}

impl PackageFamily {
    /// `app` alone, with the given lines after `[package]`.
    fn with_application(rest: &str) -> PackageFamily {
        let directory = tempfile::tempdir().expect("a temporary directory");
        let base = directory.path().canonicalize().expect("a canonical path");
        let family = PackageFamily { _directory: directory, base };
        family.package("app", "app", rest);
        family
    }

    /// The package `name` in the directory `at`; its directory.
    fn package(&self, at: &str, name: &str, rest: &str) -> PathBuf {
        let directory = self.base.join(at);
        std::fs::create_dir_all(directory.join("src")).expect("the package's directory");
        std::fs::write(directory.join("Piperine.toml"), format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\n{rest}")).expect("the manifest");
        std::fs::write(directory.join("src/lib.msl"), "").expect("the crate root");
        directory
    }

    /// The package `name` in the directory `at`, committed on `main` of a repository of its own; the URL.
    fn repository(&self, at: &str, name: &str) -> String {
        let directory = self.package(at, name, "");
        for args in [&["init", "-q", "-b", "main"][..], &["add", "-A"], &["commit", "-q", "-m", "first"]] {
            let done = Command::new("git").args(["-c", "user.name=tester", "-c", "user.email=tester@example.com", "-c", "commit.gpgsign=false"]).args(args).current_dir(&directory).status().expect("git runs");
            assert!(done.success(), "git {args:?}");
        }
        directory.to_str().expect("a UTF-8 path").to_string()
    }

    fn application(&self) -> PathBuf {
        self.base.join("app")
    }

    /// The bytes of a file of `app`.
    fn read(&self, file: &str) -> Vec<u8> {
        std::fs::read(self.application().join(file)).unwrap_or_else(|error| panic!("{file}: {error}"))
    }
}

/// A refusal, read as its code and its text.
struct Refusal;

impl Refusal {
    fn of<T: std::fmt::Debug>(result: Result<T, Failure>) -> (String, String) {
        match result.expect_err("a refusal") {
            Failure::Host { code, message } => (code.to_string(), message),
            Failure::Package(errors) => (errors[0].diagnostic.code.to_string(), errors[0].diagnostic.message.clone()),
            other => panic!("a refusal of the package: {other:?}"),
        }
    }
}

#[test]
fn add_names_a_path_dependency_by_its_package() {
    // CLP-01 AC 2: the directory is `parts`, the package `resistors`
    let family = PackageFamily::with_application("");
    family.package("parts", "resistors", "");
    let source = ManifestSource::Path("../parts".into());
    let added = Packages::add(&family.application(), None, &source, Resolution::default()).unwrap_or_else(|failure| panic!("{failure}"));
    assert_eq!((added.name.as_str(), added.source), ("resistors", source));
    let manifest = String::from_utf8(family.read("Piperine.toml")).expect("text");
    assert!(manifest.contains("resistors = { path = \"../parts\" }"), "{manifest}");
}

#[test]
fn add_names_a_git_dependency_by_its_url() {
    // A15: the last segment of the URL, without `.git`
    let family = PackageFamily::with_application("");
    let url = family.repository("lib.git", "lib");
    let source = ManifestSource::Git { url, reference: GitRef::DefaultBranch };
    let added = Packages::add(&family.application(), None, &source, Resolution::default()).unwrap_or_else(|failure| panic!("{failure}"));
    assert_eq!(added.name, "lib");
    let lockfile = String::from_utf8(family.read("Piperine.lock")).expect("text");
    assert!(lockfile.contains("name = \"lib\""), "{lockfile}");
}

#[test]
fn add_of_a_present_name_is_p0010() {
    // CLP-01 AC 3
    let family = PackageFamily::with_application("\n[dependencies]\nparts = { path = \"../parts\" }\n");
    family.package("parts", "parts", "");
    let before = family.read("Piperine.toml");
    let (code, message) = Refusal::of(Packages::add(&family.application(), None, &ManifestSource::Path("../parts".into()), Resolution::default()));
    assert_eq!((code.as_str(), message.as_str()), ("P0010", "`parts` is already a dependency of `app`"));
    assert_eq!(family.read("Piperine.toml"), before);
}

#[test]
fn a_failed_resolution_restores_the_manifest_and_leaves_the_lockfile() {
    // CLP-01 AC 6: the package has no crate root, so the resolution fails after the manifest is written
    let family = PackageFamily::with_application("");
    let url = family.repository("lib", "lib");
    Packages::add(&family.application(), None, &ManifestSource::Git { url, reference: GitRef::DefaultBranch }, Resolution::default()).unwrap_or_else(|failure| panic!("{failure}"));
    family.package("parts", "parts", "");
    std::fs::remove_file(family.base.join("parts/src/lib.msl")).expect("the crate root goes");
    let (manifest, lockfile) = (family.read("Piperine.toml"), family.read("Piperine.lock"));
    assert!(String::from_utf8_lossy(&lockfile).contains("[[package]]"), "an entry before");
    let (code, _) = Refusal::of(Packages::add(&family.application(), Some("other"), &ManifestSource::Path("../parts".into()), Resolution::default()));
    assert_eq!(code, "E0175");
    assert_eq!(family.read("Piperine.toml"), manifest);
    assert_eq!(family.read("Piperine.lock"), lockfile);
}

#[test]
fn add_of_a_path_without_a_manifest_is_the_resolvers_error() {
    // CLP-01 AC 5, with the name asked for and without it
    let family = PackageFamily::with_application("");
    let before = family.read("Piperine.toml");
    for name in [None, Some("parts")] {
        let (code, message) = Refusal::of(Packages::add(&family.application(), name, &ManifestSource::Path("../nothing".into()), Resolution::default()));
        assert_eq!(code, "E0172", "{name:?}");
        assert!(message.contains("nothing") && message.contains("no `Piperine.toml` there"), "{message}");
        assert_eq!(family.read("Piperine.toml"), before, "{name:?}");
    }
}

#[test]
fn removing_an_absent_name_through_the_host_lists_the_dependencies() {
    // CLP-02 AC 9, the names in the order written
    let family = PackageFamily::with_application("\n[dependencies]\nzeta = { path = \"../zeta\" }\nalpha = { path = \"../alpha\" }\n");
    let (code, message) = Refusal::of(Packages::remove(&family.application(), "gamma", Resolution::default()));
    assert_eq!(code, "P0010");
    assert_eq!(message, "`gamma` is not a dependency of `app`: its dependencies are `zeta`, `alpha`");
    let none = PackageFamily::with_application("");
    let (_, message) = Refusal::of(Packages::remove(&none.application(), "gamma", Resolution::default()));
    assert_eq!(message, "`gamma` is not a dependency of `app`: it has no dependency");
}

#[test]
fn update_of_an_unlocked_name_lists_the_locked_packages() {
    // CLP-03 AC 3
    let family = PackageFamily::with_application("");
    let (code, message) = Refusal::of(Packages::update(&family.application(), Some("gamma"), Resolution::default()));
    assert_eq!((code.as_str(), message.as_str()), ("P0010", "`gamma` is not a package of the lockfile: the lockfile is empty"));
    let url = family.repository("lib", "lib");
    Packages::add(&family.application(), None, &ManifestSource::Git { url, reference: GitRef::DefaultBranch }, Resolution::default()).unwrap_or_else(|failure| panic!("{failure}"));
    let (_, message) = Refusal::of(Packages::update(&family.application(), Some("gamma"), Resolution::default()));
    assert_eq!(message, "`gamma` is not a package of the lockfile: it locks `lib`");
}

#[test]
fn root_outside_a_package_is_e0170() {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let (code, _) = Refusal::of(Packages::root(Some(directory.path())));
    assert_eq!(code, "E0170");
    let family = PackageFamily::with_application("");
    let app: &Path = &family.application();
    assert_eq!(Packages::root(Some(app)).unwrap_or_else(|failure| panic!("{failure}")), app);
}

#[test]
fn a_typed_path_is_written_relative_to_the_manifest() {
    // a path is read where it is typed, as cargo reads it, and written from the package's directory
    let family = PackageFamily::with_application("");
    family.package("parts", "parts", "");
    let (app, base) = (family.application(), family.base.clone());
    let written = |from: &Path, path: &str| match Packages::written_source(&app, from, &ManifestSource::Path(path.into())) {
        Ok(ManifestSource::Path(written)) => written,
        other => panic!("{path} from {}: {other:?}", from.display()),
    };
    assert_eq!(written(&app.join("src"), "../../parts"), "../parts");
    assert_eq!(written(&base, "parts"), "../parts");
    assert_eq!(written(&app, "../parts"), "../parts");
    assert_eq!(written(&base, "app/src/vendor"), "src/vendor", "a directory that is not there is written too");
    assert_eq!(written(&app.join("src"), ".."), ".");
    let absolute = base.join("parts").to_str().expect("a UTF-8 path").to_string();
    assert_eq!(written(&app.join("src"), &absolute), absolute, "an absolute path is written as given");
}

#[cfg(unix)]
#[test]
fn a_typed_path_through_a_link_names_the_directory_the_system_reads() {
    // `link` leads to `deep/inner`, so `link/../parts` is `deep/parts`, not `parts`
    let family = PackageFamily::with_application("");
    std::fs::create_dir_all(family.base.join("deep/inner")).expect("the directory");
    family.package("deep/parts", "parts", "");
    std::os::unix::fs::symlink(family.base.join("deep/inner"), family.base.join("link")).expect("the link");
    let written = Packages::written_source(&family.application(), &family.base, &ManifestSource::Path("link/../parts".into()));
    assert_eq!(written.unwrap_or_else(|failure| panic!("{failure}")), ManifestSource::Path("../deep/parts".into()));
}
