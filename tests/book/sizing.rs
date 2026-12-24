//! Scope: chapter 35 of the Book, "Sizing a circuit": the chapter's two projects, `stage` (a common-source
//! amplifier) and `supply` (a buck converter with a PID controller at two corners), assembled from the Book's own
//! files and run through `piperine::`. Held here: the margins of the first guess, where the margins cross zero
//! along the drain resistor, the search of `size` against the corner the chapter finds with a pencil, the
//! margins of the supply before and after the search at both corners, the four requests the chapter says are
//! refused, and the slopes the chapter derives by hand, each against a small change of the param it is taken
//! along. The searches and the Monte Carlo runs the chapter only prints are held to the binary by
//! `piperine-cli`'s Book test, and the two host scenarios by `host`. The sentences about `method = "gradient"`
//! and about the `gradients` key are `prose` rows: this tree has neither, so no run states them yet. Each test
//! opens with the inventory ids it holds, from `tests/book/inventory.tsv`.

use crate::support;

use piperine::{Batch, BatchOptions, BatchReport, CompiledDesign, Failure, OptimizeReport, OptimizeStop, Project, RecordField, RequestOverrides, Unwatched};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::contract::ToleranceContract;
use support::book::Book;
use support::chapter::Chapter;
use support::inventory::Inventory;
use support::model::{Model, Ran};
use support::printed::Printed;
use support::records::Fields;
use support::refusal::Refusal;

/// A project of the chapter, as the Book has written its files by a given block.
struct SizingProject;

impl SizingProject {
    /// The package `name` made of its manifest and of `sources`, each as it stands at the block `last`, with
    /// `more` added to the manifest: the runs a test writes beside the Book's.
    fn written(name: &str, sources: &[&str], last: &str, more: &str) -> Model {
        let book = Book::read();
        let inventory = Inventory::read();
        let until = inventory.checked_block(&book, last).id();
        let manifest = format!("{}{more}", book.file(&format!("{name}/Piperine.toml"), until));
        sources.iter().fold(Model::package(&manifest), |model, source| model.with_source(source, &book.file(&format!("{name}/{source}"), until)))
    }

    /// The amplifier's project with every run of the chapter, and `more` added to its manifest.
    fn stage(more: &str) -> Model {
        SizingProject::written("stage", &["src/lib.msl", "benches/stage.msl"], "sizing#48", more)
    }

    /// The converter's project with every run of the chapter.
    fn supply() -> Model {
        SizingProject::written("supply", &["src/lib.msl", "benches/startup.msl"], "sizing#69", "")
    }

    /// The overrides that set the params `values` and ask the solver for `reltol`.
    fn at(values: &[(&str, f64)], reltol: f64) -> RequestOverrides {
        RequestOverrides { params: values.iter().map(|(path, value)| (path.to_string(), *value)).collect(), reltol: Some(reltol), ..RequestOverrides::default() }
    }

    /// The report of the search the run `run` of `model` asks for, or why it is refused.
    fn search(model: &Model, run: &str) -> Result<BatchReport, Failure> {
        let project = Project::at(model.opened_path())?;
        let spec = project.request(Some(run), &RequestOverrides::default())?;
        let design = CompiledDesign::build(&project, &spec, &CompileCache::shared().settings())?;
        let batch = Batch::of(&spec)?.expect("the run has a batch key");
        batch.run(&design, &spec, &BatchOptions::default(), &mut Unwatched)
    }

    /// The report of an optimization. Panics when `report` is of another loop.
    fn optimum(report: BatchReport) -> OptimizeReport {
        match report {
            BatchReport::Optimize(report) => report,
            other => panic!("the report of a search, found {other:?}"),
        }
    }

