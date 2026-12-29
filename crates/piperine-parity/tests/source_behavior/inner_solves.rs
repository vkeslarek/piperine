//! The small-signal values of the models that solve a potential by their own iteration: the derivative of such a value is
//! that of the solution, also where the start of the iteration is already the solution and it takes no step (HiSIM2 and
//! HiSIM_HV1 at no drain voltage, where the drain end of the channel is the source end). Each is held to the central
//! difference of the same model's DC currents, and HiSIM2's gate capacitance to that of the charge it reports.

use std::cell::RefCell;
use std::collections::HashMap;
use std::f64::consts::TAU;
use std::path::Path;

use piperine_api::{CompiledDesign, HostValue, Project, RequestOverrides, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::deep_stack::DeepStack;
use piperine_parity::sinks::Ignore;

/// The frequency of the sweeps: low enough that no capacitance moves a conductance [Hz].
const FREQUENCY: f64 = 1e3;

/// Half the span of the central differences [V].
const STEP: f64 = 1e-5;

/// A transistor with a source on each terminal, the drain and the gate ones driven, compiled once for every run of it.
struct Driven {
    /// The project of its twin.
    project: Project,
    /// Its compiled design, of an operating point that prints nothing.
    design: CompiledDesign,
    /// The designs of its runs by the analysis and the signals printed, which a design fixes when it is built: a session of
    /// one takes its own params.
    variants: RefCell<HashMap<String, CompiledDesign>>,
    /// Its twin below `tests/spice`, of the module `NmosAcZeroDrainBias` with the sources `vd`, `vg`, `vs`, `vb`.
    file: &'static str,
    /// The gate voltage that turns its channel on [V].
    on: f64,
}

impl Driven {
    /// The top module of the twins.
    const TOP: &'static str = "NmosAcZeroDrainBias";

    /// The twin `file`, compiled, whose channel is on at the gate voltage `on`.
    fn of(file: &'static str, on: f64) -> Driven {
        let project = Project::file(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice").join(file)).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides { analysis: Some("op".into()), top: Some(Self::TOP.into()), ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        let design = CompiledDesign::build(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
        Driven { project, design, variants: RefCell::default(), file, on }
    }

    /// The values of `signals` in a run of `analysis` with each `params` path set: at the first frequency of a sweep.
    fn row(&self, analysis: &str, signals: &[&str], params: &[(&str, f64)]) -> Vec<f64> {
        let small_signal = analysis == "ac";
        let overrides = RequestOverrides {
            analysis: Some(analysis.into()),
            top: Some(Self::TOP.into()),
            print: signals.iter().map(|signal| signal.to_string()).collect(),
            from: small_signal.then_some(FREQUENCY),
            to: small_signal.then_some(FREQUENCY),
            per_decade: small_signal.then_some(1),
            reltol: Some(1e-9),
            params: params.iter().map(|(path, value)| (format!("{}.{path}", Self::TOP), HostValue::Real(*value))).collect(),
            ..RequestOverrides::default()
        };
        let spec = self.project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        let mut variants = self.variants.borrow_mut();
        let design = variants.entry(format!("{analysis} {signals:?}")).or_insert_with(|| self.design.variant(&spec).unwrap_or_else(|f| panic!("{f}")));
        let mut session = design.session(&spec).unwrap_or_else(|f| panic!("{f}"));
        let table = session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
        // an operating point prints one row for each signal, its name and its value; a sweep one row, its frequency and then
        // the magnitude and the phase of each signal
        let cells: Vec<&TableCell> = if small_signal { table.rows[0].iter().skip(1).collect() } else { table.rows.iter().map(|row| &row[1]).collect() };
        assert_eq!(cells.len(), if small_signal { 2 * signals.len() } else { signals.len() }, "{:?}", table.columns);
        cells.into_iter().map(|cell| match cell {
            TableCell::Real(value) => *value,
            other => panic!("{other:?} in {:?}", table.columns),
        }).collect()
    }

    /// The central difference of the operating-point `signals` over the voltage of `driven` at the bias `(vd, vg)`.
    fn slopes(&self, signals: &[&str], driven: &str, bias: (f64, f64)) -> Vec<f64> {
        let at = |offset: f64| {
            let vd = bias.0 + if driven == "vd" { offset } else { 0.0 };
            let vg = bias.1 + if driven == "vg" { offset } else { 0.0 };
            self.row("op", signals, &[("vd.dc", vd), ("vg.dc", vg)])
        };
        at(STEP).iter().zip(at(-STEP)).map(|(up, down)| (up - down) / (2.0 * STEP)).collect()
    }

    /// The real and imaginary parts of each of `signals` under a unit stimulus of `driven` at the bias `(vd, vg)`.
    fn response(&self, signals: &[&str], driven: &str, bias: (f64, f64)) -> Vec<(f64, f64)> {
        let stimulus = |source: &str| if source == driven { 1.0 } else { 0.0 };
        let row = self.row("ac", signals, &[("vd.dc", bias.0), ("vg.dc", bias.1), ("vd.ac", stimulus("vd")), ("vg.ac", stimulus("vg"))]);
        row.chunks(2).map(|pair| (pair[0] * pair[1].to_radians().cos(), pair[0] * pair[1].to_radians().sin())).collect()
    }

    /// Holds the conductances from the drain and from the gate to the drain and the source to the slopes of the DC currents,
    /// at no drain voltage with the channel on and off, and in saturation.
    fn hold_conductances(&self) {
        let currents = ["i(vd)", "i(vs)"];
        for bias in [(0.0, self.on), (0.0, 0.0), (1.0, self.on)] {
            for driven in ["vd", "vg"] {
                let slopes = self.slopes(&currents, driven, bias);
                for ((current, slope), (real, _)) in currents.iter().zip(slopes).zip(self.response(&currents, driven, bias)) {
                    let quantity = format!("d {current} / d {driven} at vd = {} V, vg = {} V", bias.0, bias.1);
                    ToleranceContract::AC_MAGNITUDE.assert(&Point::new(self.file, &quantity, Coordinate::Frequency(FREQUENCY)), slope, real);
                }
            }
        }
    }

    /// Holds the gate capacitances against the gate and the drain to the slopes of the gate charge the device reports.
    fn hold_gate_charge(&self) {
        for bias in [(0.0, self.on), (0.0, 0.0), (1.0, self.on)] {
            for driven in ["vd", "vg"] {
                let slope = self.slopes(&["m1.qg"], driven, bias)[0];
                let (_, imaginary) = self.response(&["i(vg)"], driven, bias)[0];
                let quantity = format!("d qg / d {driven} at vd = {} V, vg = {} V", bias.0, bias.1);
                ToleranceContract::AC_MAGNITUDE.assert(&Point::new(self.file, &quantity, Coordinate::Frequency(FREQUENCY)), slope, -imaginary / (TAU * FREQUENCY));
            }
        }
    }
}

#[test]
fn the_conductances_of_the_hisim_transistors_are_the_slopes_of_their_currents_with_and_without_drain_voltage() {
    // the elaboration of these models does not fit the stack of a test thread
    DeepStack::run(|| {
        let hisim2 = Driven::of("hisim/hisim2/nmos_ac_zero_drain_bias.msl", 1.5);
        hisim2.hold_conductances();
        hisim2.hold_gate_charge();
        Driven::of("hisim/hisim_hv1/nmos_ac_zero_drain_bias.msl", 5.0).hold_conductances();
        Driven::of("hisim/hisim_hv2/nmos_ac_zero_drain_bias.msl", 5.0).hold_conductances();
    });
}
