//! Scope: the parity of the bipolar transistors of `std::spice::bipolar` with ngspice-47 (design §6.2): the matrix of each
//! device walked against the real oracle, every cell compared under its contract.

use std::path::{Path, PathBuf};

use piperine_api::{Project, RecordField, Record, RequestOverrides, Session};
use piperine_parity::bench::Bench;
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::sinks::Kept;
use piperine_parity::source::run::SourceRun;
use piperine_solver::prelude::{AcSweepAnalysisOptions, AnalysisContext};

use super::family_matrix::FamilyMatrix;

/// The matrices of the bipolar transistors: `tests/spice/bipolar/<matrix>`.
pub(super) struct BipolarMatrix;

impl BipolarMatrix {
    /// The directory of the matrix `name`.
    fn directory(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice/bipolar").join(name)
    }

    /// Walks the matrix `name` against ngspice-47 and returns the number of cells and of comparisons.
    pub(super) fn walk(name: &str) -> (usize, usize) {
        FamilyMatrix::totals(FamilyMatrix::walk("bipolar", name))
    }
}

#[test]
fn the_transistor_currents_match_ngspice_in_every_cell_of_their_matrix() {
    // four more cells record a deviation of ngspice; `recorded_deviations` of `source_behavior` holds the library there
    let (cells, comparisons) = BipolarMatrix::walk("currents");
    assert!(cells >= 25 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn the_transistor_charges_and_noise_match_ngspice_in_every_cell_of_their_matrix() {
    let (cells, comparisons) = BipolarMatrix::walk("charges");
    assert!(cells >= 12 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn the_bipolar_characteristics_match_ngspice_in_every_cell_of_their_matrix() {
    let (cells, comparisons) = BipolarMatrix::walk("characteristics");
    assert!(cells >= 21 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn the_vbic_transistor_matches_ngspice_in_every_cell_of_its_matrix() {
    let (cells, comparisons) = BipolarMatrix::walk("vbic");
    assert!(cells >= 53 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

/// A twin of the matrix `vbic` solved by the library alone, for the closed forms that hold a value where ngspice's is
/// wrong (two rows of `deviations.md`).
struct VbicTwin {
    /// The case the twin is, reported in a failure.
    case: String,
    /// The compiled twin.
    bench: Bench,
}

impl VbicTwin {
    /// The twin `case.msl` of the matrix `vbic`, compiled.
    fn load(case: &str) -> VbicTwin {
        VbicTwin { case: case.to_string(), bench: Bench::load_file(case, BipolarMatrix::directory("vbic").join(format!("{case}.msl"))) }
    }

    /// The potentials of `nodes` at the operating point.
    fn operating_point(&mut self, nodes: &[&str]) -> Vec<f64> {
        let identifiers: Vec<_> = nodes.iter().map(|node| self.bench.node(node)).collect();
        let case = self.case.clone();
        let solved = self.bench.circuit().dc(AnalysisContext::default()).expect("dc").solve().unwrap_or_else(|error| panic!("{case}: the operating point does not solve: {error}"));
        identifiers.iter().zip(nodes).map(|(identifier, node)| solved.get_node(identifier).unwrap_or_else(|| panic!("{case}: no node `{node}`"))).collect()
    }

    /// The potential of `node` at the operating point with the `dc` of the source `source` set to `volts`.
    fn operating_point_at(&mut self, source: &str, volts: f64, node: &str) -> f64 {
        self.bench.set(source, "dc", volts);
        self.operating_point(&[node])[0]
    }

    /// The real and imaginary parts of the small-signal potential of `node` at 1 Hz, the twin's sources stimulating it.
    fn small_signal_at_one_hertz(&mut self, node: &str) -> (f64, f64) {
        let identifier = self.bench.node(node);
        let case = self.case.clone();
        let options = AcSweepAnalysisOptions { start_frequency: 1.0, stop_frequency: 10.0, steps: 2, logarithmic: true };
        let sweep = self.bench.circuit().ac(AnalysisContext::default()).expect("ac").solve_sweep(options).unwrap_or_else(|error| panic!("{case}: the sweep does not solve: {error}"));
        let first = sweep.iter().next().unwrap_or_else(|| panic!("{case}: the sweep holds no step"));
        let value = first.get_node(&identifier).unwrap_or_else(|| panic!("{case}: no node `{node}`"));
        (value.re, value.im)
    }
}

#[test]
fn a_self_heating_pnp_is_the_mirror_of_the_npn() {
    let nodes = ["c", "b", "dt"];
    let npn = VbicTwin::load("smoke_self_heating_npn").operating_point(&nodes);
    let pnp = VbicTwin::load("smoke_self_heating_pnp").operating_point(&nodes);
    for (index, node) in nodes.iter().enumerate() {
        let mirrored = if *node == "dt" { npn[index] } else { -npn[index] };
        let quantity = format!("v({node})");
        ToleranceContract::DC_VOLTAGE.assert(&Point::new("smoke_self_heating_pnp", &quantity, Coordinate::OperatingPoint), mirrored, pnp[index]);
    }
}

#[test]
fn the_small_signal_rise_below_the_thermal_corner_is_the_slope_of_the_operating_point() {
    // `self_heating_ac_thermal`: base 0.8 V with a unit stimulus, thermal corner near 530 kHz, so at 1 Hz the rise follows
    // the bias; the central difference over 1 mV is within 3e-4 of the slope (the second-order term of an exponential
    // over a thermal voltage of 26 mV)
    let mut twin = VbicTwin::load("self_heating_ac_thermal");
    let step = 1e-3;
    let above = twin.operating_point_at("v1", 0.8 + step, "dt");
    let below = twin.operating_point_at("v1", 0.8 - step, "dt");
    twin.bench.set("v1", "dc", 0.8);
    let slope = (above - below) / (2.0 * step);
    let (real, imaginary) = twin.small_signal_at_one_hertz("dt");
    assert!(slope > 0.0, "the rise grows with the base voltage: {slope} K/V");
    ToleranceContract::AC_MAGNITUDE.assert(&Point::new("self_heating_ac_thermal", "v(dt)", Coordinate::Frequency(1.0)), slope, real);
    // a thermal corner near 530 kHz puts the lag at 1 Hz near 2e-6 rad: the phase is zero under the contract of a phase
    ToleranceContract::AC_PHASE.assert(&Point::new("self_heating_ac_thermal", "arg v(dt)", Coordinate::Frequency(1.0)), 0.0, imaginary.atan2(real));
}

/// A record of a bound of `Vbic`'s safe-operating-area check: the instance below the top, the stream, the voltage and the
/// bound it exceeded.
#[derive(Debug)]
struct BoundRecord {
    /// The instance below the top, as `qa`.
    instance: String,
    /// The stream, as `vbic_base_emitter_over_voltage`.
    stream: String,
    /// The field `voltage`.
    voltage: f64,
    /// The field `limit`.
    limit: f64,
}

/// The operating point of a twin of the matrix `vbic` run as the host runs it: the records its reactions wrote.
struct VbicRecords {
    /// The top module, whose name prefixes every instance path.
    top: String,
    /// Every record the run delivered, in order.
    records: Vec<Record>,
}

impl VbicRecords {
    /// The stream of the operating-region record, which has a message and no bound.
    const REGION: &'static str = "vbic_operating_region";

    /// The records of the operating point of the top `top` of the twin `case`.
    fn of_operating_point(case: &str, top: &str) -> VbicRecords {
        let path = BipolarMatrix::directory("vbic").join(format!("{case}.msl"));
        let project = Project::file(&path).unwrap_or_else(|failure| panic!("{case}: {failure}"));
        let overrides = RequestOverrides { analysis: Some("op".to_string()), top: Some(top.to_string()), ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|failure| panic!("{case}: {failure}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|failure| panic!("{case}: {failure}"));
        let mut kept = Kept::default();
        session.run(&mut kept).unwrap_or_else(|failure| panic!("{case}: {failure}"));
        let records = kept.0.clone();
        VbicRecords { top: top.to_string(), records }
    }

    /// The instance of `record` below the top.
    fn instance(&self, record: &Record) -> String {
        record.instance.strip_prefix(&format!("{}.", self.top)).unwrap_or(&record.instance).to_string()
    }

    /// The field `field` of `record`.
    fn field<'a>(record: &'a Record, field: &str) -> &'a RecordField {
        record.fields.iter().find(|(name, _)| name == field).map(|(_, value)| value).unwrap_or_else(|| panic!("no `{field}` in {record:?}"))
    }

    /// The real field `field` of `record`.
    fn real(record: &Record, field: &str) -> f64 {
        match VbicRecords::field(record, field) {
            RecordField::Real(value) => *value,
            other => panic!("`{field}` of {record:?} is no real: {other:?}"),
        }
    }

    /// The text field `field` of `record`.
    fn text(record: &Record, field: &str) -> String {
        match VbicRecords::field(record, field) {
            RecordField::Text(value) => value.clone(),
            other => panic!("`{field}` of {record:?} is no text: {other:?}"),
        }
    }

    /// The distinct records of the bounds, sorted by instance and stream; a record written again at the same bias is
    /// counted once.
    fn bounds(&self) -> Vec<BoundRecord> {
        let mut found: Vec<BoundRecord> = Vec::new();
        for record in self.records.iter().filter(|record| record.stream != VbicRecords::REGION) {
            let entry = BoundRecord { instance: self.instance(record), stream: record.stream.clone(), voltage: VbicRecords::real(record, "voltage"), limit: VbicRecords::real(record, "limit") };
            if !found.iter().any(|seen| seen.instance == entry.instance && seen.stream == entry.stream) {
                found.push(entry);
            }
        }
        found.sort_by(|first, second| (first.instance.as_str(), first.stream.as_str()).cmp(&(second.instance.as_str(), second.stream.as_str())));
        found
    }

    /// The distinct operating-region records, the instance and the message, sorted by instance.
    fn regions(&self) -> Vec<(String, String)> {
        let mut found: Vec<(String, String)> = Vec::new();
        for record in self.records.iter().filter(|record| record.stream == VbicRecords::REGION) {
            let entry = (self.instance(record), VbicRecords::text(record, "msg"));
            if !found.contains(&entry) {
                found.push(entry);
            }
        }
        found.sort();
        found
    }
}

/// The safe-operating-area check of `Vbic` (`vbicsoachk.c` 35-127) on the twin `safe_operating_area`: what ngspice-47
/// prints for `safe_operating_area.cir` under `.options warn=2`, as the records of the module.
struct VbicSafeOperatingArea;

impl VbicSafeOperatingArea {
    /// The warnings of the bounds, `Instance: <q> Model: <card> |V..|=<voltage> has exceeded V.._max=<limit>`, sorted by
    /// instance and stream; ngspice's message of the substrate prints no voltage, so its voltage is the deck's: the
    /// substrate 0.4 V beyond the collector, in the frame of the polarity (`VBICtype` times `v(s, c)`).
    const BOUNDS: [(&'static str, &'static str, f64, f64); 6] = [
        ("qa", "vbic_base_collector_over_voltage", 2.3, 1.0),
        ("qa", "vbic_base_emitter_over_voltage", 0.7, 0.5),
        ("qa", "vbic_collector_emitter_over_voltage", 3.0, 2.0),
        ("qa", "vbic_collector_substrate_over_voltage", 3.0, 2.5),
        ("qb", "vbic_substrate_forward_bias", 0.4, 0.3),
        ("qc", "vbic_substrate_forward_bias", 0.4, 0.3),
    ];

    // deviation VBIC-6
    /// The operating region of each junction pair, in the frame of the polarity. ngspice-47 compares magnitudes, so it
    /// prints `device is in saturation` for qa, whose B-C junction is 2.3 V reverse biased; qa is
    /// forward biased. The others agree with ngspice: qb's B-C voltage of 0.3 V is above its `vbcfwd` of 0.1 V but under
    /// its `vbefwd` of 0.5 V, which both read for both junctions, so qb is forward biased; qc, a pnp, has both junctions
    /// forward.
    const REGIONS: [(&'static str, &'static str); 4] = [
        ("qa", "device is forward biased"),
        ("qb", "device is forward biased"),
        ("qc", "device is in saturation"),
        ("qd", "device is off"),
    ];
}

#[test]
fn the_vbic_writes_a_record_for_each_bound_ngspice_warns_of() {
    let written = VbicRecords::of_operating_point("safe_operating_area", "SafeOperatingArea");
    let bounds = written.bounds();
    let found: Vec<(&str, &str)> = bounds.iter().map(|record| (record.instance.as_str(), record.stream.as_str())).collect();
    let wanted: Vec<(&str, &str)> = VbicSafeOperatingArea::BOUNDS.iter().map(|(instance, stream, _, _)| (*instance, *stream)).collect();
    assert_eq!(found, wanted, "the records of the bounds are those of ngspice's warnings, none for qd: {bounds:?}");
    for ((instance, stream, voltage, limit), record) in VbicSafeOperatingArea::BOUNDS.iter().zip(&bounds) {
        let quantity = format!("{instance} {stream}");
        ToleranceContract::DC_VOLTAGE.assert(&Point::new("safe_operating_area", &quantity, Coordinate::OperatingPoint), *voltage, record.voltage);
        assert_eq!(record.limit, *limit, "{quantity}: the limit is the card's bound");
    }
    let regions = written.regions();
    let wanted: Vec<(String, String)> = VbicSafeOperatingArea::REGIONS.iter().map(|(instance, message)| (instance.to_string(), message.to_string())).collect();
    assert_eq!(regions, wanted, "the operating regions of the junctions in the frame of the polarity");
}

#[test]
fn the_hicum2_transistor_matches_ngspice_in_every_cell_of_its_matrix() {
    let (cells, comparisons) = BipolarMatrix::walk("hicum2");
    assert!(cells >= 63 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

/// A HICUM pnp against the npn of the same card at the mirrored bias, the closed form of a type applied once: ngspice-47 has
/// no pnp to compare with (it applies the type twice, `hicumL2.cpp` 1790-1797, a recorded deviation).
struct MirroredGummel {
    /// The compiled twin.
    bench: Bench,
}

impl MirroredGummel {
    /// The twin at `relative`, below `tests/spice/bipolar`, labelled `label` in a failure.
    fn load(label: &str, relative: &str) -> MirroredGummel {
        MirroredGummel { bench: Bench::load_file(label, Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice/bipolar").join(relative)) }
    }

    /// The currents of `v1` and `v2` with the base source at `base` volts.
    fn currents(&mut self, base: f64) -> (f64, f64) {
        self.bench.set("v1", "dc", base);
        let solved = self.bench.circuit().dc(AnalysisContext::default()).expect("dc").solve().unwrap_or_else(|error| panic!("the operating point at {base} V: {error}"));
        let flow = |source: &str| solved.get_branch(self.bench.source(source)).unwrap_or_else(|| panic!("no flow of `{source}` at {base} V"));
        (flow("v1"), flow("v2"))
    }
}

#[test]
fn a_hicum2_pnp_is_the_npn_mirrored() {
    let mut pnp = MirroredGummel::load("hicum2 pnp", "hicum2/gummel_pnp.msl");
    let mut npn = MirroredGummel::load("hicum2 npn mirror", "hicum2/gummel_npn_mirror.msl");
    // the sweep of the cell gummel_npn_mirror, 0.3 V to 1.04 V by 20 mV; the pnp's base and collector at the opposite bias
    for index in 0..=37 {
        let base = 0.3 + 0.02 * index as f64;
        let (npn_base, npn_collector) = npn.currents(base);
        let (pnp_base, pnp_collector) = pnp.currents(-base);
        ToleranceContract::DC_CURRENT.assert(&Point::new("hicum2 pnp", "i(v1)", Coordinate::Sweep(-base)), -npn_base, pnp_base);
        ToleranceContract::DC_CURRENT.assert(&Point::new("hicum2 pnp", "i(v2)", Coordinate::Sweep(-base)), -npn_collector, pnp_collector);
    }
}

/// The safe-operating-area records of `Hicum2` and `Hicum2SelfHeating` (`hicum2soachk.c` 40-66), on both modules: the
/// matrix holds those of `Hicum2` to ngspice's warnings (`limits(...)`), and the bench
/// `tests/spice/bipolar/hicum2/soa_records.msl` places two transistors past each of their three bounds and one inside all
/// three.
struct HicumSafeOperatingArea;

impl HicumSafeOperatingArea {
    /// The three record streams of a HICUM, each with the terminal voltage it bounds in the bench: B-E 0.7 V, B-C 1.3 V, C-E 2 V.
    const STREAMS: [(&'static str, f64); 3] = [
        ("hicum2_base_emitter_over_voltage", 0.7),
        ("hicum2_base_collector_over_voltage", 1.3),
        ("hicum2_collector_emitter_over_voltage", 2.0),
    ];

    /// Every record of the bench's transient.
    fn records() -> Vec<Record> {
        SourceRun::in_directory("tests/spice/bipolar/hicum2").records_of("soa_records.msl", "SoaRecords")
    }

    /// The real field `name` of `record`.
    fn real(record: &Record, name: &str) -> f64 {
        match record.fields.iter().find(|(field, _)| field == name) {
            Some((_, RecordField::Real(value))) => *value,
            other => panic!("`{}` carries the real field `{name}`: {other:?}", record.stream),
        }
    }
}

#[test]
fn a_hicum2_past_each_safe_operating_area_bound_writes_its_record_and_one_inside_writes_none() {
    let records = HicumSafeOperatingArea::records();
    // `past` is a `Hicum2` with bounds 0.5, 1.0, 1.5 V and `heated` a `Hicum2SelfHeating` with 0.6, 1.2, 1.9 V, in the
    // order of the streams; `within` has 0.8, 1.4, 2.1 V
    for (instance, limits) in [("past", [0.5, 1.0, 1.5]), ("heated", [0.6, 1.2, 1.9])] {
        for ((stream, voltage), limit) in HicumSafeOperatingArea::STREAMS.iter().zip(limits) {
            let written: Vec<&Record> = records.iter().filter(|record| record.instance == format!("SoaRecords.{instance}") && record.stream == *stream).collect();
            assert!(!written.is_empty(), "`{instance}` past its bound of {limit} V writes `{stream}`: {records:?}");
            for record in written {
                assert_eq!(HicumSafeOperatingArea::real(record, "limit"), limit, "`{instance}` writes its own bound in `{stream}`");
                let quantity = format!("{instance} {stream}");
                ToleranceContract::DC_VOLTAGE.assert(&Point::new("hicum2 soa_records", &quantity, Coordinate::Time(record.time.expect("a time"))), *voltage, HicumSafeOperatingArea::real(record, "voltage"));
            }
        }
    }
    let inside: Vec<&Record> = records.iter().filter(|record| record.instance == "SoaRecords.within").collect();
    assert!(inside.is_empty(), "`within` stays inside its bounds and writes no record: {inside:?}");
}
