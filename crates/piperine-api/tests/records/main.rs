//! The records and rows of a run: `emit` records delivered as the solver produces them, traces as records, the rows of a transient made while the run goes, and a transient of a design with no analog unknown. Each former target is a module of this one.

mod digital_only;
mod extern_records;
mod files;
mod grid;
mod operating_points;
mod raw_files;
mod records;
mod streams;
mod traces;
