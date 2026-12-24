//! The rules common to every entry (ABI §8.1), held for functions and for reactions alike.

use piperine_abi::caller::FailureMessageReading;
use piperine_abi::raw::{RawDeviceType, RawFailureMessage};

use crate::CheckOutcome;
use crate::entry_trial::{EntryKind, EntryTrial};
use crate::guarded_call::EntryAnswer;

/// How the sections 8.1.1 to 8.1.4 are judged.
pub struct FrameRules;

impl FrameRules {
    /// ABI §8.1.1: a call the operands make fail comes back as a `FAULT`. A panic or an exception that crossed would have ended the process, so the check
    /// never fails: the last check started names the entry.
    pub fn failures(device_type: &'static RawDeviceType, kind: EntryKind, label: Option<&str>) -> CheckOutcome {
        let mut trial = match EntryTrial::open_repeatable(device_type, kind, label) {
            Ok(trial) => trial,
            Err(outcome) => return outcome,
        };
        let answers = trial.answers();
        if answers.iter().any(|answer| matches!(answer, EntryAnswer::Faulted(_))) {
            return CheckOutcome::Passed;
        }
        CheckOutcome::NotExercised(format!("no operand of the {} points tried makes the call fail", answers.len()))
    }

    /// ABI §8.1.2: no pointer of a frame is kept. The buffers of one call are filled with another pattern before the next, which has buffers of its own.
    pub fn pointers(device_type: &'static RawDeviceType, kind: EntryKind, label: Option<&str>) -> CheckOutcome {
        let referenced = EntryTrial::open_repeatable(device_type, kind, label).and_then(|mut trial| trial.reference().map(|reference| (trial, reference)));
        match referenced {
            Ok((mut trial, reference)) => match Self::kept_pointer(&mut trial, &reference) {
                Some(cause) => CheckOutcome::Failed(cause),
                None => CheckOutcome::Passed,
            },
            Err(outcome) => outcome,
        }
    }

    /// How a call whose buffers are elsewhere than those of the call before differs from `reference`.
    fn kept_pointer(trial: &mut EntryTrial, reference: &[EntryAnswer]) -> Option<String> {
        (0..reference.len()).find_map(|at| {
            let next = (at + 1) % reference.len();
            let answer = trial.answer_after_reuse(at, next);
            let difference = reference[next].difference(&answer)?;
            Some(trial.plan().at_point(next, &format!("it keeps a pointer of an earlier frame: once the buffers of the call before hold other bytes, {difference}")))
        })
    }

    /// ABI §8.1.3: the entry reads and writes through pointers of any alignment, inside the length the shape gives each.
    pub fn buffers(device_type: &'static RawDeviceType, kind: EntryKind, label: Option<&str>) -> CheckOutcome {
        let mut trial = match EntryTrial::open_repeatable(device_type, kind, label) {
            Ok(trial) => trial,
            Err(outcome) => return outcome,
        };
        let count = trial.plan().points.len();
        for at in 0..count {
            if let (_, Some(cause)) = trial.watched_answer(at, 0) {
                return CheckOutcome::Failed(trial.plan().at_point(at, &cause));
            }
        }
        let mut moved = Vec::new();
        for at in 0..count {
            let (answer, outside) = trial.watched_answer(at, 1);
            if let Some(cause) = outside {
                return CheckOutcome::Failed(trial.plan().at_point(at, &cause));
            }
            moved.push(answer);
        }
        let reference = match trial.reference() {
            Ok(reference) => reference,
            Err(outcome) => return outcome,
        };
        if Self::kept_pointer(&mut trial, &reference).is_some() {
            return CheckOutcome::NotExercised("a call depends on where the buffers of another are: section 8.1.2 fails".to_string());
        }
        let differs = reference.iter().zip(&moved).enumerate().find_map(|(at, (one, two))| Some((at, one.difference(two)?)));
        match differs {
            Some((at, difference)) => CheckOutcome::Failed(trial.plan().at_point(at, &format!("with its buffers one byte past an aligned address, {difference}"))),
            None => CheckOutcome::Passed,
        }
    }

