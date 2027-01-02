//! One compiled design for each structure the points of a batch ask, built once on the thread that asks first.

use std::collections::BTreeMap;
use std::sync::Arc;

use super::BatchOptions;
use super::point::{BatchPoint, StructuralValues};
use crate::cancel::CancelToken;
use crate::compiled_design::CompiledDesign;
use crate::failure::Failure;
use crate::request::RunSpec;

/// The designs of a batch. Each stays loaded until the batch ends.
pub(crate) struct DesignCache {
    /// The design the batch was given.
    base: CompiledDesign,
    /// By the structural values that ask it (`StructuralValues::key`): the base, a design built for them, or why none was.
    known: BTreeMap<Vec<(String, String)>, Result<CompiledDesign, Arc<Failure>>>,
    /// The token of the batch.
    cancel: Option<CancelToken>,
}

impl DesignCache {
    /// The cache of a batch run by `options`, that knows `base` alone.
    pub(crate) fn new(base: &CompiledDesign, options: &BatchOptions) -> DesignCache {
        DesignCache { base: base.clone(), known: BTreeMap::new(), cancel: options.cancel.clone() }
    }

    /// The design of `point`: the base when the point sets no structural param to another value, else the one built for those
    /// values, built now when it is the first point to have them. A build that failed is not tried again: it is the
    /// `Failure::Structure` of every point with those values, or their `E0802` when a `where` of the design refused them.
    /// `Failure::Cancelled` when the batch was cancelled by the end of the build, however it ended: an interrupt of the terminal
    /// reaches the compiler too, which dies of it, and that says nothing of the design.
    pub(crate) fn design(&mut self, spec: &RunSpec, point: &BatchPoint) -> Result<CompiledDesign, Failure> {
        let structural = StructuralValues::of(self.base.ir(), &point.values)?;
        if structural.is_empty() {
            return Ok(self.base.clone());
        }
        let key = structural.key();
        let known = match self.known.get(&key) {
            Some(known) => known.clone(),
            None => {
                let made = self.make(spec, &structural)?;
                if [&self.cancel, &spec.options.cancel].into_iter().flatten().any(CancelToken::is_cancelled) {
                    return Err(Failure::Cancelled);
                }
                self.known.insert(key.clone(), made.clone());
                made
            }
        };
        known.map_err(|cause| {
            let values = DesignCache::shown(&key);
            cause.where_refusal(&values).unwrap_or(Failure::Structure { values, cause })
        })
    }

    /// The design of `structural`, which no point asked before, or why it does not build. A request the values make malformed is
    /// the outer failure, which is the point's own.
    fn make(&self, spec: &RunSpec, structural: &StructuralValues) -> Result<Result<CompiledDesign, Arc<Failure>>, Failure> {
        if structural.held_by(&self.base) {
            return Ok(Ok(self.base.clone()));
        }
        let request = structural.request(self.base.ir(), spec)?;
        Ok(self.base.variant(&request).map_err(Arc::new))
    }

    /// The values of `key` as a failure names them: `Top.sections = 3, Top.mode = Fast`.
    fn shown(key: &[(String, String)]) -> String {
        let values: Vec<String> = key.iter().map(|(path, value)| format!("{path} = {value}")).collect();
        values.join(", ")
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use piperine_parity::compile_cache::CompileCache;

    use super::*;
    use crate::host_value::HostValue;
    use crate::project::Project;
    use crate::request::RequestOverrides;

    /// The operating point of `batch_ladder`, whose `sections` is 2 in the source.
    struct Ladder {
        spec: RunSpec,
        cache: DesignCache,
    }

    impl Ladder {
        /// The design built with `texts` among the request's params, and a cache of it.
        fn built(texts: &[(&str, &str)]) -> Ladder {
            let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/batch_ladder.msl");
            let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
            let params = texts.iter().map(|(path, text)| (path.to_string(), HostValue::Text(text.to_string()))).collect();
            let overrides = RequestOverrides { analysis: Some("op".into()), print: vec!["out".into()], params, ..RequestOverrides::default() };
            let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
            let base = CompiledDesign::build(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
            Ladder { spec, cache: DesignCache::new(&base, &BatchOptions::default()) }
        }

        /// The volts of `out` at the point that sets `values`, on the design the cache gives it.
        fn volts(&mut self, values: Vec<(String, HostValue)>) -> f64 {
            let point = BatchPoint { index: 0, values };
            let design = self.cache.design(&self.spec, &point).unwrap_or_else(|f| panic!("{f}"));
            let ran = point.run(&design, &self.spec, None).result.unwrap_or_else(|f| panic!("{f}"));
            match ran.table.rows[0].last() {
                Some(crate::table::TableCell::Real(value)) => *value,
                other => panic!("a real, found {other:?}"),
            }
        }

        /// How many structures the cache holds beside the base's.
        fn builds(&self) -> usize {
            self.cache.known.values().filter(|known| known.as_ref().map_or(true, |design| design.structure() != self.cache.base.structure())).count()
        }

        /// `sections` set to `value`.
        fn sections(value: HostValue) -> Vec<(String, HostValue)> {
            vec![("Ladder.sections".to_string(), value)]
        }

        /// Asserts that `out` is the `1 / (sections + 1)` V of a ladder of `sections`.
        fn assert_sections(volts: f64, sections: f64) {
            use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
            ToleranceContract::DC_VOLTAGE.assert(&Point::new("batch_ladder", "v(out)", Coordinate::OperatingPoint), 1.0 / (sections + 1.0), volts);
        }
    }

    #[test]
    fn smo03_the_base_serves_its_own_values() {
        let mut ladder = Ladder::built(&[]);
        for values in [Vec::new(), Ladder::sections(HostValue::Integer(2)), Ladder::sections(HostValue::Real(2.0)), vec![("Ladder.r".to_string(), HostValue::Real(2e3))]] {
            let volts = ladder.volts(values);
            Ladder::assert_sections(volts, 2.0);
        }
        assert_eq!(ladder.builds(), 0);
        for _ in 0..2 {
            let volts = ladder.volts(Ladder::sections(HostValue::Integer(3)));
            Ladder::assert_sections(volts, 3.0);
        }
        assert_eq!(ladder.builds(), 1);
        // a build the cancel overtakes is no result, and no structure known from then on
        let cancelled = CancelToken::new();
        cancelled.cancel();
        ladder.cache.cancel = Some(cancelled);
        let point = BatchPoint { index: 0, values: Ladder::sections(HostValue::Integer(4)) };
        assert!(matches!(ladder.cache.design(&ladder.spec, &point), Err(Failure::Cancelled)));
        assert_eq!(ladder.builds(), 1);
    }

    #[test]
    fn smo03_a_point_replaces_the_value_the_request_gives() {
        // the request names the param relative to the top and the point in full: the point's value is the one built and run
        let mut ladder = Ladder::built(&[("sections", "3")]);
        let volts = ladder.volts(Vec::new());
        Ladder::assert_sections(volts, 3.0);
        for sections in [2.0, 3.0] {
            let volts = ladder.volts(Ladder::sections(HostValue::Real(sections)));
            Ladder::assert_sections(volts, sections);
        }
        assert_eq!(ladder.builds(), 1, "the base is the design of 3");
    }
}
