//! The tracked form of a fused unit (design.md §9, spec DP-P6): `fused:<k>:tracked` runs a definition only when a value
//! it reads moved since the definitions last ran (`runtime::ChangeMemo`), and gives every write, every firing and every
//! commit the full form `fused:<k>` gives, over any sequence of calls, a closed domain's later passes included.

use piperine_abi::caller::DeviceHandle;
use piperine_abi::device::Fault;
use piperine_plan::{FusedDomainPlan, FusedUnitPlan, FusionMode};
use piperine_transpile::runtime::fused::{ChangeMemo, TrackedRange};

use crate::fused_passes::PassSources;
use crate::fused_units::{Scenario, UnitLibrary, UnitRun, UnitSources};

/// The two forms of one unit, called side by side.
struct BothForms {
    /// `fused:<k>`.
    full: DeviceHandle,
    /// `fused:<k>:tracked`.
    tracked: DeviceHandle,
}

impl BothForms {
    /// Unit `k` of `library` in both modes.
    fn of(library: &UnitLibrary, k: usize) -> BothForms {
        BothForms { full: library.unit_in(k, FusionMode::Full), tracked: library.unit_in(k, FusionMode::Tracked) }
    }

    /// Runs `scenario` on both forms (`evaluate`, `events`, then `react` when the unit reacts) and holds them equal.
    fn agree(&mut self, domain: &FusedDomainPlan, scenario: &Scenario, about: &str) {
        let plain = scenario.cells(domain, None);
        let has = |name: &str| self.full.shape().functions.iter().any(|f| f.name.as_str() == name);
        if has(FusedUnitPlan::EVENTS) && domain.state.derived_pin_size > 0 {
            // a call on a `derived` no evaluation of these registers wrote, as after a rejected step rewinds the store:
            // what the unit kept of it must not reach the next evaluation
            let stale = vec![0xA5u8; domain.state.derived_pin_size as usize];
            let rewound = scenario.cells(domain, Some((&stale, &stale)));
            for handle in [&self.full, &self.tracked] {
                rewound.call(handle, FusedUnitPlan::EVENTS);
            }
        }
        if has(FusedUnitPlan::EVALUATE) {
            assert_eq!(plain.call(&self.tracked, FusedUnitPlan::EVALUATE), plain.call(&self.full, FusedUnitPlan::EVALUATE), "{about}: `evaluate`");
        }
        if !has(FusedUnitPlan::EVENTS) {
            return;
        }
        let cells = UnitRun::cells(&self.full, domain, scenario);
        assert_eq!(cells.cells, UnitRun::cells(&self.tracked, domain, scenario).cells, "{about}: `derived` before and after");
        assert_eq!(cells.call(&self.tracked, FusedUnitPlan::EVENTS), cells.call(&self.full, FusedUnitPlan::EVENTS), "{about}: `events`");
        let (full_outcome, full_made) = cells.react(&mut self.full);
        let (tracked_outcome, tracked_made) = cells.react(&mut self.tracked);
        assert_eq!(format!("{tracked_outcome:?}"), format!("{full_outcome:?}"), "{about}: what `react` returned");
        assert_eq!(tracked_made, full_made, "{about}: every commit of `react`, in order");
    }

    /// The scenarios of `domain` run on both forms in order, then again in reverse and once more in order: the memo of
    /// the tracked form meets states it has seen and states it has not.
    fn sequence(library: &UnitLibrary, k: usize, name: &str) {
        let domain = library.domain(k).clone();
        let mut forms = BothForms::of(library, k);
        let scenarios = UnitRun::scenarios(library, &domain);
        let order: Vec<usize> = (0..scenarios.len()).chain((0..scenarios.len()).rev()).chain(0..scenarios.len()).collect();
        for (step, i) in order.into_iter().enumerate() {
            forms.agree(&domain, &scenarios[i], &format!("{name} unit {k}, step {step} (scenario {i})"));
        }
    }
}

