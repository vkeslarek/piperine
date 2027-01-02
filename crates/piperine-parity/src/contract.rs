//! The tolerance contracts: the only place a numeric bound of a parity comparison is written.
//!
//! A parity test calls [`ToleranceContract::assert`] and never compares a difference with a literal.
//! Widening a bound to turn a run green is the failure this module exists to prevent, so every
//! contract carries the reason for its value and a rejection prints that reason with the point.

/// Where in a quantity's domain a compared pair was taken.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Coordinate {
    /// A value at the operating point.
    OperatingPoint,
    /// A value at a given sweep parameter.
    Sweep(f64),
    /// A value at a frequency in hertz.
    Frequency(f64),
    /// A value at a time in seconds.
    Time(f64),
    /// A band total: the lower and the upper frequency it integrates over.
    Band(f64, f64),
}

impl Coordinate {
    /// Formats the comparison location for a parity failure.
    pub(crate) fn describe(&self) -> String {
        match self {
            Coordinate::OperatingPoint => "operating point".to_string(),
            Coordinate::Sweep(value) => format!("sweep value {value:e}"),
            Coordinate::Frequency(value) => format!("frequency {value:e} Hz"),
            Coordinate::Time(value) => format!("time {value:e} s"),
            Coordinate::Band(from, to) => format!("band {from:e} to {to:e} Hz"),
        }
    }
}

/// One compared pair's place: the fixture, the quantity and the coordinate, plus the first line of
/// `ngspice --version` once the reference run is known.
#[derive(Clone, Copy, Debug)]
pub struct Point<'a> {
    /// The fixture whose values are compared.
    pub fixture: &'a str,
    /// The quantity being compared.
    pub quantity: &'a str,
    /// The location in the quantity's domain.
    pub at: Coordinate,
    /// The reference version line, when recorded.
    pub ngspice: Option<&'a str>,
}

impl<'a> Point<'a> {
    /// Identifies a comparison before its reference version is recorded.
    pub fn new(fixture: &'a str, quantity: &'a str, at: Coordinate) -> Self {
        Point { fixture, quantity, at, ngspice: None }
    }

    /// The same point, recording the `ngspice --version` line the golden came from.
    pub fn with_ngspice(self, version: &'a str) -> Self {
        Point { ngspice: Some(version), ..self }
    }
}

/// What a contract compares: a value against a value, or two independent random runs by their statistics.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContractClass {
    /// A point quantity, held by its relative and absolute bounds.
    Point,
    /// The statistics of two independent random runs, held by `STATISTICAL_STANDARD_ERRORS` standard errors.
    Statistical,
}

/// The agreement bound of one comparison domain: a pair `(golden, actual)` is accepted when
/// `|golden - actual| <= abstol + reltol * max(|golden|, |actual|)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToleranceContract {
    reltol: f64,
    abstol: f64,
    class: ContractClass,
    rationale: &'static str,
}

impl ToleranceContract {
    /// Agreement bound for operating-point and sweep voltages.
    pub const DC_VOLTAGE: Self = Self {
        reltol: 1e-3,
        abstol: 1e-6,
        class: ContractClass::Point,
        rationale: "both solvers stop Newton at reltol 1e-3 and 1 uV",
    };

    /// Agreement bound for direct-current flows.
    pub const DC_CURRENT: Self = Self {
        reltol: 1e-3,
        abstol: 1e-12,
        class: ContractClass::Point,
        rationale: "the same reltol; the floor is both solvers' 1 pA flow tolerance, so a reverse-biased \
                    junction is not compared relatively against about zero",
    };

    /// Agreement bound for alternating-current magnitudes.
    pub const AC_MAGNITUDE: Self = Self {
        reltol: 1e-3,
        abstol: 1e-12,
        class: ContractClass::Point,
        rationale: "a linear solve at a frozen operating point; the floor governs the deep stopband",
    };

    /// Absolute agreement bound for alternating-current phase in radians.
    pub const AC_PHASE: Self = Self {
        reltol: 0.0,
        abstol: 1e-4,
        class: ContractClass::Point,
        rationale: "radians, absolute; compared only where the magnitude clears its floor, never widened",
    };

