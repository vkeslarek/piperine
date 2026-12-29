//! Solver error taxonomy: `SolverDomain` + the loud-error types every layer returns.
use thiserror::Error;

/// Where an error originated. Replaces the free string titles (`"DC"`, `"TF"`,
/// `"Noise"`, …) so a typo is a compile error and a tool can route diagnostics
/// by domain.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SolverDomain {
    /// Direct-current analysis.
    Dc,
    /// Alternating-current analysis.
    Ac,
    /// Transient analysis.
    Transient,
    /// Noise analysis.
    Noise,
    /// Transfer-function analysis.
    Tf,
    /// Digital event processing.
    Digital,
    /// Analog and digital bridge processing.
    Bridge,
    /// Newton iteration.
    Newton,
    /// Linear-system operations.
    Linear,
    /// Sparse matrix operations.
    SpaceMatrix,
    /// Device evaluation and assembly.
    Device,
    /// Sensitivity analysis.
    Sensitivity,
    /// Periodic steady-state analysis.
    Pss,
    /// Pole-zero analysis.
    Pz,
    /// Scattering-parameter analysis.
    Sp,
}

impl SolverDomain {
    /// Returns the domain label used in diagnostics.
    pub const fn as_str(self) -> &'static str {
        match self {
            SolverDomain::Dc => "DC",
            SolverDomain::Ac => "AC",
            SolverDomain::Transient => "Transient",
            SolverDomain::Noise => "Noise",
            SolverDomain::Tf => "TF",
            SolverDomain::Digital => "Digital",
            SolverDomain::Bridge => "Bridge",
            SolverDomain::Newton => "Newton",
            SolverDomain::Linear => "Linear",
            SolverDomain::SpaceMatrix => "SpaceMatrix",
            SolverDomain::Device => "Device",
            SolverDomain::Sensitivity => "Sens",
            SolverDomain::Pss => "PSS",
            SolverDomain::Pz => "PZ",
            SolverDomain::Sp => "SP",
        }
    }
}

impl std::fmt::Display for SolverDomain {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The run-failure codes of Part V (§17.1): each names one way a run fails loud.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunCode {
    /// The stop time of a transient is not a representable count of ticks (§15, tick Resolution).
    E0502,
    /// The Jacobian is singular, or the linear solve returned a non-finite value.
    E0503,
    /// A transient step fails at the smallest step where it reads a jump.
    E0504,
    /// An equilibrium solve does not converge after Newton and every homotopy.
    E0505,
    /// A non-finite contribution or stamp.
    E0507,
    /// A transient step fails at the smallest step.
    E0508,
    /// A transient of a circuit in which a differentiating `ddt` reads the derivative of another (§17.2 Resolution
    /// "a derivative of a derivative").
    E0512,
    /// A periodic steady state of a circuit with a delay or a convolution (§16.3 rule 4).
    E0513,
    /// A periodic steady state of a circuit with an unknown that grows by the same amount in each period (§16.3 rule
    /// 5).
    E0514,
}

impl RunCode {
    /// What a person does about a failure of this code.
    pub const fn help(self) -> &'static str {
        match self {
            RunCode::E0502 => "give a stop time inside the tick range, or a coarser `resolution`",
            RunCode::E0503 => "look for a node with no DC path to `gnd` (one held only by capacitors needs a resistor) and for a loop of voltage sources",
            RunCode::E0504 => "look at what jumps at that instant: a step or an edge with a finite rise time is easier to solve",
            RunCode::E0505 => "give the solve a starting point with `--nodeset <node>=<value>`, and check that the equations of the named unknowns have a solution; every continuation method was already tried",
            RunCode::E0507 => "look for a division by zero, a logarithm or a root of a negative value in the equations of the named instance",
            RunCode::E0508 => "look for a jump in the equations of the named unknowns (an `if` with no smooth transition), or give them a capacitance",
            RunCode::E0512 => "break the chain of derivatives: give one of the two quantities a state of its own",
            RunCode::E0513 => "start the period later (`tstab`), once the history repeats, or take the delay out of the circuit",
            RunCode::E0514 => "wrap a state such as a phase with `idtmod`, or run a transient: a state that only grows has no periodic steady state",
        }
    }

