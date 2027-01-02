//! `BatchLines`: the text of each line a batch prints beside its tables: its header, a point that did not run, the yield of
//! a Monte Carlo run, and the candidates and end of an optimization. A value a point sets is written as a host writes it
//! (`HostValue::shown`); a margin is written as a table cell is (`RenderNumber`). No method prints.

use piperine_api::{HostValue, OptimizeReport, OptimizeStop, RenderNumber, TableCell};

/// What an optimization's line says of a candidate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CandidateState {
    /// It ran and misses no constraint; of a yield, a draw passed.
    Feasible,
    /// It ran and misses a constraint, fails a `require` or calls `fatal`; of a yield, no draw passed.
    Infeasible,
    /// A `where` refused a value of it: the code of the refusal.
    NotSimulated(String),
    /// Its run failed: why, on one line of the error the run alone writes ([`CandidateState::failed`]).
    Failed(String),
}

impl CandidateState {
    /// The state of a candidate whose run failed with the error `text` of the code `code`, on one line. With a code it is the
    /// first line of the text, which the code leads when the line does not hold it. With none it is `cause`, the innermost
    /// error under the failure (`Failure::root_cause`), its lines joined; a failure with no cause is its first line.
    pub fn failed(code: Option<&str>, text: &str, cause: Option<&str>) -> CandidateState {
        let first = text.lines().next().unwrap_or_default();
        CandidateState::Failed(match (code, cause) {
            (Some(code), _) if !first.contains(code) => format!("{code}: {first}"),
            (None, Some(cause)) => cause.lines().map(str::trim).collect::<Vec<_>>().join(" "),
            _ => first.to_string(),
        })
    }

    /// The last words of a candidate's line.
    fn text(&self) -> String {
        match self {
            CandidateState::Feasible => "feasible".to_string(),
            CandidateState::Infeasible => "infeasible".to_string(),
            CandidateState::NotSimulated(code) => format!("not simulated: {code}"),
            CandidateState::Failed(why) => format!("failed: {why}"),
        }
    }
}

/// The lines of a batch.
pub struct BatchLines;

impl BatchLines {
    /// `run <name>: <analysis>, top <Top>, <what>, <jobs> at once`; `what` says how many points or draws the batch has.
    pub fn header(run: &str, analysis: &str, top: &str, what: &str, jobs: usize) -> String {
        format!("run {run}: {analysis}, top {top}, {what}, {jobs} at once")
    }

    /// The header of an optimization over `params` params, which says no number of points: the search decides it.
    pub fn search_header(run: &str, analysis: &str, top: &str, params: usize) -> String {
        let plural = if params == 1 { "param" } else { "params" };
        format!("run {run}: {analysis}, top {top}, optimize {params} {plural}")
    }

    /// The line of a point that has no rows: `point <index> (<path> = <value>, ..): <why>`.
    pub fn failed_point(index: u32, values: &[(String, HostValue)], why: &str) -> String {
        format!("point {index} ({}): {why}", BatchLines::assignments(values))
    }

    /// The line over the records of a point: `point <index> (<path> = <value>, ..):`.
    pub fn point_header(index: u32, values: &[(String, HostValue)]) -> String {
        format!("point {index} ({}):", BatchLines::assignments(values))
    }

    /// The line over the report of one point of a swept Monte Carlo run.
    pub fn swept_point(values: &[(String, HostValue)]) -> String {
        format!("at {}:", BatchLines::assignments(values))
    }

    /// `yield: <share> % (<passed> of <draws> draws)`, the share with one decimal, or none when it is a whole number; the draws
    /// that reached no check are counted after them.
    pub fn yield_line(passed: usize, draws: usize, with_no_check: usize) -> String {
        let share = format!("{:.1}", 100.0 * passed as f64 / draws.max(1) as f64);
        format!(
            "yield: {} % ({passed} of {draws} draws{})",
            share.strip_suffix(".0").unwrap_or(&share),
            BatchLines::unreached(with_no_check)
        )
    }

