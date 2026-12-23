//! `BatchLines`: the text of each line a batch prints beside its tables: its header, a point that did not run, the yield of
//! a Monte Carlo run, and the candidates and end of an optimization. A value a point sets is written as a host writes it
//! (`HostValue::shown`); a margin is written as a table cell is (`RenderNumber`). No method prints.

use piperine_api::{HostValue, OptimizeStop, RenderNumber, TableCell};

/// What an optimization's line says of a candidate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CandidateState {
    /// It ran and misses no constraint; of a yield, a draw passed.
    Feasible,
    /// It ran and misses a constraint, fails a `require` or calls `fatal`; of a yield, no draw passed.
    Infeasible,
    /// A `where` refused a value of it: the code of the refusal.
    NotSimulated(String),
    /// Its run failed: the code of the failure.
    Failed(String),
}

impl CandidateState {
    /// The last words of a candidate's line.
    fn text(&self) -> String {
        match self {
            CandidateState::Feasible => "feasible".to_string(),
            CandidateState::Infeasible => "infeasible".to_string(),
            CandidateState::NotSimulated(code) => format!("not simulated: {code}"),
            CandidateState::Failed(code) => format!("failed: {code}"),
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

    /// `yield: <share> % (<passed> of <draws> draws)`, the share with one decimal, or none when it is a whole number.
    pub fn yield_line(passed: usize, draws: usize) -> String {
        let share = format!("{:.1}", 100.0 * passed as f64 / draws.max(1) as f64);
        format!(
            "yield: {} % ({passed} of {draws} draws)",
            share.strip_suffix(".0").unwrap_or(&share)
        )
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

    /// `at a bound: <path>, ..`: the varied params whose best value lies on a bound of their `where`; `None` when there is none.
    pub fn at_bounds(paths: &[String]) -> Option<String> {
        (!paths.is_empty()).then(|| format!("at a bound: {}", paths.join(", ")))
    }

    /// `stopped: <why> after <candidates> candidates`.
    pub fn stopped(stop: OptimizeStop, candidates: u32) -> String {
        let why = match stop {
            OptimizeStop::Converged => "converged",
            OptimizeStop::MaxIterations => "max_iterations",
        };
        format!("stopped: {why} after {candidates} candidates")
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
    use piperine_api::{HostValue, OptimizeStop};

    use super::{BatchLines, CandidateState};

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
            BatchLines::yield_line(863, 1000),
            "yield: 86.3 % (863 of 1000 draws)"
        );
        assert_eq!(
            BatchLines::yield_line(64, 64),
            "yield: 100 % (64 of 64 draws)"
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
        assert_eq!(
            BatchLines::candidate(
                4,
                &values[..1],
                &[],
                &CandidateState::Failed("solver".to_string())
            ),
            "candidate 4: Top.r = 2000 | failed: solver"
        );
    }

    #[test]
    fn a_search_says_why_it_stopped() {
        assert_eq!(
            BatchLines::stopped(OptimizeStop::Converged, 306),
            "stopped: converged after 306 candidates"
        );
        assert_eq!(
            BatchLines::stopped(OptimizeStop::MaxIterations, 400),
            "stopped: max_iterations after 400 candidates"
        );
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
