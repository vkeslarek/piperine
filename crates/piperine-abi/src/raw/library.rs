//! The library and the device type of ABI §2, in the layout of the specification: what `piperine_abi_1` returns,
//! the device types it exports, and what `create` takes and gives.

use core::ffi::c_void;
use core::mem::size_of;

use super::{Bytes, List, MINOR, RawShape, Str};
use super::frames::{CreateFunction, DestroyFunction, EvaluateFunction, ReactFunction};

// listing library
/// What the symbol `piperine_abi_1` returns (ABI §2).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RawLibrary {
    /// The size of this descriptor in bytes.
    pub size: u32,
    /// The minor version the library implements.
    pub minor: u32,
    /// The library's name.
    pub name: Str<'static>,
    /// The library's build identifier.
    pub build: Str<'static>,
    /// The device types the library exports.
    pub device_types: List<'static, RawDeviceType>,
}

/// A device type: a default shape and the four entries that build and run its instances (ABI §2). Its fields are
/// crate-visible only: safe code builds a device type through the authoring surface
/// ([`implemented_by`](Self::implemented_by), [`made_by`](Self::made_by)), and foreign parts go through the
/// `unsafe` [`from_raw_parts`](Self::from_raw_parts).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RawDeviceType {
    /// The device type's name, the key a host looks it up by.
    pub(crate) name: Str<'static>,
    /// The shape of an instance created with an empty list of values.
    pub(crate) default_shape: *const RawShape<'static>,
    /// The producer's own data, not interpreted by the solver.
    pub(crate) data: *const c_void,
    /// Builds an instance.
    pub(crate) create: CreateFunction,
    /// Frees an instance.
    pub(crate) destroy: DestroyFunction,
    /// Runs a function.
    pub(crate) evaluate: EvaluateFunction,
    /// Runs a reaction.
    pub(crate) react: ReactFunction,
}
// end listing

/// The revision of `piperine-abi`: raised at every change of the sources of `raw`, while the contract stays at major 1
/// and minor 0 (ABI §11.1). A test holds it to a digest of those sources, recorded beside each number.
pub const REVISION: u32 = 5;

/// The build string of a producer built against this revision: `piperine-abi r<REVISION>` (ABI §11.5).
pub const REVISION_BUILD: &str = "piperine-abi r5";

impl RawLibrary {
    /// The prefix of a build string that names a revision of `piperine-abi` (ABI §11.5).
    pub const REVISION_PREFIX: &'static str = "piperine-abi r";

    /// The value `piperine_abi_1` returns for a producer that names this crate's revision in `build`
    /// ([`REVISION_BUILD`]), so a loader of another revision refuses it (ABI §11.5).
    pub fn revised(name: &'static str, device_types: &'static [RawDeviceType]) -> RawLibrary {
        RawLibrary::of(name, REVISION_BUILD, device_types)
    }

    /// The revision `build` names when it has the form `piperine-abi r<N>`; `None` for a build string of another
    /// form, which names no revision and which a loader refuses (ABI §11.5).
    pub fn build_revision(build: &str) -> Option<u32> {
        let digits = build.strip_prefix(Self::REVISION_PREFIX)?;
        (!digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit())).then(|| digits.parse().ok()).flatten()
    }

    /// The value `piperine_abi_1` returns, over device types built once (for example behind a `OnceLock`).
    pub fn of(name: &'static str, build: &'static str, device_types: &'static [RawDeviceType]) -> RawLibrary {
        RawLibrary {
            size: size_of::<RawLibrary>() as u32,
            minor: MINOR,
            name: Str::from_static(name),
            build: Str::from_static(build),
            device_types: List::from_slice(device_types),
        }
    }
}

impl RawDeviceType {
    /// A device type from foreign parts (a library loaded by its symbol, or a malformed device a test builds).
    ///
    /// # Safety
    ///
    /// `default_shape` points to a valid shape and the four entries keep the contracts of ABI §8 for as long as the
    /// device type is used (ABI §2.1: the library, its device types and their default shapes live until the process
    /// ends).
    pub const unsafe fn from_raw_parts(
        name: Str<'static>,
        default_shape: *const RawShape<'static>,
        data: *const c_void,
        create: CreateFunction,
        destroy: DestroyFunction,
        evaluate: EvaluateFunction,
        react: ReactFunction,
    ) -> RawDeviceType {
        RawDeviceType { name, default_shape, data, create, destroy, evaluate, react }
    }

    /// The device type of a device written against the authoring surface: its default shape and the C entries
    /// over [`DeviceImplementation`](crate::device::DeviceImplementation).
    pub fn implemented_by<D: crate::device::DeviceImplementation>(name: &'static str) -> RawDeviceType {
        crate::thunk::Thunk::<D>::implemented(name)
    }

