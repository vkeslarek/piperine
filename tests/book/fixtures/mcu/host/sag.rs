use std::path::Path;

use piperine::{HostValue, Project, Record, RequestOverrides, RunSink, Session, Settings};

/// Notes whether a run wrote a record of a reset.
struct SawReset(bool);

impl RunSink for SawReset {
    fn record(&mut self, record: &Record) {
        self.0 |= record.stream == "reset";
    }
}

/// The board with the sagging supply, run once for each level it is asked about.
struct Board {
    project: Project,
    settings: Settings,
    runs: u32,
}

impl Board {
    /// Whether the chip resets when its supply sags to `volts`.
    fn resets(&mut self, volts: f64) -> Result<bool, Box<dyn std::error::Error>> {
        self.runs += 1;
        let flags = RequestOverrides { params: vec![("low".into(), HostValue::Real(volts))], ..RequestOverrides::default() };
        let spec = self.project.request(Some("sag"), &flags)?;
        let mut saw = SawReset(false);
        Session::open(&self.project, &spec, &self.settings)?.run(&mut saw)?;
        Ok(saw.0)
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut board = Board { project: Project::at(Path::new("."))?, settings: Settings::from_environment()?, runs: 0 };
    let (mut low, mut high) = (2.0, 3.0); // the first resets the chip, the second does not
    while high - low > 0.001 {
        let middle = (low + high) / 2.0;
        if board.resets(middle)? {
            low = middle;
        } else {
            high = middle;
        }
    }
    println!("the chip resets at {low:.3} V and not at {high:.3} V, found in {} runs", board.runs);
    Ok(())
}
