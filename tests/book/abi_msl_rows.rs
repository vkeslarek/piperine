//! Scope: the table "What your MSL becomes" of chapter 18, "The device ABI". Each row of the table is run from an MSL
//! listing of this file: the listing is parsed, type-checked and elaborated through the language's own pipeline, the
//! module `M` of it is planned into a shape, the shape passes the validator of the device ABI, and the shape holds the
//! entry the row names. A row the compiler does not honor today holds the opposite, by name, under the gap of `GAPS.md`
//! that owns it, so that the test fails the day the gap closes. Each test opens with the inventory ids it holds, from
//! `tests/book/inventory.tsv`.

use piperine_abi::raw::{
    RawShape, aspect, discrete_pin_flag, linkage_kind, small_signal_source_kind, term_operator,
};
use piperine_abi::validate::Validator;
use piperine_ir::Ir;
use piperine_language::elaboration::Elaborator;
use piperine_language::pom::Design;
use piperine_plan::BodyPlan;

use crate::abi::AbiChapter;
use crate::abi_reference::ReferenceTables;

/// One row of the table: what the reader writes, a module that writes it, and what the shape of the module holds.
struct MslRow {
    /// The first cell of the row, as the Book prints it, without tags.
    written: &'static str,
    /// The source of the listing: a module `M`.
    source: &'static str,
    /// Whether the shape holds the entry the row names.
    holds: fn(&RawShape<'_>) -> bool,
    /// The gap of `GAPS.md` that owns the row when the compiler does not make the entry yet.
    gap: Option<&'static str>,
    /// What of the row the compiler does make today, for a row that has a gap.
    today: Option<fn(&RawShape<'_>) -> bool>,
}

/// What a shape holds, each question one method: the entries the rows of the table name.
struct Entries;

impl Entries {
    /// Whether a function of the shape reads or writes the aspect `wanted`.
    fn touches(shape: &RawShape<'_>, wanted: u32) -> bool {
        shape.functions.iter().any(|function| function.reads.iter().any(|read| read.aspect == wanted) || function.writes.iter().any(|write| write.aspect == wanted))
    }

    /// Whether the shape has a term of `operator`.
    fn has_term(shape: &RawShape<'_>, operator: u32) -> bool {
        shape.terms.iter().any(|term| term.operator == operator)
    }

    /// Whether the shape has a continuous pin of linkage `kind` named `name`.
    fn has_continuous(shape: &RawShape<'_>, name: Option<&str>, kind: u32) -> bool {
        shape.continuous_pins.iter().any(|pin| pin.linkage.linkage_kind == kind && name.is_none_or(|wanted| pin.name.as_str() == wanted))
    }

    /// A direct term between the pins named `p` and `n`.
    fn current_between_p_and_n(shape: &RawShape<'_>) -> bool {
        shape.terms.iter().any(|term| {
            let name = |index: u32| shape.continuous_pins.get(index as usize).map(|pin| pin.name.as_str());
            term.operator == term_operator::DIRECT && name(term.positive) == Some("p") && name(term.negative) == Some("n")
        })
    }

    /// Two direct terms and a private continuous pin for the current of the branch.
    fn voltage_contribution(shape: &RawShape<'_>) -> bool {
        shape.terms.iter().filter(|term| term.operator == term_operator::DIRECT).count() == 2 && Self::has_continuous(shape, None, linkage_kind::PRIVATE)
    }

    /// A derivative term, a delay term and a convolution term.
    fn derivative_delay_and_convolution(shape: &RawShape<'_>) -> bool {
        Self::has_term(shape, term_operator::TIME_DERIVATIVE) && Self::has_term(shape, term_operator::DELAY) && Self::has_term(shape, term_operator::CONVOLUTION)
    }

    /// One limit.
    fn limit(shape: &RawShape<'_>) -> bool {
        shape.limits.len() == 1
    }

    /// A small-signal source of each kind.
    fn noise_and_stimulus(shape: &RawShape<'_>) -> bool {
        let kinds: Vec<u32> = shape.small_signal_sources.iter().map(|source| source.small_signal_source_kind).collect();
        kinds.contains(&small_signal_source_kind::NOISE) && kinds.contains(&small_signal_source_kind::STIMULUS)
    }

    /// Two crossings, each firing an event pin that is private.
    fn crossings_and_their_events(shape: &RawShape<'_>) -> bool {
        shape.crossings.len() == 2 && shape.crossings.iter().all(|crossing| shape.event_pins.get(crossing.event_pin as usize).is_some_and(|event| event.linkage.linkage_kind == linkage_kind::PRIVATE))
    }

    /// A write of the step bound.
    fn step_bound(shape: &RawShape<'_>) -> bool {
        Self::touches(shape, aspect::STEP_BOUND)
    }

    /// An operating-point variable.
    fn operating_point_variable(shape: &RawShape<'_>) -> bool {
        !shape.operating_point_variables.is_empty()
    }

    /// A trace.
    fn trace(shape: &RawShape<'_>) -> bool {
        shape.traces.len() == 1
    }

    /// A read of each aspect of the call environment the row names.
    fn call_environment(shape: &RawShape<'_>) -> bool {
        [aspect::TIME, aspect::FREQUENCY, aspect::MINIMUM_CONDUCTANCE, aspect::SOURCE_SCALE].iter().all(|wanted| Self::touches(shape, *wanted))
    }

    /// A reaction triggered by a private event pin that a function fires.
    fn reaction_on_an_event(shape: &RawShape<'_>) -> bool {
        shape.reactions.iter().any(|reaction| {
            reaction.triggering_events.iter().any(|event| {
                let private = shape.event_pins.get(*event as usize).is_some_and(|pin| pin.linkage.linkage_kind == linkage_kind::PRIVATE);
                private && shape.functions.iter().any(|function| function.writes.iter().any(|write| write.aspect == aspect::EVENT_PIN_FIRED && write.index == *event))
            })
        })
    }

    /// A commit site with no delay and one with a delay.
    fn commit_sites_with_and_without_delay(shape: &RawShape<'_>) -> bool {
        let delays: Vec<f64> = shape.reactions.iter().flat_map(|reaction| reaction.commit_sites.iter().map(|site| site.minimum_delay)).collect();
        delays.contains(&0.0) && delays.iter().any(|delay| *delay > 0.0)
    }

    /// A parameter pin, a where-condition pin and the function that computes the condition.
    fn parameter_and_where_condition(shape: &RawShape<'_>) -> bool {
        let parameter = shape.discrete_pins.iter().any(|pin| pin.linkage.linkage_kind == linkage_kind::PARAMETER);
        let condition = shape.discrete_pins.iter().position(|pin| pin.flags & discrete_pin_flag::WHERE_CONDITION != 0);
        parameter && condition.is_some_and(|at| shape.functions.iter().any(|function| function.writes.iter().any(|write| write.aspect == aspect::DISCRETE_PIN_VALUE && write.index as usize == at)))
    }

    /// A private discrete pin for a signal.
    fn private_discrete_pin(shape: &RawShape<'_>) -> bool {
        shape.discrete_pins.iter().any(|pin| pin.name.as_str() == "s" && pin.linkage.linkage_kind == linkage_kind::PRIVATE)
    }

    /// A private discrete pin for the signal and a `PORT` continuous pin for the internal node `x`, never a private one.
    fn private_signal_and_port_node(shape: &RawShape<'_>) -> bool {
        Self::private_discrete_pin(shape)
            && Self::has_continuous(shape, Some("x"), linkage_kind::PORT)
            && !Self::has_continuous(shape, Some("x"), linkage_kind::PRIVATE)
    }

    /// Pins linked to the session nets of the temperature and the settle phase.
    fn session_nets(shape: &RawShape<'_>) -> bool {
        let temperature = shape.discrete_pins.iter().any(|pin| pin.linkage.linkage_kind == linkage_kind::TEMPERATURE);
        temperature && shape.event_pins.iter().any(|pin| pin.linkage.linkage_kind == linkage_kind::SETTLE)
    }

    /// A record-stream pin that a commit site of a reaction targets.
    fn record_stream_commit(shape: &RawShape<'_>) -> bool {
        shape.reactions.iter().any(|reaction| {
            reaction.commit_sites.iter().any(|site| {
                site.target.aspect == aspect::DISCRETE_PIN_VALUE
                    && shape.discrete_pins.get(site.target.index as usize).is_some_and(|pin| pin.flags & discrete_pin_flag::RECORD_STREAM != 0)
            })
        })
    }
}

impl MslRow {
    /// The sixteen rows of the table, in the order the Book prints them.
    fn all() -> Vec<MslRow> {
        let row = |written, source, holds, gap| MslRow { written, source, holds, gap, today: None };
        vec![
            row("a contribution i(p, n) +> x", "module M(p: Electrical, n: Electrical) { r: f64 = 1k; }\nanalog for M { i(p, n) +> v(p, n) / r; }", Entries::current_between_p_and_n, None),
            row("v(p, n) +> x", "module M(p: Electrical, n: Electrical) { dc: f64 = 1.0; }\nanalog for M { v(p, n) +> dc; }", Entries::voltage_contribution, None),
            row("ddt(a), delay(a, td), convolve(a, K, steady, response)", "module M(p: Electrical, n: Electrical) { c: f64 = 1n; signal q: Charge; }\nanalog for M { charge(q) +> c * v(p, n); i(p, n) +> ddt(q) + delay(p, 1n, 2n, b: n) + convolve(p, |lag| lag, 1.0, |f| (1.0, 0.0), b: n); }", Entries::derivative_delay_and_convolution, None),
            row("limit(a, …)", "module M(p: Electrical, n: Electrical) {}\nanalog for M { let vd = limit(p, |new, old| new, 1.0, b: n); i(p, n) +> vd; }", Entries::limit, None),
            row("noise(…), ac_stim(…)", "module M(p: Electrical, n: Electrical) {}\nanalog for M { i(p, n) +> noise(1e-20, \"thermal\") + ac_stim(1.0, 0.0); }", Entries::noise_and_stimulus, None),
            row("cross(a), above(a)", "module M(p: Electrical) { signal over: Tracked; signal x: Bit = false; signal y: Bit = false; }\nanalog for M { potential(over) +> v(p) - 0.5; }\ndigital for M { on cross(over) { x <- true; } on above(over) { y <- true; } }", Entries::crossings_and_their_events, None),
            row("bound_step(dt)", "module M(p: Electrical, n: Electrical) {}\nanalog for M { bound_step(1n); i(p, n) +> v(p, n); }", Entries::step_bound, None),
            row("a named let in an analog block", "module M(p: Electrical, n: Electrical) { r: f64 = 1k; }\nanalog for M { let g = v(p, n) / r; i(p, n) +> g; }", Entries::operating_point_variable, Some("H4")),
            row("emit in an analog block", "module M(p: Electrical, n: Electrical) {}\nanalog for M { emit(\"t\", v: v(p, n)); i(p, n) +> v(p, n); }", Entries::trace, None),
            row("now(), freq(), gmin(), source_scale()", "module M(p: Electrical, n: Electrical) {}\nanalog for M { i(p, n) +> (now() + freq() + gmin() + source_scale()) * v(p, n); }", Entries::call_environment, None),
            row("on clk.rise() { … }", "module M(in clk: Bit, in d: Bit, out q: Bit = false) {}\ndigital for M { on clk.rise() { q <- d; } }", Entries::reaction_on_an_event, None),
            row("q <- d, with or without after td", "module M(in clk: Bit, in d: Bit, out q: Bit = false, out e: Bit = false) {}\ndigital for M { on clk.rise() { q <- d; e <- d after 1n; } }", Entries::commit_sites_with_and_without_delay, None),
            row("a param r: f64; its where", "module M(p: Electrical, n: Electrical) { r: f64 = 1k where r > 0.0; }\nanalog for M { i(p, n) +> v(p, n) / r; }", Entries::parameter_and_where_condition, None),
            row("a signal; an internal node", "module M(p: Electrical) { signal x: Electrical; signal s: Bit = false; }\nanalog for M { i(p, x) +> v(p, x); }", Entries::private_signal_and_port_node, None),
            row("temperature(), settle", "module M(p: Electrical, n: Electrical) { signal x: Bit = false; }\nanalog for M { i(p, n) +> temperature().unwrap_or(300.0) * v(p, n); }\ndigital for M { on settle() { x <- true; } }", Entries::session_nets, None),
            row("emit in a reaction", "module M(in clk: Bit, in d: Bit) {}\ndigital for M { on clk.rise() { emit(\"e\", v: d); } }", Entries::record_stream_commit, None),
        ]
    }

    /// The shape of the module `M` of the listing, planned; an error says which stage refused.
    fn shape_of(&self) -> Result<(Ir, usize), String> {
        let design = Design::builder().source("top.msl", self.source).build();
        if let Some(diagnostic) = design.diagnostics().first() {
            return Err(format!("{}: {}", diagnostic.diagnostic.code, diagnostic.diagnostic.message));
        }
        let ir = Elaborator::new(&design).run("M").map_err(|diagnostics| format!("elaboration refused: {:?}", diagnostics.first().map(|diagnostic| &diagnostic.diagnostic.message)))?;
        let at = ir.bodies().position(|body| body.name() == "M").ok_or("no body M")?;
        Ok((ir, at))
    }
}

#[test]
fn each_row_of_the_table_of_what_a_module_becomes_is_run_from_a_listing() {
    // abi~ff1e7b28 is the definition of the nine kinds the rows name; the rows themselves state no value: each is
    // held by running its listing and reading the shape of the module (ABI-17, ABI-18)
    let html = AbiChapter::html();
    let at = html.find("<h3>What your MSL becomes</h3>").expect("the section");
    let section = ReferenceTables::of(&html[at..]);
    let printed: Vec<String> = section.table_rows().iter().map(|cells| ReferenceTables::plain(&cells[0])).collect();
    let rows = MslRow::all();
    assert_eq!(printed, rows.iter().map(|row| row.written.to_string()).collect::<Vec<_>>(), "the rows of the table, in order");

    let wired = section.table_rows().into_iter().find(|cells| ReferenceTables::plain(&cells[0]) == "a signal; an internal node").expect("the row of the internal node");
    let cell = ReferenceTables::plain(&wired[1]);
    assert!(cell.contains("PORT") && cell.contains("a node of its own"), "the row says the circuit wires a PORT pin to a node of its own: {cell}");

    let gaps = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("GAPS.md")).expect("GAPS.md");
    for row in &rows {
        let (ir, at) = row.shape_of().unwrap_or_else(|message| panic!("{}: the listing does not compile: {message}", row.written));
        let body = ir.bodies().nth(at).expect("the body");
        let plan = BodyPlan::build(body).unwrap_or_else(|error| panic!("{}: the body does not plan: {error:?}", row.written));
        let shape = plan.shape();
        Validator::check(shape).unwrap_or_else(|refusal| panic!("{}: the shape is refused: {refusal}", row.written));
        match row.gap {
            None => assert!((row.holds)(shape), "{}: the shape does not hold the entry the row names", row.written),
            Some(gap) => {
                assert!(row.today.is_none_or(|today| today(shape)), "{}: the part of the row the compiler makes today is gone", row.written);
                assert!(!(row.holds)(shape), "{}: the shape holds the entry now; close {gap} in GAPS.md and remove the gap from this row", row.written);
                assert!(gaps.contains(&format!("{gap} ")) || gaps.contains(&format!("| {gap} |")) || gaps.contains(&format!("**{gap} ")), "{}: GAPS.md has no entry {gap}", row.written);
            }
        }
    }
    assert_eq!(rows.iter().filter_map(|row| row.gap).collect::<Vec<_>>(), ["H4"], "the rows the compiler does not honor yet, each under the gap that owns it");
}
