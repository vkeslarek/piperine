//! Shape-local validation (abi.md §9):
//! each of the fifteen rules refuses one planted defect in the resistor
//! (§11.1) or the D flip-flop (§11.4), naming the rule, the entry and its
//! origin; a zeroed entry is an unknown constant; an index is checked before
//! it is followed; the valid fixtures pass.

use piperine_abi::layout::{BIT, BYTE, F64, LOW};
use piperine_abi::raw::{
    RawShape, ShapeCell, DEFAULT, Partial, ShapeStatement, ambient, cell, fn_flag, global, input, kind, op, part, pin_flag, role, watch,
};
use piperine_abi::shape::{ShapeFunctionSpec, InputSpec, PinSpec, ReactionSpec, ShapeBuffer, ShapeRef, TermSpec, WatchSpec};
use piperine_abi::validate::{Rule, Validator};
use piperine_abi::layout::NONE;
use piperine_abi::raw::{
    GROUND, List, RawContinuousPin, RawCrossing, RawDiscretePin, RawEventPin, RawFunction, RawLimit, RawLinkage, RawOperatingPointVariable, RawPartial,
    RawRead, RawReaction, RawCommitSite, RawShapeTables, RawSmallSignalSource, RawTerm, RawTrace, RawWrite, SESSION_DEFAULT, ShapeField, ShapeLayout, Str,
    WHOLE_ARRAY, aspect, discrete_pin_flag, function_flag, leaf, linkage_kind, small_signal_source_kind, term_operator,
};
use piperine_abi::validate::{AccessUser, AccessMode, AccessTable, RawRefusal, RawRule, RawValidator};

use crate::specification_tables::SpecificationTables;

/// The specs of a shape, mutable before it is built.
#[derive(Clone, Default)]
struct Specs {
    pins: Vec<PinSpec<'static>>,
    terms: Vec<TermSpec<'static>>,
    inputs: Vec<InputSpec<'static>>,
    watches: Vec<WatchSpec<'static>>,
    functions: Vec<ShapeFunctionSpec<'static>>,
    reactions: Vec<ReactionSpec<'static>>,
}

impl Specs {
    fn build(self) -> ShapeRef {
        let mut s = ShapeBuffer::new();
        for p in self.pins {
            s.pin(p);
        }
        for t in self.terms {
            s.term(t);
        }
        for i in self.inputs {
            s.input(i);
        }
        for w in self.watches {
            s.watch(w);
        }
        for f in self.functions {
            s.function(f);
        }
        for r in self.reactions {
            s.reaction(r);
        }
        s.freeze()
    }
}

const R_DEFAULT: [u8; 8] = [0, 0, 0, 0, 0, 0x40, 0x8f, 0x40];

/// (rule, a defect planted in the raw shape, the entry the error names, its origin)
type RawRow = (Rule, fn(&mut RawShape), &'static str, &'static str);

/// (rule, the defect, the entry the error names, its origin)
type Row = (Rule, fn() -> Specs, &'static str, &'static str);

