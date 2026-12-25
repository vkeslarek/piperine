//! The state of discrete lowering (§12, §13): [`DigitalTables`], the carriers, drives, events, reactions and resolved
//! nets of a run, and [`DigitalScope`], the carrier context of the code being lowered.

use super::emitting_callables::EmittingCallable;
use super::event_values::{EventPart, EventSourceBinding};
use super::references::{BoundReference, ReferenceName};
use crate::elaboration::structure::bundle_references::{BoundBundle, BundleName};
use piperine_ir::ExpressionId as LoweredExpr;
use std::collections::BTreeMap;

use super::carriers::Structure;
use super::recorded_calls::{RecordedCallLog, RecordedFunctions};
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
    /// The recursion that emits whose functions are being lowered (`recorded_calls.rs`).
    pub(super) recording: Option<RecordedFunctions>,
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
    /// The names an array pattern of a closure parameter gives the nodes of an array the caller names (`|[a, b]| v(a, b)` called with a
    /// port), each with its node: no expression of the source names one element.
    pub(in crate::elaboration) element_nodes: BTreeMap<DeclarationId, piperine_ir::Terminal>,
    /// The `let`s of a discrete reference type whose carrier the run chooses (`references.rs`), and the elements of an array of
    /// carriers written in place that are such a choice (`written_arrays.rs`).
    pub(in crate::elaboration) references: BTreeMap<ReferenceName, BoundReference>,
    /// The value of each index the run computed on the way to an array of carriers a name was bound to or a commit writes: a read of
    /// the index through that name is this one (`references.rs`).
    pub(in crate::elaboration) array_indexes: BTreeMap<BodyExpressionId, LoweredExpr>,
    /// The parameters and the `let`s of a bundle type, each with the place it stands for or the one the run chose
    /// (`structure/bundle_references.rs`).
    pub(in crate::elaboration) bundles: BTreeMap<BundleName, BoundBundle>,
    /// The names of an expanded body that hold an `Event`, alone or in an aggregate, where the event itself is asked for (a head, a
    /// module-body `let`): each stands for its source (`event_values.rs`).
    pub(in crate::elaboration) event_sources: BTreeMap<DeclarationId, EventSourceBinding>,
    /// The parts still to be taken, the last first, of the aggregate whose events are being read (`pair.0`, `event_values.rs`).
    pub(in crate::elaboration) event_parts: Vec<EventPart>,
    /// The named variadics of the functions inlined at a call (§3.2.14), each bound to the fields the call gave it, a
    /// forwarded named variadic's included, in the order written.
    pub(in crate::elaboration) records: BTreeMap<DeclarationId, Vec<BoundField>>,
    /// The log of the function being lowered, one of a recursion that emits (`recorded_calls.rs`).
    pub(in crate::elaboration) record_log: Option<RecordedCallLog>,
    /// The names bound to a function value that writes records and has no value of its own, each with the one it stands for
    /// (`emitting_callables.rs`).
    pub(in crate::elaboration) emitting: BTreeMap<DeclarationId, EmittingCallable>,
    /// Code with no local of its own (a placement in an `analog` block, a value read over names): a `match` reads its scrutinee
    /// again at each test.
    pub(in crate::elaboration) no_locals: bool,
    /// Code of a reaction body: it runs, so a constant index past the end fails the run that reaches it (§1 rule 11).
    pub(in crate::elaboration) in_reaction: bool,
    /// The generation `for`s the code being lowered sits in and the ordinal of the iteration in each (`generation.rs`).
    pub(in crate::elaboration) ordinals: Vec<(DeclarationId, u32)>,
}