    /// `; no check was reached in <count> of them`, after a count of draws; nothing when every one reached one.
    pub fn unreached(count: usize) -> String {
        match count {
            0 => String::new(),
            count => format!("; no check was reached in {count} of them"),
        }
    }

    /// What the `best:` line of a yield search says of the draws of its candidate that reached no check; nothing when every
    /// draw reached one.
    pub fn unreached_of_best(count: usize) -> String {
        match count {
            0 => String::new(),
            count => format!("; no check was reached in {count} of its draws"),
        }
    }

    /// `candidate <index>: <values> | <margins> | <state>`; a candidate that did not run has no margins.
    pub fn candidate(
        index: u32,
        values: &[(String, HostValue)],
        margins: &[(String, f64)],
        state: &CandidateState,
    ) -> String {
        let mut line = format!("candidate {index}: {}", BatchLines::assignments(values));
        if !margins.is_empty() {
            line.push_str(" | ");
            line.push_str(&BatchLines::margins(margins));
        }
        line.push_str(" | ");
        line.push_str(&state.text());
        line
    }

    /// `best: <values> | <margins>`.
    pub fn best(values: &[(String, f64)], margins: &[(String, f64)]) -> String {
        let values: Vec<(String, HostValue)> = values
            .iter()
            .map(|(path, value)| (path.clone(), HostValue::Real(*value)))
            .collect();
        format!(
            "best: {} | {}",
            BatchLines::assignments(&values),
            BatchLines::margins(margins)
        )
    }

    /// `targets: <name> = <margin>, ..`: the last margins of a judged run, written as an optimization writes margins.
    pub fn targets(margins: &[(String, f64)]) -> String {
        format!("targets: {}", BatchLines::margins(margins))
    }

    /// `at a bound: <path>, ..`: the varied params whose best value lies on a bound of their `where`; `None` when there is none.
    pub fn at_bounds(paths: &[String]) -> Option<String> {
        (!paths.is_empty()).then(|| format!("at a bound: {}", paths.join(", ")))
    }

    /// `stopped: <why> after <searched>`. A search its iterations ended names them beside the candidates, which are more.
    pub fn stopped(report: &OptimizeReport) -> String {
        let why = match report.stopped {
            OptimizeStop::Interrupted => {
                let tried = report.candidates + report.not_simulated;
                let finished = format!("{tried} candidate{} finished", if tried == 1 { "" } else { "s" });
                return if report.best.is_empty() {
                    format!("search interrupted: no feasible candidate among the {finished}")
                } else {
                    format!("best of the {finished}, search interrupted")
                };
            }
            OptimizeStop::Converged => "converged".to_string(),
            // only a gradient search ends flat on one candidate
            OptimizeStop::Flat if report.candidates == 1 => "flat (the objective has no slope at the start)".to_string(),
            OptimizeStop::Flat => "flat (no feasible candidate changed the objective)".to_string(),
            OptimizeStop::MaxIterations => {
                let plural = if report.iterations == 1 { "" } else { "s" };
                format!("max_iterations ({} iteration{plural})", report.iterations)
            }
        };
        format!("stopped: {why} after {}", BatchLines::searched(report))
    }

    /// `<tried> candidates[, <failed> failed][, <refused> not simulated]`: every candidate the search tried, which is each line
    /// it printed, then those among them that have no run.
    pub fn searched(report: &OptimizeReport) -> String {
        let tried = report.candidates + report.not_simulated;
        let plural = if tried == 1 { "" } else { "s" };
        let mut text = format!("{tried} candidate{plural}");
        for (count, what) in [(report.failed, "failed"), (report.not_simulated, "not simulated")] {
            if count > 0 {
                text.push_str(&format!(", {count} {what}"));
            }
        }
        text
    }