#[test]
fn every_shape_local_rule_is_enforced() {
    let table: [Row; 22] = [
        (Rule::UnknownConstant, || { let mut s = CheckedShapes::resistor(); s.terms[0].op = 9; s }, "term i", "res.msl:3:5"),
        (Rule::IndexOutOfRange, || { let mut s = CheckedShapes::resistor(); s.functions[0].reads[1].index = 7; s }, "function i", "res.msl:3:9"),
        (Rule::KindRole, || {
            let mut s = CheckedShapes::resistor();
            s.pins[1].role = role::GLOBAL;
            s.pins[1].global = global::TEMPERATURE;
            s
        }, "pin p", "res.msl:1:17"),
        (Rule::PartialNotF64, || { let mut s = CheckedShapes::resistor(); s.functions[0].partials[2].at = 8; s }, "function i", "res.msl:3:9"),
        (Rule::TermTargetNotContinuous, || { let mut s = CheckedShapes::resistor(); s.terms[0].plus = 0; s }, "term i", "res.msl:3:5"),
        (Rule::MixedSorts, || { let mut s = CheckedShapes::resistor(); s.functions[0].writes.push(CheckedShapes::pin_cell(0, part::VALUE)); s }, "function i", "res.msl:3:9"),
        (Rule::DiscreteReadsAnalog, || {
            let mut s = CheckedShapes::flip_flop();
            s.functions[0].reads.push(ShapeCell { kind: cell::AMBIENT, index: ambient::TIME, part: part::VALUE });
            s
        }, "function rise", "dff.msl:2:5"),
        (Rule::ChangedReadByWriter, || { let mut s = CheckedShapes::flip_flop(); s.functions[0].writes = vec![CheckedShapes::pin_cell(2, part::VALUE)]; s }, "function rise", "dff.msl:2:5"),
        (Rule::LimitCorrection, || CheckedShapes::resistor_writing_a_limit(0), "function i", "res.msl:3:9"),
        (Rule::QuietRead, || { let mut s = CheckedShapes::flip_flop(); s.pins[0].flags = pin_flag::QUIET; s }, "function rise", "dff.msl:2:5"),
        (Rule::ReactionOnNonEvent, || { let mut s = CheckedShapes::flip_flop(); s.reactions[0].on = vec![1]; s }, "reaction sample", "dff.msl:3:5"),
        (Rule::ParamAfterNonParam, || { let mut s = CheckedShapes::resistor(); s.pins.rotate_left(1); s.terms[0].plus = 0; s.terms[0].minus = 1; s }, "pin r", "res.msl:2:5"),
        (Rule::StatementOnContinuous, || {
            let mut s = CheckedShapes::flip_flop();
            s.pins.push(PinSpec { origin: "dff.msl:4:5", ..PinSpec::continuous("a", role::PRIVATE) });
            s.reactions[0].writes[0].pin = 4;
            s
        }, "reaction sample", "dff.msl:3:5"),
        (Rule::CrossEventNotEvent, || {
            let mut s = CheckedShapes::flip_flop();
            s.watches.push(WatchSpec {
                name: "up",
                origin: "dff.msl:5:5",
                kind: watch::CROSS,
                layout: &F64,
                event: 1,
                ttol: DEFAULT,
                etol: DEFAULT,
            });
            s
        }, "watch up", "dff.msl:5:5"),
        (Rule::TermBoundNotDiscreteF64, || { let mut s = CheckedShapes::resistor(); s.terms[0].abstol = 1; s }, "term i", "res.msl:3:5"),
        (Rule::EventNotEmpty, || { let mut s = CheckedShapes::flip_flop(); s.pins[3].layout = &BYTE; s }, "pin rise", "dff.msl:2:5"),
        (Rule::ContinuousNotF64, || { let mut s = CheckedShapes::resistor(); s.pins[1].layout = &BYTE; s }, "pin p", "res.msl:1:17"),
        (Rule::CheckNotBool, || {
            let mut s = CheckedShapes::resistor();
            s.pins[0].flags |= pin_flag::HAS_CHECK;
            s.pins[0].check = 1;
            s
        }, "pin r", "res.msl:2:5"),
        (Rule::QuietChangeRead, || {
            let mut s = CheckedShapes::flip_flop();
            s.pins[1].flags = pin_flag::QUIET;
            s.reactions[0].reads = vec![CheckedShapes::pin_cell(1, part::PREVIOUS)];
            s
        }, "reaction sample", "dff.msl:3:5"),
        (Rule::ArrayNotDiscrete, || { let mut s = CheckedShapes::resistor(); s.pins[1].count = 4; s }, "pin p", "res.msl:1:17"),
        (Rule::ArrayInitialValueLength, || {
            let mut s = CheckedShapes::flip_flop();
            s.pins[2].count = 4;
            s.pins[2].flags = pin_flag::HAS_INIT;
            s.pins[2].initial_value = &[0, 0, 0];
            s
        }, "pin q", "dff.msl:1:18"),
        (Rule::ElementOutOfRange, || {
            let mut s = CheckedShapes::flip_flop();
            s.pins[1].count = 4;
            s.reactions[0].elements = vec![4];
            s
        }, "reaction sample", "dff.msl:3:5"),
    ];
    // Defects below the specs (a list read by a stride the producer did not use).
    let raw_rows: [RawRow; 1] = [(
        Rule::UnreadableList,
        // SAFETY: the same live pointer and length, read by a stride that is refused.
        |s| s.terms = unsafe { piperine_abi::raw::List::from_raw_parts(s.terms.as_pointer(), s.terms.len(), 8) },
        "shape",
        "",
    )];
    for rule in Rule::ALL {
        let rows = table.iter().filter(|row| row.0 == rule).count() + raw_rows.iter().filter(|row| row.0 == rule).count();
        assert_eq!(rows, 1, "one row for {rule:?}");
    }
    for (rule, plant, entry, origin) in raw_rows {
        let built = CheckedShapes::resistor().build();
        let mut shape = *built.shape();
        plant(&mut shape);
        let err = Validator::validate(&shape).expect_err(&format!("{rule:?} is not refused"));
        assert_eq!((err.rule, err.entry.as_str(), err.origin.as_str()), (rule, entry, origin));
    }
    for (rule, plant, entry, origin) in table {
        let shape = plant().build();
        let err = Validator::validate(shape.shape()).expect_err(&format!("{rule:?} is not refused"));
        assert_eq!(err.rule, rule, "the planted {rule:?} defect is reported as {err}");
        assert_eq!(err.entry, entry, "{rule:?}");
        assert_eq!(err.origin, origin, "{rule:?}");
        assert!(err.to_string().contains(origin) && err.to_string().contains(entry));
    }

    // A3, the second half: with OWNS_CORRECTION, a partial against that limit.
    let mut s = CheckedShapes::resistor_writing_a_limit(fn_flag::OWNS_CORRECTION);
    assert!(Validator::validate(s.clone().build().shape()).is_ok(), "OWNS_CORRECTION and no partial against the limit is legal");
    s.functions[0].reads.push(ShapeCell { kind: cell::INPUT, index: 0, part: part::VALUE });
    s.functions[0].partials.push(Partial { write: 0, to: 0, read: 3, at: 0 });
    let err = Validator::validate(s.build().shape()).expect_err("a partial against the owned limit");
    assert_eq!((err.rule, err.entry.as_str()), (Rule::LimitCorrection, "function i"));
}

