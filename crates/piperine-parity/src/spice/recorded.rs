//! The points of a twin where ngspice-47 is recorded to compute a wrong number. Each holds what ngspice gives and what the
//! library gives, both written to seven significant digits, and stands in the contract's place at that one point: it
//! fails when either number moves, and when the two come to agree. Every other point is held to the contract.

use std::cell::Cell;
use std::path::Path;

use crate::contract::{Point, ToleranceContract};

/// One point of one quantity of a case.
struct RecordedPoint {
    /// The quantity as a comparison reports it: `arg v(c)`, `onoise`.
    quantity: String,
    /// The place as a comparison reports it: `frequency 1e3 Hz`.
    place: String,
    /// ngspice's number, written to seven digits.
    ngspice: String,
    /// The library's number, written to seven digits.
    library: String,
    /// Whether a comparison reached the point.
    reached: Cell<bool>,
}

/// The recorded points of one case; none for a case with no deviation.
#[derive(Default)]
pub struct RecordedPoints {
    /// The points, each of one quantity at one place.
    points: Vec<RecordedPoint>,
}

impl RecordedPoints {
    /// The points of `case` (`family/model/case`) in the table `path`: `case`, `quantity`, `place`, `ngspice`,
    /// `library`, separated by tabs, `#` opening a comment line. A line of another shape and a case with no point are refused.
    pub fn read(path: &Path, case: &str) -> Result<RecordedPoints, String> {
        let text = std::fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
        let mut points = Vec::new();
        for line in text.lines().filter(|line| !line.is_empty() && !line.starts_with('#')) {
            let [named, quantity, place, ngspice, library] = line.split('\t').collect::<Vec<_>>()[..] else {
                return Err(format!("{}: `{line}` is no recorded point", path.display()));
            };
            if named == case {
                points.push(RecordedPoint { quantity: quantity.to_string(), place: place.to_string(), ngspice: ngspice.to_string(), library: library.to_string(), reached: Cell::new(false) });
            }
        }
        if points.is_empty() {
            return Err(format!("{}: no recorded point of `{case}`", path.display()));
        }
        Ok(RecordedPoints { points })
    }

    /// A number as the table writes it.
    fn written(value: f64) -> String {
        format!("{value:.6e}")
    }

    /// Judges the pair at `at`: by the recorded point there, or by `contract` where none is recorded.
    pub fn judge(&self, contract: &ToleranceContract, at: &Point, ngspice: f64, library: f64) {
        let place = at.at.describe();
        let Some(recorded) = self.points.iter().find(|point| point.quantity == at.quantity && point.place == place) else {
            contract.assert(at, ngspice, library);
            return;
        };
        let found = (Self::written(ngspice), Self::written(library));
        assert_eq!(found, (recorded.ngspice.clone(), recorded.library.clone()), "{} / {} at {place}: a recorded deviation moved (ngspice, library)", at.fixture, at.quantity);
        assert!(!contract.holds(ngspice, library), "{} / {} at {place}: the contract holds: the deviation is gone", at.fixture, at.quantity);
        recorded.reached.set(true);
    }

    /// Refuses a recorded point no comparison reached.
    pub fn require_every_point(&self) -> Result<(), String> {
        match self.points.iter().find(|point| !point.reached.get()) {
            Some(point) => Err(format!("no comparison reached the recorded point `{}` at {}", point.quantity, point.place)),
            None => Ok(()),
        }
    }
}
