//! The library of an external module (Part III §8.5.9), opened by content address. The user's file is read and hashed,
//! copied to the cache entry `<cache>/rust/external-<sha256>/<sha256>.<ext>` (`Cache::external`: private to the user, held
//! while the library is, and under the cache's bound), and the copy is opened and its handle leaked (ABI §2.1). New bytes are a new path, so a library the user rebuilds is mapped anew at the next open,
//! and a file rewritten while it is loaded changes nothing in the running process. The descriptor is held to ABI §11.3
//! and §11.5 by the checks a compiled design's library meets (`Loaded::checked`); the device type is the one `model`
//! names, or the library's only one. Every failure is `E0372`, naming the module, its link, the path and the cause.
//! `ExternalLibraries` opens the libraries of one design, each distinct path once.

use std::path::{Path, PathBuf};

use piperine_abi::raw::{RawDeviceType, RawLibrary};
use piperine_ir::{Body, ExternalBody, Ir};

use super::{Loaded, PrivateCopy};
use crate::cache::{Cache, CachedFile};
use crate::error::TranspileError;

/// An external library, copied by content address, opened and checked.
#[derive(Debug)]
pub struct ExternalLibrary {
    /// The file the module links, as resolved.
    source: PathBuf,
    /// The copy that was opened, held in the cache: `<cache>/rust/external-<sha256>/<sha256>.<ext>`.
    copy: CachedFile,
    /// The library `piperine_abi_1` returned, checked.
    library: &'static RawLibrary,
}

impl ExternalLibrary {
    /// The code of every failure to open an external library or to choose its device type.
    pub const CODE: &'static str = "E0372";

    /// Opens the library the external body `body` links, through a copy under `cache`; `E0372` naming the module, the
    /// path and the cause when the file cannot be read or copied, cannot be opened, has no `piperine_abi_1`, or fails
    /// the checks of ABI §11.3 and §11.5.
    pub fn open(body: Body<'_>, cache: &Cache) -> Result<ExternalLibrary, TranspileError> {
        let external = Self::external(body)?;
        let fail = |cause: String| Self::failure(body, external, cause);
        let bytes = std::fs::read(&external.library).map_err(|error| fail(format!("the file cannot be read: {error}")))?;
        let extension = external.library.extension().and_then(|extension| extension.to_str()).unwrap_or(std::env::consts::DLL_EXTENSION);
        let copy = cache.external(&bytes, extension).map_err(|error| fail(format!("the file cannot be copied into the cache: {error}")))?;
        let (export, _) = Loaded::export(copy.path()).map_err(&fail)?;
        let library = Loaded::checked(export()).map_err(&fail)?;
        Ok(ExternalLibrary { source: external.library.clone(), copy, library })
    }

    /// The device type of this library the external body `body` binds: the one its `model` names, else the library's
    /// only one; `E0372` naming the names the library has when there is none such, or several and no `model`.
    pub fn device_type(&self, body: Body<'_>) -> Result<&'static RawDeviceType, TranspileError> {
        let external = Self::external(body)?;
        Self::chosen(self.library, external).map_err(|cause| Self::failure(body, external, cause))
    }

    /// The device type the external body `body` binds, from a copy of this library that is one instance's alone.
    pub fn private_device_type(&self, body: Body<'_>) -> Result<(PrivateCopy, &'static RawDeviceType), TranspileError> {
        let external = Self::external(body)?;
        let opened = PrivateCopy::open(self.copy.path()).and_then(|(copy, library)| Ok((copy, Self::chosen(library, external)?)));
        opened.map_err(|cause| Self::failure(body, external, cause))
    }

    /// The device type of `library` that `external` names, or its only one; the cause when there is none such.
    fn chosen(library: &'static RawLibrary, external: &ExternalBody) -> Result<&'static RawDeviceType, String> {
        let device_types = Self::types_of(library);
        let names: Vec<&str> = device_types.iter().map(|device_type| device_type.name().as_str()).collect();
        match external.model.as_deref() {
            Some(model) => {
                let named = device_types.iter().find(|device_type| device_type.name().as_str() == model);
                named.copied().ok_or_else(|| format!("the library has no device type `{model}` (it has {names:?})"))
            }
            None => match device_types.as_slice() {
                [only] => Ok(*only),
                _ => Err(format!("the library has {} device types ({names:?}) and the `#[link]` names no `model`", names.len())),
            },
        }
    }

    /// The file the module links, as resolved.
    pub fn source(&self) -> &Path {
        &self.source
    }

    /// The copy that was opened.
    pub fn copy(&self) -> &Path {
        self.copy.path()
    }

    /// The names of the library's device types, in order.
    pub fn names(&self) -> Vec<&'static str> {
        Self::types_of(self.library).iter().map(|device_type| device_type.name().as_str()).collect()
    }

    /// The device types of `library`, in order.
    fn types_of(library: &'static RawLibrary) -> Vec<&'static RawDeviceType> {
        (0..library.device_types.len()).filter_map(|i| library.device_types.get(i)).collect()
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
    pub fn open(ir: &Ir, cache: &Cache) -> Result<ExternalLibraries, TranspileError> {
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
        self.linked(body)?.device_type(body)
    }

    /// The device type the external body `body` binds, from a copy of the library it links that is one instance's alone
    /// (`ExternalLibrary::private_device_type`).
    pub fn private_device_type(&self, body: Body<'_>) -> Result<(PrivateCopy, &'static RawDeviceType), TranspileError> {
        self.linked(body)?.private_device_type(body)
    }

    /// The library `body` links.
    fn linked(&self, body: Body<'_>) -> Result<&ExternalLibrary, TranspileError> {
        let external = ExternalLibrary::external(body)?;
        self.libraries
            .iter()
            .find(|library| library.source == external.library)
            .ok_or_else(|| ExternalLibrary::failure(body, external, "the library was never opened (a transpiler defect)".to_string()))
    }

    /// The libraries opened, in the order their first module is met.
    pub fn libraries(&self) -> &[ExternalLibrary] {
        &self.libraries
    }
}
