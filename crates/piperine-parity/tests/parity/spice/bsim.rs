//! Scope: the parity of the BSIM transistors of `std::spice::bsim` with ngspice-47 (design §6.2): the matrix of each
//! device walked against the real oracle, every cell compared under its contract.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use piperine_api::{ApiProject, ApiRecordField, Record, RequestOverrides, Session};
use piperine_parity::bench::Bench;
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::ngspice::Ngspice;
use piperine_parity::sinks::Kept;
use piperine_parity::spice::walker::MatrixWalker;
use piperine_solver::prelude::{AcSweepAnalysisOptions, AnalysisContext};

/// The matrices of the BSIM transistors: `tests/spice/bsim/<matrix>`.
pub(super) struct BsimMatrix;

impl BsimMatrix {
    /// The directory of the matrix `name`.
    fn directory(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice/bsim").join(name)
    }

    /// Walks the matrix `name` against ngspice-47 and returns the number of cells and of comparisons.
    pub(super) fn walk(name: &str) -> (usize, usize) {
        let walker = MatrixWalker::new(&Self::directory(name), Ngspice::from_environment()).expect("the matrix is complete");
        let walked = walker.walk().unwrap_or_else(|failure| panic!("{failure}"));
        (walked.len(), walked.iter().map(|cell| cell.comparisons).sum())
    }
}

