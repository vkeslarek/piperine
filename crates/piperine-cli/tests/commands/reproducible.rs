//! `--locked` and `--offline` through the binary.

use super::packages::PackageFamily;

/// A project whose dependency is a repository, seen under the two switches.
struct ReproducibleProject {
    family: PackageFamily,
    /// The URL of the dependency `lib`.
    url: String,
}

impl ReproducibleProject {
    /// `app` naming `lib` in its manifest, and nothing resolved: no lockfile and no checkout.
    fn declared() -> ReproducibleProject {
        let family = PackageFamily::with_app("");
        let url = family.repository("lib", "lib");
        family.package("app", "app", &format!("\n[dependencies]\nlib = {{ git = \"{url}\" }}\n\n[run.main]\nanalysis = \"op\"\ntop = \"Top\"\n"));
        std::fs::write(family.app().join("src/lib.msl"), "module Top() {}\n").expect("the crate root");
        ReproducibleProject { family, url }
    }

    /// [`ReproducibleProject::declared`], then built once: the lockfile written and the cache filled.
    fn resolved() -> ReproducibleProject {
        let project = ReproducibleProject::declared();
        project.family.done(&["tree"]);
        project
    }

    /// The repository moved away: its URL can be reached no more.
    fn unreachable(&self) {
        std::fs::rename(&self.url, self.family.base.join("moved")).expect("the repository moves");
    }
}

#[test]
fn locked_fails_each_resolving_command_when_the_lockfile_would_change() {
    // CLP-05 AC 1
    let project = ReproducibleProject::declared();
    for command in ["check", "build", "run", "test", "info", "tree", "fmt"] {
        let err = project.family.refused(&[command, "--locked"], 1);
        assert!(err.contains("E0176") && err.contains("`lib`"), "{command}: {err}");
    }
}

#[test]
fn locked_writes_no_lockfile() {
    // CLP-05 AC 1
    let project = ReproducibleProject::declared();
    project.family.refused(&["tree", "--locked"], 1);
    assert!(!project.family.app().join("Piperine.lock").exists());
}

#[test]
fn offline_and_locked_build_from_a_filled_cache() {
    // CLP-05 AC 2: the URL cannot be reached
    let project = ReproducibleProject::resolved();
    let lockfile = project.family.read("Piperine.lock");
    project.unreachable();
    project.family.done(&["build", "--offline", "--locked"]);
    assert_eq!(project.family.read("Piperine.lock"), lockfile);
}

#[test]
fn offline_after_clean_fails_naming_the_dependency() {
    // CLP-05 AC 3, A6: `clean` removes `target`, and the cache with it
    let project = ReproducibleProject::resolved();
    project.family.done(&["clean"]);
    project.unreachable();
    let err = project.family.refused(&["build", "--offline"], 1);
    assert!(err.contains("E0172") && err.contains("`lib`") && err.contains("--offline"), "{err}");
}

#[test]
fn offline_fails_a_dependency_that_is_not_locked() {
    // CLP-05 AC 4
    let project = ReproducibleProject::declared();
    let err = project.family.refused(&["check", "--offline"], 1);
    assert!(err.contains("E0172") && err.contains("`lib`"), "{err}");
    assert!(!project.family.app().join("Piperine.lock").exists());
}

#[test]
fn add_under_locked_fails_and_restores_the_manifest() {
    // CLP-05 AC 1, CLP-01 AC 6
    let family = PackageFamily::with_app("");
    let url = family.repository("lib", "lib");
    let before = family.read("Piperine.toml");
    let err = family.refused(&["add", "--git", &url, "--locked"], 1);
    assert!(err.contains("E0176") && err.contains("`lib`"), "{err}");
    assert_eq!(family.read("Piperine.toml"), before);
    assert!(!family.app().join("Piperine.lock").exists());
}

#[test]
fn without_the_switches_the_lockfile_is_written_as_before() {
    // CLP-05 AC 5: the format of §3.6, one entry
    let project = ReproducibleProject::resolved();
    let commit = project.family.git("lib", &["rev-parse", "HEAD"]);
    let want = format!("version = 1\n\n[[package]]\nname = \"lib\"\nversion = \"0.1.0\"\nsource = \"git+{}\"\ncommit = \"{commit}\"\n", project.url);
    assert_eq!(project.family.read("Piperine.lock"), want);
}
