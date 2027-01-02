//! Who reads a signal that may be an explicit node (Part II §6 rule 19), and what moves its value.
//!
//! The solve gives an expression of node potentials the same value wherever it is evaluated, but not one that a discrete carrier or
//! the time moves alone: code outside `analog` reads the potential as the last solution left it (§17.2, the left value), not with the
//! carrier of its own microstep, and the change of the carrier is a time point because the solve reads it. An expression that names
//! no unknown leaves the run nothing to step over. Such a signal keeps its unknown unless the solve reads its expression in its place.
//!
//! A host `set` of a param is a commit at microstep 0 of its instant (§15.2), which a reaction of that instant reads and the solution at
//! it does not. A signal whose value reads a param the host may set in a run keeps its unknown when code outside the solve names it, itself
//! or in an operator it is given to. Read through a `let`, it is what §12.1.12 gives a named expression, evaluated at its instant with the
//! params the `let` itself reads there: no unknown is held for it, so a model that shares its equations between its blocks pays nothing.
//!
//! What a `cross` or a function over the history of a carrier (`ddt`, `last_accepted`, `delay`, `convolve`) is given is read by the solve
//! wherever the call stands: the crossing is located in the solution, the rate is the one of the solution at the instant (§12.1.12), and
//! the past is kept at the accepted solutions. A call of a function written in MSL reads what its body reads.


use crate::pom::{BodyExpressionId, DeclarationId};

/// What the value of a candidate reads, through every `let` and every candidate it names.
#[derive(Debug, Clone, Copy, Default)]
pub(in crate::elaboration) struct PotentialSources {
    /// A discrete carrier, or an item of an instance that may be one.
    pub(in crate::elaboration) carrier: bool,
    /// An unknown of the solve.
    pub(in crate::elaboration) unknown: bool,
    /// A param the host may set in a run.
    pub(in crate::elaboration) param: bool,
}

impl PotentialSources {
    /// Whether the value moves where no unknown of the solve does.
    pub(in crate::elaboration) fn moves_alone(self) -> bool {
        self.carrier || !self.unknown
    }

    /// Whether an instant leaves a reader outside the solve the value of the last solution, whoever reads it.
    pub(in crate::elaboration) fn hold_the_left_value(self) -> bool {
        !self.moves_alone() && !self.param
    }

    /// These sources with `others`.
    pub(in crate::elaboration) fn with(self, others: PotentialSources) -> PotentialSources {
        PotentialSources { carrier: self.carrier || others.carrier, unknown: self.unknown || others.unknown, param: self.param || others.param }
    }
}

/// The code that reads a signal.
#[derive(Debug, Clone, Copy, Default)]
pub(in crate::elaboration) struct SignalReaders {
    /// An `analog` block, a `cross` or the history of a carrier: the solve, or what is located or kept in it.
    pub(in crate::elaboration) analog: bool,
    /// Any other code, a placement that gives the signal to an operator included.
    pub(in crate::elaboration) other: bool,
    /// Code outside the solve that names the signal itself, in an instant a host `set` may share.
    pub(in crate::elaboration) direct: bool,
}

impl SignalReaders {
    /// Whether the solve stands in for the unknown: it reads the signal, and nothing else does.
    pub(in crate::elaboration) fn are_the_solve_alone(self) -> bool {
        self.analog && !self.other
    }

    /// Whether these readers cannot tell the expression of a signal that reads `sources` from its unknown.
    pub(in crate::elaboration) fn cannot_tell(self, sources: PotentialSources) -> bool {
        if sources.moves_alone() { self.are_the_solve_alone() } else { !self.direct }
    }
}

/// One read of a signal, found from the module that declares it.
#[derive(Debug, Clone, Copy)]
pub(in crate::elaboration) struct SignalRead {
    /// The module the read stands in: the one that declares the signal, or an operator it is given to.
    pub(in crate::elaboration) module: DeclarationId,
    /// The expression that names the signal, the port it is given at, or a `let` that holds a read of it.
    pub(in crate::elaboration) expression: BodyExpressionId,
    /// Whether a `let` of a module body stands between the signal and the code that reads it.
    pub(in crate::elaboration) is_named: bool,
    /// Whether it stands in an operator the signal is given to: the solve does not read the signal by it.
    pub(in crate::elaboration) is_inside: bool,
}

/// Who evaluates one read of a signal.
#[derive(Debug, Clone, Copy, Default)]
pub(in crate::elaboration) struct ReadPlaces {
    /// The solve.
    pub(in crate::elaboration) solve: bool,
    /// The code the read stands in.
    pub(in crate::elaboration) code: bool,
}
