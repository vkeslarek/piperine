//! The state of discrete lowering (§12, §13): [`DigitalTables`], the carriers, drives, events, reactions and resolved
//! nets of a run, and [`DigitalScope`], the carrier context of the code being lowered. Both go to `elab/digital/` with
//! the methods that read them.

use super::references::BoundReference;
use std::collections::BTreeMap;

use super::carriers::Structure;
use super::resolvers::ResolverBodies;
use crate::pom::{DeclarationId, BodyExpressionId};

/// What one run builds of the discrete side: the carriers, drives, events and reactions of the body being lowered, and
/// the resolved nets of the placed tree.
#[derive(Default)]
pub(in crate::elaboration) struct DigitalTables {
    /// The carriers, drives, events and reactions of the body being lowered.
    pub(in crate::elaboration) structure: Structure,
    /// The type each stream field was given over the whole design (`stream_fields.rs`).
    pub(in crate::elaboration) stream_fields: super::stream_fields::StreamFieldTypes,
    /// The resolved nets of the placed tree and their resolver bodies (`resolvers.rs`).
    pub(in crate::elaboration) resolvers: ResolverBodies,
}

/// One field of a named variadic bound at an inlined call (§3.2.14): its name and where its value is.
#[derive(Debug, Clone)]
pub(in crate::elaboration) struct BoundField {
    /// The field's name, as the call wrote it.
    pub(in crate::elaboration) name: String,
    /// The field's value.
    pub(in crate::elaboration) value: BoundValue,
}

/// Where the value of a bound field is: a text known at elaboration (§1.2.9), or the local the call's argument was
/// stored in.
#[derive(Debug, Clone)]
pub(in crate::elaboration) enum BoundValue {
    /// A `str` field: its text.
    Text(String),
    /// Any other field: the index of the local that holds it.
    Local(u32),
}

/// The carrier context of the code being lowered: the handles and texts the functions inlined at a call are bound to,
/// the iteration of generation it sits in, and whether it is a drive, which holds no local.
#[derive(Default)]
pub(in crate::elaboration) struct DigitalScope {
    /// The `&str` params of the functions inlined at a call (`records.rs`), bound to their text.
    pub(in crate::elaboration) texts: BTreeMap<DeclarationId, String>,
    /// The reference parameters of the functions inlined at a call (`references.rs`), each bound to the caller's argument: the
    /// name of a port or a signal of the frame, or `gnd`; and the `let`s bound to one carrier or node, each to its initializer.
    pub(in crate::elaboration) handles: BTreeMap<DeclarationId, BodyExpressionId>,
    /// The `let`s of a discrete reference type whose carrier the run chooses (`references.rs`).
    pub(in crate::elaboration) references: BTreeMap<DeclarationId, BoundReference>,
    /// The named variadics of the functions inlined at a call (§3.2.14), each bound to the fields the call gave it, a
    /// forwarded named variadic's included, in the order written.
    pub(in crate::elaboration) records: BTreeMap<DeclarationId, Vec<BoundField>>,
    /// Code with no local of its own (a drive): a `match` reads its scrutinee again at each test.
    pub(in crate::elaboration) no_locals: bool,
    /// The generation `for`s the code being lowered sits in and the ordinal of the iteration in each (`generation.rs`).
    pub(in crate::elaboration) ordinals: Vec<(DeclarationId, u32)>,
}
