//! Where an initial value may be written (part III §8.1.7): on an `out` port, on an `in` port, where it is the top's, and on a port
//! of a resolved nature. A port of a continuous nature has no drive of its own to start and a value input is a value, so
//! `= value` on either is `E0311`; on a bundle port it is `E0264`, which the resolution of bundles reports.

use crate::msl::Span;
use crate::pom::FileId;

use super::CarrierTyping;

/// The kinds of port that take no initial value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::types) enum UnstartedPort {
    /// A port of a continuous nature, or an array of them.
    Node,
    /// A value input of a module with a result.
    ValueInput,
}

impl CarrierTyping<'_, '_> {
    /// `E0311` at `span`: the initial value of a port of the kind `port`.
    pub(in crate::types) fn misplaced_initial_value(&mut self, port: UnstartedPort, file: FileId, span: Span) {
        let message = match port {
            UnstartedPort::Node => "a port of a continuous nature takes no initial value: the module that declares the node gives it (§8.1.7)",
            UnstartedPort::ValueInput => "a value input takes no initial value (§8.1.7)",
        };
        self.coded(file, "E0311", span, message.to_string(), "no initial value here");
    }
}
