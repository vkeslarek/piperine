//! The checks common to every entry, made on functions, and those of `evaluate` (ABI §8.1, §8.4).

use piperine_abi::raw::RawDeviceType;
use piperine_abi::shape::specification::{Aspect, DiscretePinFlag, LinkageKind};
use piperine_abi::shape::view::ShapeView;
use piperine_abi::verify::{PartialComparison, VerifyVerdict};

use crate::entry_trial::{EntryKind, EntryTrial};
use crate::frame_rules::FrameRules;
use crate::guarded_call::{EntryAnswer, PartialDemand, PointReads};
use crate::operands::{OperandPoint, OperandScale};
use crate::parameter_cone::PointSource;
use crate::{CheckOutcome, ConformanceCheck};

/// The checks of this module, in the order of the sections they hold.
pub const CHECKS: &[ConformanceCheck] = &[
    ConformanceCheck { section: "8.1.1", entries: EvaluateRules::functions, judge: |device_type, label| FrameRules::failures(device_type, EntryKind::Function, label) },
    ConformanceCheck { section: "8.1.2", entries: EvaluateRules::functions, judge: |device_type, label| FrameRules::pointers(device_type, EntryKind::Function, label) },
    ConformanceCheck { section: "8.1.3", entries: EvaluateRules::functions, judge: |device_type, label| FrameRules::buffers(device_type, EntryKind::Function, label) },
    ConformanceCheck { section: "8.1.4", entries: EvaluateRules::functions, judge: |device_type, label| FrameRules::messages(device_type, EntryKind::Function, label) },
    ConformanceCheck { section: "8.4", entries: EvaluateRules::functions, judge: EvaluateRules::evaluation },
];

/// How section 8.4 is judged.
struct EvaluateRules;

impl EvaluateRules {
    /// The iterations in which a limit may settle; one still active after them is passed over.
    const LIMIT_ITERATIONS: usize = 8;

    /// The functions of `device_type`, by label.
    fn functions(device_type: &'static RawDeviceType) -> Vec<Option<String>> {
        EntryKind::Function.entries(device_type)
    }

    /// ABI §8.4: the function answers an allowed status, its results depend on the bytes read alone, and its partials are the derivatives of its writes.
    fn evaluation(device_type: &'static RawDeviceType, label: Option<&str>) -> CheckOutcome {
        match EntryTrial::open(device_type, EntryKind::Function, label) {
            Ok(mut trial) => Self::judged(&mut trial).unwrap_or_else(|outcome| outcome),
            Err(outcome) => outcome,
        }
    }

    /// The parts of the section in turn; the first that does not pass is the outcome.
    fn judged(trial: &mut EntryTrial) -> Result<CheckOutcome, CheckOutcome> {
        let answers = trial.answers();
        if let Some((at, cause)) = answers.iter().enumerate().find_map(|(at, answer)| Some((at, Self::forbidden_status(answer, trial.plan().in_cone)?))) {
            return Err(CheckOutcome::Failed(trial.plan().at_point(at, &cause)));
        }
        let reference = trial.steady().map_err(|cause| CheckOutcome::Failed(format!("its results depend on more than the bytes it reads: {cause}")))?;
        if !reference.iter().any(EntryAnswer::is_done) {
            return Err(EntryTrial::never_done(&reference));
        }
        Self::demanded_partials(trial, &reference)?;
        Self::partial_values(trial, &reference)?;
        Ok(CheckOutcome::Passed)
    }

    /// The status of `answer` that a function may not give, if it is one.
    fn forbidden_status(answer: &EntryAnswer, in_cone: bool) -> Option<String> {
        match answer {
            EntryAnswer::Forbidden(refusal) => Some(refusal.clone()),
            EntryAnswer::NeedsAnotherShape(text) if !in_cone => {
                Some(format!("it answers RESHAPE (\"{text}\"), which only a digital function whose reads derive from parameters and session nets may (section 9.3)"))
            }
            _ => None,
        }
    }

    /// The writes and the wanted partials are the same whichever partials the caller wants.
    fn demanded_partials(trial: &mut EntryTrial, reference: &[EntryAnswer]) -> Result<(), CheckOutcome> {
        if trial.plan().partials.is_empty() {
            return Ok(());
        }
        for (at, every) in reference.iter().enumerate() {
            for demand in [PartialDemand::None, PartialDemand::EverySecond] {
                let some = trial.answer(at, demand).wanted_only(demand);
                if let Some(difference) = every.clone().wanted_only(demand).difference(&some) {
                    let cause = format!("its results depend on which partials are wanted: with every one and with {demand:?}, {difference}");
                    return Err(CheckOutcome::Failed(trial.plan().at_point(at, &cause)));
                }
            }
        }
        Ok(())
    }

    /// Each declared partial agrees with the finite differences of the write, at every ordinary point where they settle; one never compared is said so.
    fn partial_values(trial: &mut EntryTrial, reference: &[EntryAnswer]) -> Result<(), CheckOutcome> {
        let mut compared = vec![false; trial.plan().partials.len()];
        for (at, answer) in reference.iter().enumerate() {
            if compared.is_empty() || !answer.is_done() || trial.plan().points[at].scale() != OperandScale::Ordinary {
                continue;
            }
            let point = Self::with_settled_limits(trial, at);
            for (position, comparison) in Self::comparisons(trial, &point).into_iter().enumerate() {
                match comparison {
                    PartialComparison::Agrees => compared[position] = true,
                    PartialComparison::Unsettled => {}
                    PartialComparison::Differs(mismatch) => {
                        let cause = Self::wrong_partial(trial, position, mismatch.declared, mismatch.finite);
                        return Err(CheckOutcome::Failed(trial.plan().at_point(at, &cause)));
                    }
                }
            }
        }
        let missed: Vec<String> = compared.iter().enumerate().filter(|(_, seen)| !**seen).map(|(position, _)| position.to_string()).collect();
        if missed.is_empty() {
            return Ok(());
        }
        Err(CheckOutcome::NotExercised(format!(
            "its writes repeat, but no point tried lets a finite difference settle for {} of its {} partials ({})",
            missed.len(),
            compared.len(),
            missed.join(", ")
        )))
    }