#[test]
fn a_zeroed_shape_entry_is_an_unknown_constant() {
    let zero_pin = PinSpec { kind: 0, role: 0, ..PinSpec::event("", role::PRIVATE) };
    let mut s = ShapeBuffer::new();
    s.pin(zero_pin);
    let err = Validator::validate(s.freeze().shape()).expect_err("a zeroed pin");
    assert_eq!(err.rule, Rule::UnknownConstant);

    let mut specs = CheckedShapes::resistor();
    specs.terms[0] = TermSpec { name: "", origin: "", op: 0, plus: 0, minus: 0, abstol: 0, max: 0 };
    let err = Validator::validate(specs.build().shape()).expect_err("a zeroed term");
    assert_eq!(err.rule, Rule::UnknownConstant);

    let mut specs = CheckedShapes::resistor();
    specs.functions[0].reads[0] = ShapeCell { kind: 0, index: 0, part: 0 };
    let err = Validator::validate(specs.build().shape()).expect_err("a zeroed cell");
    assert_eq!((err.rule, err.entry.as_str()), (Rule::UnknownConstant, "function i"));

    let mut specs = CheckedShapes::flip_flop();
    specs.reactions[0].writes[0] = ShapeStatement { pin: 2, offset: 0, len: 1, flags: 0x80, min_after: 0.0 };
    let err = Validator::validate(specs.build().shape()).expect_err("an unknown statement flag");
    assert_eq!((err.rule, err.entry.as_str()), (Rule::UnknownConstant, "reaction sample"));
}

#[test]
fn an_index_is_checked_before_it_is_followed() {
    for plant in [
        |s: &mut Specs| s.functions[0].reads[0].index = u32::MAX,
        |s: &mut Specs| s.functions[0].writes[0].index = u32::MAX,
        |s: &mut Specs| s.functions[0].partials[0].read = u32::MAX,
        |s: &mut Specs| s.terms[0].minus = u32::MAX - 2,
    ] {
        let mut specs = CheckedShapes::resistor();
        plant(&mut specs);
        let err = Validator::validate(specs.build().shape()).expect_err("an index of u32::MAX");
        assert_eq!(err.rule, Rule::IndexOutOfRange, "{err}");
    }
    for plant in [
        |s: &mut Specs| s.reactions[0].on[0] = u32::MAX,
        |s: &mut Specs| s.reactions[0].writes[0].pin = u32::MAX,
        |s: &mut Specs| s.reactions[0].reads[0].index = u32::MAX,
        |s: &mut Specs| s.reactions[0].writes[0].len = 3,
    ] {
        let mut specs = CheckedShapes::flip_flop();
        plant(&mut specs);
        let err = Validator::validate(specs.build().shape()).expect_err("an index out of range");
        assert_eq!((err.rule, err.entry.as_str()), (Rule::IndexOutOfRange, "reaction sample"), "{err}");
    }
}