    /// The text of a table with each line of `held` put where the rows of its point would be: after as many data rows as its
    /// number says, the header line not counted. The lines of `held` are in the order of the points.
    pub fn placed(table: &str, held: &[(usize, String)]) -> String {
        let rows: Vec<&str> = table.lines().collect();
        let mut held = held.iter().peekable();
        let mut text = String::new();
        for (line, row) in rows.iter().enumerate() {
            // `line` is the header (0) or the data row `line - 1`
            while let Some((_, note)) = held.next_if(|(after, _)| line > 0 && *after < line) {
                text.push_str(note);
                text.push('\n');
            }
            text.push_str(row);
            text.push('\n');
        }
        for (_, note) in held {
            text.push_str(note);
            text.push('\n');
        }
        text
    }

    /// `<path> = <value>, ..`.
    fn assignments(values: &[(String, HostValue)]) -> String {
        let each: Vec<String> = values
            .iter()
            .map(|(path, value)| format!("{path} = {}", value.shown()))
            .collect();
        each.join(", ")
    }

    /// `<name> = <margin>, ..`.
    fn margins(margins: &[(String, f64)]) -> String {
        let each: Vec<String> = margins
            .iter()
            .map(|(name, margin)| {
                format!("{name} = {}", RenderNumber::text(&TableCell::Real(*margin)))
            })
            .collect();
        each.join(", ")
    }
}

#[cfg(test)]
mod tests {
    use piperine_api::{HostValue, OptimizeReport, OptimizeStop};

    use super::{BatchLines, CandidateState};

    /// The end of a search.
    struct Ended;

    impl Ended {
        /// The report of a search that ended by `stopped` after 8 iterations, with the counts `candidates`, `failed` and
        /// `not_simulated`.
        fn report(stopped: OptimizeStop, [candidates, failed, not_simulated]: [u32; 3]) -> OptimizeReport {
            OptimizeReport { best: Vec::new(), margins: Vec::new(), at_bounds: Vec::new(), candidates, failed, not_simulated, iterations: 8, stopped, draws_with_no_check: 0, not_varied: Vec::new() }
        }
    }

    #[test]
    fn a_header_says_the_run_the_points_and_how_many_go_at_once() {
        assert_eq!(
            BatchLines::header("family", "ac", "Rc", "3 points", 4),
            "run family: ac, top Rc, 3 points, 4 at once"
        );
        assert_eq!(
            BatchLines::search_header("size_rc", "transient", "SizeRc", 2),
            "run size_rc: transient, top SizeRc, optimize 2 params"
        );
    }

    #[test]
    fn a_failed_point_says_its_values_and_why() {
        let values = [("Top.r1.r".to_string(), HostValue::Real(4000.0))];
        assert_eq!(
            BatchLines::failed_point(2, &values, "E0802: r must be positive"),
            "point 2 (Top.r1.r = 4000): E0802: r must be positive"
        );
        assert_eq!(BatchLines::point_header(2, &values), "point 2 (Top.r1.r = 4000):");
    }

    #[test]
    fn a_yield_is_a_percentage_of_the_draws() {
        assert_eq!(
            BatchLines::yield_line(863, 1000, 0),
            "yield: 86.3 % (863 of 1000 draws)"
        );
        assert_eq!(
            BatchLines::yield_line(64, 64, 0),
            "yield: 100 % (64 of 64 draws)"
        );
        assert_eq!(
            BatchLines::yield_line(3, 8, 5),
            "yield: 37.5 % (3 of 8 draws; no check was reached in 5 of them)"
        );
    }

