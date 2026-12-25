//! Commits drawn at random against the rules of part IV §12.1 worked out here: modules whose reactions commit
//! overlapping places of one carrier (the whole, an element by a constant or a variable index, a nested array, a field, in a
//! loop, under a condition, with no delay or with two), each run fused and with every instance its own device. The model
//! orders by the instant made, the reaction, the statement and the run (§12.1.2) and transports per statement and byte
//! (§12.1.4). The seeds are fixed, so a run repeats.

use piperine_numbers_fixtures::random::ShiftGenerator;
use piperine_parity::fused_run::{FusedRun, Observed};

use crate::cases::{Case, CaseSource, Elaboration};

/// An instant of the model: a tick of one femtosecond and a microstep.
type ModelInstant = (i64, u32);

/// How the four bytes of a carrier are typed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CarrierForm {
    /// `[u8; 4]`.
    Flat,
    /// `[[u8; 2]; 2]`.
    Grid,
    /// `Rec`: a `u8`, then a `[u8; 3]`.
    Record,
}

impl CarrierForm {
    /// Its type.
    fn type_text(self) -> &'static str {
        match self {
            CarrierForm::Flat => "[u8; 4]",
            CarrierForm::Grid => "[[u8; 2]; 2]",
            CarrierForm::Record => "Rec",
        }
    }

    /// The value of this type, or of the part of it that `cells` bytes make, whose bytes are `cells`.
    fn value_text(self, cells: &[String]) -> String {
        match (self, cells.len()) {
            (_, 1) => cells[0].clone(),
            (CarrierForm::Grid, 4) => format!("[[{}, {}], [{}, {}]]", cells[0], cells[1], cells[2], cells[3]),
            (CarrierForm::Record, 4) => format!("Rec {{ x: {}, y: [{}, {}, {}] }}", cells[0], cells[1], cells[2], cells[3]),
            _ => format!("[{}]", cells.join(", ")),
        }
    }

    /// The places a statement may commit, as `(before the index, elements indexed, after it, first byte, bytes)`; no element
    /// indexed for a place with a fixed position.
    fn places(self) -> &'static [(&'static str, u8, &'static str, usize, usize)] {
        match self {
            CarrierForm::Flat => &[("", 0, "", 0, 4), ("[2]", 0, "", 2, 1), ("", 4, "", 0, 1)],
            CarrierForm::Grid => &[("", 0, "", 0, 4), ("[1]", 0, "", 2, 2), ("", 2, "", 0, 2), ("", 2, "[1]", 1, 1), ("[1]", 2, "", 2, 1)],
            CarrierForm::Record => &[("", 0, "", 0, 4), (".x", 0, "", 0, 1), (".y", 0, "", 1, 3), (".y", 3, "", 1, 1)],
        }
    }

    /// How far apart the elements a place of `(elements, bytes)` indexes are: a grid indexed by row is two bytes a step.
    fn stride(self, prefix: &str) -> usize {
        if self == CarrierForm::Grid && prefix.is_empty() { 2 } else { 1 }
    }
}

/// The delay of a statement.
#[derive(Clone, Copy, Debug)]
enum CommitDelay {
    /// No `after`.
    None,
    /// One of two delays, in nanoseconds, by the parity of the count of edges.
    ByParity(i64, i64),
}

impl CommitDelay {
    /// Its text after the committed value.
    fn text(self) -> String {
        match self {
            CommitDelay::None => String::new(),
            CommitDelay::ByParity(even, odd) => format!(" after if n % 2 == 0 {{ {even}n }} else {{ {odd}n }}"),
        }
    }

    /// The instant a commit made at `made`, the count of edges at `n`, is due at.
    fn due(self, made: ModelInstant, n: u8) -> ModelInstant {
        match self {
            CommitDelay::None => (made.0, made.1 + 1),
            CommitDelay::ByParity(even, odd) => (made.0 + 1_000_000 * if n.is_multiple_of(2) { even } else { odd }, 0),
        }
    }
}

/// One statement: a commit, run under a condition, in a loop of three, or once.
#[derive(Clone, Debug)]
struct RandomStatement {
    /// Its place, one of `CarrierForm::places`.
    place: (&'static str, u8, &'static str, usize, usize),
    /// How far apart the elements the place indexes are, in bytes.
    stride: usize,
    /// What the variable index adds to the count of edges.
    shift: u8,
    /// What each byte committed adds to the count of edges.
    adds: Vec<u8>,
    /// Whether it stands in a loop of three, whose variable moves its index and its value.
    looped: bool,
    /// The parity of the count of edges it runs at; `None` for both.
    parity: Option<u8>,
    /// Its delay.
    delay: CommitDelay,
}