    /// The words for a partial that is not the derivative.
    fn wrong_partial(trial: &EntryTrial, position: usize, declared: f64, finite: f64) -> String {
        let partial = &trial.plan().partials[position];
        format!(
            "partial {position}, of write {} at byte {} against read {} at byte {}, is {declared:e} where the finite difference is {finite:e}",
            partial.write.position(),
            partial.write_offset,
            partial.read.position(),
            partial.read_offset
        )
    }

    /// The point at `at` with the memory of each limit the function writes moved to what it proposes, so that the limit is not active (ABI §6.2).
    fn with_settled_limits(trial: &mut EntryTrial, at: usize) -> OperandPoint {
        let mut point = trial.plan().points[at].clone();
        let writes = trial.plan().writes.iter().enumerate();
        let proposals: Vec<(usize, u32)> = writes.filter(|(_, typed)| typed.write.aspect() == Aspect::LimitProposed).map(|(write, typed)| (write, typed.write.index())).collect();
        for _ in 0..if proposals.is_empty() { 0 } else { Self::LIMIT_ITERATIONS } {
            let EntryAnswer::Evaluated { writes, .. } = trial.answer_at(&point) else { return point };
            for (write, limit) in &proposals {
                if let Ok(proposed) = <[u8; 8]>::try_from(writes[*write].as_slice()) {
                    point.hold_limit(*limit, f64::from_le_bytes(proposed));
                }
            }
        }
        point
    }

    /// Every partial compared at `point`; none when the function gives no result there. No read of a parameter is moved outside the bounds of the device.
    fn comparisons(trial: &EntryTrial, point: &OperandPoint) -> Vec<PartialComparison> {
        let Ok(view) = ShapeView::of(trial.handle().shape()) else { return Vec::new() };
        let source = PointSource::new(trial.handle(), &view);
        let plan = trial.plan();
        let reads = PointReads::of(point, &plan.reads);
        let admitted = |read: u32, bytes: &[u8]| {
            let read = plan.reads[read as usize].read;
            read.aspect() != Aspect::DiscretePinValue || Self::may_move(&view, read.index(), &|| source.admits(point, read.index(), bytes))
        };
        VerifyVerdict::of_each_partial(trial.handle(), plan.position(), reads.bytes(), &admitted).unwrap_or_default()
    }

    /// Whether the discrete pin at `position` may take another value on this instance: always when it is no parameter, never when it is a structural one
    /// (ABI §9.3), and else when the device's bounds say so.
    fn may_move(view: &ShapeView<'_>, position: u32, admits: &dyn Fn() -> bool) -> bool {
        match view.tables().discrete_pins.get(position as usize) {
            Some(pin) if pin.linkage.kind() == LinkageKind::Parameter => !pin.has_flag(DiscretePinFlag::Structural) && admits(),
            _ => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample_devices::{SampleDefect, SampleReport};

    /// The report of `defect`, which must fail section 8.4 alone, with a cause that starts with `begins`.
    struct EvaluateDefect;

    impl EvaluateDefect {
        fn hold(defect: SampleDefect, begins: &str) {
            let report = SampleReport::of(defect);
            assert_eq!(report.failed_sections(), ["8.4"], "{defect:?}");
            assert!(report.cause("8.4").starts_with(begins), "{defect:?}: {}", report.cause("8.4"));
        }
    }

    #[test]
    fn a_function_that_keeps_state_is_reported() {
        EvaluateDefect::hold(SampleDefect::CountsCalls, "its results depend on more than the bytes it reads: called twice in a row");
        EvaluateDefect::hold(SampleDefect::UsesAnotherFunction, "its results depend on more than the bytes it reads: after calls of the instance's other entries");
    }

    #[test]
    fn a_wrong_partial_is_reported_with_its_place() {
        EvaluateDefect::hold(SampleDefect::WrongPartial, "partial 1, of write 0 at byte 0 against read 1 at byte 0, is ");
    }

    #[test]
    fn a_partial_that_depends_on_the_others_wanted_is_reported() {
        EvaluateDefect::hold(SampleDefect::ReadsDemand, "its results depend on which partials are wanted: with every one and with None, write 0 holds");
    }

    #[test]
    fn a_status_the_entry_does_not_allow_is_reported() {
        EvaluateDefect::hold(SampleDefect::AsksForAnotherShape, "the entry evaluate of function 0 returned status RESHAPE");
        let asked = EntryAnswer::NeedsAnotherShape("two sections".to_string());
        assert!(EvaluateRules::forbidden_status(&asked, false).is_some_and(|cause| cause.contains("section 9.3")));
        assert_eq!(EvaluateRules::forbidden_status(&asked, true), None);
    }

    #[test]
    fn every_function_of_a_sound_device_passes() {
        let report = SampleReport::of(SampleDefect::None);
        for function in ["current", "threshold", "admitted"] {
            assert_eq!(*report.outcome("8.4", function), CheckOutcome::Passed, "{function}");
        }
    }
}
