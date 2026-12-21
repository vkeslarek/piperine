//! The library of an external module (Part III §8.5.9), opened by content address. The user's file is read and hashed,
//! copied to `<cache>/external/<sha256>.<ext>` in a directory private to the user, and the copy is opened and its
//! handle leaked (ABI §2.1). New bytes are a new path, so a library the user rebuilds is mapped anew at the next open,
//! and a file rewritten while it is loaded changes nothing in the running process. The descriptor is held to ABI §11.3
//! and §11.5 by the checks a compiled design's library meets (`Loaded::checked`); the device type is the one `model`
//! names, or the library's only one. Every failure is `E0372`, naming the module, its link, the path and the cause.
//! `ExternalLibraries` opens the libraries of one design, each distinct path once.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use piperine_abi::raw::{RawDeviceType, RawLibrary};
use piperine_ir::{Body, ExternalBody, Ir};

use super::Loaded;
use crate::cache::{Cache, CacheManifest};
use crate::error::TranspileError;

/// Distinguishes the staging files of one process.
static STAGING: AtomicU64 = AtomicU64::new(0);

/// An external library, copied by content address, opened and checked.
#[derive(Debug)]
pub struct ExternalLibrary {
    /// The file the module links, as resolved.
    source: PathBuf,
    /// The copy that was opened: `<cache>/external/<sha256>.<ext>`.
    copy: PathBuf,
    /// The library `piperine_abi_1` returned, checked.
    library: &'static RawLibrary,
}

impl ExternalLibrary {
    /// The code of every failure to open an external library or to choose its device type.
    pub const CODE: &'static str = "E0372";

    /// The directory under the cache the copies live in.
    pub const DIRECTORY: &'static str = "external";

    /// Opens the library the external body `body` links, through a copy under `cache`; `E0372` naming the module, the
    /// path and the cause when the file cannot be read or copied, cannot be opened, has no `piperine_abi_1`, or fails
    /// the checks of ABI §11.3 and §11.5.
    pub fn open(body: Body<'_>, cache: &Path) -> Result<ExternalLibrary, TranspileError> {
        let external = Self::external(body)?;
        let fail = |cause: String| Self::failure(body, external, cause);
        let bytes = std::fs::read(&external.library).map_err(|error| fail(format!("the file cannot be read: {error}")))?;
        let copy = Self::copied(&external.library, &bytes, cache).map_err(|error| fail(format!("the file cannot be copied into the cache: {error}")))?;
        let (export, _) = Loaded::export(&copy).map_err(&fail)?;
        let library = Loaded::checked(export()).map_err(&fail)?;
        Ok(ExternalLibrary { source: external.library.clone(), copy, library })
    }

    /// The device type of this library the external body `body` binds: the one its `model` names, else the library's
    /// only one; `E0372` naming the names the library has when there is none such, or several and no `model`.
    pub fn device_type(&self, body: Body<'_>) -> Result<&'static RawDeviceType, TranspileError> {
        let external = Self::external(body)?;
        let names = self.names();
        let found = match external.model.as_deref() {
            Some(model) => self.named(model).ok_or_else(|| format!("the library has no device type `{model}` (it has {names:?})")),
            None => match self.device_types().as_slice() {
                [only] => Ok(*only),
                _ => Err(format!("the library has {} device types ({names:?}) and the `#[link]` names no `model`", names.len())),
            },
        };
        found.map_err(|cause| Self::failure(body, external, cause))
    }

    /// The file the module links, as resolved.
    pub fn source(&self) -> &Path {
        &self.source
    }

    /// The copy that was opened.
    pub fn copy(&self) -> &Path {
        &self.copy
    }

    /// The names of the library's device types, in order.
    pub fn names(&self) -> Vec<&'static str> {
        self.device_types().iter().map(|device_type| device_type.name().as_str()).collect()
    }

    /// The device types of the library, in order.
    fn device_types(&self) -> Vec<&'static RawDeviceType> {
        (0..self.library.device_types.len()).filter_map(|i| self.library.device_types.get(i)).collect()
    }

    /// The device type named `name`.
    fn named(&self, name: &str) -> Option<&'static RawDeviceType> {
        self.device_types().into_iter().find(|device_type| device_type.name().as_str() == name)
    }

    /// The link of `body`; a body with none is not external, a transpiler defect named as such.
    fn external(body: Body<'_>) -> Result<&ExternalBody, TranspileError> {
        body.external().ok_or_else(|| TranspileError::External {
            code: Self::CODE,
            module: body.name().to_string(),
            origin: body.origin().clone(),
            path: PathBuf::new(),
            cause: "the body is not external, so it links no library (a transpiler defect)".to_string(),
        })
    }

    /// The `E0372` failure of `body`, linking `external`, for `cause`.
    fn failure(body: Body<'_>, external: &ExternalBody, cause: String) -> TranspileError {
        TranspileError::External { code: Self::CODE, module: body.name().to_string(), origin: external.origin.clone(), path: external.library.clone(), cause }
    }

    /// The copy of `bytes`, read from `source`, under `<cache>/external`: named by their SHA-256 and the source's
    /// extension, written once through a staging file renamed into place, so a reader never sees a partial copy.
    fn copied(source: &Path, bytes: &[u8], cache: &Path) -> std::io::Result<PathBuf> {
        let directory = cache.join(Self::DIRECTORY);
        Cache::create_private(&directory)?;
        let extension = source.extension().and_then(|extension| extension.to_str()).unwrap_or(std::env::consts::DLL_EXTENSION);
        let copy = directory.join(format!("{}.{extension}", CacheManifest::hash(bytes)));
        if copy.is_file() {
            return Ok(copy);
        }
        let staging = directory.join(format!(".staging-{}-{}", std::process::id(), STAGING.fetch_add(1, Ordering::SeqCst)));
        std::fs::write(&staging, bytes)?;
        std::fs::rename(&staging, &copy)?;
        Ok(copy)
    }
}

/// The external libraries of one design, each distinct resolved path opened once (`Transpiler::compile`).
#[derive(Debug, Default)]
pub struct ExternalLibraries {
    /// The libraries, in the order their first module is met among the bodies.
    libraries: Vec<ExternalLibrary>,
}

impl ExternalLibraries {
    /// Opens the library of every external body of `ir` through copies under `cache`, a path two bodies link opened
    /// once; the first `E0372` stops the open.
    pub fn open(ir: &Ir, cache: &Path) -> Result<ExternalLibraries, TranspileError> {
        let mut libraries: Vec<ExternalLibrary> = Vec::new();
        for body in ir.bodies() {
            let Some(external) = body.external() else { continue };
            if !libraries.iter().any(|library| library.source == external.library) {
                libraries.push(ExternalLibrary::open(body, cache)?);
            }
        }
        Ok(ExternalLibraries { libraries })
    }

    /// The device type the external body `body` binds, from the library it links (`ExternalLibrary::device_type`).
    pub fn device_type(&self, body: Body<'_>) -> Result<&'static RawDeviceType, TranspileError> {
        let external = ExternalLibrary::external(body)?;
        let library = self
            .libraries
            .iter()
            .find(|library| library.source == external.library)
            .ok_or_else(|| ExternalLibrary::failure(body, external, "the library was never opened (a transpiler defect)".to_string()))?;
        library.device_type(body)
    }

    /// The libraries opened, in the order their first module is met.
    pub fn libraries(&self) -> &[ExternalLibrary] {
        &self.libraries
    }
}
