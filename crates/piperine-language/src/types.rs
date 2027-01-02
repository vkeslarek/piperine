//! # Type checking of the supported subset
//!
//! A bidirectional checker over POM ids. [`Types::check`] starts at one module of the root crate
//! and follows what it reaches: placements lead to modules, calls to functions, paths to
//! constants. The result is a side table keyed by POM ids; the [`Design`] is only borrowed and is
//! never written (the POM navigability rule).
//!
//! The result is a table or the reasons there is none, never both.

mod analog;
mod attributes;
mod callee;
mod carrier;
mod check;
mod generics;
mod module;
mod pattern;
mod placements;
mod result_table;
mod stage;
mod traits;
mod checked_type;
mod value;
pub(crate) mod stream_names;
mod crate_check;
mod discarded_values;
mod evaluated_instances;
mod folded_lengths;
mod reference_handles;
mod type_parts;

pub(crate) use self::attributes::AttributeCatalogue;
pub(crate) use self::carrier::coverage::ElementCoverage;
pub(crate) use self::evaluated_instances::EvaluatedInstance;
pub(crate) use self::value::operators::OperatorTrait;
pub(crate) use self::value::lengths::{RangeLength, WrittenNumber};
pub(crate) use self::module::streams::StreamFieldConflict;
pub use self::pattern::logic_pattern::{LogicPattern, PatternFault};
pub use self::{analog::nature::ResolveImpl, traits::impl_table::{BoundOracle, ImplEntry, ImplTable, ImplTarget}, traits::lookup::{AssociatedKind, AssociatedName, MethodLookup, MethodRank, MethodCandidates}, value::aggregate::FieldType, value::enums::EnumTag, value::widths::FloatText, generics::obligations::{LengthMeeting, Obligation}, generics::placed_term::PlacedTerm, generics::fold_values::FoldValues, generics::given_expression::GivenExpression, generics::argument_match::{AnyArgument, ArgumentMatch, MatchContext, MatchVerdict}, generics::substitution::Substitution, module::param_requirement::ParamRequirement, module::record::WrittenStream};
pub use crate::pom::CalleeMethod;
pub use self::stage::{Admits, Emits, InstancePlacement, PlacementClass, PositionRow, Stage, StageContract, StageLink, POSITIONS};
pub use self::{generics::generics::{GenericBound, ConstType, GenericParameter, GenericSignature, ParameterDefault, ParameterKind}, callee::{Builtin, Callee}, result_table::{AssociatedRead, BoundValues, InherentCandidate, InherentConstant, InherentDispatch, TraitArguments, ImplHeader, Instantiation, RecordArgument, Types}, checked_type::{Capture, CaptureSource, ConstTerm, DeferredLength, GenericInstances, GenericValue, Length, LengthMeasure, Nominal, RecordTypeField, RecordType, CheckedType, TypeSpelling}};
