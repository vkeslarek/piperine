//! The revision of `piperine-abi` (ABI §11.5): `REVISION` is held to a digest of the sources of `raw` (`src/raw.rs`
//! and every file of `src/raw/`), recorded beside each number, so a change of those sources without a new number
//! fails; a Rust producer writes `piperine-abi r<N>` into `Library.build`, and a build string of another form names
//! no revision.

use std::path::{Path, PathBuf};

use piperine_abi::raw::{REVISION, REVISION_BUILD, RawLibrary};

/// Every revision with the digest of the sources of `raw` it was recorded at, in order. Append-only: a change of the
/// sources raises `REVISION` by one and appends its row; a row is never edited.
const RECORDED: &[(u32, u64)] = &[(1, 0xe9c1_6d63_f63e_4eb2), (2, 0xdf4c_930d_c968_d45b), (3, 0xc437_6c9c_0c6f_72b5), (4, 0xc826_7426_8be5_8bcb), (5, 0x6e17_2476_f3d2_301f)];

/// The FNV-1a digest (64 bits) of the sources of `raw`: each file's path under `src/`, a zero byte, its bytes and a
/// zero byte, the files in the order of their paths.
struct SourceDigest;

impl SourceDigest {
    /// The FNV-1a offset basis.
    const BASIS: u64 = 0xcbf2_9ce4_8422_2325;
    /// The FNV-1a prime.
    const PRIME: u64 = 0x0000_0100_0000_01b3;

    /// The directory `src/` of the crate.
    fn source_directory() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("src")
    }

    /// `src/raw.rs` and every `.rs` file of `src/raw/`, as paths relative to `src/`, sorted.
    fn files() -> Vec<String> {
        let directory = Self::source_directory().join("raw");
        let mut files: Vec<String> = std::fs::read_dir(&directory)
            .expect("src/raw is readable")
            .map(|entry| entry.expect("an entry of src/raw").file_name().to_string_lossy().into_owned())
            .filter(|name| name.ends_with(".rs"))
            .map(|name| format!("raw/{name}"))
            .collect();
        files.push("raw.rs".to_string());
        files.sort();
        files
    }

    /// The digest of the sources as they are on disk.
    fn of_sources() -> u64 {
        let mut digest = Self::BASIS;
        for file in Self::files() {
            let bytes = std::fs::read(Self::source_directory().join(&file)).expect("a source of raw is readable");
            for byte in file.bytes().chain([0]).chain(bytes).chain([0]) {
                digest = (digest ^ u64::from(byte)).wrapping_mul(Self::PRIME);
            }
        }
        digest
    }
}

#[test]
fn revision_is_held_to_the_abi_sources() {
    let digest = SourceDigest::of_sources();
    let (last_revision, last_digest) = *RECORDED.last().expect("at least revision 1 is recorded");
    assert_eq!(RECORDED[0].0, 1, "the revisions start at 1");
    for pair in RECORDED.windows(2) {
        assert_eq!(pair[1].0, pair[0].0 + 1, "each recorded revision is the one before plus one");
        assert_ne!(pair[1].1, pair[0].1, "a new revision records a change of the sources");
    }
    assert_eq!(
        last_revision, REVISION,
        "REVISION is {REVISION} and the last recorded revision is {last_revision}: append ({REVISION}, {digest:#018x}) to RECORDED"
    );
    assert_eq!(
        last_digest, digest,
        "the sources of raw changed since revision {REVISION} was recorded: raise REVISION to {} (and REVISION_BUILD), then append \
         ({}, {digest:#018x}) to RECORDED",
        REVISION + 1,
        REVISION + 1
    );
}

#[test]
fn revised_build_string_names_the_revision() {
    assert_eq!(REVISION_BUILD, format!("piperine-abi r{REVISION}"), "the build string names this revision");
    static NO_DEVICE_TYPES: [piperine_abi::raw::RawDeviceType; 0] = [];
    let library = RawLibrary::revised("firmware", &NO_DEVICE_TYPES);
    assert_eq!(library.build.as_str(), REVISION_BUILD, "a revised library carries the build string");
    assert_eq!(RawLibrary::build_revision(library.build.as_str()), Some(REVISION));
    assert_eq!(RawLibrary::build_revision("piperine-abi r7"), Some(7), "another revision is read as its number");
    for other in ["piperine-transpile", "", "piperine-abi r", "piperine-abi rX", "piperine-abi r1 extra", "piperine-abi r-1"] {
        assert_eq!(RawLibrary::build_revision(other), None, "{other:?} names no revision: §11.3 alone checks it");
    }
}
