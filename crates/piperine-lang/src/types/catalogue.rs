//! The closed method catalogue: the rows of Appendix H.4 to H.7, one line each. A method outside a
//! complete receiver type's rows is `E0161` (rule 1); a receiver type without a catalogue is `P0001`.
//! The methods of the numbers and of `bool` (H.1 to H.3) are declared in `std/numbers.msl` and found
//! by the ordinary method lookup; their receivers have no row here.

use super::{Method, Ty};

/// What looking a method up on a receiver type found.
pub(super) enum Lookup {
    /// A row: its method, its argument types and its result.
    Row(Method, Vec<Ty>, Ty),
    /// A row of H.3 or H.4 whose arguments are typed from the receiver's payload and a closure's
    /// body (`ExpressionTyping::payload_row`).
    Payload(Method),
    /// The receiver's catalogue is complete and has no such row: `E0161` (Appendix H rule 1).
    Absent,
    /// The receiver's type has no catalogue in the subset yet: `P0001`.
    Uncatalogued,
}

pub(super) struct Catalogue;

impl Catalogue {
    /// The row named `name` for a receiver of type `recv`.
    pub(super) fn method(recv: &Ty, name: &str) -> Lookup {
        match recv {
            // H.1 to H.3: the methods are the `extern "intrinsic"` ones of `std/numbers.msl`, which the ordinary lookup found
            Ty::F64 | Ty::F32 | Ty::F16 | Ty::F128 | Ty::GenericFloat { .. } | Ty::UInt(_) | Ty::Int(_) | Ty::GenericInteger { .. } | Ty::Bool => Lookup::Absent,
            Ty::Option(inner) => Self::option(inner, name),
            Ty::Array(element, _) => Self::array(element, name),
            Ty::Range { element, iterable } => Self::range(element, *iterable, name),
            Ty::Iterator { element, reversible } => Self::iterator(element, *reversible, name),
            Ty::Unit | Ty::Node(_) | Ty::AnyNode | Ty::Fn(..) | Ty::Module(_) | Ty::Enum(_) | Ty::Tuple(_) | Ty::Struct(_) | Ty::Carrier { .. } | Ty::Event | Ty::Str | Ty::Never | Ty::Param(_) | Ty::Record(_) => Lookup::Uncatalogued,
        }
    }

    /// The rows of `[T; N]` (Appendix H.5): every receiver, argument and result is a value.
    fn array(element: &Ty, name: &str) -> Lookup {
        let usize_ty = Ty::UInt(64);
        let option = Ty::Option(Box::new(element.clone()));
        match name {
            "len" => Lookup::Row(Method::ArrayLen, vec![], usize_ty),
            "is_empty" => Lookup::Row(Method::ArrayIsEmpty, vec![], Ty::Bool),
            "iter" => Lookup::Row(Method::ArrayIter, vec![], Ty::Iterator { element: Box::new(element.clone()), reversible: true }),
            "contains" => Lookup::Payload(Method::ArrayContains),
            "first" => Lookup::Row(Method::ArrayFirst, vec![], option),
            "last" => Lookup::Row(Method::ArrayLast, vec![], option),
            "get" => Lookup::Row(Method::ArrayGet, vec![usize_ty], option),
            _ => Lookup::Absent,
        }
    }

    /// The rows of a range (Appendix H.6); an iterable range is also an iterator (H.7).
    fn range(element: &Ty, iterable: bool, name: &str) -> Lookup {
        match name {
            "contains" => Lookup::Row(Method::RangeContains, vec![element.clone()], Ty::Bool),
            "is_empty" => Lookup::Row(Method::RangeIsEmpty, vec![], Ty::Bool),
            _ if iterable => Self::iterator(element, true, name),
            _ => Lookup::Absent,
        }
    }

    /// The rows of an iterator of `element` (Appendix H.7); `rev` only when `reversible` (rule 3).
    fn iterator(element: &Ty, reversible: bool, name: &str) -> Lookup {
        let iterator = |item: Ty, reversible: bool| Ty::Iterator { element: Box::new(item), reversible };
        match name {
            "map" => Lookup::Payload(Method::IteratorMap),
            "filter" => Lookup::Payload(Method::IteratorFilter),
            "fold" => Lookup::Payload(Method::IteratorFold),
            "sum" => Lookup::Payload(Method::IteratorSum),
            "zip" => Lookup::Payload(Method::IteratorZip),
            "any" => Lookup::Payload(Method::IteratorAny),
            "all" => Lookup::Payload(Method::IteratorAll),
            "count" => Lookup::Row(Method::IteratorCount, vec![], Ty::UInt(64)),
            "enumerate" => Lookup::Row(Method::IteratorEnumerate, vec![], iterator(Ty::Tuple(vec![Ty::UInt(64), element.clone()]), reversible)),
            "rev" if reversible => Lookup::Row(Method::IteratorRev, vec![], iterator(element.clone(), true)),
            _ => Lookup::Absent,
        }
    }

    /// The rows of `Option<T>` (Appendix H.4).
    fn option(inner: &Ty, name: &str) -> Lookup {
        match name {
            "is_some" => Lookup::Row(Method::IsSome, vec![], Ty::Bool),
            "is_none" => Lookup::Row(Method::IsNone, vec![], Ty::Bool),
            "unwrap" => Lookup::Row(Method::Unwrap, vec![], inner.clone()),
            "unwrap_or" => Lookup::Row(Method::UnwrapOr, vec![inner.clone()], inner.clone()),
            "or" => Lookup::Row(Method::Or, vec![Ty::Option(Box::new(inner.clone()))], Ty::Option(Box::new(inner.clone()))),
            "expect" => Lookup::Payload(Method::Expect),
            "unwrap_or_else" => Lookup::Payload(Method::UnwrapOrElse),
            "map" => Lookup::Payload(Method::Map),
            "and_then" => Lookup::Payload(Method::AndThen),
            _ => Lookup::Absent,
        }
    }
}