    /// Agreement bound for transient voltages.
    pub const TRAN_VOLTAGE: Self = Self {
        reltol: 1e-3,
        abstol: 1e-6,
        class: ContractClass::Point,
        rationale: "two integrators under the same reltol; the interpolation onto ngspice's grid is kept \
                    a decade below by the harness's step cap",
    };

    /// Agreement bound for transfer-function results.
    pub const TF_RATIO: Self = Self {
        reltol: 1e-6,
        abstol: 1e-12,
        class: ContractClass::Point,
        rationale: "a linear solve at a frozen operating point, compared with what ngspice's `.tf` prints: \
                    seven significant digits (e.g. 7.500000e-01), so half a unit of the last digit is under 1e-6 \
                    of the value; the floor is far under every gain and resistance of a twin",
    };

    /// Agreement bound for poles and zeros.
    pub const PZ_ROOT: Self = Self {
        reltol: 1e-9,
        abstol: 1e-8,
        class: ContractClass::Point,
        rationale: "a generalized eigenvalue of the (G, C) pencil, compared with ngspice's `.pz`, which the twin \
                    asks for with `set numdgt=10`: it prints ten significant digits (e.g. -8.888888889e+02), so half \
                    a unit of the last digit is at most 5e-10 of the value and 1e-9 holds every printed root with a \
                    factor two to spare (the observed deviations are 1e-11 and below); the floor (rad/s) stands for \
                    an imaginary part ngspice prints as 0 and the eigenvalue solver returns as rounding noise, \
                    about 1e-10 for roots near 1e4 rad/s",
    };

    /// Agreement bound for operating-point sensitivities.
    pub const SENSITIVITY: Self = Self {
        reltol: 1e-5,
        abstol: 1e-12,
        class: ContractClass::Point,
        rationale: "both solvers difference the operating point under a relative parameter step of about 1e-6 \
                    (ngspice's `.sens` prints 6.249994e-04 for an exact 6.25e-04), so each carries a truncation \
                    error of that order; the bound is a decade above it, never tuned to a result",
    };

    /// Agreement bound for noise comparisons.
    pub const NOISE: Self = Self {
        reltol: 1e-3,
        abstol: 1e-20,
        class: ContractClass::Point,
        rationale: "a linear solve per frequency at a frozen operating point, with the band totals integrated by ngspice's \
                    own power-law rule; the floor (V or A per root hertz) is far under every density a twin prints",
    };

    /// Agreement bound for a density a model computes in closed form (a `noise` source of a known power into a known load), read from a
    /// noise run: the same number written two ways, so the bound is rounding alone.
    pub const NOISE_CLOSED_FORM: Self = Self {
        reltol: 1e-9,
        abstol: 0.0,
        class: ContractClass::Point,
        rationale: "the closed form and the solved density are one expression evaluated in two orders; only rounding separates them",
    };

    /// The class of two independent random runs of one distribution (a seeded twin against ngspice's own generator). No
    /// relative tolerance holds them: two draws differ by the standard error of the statistic they estimate. Its number is
    /// `STATISTICAL_STANDARD_ERRORS` and the cell compares as `RandomStatistics` states; the pair bounds are zero, so
    /// `holds` accepts only equal values and a point quantity under this class fails loud.
    pub const STATISTICAL: Self = Self {
        reltol: 0.0,
        abstol: 0.0,
        class: ContractClass::Statistical,
        rationale: "two independent seeded runs of one distribution differ by the standard errors of their estimators; the \
                    bound is a number of them, a false-alarm rate (about 1e-9 per statistic at six), not an accuracy; \
                    decided by the orchestrator, approved 2026-12-11 - user: \"Caraca, tu pode aprovar sim, ta de boa\" (delegated to the orchestrator)",
    };