impl RandomStatement {
    /// A statement on a carrier of `form`, with a delay when `delayed` and the draw says so.
    fn draw(random: &mut ShiftGenerator, form: CarrierForm, delayed: bool) -> RandomStatement {
        let mut below = |bound: u64| (random.next_bits() >> 20) % bound;
        let places = form.places();
        let place = places[below(places.len() as u64) as usize];
        RandomStatement {
            place,
            stride: form.stride(place.0),
            shift: below(4) as u8,
            adds: (0..place.4).map(|_| below(100) as u8).collect(),
            looped: below(3) == 0,
            parity: (below(4) == 0).then(|| below(2) as u8),
            delay: if delayed && below(3) > 0 { CommitDelay::ByParity([2, 7, 13, 21][below(4) as usize], [3, 8, 11, 17][below(4) as usize]) } else { CommitDelay::None },
        }
    }

    /// Its text in a reaction that commits `o`, a carrier of `form`.
    fn text(&self, form: CarrierForm) -> String {
        let (prefix, elements, suffix, _, _) = self.place;
        let step = if self.looped { " + i" } else { "" };
        let index = if elements == 0 { String::new() } else { format!("[(n + {}{step}) % {elements}]", self.shift) };
        let cells: Vec<String> = self.adds.iter().map(|add| format!("n + {add}{step}")).collect();
        let mut text = format!("o{prefix}{index}{suffix} <- {}{};", form.value_text(&cells), self.delay.text());
        if self.looped {
            text = format!("for i in 0u8..3 {{ {text} }}");
        }
        match self.parity {
            Some(parity) => format!("if n % 2 == {parity} {{ {text} }}"),
            None => text,
        }
    }

    /// The commits of one run of its reaction with the count of edges at `n`: each one's first byte and bytes, in order.
    fn commits(&self, n: u8) -> Vec<(usize, Vec<u8>)> {
        if self.parity.is_some_and(|parity| n % 2 != parity) {
            return Vec::new();
        }
        let (_, elements, _, first, _) = self.place;
        let runs = if self.looped { 0..3u8 } else { 0..1 };
        runs.map(|i| {
            let element = if elements == 0 { 0 } else { usize::from((n + self.shift + i) % elements) };
            (first + self.stride * element, self.adds.iter().map(|add| n + add + i).collect())
        })
        .collect()
    }
}

/// One byte of a commit that waits.
#[derive(Clone, Copy, Debug)]
struct WaitingByte {
    /// The byte of the carrier.
    at: usize,
    /// Its value.
    value: u8,
    /// When it applies.
    due: ModelInstant,
    /// Its place among the commits that apply with it: the instant made, the reaction, the statement, the run.
    order: (ModelInstant, usize, usize, usize),
}

/// A module that commits one carrier: its reactions, the first at each rising edge and the second at every edge.
#[derive(Clone, Debug)]
struct RandomModule {
    /// The type of the carrier.
    form: CarrierForm,
    /// The statements of each reaction.
    reactions: Vec<Vec<RandomStatement>>,
}

impl RandomModule {
    /// The carrier's bytes at the start.
    const INITIAL: [u8; 4] = [200, 201, 202, 203];

    /// A module of one or two reactions of one to four statements.
    fn draw(random: &mut ShiftGenerator, form: CarrierForm, delayed: bool) -> RandomModule {
        let mut statements = || {
            let count = 1 + (random.next_bits() >> 20) % 4;
            (0..count).map(|_| RandomStatement::draw(random, form, delayed)).collect::<Vec<_>>()
        };
        let first = statements();
        let second = statements();
        RandomModule { form, reactions: if second.len() == 1 { vec![first] } else { vec![first, second] } }
    }

    /// The text of the module `name`.
    fn text(&self, name: &str) -> String {
        let initial = self.form.value_text(&RandomModule::INITIAL.map(|byte| byte.to_string()));
        let mut text = format!("module {name}(in clk: Bit, in n: Bit<u8>, out o: Bit<{}> = {initial}) {{}}\ndigital for {name} {{\n", self.form.type_text());
        for (reaction, statements) in self.reactions.iter().enumerate() {
            let event = ["clk.rise()", "clk.changed()"][reaction];
            text.push_str(&format!("    on {event} {{\n        if n > 0 {{\n"));
            for statement in statements {
                text.push_str(&format!("            {}\n", statement.text(self.form)));
            }
            text.push_str("        }\n    }\n");
        }
        text + "}\n"
    }