#[test]
fn the_valid_fixtures_pass() {
    assert_eq!(Validator::validate(CheckedShapes::resistor().build().shape()), Ok(()));
    assert_eq!(Validator::validate(CheckedShapes::flip_flop().build().shape()), Ok(()));
    assert_eq!(Validator::validate(ShapeBuffer::new().freeze().shape()), Ok(()), "an empty shape");
    // The legal forms of the three bound rules: a CROSS watch firing an event
    // pin, a term bound read from a discrete F64 pin, a statement on a discrete pin.
    let mut ff = CheckedShapes::flip_flop();
    ff.watches.push(WatchSpec {
        name: "up",
        origin: "dff.msl:5:5",
        kind: watch::CROSS,
        layout: &F64,
        event: 3,
        ttol: DEFAULT,
        etol: DEFAULT,
    });
    assert_eq!(Validator::validate(ff.build().shape()), Ok(()));
    let mut res = CheckedShapes::resistor();
    res.terms[0].abstol = 0;
    res.terms[0].max = 0;
    assert_eq!(Validator::validate(res.build().shape()), Ok(()));
    // A `check` naming a discrete BOOL pin, and a QUIET pin read by value only.
    let mut ff = CheckedShapes::flip_flop();
    ff.pins.push(PinSpec { flags: pin_flag::HAS_CHECK, check: 0, ..PinSpec::discrete("k", role::PRIVATE, &BIT) });
    ff.pins[1].flags = pin_flag::QUIET;
    assert_eq!(Validator::validate(ff.build().shape()), Ok(()));
    // The flip-flop's pins are of every discrete kind the rules look at.
    let ff = CheckedShapes::flip_flop().build();
    let kinds: Vec<u32> = ff.shape().pins.iter().map(|p| p.kind).collect();
    assert_eq!(kinds, [kind::DISCRETE, kind::DISCRETE, kind::DISCRETE, kind::EVENT]);
}

#[test]
fn a_shape_with_an_unreadable_list_is_refused() {
    let built = CheckedShapes::resistor().build();
    let mut shape = *built.shape();
    // SAFETY: the shape's live pins, read by a stride below the element (refused).
    shape.pins = unsafe { piperine_abi::raw::List::from_raw_parts(shape.pins.as_pointer(), shape.pins.len(), size_of::<piperine_abi::raw::Pin>() - 8) };
    let err = Validator::validate(&shape).expect_err("a pin list read below its element size");
    assert_eq!(err.rule, Rule::UnreadableList);
    let mut shape = *built.shape();
    let mut f = *shape.functions.get(0).unwrap();
    // SAFETY: the function's live reads, read by a stride of 4 (refused).
    f.reads = unsafe { piperine_abi::raw::List::from_raw_parts(f.reads.as_pointer(), f.reads.len(), 4) };
    let fs = [f];
    shape.functions = piperine_abi::raw::List::from_slice(&fs);
    let err = Validator::validate(&shape).expect_err("a cell list read below its element size");
    assert_eq!((err.rule, err.entry.as_str()), (Rule::UnreadableList, "function i"));
}

#[test]
fn a_reaction_may_read_gmin_and_source_scale() {
    // ENV-01 (docs/spec Part IV §12.1.12, §14.4): a reaction and a discrete function read the
    // environment `gmin()` and `source_scale()` as the ambient inputs GMIN and SOURCE_SCALE.
    // FREQ stays refused in a reaction, TIME in a discrete function (it changes at every
    // instant and no event follows it).
    let ambient_cell = |index| ShapeCell { kind: cell::AMBIENT, index, part: part::VALUE };
    for index in [ambient::GMIN, ambient::SOURCE_SCALE] {
        let mut s = CheckedShapes::flip_flop();
        s.reactions[0].reads.push(ambient_cell(index));
        Validator::validate(s.build().shape()).unwrap_or_else(|e| panic!("a reaction reading ambient {index}: {e}"));
        let mut s = CheckedShapes::flip_flop();
        s.functions[0].reads.push(ambient_cell(index));
        Validator::validate(s.build().shape()).unwrap_or_else(|e| panic!("a discrete function reading ambient {index}: {e}"));
    }
    let mut s = CheckedShapes::flip_flop();
    s.reactions[0].reads.push(ambient_cell(ambient::FREQ));
    let e = Validator::validate(s.build().shape()).expect_err("FREQ in a reaction");
    assert_eq!(e.rule, Rule::UnknownConstant, "{e}");
    let mut s = CheckedShapes::flip_flop();
    s.functions[0].reads.push(ambient_cell(ambient::TIME));
    assert_eq!(Validator::validate(s.build().shape()).expect_err("TIME in a discrete function").rule, Rule::DiscreteReadsAnalog);
}

