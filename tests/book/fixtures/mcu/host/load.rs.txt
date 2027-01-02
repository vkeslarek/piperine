use std::path::Path;

use piperine::{HostValue, Project, RequestOverrides, Session, Settings, Unobserved};

/// The board of the blink, run once for each load it is asked about.
struct Blink {
    project: Project,
    settings: Settings,
    runs: u32,
}

impl Blink {
    /// Whether the pin drives a load of `ohms` with every check passed.
    fn survives(&mut self, ohms: f64) -> Result<bool, Box<dyn std::error::Error>> {
        self.runs += 1;
        let flags = RequestOverrides { params: vec![("load.r".into(), HostValue::Real(ohms))], ..RequestOverrides::default() };
        let spec = self.project.request(Some("blink"), &flags)?;
        let mut session = Session::open(&self.project, &spec, &self.settings)?;
        session.run(&mut Unobserved)?;
        Ok(session.verdict().passed())
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut blink = Blink { project: Project::at(Path::new("."))?, settings: Settings::from_environment()?, runs: 0 };
    let (mut low, mut high) = (100.0, 1000.0); // the first fails, the second passes
    while high - low > 1.0 {
        let middle = (low + high) / 2.0;
        if blink.survives(middle)? {
            high = middle;
        } else {
            low = middle;
        }
    }
    println!("the pin drives {high:.1} ohms and not {low:.1}, found in {} runs", blink.runs);
    Ok(())
}