    /// What the carrier holds at the end of each tick it changes in, first its initial value, `edges` being the clock's: the
    /// tick, whether it rises, and the count of edges the reactions read.
    fn expected(&self, edges: &[(i64, bool, u8)], stop: i64) -> Vec<(i64, [u8; 4])> {
        let mut waiting: Vec<WaitingByte> = Vec::new();
        for (tick, rises, n) in edges {
            let made = (*tick, 0);
            for (reaction, statements) in self.reactions.iter().enumerate().filter(|(reaction, _)| *reaction == 1 || *rises) {
                for (index, statement) in statements.iter().enumerate() {
                    let due = statement.delay.due(made, *n);
                    for (run, (first, bytes)) in statement.commits(*n).into_iter().enumerate() {
                        for (offset, value) in bytes.into_iter().enumerate() {
                            let byte = WaitingByte { at: first + offset, value, due, order: (made, reaction, index, run) };
                            // transport: this statement's bytes there, still waiting, due at or after the new one's instant
                            waiting.retain(|old| (old.order.1, old.order.2, old.at) != (reaction, index, byte.at) || old.due <= made || old.due < due);
                            waiting.push(byte);
                        }
                    }
                }
            }
        }
        waiting.retain(|byte| byte.due.0 <= stop);
        waiting.sort_by_key(|byte| (byte.due, byte.order));
        let mut held = RandomModule::INITIAL;
        let mut values = vec![(0, held)];
        for (position, byte) in waiting.iter().enumerate() {
            held[byte.at] = byte.value;
            let ends = waiting.get(position + 1).is_none_or(|next| next.due.0 != byte.due.0);
            if ends && values.last().is_some_and(|(_, last)| *last != held) {
                values.push((byte.due.0, held));
            }
        }
        values
    }
}

/// A design of random modules on one clock.
struct RandomDesign {
    /// Its name.
    name: String,
    /// Its modules: module `k` commits `Top.o<k>`, through a parent when `k` is a multiple of three, and `Top` reads it when
    /// `k` is odd.
    modules: Vec<RandomModule>,
}

impl RandomDesign {
    /// How many modules a design holds.
    const MODULES: usize = 36;
    /// The end of a run, in seconds; no commit is due there.
    const STOP: f64 = 122.5e-9;

    /// The clock, which moves every 5 ns; the count of its edges; and a member that copies a `[u8; 4]` when it changes, then
    /// commits one element of the copy.
    const COMMON: &'static str = "#[derive(Repr, PartialEq)]\nstruct Rec { x: u8, y: [u8; 3] }\n\
module Osc(out clk: Bit = false) {}\ndigital for Osc { on clk.changed() { clk <- !clk after 5n; } }\n\
module Count(in clk: Bit, out n: Bit<u8> = 0) {}\ndigital for Count { on clk.changed() { n <- n + 1; } }\n\
module Copy(in o: Bit<[u8; 4]>, out c: Bit<[u8; 4]> = [200, 201, 202, 203]) {}\n\
digital for Copy { on o.changed() { c <- o; c[o[1] % 4] <- 77; } }\n";

    /// The design of `seed`: every third module has delayed statements.
    fn draw(seed: u64) -> RandomDesign {
        let mut random = ShiftGenerator::new(seed);
        let forms = [CarrierForm::Flat, CarrierForm::Grid, CarrierForm::Record];
        let modules = (0..RandomDesign::MODULES).map(|k| RandomModule::draw(&mut random, forms[k / 3 % 3], k % 3 == 2)).collect();
        RandomDesign { name: format!("random_commits_{seed}"), modules }
    }

    /// Whether module `k` has a copy: a `Flat` one.
    fn has_copy(&self, k: usize) -> bool {
        self.modules[k].form == CarrierForm::Flat
    }

    /// The text of the design.
    fn text(&self) -> String {
        let mut text = RandomDesign::COMMON.to_string();
        let mut top = "module Top() {\n    signal clk: Bit; signal n: Bit<u8>;\n    let osc = Osc(clk); let count = Count(clk, n);\n".to_string();
        let mut reads = String::new();
        for (k, module) in self.modules.iter().enumerate() {
            let carrier = module.form.type_text();
            text.push_str(&module.text(&format!("M{k}")));
            text.push_str(&format!("module P{k}(in clk: Bit, in n: Bit<u8>, out o: Bit<{carrier}>) {{ let inner = M{k}(clk, n, o); }}\n"));
            top.push_str(&format!("    signal o{k}: Bit<{carrier}>; let m{k} = {}{k}(clk, n, o{k});\n", if k % 3 == 0 { "P" } else { "M" }));
            if self.has_copy(k) {
                top.push_str(&format!("    signal c{k}: Bit<[u8; 4]>; let copy{k} = Copy(o{k}, c{k});\n"));
            }
            if k % 2 == 1 {
                reads.push_str(&format!(" require(\"o{k}\", o{k} == o{k});"));
                if self.has_copy(k) {
                    reads.push_str(&format!(" require(\"c{k}\", c{k} == c{k});"));
                }
            }
        }
        format!("{text}{top}}}\ndigital for Top {{ on at(1n) {{{reads} }} }}\n")
    }

