//! A loaded prototype against the plan's shape, table by table (design "Tech Decisions": the source describes
//! itself, and a printing defect is an error at load, not a wrong matrix). Both shapes are read through
//! `ShapeView` and the eleven tables of the specification are compared row by row, names, origins, layouts and
//! initial bytes included.

use piperine_abi::raw::{RawShape, ShapeLayout};
use piperine_abi::shape::specification::ShapeTables;
use piperine_abi::shape::view::ShapeView;

/// Compares two shapes.
#[derive(Debug)]
pub struct ShapeCheck;

impl ShapeCheck {
    /// `None` when `loaded` equals `plan` table by table; otherwise the first entry that differs, with what each
    /// side holds. A shape the view cannot read is a difference too.
    pub fn first_difference(plan: &RawShape<'_>, loaded: &RawShape<'_>) -> Option<String> {
        let plan = match ShapeView::of(plan) {
            Ok(view) => view,
            Err(unreadable) => return Some(format!("{unreadable}: the plan's shape is unreadable")),
        };
        let loaded = match ShapeView::of(loaded) {
            Ok(view) => view,
            Err(unreadable) => return Some(format!("{unreadable}: the library's shape is unreadable")),
        };
        Self::first_table_difference(plan.tables(), loaded.tables())
    }

    /// The first row, of the eleven tables in order, where the two differ; a table of another length is named first.
    pub fn first_table_difference(plan: &ShapeTables<'_>, loaded: &ShapeTables<'_>) -> Option<String> {
        for ((table, expected), (_, found)) in Self::rows(plan).iter().zip(&Self::rows(loaded)) {
            if expected.len() != found.len() {
                return Some(format!("{table} count: the plan has {}, the library {}", expected.len(), found.len()));
            }
            for (i, (want, got)) in expected.iter().zip(found).enumerate() {
                if want != got {
                    return Some(format!("{table} {i}: the plan has {want}, the library {got}"));
                }
            }
        }
        None
    }

    /// Each table as one rendered line per row.
    fn rows(tables: &ShapeTables<'_>) -> Vec<(&'static str, Vec<String>)> {
        vec![
            ("continuous_pins", Self::render(&tables.continuous_pins)),
            ("discrete_pins", Self::discrete_pins(tables)),
            ("event_pins", Self::render(&tables.event_pins)),
            ("terms", Self::render(&tables.terms)),
            ("limits", Self::render(&tables.limits)),
            ("small_signal_sources", Self::render(&tables.small_signal_sources)),
            ("crossings", Self::render(&tables.crossings)),
            ("operating_point_variables", Self::operating_point_variables(tables)),
            ("traces", Self::traces(tables)),
            ("functions", Self::render(&tables.functions)),
            ("reactions", Self::render(&tables.reactions)),
        ]
    }

    /// The discrete pins, each with its layout rendered by value.
    fn discrete_pins(tables: &ShapeTables<'_>) -> Vec<String> {
        tables
            .discrete_pins
            .iter()
            .map(|pin| {
                format!(
                    "{:?} @ {:?} unit {:?} layout {} {:?} flags {} init {:?} count {:?}",
                    pin.name, pin.origin, pin.unit, Self::layout(pin.layout), pin.linkage, pin.flags, pin.initial_value, pin.element_count
                )
            })
            .collect()
    }

    /// The operating-point variables, each with its layout rendered by value.
    fn operating_point_variables(tables: &ShapeTables<'_>) -> Vec<String> {
        tables.operating_point_variables.iter().map(|v| format!("{:?} @ {:?} layout {}", v.name, v.origin, Self::layout(v.layout))).collect()
    }

    /// The traces, each with its layout rendered by value.
    fn traces(tables: &ShapeTables<'_>) -> Vec<String> {
        tables.traces.iter().map(|t| format!("{:?} @ {:?} layout {}", t.name, t.origin, Self::layout(t.layout))).collect()
    }

    /// A layout's size, alignment and fields as text.
    fn layout(layout: &ShapeLayout<'_>) -> String {
        let fields: Vec<String> = (0..layout.fields.len())
            .map(|i| match layout.fields.get(i) {
                Some(f) => format!("`{}` leaf {} at {} x{}", f.name.as_str(), f.leaf, f.offset, f.count),
                None => "<unreadable>".to_string(),
            })
            .collect();
        format!("{}/{} {fields:?}", layout.size, layout.align)
    }