    /// Returns the specification code used in diagnostics.
    pub const fn as_str(self) -> &'static str {
        match self {
            RunCode::E0502 => "E0502",
            RunCode::E0503 => "E0503",
            RunCode::E0504 => "E0504",
            RunCode::E0505 => "E0505",
            RunCode::E0507 => "E0507",
            RunCode::E0508 => "E0508",
            RunCode::E0512 => "E0512",
            RunCode::E0513 => "E0513",
            RunCode::E0514 => "E0514",
        }
    }
}

impl std::fmt::Display for RunCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A time of a run as a person writes it: at most seven figures, in the largest unit that keeps it at one or more
/// (`6.832768 us`, `100 us`, `0 s`).
pub struct Seconds(pub f64);

impl std::fmt::Display for Seconds {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        const UNITS: [(f64, &str); 6] = [(1.0, "s"), (1e-3, "ms"), (1e-6, "us"), (1e-9, "ns"), (1e-12, "ps"), (1e-15, "fs")];
        if self.0 == 0.0 {
            return f.write_str("0 s");
        }
        // a value a rounding away from its unit is the unit's
        let (scale, unit) = UNITS.into_iter().find(|(scale, _)| self.0.abs() >= scale * (1.0 - 5e-7)).unwrap_or(UNITS[5]);
        let value = self.0 / scale;
        let decimals = (6 - value.abs().log10().floor() as i32).clamp(0, 6) as usize;
        let text = format!("{value:.decimals$}");
        let text = if text.contains('.') { text.trim_end_matches('0').trim_end_matches('.') } else { &text };
        write!(f, "{text} {unit}")
    }
}

/// A run failure with its spec code: when it happened (`time`), which unknowns
/// it concerns (`unknowns`, matrix indices) and the same unknowns by name
/// (`names`, filled by the owner that knows the pins and branches).
#[derive(Debug, Clone, PartialEq)]
pub struct RunError {
    /// Specification code identifying the failure.
    pub code: RunCode,
    /// Solver domain reporting the failure.
    pub domain: SolverDomain,
    /// Description of the failure.
    pub detail: String,
    /// Simulation time of the failure, when known.
    pub time: Option<f64>,
    /// Matrix indices of the affected unknowns.
    pub unknowns: Vec<usize>,
    /// Host-supplied names of the affected unknowns.
    pub names: Vec<String>,
}

impl std::fmt::Display for RunError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.detail)?;
        if let Some(time) = self.time {
            write!(f, " at t = {}", Seconds(time))?;
        }
        if !self.names.is_empty() {
            write!(f, ": {}", self.names.join(", "))
        } else if !self.unknowns.is_empty() {
            let indices: Vec<String> = self.unknowns.iter().map(|u| format!("#{u}")).collect();
            write!(f, ": unknowns {}", indices.join(", "))
        } else {
            Ok(())
        }
    }
}

/// A solver failure, optionally carrying a run code or an underlying cause.
#[derive(Debug, Error)]
pub enum AnalogError {
    /// A failure carrying a specification run code.
    #[error("{0}")]
    Run(RunError),

    /// A domain failure without an underlying cause.
    #[error("{detail}")]
    Simple {
        /// Domain reporting the failure.
        domain: SolverDomain,
        /// Description of the failure.
        detail: String,
    },

    /// `E0511`: a relaxing digital loop that did not settle (spec §8.2.3 step 4). The drives
    /// are data, so the host names them without reading the message.
    #[error("E0511: the loop at tick {tick} did not settle; its drives: {}", .drives.join(", "))]
    Unsettled {
        /// The domain whose relaxation did not settle.
        domain: SolverDomain,
        /// The tick of the relaxation step that stopped moving nowhere.
        tick: i64,
        /// The drive nets of the loop, by path, in the order the engine named them.
        drives: Vec<String>,
    },