    /// Agreement bound of the bank of first-order sections of the 1/f noise with Kasdin's closed form, evaluated without noise,
    /// from the angle of `nfmin` to pi. Derived, not measured: the bank is the trapezoid rule, in the logarithm of the width,
    /// of the integral that is the closed form, with the widths past both ends lumped into the end sections.
    pub const FLICKER_BANK: Self = Self {
        reltol: 1e-3,
        abstol: 0.0,
        class: ContractClass::Point,
        rationale: "derived bound of the bank (std::spice::source::waveform, `flicker_deviation`, `flicker_end_factor`), \
                    relative to Kasdin's density at every angle from that of nfmin to pi, the sum of three terms: the spacing \
                    of the widths, by the Poisson summation formula 2 sin(pi a/2) / sinh(pi^2/h) / (1 - e^(-pi^2/h)), at most \
                    3.4e-4 at the widest step h = 1.05 the `where` of nfmin allows (nfmin nt >= 1e-7); the mass under the \
                    lowest width, lumped into it, at most FLICKER_MARGIN^-(4-a) <= 50^-2 = 4e-4; the mass over the highest, \
                    lumped into it, at most (2/FLICKER_TOP)^(2+a) <= 2.5e-5; together at most 7.7e-4 for every exponent a \
                    in (0, 2), rounded up to 1e-3; decided by the orchestrator's class of a derived bound, approved \
                    2026-12-11 - user: \"Caraca, tu pode aprovar sim, ta de boa\" (delegated to the orchestrator)",
    };

    /// Agreement bound of an optimum a derivative-free search finds with its closed form (the class is the recommended
    /// option of the three considered).
    pub const OPTIMUM: Self = Self {
        reltol: 1e-2,
        abstol: 0.0,
        class: ContractClass::Point,
        rationale: "SMO-14: a derivative-free search is held to 1 % of its closed-form optimum",
    };

    /// Agreement bound of a gradient with its closed form, or with a finite difference whose own error is bounded first.
    pub const GRADIENT: Self = Self {
        reltol: 1e-4,
        abstol: 0.0,
        class: ContractClass::Point,
        rationale: "GRD-13: the tangent of the computed run differs from the closed form by the integration error, 7.5e-6 of the value at a \
                    step of T/200 on the reference circuit and under 1e-4 at T/50, and the tests run at T/200 or finer; no test compares \
                    a zero, so there is no absolute part",
    };

    /// Agreement bound of a function of the library with its C original in ngspice, compared on the same arguments.
    pub const FUNCTION_GRID: Self = Self {
        reltol: 1e-12,
        abstol: 0.0,
        class: ContractClass::Point,
        rationale: "a transcription compared with its C original on the same inputs: the same operations in MSL, so only the \
                    order of floating-point operations differs; decided by the orchestrator, approved 2026-12-11 - user: \"Caraca, tu pode aprovar sim, ta de boa\" (delegated to the orchestrator)",
    };

    /// The stated accuracy of `CoupledTransmissionLines` whose loss couples its modes, for a drive of 1 V: the largest
    /// end-voltage error of the four reference circuits its setup accepts (`FIT_BOUND` of coupled.msl, a recorded deviation). The
    /// setup measures its own error and refuses a line above it, so the bound is the model's, not a test's.
    pub const COUPLED_LINE_FIT: Self = Self {
        reltol: 0.0,
        abstol: 1e-2,
        class: ContractClass::Point,
        rationale: "the stated accuracy of the fitted terms of a coupled loss (std::spice::line::coupled, deviation CPL-5): \
                    the setup computes the largest end-voltage error of its fit against the exact line in four reference \
                    circuits (50 ohm near ends, the far ends 50 ohm, open, shorted or 5 pF, each line driven in turn by 1 V, \
                    at the 61 samples of the fit and the midpoints between them) and refuses a line above 1e-2 V; the bound \
                    is of those frequencies: between them up to 2.6e-2 V was measured, 14 of 503 accepted random lines being above 1e-2 V; measured \
                    on the prototype of .specs/features/spice-models/tools/cpl (measure.py), the accepted lines reach \
                    9.65e-3 V (R = 50, 10, 80 ohm/m, 1 m) and the refused begin at 2.02e-2 V (the same line, 3 m); decided by the \
                    orchestrator, PARA REVISÃO by the user",
    };