    /// The rows of one table, each rendered.
    fn render<T: std::fmt::Debug>(rows: &[T]) -> Vec<String> {
        rows.iter().map(|row| format!("{row:?}")).collect()
    }
}

#[cfg(test)]
mod tests {
    use piperine_abi::layout::{BIT, F64};
    use piperine_abi::shape::index::EventPinIndex;
    use piperine_abi::shape::specification::{
        ContinuousPinSpecification, CrossingSpecification, DiscretePinSpecification, EventPinSpecification, FunctionSpecification, LimitSpecification,
        Linkage, OperatingPointVariableSpecification, ReactionSpecification, ShapeTables, SmallSignalSourceKind, SmallSignalSourceSpecification,
        TermEnd, TermOperator, TermSpecification, TraceSpecification,
    };

    use super::ShapeCheck;

    /// Shapes with a row in each of the eleven tables.
    struct FullTables;

    impl FullTables {
        /// One row in each table.
        fn tables() -> ShapeTables<'static> {
            ShapeTables {
                continuous_pins: vec![ContinuousPinSpecification::new("p", Linkage::port(0))],
                discrete_pins: vec![DiscretePinSpecification::new("d", &BIT, Linkage::private())],
                event_pins: vec![EventPinSpecification::new("e", Linkage::private())],
                terms: vec![TermSpecification::new("t", TermOperator::Direct, TermEnd::Ground, TermEnd::Ground)],
                limits: vec![LimitSpecification::new("l")],
                small_signal_sources: vec![SmallSignalSourceSpecification::new("s", SmallSignalSourceKind::Stimulus)],
                crossings: vec![CrossingSpecification::new("c", EventPinIndex::at(0))],
                operating_point_variables: vec![OperatingPointVariableSpecification::new("o", &F64)],
                traces: vec![TraceSpecification::new("r", &F64)],
                functions: vec![FunctionSpecification::new("f")],
                reactions: vec![ReactionSpecification::new("a")],
            }
        }

        /// The tables with the origin of the first row of table number `table` changed.
        fn planted(table: usize) -> ShapeTables<'static> {
            let mut tables = Self::tables();
            match table {
                0 => tables.continuous_pins[0].origin = "x:1:1",
                1 => tables.discrete_pins[0].origin = "x:1:1",
                2 => tables.event_pins[0].origin = "x:1:1",
                3 => tables.terms[0].origin = "x:1:1",
                4 => tables.limits[0].origin = "x:1:1",
                5 => tables.small_signal_sources[0].origin = "x:1:1",
                6 => tables.crossings[0].origin = "x:1:1",
                7 => tables.operating_point_variables[0].origin = "x:1:1",
                8 => tables.traces[0].origin = "x:1:1",
                9 => tables.functions[0].origin = "x:1:1",
                _ => tables.reactions[0].origin = "x:1:1",
            }
            tables
        }
    }

    #[test]
    fn a_planted_difference_in_each_of_the_eleven_tables_is_refused_naming_the_entry() {
        let names = [
            "continuous_pins", "discrete_pins", "event_pins", "terms", "limits", "small_signal_sources", "crossings", "operating_point_variables",
            "traces", "functions", "reactions",
        ];
        assert_eq!(ShapeCheck::first_table_difference(&FullTables::tables(), &FullTables::tables()), None);
        for (table, name) in names.iter().enumerate() {
            let found = ShapeCheck::first_table_difference(&FullTables::tables(), &FullTables::planted(table)).expect("a planted difference is found");
            assert!(found.starts_with(&format!("{name} 0:")) && found.contains("x:1:1"), "{found}");
        }
    }

    #[test]
    fn a_table_of_another_length_is_named() {
        let mut longer = FullTables::tables();
        longer.traces.push(TraceSpecification::new("r2", &F64));
        let found = ShapeCheck::first_table_difference(&FullTables::tables(), &longer).expect("a row is extra");
        assert!(found.starts_with("traces count: the plan has 1, the library 2"), "{found}");
    }
}