    /// The bytes the net `path` holds at the end of each tick it changes in.
    fn settled(observed: &Observed, path: &str) -> Vec<(i64, Vec<u8>)> {
        let mut settled: Vec<(i64, Vec<u8>)> = Vec::new();
        for (tick, bytes) in observed.changes(path) {
            settled.pop_if(|(last, _)| *last == tick);
            if settled.last().is_none_or(|(_, held)| *held != bytes) {
                settled.push((tick, bytes));
            }
        }
        settled
    }

    /// The clock's edges after the start: each one's tick, whether it rises, and the count the reactions read there. The
    /// change at the start is edge 0, where the count is 0 and nothing commits.
    fn edges() -> Vec<(i64, bool, u8)> {
        let stop = (RandomDesign::STOP * 1e15) as i64;
        (1u8..).map(|k| (i64::from(k) * 5_000_000, !k.is_multiple_of(2), k)).take_while(|(tick, _, _)| *tick <= stop).collect()
    }

    /// The copy of a net that settles to `values`: each value, element `value[1] % 4` made 77.
    fn copied(values: &[(i64, [u8; 4])]) -> Vec<(i64, Vec<u8>)> {
        let mut copies: Vec<(i64, Vec<u8>)> = Vec::new();
        for (tick, value) in values {
            let mut copy = value.to_vec();
            copy[usize::from(value[1] % 4)] = 77;
            if copies.last().is_none_or(|(_, last)| *last != copy) {
                copies.push((*tick, copy));
            }
        }
        copies
    }

    /// Runs the design fused and unfused and holds every net of both runs to the model.
    fn hold(&self) {
        let scratch = tempfile::tempdir().expect("scratch");
        let case = Case { name: self.name.clone(), source: CaseSource::Text(self.text()), top: "Top".into(), stop: RandomDesign::STOP, step: 5e-8 };
        let built = match case.elaborate(scratch.path()) {
            Elaboration::Built(built) => built,
            Elaboration::Refused(reason) => panic!("{}: {reason}\n{}", self.name, self.text()),
        };
        let run = FusedRun::of(&built);
        self.check_fused(&run);
        let comparison = run.compare(case.stop, case.step);
        assert_eq!(comparison.fused.error, None, "{}", self.name);
        let edges = RandomDesign::edges();
        for (k, module) in self.modules.iter().enumerate() {
            let expected = module.expected(&edges, (RandomDesign::STOP * 1e15) as i64);
            let copied = RandomDesign::copied(&expected);
            let expected: Vec<(i64, Vec<u8>)> = expected.iter().map(|(tick, bytes)| (*tick, bytes.to_vec())).collect();
            for (observed, how) in [(&comparison.unfused, "unfused"), (&comparison.fused, "fused")] {
                assert_eq!(RandomDesign::settled(observed, &format!("Top.o{k}")), expected, "{} o{k}, {how}:\n{}", self.name, module.text("M"));
                if self.has_copy(k) {
                    assert_eq!(RandomDesign::settled(observed, &format!("Top.c{k}")), copied, "{} c{k}, {how}:\n{}", self.name, module.text("M"));
                }
            }
        }
        assert_eq!(comparison.difference(), None, "{}", self.name);
    }

    /// Checks that the design fuses every member with no delayed statement: the comparison is of two different runs.
    fn check_fused(&self, run: &FusedRun<'_>) {
        let report = run.report();
        let fused: Vec<&String> = report.domains.iter().flat_map(|domain| &domain.members).collect();
        for k in (0..self.modules.len()).filter(|k| k % 3 != 2) {
            let member = if k % 3 == 0 { format!("Top.m{k}.inner") } else { format!("Top.m{k}") };
            assert!(fused.contains(&&member), "{member} is fused:\n{}", report.text());
        }
    }
}

#[test]
fn commits_drawn_at_random_apply_in_order_fused_and_unfused() {
    for seed in [1, 2, 3] {
        RandomDesign::draw(seed).hold();
    }
}