    /// ABI §8.1.4: an entry writes its message only with a `FAULT` or a `RESHAPE`, at most 248 bytes of it, and they are UTF-8.
    pub fn messages(device_type: &'static RawDeviceType, kind: EntryKind, label: Option<&str>) -> CheckOutcome {
        let mut trial = match EntryTrial::open_repeatable(device_type, kind, label) {
            Ok(trial) => trial,
            Err(outcome) => return outcome,
        };
        let messages = trial.messages();
        let broken = messages.iter().enumerate().find_map(|(at, (answer, message))| Some((at, Self::message_defect(answer.is_done(), message)?)));
        match broken {
            Some((at, cause)) => CheckOutcome::Failed(trial.plan().at_point(at, &cause)),
            None if messages.iter().all(|(answer, _)| answer.is_done()) => {
                CheckOutcome::NotExercised(format!("none of the {} points tried makes the call fail, and no call left a message", messages.len()))
            }
            None => CheckOutcome::Passed,
        }
    }

    /// What in `message` breaks ABI §8.1.4, left by a call that did what was asked when `done`; `None` when nothing does.
    pub fn message_defect(done: bool, message: &RawFailureMessage) -> Option<String> {
        if done && message.is_written() {
            return Some(format!("it left a message (code {}, `length` {}) with a status other than FAULT and RESHAPE", message.code, message.length));
        }
        message.defect().map(|defect| defect.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample_devices::{SampleDefect, SampleDevice, SampleReport};

    #[test]
    fn a_device_that_keeps_the_address_of_a_frame_is_reported() {
        let report = SampleReport::of(SampleDefect::KeepsAddress);
        assert_eq!(report.failed_sections(), ["8.1.2"]);
        assert!(report.cause("8.1.2").starts_with("it keeps a pointer of an earlier frame"), "{}", report.cause("8.1.2"));
    }

    #[test]
    fn a_device_that_needs_an_alignment_is_reported() {
        let report = SampleReport::of(SampleDefect::NeedsAlignment);
        assert_eq!(report.failed_sections(), ["8.1.3"]);
        assert!(report.cause("8.1.3").starts_with("with its buffers one byte past an aligned address, write 0 holds"), "{}", report.cause("8.1.3"));
    }

    #[test]
    fn a_function_that_always_faults_is_not_said_to_pass() {
        let report = SampleReport::of(SampleDefect::AlwaysFaults);
        assert_eq!(report.failed_sections(), Vec::<&str>::new());
        for section in ["8.1.2", "8.1.3", "8.4"] {
            let outcome = report.outcome(section, "current");
            assert!(matches!(outcome, CheckOutcome::NotExercised(why) if why.contains("the first message is \"the current is never known\"")), "{section}: {outcome:?}");
        }
        assert_eq!(*report.outcome("8.1.1", "current"), CheckOutcome::Passed, "each fault came back as one");
        assert_eq!(*report.outcome("8.1.4", "current"), CheckOutcome::Passed);
    }

    #[test]
    fn a_message_that_is_no_text_is_reported() {
        assert_eq!(FrameRules::message_defect(false, &RawFailureMessage::of(1, "the tension is negative")), None);
        let mut message = RawFailureMessage::of(1, "ab");
        message.text[1] = 0xff;
        assert_eq!(FrameRules::message_defect(false, &message).as_deref(), Some("the message is not UTF-8 from byte 1 on"));
        let never = FrameRules::messages(SampleDevice::device_type(SampleDefect::None), EntryKind::Function, Some("current"));
        assert!(matches!(never, CheckOutcome::NotExercised(_)), "{never:?}");
    }

    #[test]
    fn a_length_past_the_text_is_reported() {
        let mut message = RawFailureMessage::of(1, &"a".repeat(RawFailureMessage::TEXT_CAPACITY));
        assert_eq!(FrameRules::message_defect(false, &message), None, "248 bytes fit");
        message.length += 1;
        let cause = FrameRules::message_defect(false, &message).expect("249 bytes do not");
        assert!(cause.contains("its `length` is 249, over the 248 bytes of `text`"), "{cause}");
    }

    #[test]
    fn a_message_left_by_a_call_that_did_not_fail_is_reported() {
        assert_eq!(FrameRules::message_defect(true, &RawFailureMessage::EMPTY), None);
        assert!(FrameRules::message_defect(true, &RawFailureMessage::of(3, "")).is_some_and(|cause| cause.contains("code 3")), "a code alone is a message");
        assert!(FrameRules::message_defect(true, &RawFailureMessage::of(0, "done")).is_some_and(|cause| cause.contains("`length` 4")));
        assert_eq!(FrameRules::message_defect(false, &RawFailureMessage::EMPTY), None, "a failure may say nothing");
    }
}