    /// The code and the message of the refusal of the run `run` of `model`. Panics when the run is not refused.
    fn refused(model: &Model, run: &str) -> (String, String) {
        match SizingProject::search(model, run) {
            Ok(report) => panic!("the run `{run}` is not refused: {report:?}"),
            Err(failure) => Refusal::reported(&failure).into_iter().map(|reported| (reported.code, reported.message)).next().expect("a refusal has a diagnostic"),
        }
    }
}

/// The margins a run wrote: the last `target` record of each name of each instance.
struct Margins {
    /// Each margin by the path of its instance, a dot and its name, in the order of its first record.
    last: Vec<(String, f64)>,
}

impl Margins {
    /// The margins of `ran`.
    fn of(ran: &Ran) -> Margins {
        let mut last: Vec<(String, f64)> = Vec::new();
        for record in ran.stream("checks") {
            let RecordField::Text(name) = Fields::of(record, "name") else { panic!("a check has a name: {:?}", record.fields) };
            let path = format!("{}.{name}", record.instance);
            let margin = Fields::real(record, "margin");
            match last.iter_mut().find(|(known, _)| *known == path) {
                Some(entry) => entry.1 = margin,
                None => last.push((path, margin)),
            }
        }
        Margins { last }
    }

    /// The margin `path`. Panics naming the margins the run wrote when it wrote none of that path.
    fn get(&self, path: &str) -> f64 {
        self.last.iter().find(|(known, _)| known == path).unwrap_or_else(|| panic!("no margin `{path}` among {:?}", self.last)).1
    }

    /// How many margins the run wrote.
    fn count(&self) -> usize {
        self.last.len()
    }

    /// The smallest margin of the run.
    fn worst(&self) -> f64 {
        self.last.iter().map(|(_, margin)| *margin).fold(f64::INFINITY, f64::min)
    }
}

#[test]
fn the_first_guess_of_the_stage_misses_its_gain_and_the_run_passes_all_the_same() {
    // sizing#1, sizing#2, sizing#3 (run): the parts, the bench and its measurement, run as `look` runs them.
    // sizing~d87f30d5 "The values vg = 0.9 V and rd = 5 kΩ are a first guess"; sizing~58ff26bf "it rests at 2.5 V,
    // and the stage draws 160 µA of the 200 µA allowed"; sizing~61e2792c "The run passes, with a wish missed by
    // 60 %."; sizing~637114ec "A target only reports."; sizing~978e66af "It never fails a run"
    let ran = SizingProject::stage("").of_run("look").run(RequestOverrides::default()).unwrap_or_else(|failure| panic!("a missed target fails no run: {failure}"));
    let margins = Margins::of(&ran);
    assert_eq!(margins.count(), 4, "the four wishes of the stage");
    Printed::holds("-5.995020e-1", margins.get("Stage.gain"), "the gain margin of the first guess");
    Printed::holds("1.083323e0", margins.get("Stage.bias"), "the bias margin of the first guess");
    Printed::holds("1.999875e-1", margins.get("Stage.power"), "the power margin of the first guess");
    Printed::holds("4.0", 10.0 * (1.0 + margins.get("Stage.gain")), "the gain of the first guess");
    Printed::holds("2.5", 1.2 * (1.0 + margins.get("Stage.bias")), "the resting voltage of the drain, in volts");
    Printed::holds("160", 200.0 * (1.0 - margins.get("Stage.power")), "the resting current, in microamperes");
    assert!(margins.get("Stage.speed") > 0.9, "the drain of the first guess is fast: {}", margins.get("Stage.speed"));
}

