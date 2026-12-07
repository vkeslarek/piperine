//! The library and the device type of ABI §2, in the layout of the specification. Nothing calls them yet:
//! they stand beside the present `Library` and `CallModule` until the raw layout flips.

use core::ffi::c_void;

use super::{Bytes, List, RawShapeTables, Str};
use super::frames::{CreateFunction, DestroyFunction, EvaluateFunction, ReactFunction};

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

/// A device type: a default shape and the four entries that build and run its instances (ABI §2). Its pointers are
/// crate-visible only, as those of the present `CallModule` are: safe code builds no device type from them; the flip adds
/// the constructor.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RawDeviceType {
    /// The device type's name.
    pub name: Str<'static>,
    /// The shape of an instance created with an empty list of values.
    pub(crate) default_shape: *const RawShapeTables<'static>,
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
    pub shape: *const RawShapeTables<'static>,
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
    pub text: [u8; 248],
}
