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
    /// The package directory, canonical.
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
        edit.add("rc", &Manifest::path("../rc"), None).unwrap();
        edit.text()
    }

    /// The text of `before` after `name` is removed.
    fn removed(before: &str, name: &str) -> String {
        let manifest = Manifest::of(before);
        let mut edit = manifest.open();
        edit.remove(name).unwrap();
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
    edit.add("rc", &Manifest::path("../rc"), None).unwrap();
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
        edit.add("lib", &Manifest::git(reference.clone()), None).unwrap();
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
    let refused = edit.add("rc", &Manifest::path("../rc"), None).unwrap_err();
    assert_eq!(refused, ManifestEditError::Present { name: "rc".to_string() });
    assert_eq!(edit.text(), text);

    let ManifestEditError::Package(errors) = edit.add("not-a-name", &Manifest::path("../rc"), None).unwrap_err() else {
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
    edit.add("rc", &Manifest::path("../rc"), None).unwrap();
    edit.write().unwrap();
    assert_ne!(manifest.bytes(), text.as_bytes());
    edit.restore().unwrap();
    assert_eq!(manifest.bytes(), text.as_bytes());
}

#[test]
fn remove_takes_the_entry_and_keeps_every_other_byte() {
    let head = format!("{PACKAGE}\n# above the table\n[dependencies]\nbase = {{ path = \"../base\" }}\r\n\n");
    let entry = "# about rc\n# and more\nrc = { path = \"../rc\" } # trailing\n";
    let tail = "# after rc\nlast = { path = \"../last\" }\n\n[run.x]\ntop = \"T\"\n";
    assert_eq!(Manifest::removed(&format!("{head}{entry}{tail}"), "rc"), format!("{head}{tail}"));

    let inline = "dependencies = { a = { path = \"a\" }, b = { path = \"b\" }, c = { path = \"c\" } }\n";
    let without_b = "dependencies = { a = { path = \"a\" }, c = { path = \"c\" } }\n";
    let without_c = "dependencies = { a = { path = \"a\" }, b = { path = \"b\" } }\n";
    assert_eq!(Manifest::removed(&format!("{inline}{PACKAGE}"), "b"), format!("{without_b}{PACKAGE}"));
    assert_eq!(Manifest::removed(&format!("{inline}{PACKAGE}"), "c"), format!("{without_c}{PACKAGE}"));
}

#[test]
fn remove_of_an_absent_name_lists_the_dependencies() {
    let text = format!("{PACKAGE}\n[dependencies]\nzeta = {{ path = \"z\" }}\nbase = {{ path = \"b\" }}\n");
    let manifest = Manifest::of(&text);
    let mut edit = manifest.open();
    let refused = edit.remove("rc").unwrap_err();
    let dependencies = vec!["zeta".to_string(), "base".to_string()];
    assert_eq!(refused, ManifestEditError::Absent { name: "rc".to_string(), dependencies });
    assert_eq!(edit.text(), text);
}

#[test]
fn remove_keeps_the_header_of_an_empty_table() {
    let text = format!("{PACKAGE}\n[dependencies]\nrc = {{ path = \"../rc\" }}\n\n[run.x]\ntop = \"T\"\n");
    assert_eq!(Manifest::removed(&text, "rc"), format!("{PACKAGE}\n[dependencies]\n\n[run.x]\ntop = \"T\"\n"));
}

#[test]
fn add_then_remove_is_the_first_bytes() {
    let buck = include_str!("../../../../examples/buck/Piperine.toml");
    let no_newline = format!("{PACKAGE}\n[dependencies]\nbase = {{ path = \"../base\" }}");
    let inline = format!("dependencies = {{}}\n{PACKAGE}");
    for text in [buck, no_newline.as_str(), inline.as_str()] {
        let manifest = Manifest::of(text);
        let mut edit = manifest.open();
        edit.add("rc", &Manifest::path("../rc"), None).unwrap();
        edit.write().unwrap();
        assert_ne!(manifest.bytes(), text.as_bytes());
        let mut edit = manifest.open();
        edit.remove("rc").unwrap();
        edit.write().unwrap();
        assert_eq!(String::from_utf8(manifest.bytes()).unwrap(), text);
    }
}

#[test]
fn remove_takes_a_dependency_written_as_a_table() {
    let head = format!("{PACKAGE}\n[dependencies]\nbase = {{ path = \"../base\" }}\n\n");
    let table = "# about rc\n[dependencies.rc]\n# inside rc\npath = \"../rc\"\n";
    let tail = "\n[run.x]\ntop = \"T\"\n";
    assert_eq!(Manifest::removed(&format!("{head}{table}{tail}"), "rc"), format!("{head}{tail}"));

    // Dotted keys of one entry need not be adjacent.
    let text = format!(
        "{PACKAGE}\n[dependencies]\nrc.path = \"../rc\"\nbase = {{ path = \"../base\" }}\nrc.version = \"1\"\n"
    );
    assert_eq!(Manifest::removed(&text, "rc"), format!("{PACKAGE}\n[dependencies]\nbase = {{ path = \"../base\" }}\n"));
}

#[test]
fn open_of_a_missing_file_or_of_no_toml_is_e0170() {
    let (_directory, root) = PackageDirectory::workspace();
    let code = |root: &std::path::Path| match ManifestEdit::open(root) {
        Err(ManifestEditError::Package(errors)) => errors.iter().map(|e| e.code().to_string()).collect::<Vec<_>>(),
        Err(other) => panic!("{other:?}"),
        Ok(_) => panic!("a manifest was opened"),
    };
    assert_eq!(code(&root), ["E0170"]);
    PackageDirectory::write(&root.join("Piperine.toml"), "[package\nname = ");
    assert_eq!(code(&root), ["E0170"]);
}

#[cfg(unix)]
#[test]
fn a_write_that_fails_leaves_the_old_file_whole() {
    use std::os::unix::fs::PermissionsExt;

    // The manifest itself stays writable: writing into it in place would succeed here.
    let text = format!("{PACKAGE}\n[dependencies]\n");
    let manifest = Manifest::of(&text);
    let mut edit = manifest.open();
    edit.add("rc", &Manifest::path("../rc"), None).unwrap();
    let mode = |mode| fs::set_permissions(&manifest.root, fs::Permissions::from_mode(mode)).unwrap();
    mode(0o555);
    let written = edit.write();
    mode(0o755);
    let Err(ManifestEditError::Package(errors)) = written else { panic!("{written:?}") };
    assert_eq!(errors[0].code(), "E0170");
    assert_eq!(manifest.bytes(), text.as_bytes());
    assert_eq!(fs::read_dir(&manifest.root).unwrap().count(), 1);
}

#[test]
fn remove_from_a_multi_line_inline_table_takes_the_comments_above_the_entry() {
    let open = "dependencies = {\n";
    let a = "    a = { path = \"a\" },\n";
    let b = "    # about b\n    # and more\n    b = { path = \"b\" }, # trailing\n";
    let c = "    # about c\n    c = { path = \"c\" }\n";
    let close = format!("}}\n{PACKAGE}");
    let text = format!("{open}{a}{b}{c}{close}");
    assert_eq!(Manifest::removed(&text, "a"), format!("{open}{b}{c}{close}"));
    assert_eq!(Manifest::removed(&text, "b"), format!("{open}{a}{c}{close}"));
    assert_eq!(Manifest::removed(&text, "c"), format!("{open}{a}{b}{close}"));

    // On a shared line, the comment before the next entry stays with that entry.
    let text = format!("dependencies = {{ a = {{ path = \"a\" }}, b = {{ path = \"b\" }},\n# about c\nc = {{ path = \"c\" }} }}\n{PACKAGE}");
    let expected = format!("dependencies = {{ a = {{ path = \"a\" }}, \n# about c\nc = {{ path = \"c\" }} }}\n{PACKAGE}");
    assert_eq!(Manifest::removed(&text, "b"), expected);
}

#[test]
fn dotted_keys_inside_an_inline_table_are_edited_as_one_dependency() {
    let a = "a.path = \"a\"";
    let b = "b = { path = \"b\" }";
    let version = "a.version = \"1\"";
    let text = format!("dependencies = {{ {a}, {b}, {version} }}\n{PACKAGE}");
    assert_eq!(Manifest::removed(&text, "a"), format!("dependencies = {{ {b} }}\n{PACKAGE}"));
    assert_eq!(Manifest::removed(&text, "b"), format!("dependencies = {{ {a}, {version} }}\n{PACKAGE}"));
    let added = format!("dependencies = {{ {a}, {b}, {version}, rc = {{ path = \"../rc\" }} }}\n{PACKAGE}");
    assert_eq!(Manifest::added(&text), added);

    let mut edit = Manifest::of(&text).open();
    let refused = edit.add("a", &Manifest::path("../other"), None).unwrap_err();
    assert_eq!(refused, ManifestEditError::Present { name: "a".to_string() });

    let open = "dependencies = {\n    b = { path = \"b\" },\n";
    let entries = "    # about a\n    a.path = \"a\",\n    a.version = \"1\",\n";
    let close = format!("}}\n{PACKAGE}");
    assert_eq!(Manifest::removed(&format!("{open}{entries}{close}"), "a"), format!("{open}{close}"));
}

#[cfg(unix)]
#[test]
fn a_manifest_made_read_only_is_not_replaced() {
    use std::os::unix::fs::PermissionsExt;

    let text = format!("{PACKAGE}\n[dependencies]\n");
    let manifest = Manifest::of(&text);
    let mut edit = manifest.open();
    edit.add("rc", &Manifest::path("../rc"), None).unwrap();
    let file = manifest.root.join("Piperine.toml");
    fs::set_permissions(&file, fs::Permissions::from_mode(0o444)).unwrap();
    let direct = fs::write(&file, "").unwrap_err().to_string();
    let Err(ManifestEditError::Package(errors)) = edit.write() else { panic!("a read-only manifest was replaced") };
    assert_eq!(errors[0].code(), "E0170");
    assert!(errors[0].diagnostic.message.ends_with(&direct), "{}", errors[0].diagnostic.message);
    assert_eq!(manifest.bytes(), text.as_bytes());
    assert_eq!(fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o444);
}

#[test]
fn a_key_that_is_not_the_package_name_is_written_with_package() {
    // §3.6.8, after the reference key; the same name says nothing
    let manifest = Manifest::of("[package]\nname = \"app\"\nversion = \"1.0.0\"\n");
    let mut edit = manifest.open();
    edit.add("lib", &Manifest::git(GitRef::Tag("v1".to_string())), Some("amps")).unwrap();
    edit.add("rc", &Manifest::path("../rc"), Some("rc")).unwrap();
    let written = "\n[dependencies]\nlib = { git = \"https://host/repo.git\", tag = \"v1\", package = \"amps\" }\nrc = { path = \"../rc\" }\n";
    assert!(edit.text().ends_with(written), "{}", edit.text());
}
