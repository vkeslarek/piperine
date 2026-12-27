//! The printer: the IR and its plans as one Rust source text, with fixed layout rules (4-space
//! indentation, one statement per line, every item under a comment naming its IR path and
//! origin) so the text reads the same on every build.

pub mod analog;
pub mod body_names;
mod called_functions;
pub use analog::{limit, site};
pub mod contribution;
pub mod derive;
pub mod digital;
pub mod dual_call;
pub use digital::{cross, reaction};
pub mod expression;
pub mod frame;
pub mod fused;
pub mod history;
pub mod library;
pub mod lift;
pub mod noise;
pub mod observable;
pub mod output;
pub mod prepared;
pub mod record;
pub mod shape;
pub mod static_rows;
pub mod statement;
pub mod tables;
pub mod text;
pub mod trace;
pub mod types;
pub mod facts;

pub use analog::AnalogPrinter;
pub use analog::chunks::BlockChunks;
pub use body_names::BodyNames;
pub use contribution::ContributionSums;
pub use derive::DerivePrinter;
pub use digital::DigitalPrinter;
pub use expression::ExpressionPrinter;
pub use history::HistoryPrinter;
pub use library::{LibraryPrinter, PrintOptions, PrintedDesign};
pub use noise::NoisePrinter;
pub use observable::OperatingPointPrinter;
pub use output::OutputPrinter;
pub use prepared::PreparedPrinter;
pub use record::RecordPrinter;
pub use lift::RealLift;
pub use shape::ShapePrinter;
pub use statement::StatementPrinter;
pub use tables::{SectionRows, TableWriter};
pub use text::Text;
pub use trace::TracePrinter;
pub use types::TypeItems;
pub use facts::PrintFacts;