    #[test]
    fn a_candidate_says_its_values_margins_and_state() {
        let values = [
            ("Top.r".to_string(), HostValue::Real(2000.0)),
            ("Top.c".to_string(), HostValue::Real(2e-10)),
        ];
        let margins = [
            ("bw_margin".to_string(), -0.95),
            ("area_margin".to_string(), 0.8),
        ];
        assert_eq!(
            BatchLines::candidate(0, &values, &margins, &CandidateState::Feasible),
            "candidate 0: Top.r = 2000, Top.c = 2e-10 | bw_margin = -9.500000e-1, area_margin = 8.000000e-1 | feasible"
        );
        let refused = CandidateState::NotSimulated("E0802".to_string());
        assert_eq!(
            BatchLines::candidate(3, &values[..1], &[], &refused),
            "candidate 3: Top.r = 2000 | not simulated: E0802"
        );
        // with a code, the first line of the error alone
        let newton = CandidateState::failed(Some("E0505"), "the op analysis failed: Newton: E0505: no convergence\nCaused by: more", Some("more"));
        assert_eq!(
            BatchLines::candidate(4, &values[..1], &[], &newton),
            "candidate 4: Top.r = 2000 | failed: the op analysis failed: Newton: E0505: no convergence"
        );
        // a code the line does not hold leads it, and a failure with no code is its innermost cause
        assert_eq!(
            CandidateState::failed(Some("E0317"), "elaborate failed with 1 diagnostic(s)", None),
            CandidateState::Failed("E0317: elaborate failed with 1 diagnostic(s)".to_string())
        );
        assert_eq!(
            CandidateState::failed(None, "the transient analysis failed: Transient: at t = 9e-7 s\nCaused by: Transient: exceeded the 150 step budget", Some("Transient: exceeded the 150 step budget")),
            CandidateState::Failed("Transient: exceeded the 150 step budget".to_string())
        );
        assert_eq!(
            CandidateState::failed(None, "outer\nCaused by: middle\nCaused by: inner\n  and its second line", Some("inner\n  and its second line")),
            CandidateState::Failed("inner and its second line".to_string())
        );
        assert_eq!(CandidateState::failed(None, "the margin of `room` is NaN", None), CandidateState::Failed("the margin of `room` is NaN".to_string()));
    }

    #[test]
    fn a_search_says_why_it_stopped() {
        assert_eq!(
            BatchLines::stopped(&Ended::report(OptimizeStop::Converged, [306, 0, 0])),
            "stopped: converged after 306 candidates"
        );
        assert_eq!(
            BatchLines::stopped(&Ended::report(OptimizeStop::MaxIterations, [400, 0, 0])),
            "stopped: max_iterations (8 iterations) after 400 candidates"
        );
        assert_eq!(
            BatchLines::stopped(&Ended::report(OptimizeStop::Flat, [110, 0, 0])),
            "stopped: flat (no feasible candidate changed the objective) after 110 candidates"
        );
        // every candidate tried is counted, then those with no run
        assert_eq!(
            BatchLines::stopped(&Ended::report(OptimizeStop::MaxIterations, [15, 3, 2])),
            "stopped: max_iterations (8 iterations) after 17 candidates, 3 failed, 2 not simulated"
        );
        assert_eq!(BatchLines::searched(&Ended::report(OptimizeStop::Converged, [1, 0, 0])), "1 candidate");
    }

    #[test]
    fn a_param_on_its_bound_is_named_and_none_prints_nothing() {
        assert_eq!(BatchLines::at_bounds(&["Top.r".to_string(), "Top.c".to_string()]).as_deref(), Some("at a bound: Top.r, Top.c"));
        assert_eq!(BatchLines::at_bounds(&[]), None);
    }

    #[test]
    fn a_held_line_stands_where_the_rows_of_its_point_would() {
        // points 0 and 2 have two rows each; point 1 has none, and so does point 3, the last
        let held = [(2, "point 1".to_string()), (4, "point 3".to_string())];
        assert_eq!(
            BatchLines::placed("h\na\nb\nc\nd\n", &held),
            "h\na\nb\npoint 1\nc\nd\npoint 3\n"
        );
        // the first point has none
        assert_eq!(
            BatchLines::placed("h\na\n", &[(0, "point 0".to_string())]),
            "h\npoint 0\na\n"
        );
    }
}
