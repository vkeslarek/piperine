//! Downloading one archive (`https://`, `http://` or `file://`) into a file while hashing it;
//! a file whose SHA-256 is not the one expected is removed and named.

use std::fs::File;
use std::io::{BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use sha2::{Digest, Sha256};

use crate::error::TranspileError;

/// A downloader of pinned archives, over one HTTP agent that honours the proxy variables.
pub struct Fetcher {
    agent: ureq::Agent,
}

impl Fetcher {
    /// A fetcher whose connection times out after 30 s and whose reads after 120 s.
    pub fn new() -> Fetcher {
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(30))
            .timeout_read(Duration::from_secs(120))
            .try_proxy_from_env(true)
            .build();
        Fetcher { agent }
    }

    /// Writes what `url` holds to `file`, then checks it against `sha256`.
    pub fn fetch(&self, url: &str, file: &Path, sha256: &str) -> Result<(), TranspileError> {
        let failure = |cause: String| TranspileError::Download { url: url.to_string(), cause };
        let mut reader: Box<dyn Read> = match url.strip_prefix("file://") {
            Some(path) => Box::new(File::open(Fetcher::local_path(path)).map_err(|e| failure(e.to_string()))?),
            None => Box::new(self.agent.get(url).call().map_err(|e| failure(e.to_string()))?.into_reader()),
        };
        let found = Fetcher::copy_hashing(&mut reader, file).map_err(|e| failure(e.to_string()))?;
        if found != sha256 {
            let _ = std::fs::remove_file(file);
            return Err(TranspileError::HashMismatch { file: file.to_path_buf(), expected: sha256.to_string(), found });
        }
        Ok(())
    }

    /// The path of a `file://` URL: `/C:/dist` names `C:/dist` on Windows.
    fn local_path(path: &str) -> PathBuf {
        let bytes = path.as_bytes();
        let drive = bytes.len() > 2 && bytes[0] == b'/' && bytes[2] == b':';
        PathBuf::from(if drive { &path[1..] } else { path })
    }

    /// Copies `reader` into a new `file` and returns the SHA-256 of what was copied, in lowercase hex.
    fn copy_hashing(reader: &mut dyn Read, file: &Path) -> std::io::Result<String> {
        // a failure of the local file names the file: the caller reports it beside the URL
        let local = |e: std::io::Error| std::io::Error::new(e.kind(), format!("cannot write {}: {e}", file.display()));
        let mut writer = BufWriter::new(File::create(file).map_err(local)?);
        let mut hasher = Sha256::new();
        let mut buffer = vec![0u8; 1 << 16];
        loop {
            let read = reader.read(&mut buffer)?;
            if read == 0 {
                break;
            }
            hasher.update(&buffer[..read]);
            writer.write_all(&buffer[..read]).map_err(local)?;
        }
        writer.flush().map_err(local)?;
        Ok(hasher.finalize().iter().map(|byte| format!("{byte:02x}")).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::Fetcher;
    use crate::error::TranspileError;

    #[test]
    fn a_download_that_cannot_be_written_names_the_local_file() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("archive");
        std::fs::write(&source, b"bytes").unwrap();
        let file = dir.path().join("removed").join("archive.download");
        let url = format!("file://{}", source.display());
        let error = Fetcher::new().fetch(&url, &file, &"0".repeat(64)).expect_err("no directory to write in");
        assert!(matches!(&error, TranspileError::Download { cause, .. } if cause.contains("removed")), "{error:?}");
    }

    #[test]
    fn a_file_of_another_hash_is_a_named_error_and_is_removed() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("archive.tar.gz");
        std::fs::write(&source, b"not the archive").unwrap();
        let target = dir.path().join("fetched");
        let url = format!("file://{}", source.display());
        let error = Fetcher::new().fetch(&url, &target, &"0".repeat(64)).expect_err("another hash");
        assert!(matches!(&error, TranspileError::HashMismatch { expected, .. } if *expected == "0".repeat(64)), "{error:?}");
        assert!(error.to_string().contains("SHA-256"), "{error}");
        assert!(!target.exists(), "the mismatching file is removed");

        let TranspileError::HashMismatch { found, .. } = error else { panic!("{error:?}") };
        assert_eq!(found, "d8250fce32177cdb504fbe8f4fcf8d2af251c5caec93098b33693066b1462870", "sha256 of the bytes");
        Fetcher::new().fetch(&url, &target, &found).expect("the real hash");
        assert_eq!(std::fs::read(&target).unwrap(), b"not the archive");
    }

    #[test]
    fn a_missing_source_names_the_url() {
        let dir = tempfile::tempdir().unwrap();
        let url = format!("file://{}", dir.path().join("absent.tar.gz").display());
        let error = Fetcher::new().fetch(&url, &dir.path().join("out"), &"0".repeat(64)).expect_err("absent");
        assert!(matches!(&error, TranspileError::Download { url: named, .. } if *named == url), "{error:?}");
    }
}
