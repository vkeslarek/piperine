//! `DesignDigest`: what decides the text of a generated design, known without writing it. The text is a function of the
//! IR, of the reads a gradient request differentiates by, of how it is asked to be printed, and of the code that writes
//! it; the digest is the SHA-256 of those four, so the cache is looked up before any partial is derived or any line
//! printed. The runtime, the ABI, the compiler and its flags join it in `Transpiler::cache_keys`.

use std::io::Write;

use piperine_ir::Ir;
use piperine_plan::GradientReads;
use sha2::{Digest, Sha256};

use crate::error::TranspileError;
use crate::print::PrintOptions;

/// The SHA-256 of a design as the transpiler takes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DesignDigest([u8; 32]);

impl DesignDigest {
    /// The version of the code that writes a design's text: the hash of its sources, made when it was compiled
    /// (`build.rs`).
    pub const VERSION: &'static str = env!("PIPERINE_TRANSPILER_VERSION");

    /// The digest of `ir`, asked for partials against `reads` and printed as `options` says, by the code of `version`.
    /// The IR is walked once, as it serializes: every field it holds is in the walk, and what it derives from them is not.
    pub fn of(version: &str, ir: &Ir, reads: &GradientReads, options: PrintOptions) -> Result<DesignDigest, TranspileError> {
        let mut walk = HashWriter(Sha256::new());
        for part in [version, &format!("{reads:?}"), &format!("{options:?}")] {
            walk.0.update((part.len() as u64).to_le_bytes());
            walk.0.update(part);
        }
        let mut buffered = std::io::BufWriter::with_capacity(1 << 16, walk);
        serde_json::to_writer(&mut buffered, ir).map_err(|error| TranspileError::Digest(error.to_string()))?;
        let walk = buffered.into_inner().map_err(|error| TranspileError::Digest(error.to_string()))?;
        Ok(DesignDigest(walk.0.finalize().into()))
    }

    /// The bytes of the digest.
    pub fn bytes(&self) -> &[u8] {
        &self.0
    }
}

/// A writer that keeps only the hash of what it is given.
struct HashWriter(Sha256);

impl Write for HashWriter {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.update(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
