//! What a process that walks a part of a matrix tells of each case, as lines of its output: the program `walk_matrix`
//! writes them and `matrix_walk` reads them back, also from a process that ended in the middle of a case.

/// What the walk of one case came to.
#[derive(Clone, Debug, PartialEq)]
pub struct CaseReport {
    /// The case.
    pub case: String,
    /// The cells of the matrix the case holds; 0 when it failed.
    pub cells: usize,
    /// The comparisons made in them; 0 when it failed.
    pub comparisons: usize,
    /// The time the case took [s].
    pub seconds: f64,
    /// The most memory the process had held when the case ended [KiB].
    pub peak_kibibytes: u64,
    /// Why the case failed, none when it passed.
    pub failure: Option<String>,
}

impl CaseReport {
    /// The word of the line that says a case begins.
    const STARTED: &'static str = "started";
    /// The word of the line of a case that passed.
    const PASSED: &'static str = "passed";
    /// The word of the line of a case that failed.
    const FAILED: &'static str = "failed";
    /// What each line of a failure's text begins with.
    const TEXT: &'static str = "| ";

    /// The line that says `case` begins.
    pub fn started(case: &str) -> String {
        format!("{} {case}", Self::STARTED)
    }

    /// Whether `line` is the one that says a case begins.
    pub(super) fn is_start(line: &str) -> bool {
        line.strip_prefix(Self::STARTED).is_some_and(|rest| rest.starts_with(' '))
    }

    /// The lines of this report.
    pub fn lines(&self) -> String {
        let word = if self.failure.is_some() { Self::FAILED } else { Self::PASSED };
        let mut lines = format!("{word} {} cells={} comparisons={} seconds={:.1} peak_kibibytes={}", self.case, self.cells, self.comparisons, self.seconds, self.peak_kibibytes);
        for line in self.failure.iter().flat_map(|failure| failure.lines()) {
            lines.push_str(&format!("\n{}{line}", Self::TEXT));
        }
        lines
    }

    /// The reports `output` holds, in order, and the case that had begun and did not end, when there is one.
    pub fn read(output: &str) -> (Vec<CaseReport>, Option<String>) {
        let mut reports: Vec<CaseReport> = Vec::new();
        let mut open = None;
        for line in output.lines() {
            if let Some(text) = line.strip_prefix(Self::TEXT) {
                Self::append(&mut reports, text);
            } else if let Some(report) = Self::ended(line) {
                open = None;
                reports.push(report);
            } else if let Some(case) = line.strip_prefix(Self::STARTED).and_then(|rest| rest.strip_prefix(' ')) {
                open = Some(case.to_string());
            }
        }
        (reports, open)
    }

    /// Adds a line of text to the failure of the last report.
    fn append(reports: &mut [CaseReport], text: &str) {
        if let Some(failure) = reports.last_mut().and_then(|report| report.failure.as_mut()) {
            if !failure.is_empty() {
                failure.push('\n');
            }
            failure.push_str(text);
        }
    }

    /// The report whose first line is `line`; none for any other line.
    fn ended(line: &str) -> Option<CaseReport> {
        let words: Vec<&str> = line.split(' ').collect();
        let [word, case, cells, comparisons, seconds, peak] = words.as_slice() else { return None };
        let failure = match *word {
            Self::PASSED => None,
            Self::FAILED => Some(String::new()),
            _ => return None,
        };
        Some(CaseReport {
            case: case.to_string(),
            cells: cells.strip_prefix("cells=")?.parse().ok()?,
            comparisons: comparisons.strip_prefix("comparisons=")?.parse().ok()?,
            seconds: seconds.strip_prefix("seconds=")?.parse().ok()?,
            peak_kibibytes: peak.strip_prefix("peak_kibibytes=")?.parse().ok()?,
            failure,
        })
    }
}