#[test]
fn the_margins_of_the_stage_cross_zero_where_the_chapter_says() {
    // sizing#2 (run). sizing~80803cd6 "with rd from 2 kΩ to 18 kΩ and vg left at 0.9 V"; sizing~10ff5622 "Each
    // curve crosses zero where its wish is met exactly."; sizing~7018f1a7 "With vg held at 0.9 V the window is
    // narrow and the gain in it barely passes 10.": gain turns positive between 12 kΩ and 13 kΩ, bias turns
    // negative between 13 kΩ and 13.5 kΩ, and at 13 kΩ every margin is positive
    let stage = SizingProject::stage("").of_run("look");
    let at = |resistance: f64| Margins::of(&stage.run(SizingProject::at(&[("rd", resistance)], 1e-6)).unwrap_or_else(|failure| panic!("rd = {resistance}: {failure}")));
    let (below, inside, above) = (at(12e3), at(13e3), at(13.5e3));
    assert!(below.get("Stage.gain") < 0.0 && inside.get("Stage.gain") > 0.0, "gain crosses zero between 12 kΩ and 13 kΩ");
    assert!(inside.get("Stage.bias") > 0.0 && above.get("Stage.bias") < 0.0, "bias crosses zero between 13 kΩ and 13.5 kΩ");
    assert!(inside.worst() > 0.0, "every margin is positive at 13 kΩ: {:?}", inside.last);
    assert!(10.0 * (1.0 + inside.get("Stage.gain")) < 11.0, "the gain in the window barely passes 10");
}

#[test]
fn the_search_of_the_stage_ends_in_the_corner_the_pencil_finds() {
    // sizing#1, sizing#2, sizing#3 (run), the run `size` of sizing#9. sizing~09a7fba0 "a gain of 11.9, with
    // vg = 0.8547 V and rd = 16.69 kΩ"; sizing~203bf2ae "The drain settles as an exponential with the time
    // constant rd · 1 pF."; sizing~4ce4e041 "the time constant is 16.69 ns, and rd is 16.69 kΩ"; sizing~ab05b928
    // "the current is 2.1 V over 16.69 kΩ, 125.8 µA"; sizing~574d1be7 "an overdrive of 0.3547 V, and vg is
    // 0.8547 V"; sizing~0dd5ac18 "Its gain margin is 0.186 and the pencil gives 0.184."
    let stage = SizingProject::stage("");
    let report = SizingProject::optimum(SizingProject::search(&stage, "size").unwrap_or_else(|failure| panic!("{failure}")));
    let resistance = 50e-9 / (20.0_f64.ln() * 1e-12);
    let current = 2.1 / resistance;
    let over_drive = (2.0 * current / 2e-3).sqrt();
    Printed::holds("16.69", resistance / 1e3, "the drain resistor of the pencil, in kilohms");
    Printed::holds("125.8", current * 1e6, "the resting current of the pencil, in microamperes");
    Printed::holds("0.3547", over_drive, "the overdrive of the pencil, in volts");
    Printed::holds("0.184", 2e-3 * over_drive * resistance / 10.0 - 1.0, "the gain margin of the pencil");
    let best = |path: &str| report.best.iter().find(|(known, _)| known == path).unwrap_or_else(|| panic!("no `{path}` in {:?}", report.best)).1;
    let margin = |name: &str| report.margins.iter().find(|(known, _)| known == name).unwrap_or_else(|| panic!("no `{name}` in {:?}", report.margins)).1;
    assert!(ToleranceContract::OPTIMUM.holds(resistance, best("Stage.rd")), "the search finds rd = {}, the pencil {resistance}", best("Stage.rd"));
    assert!(ToleranceContract::OPTIMUM.holds(0.5 + over_drive, best("Stage.vg")), "the search finds vg = {}, the pencil {}", best("Stage.vg"), 0.5 + over_drive);
    Printed::holds("0.186", margin("gain"), "the gain margin the search ends with");
    Printed::holds("11.9", 10.0 * (1.0 + margin("gain")), "the gain the search ends with");
    assert_eq!(report.stopped, OptimizeStop::Converged, "the search converges");
    assert!(report.at_bounds.is_empty(), "no fence decides: {:?}", report.at_bounds);
}

