//! `ManifestEdit`: a dependency added to and removed from `Piperine.toml`, every other byte kept.

use std::fs;
use std::path::PathBuf;

use piperine_project::manifest::{GitRef, ManifestSource};
use piperine_project::{ManifestEdit, ManifestEditError, ProjectManifest};

use crate::support::PackageDirectory;

/// The `[package]` table every manifest here starts with.
const PACKAGE: &str = "[package]\nname = \"app\"\nversion = \"1.0.0\"\n";

/// A package directory holding one manifest, and the edits made on it.
struct Manifest {
    /// Kept so that the directory lives as long as the test.
    _directory: tempfile::TempDir,
    root: PathBuf,
}

impl Manifest {
    /// A package whose manifest is `text`.
    fn of(text: &str) -> Manifest {
        let (directory, root) = PackageDirectory::workspace();
        PackageDirectory::write(&root.join("Piperine.toml"), text);
        Manifest { _directory: directory, root }
    }

    /// The manifest opened for an edit.
    fn open(&self) -> ManifestEdit {
        ManifestEdit::open(&self.root).unwrap()
    }

    /// The manifest as it is on disk.
    fn bytes(&self) -> Vec<u8> {
        fs::read(self.root.join("Piperine.toml")).unwrap()
    }

    /// A `path` source.
    fn path(path: &str) -> ManifestSource {
        ManifestSource::Path(path.to_string())
    }

    /// A git source at `reference`.
    fn git(reference: GitRef) -> ManifestSource {
        ManifestSource::Git { url: "https://host/repo.git".to_string(), reference }
    }

    /// The text of `before` after `rc` is added by path.
    fn added(before: &str) -> String {
        let manifest = Manifest::of(before);
        let mut edit = manifest.open();
        edit.add("rc", &Manifest::path("../rc")).unwrap();
        edit.text()
    }

    /// The source the reader gives for the entry `name` of `text`.
    fn read_back(text: &str, name: &str) -> ManifestSource {
        let manifest = ProjectManifest::parse(text).unwrap();
        manifest.dependencies.into_iter().find(|d| d.name == name).unwrap().source
    }
}

#[test]
fn add_writes_a_path_entry_the_reader_reads_back() {
    let manifest = Manifest::of(&format!("{PACKAGE}\n[dependencies]\n"));
    let mut edit = manifest.open();
    edit.add("rc", &Manifest::path("../rc")).unwrap();
    let expected = format!("{PACKAGE}\n[dependencies]\nrc = {{ path = \"../rc\" }}\n");
    assert_eq!(edit.text(), expected);
    assert_eq!(Manifest::read_back(&edit.text(), "rc"), Manifest::path("../rc"));
    edit.write().unwrap();
    assert_eq!(manifest.bytes(), expected.as_bytes());
    assert_eq!(manifest.open().dependencies(), ["rc"]);
}

#[test]
fn add_writes_each_git_reference() {
    let cases = [
        (GitRef::DefaultBranch, ""),
        (GitRef::Branch("dev".to_string()), ", branch = \"dev\""),
        (GitRef::Tag("v1.0".to_string()), ", tag = \"v1.0\""),
        (GitRef::Rev("0123abc".to_string()), ", rev = \"0123abc\""),
    ];
    for (reference, written) in cases {
        let manifest = Manifest::of(&format!("{PACKAGE}\n[dependencies]\n"));
        let mut edit = manifest.open();
        edit.add("lib", &Manifest::git(reference.clone())).unwrap();
        let entry = format!("lib = {{ git = \"https://host/repo.git\"{written} }}\n");
        assert_eq!(edit.text(), format!("{PACKAGE}\n[dependencies]\n{entry}"));
        assert_eq!(Manifest::read_back(&edit.text(), "lib"), Manifest::git(reference));
    }
}

#[test]
fn add_of_a_present_name_is_refused_and_changes_nothing() {
    let text = format!("{PACKAGE}\n[dependencies]\nrc = {{ path = \"../old\" }}\n");
    let manifest = Manifest::of(&text);
    let mut edit = manifest.open();
    let refused = edit.add("rc", &Manifest::path("../rc")).unwrap_err();
    assert_eq!(refused, ManifestEditError::Present { name: "rc".to_string() });
    assert_eq!(edit.text(), text);

    let ManifestEditError::Package(errors) = edit.add("not-a-name", &Manifest::path("../rc")).unwrap_err() else {
        panic!("a name the reader refuses was added");
    };
    assert_eq!(errors[0].code(), "E0171");
    assert_eq!(edit.text(), text);
    assert_eq!(manifest.bytes(), text.as_bytes());
}

#[test]
fn add_keeps_every_other_byte() {
    let head = format!("{PACKAGE}\n# above the table\n[dependencies]\n# inside, above the first\nbase = {{ path = \"../base\" }} # trailing\r\n");
    let tail = "# inside, after the last\n\n# above run\n[run.x]\ntop   =   \"T\"\n";
    assert_eq!(Manifest::added(&format!("{head}{tail}")), format!("{head}rc = {{ path = \"../rc\" }}\r\n{tail}"));

    // A file without a final newline does not gain one.
    let text = format!("{PACKAGE}[dependencies]\nbase = {{ path = \"../base\" }}");
    assert_eq!(Manifest::added(&text), format!("{text}\nrc = {{ path = \"../rc\" }}"));

    // An entry written as its own table is not part of the body of `[dependencies]`.
    let table = "\n[dependencies.base]\npath = \"../base\"\n";
    assert_eq!(
        Manifest::added(&format!("{PACKAGE}\n[dependencies]\n{table}")),
        format!("{PACKAGE}\n[dependencies]\nrc = {{ path = \"../rc\" }}\n{table}")
    );

    // Dotted keys and an inline table take the entry in their own form.
    let dotted = "dependencies.base.path = \"../base\"\n";
    assert_eq!(
        Manifest::added(&format!("{dotted}{PACKAGE}")),
        format!("{dotted}dependencies.rc = {{ path = \"../rc\" }}\n{PACKAGE}")
    );
    let inline = "dependencies = { base = { path = \"../base\" } }\n";
    assert_eq!(
        Manifest::added(&format!("{inline}{PACKAGE}")),
        format!("dependencies = {{ base = {{ path = \"../base\" }}, rc = {{ path = \"../rc\" }} }}\n{PACKAGE}")
    );
}

#[test]
fn add_makes_the_table_when_there_is_none() {
    let text = format!("{PACKAGE}\n[run.x]\ntop = \"T\"\n");
    assert_eq!(Manifest::added(&text), format!("{text}\n[dependencies]\nrc = {{ path = \"../rc\" }}\n"));

    // With only an entry's own table, the header comes after it.
    let text = format!("{PACKAGE}\n[dependencies.base]\npath = \"../base\"\n\n");
    let after = Manifest::added(&text);
    assert_eq!(after, format!("{text}[dependencies]\nrc = {{ path = \"../rc\" }}\n"));
    assert_eq!(Manifest::of(&after).open().dependencies(), ["base", "rc"]);
}

#[test]
fn restore_writes_the_first_bytes_back() {
    let text = format!("# first\r\n{PACKAGE}\n[dependencies]\nbase = {{ path = \"../base\" }}");
    let manifest = Manifest::of(&text);
    let mut edit = manifest.open();
    edit.add("rc", &Manifest::path("../rc")).unwrap();
    edit.write().unwrap();
    assert_ne!(manifest.bytes(), text.as_bytes());
    edit.restore().unwrap();
    assert_eq!(manifest.bytes(), text.as_bytes());
}