/// The shapes the validation tests check: a resistor, a flip-flop and a resistor writing a limit.
struct CheckedShapes;

impl CheckedShapes {
    /// The pin cell helper `pin_cell`.
    fn pin_cell(index: u32, part: u32) -> ShapeCell {
        ShapeCell { kind: cell::PIN, index, part }
    }

     // 1e3f64, little-endian

    /// abi.md §11.1, `PARAM` first: pins r=0, p=1, n=2; term "i" FLOW {p, n};
    /// fn "i": reads [p, n, r] writes [T0] partials (0←0) (0←1) (0←2).
    fn resistor() -> Specs {
        Specs {
            pins: vec![
                PinSpec {
                    origin: "res.msl:2:5",
                    flags: pin_flag::HAS_INIT,
                    initial_value: &R_DEFAULT,
                    ..PinSpec::discrete("r", role::PARAM, &F64)
                },
                PinSpec { origin: "res.msl:1:17", ..PinSpec::continuous("p", role::PORT) },
                PinSpec { origin: "res.msl:1:20", ..PinSpec::continuous("n", role::PORT) },
            ],
            terms: vec![TermSpec {
                name: "i",
                origin: "res.msl:3:5",
                op: op::FLOW,
                plus: 1,
                minus: 2,
                abstol: DEFAULT,
                max: DEFAULT,
            }],
            functions: vec![ShapeFunctionSpec {
                name: "i",
                origin: "res.msl:3:9",
                reads: vec![CheckedShapes::pin_cell(1, part::VALUE), CheckedShapes::pin_cell(2, part::VALUE), CheckedShapes::pin_cell(0, part::VALUE)],
                writes: vec![ShapeCell { kind: cell::TERM, index: 0, part: part::VALUE }],
                partials: (0..3).map(|read| Partial { write: 0, to: 0, read, at: 0 }).collect(),
                ..ShapeFunctionSpec::default()
            }],
            ..Specs::default()
        }
    }

    /// abi.md §11.4: pins clk=0, d=1 (PORT BIT); q=2 (PORT BIT, init LOW);
    /// rise=3 (PRIVATE event). fn "rise": reads [clk.VALUE, clk.PREVIOUS,
    /// clk.CHANGED] writes [rise]. reaction "sample": on [rise] reads [d]
    /// writes [S0 {q}].
    fn flip_flop() -> Specs {
        Specs {
            pins: vec![
                PinSpec { origin: "dff.msl:1:10", ..PinSpec::discrete("clk", role::PORT, &BIT) },
                PinSpec { origin: "dff.msl:1:15", ..PinSpec::discrete("d", role::PORT, &BIT) },
                PinSpec {
                    origin: "dff.msl:1:18",
                    flags: pin_flag::HAS_INIT,
                    initial_value: &LOW,
                    ..PinSpec::discrete("q", role::PORT, &BIT)
                },
                PinSpec { origin: "dff.msl:2:5", ..PinSpec::event("rise", role::PRIVATE) },
            ],
            functions: vec![ShapeFunctionSpec {
                name: "rise",
                origin: "dff.msl:2:5",
                reads: vec![CheckedShapes::pin_cell(0, part::VALUE), CheckedShapes::pin_cell(0, part::PREVIOUS), CheckedShapes::pin_cell(0, part::CHANGED)],
                writes: vec![CheckedShapes::pin_cell(3, part::CHANGED)],
                ..ShapeFunctionSpec::default()
            }],
            reactions: vec![ReactionSpec {
                name: "sample",
                origin: "dff.msl:3:5",
                on: vec![3],
                reads: vec![CheckedShapes::pin_cell(1, part::VALUE)],
                writes: vec![ShapeStatement { pin: 2, offset: 0, len: 1, flags: 0, min_after: 0.0 }],
                ..ReactionSpec::default()
            }],
            ..Specs::default()
        }
    }