    /// Agreement bound of the end voltages of `analytic/cpl_mixed_ac` (the `asymmetric` line) with the exact line: its own
    /// measured error, rounded up; the same setup with every fitted residue zero misses by 6.59e-3 V.
    pub const COUPLED_LINE_ASYMMETRIC: Self = Self {
        reltol: 0.0,
        abstol: 2e-4,
        class: ContractClass::Point,
        rationale: "the measured end-voltage error of the fitted terms on the asymmetric line (R = 5, 1, 8 ohm/m, 0.3 m, \
                    50 ohm ends, 1 V) over the 31 frequencies of the golden, 1.68e-4 V (fix round 5), rounded up; zeroed \
                    residues give 6.59e-3 V, so the bound holds the fit, not only its constants, delays and equilibrium \
                    (deviation CPL-1); decided by the orchestrator, PARA REVISÃO by the user",
    };

    /// Agreement bound of the end voltages of `analytic/cpl_lossy_ac` (the `asymmetric_lossy` line, ten times the
    /// resistance of the asymmetric one) with the exact line: its own measured error, rounded up.
    pub const COUPLED_LINE_LOSSY: Self = Self {
        reltol: 0.0,
        abstol: 2e-3,
        class: ContractClass::Point,
        rationale: "the measured end-voltage error of the fitted terms on the asymmetric_lossy line (R = 50, 10, 80 ohm/m, \
                    0.3 m, 50 ohm ends, 1 V) over the 31 frequencies of the golden, 1.61e-3 V (fix round 5), rounded up; \
                    zeroed residues give 5.83e-2 V (deviation CPL-1); decided by the orchestrator, PARA REVISÃO by the user",
    };

    /// Agreement bound of the end voltages of `analytic/cpl_leaky_ac` (the `asymmetric_leaky` line, `g > 0`) with the
    /// exact line: its own measured error, rounded up.
    pub const COUPLED_LINE_LEAKY: Self = Self {
        reltol: 0.0,
        abstol: 5e-8,
        class: ContractClass::Point,
        rationale: "the measured end-voltage error of the fitted terms on the asymmetric_leaky line (the asymmetric line with \
                    G = 2, -0.5, 1 mS/m, 50 ohm ends, 1 V) over the 31 frequencies of the golden, 4.68e-8 V (measure.py), \
                    rounded up; zeroed residues give 1.08e-3 V (deviation CPL-1); decided by the orchestrator, PARA \
                    REVISÃO by the user",
    };

    /// Agreement bound of the end voltages of `coupled/pair_coupled_loss` (the `light_loss` line, a pulse) with the exact
    /// line in a transient, off the arrivals of the edges: the fit's measured error with room for the solver's step error.
    pub const COUPLED_LINE_TRANSIENT: Self = Self {
        reltol: 0.0,
        abstol: 3e-4,
        class: ContractClass::Point,
        rationale: "the end voltages of the fitted terms on the light_loss line (R = 0.5, 0.1, 0.8 ohm/m, 0.3 m, 50 ohm ends, \
                    a 1 V pulse) against the exact line by Fourier synthesis, at the 35 instants of 0.1 to 20 ns that lie \
                    more than 0.3 ns from every arrival of an edge: the fit misses by 1.50e-5 V there (tools/cpl, golden.py \
                    transient), zeroed residues by 6.68e-4 V; the bound sits between them, the room above the fit's error \
                    for the step error of the solver off the edges (deviation CPL-1); decided by the orchestrator, PARA \
                    REVISÃO by the user",
    };

    /// Agreement bound of the end voltages of `analytic/cpl_shared_return` (a singular `R`, a shared return) with the exact
    /// line: its own measured error, rounded up.
    pub const COUPLED_LINE_SHARED_RETURN: Self = Self {
        reltol: 0.0,
        abstol: 6.5e-4,
        class: ContractClass::Point,
        rationale: "the measured end-voltage error of the fitted terms on the asymmetric pair over a shared return (R = 5, 5, \
                    5 ohm/m, singular, 0.3 m, 50 ohm ends, 1 V) over the 31 frequencies of the golden, 5.59e-4 V \
                    (measure.py shared_return), rounded up; zeroed residues give 6.35e-3 V (deviations CPL-1, CPL-6); \
                    decided by the orchestrator, PARA REVISÃO by the user",
    };

