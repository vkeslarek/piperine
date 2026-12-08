//! The statuses an entry allows (ABI §8, §13): a status the entry or the context does not allow is a fault that names
//! the instance, the entry and the status.

use super::{CallError, CallStatus};
use crate::raw::status;

/// The statuses one call may return, and the words that name the call in a refusal.
pub(super) struct StatusRule<'n> {
    /// The instance's device type, the name a handle has for its instance.
    instance: &'n str,
    /// The entry called, with the function or reaction it was asked to run.
    entry: CalledEntry,
    /// The statuses the entry allows in this context.
    allowed: &'static [u32],
}

/// The entry a call is made on.
#[derive(Clone, Copy)]
enum CalledEntry {
    /// `create`.
    Create,
    /// `evaluate` of the function at this position.
    Evaluate(u32),
    /// `react` of the reaction at this position.
    React(u32),
}

impl CalledEntry {
    /// The words that name the entry in a refusal.
    fn describe(self) -> String {
        match self {
            CalledEntry::Create => "create".to_string(),
            CalledEntry::Evaluate(function) => format!("evaluate of function {function}"),
            CalledEntry::React(reaction) => format!("react of reaction {reaction}"),
        }
    }
}

impl<'n> StatusRule<'n> {
    /// `create` returns `OK` or `FAULT`; it never returns `RESHAPE` (ABI §8.2).
    pub(super) fn create(device_type: &'n str) -> StatusRule<'n> {
        StatusRule { instance: device_type, entry: CalledEntry::Create, allowed: &[status::OK, status::FAULT] }
    }

    /// `evaluate` returns `OK` or `FAULT`, and `RESHAPE` from a digital function (ABI §8.4, §9.3).
    pub(super) fn evaluate(device_type: &'n str, function: u32, digital: bool) -> StatusRule<'n> {
        let allowed: &'static [u32] = if digital { &[status::OK, status::FAULT, status::RESHAPE] } else { &[status::OK, status::FAULT] };
        StatusRule { instance: device_type, entry: CalledEntry::Evaluate(function), allowed }
    }

    /// `react` returns `OK`, `FAULT` or `FINISH` (ABI §8.5).
    pub(super) fn react(device_type: &'n str, reaction: u32) -> StatusRule<'n> {
        StatusRule { instance: device_type, entry: CalledEntry::React(reaction), allowed: &[status::OK, status::FAULT, status::FINISH] }
    }

    /// `None` when `returned` is allowed; otherwise the fault that names the instance, the entry and the status.
    pub(super) fn refusal(&self, returned: u32) -> Option<CallError> {
        if self.allowed.contains(&returned) {
            return None;
        }
        let named = CallStatus::of(returned).map_or_else(|| format!("{returned}, which is no status"), |known| known.name().to_string());
        let message = format!("instance of device type `{}`: the entry {} returned status {named}, which it does not allow here", self.instance, self.entry.describe());
        Some(CallError { status: status::FAULT, code: 0, message })
    }
}