    /// The host's cancel flag was set and the analysis ended between two solves. Nothing failed.
    #[error("cancelled at t = {}", Seconds(*.time))]
    Cancelled {
        /// The time of the last accepted step of a transient, seconds; 0 for any other analysis.
        time: f64,
    },

    /// A domain failure retaining an underlying error.
    #[error("{detail}\nCaused by: {cause}")]
    WithCause {
        /// Domain reporting the failure.
        domain: SolverDomain,
        /// Description of the failure.
        detail: String,
        /// Underlying error that caused the failure.
        #[source]
        cause: Box<dyn std::error::Error + Send + Sync>,
    },

    /// A scattering solve that failed, with the point of the sweep it failed at.
    #[error("sp at {frequency:e} Hz, port {port}: {cause}")]
    Scattering {
        /// Frequency of the failed solve in hertz.
        frequency: f64,
        /// One-based number of the port driven in the failed solve.
        port: usize,
        /// The failure of the solve.
        #[source]
        cause: Box<AnalogError>,
    },
}

impl AnalogError {
    /// Adds a domain and detail around another solver error.
    pub fn wrap(domain: SolverDomain, detail: impl Into<String>, cause: AnalogError) -> AnalogError {
        AnalogError::WithCause {
            domain,
            detail: detail.into(),
            cause: Box::new(cause),
        }
    }

    /// A run failure carrying a Part V code.
    pub fn run(code: RunCode, domain: SolverDomain, detail: impl Into<String>) -> AnalogError {
        AnalogError::Run(RunError {
            code,
            domain,
            detail: detail.into(),
            time: None,
            unknowns: Vec::new(),
            names: Vec::new(),
        })
    }

    /// The refusal of a derivative that cannot be given, which `detail` names (LRM §23.3, `P0010`): its text begins with the code.
    pub fn without_gradient(detail: impl std::fmt::Display) -> AnalogError {
        AnalogError::simple(SolverDomain::Sensitivity, format!("P0010: {detail}"))
    }

    /// The run code, when this is a run failure or a scattering solve that failed with one.
    pub fn code(&self) -> Option<RunCode> {
        match self {
            AnalogError::Run(run) => Some(run.code),
            AnalogError::Scattering { cause, .. } => cause.code(),
            _ => None,
        }
    }

    /// The tick and the drive nets (as the engine names them) of an unsettled loop, `None` for
    /// any other error.
    pub fn unsettled(&self) -> Option<(i64, &[String])> {
        match self {
            AnalogError::Unsettled { tick, drives, .. } => Some((*tick, drives)),
            _ => None,
        }
    }

    /// Re-code a run error: the driver that sees a failure decides which Part V
    /// code it is (an equilibrium, a step at the floor, a step after a jump).
    /// Kept for a host that tags an error with its code; the language tests read the code.
    pub fn with_code(mut self, code: RunCode) -> AnalogError {
        if let AnalogError::Run(run) = &mut self {
            run.code = code;
        }
        self
    }

    /// Stamp the time of the failure on a run error, unless the failing step
    /// already did (its own time is the precise one); other errors pass through.
    pub fn with_time(mut self, time: f64) -> AnalogError {
        if let AnalogError::Run(run) = &mut self {
            run.time.get_or_insert(time);
        }
        self
    }

    /// Record the unknowns (matrix indices) a run error concerns.
    pub fn with_unknowns(mut self, unknowns: Vec<usize>) -> AnalogError {
        if let AnalogError::Run(run) = &mut self {
            run.unknowns = unknowns;
        }
        self
    }

    /// Record the names of the unknowns a run error concerns.
    pub fn with_names(mut self, names: Vec<String>) -> AnalogError {
        if let AnalogError::Run(run) = &mut self {
            run.names = names;
        }
        self
    }

    /// Returns a domain error with a description and no underlying cause.
    pub fn simple(domain: SolverDomain, description: impl Into<String>) -> AnalogError {
        AnalogError::Simple {
            domain,
            detail: description.into(),
        }
    }