#[test]
fn the_supply_holds_both_corners_only_after_the_search_at_both() {
    // sizing#51, sizing#52, sizing#53 (run): the power stage, the controller, the converter that judges its own
    // start, and the bench of two corners, run as `start`, `check` and `final` run them. sizing~c120756f "settled
    // is missed by twenty and forty times its limit"; sizing~2254b9ad "A run with params and no search prints all
    // eight margins:"; sizing~04c4eef8 "the same gains push 7.7 A through a 6 A inductor and overshoot to 3.49 V";
    // sizing~684d4c10 "1.2 % under the voltage limit and 17 % under the current limit"
    let run = |name: &str| Margins::of(&SizingProject::supply().of_run(name).run(RequestOverrides::default()).unwrap_or_else(|failure| panic!("{name}: {failure}")));
    let start = run("start");
    assert_eq!(start.count(), 8, "four margins at each of the two corners");
    Printed::holds("-2.3e1", start.get("Startup.high.settled"), "the integrator alone at the lively corner");
    Printed::holds("-4.2e1", start.get("Startup.low.settled"), "the integrator alone at the weak corner");
    let check = run("check");
    assert_eq!(check.count(), 8, "four margins at each of the two corners");
    assert!(check.get("Startup.low.overshoot") > 0.0 && check.get("Startup.low.inrush") > 0.0 && check.get("Startup.low.settled") > 0.0, "the weak corner holds: {:?}", check.last);
    Printed::holds("7.7", 6.0 * (1.0 - check.get("Startup.high.inrush")), "the inductor current at the lively corner, in amperes");
    Printed::holds("3.49", 3.4 * (1.0 - check.get("Startup.high.overshoot")), "the peak of the output at the lively corner, in volts");
    let last = run("final");
    assert!(last.worst() > 0.0, "every margin is positive at both corners: {:?}", last.last);
    Printed::holds("1.2", 100.0 * last.get("Startup.high.overshoot"), "the room under the voltage limit, in percent");
    Printed::holds("17", 100.0 * last.get("Startup.high.inrush"), "the room under the current limit, in percent");
}

#[test]
fn the_requests_the_chapter_says_are_refused_are_refused() {
    // sizing~1a18374c "a run with both optimize and sweeps is refused (P0010)"; sizing~e3537b2e "Naming a param of
    // another type, or the same param twice, is refused before anything runs (P0010)."; sizing~deed43c7 "A name in
    // objectives or constraints that no target of the design writes is refused (E0801)."; sizing~e5c9e368 "a param
    // that an instance gets from another param is set through that one, and a draw of it is refused (E0802)"
    let run = |name: &str, keys: &str| format!("\n[run.{name}]\nbench = \"benches/stage.msl\"\nanalysis = \"transient\"\nstop = 1e-6\nstreams = [\"sim\"]\n{keys}\n");
    let more = [
        run("swept", "sweeps = [{ param = \"goal\", values = [10.0, 12.0] }]\noptimize = { vary = [\"vg\", \"rd\"], objectives = [\"gain\"] }"),
        run("twice", "optimize = { vary = [\"vg\", \"vg\"], objectives = [\"gain\"] }"),
        run("unknown", "optimize = { vary = [\"vg\"], objectives = [\"swing\"] }"),
        run("derived", "mc = { draws = 2, seed = 1, constraints = [\"gain\"] }\nvary = [{ param = \"load.r\", dist = \"normal\", rel = 0.01 }]"),
    ];
    let stage = SizingProject::stage(&more.concat());
    for (name, code, said) in [
        ("swept", "P0010", "`optimize` does not go with `sweeps`"),
        ("twice", "P0010", "`vary` names `Stage.vg` twice"),
        ("unknown", "E0801", "`objectives` names `swing`, which is no target of the design"),
        ("derived", "E0802", "`Stage.load.r` is derived from `rd` of `Stage` by its placement: set that param instead"),
    ] {
        let (found, message) = SizingProject::refused(&stage, name);
        assert_eq!(found, code, "the run `{name}`: {message}");
        assert!(message.contains(said), "the run `{name}` says `{said}`: {message}");
    }
}

