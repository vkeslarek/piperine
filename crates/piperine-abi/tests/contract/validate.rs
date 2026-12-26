//! The validator of ABI §10: rules V1 to V9 in order, each refusing one planted defect by rule, table, entry and
//! origin; an index is checked before it is followed; the valid shapes pass.

use piperine_abi::layout::NONE;
use piperine_abi::raw::{
    GROUND, List, RawContinuousPin, RawCrossing, RawDiscretePin, RawEventPin, RawFunction, RawLimit, RawLinkage, RawOperatingPointVariable, RawPartial,
    RawRead, RawReaction, RawCommitSite, RawShape, RawSmallSignalSource, RawTerm, RawTrace, RawWrite, NO_LEAST_DELAY, SESSION_DEFAULT, ShapeField, ShapeLayout, Str,
    WHOLE_ARRAY, aspect, delay_interpolation, discrete_pin_flag, function_flag, leaf, linkage_kind, small_signal_source_kind, term_operator,
};
use piperine_abi::validate::{AccessUser, AccessMode, AccessTable, ValidationRefusal, Rule, Validator};

use crate::specification_tables::SpecificationTables;

// ─── The validator of the specification (ABI §10, rules V1 to V7 and V9) ───────────────────────────────────────────

/// The tables of a shape of the specification, owned, so that a case changes one field of a valid shape.
#[derive(Clone)]
struct SpecifiedShape {
    continuous_pins: Vec<RawContinuousPin<'static>>,
    discrete_pins: Vec<RawDiscretePin<'static>>,
    event_pins: Vec<RawEventPin<'static>>,
    terms: Vec<RawTerm<'static>>,
    functions: Vec<RawFunction<'static>>,
    reactions: Vec<RawReaction<'static>>,
    variables: Vec<RawOperatingPointVariable<'static>>,
}

/// Lists over storage that lives as long as the test process.
struct Leaked;

impl Leaked {
    /// A list of `items`.
    fn list<T>(items: Vec<T>) -> List<'static, T> {
        List::from_slice(Vec::leak(items))
    }

    /// A layout of one field of `leaf`, `count` of them, in `size` bytes.
    fn layout(leaf: u32, count: u32, size: u32) -> ShapeLayout<'static> {
        let field = ShapeField { name: Str::from_static("v"), leaf, offset: 0, count };
        ShapeLayout { size, align: size.max(1), fields: Leaked::list(vec![field]) }
    }
}

/// Rows of the tables, valid, to be changed by a case.
struct Rows;

impl Rows {
    /// A linkage of `kind` at `port_position`.
    fn linkage(kind: u32, port_position: u32) -> RawLinkage {
        RawLinkage { linkage_kind: kind, port_position, flags: 0 }
    }

    /// A continuous pin on port `position`.
    fn continuous(name: &'static str, origin: &'static str, position: u32) -> RawContinuousPin<'static> {
        RawContinuousPin {
            name: Str::from_static(name),
            origin: Str::from_static(origin),
            unit: Str::from_static("V"),
            linkage: Self::linkage(linkage_kind::PORT, position),
            present: 0,
            hold_potential: 0.0,
            potential_tolerance: 0.0,
            flow_tolerance: 0.0,
        }
    }

    /// A discrete pin of `layout` under `kind`.
    fn discrete(name: &'static str, origin: &'static str, layout: ShapeLayout<'static>, kind: u32) -> RawDiscretePin<'static> {
        RawDiscretePin {
            name: Str::from_static(name),
            origin: Str::from_static(origin),
            unit: Str::from_static(""),
            layout,
            linkage: Self::linkage(kind, 0),
            present: 0,
            flags: 0,
            initial_value: piperine_abi::raw::Bytes::from_slice(&[]),
            element_count: 0,
        }
    }

    /// A read of `aspect` at `index`.
    fn read(aspect: u32, index: u32) -> RawRead {
        RawRead { aspect, index, element: 0 }
    }

    /// A write of `aspect` at `index`.
    fn write(aspect: u32, index: u32) -> RawWrite {
        RawWrite { aspect, index }
    }

    /// A function of `name` with its lists.
    fn function(name: &'static str, origin: &'static str, reads: Vec<RawRead>, writes: Vec<RawWrite>, partials: Vec<RawPartial>) -> RawFunction<'static> {
        RawFunction {
            name: Str::from_static(name),
            origin: Str::from_static(origin),
            flags: 0,
            reads: Leaked::list(reads),
            writes: Leaked::list(writes),
            partials: Leaked::list(partials),
        }
    }
}

impl SpecifiedShape {
    /// A valid shape: two ports and a clock, a parameter, a flag and a three-element array, a term, an analog function
    /// that reads a pin and the parameter and declares a partial, and a reaction that commits to the flag.
    fn valid() -> SpecifiedShape {
        let real = || Leaked::layout(leaf::F64, 1, 8);
        let parameter = Rows::discrete("r", "t.msl:3:1", real(), linkage_kind::PARAMETER);
        let flag = Rows::discrete("flag", "t.msl:4:1", Leaked::layout(leaf::BOOL, 1, 1), linkage_kind::PRIVATE);
        let mut array = Rows::discrete("array", "t.msl:5:1", real(), linkage_kind::PRIVATE);
        array.present = 0b10;
        array.element_count = 3;
        let term = RawTerm {
            name: Str::from_static("i"),
            origin: Str::from_static("t.msl:7:1"),
            operator: term_operator::DIRECT,
            positive: 0,
            negative: GROUND,
            state_tolerance: SESSION_DEFAULT,
            maximum_delay: SESSION_DEFAULT,
            compaction_relative_tolerance: SESSION_DEFAULT,
            compaction_absolute_tolerance: SESSION_DEFAULT,
            interpolation: delay_interpolation::LINEAR,
        };
        let partial = RawPartial { write: 0, write_offset: 0, read: 0, read_offset: 0 };
        let analog = Rows::function(
            "f",
            "t.msl:9:1",
            vec![Rows::read(aspect::CONTINUOUS_PIN_VALUE, 0), Rows::read(aspect::DISCRETE_PIN_VALUE, 0)],
            vec![Rows::write(aspect::TERM_VALUE, 0)],
            vec![partial],
        );
        let reaction = RawReaction {
            name: Str::from_static("react"),
            origin: Str::from_static("t.msl:10:1"),
            flags: 0,
            triggering_events: Leaked::list(vec![0]),
            reads: Leaked::list(vec![Rows::read(aspect::DISCRETE_PIN_VALUE, 1)]),
            commit_sites: Leaked::list(vec![RawCommitSite { target: Rows::write(aspect::DISCRETE_PIN_VALUE, 1), offset: 0, length: 1, flags: 0, minimum_delay: NO_LEAST_DELAY }]),
        };
        let clock = RawEventPin { name: Str::from_static("clk"), origin: Str::from_static("t.msl:6:1"), linkage: Rows::linkage(linkage_kind::PORT, 2) };
        let variable = RawOperatingPointVariable { name: Str::from_static("v"), origin: Str::from_static("t.msl:8:1"), layout: real() };
        SpecifiedShape {
            continuous_pins: vec![Rows::continuous("p", "t.msl:1:1", 0), Rows::continuous("n", "t.msl:2:1", 1)],
            discrete_pins: vec![parameter, flag, array],
            event_pins: vec![clock],
            terms: vec![term],
            functions: vec![analog],
            reactions: vec![reaction],
            variables: vec![variable],
        }
    }