#[test]
fn the_bsim3_transistor_matches_ngspice_in_every_cell_of_its_matrix() {
    let (cells, comparisons) = BsimMatrix::walk("bsim3");
    assert!(cells >= 148 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

/// A twin of a matrix whose four terminals one AC source drives together: a closed form, since a model that depends on
/// terminal differences only carries no current then.
struct CommonModeDrive;

impl CommonModeDrive {
    /// The magnitude of the AC current of the source `source` of the twin `case` of the matrix `matrix`, at each frequency
    /// of a sweep from 1 MHz to 10 GHz, ten points a decade.
    fn currents(matrix: &str, case: &str, source: &str) -> Vec<(f64, f64)> {
        let mut bench = Bench::load_file(case, BsimMatrix::directory(matrix).join(format!("{case}.msl")));
        let options = AcSweepAnalysisOptions { start_frequency: 1e6, stop_frequency: 1e10, steps: 41, logarithmic: true };
        let sweep = bench.circuit().ac(AnalysisContext::default()).expect("ac").solve_sweep(options).unwrap_or_else(|error| panic!("{case}: the sweep does not solve: {error}"));
        sweep
            .iter()
            .map(|step| (step.frequency, step.get_branch(bench.source(source)).unwrap_or_else(|| panic!("{case}: no current of `{source}`")).norm()))
            .collect()
    }
}

#[test]
fn the_acnqs_bsim3_carries_no_current_when_every_terminal_moves_together() {
    // deviation BSIM3-2: ngspice-47's acnqsmod body column (b3acld.c 383, 386) gives this drive a drain current up to
    // about 3e-5 A; the relaxed channel of the library depends on terminal differences only, so it gives none
    for (frequency, current) in CommonModeDrive::currents("bsim3", "acnqs_common_mode", "vd") {
        let point = Point::new("acnqs_common_mode", "|i(vd)|", Coordinate::Frequency(frequency));
        ToleranceContract::AC_MAGNITUDE.assert(&point, 0.0, current);
    }
}

#[test]
fn the_bsim3_v32_matches_ngspice_in_every_cell_of_its_matrix() {
    let (cells, comparisons) = BsimMatrix::walk("bsim3_v32");
    assert!(cells >= 113 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

/// The operating point of a twin of a matrix run as the host runs it: the records its reactions wrote.
struct HostOperatingPoint {
    /// Every record the run delivered, in order.
    records: Vec<Record>,
}

impl HostOperatingPoint {
    /// The operating point of the top `top` of the twin `case` of the matrix `matrix`.
    fn run(matrix: &str, case: &str, top: &str) -> HostOperatingPoint {
        let path = BsimMatrix::directory(matrix).join(format!("{case}.msl"));
        let project = ApiProject::file(&path).unwrap_or_else(|failure| panic!("{case}: {failure}"));
        let overrides = RequestOverrides {
            analysis: Some("op".to_string()),
            top: Some(top.to_string()),
            ..RequestOverrides::default()
        };
        let spec = project.request(None, &overrides).unwrap_or_else(|failure| panic!("{case}: {failure}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|failure| panic!("{case}: {failure}"));
        let kept = Rc::new(RefCell::new(Kept::default()));
        session.run(kept.clone()).unwrap_or_else(|failure| panic!("{case}: {failure}"));
        let records = kept.borrow().0.clone();
        HostOperatingPoint { records }
    }

    /// The real field `field` of `record`.
    fn field(record: &Record, field: &str) -> f64 {
        match record.fields.iter().find(|(name, _)| name == field) {
            Some((_, ApiRecordField::Real(value))) => *value,
            other => panic!("no real `{field}` in {record:?}: {other:?}"),
        }
    }

    /// The distinct records of the run: the instance below `top`, the stream, the voltage and the limit; a record the
    /// reaction writes again at the same bias is counted once.
    fn distinct_records(&self, top: &str) -> Vec<(String, String, f64, f64)> {
        let mut found: Vec<(String, String, f64, f64)> = Vec::new();
        for record in &self.records {
            let instance = record.instance.strip_prefix(&format!("{top}.")).unwrap_or(&record.instance).to_string();
            let entry = (instance, record.stream.clone(), Self::field(record, "voltage"), Self::field(record, "limit"));
            if !found.iter().any(|seen| seen.0 == entry.0 && seen.1 == entry.1 && seen.3 == entry.3) {
                found.push(entry);
            }
        }
        found.sort_by(|a, b| (a.0.as_str(), a.1.as_str()).cmp(&(b.0.as_str(), b.1.as_str())));
        found
    }
}

/// The safe-operating-area records of `Bsim3V32` (`b3v32soachk.c` 36-341) on the twins `safe_operating_area` (n-channel)
/// and `safe_operating_area_pmos` (the same cards at the mirrored bias): four cards, one per way of giving the bounds,
/// at drain 3 V, gate 2 V, bulk 0.5 V (m4 with its source on the gate node), every voltage negated for the p-channel.
struct SafeOperatingArea;

impl SafeOperatingArea {
    /// The warnings ngspice-47 prints for `safe_operating_area.cir` under `.options warn=1`, as records: the instance,
    /// the stream of the module, the voltage and the bound of the message `<V>=<voltage> has exceeded <bound>=<limit>`,
    /// for the n-channel twin. A message ngspice prints twice (m2's `Vgb`, from the blocks of `vgsr_max` and of
    /// `vgbr_max`) is one record here.
    const NMOS: [(&'static str, &'static str, f64, f64); 16] = [
        // card a, no reverse bound: Vgs=2 > Vgs_max=1, Vgb=1.5 > Vgs_max=1, Vgd=-1 > Vgd_max=0.5, Vds=3 > Vds_max=2, Vbd=-2.5 > Vbd_max=2
        ("m1", "bsim3v32_bulk_drain_over_voltage", -2.5, 2.0),
        ("m1", "bsim3v32_drain_source_over_voltage", 3.0, 2.0),
        ("m1", "bsim3v32_gate_bulk_over_voltage", 1.5, 1.0),
        ("m1", "bsim3v32_gate_drain_over_voltage", -1.0, 0.5),
        ("m1", "bsim3v32_gate_source_over_voltage", 2.0, 1.0),
        // card b, vgb_max and vbs_max given: Vgb=1.5 > Vgb_max=1, Vbs=0.5 > Vbs_max=0.25
        ("m2", "bsim3v32_bulk_source_over_voltage", 0.5, 0.25),
        ("m2", "bsim3v32_gate_bulk_over_voltage", 1.5, 1.0),
        // card c, every reverse bound, no vbs_max: Vgs=2 > Vgs_max=1, Vgd=-1 > Vgdr_max=0.5, Vgb=1.5 > Vgb_max=1,
        // Vbs=0.5 > Vbd_max=0.25, Vbd=-2.5 > Vbdr_max=2
        ("m3", "bsim3v32_bulk_drain_reverse_over_voltage", -2.5, 2.0),
        ("m3", "bsim3v32_bulk_source_over_voltage", 0.5, 0.25),
        ("m3", "bsim3v32_gate_bulk_over_voltage", 1.5, 1.0),
        ("m3", "bsim3v32_gate_drain_reverse_over_voltage", -1.0, 0.5),
        ("m3", "bsim3v32_gate_source_over_voltage", 2.0, 1.0),
        // card d, every bound both ways: Vgs=-2 > Vgsr_max=1, Vds=1 > Vds_max=0.5, Vgb=-0.5 > Vgbr_max=0.25, Vbs=-1.5 > Vbsr_max=1
        ("m4", "bsim3v32_bulk_source_reverse_over_voltage", -1.5, 1.0),
        ("m4", "bsim3v32_drain_source_over_voltage", 1.0, 0.5),
        ("m4", "bsim3v32_gate_bulk_reverse_over_voltage", -0.5, 0.25),
        ("m4", "bsim3v32_gate_source_reverse_over_voltage", -2.0, 1.0),
    ];

    /// Holds the records of the twin `case` (top `top`) to ngspice's warnings, each voltage times `sign` (1 for the
    /// n-channel twin, -1 for the p-channel one: ngspice prints the same messages with the voltages negated).
    fn hold(case: &str, top: &str, sign: f64) {
        let written = HostOperatingPoint::run("bsim3_v32", case, top).distinct_records(top);
        let wanted: Vec<(&str, &str)> = Self::NMOS.iter().map(|(instance, stream, _, _)| (*instance, *stream)).collect();
        let found: Vec<(&str, &str)> = written.iter().map(|(instance, stream, _, _)| (instance.as_str(), stream.as_str())).collect();
        assert_eq!(found, wanted, "{case}: the records are those of ngspice's warnings: {written:?}");
        for ((instance, stream, voltage, limit), written) in Self::NMOS.iter().zip(&written) {
            let quantity = format!("{instance} {stream}");
            ToleranceContract::DC_VOLTAGE.assert(&Point::new(case, &quantity, Coordinate::OperatingPoint), sign * voltage, written.2);
            assert_eq!(written.3, *limit, "{case}: {quantity}: the limit is the card's bound");
        }
    }
}

#[test]
fn the_bsim3_v32_writes_a_record_for_each_bound_ngspice_warns_of() {
    SafeOperatingArea::hold("safe_operating_area", "SafeOperatingArea", 1.0);
    SafeOperatingArea::hold("safe_operating_area_pmos", "SafeOperatingAreaPmos", -1.0);
}

#[test]
fn the_bsim3_version_3_1_transistor_matches_ngspice_in_every_cell_of_its_matrix() {
    let (cells, comparisons) = BsimMatrix::walk("bsim3_v1");
    assert!(cells >= 97 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn the_bsim3_version_3_0_matches_ngspice_in_every_cell_of_its_matrix() {
    let (cells, comparisons) = BsimMatrix::walk("bsim3_v0");
    assert!(cells >= 59 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}