    /// The device type of a `&'static` factory written against the authoring surface: the factory is the device
    /// type's data, its default shape the device type's.
    pub fn made_by<F: crate::device::DeviceFactory>(name: &'static str, factory: &'static F) -> RawDeviceType {
        crate::thunk::Thunk::<F>::made(name, factory)
    }

    /// The device type's name.
    pub fn name(&self) -> &Str<'static> {
        &self.name
    }

    /// The default shape.
    pub fn default_shape(&self) -> &RawShape<'static> {
        // SAFETY: ABI §2.1 "The library, its device types and their default shapes MUST stay valid and unwritten
        // until the process ends"; a device type is built only by the authoring surface, which holds a frozen
        // `'static` shape, or by the `unsafe` `from_raw_parts`, whose caller keeps `default_shape` valid.
        unsafe { &*self.default_shape }
    }

    /// The default shape's pointer, as the entry `create` reaches it through its device type.
    pub fn default_shape_pointer(&self) -> *const RawShape<'static> {
        self.default_shape
    }

    /// The producer's own data pointer.
    pub fn data(&self) -> *const c_void {
        self.data
    }

    /// The `create` entry.
    pub fn create(&self) -> CreateFunction {
        self.create
    }

    /// The `destroy` entry.
    pub fn destroy(&self) -> DestroyFunction {
        self.destroy
    }

    /// The `evaluate` entry.
    pub fn evaluate(&self) -> EvaluateFunction {
        self.evaluate
    }

    /// The `react` entry.
    pub fn react(&self) -> ReactFunction {
        self.react
    }
}

// SAFETY: ABI §2.1 and §12.4: a device type is immutable data and entries callable from any thread on distinct
// instances; its default shape lives, unwritten, until the process ends.
unsafe impl Send for RawDeviceType {}
// SAFETY: as for `Send` above.
unsafe impl Sync for RawDeviceType {}

/// The initial bytes of one parameter (ABI §2.5).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RawParameterValue<'a> {
    /// The index of the parameter in `discrete_pins` of the default shape.
    pub discrete_pin: u32,
    /// The bytes, of the size of the pin's layout.
    pub bytes: Bytes<'a>,
}

/// What `create` returns (ABI §8.2).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RawCreated {
    /// `status::OK` or `status::FAULT`.
    pub status: u32,
    /// The instance, non-null on `OK`.
    pub instance: *mut RawInstance,
    /// The shape that fits the values, valid on `OK`.
    pub shape: *const RawShape<'static>,
}

impl RawCreated {
    /// What a `create` that made no instance returns: `status`, a null instance and a null shape.
    pub const fn failed(status: u32) -> RawCreated {
        RawCreated { status, instance: core::ptr::null_mut(), shape: core::ptr::null() }
    }
}

/// An instance, which only its producer opens.
#[repr(C)]
#[derive(Debug)]
pub struct RawInstance {
    /// No byte: the solver never reads an instance.
    _opaque: [u8; 0],
}

/// The text a device leaves with `FAULT` or `RESHAPE` (ABI §8.1.4).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RawFailureMessage {
    /// A code of the device's choosing.
    pub code: u32,
    /// The number of bytes of `text` in use.
    pub length: u32,
    /// UTF-8 text, up to 248 bytes.
    pub text: [u8; RawFailureMessage::TEXT_CAPACITY],
}

impl RawFailureMessage {
    /// The capacity of `text` in bytes.
    pub const TEXT_CAPACITY: usize = 248;

    /// A message with no code and no text: what a caller hands a call before it runs (ABI §8.1.4).
    pub const EMPTY: RawFailureMessage = RawFailureMessage { code: 0, length: 0, text: [0; RawFailureMessage::TEXT_CAPACITY] };

    /// The message of `code` and `text`, the text cut to the capacity at a character boundary.
    pub fn of(code: u32, text: &str) -> RawFailureMessage {
        let mut cut = text.len().min(Self::TEXT_CAPACITY);
        while !text.is_char_boundary(cut) {
            cut -= 1;
        }
        let mut message = RawFailureMessage { code, length: cut as u32, ..Self::EMPTY };
        message.text[..cut].copy_from_slice(&text.as_bytes()[..cut]);
        message
    }

    /// The text in use, decoded lossily; a length past the capacity reads the whole capacity.
    pub fn text(&self) -> String {
        let length = (self.length as usize).min(Self::TEXT_CAPACITY);
        String::from_utf8_lossy(&self.text[..length]).into_owned()
    }
}
