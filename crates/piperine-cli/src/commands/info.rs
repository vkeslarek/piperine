//! `InfoCommand`: `piperine info [<run>]`. Elaborates the run's top, prints its name,
//! then the tables `params`, `ports`, `streams`, `aliases`, `opvars`, `items` and `sites`; nothing is built or simulated.
//! A design that does not elaborate gets the diagnostics `piperine check` prints, exit 1.

use std::io::{self, Write};
use std::path::{Path, PathBuf};

use piperine_api::{Resolution, TableCell, Failure, Metadata, ParamStructure, RequestOverrides, Project, Session, Table};
use piperine_transpile::Settings;

use crate::cli::Out;
use crate::commands::run::CommandRunStop;
use crate::commands::Locate;
use crate::exit::CliExit;
use crate::render::diagnostic::DiagnosticReport;
use crate::render::table::TextTable;

/// `piperine info`: the project and the run to describe (or a lone `.msl` file).
pub struct InfoCommand {
    /// Package directory, or discover one upward from the current directory.
    pub project: Option<PathBuf>,
    /// What `--locked` and `--offline` allow of the resolution.
    pub resolution: Resolution,
    /// Run name or source file, when supplied.
    pub target: Option<String>,
}

impl InfoCommand {
    /// Exit 0 with the header and the seven tables, 1 for a design that does not elaborate, 2
    /// for a run that cannot be chosen.
    pub fn execute(&self, out: &Out, err: &mut dyn Write) -> CliExit {
        match self.attempt(out) {
            Ok(()) => CliExit::Done,
            Err(CommandRunStop::Failed(failure)) => {
                let _ = DiagnosticReport::write(&failure, err);
                CliExit::Failed
            }
            Err(CommandRunStop::Usage(failure)) => {
                let _ = DiagnosticReport::write(&failure, err);
                CliExit::Usage
            }
            Err(CommandRunStop::Closed(error)) => {
                let _ = writeln!(err, "error: cannot write to standard output: {error}");
                CliExit::Failed
            }
        }
    }

    /// Describes the selected design and writes its metadata tables or returns the failure.
    fn attempt(&self, out: &Out) -> Result<(), CommandRunStop> {
        let lone = self.target.as_deref().map(Path::new).filter(|p| p.extension().is_some_and(|e| e == "msl"));
        let project = match lone {
            Some(file) => Project::file_with(file, self.resolution)?,
            None => Locate::package(self.project.as_deref(), self.resolution)?,
        };
        // a lone file has no run table: an operating point names the top as the run would
        let overrides = if lone.is_some() { RequestOverrides { analysis: Some("op".into()), ..RequestOverrides::default() } } else { RequestOverrides::default() };
        // with no run named, the first run of the manifest: the runs of a package share a design
        let first = project.runs().first().map(|run| run.name.clone());
        let name = if lone.is_some() { None } else { self.target.clone().or(first) };
        let spec = project.request(name.as_deref(), &overrides)?;
        let (top, metadata) = Session::describe(&project, &spec, &|| Settings::from_environment().map_err(|error| Failure::Backend(error.to_string())))?;
        let mut out = out.borrow_mut();
        writeln!(out, "info {}: top {top}", spec.name)?;
        Self::write_tables(&metadata, &mut *out)?;
        out.flush()?;
        Ok(())
    }

    /// The widest cell a column of `info` is padded to: a `where` of thousands of characters sets no width.
    const WIDEST_CELL: usize = 60;

    /// The seven tables of `metadata`, each after an empty line and its title.
    pub(crate) fn write_tables(metadata: &Metadata, out: &mut dyn Write) -> io::Result<()> {
        for (title, table) in [("params", Self::params(metadata)), ("ports", Self::ports(metadata)), ("streams", Self::streams(metadata)), ("aliases", Self::aliases(metadata)), ("opvars", Self::operating_point_variables(metadata)), ("items", Self::items(metadata)), ("sites", Self::sites(metadata))] {
            writeln!(out)?;
            writeln!(out, "{title}")?;
            TextTable::write_within(&table, Self::WIDEST_CELL, out)?;
        }
        Ok(())
    }