#[test]
fn the_divider_gains_less_over_a_large_change_than_its_slope_would_give() {
    // simulation#1 (run), the divider of chapter 11. sizing~196ee337 "5 V into 1 kΩ over 4 kΩ"; sizing~22f97118
    // "5 V"; sizing~2ba26c18 "4 V"; sizing~e38a3da6 "the slope of that along r2 is 5 V · r1 / (r1 + r2)²";
    // sizing~f95c13d4 "2 · 10−4 V/Ω"; sizing~fd8e82b7 "One more ohm in r2 raises b by 0.2 mV."; sizing~7d91c274 "Ten
    // ohms more give 2 mV more, closely."; sizing~242a7677 "went from 4 kΩ to 16 kΩ and gained 0.7 V, not 2.4 V":
    // the slope is the closed form, and a run 10 Ω away holds it
    let divider = Chapter::read().marked("divider.msl", "simulation#1");
    let node = |name: &str, resistance: f64| {
        let asked = RequestOverrides { analysis: Some("op".to_string()), print: vec!["a".to_string(), "b".to_string()], params: vec![("r2.r".to_string(), resistance)], ..RequestOverrides::default() };
        divider.run(asked).unwrap_or_else(|failure| panic!("r2 = {resistance}: {failure}")).signal(name)
    };
    let slope = 5.0 * 1e3 / (1e3 + 4e3_f64).powi(2);
    Printed::holds("2e-4", slope, "the slope of b along r2, in volts per ohm");
    Printed::holds("5.000000e0", node("Divider.a", 4e3), "the source's node");
    Printed::holds("4.000000e0", node("Divider.b", 4e3), "four fifths of 5 V");
    Printed::holds("0.0", node("Divider.a", 4010.0) - node("Divider.a", 4e3), "the source holds a");
    Printed::holds("2.0", 1e3 * (node("Divider.b", 4010.0) - node("Divider.b", 4e3)), "ten ohms more, in millivolts");
    Printed::holds("0.7", node("Divider.b", 16e3) - node("Divider.b", 4e3), "four times the resistance, in volts");
    Printed::holds("2.4", slope * 12e3, "what the slope would promise over 12 kΩ, in volts");
}

#[test]
fn the_slopes_of_the_margins_at_the_first_guess_are_the_ones_the_pencil_gives() {
    // sizing#2, sizing#3 (run). sizing~e1cb880c "The formulas of the hand check give what to expect at the first
    // guess, vg = 0.9 V and rd = 5 kΩ, where the overdrive is 0.4 V:" and the table under it: each slope of the
    // table, held by the margins of two runs a small change of the param apart
    let stage = SizingProject::stage("").of_run("look");
    let at = |volts: f64, resistance: f64| Margins::of(&stage.run(SizingProject::at(&[("vg", volts), ("rd", resistance)], 1e-8)).unwrap_or_else(|failure| panic!("vg = {volts}, rd = {resistance}: {failure}")));
    let (here, gate, drain) = (at(0.9, 5e3), at(0.901, 5e3), at(0.9, 5010.0));
    let along_gate = |name: &str| (gate.get(name) - here.get(name)) / 1e-3;
    let along_drain = |name: &str| (drain.get(name) - here.get(name)) / 10.0;
    Printed::holds("1.0", along_gate("Stage.gain"), "the gain margin along vg, per volt");
    Printed::holds("-3.3", along_gate("Stage.bias"), "the bias margin along vg, per volt");
    Printed::holds("-4.0", along_gate("Stage.power"), "the power margin along vg, per volt");
    Printed::holds("8.0e-5", along_drain("Stage.gain"), "the gain margin along rd, per ohm");
    Printed::holds("-1.3e-4", along_drain("Stage.bias"), "the bias margin along rd, per ohm");
    Printed::holds("0.0e-4", along_drain("Stage.power"), "the power margin along rd, per ohm");
}
