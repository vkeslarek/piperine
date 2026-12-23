//! What the protocol hands a host of a run's gradients: the derivatives of a point ([`GradientView`]), those of a record
//! ([`RecordGradient`]), and why one is missing ([`MissingGradient`]). Plain numbers, in the order the host asked for them:
//! nothing here names a side.

/// Why a derivative does not exist (§23.3).
#[derive(Clone, Debug, PartialEq)]
pub enum MissingGradient {
    /// The value only touches the level of its crossing, so the time of the event has no derivative (`E0807`).
    Grazing {
        /// The crossing, as `<instance path>.<event>`.
        cross: String,
        /// The time of the event, seconds.
        time: f64,
    },
    /// An arbitrarily small change of the param makes an event appear, disappear or change its order (`E0808`).
    EventAppears {
        /// The event: a crossing or a reaction, by the path of its instance.
        event: String,
    },
}

/// The derivatives of an accepted point, each at the fixed time of the point. A missing one is its reason; `None` is a value the
/// run was not asked to carry, which a host reports and never reads as 0.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GradientView {
    /// By param and unknown: the derivative, or its reason's position in `missing`.
    unknowns: Vec<Vec<Result<f64, u32>>>,
    /// By param and position in the request's list of observed reals.
    observed: Vec<Vec<Result<f64, u32>>>,
    /// The reasons of the run so far.
    missing: Vec<MissingGradient>,
}

impl GradientView {
    /// The derivatives of a point: of the unknowns and of the observed reals, by param, each a number or a position in
    /// `missing`.
    pub fn new(unknowns: Vec<Vec<Result<f64, u32>>>, observed: Vec<Vec<Result<f64, u32>>>, missing: Vec<MissingGradient>) -> GradientView {
        GradientView { unknowns, observed, missing }
    }

    /// `d(unknown)/d(param)`, the unknown by its index in the solution.
    pub fn unknown(&self, param: usize, index: usize) -> Option<Result<f64, &MissingGradient>> {
        self.read(&self.unknowns, param, index)
    }

    /// The derivative of the observed real at `position` of the request's list.
    pub fn observed(&self, param: usize, position: usize) -> Option<Result<f64, &MissingGradient>> {
        self.read(&self.observed, param, position)
    }

    /// The entry of `table` for a param and a column, its reason looked up.
    fn read(&self, table: &[Vec<Result<f64, u32>>], param: usize, column: usize) -> Option<Result<f64, &MissingGradient>> {
        match *table.get(param)?.get(column)? {
            Ok(value) => Some(Ok(value)),
            Err(reason) => self.missing.get(reason as usize).map(Err),
        }
    }
}

/// One derivative of a record.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RecordGradient<'a> {
    /// The position of the param in the request.
    pub param: usize,
    /// Where the real is in the record's bytes.
    pub leaf: u32,
    /// The derivative, or why there is none.
    pub value: Result<f64, &'a MissingGradient>,
}