    /// Agreement bound of the end voltages of `analytic/cpl_leaky_shared_return` (a singular `R` with a leak) with the exact
    /// line: its own measured error, rounded up.
    pub const COUPLED_LINE_LEAKY_SHARED_RETURN: Self = Self {
        reltol: 0.0,
        abstol: 3e-4,
        class: ContractClass::Point,
        rationale: "the measured end-voltage error of the fitted terms on the asymmetric pair over a shared return with a leak \
                    (R = 5, 5, 5 ohm/m, singular, G = 1 mS/m on each line, 0.3 m, 50 ohm ends, 1 V) over the 31 frequencies \
                    of the golden, 2.27e-4 V (measure.py leaky_shared_return), rounded up; zeroed residues give 5.78e-3 V \
                    (deviations CPL-1, CPL-6); decided by the orchestrator, PARA REVISÃO by the user",
    };

    /// Agreement bound of the end voltages of `analytic/cpl_distortionless_mode` (one distortionless mode inside a coupled
    /// loss) with the exact line: its own measured error, rounded up.
    pub const COUPLED_LINE_DISTORTIONLESS_MODE: Self = Self {
        reltol: 0.0,
        abstol: 5e-7,
        class: ContractClass::Point,
        rationale: "the measured end-voltage error of the fitted terms on a pair with one distortionless mode (substitute \
                    poles, 0.3 m, 50 ohm ends, 1 V) over the 31 frequencies of the golden, 4.31e-7 V (measure.py \
                    distortionless_mode), rounded up; zeroed residues give 1.46e-3 V (deviations CPL-1, CPL-6); decided by \
                    the orchestrator, PARA REVISÃO by the user",
    };

    /// Agreement bound of the end voltages of `analytic/cpl_open_ends` (the `asymmetric` line, its far ends open) with the
    /// exact line: its own measured error, rounded up.
    pub const COUPLED_LINE_OPEN_ENDS: Self = Self {
        reltol: 0.0,
        abstol: 2.5e-4,
        class: ContractClass::Point,
        rationale: "the measured end-voltage error of the fitted terms on the asymmetric line with open far ends (R = 5, 1, \
                    8 ohm/m, 0.3 m, 50 ohm near ends, 1 V) over the 31 frequencies of the golden, 2.11e-4 V, rounded up; \
                    zeroed residues give 1.85e-2 V (deviations CPL-1, CPL-5); decided by the orchestrator, PARA REVISÃO by \
                    the user",
    };

    /// The number of standard errors two runs of one distribution may differ by under `STATISTICAL`.
    pub const STATISTICAL_STANDARD_ERRORS: f64 = 6.0;

    /// Whether the contract is of the class `Statistical`: it compares the statistics of two random runs, never a point.
    pub fn is_statistical(&self) -> bool {
        self.class == ContractClass::Statistical
    }

    /// What the contract compares.
    pub fn class(&self) -> ContractClass {
        self.class
    }

    /// The relative factor applied to the larger compared magnitude.
    pub fn reltol(&self) -> f64 {
        self.reltol
    }

    /// The absolute contribution to the agreement bound.
    pub fn abstol(&self) -> f64 {
        self.abstol
    }

