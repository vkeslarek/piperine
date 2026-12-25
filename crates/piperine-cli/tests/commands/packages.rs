//! `piperine add`, `remove`, `tree` and `update` through the binary, on packages in temporary directories.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use super::process::PiperineProcess;
use super::project_directories::ProjectDirectory;

/// Packages under one temporary directory: `app`, which the commands work in, and what it depends on. A git dependency is
/// a repository of the same directory, made with the `git` program: nothing touches the network.
pub(crate) struct PackageFamily {
    _directory: tempfile::TempDir,
    /// The temporary directory, canonical.
    pub(crate) base: PathBuf,
}

impl PackageFamily {
    /// `app` alone, with the given text after `[package]`.
    pub(crate) fn with_application(rest: &str) -> PackageFamily {
        let directory = tempfile::tempdir().expect("a temporary directory");
        let base = directory.path().canonicalize().expect("a canonical path");
        let family = PackageFamily { _directory: directory, base };
        family.package("app", "app", rest);
        family
    }

    /// The package `name` 0.1.0 in the directory `at`; its directory.
    pub(crate) fn package(&self, at: &str, name: &str, rest: &str) -> PathBuf {
        let directory = self.base.join(at);
        std::fs::create_dir_all(directory.join("src")).expect("the package's directory");
        std::fs::write(directory.join("Piperine.toml"), format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\n{rest}")).expect("the manifest");
        std::fs::write(directory.join("src/lib.msl"), "").expect("the crate root");
        directory
    }

    /// The package `name` in the directory `at`, committed on `main` of a repository of its own; the URL.
    pub(crate) fn repository(&self, at: &str, name: &str) -> String {
        let directory = self.package(at, name, "");
        self.git(at, &["init", "-q", "-b", "main"]);
        self.commit(at, "first");
        directory.to_str().expect("a UTF-8 path").to_string()
    }

    /// Commits a change on the branch of the repository `at`; the commit, 40 digits.
    pub(crate) fn commit(&self, at: &str, text: &str) -> String {
        std::fs::write(self.base.join(at).join("src/lib.msl"), format!("// {text}\n")).expect("a change");
        self.git(at, &["add", "-A"]);
        self.git(at, &["commit", "-q", "-m", text]);
        self.git(at, &["rev-parse", "HEAD"])
    }

    /// `git <args>` in the directory `at`; its standard output, trimmed.
    pub(crate) fn git(&self, at: &str, args: &[&str]) -> String {
        let done = Command::new("git")
            .args(["-c", "user.name=tester", "-c", "user.email=tester@example.com", "-c", "commit.gpgsign=false", "-c", "tag.gpgsign=false"])
            .args(args)
            .current_dir(self.base.join(at))
            .output()
            .expect("git runs");
        assert!(done.status.success(), "git {args:?}: {}", PiperineProcess::text(&done.stderr));
        PiperineProcess::text(&done.stdout).trim().to_string()
    }

    /// The directory of `app`.
    pub(crate) fn application(&self) -> PathBuf {
        self.base.join("app")
    }

    /// `piperine <args>` in `app`.
    pub(crate) fn run(&self, args: &[&str]) -> Output {
        PiperineProcess::piperine_in(&self.application(), args)
    }

    /// The standard output of `piperine <args>` in `app`, which must exit 0.
    pub(crate) fn done(&self, args: &[&str]) -> String {
        PiperineProcess::stdout_of(&self.run(args))
    }

    /// The standard error of `piperine <args>` in `app`, which must exit `code` and print nothing on standard output.
    pub(crate) fn refused(&self, args: &[&str], code: i32) -> String {
        let out = self.run(args);
        let err = PiperineProcess::failed(&out, code);
        assert_eq!(PiperineProcess::text(&out.stdout), "", "{args:?}: {err}");
        err
    }

    /// The text of a file of `app`.
    pub(crate) fn read(&self, file: &str) -> String {
        std::fs::read_to_string(self.application().join(file)).unwrap_or_else(|error| panic!("{file}: {error}"))
    }

    /// The manifest and the lockfile of `app`.
    fn files(&self) -> (String, String) {
        (self.read("Piperine.toml"), self.read("Piperine.lock"))
    }
}

#[test]
fn add_path_adds_resolves_and_exits_0() {
    // CLP-01 AC 2
    let family = PackageFamily::with_application("");
    family.package("parts", "resistors", "");
    assert_eq!(family.done(&["add", "--path", "../parts"]), "added resistors (path ../parts)\n");
    assert!(family.read("Piperine.toml").contains("[dependencies]\nresistors = { path = \"../parts\" }"), "{}", family.read("Piperine.toml"));
    assert!(!family.application().join("Piperine.lock").exists(), "no git dependency, no lockfile");
}

#[test]
fn add_git_with_a_tag_writes_the_lockfile() {
    // CLP-01 AC 1: the tag, not the branch's newer commit, is what is locked
    let family = PackageFamily::with_application("");
    let url = family.repository("lib", "lib");
    let tagged = family.git("lib", &["rev-parse", "HEAD"]);
    family.git("lib", &["tag", "v1"]);
    family.commit("lib", "after the tag");
    assert_eq!(family.done(&["add", "--git", &url, "--tag", "v1"]), format!("added lib (git {url} tag v1)\n"));
    assert!(family.read("Piperine.toml").contains(&format!("lib = {{ git = \"{url}\", tag = \"v1\" }}")), "{}", family.read("Piperine.toml"));
    assert!(family.read("Piperine.lock").contains(&format!("commit = \"{tagged}\"")), "{}", family.read("Piperine.lock"));
}

#[test]
fn add_git_with_no_reference_follows_the_default_branch() {
    // A3
    let family = PackageFamily::with_application("");
    let url = family.repository("lib", "lib");
    let head = family.commit("lib", "second");
    assert_eq!(family.done(&["add", "--git", &url]), format!("added lib (git {url})\n"));
    assert!(family.read("Piperine.toml").contains(&format!("lib = {{ git = \"{url}\" }}")), "{}", family.read("Piperine.toml"));
    assert!(family.read("Piperine.lock").contains(&head), "{}", family.read("Piperine.lock"));
}

#[test]
fn add_of_a_present_name_exits_1_and_changes_nothing() {
    // CLP-01 AC 3
    let family = PackageFamily::with_application("\n[dependencies]\nparts = { path = \"../parts\" }\n");
    family.package("parts", "parts", "");
    let before = family.read("Piperine.toml");
    let err = family.refused(&["add", "--path", "../parts"], 1);
    assert!(err.contains("P0010") && err.contains("`parts` is already a dependency of `app`"), "{err}");
    assert_eq!(family.read("Piperine.toml"), before);
}

#[test]
fn add_with_two_references_exits_2() {
    // CLP-01 AC 4
    let family = PackageFamily::with_application("");
    let before = family.read("Piperine.toml");
    let err = family.refused(&["add", "--git", "../lib", "--tag", "v1", "--branch", "main"], 2);
    assert!(err.contains("--tag") && err.contains("--branch"), "{err}");
    assert_eq!(family.read("Piperine.toml"), before);
}

#[test]
fn add_of_a_path_without_a_manifest_exits_1_with_the_resolvers_error() {
    // CLP-01 AC 5
    let family = PackageFamily::with_application("");
    let before = family.read("Piperine.toml");
    let err = family.refused(&["add", "--path", "../nothing"], 1);
    assert!(err.contains("E0172") && err.contains("no `Piperine.toml` there"), "{err}");
    assert_eq!(family.read("Piperine.toml"), before);
}

#[test]
fn a_failed_add_leaves_both_files_byte_identical() {
    // CLP-01 AC 6: the package has no crate root, which the resolver finds after the manifest is written
    let family = PackageFamily::with_application("");
    let url = family.repository("lib", "lib");
    family.done(&["add", "--git", &url]);
    let parts = family.package("parts", "parts", "");
    std::fs::remove_file(parts.join("src/lib.msl")).expect("the crate root goes");
    let before = family.files();
    let err = family.refused(&["add", "other", "--path", "../parts"], 1);
    assert!(err.contains("E0175"), "{err}");
    assert_eq!(family.files(), before);
}

#[test]
fn add_under_another_key_writes_the_package_name() {
    // §3.6.8: the key is not the package's name, so the entry says it, and the next command resolves
    let family = PackageFamily::with_application("");
    family.package("parts", "resistors", "");
    let url = family.repository("lib", "amps");
    assert_eq!(family.done(&["add", "other", "--path", "../parts"]), "added other (path ../parts)
");
    assert_eq!(family.done(&["add", "gain", "--git", &url]), format!("added gain (git {url})
"));
    let manifest = family.read("Piperine.toml");
    assert!(manifest.contains("other = { path = \"../parts\", package = \"resistors\" }\n"), "{manifest}");
    assert!(manifest.contains(&format!("gain = {{ git = \"{url}\", package = \"amps\" }}\n")), "{manifest}");
    let tree = family.done(&["tree"]);
    assert!(tree.contains("  other: resistors v0.1.0") && tree.contains("  gain: amps v0.1.0"), "{tree}");
}

#[test]
fn add_of_a_url_that_is_not_the_package_name_writes_the_package_name() {
    // A15: the key is the URL's last segment
    let family = PackageFamily::with_application("");
    let url = family.repository("sources", "amps");
    assert_eq!(family.done(&["add", "--git", &url]), format!("added sources (git {url})\n"));
    let manifest = family.read("Piperine.toml");
    assert!(manifest.contains(&format!("sources = {{ git = \"{url}\", package = \"amps\" }}\n")), "{manifest}");
    family.done(&["tree"]);
}

#[test]
fn add_keeps_every_comment() {
    // CLP-01 AC 7: every line of before is a line of after, in order, and one line is new
    let text = "# the header\n\n[dependencies] # beside the table\n# above an entry\nfirst = { path = \"../first\" } # beside it\n\n# above the runs\n[run.main]\nanalysis = \"op\"\n";
    let family = PackageFamily::with_application(text);
    family.package("first", "first", "");
    family.package("second", "second", "");
    let before = family.read("Piperine.toml");
    family.done(&["add", "--path", "../second"]);
    let after = family.read("Piperine.toml");
    let added = "second = { path = \"../second\" }\n";
    assert_eq!(after.replacen(added, "", 1), before, "{after}");
    assert!(after.contains(added), "{after}");
}

#[test]
fn add_outside_a_package_exits_1_naming_the_manifest() {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let out = PiperineProcess::piperine_in(directory.path(), &["add", "--path", "../parts"]);
    let err = PiperineProcess::failed(&out, 1);
    assert!(err.contains("E0170") && err.contains("Piperine.toml"), "{err}");
    assert_eq!(PiperineProcess::text(&out.stdout), "");
}

#[test]
fn remove_drops_the_entry_and_its_lockfile_entries() {
    // CLP-02 AC 8 and 10: the header stays, the lockfile no longer names the package
    let family = PackageFamily::with_application("");
    let url = family.repository("lib", "lib");
    family.done(&["add", "--git", &url]);
    assert!(family.read("Piperine.lock").contains("name = \"lib\""));
    assert_eq!(family.done(&["remove", "lib"]), "removed lib\n");
    let (manifest, lockfile) = family.files();
    assert!(manifest.contains("[dependencies]") && !manifest.contains("lib ="), "{manifest}");
    assert_eq!(lockfile, "version = 1\n");
}

#[test]
fn remove_of_an_absent_name_exits_1_listing_the_dependencies() {
    // CLP-02 AC 9
    let family = PackageFamily::with_application("\n[dependencies]\nparts = { path = \"../parts\" }\n");
    family.package("parts", "parts", "");
    let before = family.read("Piperine.toml");
    let err = family.refused(&["remove", "gamma"], 1);
    assert!(err.contains("P0010") && err.contains("`gamma` is not a dependency of `app`: its dependencies are `parts`"), "{err}");
    assert_eq!(family.read("Piperine.toml"), before);
}

#[test]
fn add_then_remove_leaves_the_manifest_of_the_buck_byte_identical() {
    // A16: the buck's manifest has an empty `[dependencies]`, comments and run tables after it
    let family = PackageFamily::with_application("");
    family.package("parts", "parts", "");
    let buck = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/buck");
    let copy = family.base.join("buck");
    std::fs::create_dir_all(&copy).expect("the copy");
    std::fs::copy(buck.join("Piperine.toml"), copy.join("Piperine.toml")).expect("the manifest");
    ProjectDirectory::copy(&buck.join("src"), &copy.join("src"));
    let before = std::fs::read(copy.join("Piperine.toml")).expect("the manifest");
    PiperineProcess::stdout_of(&PiperineProcess::piperine_in(&copy, &["add", "--path", "../parts"]));
    assert_ne!(std::fs::read(copy.join("Piperine.toml")).expect("the manifest"), before);
    PiperineProcess::stdout_of(&PiperineProcess::piperine_in(&copy, &["remove", "parts"]));
    assert_eq!(std::fs::read(copy.join("Piperine.toml")).expect("the manifest"), before);
}

#[test]
fn tree_prints_the_package_and_its_dependencies_indented() {
    // CLP-03 AC 1: manifest order, a key that is not the package's name written before it
    let family = PackageFamily::with_application("\n[dependencies]\nzeta = { path = \"../zeta\" }\nshort = { path = \"../long\", package = \"long\" }\n");
    family.package("zeta", "zeta", "\n[dependencies]\nleaf = { path = \"../leaf\" }\n");
    family.package("long", "long", "");
    family.package("leaf", "leaf", "");
    let want = "app v0.1.0\n  zeta v0.1.0 (path ../zeta)\n    leaf v0.1.0 (path ../leaf)\n  short: long v0.1.0 (path ../long)\n";
    assert_eq!(family.done(&["tree"]), want);
}

#[test]
fn tree_marks_a_package_seen_twice() {
    // CLP-03 AC 1: `shared` is listed under both, its own dependency only the first time
    let family = PackageFamily::with_application("\n[dependencies]\nfirst = { path = \"../first\" }\nshared = { path = \"../shared\" }\n");
    family.package("first", "first", "\n[dependencies]\nshared = { path = \"../shared\" }\n");
    family.package("shared", "shared", "\n[dependencies]\nleaf = { path = \"../leaf\" }\n");
    family.package("leaf", "leaf", "");
    let want = "app v0.1.0\n  first v0.1.0 (path ../first)\n    shared v0.1.0 (path ../shared)\n      leaf v0.1.0 (path ../leaf)\n  shared v0.1.0 (path ../shared) (*)\n";
    assert_eq!(family.done(&["tree"]), want);
}

#[test]
fn tree_of_a_package_without_dependencies_is_one_line() {
    assert_eq!(PackageFamily::with_application("").done(&["tree"]), "app v0.1.0\n");
}

#[test]
fn tree_shows_the_commit_of_a_git_dependency() {
    let family = PackageFamily::with_application("");
    let url = family.repository("lib", "lib");
    let commit = family.git("lib", &["rev-parse", "HEAD"]);
    family.done(&["add", "--git", &url]);
    assert_eq!(family.done(&["tree"]), format!("app v0.1.0\n  lib v0.1.0 (git {url} {commit})\n"));
}

#[test]
fn update_moves_the_lockfile_to_the_new_commit_and_says_so() {
    // CLP-03 AC 2
    let family = PackageFamily::with_application("");
    let url = family.repository("lib", "lib");
    let before = family.git("lib", &["rev-parse", "HEAD"]);
    family.done(&["add", "--git", &url]);
    let after = family.commit("lib", "second");
    assert!(family.read("Piperine.lock").contains(&before), "a resolution keeps the locked commit");
    assert_eq!(family.done(&["update"]), format!("updated lib {before} -> {after}\n"));
    let lockfile = family.read("Piperine.lock");
    assert!(lockfile.contains(&after) && !lockfile.contains(&before), "{lockfile}");
}

#[test]
fn update_of_one_name_leaves_the_others() {
    // CLP-03 AC 3
    let family = PackageFamily::with_application("");
    let (first, second) = (family.repository("first", "first"), family.repository("second", "second"));
    let second_before = family.git("second", &["rev-parse", "HEAD"]);
    let first_before = family.git("first", &["rev-parse", "HEAD"]);
    family.done(&["add", "--git", &first]);
    family.done(&["add", "--git", &second]);
    let first_after = family.commit("first", "moved");
    family.commit("second", "moved too");
    assert_eq!(family.done(&["update", "first"]), format!("updated first {first_before} -> {first_after}\n"));
    let lockfile = family.read("Piperine.lock");
    assert!(lockfile.contains(&first_after) && lockfile.contains(&second_before), "{lockfile}");
}

#[test]
fn update_with_nothing_new_prints_nothing_and_changes_no_byte() {
    // CLP-03 AC 4
    let family = PackageFamily::with_application("");
    let url = family.repository("lib", "lib");
    family.done(&["add", "--git", &url]);
    let before = family.files();
    assert_eq!(family.done(&["update"]), "");
    assert_eq!(family.files(), before);
}

#[test]
fn update_leaves_a_rev_alone() {
    // CLP-04 AC 5
    let family = PackageFamily::with_application("");
    let url = family.repository("lib", "lib");
    let pinned = family.git("lib", &["rev-parse", "HEAD"]);
    family.done(&["add", "--git", &url, "--rev", &pinned]);
    family.commit("lib", "second");
    let before = family.files();
    assert_eq!(family.done(&["update"]), "");
    assert_eq!(family.files(), before);
}

#[test]
fn update_of_an_unlocked_name_exits_1() {
    let family = PackageFamily::with_application("");
    let url = family.repository("lib", "lib");
    family.done(&["add", "--git", &url]);
    let err = family.refused(&["update", "gamma"], 1);
    assert!(err.contains("P0010") && err.contains("`gamma` is not a package of the lockfile: it locks `lib`"), "{err}");
}

#[test]
fn add_reads_a_relative_path_from_the_directory_it_is_typed_in() {
    let family = PackageFamily::with_application("");
    family.package("parts", "resistors", "");
    let out = PiperineProcess::piperine_in(&family.application().join("src"), &["add", "--path", "../../parts"]);
    assert_eq!(PiperineProcess::stdout_of(&out), "added resistors (path ../parts)\n");
    assert!(family.read("Piperine.toml").contains("resistors = { path = \"../parts\" }"), "{}", family.read("Piperine.toml"));
}

#[test]
fn add_with_project_reads_a_relative_path_from_the_directory_it_is_typed_in() {
    let family = PackageFamily::with_application("");
    family.package("parts", "resistors", "");
    let out = PiperineProcess::piperine_in(&family.base, &["add", "--path", "parts", "--project", "app"]);
    assert_eq!(PiperineProcess::stdout_of(&out), "added resistors (path ../parts)\n");
    assert!(family.read("Piperine.toml").contains("resistors = { path = \"../parts\" }"), "{}", family.read("Piperine.toml"));
}

#[test]
fn add_writes_an_absolute_path_as_given() {
    let family = PackageFamily::with_application("");
    let parts = family.package("parts", "resistors", "");
    let parts = parts.to_str().expect("a UTF-8 path");
    assert_eq!(family.done(&["add", "--path", parts]), format!("added resistors (path {parts})\n"));
}
