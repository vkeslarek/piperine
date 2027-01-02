use std::path::Path;

use piperine::{Project, RequestOverrides, Session, Settings, Unobserved};

/// The supply's project, asked for the margins of one run at a time.
struct Supply {
    project: Project,
    settings: Settings,
}

impl Supply {
    /// The margins of `run`, each under its corner and its name.
    fn margins(&self, run: &str) -> Result<Vec<(String, f64)>, Box<dyn std::error::Error>> {
        let spec = self.project.request(Some(run), &RequestOverrides::default())?;
        let mut session = Session::open(&self.project, &spec, &self.settings)?;
        session.run(&mut Unobserved)?;
        let corner = |instance: &str| instance.split_once('.').map_or(String::new(), |(_, corner)| corner.to_string());
        Ok(session.verdict().targets().iter().map(|target| (format!("{}.{}", corner(&target.instance), target.name), target.margin)).collect())
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let supply = Supply { project: Project::at(Path::new("."))?, settings: Settings::from_environment()? };
    let (ideal, chip) = (supply.margins("ideal")?, supply.margins("chip")?);
    println!("margin           ideal    chip  change");
    for ((name, before), (_, after)) in ideal.iter().zip(&chip) {
        println!("{name:<14}  {before:6.3}  {after:6.3}  {:+6.3}", after - before);
    }
    Ok(())
}