    /// The reason the comparison uses these bounds.
    pub fn rationale(&self) -> &'static str {
        self.rationale
    }

    /// The absolute bound: the smallest magnitude this contract distinguishes from zero.
    pub fn floor(&self) -> f64 {
        self.abstol
    }

    /// The contract that holds a magnitude in a cell of this contract: `AC_MAGNITUDE` for `AC_PHASE`, whose bound is an
    /// angle, and the contract itself for every other.
    pub fn of_magnitude(&self) -> &Self {
        if *self == Self::AC_PHASE { &Self::AC_MAGNITUDE } else { self }
    }

    /// Whether a phase is compared at a point whose golden magnitude is `magnitude`: only above the
    /// `AC_MAGNITUDE` floor, since phase carries no information where the magnitude is about zero.
    pub fn phase_applies(magnitude: f64) -> bool {
        magnitude > Self::AC_MAGNITUDE.floor()
    }

    /// `actual`, an angle in radians, on the turn nearest to `golden`: `-π` beside `π` is the same angle.
    pub fn phase_beside(golden: f64, actual: f64) -> f64 {
        actual + std::f64::consts::TAU * ((golden - actual) / std::f64::consts::TAU).round()
    }

    /// Whether the reference and actual values meet this agreement bound.
    pub fn holds(&self, golden: f64, actual: f64) -> bool {
        (golden - actual).abs() <= self.abstol + self.reltol * golden.abs().max(actual.abs())
    }

    /// Accepts the pair or panics with everything needed to judge the failure: fixture, quantity,
    /// place, both values, the bound, the rationale and the ngspice version.
    pub fn assert(&self, at: &Point, golden: f64, actual: f64) {
        if self.holds(golden, actual) {
            return;
        }
        panic!(
            "parity failure: {fixture} / {quantity} at {place}\n  ngspice: {golden:e}\n  piperine: {actual:e}\n  \
             |difference| = {difference:e} > abstol {abstol:e} + reltol {reltol:e} * max(|values|) = {bound:e}\n  \
             rationale: {rationale}\n  reference: {version}",
            fixture = at.fixture,
            quantity = at.quantity,
            place = at.at.describe(),
            difference = (golden - actual).abs(),
            abstol = self.abstol,
            reltol = self.reltol,
            bound = self.abstol + self.reltol * golden.abs().max(actual.abs()),
            rationale = self.rationale,
            version = at.ngspice.unwrap_or("ngspice version not recorded"),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [(&str, ToleranceContract); 5] = [
        ("DC_VOLTAGE", ToleranceContract::DC_VOLTAGE),
        ("DC_CURRENT", ToleranceContract::DC_CURRENT),
        ("AC_MAGNITUDE", ToleranceContract::AC_MAGNITUDE),
        ("AC_PHASE", ToleranceContract::AC_PHASE),
        ("TRAN_VOLTAGE", ToleranceContract::TRAN_VOLTAGE),
    ];

    /// The message a tolerance contract rejects a pair with.
    struct ContractRejection;

    impl ContractRejection {
        fn rejection(contract: &ToleranceContract, at: &Point, golden: f64, actual: f64) -> String {
            let result = std::panic::catch_unwind(|| contract.assert(at, golden, actual));
            let payload = result.expect_err("the pair must be rejected");
            match payload.downcast::<String>() {
                Ok(text) => *text,
                Err(other) => other.downcast::<&str>().map(|t| t.to_string()).expect("a text panic"),
            }
        }
    }

    #[test]
    fn the_five_contracts_carry_bounds_and_rationale() {
        let expected = [(1e-3, 1e-6), (1e-3, 1e-12), (1e-3, 1e-12), (0.0, 1e-4), (1e-3, 1e-6)];
        for ((name, contract), (reltol, abstol)) in ALL.iter().zip(expected) {
            assert_eq!(contract.reltol(), reltol, "{name} reltol");
            assert_eq!(contract.abstol(), abstol, "{name} abstol");
            assert!(!contract.rationale().is_empty(), "{name} has no rationale");
        }
    }

    #[test]
    fn new_domains_carry_a_rationale() {
        // HII-21: the three domains of `tf`, `pz` and `sens`, each with a bound, a floor and the reason for both
        for (name, contract, reltol, abstol) in [
            ("TF_RATIO", ToleranceContract::TF_RATIO, 1e-6, 1e-12),
            ("PZ_ROOT", ToleranceContract::PZ_ROOT, 1e-9, 1e-8),
            ("SENSITIVITY", ToleranceContract::SENSITIVITY, 1e-5, 1e-12),
            ("OPTIMUM", ToleranceContract::OPTIMUM, 1e-2, 0.0),
        ] {
            assert_eq!(contract.reltol(), reltol, "{name} reltol");
            assert_eq!(contract.abstol(), abstol, "{name} abstol");
            assert!(contract.rationale().len() > 40, "{name} has no rationale worth the name");
            let at = Point::new("f", "q", Coordinate::OperatingPoint);
            assert!(ContractRejection::rejection(&contract, &at, 1.0, 1.1).contains(contract.rationale()), "{name}: a rejection prints its rationale");
        }
    }

    #[test]
    fn the_noise_contract_carries_its_bound_and_rationale() {
        // analog-operators D9: reltol 1e-3, abstol 1e-20; a rejection names the band of a total
        let contract = ToleranceContract::NOISE;
        assert_eq!((contract.reltol(), contract.abstol()), (1e-3, 1e-20));
        assert!(contract.rationale().len() > 40, "no rationale worth the name");
        let at = Point::new("noise_rc", "onoise_total", Coordinate::Band(1e3, 1e6));
        let text = ContractRejection::rejection(&contract, &at, 1.5e-6, 2.5e-6);
        assert!(text.contains("band 1e3 to 1e6 Hz") && text.contains(contract.rationale()), "{text}");
        assert!(contract.holds(0.0, 0.0));
    }

    #[test]
    fn the_class_is_a_field_and_statistical_alone_is_of_the_statistical_class() {
        assert_eq!(ToleranceContract::STATISTICAL.class(), ContractClass::Statistical);
        assert!(ToleranceContract::STATISTICAL.is_statistical());
        let points = [ToleranceContract::DC_VOLTAGE, ToleranceContract::DC_CURRENT, ToleranceContract::AC_MAGNITUDE, ToleranceContract::AC_PHASE, ToleranceContract::TRAN_VOLTAGE, ToleranceContract::TF_RATIO, ToleranceContract::PZ_ROOT, ToleranceContract::SENSITIVITY, ToleranceContract::NOISE, ToleranceContract::FLICKER_BANK, ToleranceContract::FUNCTION_GRID, ToleranceContract::COUPLED_LINE_FIT, ToleranceContract::COUPLED_LINE_ASYMMETRIC, ToleranceContract::COUPLED_LINE_LOSSY, ToleranceContract::COUPLED_LINE_LEAKY, ToleranceContract::COUPLED_LINE_TRANSIENT, ToleranceContract::COUPLED_LINE_SHARED_RETURN, ToleranceContract::COUPLED_LINE_LEAKY_SHARED_RETURN, ToleranceContract::COUPLED_LINE_DISTORTIONLESS_MODE, ToleranceContract::COUPLED_LINE_OPEN_ENDS, ToleranceContract::OPTIMUM];
        assert!(points.iter().all(|contract| contract.class() == ContractClass::Point && !contract.is_statistical()));
        let same_prose = ToleranceContract { class: ContractClass::Point, ..ToleranceContract::STATISTICAL };
        assert!(!same_prose.is_statistical(), "the class, not the rationale, says what a contract compares");
    }

    #[test]
    fn a_phase_cell_holds_its_magnitude_to_the_magnitude_contract() {
        assert_eq!(ToleranceContract::AC_PHASE.of_magnitude(), &ToleranceContract::AC_MAGNITUDE);
        assert_eq!(ToleranceContract::DC_VOLTAGE.of_magnitude(), &ToleranceContract::DC_VOLTAGE);
        assert!(ToleranceContract::AC_PHASE.of_magnitude().holds(13.1064, 13.1066));
        assert!(!ToleranceContract::AC_PHASE.of_magnitude().holds(1e-5, 2e-5), "1e-5 is under the bound in radians");
    }

    #[test]
    fn holds_is_abstol_plus_reltol_of_the_larger() {
        for (name, contract) in ALL {
            // The edge: the largest `actual` accepted against golden 1.0, found by bisection.
            let (mut inside, mut outside) = (1.0_f64, 2.0_f64);
            assert!(contract.holds(1.0, inside) && !contract.holds(1.0, outside), "{name}");
            while inside.next_up() < outside {
                let middle = inside + (outside - inside) / 2.0;
                if contract.holds(1.0, middle) { inside = middle } else { outside = middle }
            }
            assert_eq!(outside, inside.next_up(), "{name}: one ulp separates accepted from rejected");
            assert!(contract.holds(1.0, inside), "{name}: the last accepted value is inside");
            assert!(!contract.holds(1.0, inside.next_up()), "{name}: one ulp outside is rejected");
            // The edge is where the formula says, with the larger of the two values in the relative term.
            let formula = 1.0 + contract.abstol() + contract.reltol() * inside;
            assert!((inside - formula).abs() <= 4.0 * f64::EPSILON, "{name}: edge {inside} vs formula {formula}");
            // Symmetric in its arguments.
            assert_eq!(contract.holds(1.0, inside), contract.holds(inside, 1.0), "{name}");
        }
        assert!(ToleranceContract::AC_PHASE.holds(0.0, 1e-4), "at the absolute bound exactly");
        assert!(!ToleranceContract::AC_PHASE.holds(0.0, 1e-4_f64.next_up()));
    }

    #[test]
    fn a_rejection_names_point_values_bound_and_rationale() {
        let at = Point::new("diode_iv", "i(v1)", Coordinate::Sweep(0.35));
        let text = ContractRejection::rejection(&ToleranceContract::DC_CURRENT, &at, 1.5, 2.5);
        for needle in ["diode_iv", "i(v1)", "sweep value 3.5e-1", "1.5e0", "2.5e0", "abstol 1e-12", "reltol 1e-3", "1 pA flow tolerance"] {
            assert!(text.contains(needle), "message lacks {needle:?}: {text}");
        }
        let at = Point::new("ac_rc", "v(out)", Coordinate::Frequency(1e5));
        assert!(ContractRejection::rejection(&ToleranceContract::AC_MAGNITUDE, &at, 1.0, 2.0).contains("frequency 1e5 Hz"));
        let at = Point::new("tran_rc", "v(out)", Coordinate::Time(2e-6));
        assert!(ContractRejection::rejection(&ToleranceContract::TRAN_VOLTAGE, &at, 1.0, 2.0).contains("time 2e-6 s"));
        let at = Point::new("divider", "v(mid)", Coordinate::OperatingPoint);
        assert!(ContractRejection::rejection(&ToleranceContract::DC_VOLTAGE, &at, 1.0, 2.0).contains("operating point"));
    }

    #[test]
    fn a_rejection_names_the_ngspice_version() {
        let at = Point::new("divider", "v(mid)", Coordinate::OperatingPoint).with_ngspice("ngspice-47 : Circuit level simulation program");
        let text = ContractRejection::rejection(&ToleranceContract::DC_VOLTAGE, &at, 7.5, 7.6);
        assert!(text.contains("ngspice-47 : Circuit level simulation program"), "{text}");
    }

    #[test]
    fn a_phase_is_read_on_the_turn_of_its_reference() {
        use std::f64::consts::PI;
        assert_eq!(ToleranceContract::phase_beside(PI, -PI), PI);
        assert_eq!(ToleranceContract::phase_beside(-PI, PI), -PI);
        assert_eq!(ToleranceContract::phase_beside(0.5, 0.6), 0.6, "an angle on the same turn is itself");
        assert!(!ToleranceContract::AC_PHASE.holds(PI, ToleranceContract::phase_beside(PI, -PI + 2e-4)), "the bound is the same across the turn");
    }

    #[test]
    fn phase_is_gated_on_the_magnitude_floor() {
        let floor = ToleranceContract::AC_MAGNITUDE.floor();
        assert!(!ToleranceContract::phase_applies(floor), "at the floor the phase is not compared");
        assert!(!ToleranceContract::phase_applies(0.0));
        assert!(ToleranceContract::phase_applies(floor.next_up()));
        assert!(ToleranceContract::phase_applies(0.5));
    }

    #[test]
    fn two_zeros_are_accepted() {
        for (name, contract) in ALL {
            assert!(contract.holds(0.0, 0.0), "{name}");
            assert!(contract.holds(-0.0, 0.0), "{name}");
            contract.assert(&Point::new("f", "q", Coordinate::OperatingPoint), 0.0, 0.0);
        }
    }
}