    /// A device-side error of the analog assembly.
    pub(crate) fn device(detail: String) -> AnalogError {
        AnalogError::simple(SolverDomain::Device, detail)
    }

    /// The device error of one entry of one instance: `what` `name` (`origin`) fails with `detail`.
    pub(crate) fn device_entry(path: &str, what: &str, name: &str, origin: &str, detail: String) -> AnalogError {
        AnalogError::device(format!("instance `{path}`: {what} `{name}` ({origin}): {detail}"))
    }

    /// Returns a domain error retaining the underlying error as its cause.
    pub fn cause(
        domain: SolverDomain,
        description: impl Into<String>,
        cause: Box<dyn std::error::Error + Send + Sync>,
    ) -> AnalogError {
        AnalogError::WithCause {
            domain,
            detail: description.into(),
            cause,
        }
    }
}

/// A solver operation's value or analog error.
pub type Result<T> = std::result::Result<T, AnalogError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_run_error_displays_its_code_time_and_names() {
        let err = AnalogError::run(RunCode::E0503, SolverDomain::Dc, "the solve is singular")
            .with_unknowns(vec![0, 1])
            .with_names(vec!["flow of Top.v1 (b0)".into(), "flow of Top.v2 (b0)".into()]);
        assert_eq!(
            err.to_string(),
            "E0503: the solve is singular: flow of Top.v1 (b0), flow of Top.v2 (b0)"
        );
        let timed = AnalogError::run(RunCode::E0508, SolverDomain::Transient, "step fails at the floor")
            .with_time(1.5e-6)
            .with_names(vec!["node of Top.n1.p".into()]);
        assert_eq!(
            timed.to_string(),
            "E0508: step fails at the floor at t = 1.5 us: node of Top.n1.p"
        );
        assert_eq!(timed.code(), Some(RunCode::E0508));
    }

    #[test]
    fn a_time_is_written_as_a_person_does() {
        let cases = [(6.832_768_197_000_001e-6, "6.832768 us"), (100e-6, "100 us"), (1e-3, "1 ms"), (0.999_999_999_9e-3, "1 ms"), (2.5, "2.5 s"), (0.0, "0 s"), (3e-18, "0.003 fs")];
        for (seconds, want) in cases {
            assert_eq!(Seconds(seconds).to_string(), want);
        }
    }

    #[test]
    fn an_unsettled_loop_carries_its_drives_and_keeps_its_text() {
        let err = AnalogError::Unsettled { domain: SolverDomain::Digital, tick: 7, drives: vec!["a$drive0".into(), "a$drive1".into()] };
        assert_eq!(err.to_string(), "E0511: the loop at tick 7 did not settle; its drives: a$drive0, a$drive1");
        assert_eq!(err.unsettled(), Some((7, &["a$drive0".to_string(), "a$drive1".to_string()][..])));
        assert_eq!(AnalogError::simple(SolverDomain::Digital, "x").unsettled(), None);
    }

    #[test]
    fn a_scattering_failure_names_its_point_and_keeps_the_code_of_its_cause() {
        let cause = AnalogError::run(RunCode::E0503, SolverDomain::Newton, "the solve is singular");
        let err = AnalogError::Scattering { frequency: 1.0e6, port: 2, cause: Box::new(cause) };
        assert_eq!(err.to_string(), "sp at 1e6 Hz, port 2: E0503: the solve is singular");
        assert_eq!(err.code(), Some(RunCode::E0503));
    }

    #[test]
    fn a_run_error_without_names_shows_its_unknowns() {
        let err = AnalogError::run(RunCode::E0505, SolverDomain::Dc, "no equilibrium")
            .with_unknowns(vec![3, 7]);
        assert_eq!(err.to_string(), "E0505: no equilibrium: unknowns #3, #7");
        assert_eq!(AnalogError::simple(SolverDomain::Dc, "x").code(), None);
    }
}
