//! Which receiver types have their methods closed (Appendix H rule 1). The methods themselves are the `extern "intrinsic"`
//! ones `std` declares (`std/numbers.msl`, `std/option.msl`, `std/sequences.msl`), found by the ordinary method lookup; a
//! name none of them declares is `E0161` on a type this file closes, and `P0001` on one the subset has not closed yet.

use super::Ty;

/// What a method no `impl` gives a receiver type is.
pub(super) enum Lookup {
    /// The receiver's methods are closed and it has no such method: `E0161` (Appendix H rule 1).
    Absent,
    /// The receiver's type has no closed set of methods in the subset yet: `P0001`.
    Uncatalogued,
}

pub(super) struct Catalogue;

impl Catalogue {
    /// What a method no `impl` gives a receiver of type `recv` is.
    pub(super) fn method(recv: &Ty) -> Lookup {
        match recv {
            Ty::F64 | Ty::F32 | Ty::F16 | Ty::F128 | Ty::GenericFloat { .. } | Ty::UInt(_) | Ty::Int(_) | Ty::GenericInteger { .. } | Ty::Bool | Ty::Option(_) | Ty::Array(..) | Ty::Range { .. } | Ty::Iterator { .. } => Lookup::Absent,
            Ty::Unit | Ty::Node(_) | Ty::AnyNode | Ty::Fn(..) | Ty::Module(_) | Ty::Enum(_) | Ty::Tuple(_) | Ty::Struct(_) | Ty::Carrier { .. } | Ty::Event | Ty::Str | Ty::Never | Ty::Param(_) | Ty::Record(_) => Lookup::Uncatalogued,
        }
    }
}