    /// A resistor whose function also writes a `LIMIT` input "vd".
    fn resistor_writing_a_limit(flags: u32) -> Specs {
        let mut s = CheckedShapes::resistor();
        s.inputs.push(InputSpec { name: "vd", origin: "res.msl:4:5", kind: input::LIMIT });
        s.functions[0].flags = flags;
        s.functions[0].writes.push(ShapeCell { kind: cell::INPUT, index: 0, part: part::PROPOSED });
        s
    }
}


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
            commit_sites: Leaked::list(vec![RawCommitSite { target: Rows::write(aspect::DISCRETE_PIN_VALUE, 1), offset: 0, length: 1, flags: 0, minimum_delay: 0.0 }]),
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
    fn tables(&self) -> RawShapeTables<'static> {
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
        RawShapeTables {
            size: size_of::<RawShapeTables<'static>>() as u32,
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
    fn refusal(&self) -> Option<RawRefusal> {
        RawValidator::check(&self.tables()).err()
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
    fn tables_changed(&self, change: impl FnOnce(&mut RawShapeTables<'static>)) -> Option<RawRefusal> {
        let mut tables = self.tables();
        change(&mut tables);
        RawValidator::check(&tables).err()
    }
}

/// One case of one rule: what is planted, and the refusal that must name it.
struct PlantedCase {
    rule: RawRule,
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
    fn planted(rule: RawRule, label: &'static str, shape: SpecifiedShape, table: &'static str, name: &'static str, origin: &'static str) -> PlantedCase {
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
        let r = RawRule::UnrecognizedConstant;
        let i = RawRule::IndexOutOfRange;
        let n = RawRule::NotApplicable;
        vec![
            Self::planted(r, "a constant outside its group", Self::changed(|s| s.terms[0].operator = 9), "terms", "i", "t.msl:7:1"),
            Self::planted(r, "a flag that is not defined", Self::changed(|s| s.discrete_pins[0].flags = 32), "discrete_pins", "r", "t.msl:3:1"),
            Self::planted(r, "a presence bit that is not defined", Self::changed(|s| s.continuous_pins[0].present = 8), "continuous_pins", "p", "t.msl:1:1"),
            Self::planted(i, "an index past a table", Self::changed(|s| s.terms[0].positive = 7), "terms", "i", "t.msl:7:1"),
            Self::planted(i, "an element past an array", SpecifiedShape::valid().with_extra_read(RawRead { aspect: aspect::DISCRETE_PIN_VALUE, index: 2, element: 3 }), "functions", "f", "t.msl:9:1"),
            Self::planted(i, "WHOLE_ARRAY on a single value", SpecifiedShape::valid().with_extra_read(RawRead { aspect: aspect::DISCRETE_PIN_VALUE, index: 0, element: WHOLE_ARRAY }), "functions", "f", "t.msl:9:1"),
            Self::planted(i, "a field past the bytes of its layout", Self::changed(|s| s.variables[0].layout = Leaked::layout(leaf::F64, 2, 8)), "operating_point_variables", "v", "t.msl:8:1"),
            Self::planted(i, "a commit site past the bytes of its target", Self::changed(|s| s.reactions[0].commit_sites = Leaked::list(vec![RawCommitSite { target: Rows::write(aspect::DISCRETE_PIN_VALUE, 1), offset: 0, length: 2, flags: 0, minimum_delay: 0.0 }])), "reactions", "react", "t.msl:10:1"),
            Self::planted(n, "an optional field whose bit is clear", Self::changed(|s| s.continuous_pins[0].hold_potential = 1.0), "continuous_pins", "p", "t.msl:1:1"),
            Self::planted(n, "an element on an aspect that is not of a discrete pin", SpecifiedShape::valid().with_extra_read(RawRead { aspect: aspect::CONTINUOUS_PIN_VALUE, index: 0, element: 1 }), "functions", "f", "t.msl:9:1"),
            Self::planted(n, "an index on an aspect that names no table", SpecifiedShape::valid().with_extra_read(RawRead { aspect: aspect::TIME, index: 1, element: 0 }), "functions", "f", "t.msl:9:1"),
            Self::planted(n, "a port position on a linkage that is not PORT", Self::changed(|s| s.discrete_pins[1].linkage.port_position = 1), "discrete_pins", "flag", "t.msl:4:1"),
        ]
    }

    /// V5, V6, V7 and V9: linkage, values and the limit correction.
    fn linkage_values_and_limits() -> Vec<PlantedCase> {
        let b = RawRule::LinkageNotAllowed;
        let l = RawRule::LinkageRepeated;
        let v = RawRule::ValueNotAsRequired;
        let c = RawRule::LimitCorrection;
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
    fn unreadable() -> Vec<(&'static str, fn(&mut RawShapeTables<'static>), &'static str)> {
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
        assert_eq!((refusal.rule, refusal.table, refusal.name.as_str()), (RawRule::UnreadableList, "shape", list), "{label}");
    }
    assert_eq!(cases.len() + Cases::unreadable().len(), 25, "the 23 cases of V1 to V7 and V9, and two more of V3: WHOLE_ARRAY on a single value and a commit site range");
    for rule in RawRule::ALL.into_iter().filter(|rule| *rule != RawRule::AccessNotAllowed && *rule != RawRule::UnreadableList) {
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
        RawRule::UnrecognizedConstant,
        RawRule::IndexOutOfRange,
        RawRule::NotApplicable,
        RawRule::LinkageNotAllowed,
        RawRule::LinkageRepeated,
        RawRule::ValueNotAsRequired,
        RawRule::LimitCorrection,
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
    assert_eq!(unreadable.map(|refusal| refusal.rule), Some(RawRule::UnreadableList));
}

/// Repairs what one rule refused in the shape of the order test.
struct OrderRestore;

impl OrderRestore {
    /// Undoes the change the order test planted for `rule`.
    fn restore(shape: &mut SpecifiedShape, rule: RawRule) {
        match rule {
            RawRule::UnrecognizedConstant => shape.terms[0].operator = term_operator::DIRECT,
            RawRule::IndexOutOfRange => shape.terms[0].positive = 0,
            RawRule::NotApplicable => shape.continuous_pins[0].hold_potential = 0.0,
            RawRule::LinkageNotAllowed => shape.continuous_pins[1].linkage = Rows::linkage(linkage_kind::PORT, 1),
            RawRule::LinkageRepeated => shape.event_pins[0].linkage.port_position = 2,
            RawRule::ValueNotAsRequired => shape.discrete_pins[2].element_count = 3,
            _ => {
                let writes: Vec<RawWrite> = shape.functions[0].writes.iter().copied().take(1).collect();
                shape.functions[0].writes = Leaked::list(writes);
            }
        }
    }
}

#[test]
fn a_session_net_linked_from_the_wrong_table_is_refused() {
    for kind in [linkage_kind::TEMPERATURE, linkage_kind::ANALYSIS_DC, linkage_kind::SESSION_PARAMETER, linkage_kind::PARAMETER] {
        let mut shape = SpecifiedShape::valid();
        shape.event_pins[0].linkage = Rows::linkage(kind, 0);
        let refusal = shape.refusal().unwrap_or_else(|| panic!("an event pin on linkage kind {kind}"));
        assert_eq!((refusal.rule, refusal.table), (RawRule::LinkageNotAllowed, "event_pins"), "kind {kind}");
    }
    let mut shape = SpecifiedShape::valid();
    shape.discrete_pins[1].linkage = Rows::linkage(linkage_kind::START, 0);
    assert_eq!(shape.refusal().map(|refusal| (refusal.rule, refusal.table)), Some((RawRule::LinkageNotAllowed, "discrete_pins")));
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
    assert_eq!((refusal.rule, refusal.table, refusal.name.as_str()), (RawRule::LinkageRepeated, "discrete_pins", "r"));
    shape.discrete_pins[2].linkage.linkage_kind = linkage_kind::PRIVATE;
    assert_eq!(shape.refusal(), None, "a parameter and a private pin of one name are two pins, not two parameters");
}

#[test]
fn an_element_on_a_read_that_takes_none_is_refused() {
    for aspect in [aspect::CONTINUOUS_PIN_VALUE, aspect::EVENT_PIN_FIRED, aspect::TIME, aspect::TICK] {
        let shape = SpecifiedShape::valid().with_extra_read(RawRead { aspect, index: 0, element: 1 });
        let refusal = shape.refusal().unwrap_or_else(|| panic!("an element on aspect {aspect}"));
        assert_eq!((refusal.rule, refusal.table, refusal.name.as_str()), (RawRule::NotApplicable, "functions", "f"), "aspect {aspect}");
    }
    let taken = SpecifiedShape::valid().with_extra_read(RawRead { aspect: aspect::DISCRETE_PIN_PREVIOUS, index: 2, element: 2 });
    assert_eq!(taken.refusal().map(|refusal| refusal.rule), Some(RawRule::AccessNotAllowed), "V4 lets an element of an array through, and V8 refuses it in analog code");
    let reaction = Cases::changed(|s| s.reactions[0].reads = Leaked::list(vec![RawRead { aspect: aspect::DISCRETE_PIN_PREVIOUS, index: 2, element: 2 }]));
    assert_eq!(reaction.refusal(), None, "an element of an array is taken by the three aspects of a discrete pin");
}

#[test]
fn an_empty_shape_and_the_empty_layout_are_valid() {
    let empty = RawShapeTables {
        size: size_of::<RawShapeTables<'static>>() as u32,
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
    assert_eq!(RawValidator::check(&empty), Ok(()));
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
        let write = RawWrite { aspect: self.aspect, index: 0 };
        let pins = matches!(self.aspect, aspect::DISCRETE_PIN_VALUE | aspect::EVENT_PIN_FIRED);
        let firing = Rows::write(aspect::EVENT_PIN_FIRED, 0);
        match (self.user, self.mode) {
            (AccessUser::AnalogFunction, AccessMode::Read) => shape.functions.push(Rows::function("cell", "t.msl:20:1", vec![read], vec![Rows::write(aspect::TERM_VALUE, 0)], vec![])),
            (AccessUser::DigitalFunction, AccessMode::Read) => shape.functions.push(Rows::function("cell", "t.msl:20:1", vec![read], vec![firing], vec![])),
            (AccessUser::AnalogFunction, AccessMode::Write) if !pins => shape.functions.push(Rows::function("cell", "t.msl:20:1", vec![], vec![write], vec![])),
            (AccessUser::DigitalFunction, AccessMode::Write) => shape.functions.push(Rows::function("cell", "t.msl:20:1", vec![], vec![firing, write], vec![])),
            (AccessUser::Reaction, AccessMode::Read) => shape.reactions.push(Self::reaction(vec![read], vec![])),
            (AccessUser::Reaction, AccessMode::CommitTarget) => shape.reactions.push(Self::reaction(vec![], vec![RawCommitSite { target: write, offset: 0, length: 0, flags: 0, minimum_delay: 0.0 }])),
            _ => return None,
        }
        Some(shape)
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
    assert_eq!(specification.access_rows.len(), 13, "the table of 7.3 has thirteen rows");
    assert_eq!(AccessTable::ROWS.len(), 13);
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
                        (true, None) | (false, Some(RawRefusal { rule: RawRule::AccessNotAllowed, .. })) => {}
                        (allowed, other) => panic!("{name} {user:?} {word}: allowed {allowed}, validated as {other:?}"),
                    }
                }
            }
        }
    }
    assert!(tried >= 100 && refused > 50, "the cells were tried: {tried}, of which {refused} refused");
    let named: usize = specification.access_rows.iter().map(|row| row.aspect_names.len()).sum();
    assert_eq!(named, 24, "every aspect is in a row of the table");
}