#[test]
fn the_tracked_unit_gives_the_values_of_the_full_one() {
    for name in ["counter64", "fsm", "dpwm", "pipeline100_require", "flops100", "pipeline100", "chain100"] {
        UnitLibrary::bench(name, |library| {
            for k in 0..library.design.fusion.domains.len() {
                BothForms::sequence(library, k, name);
            }
        });
    }
    UnitLibrary::with("chain", UnitSources::chain, |library| BothForms::sequence(library, 0, "chain"));
    // the passes of closed domains, one of them with a definition run again in each later pass (`Top.p0`)
    UnitLibrary::with("passes", PassSources::design, |library| {
        for k in 0..library.design.fusion.domains.len() {
            BothForms::sequence(library, k, "passes");
        }
    });
}

/// Four definitions over a flat state of six one-byte values, as a tracked unit's tables give them: `y1 = a + 1`,
/// `y2 = y1 / 2`, `y3 = !b`, and `y4 = 7`, which reads nothing.
struct MemoTable;

impl MemoTable {
    /// The places: `a` 0, `b` 1, `y1` 2, `y2` 3, `y3` 4, `y4` 5; one range each.
    const RANGES: [TrackedRange; 6] = [
        TrackedRange { at: 0, length: 1 },
        TrackedRange { at: 1, length: 1 },
        TrackedRange { at: 2, length: 1 },
        TrackedRange { at: 3, length: 1 },
        TrackedRange { at: 4, length: 1 },
        TrackedRange { at: 5, length: 1 },
    ];

    /// The ranges the definitions write.
    const WRITTEN: [u32; 4] = [2, 3, 4, 5];

    /// Each definition's guard: its write, then its reads.
    const GUARDS: [&'static [u32]; 4] = [&[2, 0], &[3, 2], &[4, 1], &[5]];

    /// One evaluation of the four, tracked, on `a` and `b`; returns `y1`, `y2`, `y3`, `y4`.
    fn evaluate(memo: &mut ChangeMemo, a: u8, b: u8) -> [u8; 4] {
        let mut work = [a, b, 0xAA, 0xAA, 0xAA, 0xAA];
        memo.begin(&mut work, &MemoTable::RANGES, &MemoTable::WRITTEN);
        let definitions: [fn(&mut [u8]) -> Result<(), Fault>; 4] = [|w| Ok(w[2] = w[0].wrapping_add(1)), |w| Ok(w[3] = w[2] / 2), |w| Ok(w[4] = u8::from(w[1] == 0)), |w| Ok(w[5] = 7)];
        for (guard, definition) in MemoTable::GUARDS.iter().zip(definitions) {
            memo.run(&mut work, &MemoTable::RANGES, guard, definition).expect("no fault");
        }
        memo.end(&work, &MemoTable::RANGES);
        [work[2], work[3], work[4], work[5]]
    }
}

#[test]
fn a_run_whose_inputs_did_not_change_is_not_evaluated() {
    let mut memo = ChangeMemo::default();
    let mut counted = Vec::new();
    // the first evaluation runs every definition, the one that reads nothing included; the same inputs run none and give
    // the same values
    for (a, b, values) in [(4, 0, [5, 2, 1, 7]), (4, 0, [5, 2, 1, 7]), (4, 1, [5, 2, 0, 7]), (5, 1, [6, 3, 0, 7]), (5, 1, [6, 3, 0, 7])] {
        let before = memo.evaluated();
        assert_eq!(MemoTable::evaluate(&mut memo, a, b), values, "a = {a}, b = {b}");
        counted.push(memo.evaluated() - before);
    }
    assert_eq!(counted, [4, 0, 1, 2, 0], "all, none, `y3` alone, `y1` and the `y2` that reads it, none");
    // each unit keeps a memo of its own: a fresh one runs everything once, then nothing for the same inputs
    let mut wrapped = ChangeMemo::default();
    assert_eq!(MemoTable::evaluate(&mut wrapped, 255, 0), [0, 0, 1, 7]);
    let before = wrapped.evaluated();
    assert_eq!(MemoTable::evaluate(&mut wrapped, 255, 0), [0, 0, 1, 7]);
    assert_eq!(wrapped.evaluated() - before, 0);
}