    /// The tables as the raw shape the validator reads.
    fn tables(&self) -> RawShape<'static> {
        let limit = RawLimit { name: Str::from_static("x"), origin: Str::from_static("t.msl:11:1") };
        let source = RawSmallSignalSource {
            name: Str::from_static("noise"),
            origin: Str::from_static("t.msl:12:1"),
            small_signal_source_kind: small_signal_source_kind::NOISE,
        };
        let crossing = RawCrossing {
            name: Str::from_static("cross"),
            origin: Str::from_static("t.msl:13:1"),
            event_pin: 0,
            time_tolerance: SESSION_DEFAULT,
            value_tolerance: SESSION_DEFAULT,
        };
        let trace = RawTrace { name: Str::from_static("trace"), origin: Str::from_static("t.msl:14:1"), layout: Leaked::layout(leaf::BOOL, 1, 1) };
        RawShape {
            size: size_of::<RawShape<'static>>() as u32,
            continuous_pins: Leaked::list(self.continuous_pins.clone()),
            discrete_pins: Leaked::list(self.discrete_pins.clone()),
            event_pins: Leaked::list(self.event_pins.clone()),
            terms: Leaked::list(self.terms.clone()),
            limits: Leaked::list(vec![limit]),
            small_signal_sources: Leaked::list(vec![source]),
            crossings: Leaked::list(vec![crossing]),
            operating_point_variables: Leaked::list(self.variables.clone()),
            traces: Leaked::list(vec![trace]),
            functions: Leaked::list(self.functions.clone()),
            reactions: Leaked::list(self.reactions.clone()),
        }
    }

    /// The refusal of this shape.
    fn refusal(&self) -> Option<ValidationRefusal> {
        Validator::check(&self.tables()).err()
    }

    /// A copy whose function `f` has `change` applied to it.
    fn with_function(mut self, change: impl FnOnce(&mut RawFunction<'static>)) -> SpecifiedShape {
        change(&mut self.functions[0]);
        self
    }

    /// A copy whose reads of function `f` are the valid two and `extra`.
    fn with_extra_read(self, extra: RawRead) -> SpecifiedShape {
        self.with_function(|function| {
            let mut reads: Vec<RawRead> = function.reads.iter().copied().collect();
            reads.push(extra);
            function.reads = Leaked::list(reads);
        })
    }

    /// A copy whose writes of function `f` are the valid one and `extra`.
    fn with_extra_write(self, extra: RawWrite) -> SpecifiedShape {
        self.with_function(|function| {
            let mut writes: Vec<RawWrite> = function.writes.iter().copied().collect();
            writes.push(extra);
            function.writes = Leaked::list(writes);
        })
    }

    /// A copy whose list `place` of the tables is changed by `change`, for the cases that change the shape itself.
    fn tables_changed(&self, change: impl FnOnce(&mut RawShape<'static>)) -> Option<ValidationRefusal> {
        let mut tables = self.tables();
        change(&mut tables);
        Validator::check(&tables).err()
    }
}

/// One case of one rule: what is planted, and the refusal that must name it.
struct PlantedCase {
    rule: Rule,
    label: &'static str,
    shape: SpecifiedShape,
    table: &'static str,
    name: &'static str,
    origin: &'static str,
}

/// The cases of ABI §10 that change a field of an entry.
struct Cases;

impl Cases {
    /// A case from a changed copy of the valid shape.
    fn planted(rule: Rule, label: &'static str, shape: SpecifiedShape, table: &'static str, name: &'static str, origin: &'static str) -> PlantedCase {
        PlantedCase { rule, label, shape, table, name, origin }
    }

    /// The valid shape changed by `change`.
    fn changed(change: impl FnOnce(&mut SpecifiedShape)) -> SpecifiedShape {
        let mut shape = SpecifiedShape::valid();
        change(&mut shape);
        shape
    }

    /// V2, V3 and V4: constants, indices and fields that must be zero.
    fn constants_and_indices() -> Vec<PlantedCase> {
        let r = Rule::UnrecognizedConstant;
        let i = Rule::IndexOutOfRange;
        let n = Rule::NotApplicable;
        vec![
            Self::planted(r, "a constant outside its group", Self::changed(|s| s.terms[0].operator = 9), "terms", "i", "t.msl:7:1"),
            Self::planted(r, "a linkage kind outside its group", Self::changed(|s| s.discrete_pins[1].linkage.linkage_kind = linkage_kind::ANALYSIS_DC_SWEEP + 1), "discrete_pins", "flag", "t.msl:4:1"),
            Self::planted(r, "a delay interpolation outside its group", Self::changed(|s| s.terms[0].interpolation = 0), "terms", "i", "t.msl:7:1"),
            Self::planted(r, "a flag that is not defined", Self::changed(|s| s.discrete_pins[0].flags = 32), "discrete_pins", "r", "t.msl:3:1"),
            Self::planted(r, "a presence bit that is not defined", Self::changed(|s| s.continuous_pins[0].present = 8), "continuous_pins", "p", "t.msl:1:1"),
            Self::planted(i, "an index past a table", Self::changed(|s| s.terms[0].positive = 7), "terms", "i", "t.msl:7:1"),
            Self::planted(i, "an element past an array", SpecifiedShape::valid().with_extra_read(RawRead { aspect: aspect::DISCRETE_PIN_VALUE, index: 2, element: 3 }), "functions", "f", "t.msl:9:1"),
            Self::planted(i, "WHOLE_ARRAY on a single value", SpecifiedShape::valid().with_extra_read(RawRead { aspect: aspect::DISCRETE_PIN_VALUE, index: 0, element: WHOLE_ARRAY }), "functions", "f", "t.msl:9:1"),
            Self::planted(i, "a field past the bytes of its layout", Self::changed(|s| s.variables[0].layout = Leaked::layout(leaf::F64, 2, 8)), "operating_point_variables", "v", "t.msl:8:1"),
            Self::planted(i, "a commit site past the bytes of its target", Self::changed(|s| s.reactions[0].commit_sites = Leaked::list(vec![RawCommitSite { target: Rows::write(aspect::DISCRETE_PIN_VALUE, 1), offset: 0, length: 2, flags: 0, minimum_delay: NO_LEAST_DELAY }])), "reactions", "react", "t.msl:10:1"),
            Self::planted(i, "a least delay past the discrete pins", Self::changed(|s| s.reactions[0].commit_sites = Leaked::list(vec![RawCommitSite { target: Rows::write(aspect::DISCRETE_PIN_VALUE, 1), offset: 0, length: 1, flags: 0, minimum_delay: 3 }])), "reactions", "react", "t.msl:10:1"),
            Self::planted(n, "an optional field whose bit is clear", Self::changed(|s| s.continuous_pins[0].hold_potential = 1.0), "continuous_pins", "p", "t.msl:1:1"),
            Self::planted(n, "an element on an aspect that is not of a discrete pin", SpecifiedShape::valid().with_extra_read(RawRead { aspect: aspect::CONTINUOUS_PIN_VALUE, index: 0, element: 1 }), "functions", "f", "t.msl:9:1"),
            Self::planted(n, "an index on an aspect that names no table", SpecifiedShape::valid().with_extra_read(RawRead { aspect: aspect::TIME, index: 1, element: 0 }), "functions", "f", "t.msl:9:1"),
            Self::planted(n, "a port position on a linkage that is not PORT", Self::changed(|s| s.discrete_pins[1].linkage.port_position = 1), "discrete_pins", "flag", "t.msl:4:1"),
        ]
    }

    /// V5, V6, V7 and V9: linkage, values and the limit correction.
    fn linkage_values_and_limits() -> Vec<PlantedCase> {
        let b = Rule::LinkageNotAllowed;
        let l = Rule::LinkageRepeated;
        let v = Rule::ValueNotAsRequired;
        let c = Rule::LimitCorrection;
        let partial = |write_offset, read_offset| RawPartial { write: 0, write_offset, read: 0, read_offset };
        vec![
            Self::planted(b, "a linkage kind in a table that does not allow it", Self::changed(|s| s.continuous_pins[0].linkage.linkage_kind = linkage_kind::PARAMETER), "continuous_pins", "p", "t.msl:1:1"),
            Self::planted(l, "port positions that are not the integers from 0", Self::changed(|s| s.event_pins[0].linkage.port_position = 0), "event_pins", "clk", "t.msl:6:1"),
            Self::planted(l, "two parameters of one name", Self::changed(|s| {
                s.discrete_pins[2].name = Str::from_static("r");
                s.discrete_pins[2].linkage.linkage_kind = linkage_kind::PARAMETER;
            }), "discrete_pins", "r", "t.msl:5:1"),
            Self::planted(v, "a partial byte that is not the start of a real", SpecifiedShape::valid().with_function(|f| f.partials = Leaked::list(vec![partial(4, 0)])), "functions", "f", "t.msl:9:1"),
            Self::planted(v, "a bound that names a pin without a real at byte 0", Self::changed(|s| s.terms[0].state_tolerance = 1), "terms", "i", "t.msl:7:1"),
            Self::planted(v, "a least delay that names a pin without a real at byte 0", Self::changed(|s| s.reactions[0].commit_sites = Leaked::list(vec![RawCommitSite { target: Rows::write(aspect::DISCRETE_PIN_VALUE, 1), offset: 0, length: 1, flags: 0, minimum_delay: 1 }])), "reactions", "react", "t.msl:10:1"),
            Self::planted(v, "a where condition without a boolean at byte 0", Self::changed(|s| s.discrete_pins[0].flags = discrete_pin_flag::WHERE_CONDITION), "discrete_pins", "r", "t.msl:3:1"),
            Self::planted(v, "an initial value that is not one element nor every element", Self::changed(|s| {
                s.discrete_pins[2].present = 0b11;
                s.discrete_pins[2].initial_value = piperine_abi::raw::Bytes::from_slice(&[0; 16]);
            }), "discrete_pins", "array", "t.msl:5:1"),
            Self::planted(v, "an element count of 0", Self::changed(|s| s.discrete_pins[2].element_count = 0), "discrete_pins", "array", "t.msl:5:1"),
            Self::planted(c, "a limit and a term without OWNS_LIMIT_CORRECTION", SpecifiedShape::valid().with_extra_write(Rows::write(aspect::LIMIT_PROPOSED, 0)), "functions", "f", "t.msl:9:1"),
            Self::planted(c, "OWNS_LIMIT_CORRECTION and a partial against the limit", SpecifiedShape::valid().with_extra_write(Rows::write(aspect::LIMIT_PROPOSED, 0)).with_extra_read(Rows::read(aspect::LIMIT_VALUE, 0)).with_function(|f| {
                f.flags = function_flag::OWNS_LIMIT_CORRECTION;
                f.partials = Leaked::list(vec![RawPartial { write: 0, write_offset: 0, read: 2, read_offset: 0 }]);
            }), "functions", "f", "t.msl:9:1"),
        ]
    }

    /// V1: lists that cannot be read; each changes the list of the shape itself.
    fn unreadable() -> Vec<(&'static str, fn(&mut RawShape<'static>), &'static str)> {
        vec![
            ("a stride under the element's size", |t| {
                // SAFETY: the same live pointer and length, read by a stride that is refused.
                t.terms = unsafe { List::from_raw_parts(t.terms.as_pointer(), t.terms.len(), 8) }
            }, "terms"),
            ("a stride that breaks the element's alignment", |t| {
                // SAFETY: the same live pointer and length, read by a stride that is refused.
                t.discrete_pins = unsafe { List::from_raw_parts(t.discrete_pins.as_pointer(), t.discrete_pins.len(), size_of::<RawDiscretePin<'static>>() + 4) }
            }, "discrete_pins"),
            ("a pointer that is misaligned", |t| {
                // SAFETY: one byte past a live pointer, read by the element's stride; refused before it is read.
                t.event_pins = unsafe { List::from_raw_parts(t.event_pins.as_pointer().cast::<u8>().add(1).cast(), t.event_pins.len(), t.event_pins.stride()) }
            }, "event_pins"),
        ]
    }
}

#[test]
fn every_case_of_every_rule_is_refused_with_its_rule_entry_and_origin() {
    assert_eq!(SpecifiedShape::valid().refusal(), None, "the shape the cases change is valid");
    let mut cases = Cases::constants_and_indices();
    cases.extend(Cases::linkage_values_and_limits());
    for case in &cases {
        let refusal = case.shape.refusal().unwrap_or_else(|| panic!("{} is not refused", case.label));
        assert_eq!(
            (refusal.rule, refusal.table, refusal.name.as_str(), refusal.origin.as_str()),
            (case.rule, case.table, case.name, case.origin),
            "{}: {refusal}",
            case.label
        );
    }
    for (label, plant, list) in Cases::unreadable() {
        let refusal = SpecifiedShape::valid().tables_changed(plant).unwrap_or_else(|| panic!("{label} is not refused"));
        assert_eq!((refusal.rule, refusal.table, refusal.name.as_str()), (Rule::UnreadableList, "shape", list), "{label}");
    }
    assert_eq!(cases.len() + Cases::unreadable().len(), 29, "the 23 cases of V1 to V7 and V9, two more of V3: WHOLE_ARRAY on a single value and a commit site range, and two more of V2: a delay interpolation outside its group (SM-25) and a linkage kind outside its group (SC28), and two of a least delay (ABI §7.5): a pin past the table and a pin that is no real");
    for rule in Rule::ALL.into_iter().filter(|rule| *rule != Rule::AccessNotAllowed && *rule != Rule::UnreadableList) {
        assert!(cases.iter().any(|case| case.rule == rule), "a case of {rule}");
    }
}

#[test]
fn the_first_rule_broken_is_the_one_reported() {
    // A shape that breaks two rules at once is refused with the earlier: the planted changes touch different entries.
    let mut shape = SpecifiedShape::valid();
    shape.terms[0].operator = 9; // V2
    shape.terms[0].positive = 7; // V3
    shape.continuous_pins[0].hold_potential = 1.0; // V4
    shape.continuous_pins[1].linkage = Rows::linkage(linkage_kind::PARAMETER, 0); // V5
    shape.event_pins[0].linkage.port_position = 0; // V6
    shape.discrete_pins[2].element_count = 0;
    shape.discrete_pins[2].present = 0b10; // V7
    shape.functions[0].flags = 0;
    shape = shape.with_extra_write(Rows::write(aspect::LIMIT_PROPOSED, 0)); // V9
    let expected = [
        Rule::UnrecognizedConstant,
        Rule::IndexOutOfRange,
        Rule::NotApplicable,
        Rule::LinkageNotAllowed,
        Rule::LinkageRepeated,
        Rule::ValueNotAsRequired,
        Rule::LimitCorrection,
    ];
    let mut reported = Vec::new();
    for _ in 0..expected.len() {
        let refusal = shape.refusal().expect("the shape is broken");
        reported.push(refusal.rule);
        OrderRestore::restore(&mut shape, refusal.rule);
    }
    assert_eq!(reported, expected, "each pass repairs the rule it reported, and the next in order is reported");
    assert_eq!(shape.refusal(), None);
    let unreadable = SpecifiedShape::valid().tables_changed(|t| {
        // SAFETY: the same live pointer and length, read by a stride that is refused.
        t.terms = unsafe { List::from_raw_parts(t.terms.as_pointer(), t.terms.len(), 8) };
        t.functions = List::empty();
    });
    assert_eq!(unreadable.map(|refusal| refusal.rule), Some(Rule::UnreadableList));
}

/// Repairs what one rule refused in the shape of the order test.
struct OrderRestore;

impl OrderRestore {
    /// Undoes the change the order test planted for `rule`.
    fn restore(shape: &mut SpecifiedShape, rule: Rule) {
        match rule {
            Rule::UnrecognizedConstant => shape.terms[0].operator = term_operator::DIRECT,
            Rule::IndexOutOfRange => shape.terms[0].positive = 0,
            Rule::NotApplicable => shape.continuous_pins[0].hold_potential = 0.0,
            Rule::LinkageNotAllowed => shape.continuous_pins[1].linkage = Rows::linkage(linkage_kind::PORT, 1),
            Rule::LinkageRepeated => shape.event_pins[0].linkage.port_position = 2,
            Rule::ValueNotAsRequired => shape.discrete_pins[2].element_count = 3,
            _ => {
                let writes: Vec<RawWrite> = shape.functions[0].writes.iter().copied().take(1).collect();
                shape.functions[0].writes = Leaked::list(writes);
            }
        }
    }
}

#[test]
fn each_bound_that_names_a_pin_without_a_real_is_refused_by_its_field() {
    // V7(b): pin 1 is a boolean, pin 0 the real parameter `r`. The two other bounds of a term are cases of the test above and of
    // `convolution`; here are the two that are left and the two tolerances of a crossing.
    let of_term = |pin: u32| -> [(&'static str, SpecifiedShape); 2] {
        [
            ("maximum_delay", Cases::changed(|s| s.terms[0].maximum_delay = pin)),
            ("compaction_relative_tolerance", Cases::changed(|s| s.terms[0].compaction_relative_tolerance = pin)),
        ]
    };
    for (field, shape) in of_term(1) {
        let refusal = shape.refusal().unwrap_or_else(|| panic!("{field} is not refused"));
        assert_eq!((refusal.rule, refusal.table, refusal.name.as_str(), refusal.origin.as_str()), (Rule::ValueNotAsRequired, "terms", "i", "t.msl:7:1"), "{refusal}");
        assert!(refusal.to_string().contains(&format!("{field} names pin flag")), "{refusal}");
    }
    let crossing = |field: &str, pin: u32| {
        SpecifiedShape::valid().tables_changed(|shape| {
            let mut crossing = *shape.crossings.get(0).expect("the shape has a crossing");
            match field {
                "time_tolerance" => crossing.time_tolerance = pin,
                _ => crossing.value_tolerance = pin,
            }
            shape.crossings = Leaked::list(vec![crossing]);
        })
    };
    for field in ["time_tolerance", "value_tolerance"] {
        let refusal = crossing(field, 1).unwrap_or_else(|| panic!("{field} is not refused"));
        assert_eq!((refusal.rule, refusal.table, refusal.name.as_str(), refusal.origin.as_str()), (Rule::ValueNotAsRequired, "crossings", "cross", "t.msl:13:1"), "{refusal}");
        assert!(refusal.to_string().contains(&format!("{field} names pin flag")), "{refusal}");
        assert_eq!(crossing(field, 0), None, "{field} names a real");
    }
    for (field, shape) in of_term(0) {
        assert_ne!(shape.refusal().map(|refusal| refusal.rule), Some(Rule::ValueNotAsRequired), "{field} names a real");
    }
}

#[test]
fn a_session_net_linked_from_the_wrong_table_is_refused() {
    for kind in [linkage_kind::TEMPERATURE, linkage_kind::ANALYSIS_DC, linkage_kind::SESSION_PARAMETER, linkage_kind::PARAMETER] {
        let mut shape = SpecifiedShape::valid();
        shape.event_pins[0].linkage = Rows::linkage(kind, 0);
        let refusal = shape.refusal().unwrap_or_else(|| panic!("an event pin on linkage kind {kind}"));
        assert_eq!((refusal.rule, refusal.table), (Rule::LinkageNotAllowed, "event_pins"), "kind {kind}");
    }
    let mut shape = SpecifiedShape::valid();
    shape.discrete_pins[1].linkage = Rows::linkage(linkage_kind::START, 0);
    assert_eq!(shape.refusal().map(|refusal| (refusal.rule, refusal.table)), Some((Rule::LinkageNotAllowed, "discrete_pins")));
    let mut shape = SpecifiedShape::valid();
    shape.event_pins[0].linkage = Rows::linkage(linkage_kind::START, 0);
    shape.continuous_pins[1].linkage = Rows::linkage(linkage_kind::PORT, 1);
    shape.event_pins.push(RawEventPin { name: Str::from_static("settle"), origin: Str::from_static("t.msl:15:1"), linkage: Rows::linkage(linkage_kind::SETTLE, 0) });
    shape.continuous_pins[0].linkage.port_position = 0;
    assert_eq!(shape.refusal(), None, "START and SETTLE are allowed in event_pins, and the ports are then 0 and 1");
}

#[test]
fn two_parameters_of_one_name_are_refused() {
    let mut shape = SpecifiedShape::valid();
    shape.discrete_pins[2].name = Str::from_static("r");
    shape.discrete_pins[2].linkage.linkage_kind = linkage_kind::PARAMETER;
    let refusal = shape.refusal().expect("two parameters named r");
    assert_eq!((refusal.rule, refusal.table, refusal.name.as_str()), (Rule::LinkageRepeated, "discrete_pins", "r"));
    shape.discrete_pins[2].linkage.linkage_kind = linkage_kind::PRIVATE;
    assert_eq!(shape.refusal(), None, "a parameter and a private pin of one name are two pins, not two parameters");
}

#[test]
fn an_element_on_a_read_that_takes_none_is_refused() {
    for aspect in [aspect::CONTINUOUS_PIN_VALUE, aspect::EVENT_PIN_FIRED, aspect::TIME, aspect::TICK] {
        let shape = SpecifiedShape::valid().with_extra_read(RawRead { aspect, index: 0, element: 1 });
        let refusal = shape.refusal().unwrap_or_else(|| panic!("an element on aspect {aspect}"));
        assert_eq!((refusal.rule, refusal.table, refusal.name.as_str()), (Rule::NotApplicable, "functions", "f"), "aspect {aspect}");
    }
    let taken = SpecifiedShape::valid().with_extra_read(RawRead { aspect: aspect::DISCRETE_PIN_PREVIOUS, index: 2, element: 2 });
    assert_eq!(taken.refusal().map(|refusal| refusal.rule), Some(Rule::AccessNotAllowed), "V4 lets an element of an array through, and V8 refuses it in analog code");
    let reaction = Cases::changed(|s| s.reactions[0].reads = Leaked::list(vec![RawRead { aspect: aspect::DISCRETE_PIN_PREVIOUS, index: 2, element: 2 }]));
    assert_eq!(reaction.refusal(), None, "an element of an array is taken by the three aspects of a discrete pin");
}

#[test]
fn an_empty_shape_and_the_empty_layout_are_valid() {
    let empty = RawShape {
        size: size_of::<RawShape<'static>>() as u32,
        continuous_pins: List::empty(),
        discrete_pins: List::empty(),
        event_pins: List::empty(),
        terms: List::empty(),
        limits: List::empty(),
        small_signal_sources: List::empty(),
        crossings: List::empty(),
        operating_point_variables: List::empty(),
        traces: List::empty(),
        functions: List::empty(),
        reactions: List::empty(),
    };
    assert_eq!(Validator::check(&empty), Ok(()));
    assert_eq!(NONE.size, 0);
}


// ─── Rule V8: the access table of ABI §7.3 ──────────────────────────────────────────────────────────────────────────

/// One use of an aspect, as a shape that holds only it.
struct AccessUse {
    user: AccessUser,
    mode: AccessMode,
    aspect: u32,
}

impl AccessUse {
    /// The valid shape with one more function or reaction that makes this use; none where the definition of a kind of
    /// function makes the cell impossible to build: an analog function does not write a pin.
    fn shape(&self) -> Option<SpecifiedShape> {
        let mut shape = SpecifiedShape::valid();
        shape.terms[0].operator = term_operator::DELAY;
        let read = RawRead { aspect: self.aspect, index: 0, element: 0 };
        // discrete pin 0 is a parameter, which nothing writes (ABI §5.2): the write of a discrete pin is of the flag
        let write = RawWrite { aspect: self.aspect, index: u32::from(self.aspect == aspect::DISCRETE_PIN_VALUE) };
        let pins = matches!(self.aspect, aspect::DISCRETE_PIN_VALUE | aspect::EVENT_PIN_FIRED);
        let firing = Rows::write(aspect::EVENT_PIN_FIRED, 0);
        if Self::is_kernel_aspect(self.aspect) {
            self.with_kernel_functions(&mut shape);
        }
        if self.aspect == aspect::TERM_OUTPUT {
            (shape.terms[0].positive, shape.terms[0].negative) = (GROUND, GROUND);
        }
        match (self.user, self.mode) {
            // an output is read under condition 6: of a term that names no pin, for what no solve needs
            (AccessUser::AnalogFunction, AccessMode::Read) if self.aspect == aspect::TERM_OUTPUT => {
                shape.functions.push(Rows::function("cell", "t.msl:20:1", vec![read], vec![Rows::write(aspect::OPERATING_POINT_VARIABLE_VALUE, 0)], vec![]))
            }
            // the lag is read under condition 4: by the function that writes the term's kernel value
            (AccessUser::AnalogFunction, AccessMode::Read) if self.aspect == aspect::TERM_KERNEL_LAG => {
                shape.functions.push(Rows::function("cell", "t.msl:20:1", vec![read], vec![Rows::write(aspect::TERM_KERNEL_VALUE, 0)], vec![]))
            }
            (AccessUser::AnalogFunction, AccessMode::Read) => shape.functions.push(Rows::function("cell", "t.msl:20:1", vec![read], vec![Rows::write(aspect::TERM_VALUE, 0)], vec![])),
            (AccessUser::DigitalFunction, AccessMode::Read) => shape.functions.push(Rows::function("cell", "t.msl:20:1", vec![read], vec![firing], vec![])),
            (AccessUser::AnalogFunction, AccessMode::Write) if !pins => shape.functions.push(Rows::function("cell", "t.msl:20:1", vec![], vec![write], vec![])),
            (AccessUser::DigitalFunction, AccessMode::Write) => shape.functions.push(Rows::function("cell", "t.msl:20:1", vec![], vec![firing, write], vec![])),
            (AccessUser::Reaction, AccessMode::Read) => shape.reactions.push(Self::reaction(vec![read], vec![])),
            (AccessUser::Reaction, AccessMode::CommitTarget) => shape.reactions.push(Self::reaction(vec![], vec![RawCommitSite { target: write, offset: 0, length: 0, flags: 0, minimum_delay: NO_LEAST_DELAY }])),
            _ => return None,
        }
        Some(shape)
    }

    /// Whether `number` is one of the four aspects of the kernel of a `CONVOLUTION` term (ABI §6.1.1).
    fn is_kernel_aspect(number: u32) -> bool {
        (aspect::TERM_KERNEL_LAG..=aspect::TERM_RESPONSE).contains(&number)
    }

    /// Makes the term a `CONVOLUTION` term with one writer of each kernel aspect (ABI §7.3, conditions 4 and 5), but
    /// the one the cell's own analog function writes: the lag's reader writes the kernel value.
    fn with_kernel_functions(&self, shape: &mut SpecifiedShape) {
        shape.terms[0].operator = term_operator::CONVOLUTION;
        let cell_writes = match (self.user, self.mode) {
            (AccessUser::AnalogFunction, AccessMode::Read) if self.aspect == aspect::TERM_KERNEL_LAG => Some(aspect::TERM_KERNEL_VALUE),
            (AccessUser::AnalogFunction, AccessMode::Write) => Some(self.aspect),
            _ => None,
        };
        let writers = [
            ("kernel", vec![RawRead { aspect: aspect::TERM_KERNEL_LAG, index: 0, element: 0 }], aspect::TERM_KERNEL_VALUE),
            ("steady", vec![], aspect::TERM_STEADY_GAIN),
            ("response", vec![RawRead { aspect: aspect::FREQUENCY, index: 0, element: 0 }], aspect::TERM_RESPONSE),
        ];
        for (name, reads, written) in writers {
            if cell_writes != Some(written) {
                shape.functions.push(Rows::function(name, "t.msl:21:1", reads, vec![Rows::write(written, 0)], vec![]));
            }
        }
    }

    /// A reaction that listens to the clock.
    fn reaction(reads: Vec<RawRead>, sites: Vec<RawCommitSite>) -> RawReaction<'static> {
        RawReaction {
            name: Str::from_static("cell"),
            origin: Str::from_static("t.msl:20:1"),
            flags: 0,
            triggering_events: Leaked::list(vec![0]),
            reads: Leaked::list(reads),
            commit_sites: Leaked::list(sites),
        }
    }
}

/// The three cells of ABI §7.3, by column.
struct Columns;

impl Columns {
    /// The users in the order of the columns of the table.
    const USERS: [AccessUser; 3] = [AccessUser::AnalogFunction, AccessUser::DigitalFunction, AccessUser::Reaction];

    /// The modes and the word that the table uses for each.
    const MODES: [(AccessMode, &'static str); 3] = [(AccessMode::Read, "read"), (AccessMode::Write, "write"), (AccessMode::CommitTarget, "commit target")];

    /// The number of the aspect the specification calls `name`.
    fn aspect_number(name: &str) -> u32 {
        let groups = piperine_abi::raw::SpecifiedConstants::groups();
        let group = groups.iter().find(|group| group.name == "aspect").expect("the aspect group");
        group.constants.iter().find(|(constant, _)| *constant == name).map(|(_, value)| *value as u32).unwrap_or_else(|| panic!("no aspect {name}"))
    }
}

#[test]
fn every_cell_outside_the_access_table_of_the_specification_is_refused() {
    let specification = SpecificationTables::read();
    assert_eq!(specification.access_rows.len(), 16, "the table of 7.3 has sixteen rows");
    assert_eq!(AccessTable::ROWS.len(), 16);
    let mut tried = 0;
    let mut refused = 0;
    for row in &specification.access_rows {
        for name in &row.aspect_names {
            let number = Columns::aspect_number(name);
            for (column, user) in Columns::USERS.into_iter().enumerate() {
                for (mode, word) in Columns::MODES {
                    let allowed = row.says(column, word);
                    assert_eq!(AccessTable::allows(user, number, mode), allowed, "{name} {user:?} {word}: the data and the specification differ");
                    let Some(shape) = (AccessUse { user, mode, aspect: number }).shape() else { continue };
                    let refusal = shape.refusal();
                    tried += 1;
                    refused += usize::from(!allowed);
                    match (allowed, refusal) {
                        (true, None) | (false, Some(ValidationRefusal { rule: Rule::AccessNotAllowed, .. })) => {}
                        (allowed, other) => panic!("{name} {user:?} {word}: allowed {allowed}, validated as {other:?}"),
                    }
                }
            }
        }
    }
    assert!(tried >= 100 && refused > 50, "the cells were tried: {tried}, of which {refused} refused");
    let named: usize = specification.access_rows.iter().map(|row| row.aspect_names.len()).sum();
    assert_eq!(named, 29, "every aspect is in a row of the table");
}

#[test]
fn an_output_is_read_of_a_term_that_names_no_pin_for_what_no_solve_needs() {
    // the shape with a delay term between `ends`, whose output one function reads to write `writes`
    let shape = |ends: (u32, u32), operator: u32, writes: Vec<RawWrite>| {
        let mut shape = SpecifiedShape::valid();
        (shape.terms[0].positive, shape.terms[0].negative) = ends;
        shape.terms[0].operator = operator;
        shape.functions.push(Rows::function("reader", "t.msl:20:1", vec![RawRead { aspect: aspect::TERM_OUTPUT, index: 0, element: 0 }], writes, vec![]));
        shape
    };
    let (ground, variable) = ((GROUND, GROUND), || vec![Rows::write(aspect::OPERATING_POINT_VARIABLE_VALUE, 0)]);
    assert!(shape(ground, term_operator::DELAY, variable()).refusal().is_none());
    let refused = [
        ("a term that names a pin", shape((0, GROUND), term_operator::DELAY, variable())),
        ("a term that keeps no history", shape(ground, term_operator::DIRECT, variable())),
        ("a step bound", shape(ground, term_operator::DELAY, vec![Rows::write(aspect::STEP_BOUND, 0)])),
        ("nothing written", shape(ground, term_operator::DELAY, vec![])),
    ];
    for (what, shape) in refused {
        let refusal = shape.refusal().unwrap_or_else(|| panic!("{what} is accepted"));
        assert!(refusal.rule == Rule::AccessNotAllowed && refusal.to_string().contains("condition 6"), "{what}: {refusal}");
    }
}

#[test]
fn a_write_or_a_commit_site_on_a_parameter_is_refused() {
    // ABI §5.2, chapter 10 V8: only the host writes a parameter; the same write and the same site on the flag are valid
    let written = |index: u32| {
        let mut shape = SpecifiedShape::valid();
        shape.functions.push(Rows::function("d", "t.msl:21:1", vec![], vec![Rows::write(aspect::DISCRETE_PIN_VALUE, index)], vec![]));
        shape.refusal()
    };
    let committed = |index: u32| {
        let site = RawCommitSite { target: Rows::write(aspect::DISCRETE_PIN_VALUE, index), offset: 0, length: 1, flags: 0, minimum_delay: NO_LEAST_DELAY };
        Cases::changed(|s| s.reactions[0].commit_sites = Leaked::list(vec![site])).refusal()
    };
    assert_eq!((written(1), committed(1)), (None, None), "the flag is a private pin");
    let refused = [(written(0), "functions", "d", "t.msl:21:1"), (committed(0), "reactions", "react", "t.msl:10:1")];
    for (refusal, table, name, origin) in refused {
        let refusal = refusal.unwrap_or_else(|| panic!("{name} targets the parameter r"));
        assert_eq!((refusal.rule, refusal.table, refusal.name.as_str(), refusal.origin.as_str()), (Rule::AccessNotAllowed, table, name, origin), "{refusal}");
        assert!(refusal.to_string().contains("the parameter r, which only the host writes"), "{refusal}");
    }
}

#[test]
fn an_analog_function_that_reads_an_array_is_refused() {
    let read_array = |element| SpecifiedShape::valid().with_extra_read(RawRead { aspect: aspect::DISCRETE_PIN_VALUE, index: 2, element });
    for element in [0, 1, WHOLE_ARRAY] {
        let refusal = read_array(element).refusal().unwrap_or_else(|| panic!("element {element} of an array read by an analog function"));
        assert_eq!((refusal.rule, refusal.table, refusal.name.as_str()), (Rule::AccessNotAllowed, "functions", "f"), "element {element}");
    }
    let mut mirror = SpecifiedShape::valid();
    mirror.discrete_pins[2].present = 0;
    mirror.discrete_pins[2].element_count = 0;
    let single = mirror.with_extra_read(RawRead { aspect: aspect::DISCRETE_PIN_VALUE, index: 2, element: 0 });
    assert_eq!(single.refusal(), None, "the single-valued mirror of an element is read instead");
    let reaction = Cases::changed(|s| s.reactions[0].reads = Leaked::list(vec![RawRead { aspect: aspect::DISCRETE_PIN_VALUE, index: 2, element: WHOLE_ARRAY }]));
    assert_eq!(reaction.refusal(), None, "a reaction reads an array");
}

#[test]
fn the_conditions_of_the_access_table_and_the_two_kinds_of_function_are_enforced() {
    let access = |shape: SpecifiedShape| shape.refusal().map(|refusal| refusal.rule);
    let digital = |reads: Vec<RawRead>, writes: Vec<RawWrite>| Rows::function("d", "t.msl:21:1", reads, writes, vec![]);
    let with = |function: RawFunction<'static>| {
        let mut shape = SpecifiedShape::valid();
        shape.functions.push(function);
        shape
    };
    let changed = Rows::read(aspect::DISCRETE_PIN_CHANGED, 1);
    assert_eq!(access(with(digital(vec![changed], vec![Rows::write(aspect::EVENT_PIN_FIRED, 0)]))), None, "condition 1 allows a firing");
    assert_eq!(access(with(digital(vec![changed], vec![Rows::write(aspect::DISCRETE_PIN_VALUE, 1)]))), Some(Rule::AccessNotAllowed), "condition 1");
    let mut untracked = with(digital(vec![Rows::read(aspect::DISCRETE_PIN_VALUE, 1)], vec![Rows::write(aspect::EVENT_PIN_FIRED, 0)]));
    untracked.discrete_pins[1].flags = discrete_pin_flag::UNTRACKED;
    assert_eq!(access(untracked.clone()), Some(Rule::AccessNotAllowed), "condition 2 for a function");
    untracked.functions.pop();
    assert_eq!(access(untracked.clone()), None, "a reaction reads the value of an untracked pin");
    untracked.reactions[0].reads = Leaked::list(vec![Rows::read(aspect::DISCRETE_PIN_PREVIOUS, 1)]);
    assert_eq!(access(untracked), Some(Rule::AccessNotAllowed), "and only its value");
    let both = with(digital(vec![], vec![Rows::write(aspect::DISCRETE_PIN_VALUE, 1), Rows::write(aspect::TERM_VALUE, 0)]));
    assert_eq!(access(both), Some(Rule::AccessNotAllowed), "a function writes pins or analog tables, not both");
    let delayed = SpecifiedShape::valid().with_extra_write(Rows::write(aspect::TERM_DELAY, 0));
    assert_eq!(access(delayed.clone()), Some(Rule::AccessNotAllowed), "the delay of a term that is not a DELAY");
    let mut delay_term = delayed;
    delay_term.terms[0].operator = term_operator::DELAY;
    assert_eq!(access(delay_term), None);
}

#[test]
fn core04_ac1_device_declares_whole_array_discrete_pin_changed() {
    // CORE-04 AC 1: the owner refuses, naming the rule, `WHOLE_ARRAY` on a pin's change (V4), a `size` under the
    // structure read (V1), a single-valued pin's initial value of another length (V7) and a second writer of one facet
    let named = |shape: &SpecifiedShape| shape.refusal().map(|refusal| (refusal.rule.number(), refusal.table, refusal.name));
    let changed = Cases::changed(|s| s.reactions[0].reads = Leaked::list(vec![RawRead { aspect: aspect::DISCRETE_PIN_CHANGED, index: 2, element: WHOLE_ARRAY }]));
    assert_eq!(named(&changed), Some(("V4", "reactions", "react".to_string())));
    let value = Cases::changed(|s| s.reactions[0].reads = Leaked::list(vec![RawRead { aspect: aspect::DISCRETE_PIN_VALUE, index: 2, element: WHOLE_ARRAY }]));
    assert_eq!(named(&value), None, "the value of the whole array is read");
    let short = SpecifiedShape::valid().tables_changed(|shape| shape.size -= 1).expect("a short shape is refused");
    assert_eq!((short.rule.number(), short.table, short.name.as_str()), ("V1", "shape", "size"));
    let initial = Cases::changed(|s| {
        s.discrete_pins[0].present = 1;
        s.discrete_pins[0].initial_value = piperine_abi::raw::Bytes::from_slice(&[0; 4]);
    });
    assert_eq!(named(&initial), Some(("V7", "discrete_pins", "r".to_string())));
    // two functions that write one facet: the kernel's response of a `CONVOLUTION` term
    let second = Cases::changed(|s| {
        s.terms[0].operator = term_operator::CONVOLUTION;
        let kernel = vec![RawRead { aspect: aspect::TERM_KERNEL_LAG, index: 0, element: 0 }];
        let frequency = vec![RawRead { aspect: aspect::FREQUENCY, index: 0, element: 0 }];
        for (name, reads, written) in [
            ("kernel", kernel, aspect::TERM_KERNEL_VALUE),
            ("steady", vec![], aspect::TERM_STEADY_GAIN),
            ("response", frequency.clone(), aspect::TERM_RESPONSE),
            ("again", frequency, aspect::TERM_RESPONSE),
        ] {
            s.functions.push(Rows::function(name, "t.msl:21:1", reads, vec![Rows::write(written, 0)], vec![]));
        }
    });
    let refusal = second.refusal().expect("a second writer is refused");
    assert_eq!((refusal.table, refusal.name.as_str()), ("terms", "i"), "{refusal}");
    assert!(refusal.to_string().contains("2 functions that write its TERM_RESPONSE"), "{refusal}");
}