#[test]
fn an_analog_function_that_reads_an_array_is_refused() {
    let read_array = |element| SpecifiedShape::valid().with_extra_read(RawRead { aspect: aspect::DISCRETE_PIN_VALUE, index: 2, element });
    for element in [0, 1, WHOLE_ARRAY] {
        let refusal = read_array(element).refusal().unwrap_or_else(|| panic!("element {element} of an array read by an analog function"));
        assert_eq!((refusal.rule, refusal.table, refusal.name.as_str()), (RawRule::AccessNotAllowed, "functions", "f"), "element {element}");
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
    assert_eq!(access(with(digital(vec![changed], vec![Rows::write(aspect::DISCRETE_PIN_VALUE, 1)]))), Some(RawRule::AccessNotAllowed), "condition 1");
    let mut untracked = with(digital(vec![Rows::read(aspect::DISCRETE_PIN_VALUE, 1)], vec![Rows::write(aspect::EVENT_PIN_FIRED, 0)]));
    untracked.discrete_pins[1].flags = discrete_pin_flag::UNTRACKED;
    assert_eq!(access(untracked.clone()), Some(RawRule::AccessNotAllowed), "condition 2 for a function");
    untracked.functions.pop();
    assert_eq!(access(untracked.clone()), None, "a reaction reads the value of an untracked pin");
    untracked.reactions[0].reads = Leaked::list(vec![Rows::read(aspect::DISCRETE_PIN_PREVIOUS, 1)]);
    assert_eq!(access(untracked), Some(RawRule::AccessNotAllowed), "and only its value");
    let both = with(digital(vec![], vec![Rows::write(aspect::DISCRETE_PIN_VALUE, 1), Rows::write(aspect::TERM_VALUE, 0)]));
    assert_eq!(access(both), Some(RawRule::AccessNotAllowed), "a function writes pins or analog tables, not both");
    let delayed = SpecifiedShape::valid().with_extra_write(Rows::write(aspect::TERM_DELAY, 0));
    assert_eq!(access(delayed.clone()), Some(RawRule::AccessNotAllowed), "the delay of a term that is not a DELAY");
    let mut delay_term = delayed;
    delay_term.terms[0].operator = term_operator::DELAY;
    assert_eq!(access(delay_term), None);
}