    /// Makes a text cell, using a dash for an empty value.
    fn text(value: &str) -> TableCell {
        TableCell::Text(if value.is_empty() { "-".to_string() } else { value.to_string() })
    }

    /// Builds the parameter table, including values, constraints, structural status and whether each has a gradient.
    fn params(metadata: &Metadata) -> Table {
        let columns = ["path", "type", "value", "where", "origin", "structural", "gradient"].map(String::from).to_vec();
        let rows = metadata
            .params
            .iter()
            .map(|p| vec![TableCell::Text(p.path.clone()), TableCell::Text(p.value_type.clone()), p.value.clone(), Self::text(p.check.as_deref().unwrap_or("")), TableCell::Text(p.origin.to_string()), TableCell::Bool(p.structure == ParamStructure::Whole), TableCell::Text(p.gradient.to_string())])
            .collect();
        Table::new(columns, rows)
    }

    /// Builds the table of port names, directions and types.
    fn ports(metadata: &Metadata) -> Table {
        let columns = ["name", "direction", "type"].map(String::from).to_vec();
        let rows = metadata.ports.iter().map(|p| vec![TableCell::Text(p.name.clone()), TableCell::Text(p.direction.into()), TableCell::Text(p.value_type.clone())]).collect();
        Table::new(columns, rows)
    }

    /// The fields of a stream or of a site, each `name: type`.
    fn fields(fields: &[(String, String)]) -> TableCell {
        Self::text(&fields.iter().map(|(name, ty)| format!("{name}: {ty}")).collect::<Vec<_>>().join(", "))
    }

    /// Builds the table of the `pub` items: each with its path, what it is and its type.
    fn items(metadata: &Metadata) -> Table {
        let columns = ["item", "kind", "type"].map(String::from).to_vec();
        let rows = metadata.items.iter().map(|item| vec![TableCell::Text(item.path.clone()), TableCell::Text(item.kind.into()), Self::text(item.value_type.as_deref().unwrap_or(""))]).collect();
        Table::new(columns, rows)
    }

    /// Builds the table of the `emit` sites: each with the stream it writes and the fields it gives.
    fn sites(metadata: &Metadata) -> Table {
        let columns = ["site", "fields"].map(String::from).to_vec();
        let rows = metadata.sites.iter().map(|site| vec![TableCell::Text(site.stream.clone()), Self::fields(&site.fields)]).collect();
        Table::new(columns, rows)
    }

    /// Builds the table of record stream paths and their fields.
    fn streams(metadata: &Metadata) -> Table {
        let columns = ["stream", "fields"].map(String::from).to_vec();
        let rows = metadata
            .streams
            .iter()
            .map(|s| vec![TableCell::Text(s.path.clone()), Self::fields(&s.fields)])
            .collect();
        Table::new(columns, rows)
    }

    /// Builds the table of operating-point variables: the path a `print` names each by, and its type.
    fn operating_point_variables(metadata: &Metadata) -> Table {
        let columns = ["path", "type"].map(String::from).to_vec();
        let rows = metadata.operating_point_variables.iter().map(|v| vec![TableCell::Text(v.path.clone()), TableCell::Text(v.value_type.clone())]).collect();
        Table::new(columns, rows)
    }

    /// Builds the table of aliases: each with its target, its bindings as written and the instances placed through it.
    fn aliases(metadata: &Metadata) -> Table {
        let columns = ["alias", "target", "bindings", "instances"].map(String::from).to_vec();
        let rows = metadata
            .aliases
            .iter()
            .map(|a| {
                let bindings: Vec<String> = a.bindings.iter().map(|(name, value)| format!("{name}: {value}")).collect();
                vec![TableCell::Text(a.path.clone()), TableCell::Text(a.target.clone()), Self::text(&bindings.join(", ")), Self::text(&a.instances.join(", "))]
            })
            .collect();
        Table::new(columns, rows)
    }
}
