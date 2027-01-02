use std::path::Path;

use piperine::{HostValue, Project, Record, RequestOverrides, RunSink, Session, Settings};

/// Keeps the time of the first exchange the analyser saw.
struct FirstExchange(Option<f64>);

impl RunSink for FirstExchange {
    fn record(&mut self, record: &Record) {
        if self.0.is_none() && record.stream == "i2c.transaction" {
            self.0 = record.time;
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let project = Project::at(Path::new("."))?;
    let settings = Settings::from_environment()?;
    println!("pull-up  1.2 RC    first write done");
    for ohms in [1e3, 2.2e3, 4.7e3, 10e3, 22e3, 47e3, 100e3] {
        let flags = RequestOverrides { params: vec![("pull".into(), HostValue::Real(ohms))], ..RequestOverrides::default() };
        let spec = project.request(Some("read"), &flags)?;
        let mut first = FirstExchange(None);
        Session::open(&project, &spec, &settings)?.run(&mut first)?;
        let done = first.0.ok_or("the analyser saw no exchange")?;
        println!("{:5.1} k  {:5.2} us  {:6.1} us", ohms / 1e3, 1.2 * ohms * 100e-12 * 1e6, done * 1e6);
    }
    Ok(())
}
