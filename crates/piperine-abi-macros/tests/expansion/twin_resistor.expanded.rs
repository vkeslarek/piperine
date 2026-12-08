/// The resistor of the corpus, its shape and its code declared by attribute.
pub struct ResistorTwin;
/// Where each entry of a resistor's shape is.
pub struct ResistorTables {
    resistance: DiscretePinIndex,
    positive: ContinuousPinIndex,
    negative: ContinuousPinIndex,
    current: TermIndex,
}
impl ResistorTables {
    /// Adds the entry of each field to `shape`, in field order, and returns where each one is.
    pub fn declare(shape: &mut ::piperine_abi::shape::builder::ShapeBuilder) -> Self {
        let resistance = shape
            .discrete_pin(
                ::piperine_abi::shape::specification::DiscretePinSpecification::new(
                        "r",
                        &F64,
                        ::piperine_abi::shape::specification::Linkage::parameter(),
                    )
                    .origin(::core::concat!(::core::file!(), ":", "16", ":", "5"))
                    .initial_value(
                        ::piperine_abi::raw::PlainOldData::as_bytes(&const { 1.0e3_f64 }),
                    ),
            );
        let positive = shape
            .continuous_pin(
                ::piperine_abi::shape::specification::ContinuousPinSpecification::new(
                        "p",
                        ::piperine_abi::shape::specification::Linkage::port(0),
                    )
                    .origin(::core::concat!(::core::file!(), ":", "18", ":", "5")),
            );
        let negative = shape
            .continuous_pin(
                ::piperine_abi::shape::specification::ContinuousPinSpecification::new(
                        "n",
                        ::piperine_abi::shape::specification::Linkage::port(1),
                    )
                    .origin(::core::concat!(::core::file!(), ":", "20", ":", "5")),
            );
        let current = shape
            .term(
                ::piperine_abi::shape::specification::TermSpecification::new(
                        "i",
                        ::piperine_abi::shape::specification::TermOperator::Direct,
                        ::piperine_abi::shape::specification::TermEnd::Pin(positive),
                        ::piperine_abi::shape::specification::TermEnd::Pin(negative),
                    )
                    .origin(::core::concat!(::core::file!(), ":", "22", ":", "5")),
            );
        Self {
            resistance,
            positive,
            negative,
            current,
        }
    }
}
impl ResistorTwin {
    /// The current through the resistor and its gradient against the potentials and the resistance. Written
    /// `g·V_p − g·V_n` as the fixture is: `(V_p − V_n)/r` leaves a last-bit residue in the Norton side of the solve.
    fn current(
        &self,
        positive: f64,
        negative: f64,
        resistance: f64,
        current: &mut f64,
        gradient: &mut [f64; 3],
    ) -> Result<(), Fault> {
        let conductance = 1.0 / resistance;
        *current = conductance * positive - conductance * negative;
        *gradient = [
            conductance,
            -conductance,
            -(positive - negative) / (resistance * resistance),
        ];
        Ok(())
    }
    /// What `current` reads, writes and differentiates.
    fn current_specification(
        tables: &ResistorTables,
    ) -> ::piperine_abi::shape::specification::FunctionSpecification<'static> {
        let mut specification = ::piperine_abi::shape::specification::FunctionSpecification::new(
                "i",
            )
            .origin(::core::concat!(::core::file!(), ":", "33", ":", "8"));
        let positive = specification
            .read::<
                f64,
            >(
                ::piperine_abi::shape::specification::Read::continuous_pin_value(
                    tables.positive,
                ),
            );
        let negative = specification
            .read::<
                f64,
            >(
                ::piperine_abi::shape::specification::Read::continuous_pin_value(
                    tables.negative,
                ),
            );
        let resistance = specification
            .read::<
                f64,
            >(
                ::piperine_abi::shape::specification::Read::discrete_pin_value(
                    tables.resistance,
                ),
            );
        let current = specification
            .write::<
                f64,
            >(::piperine_abi::shape::specification::Write::term_value(tables.current));
        specification.partial(current, positive);
        specification.partial(current, negative);
        specification.partial(current, resistance);
        specification
    }
    /// Unpacks the frame of `current`, calls it and stores its results.
    fn current_from_frame(
        &self,
        frame: &mut ::piperine_abi::lens::FunctionFrameLens<'_>,
    ) -> ::core::result::Result<(), ::piperine_abi::device::Fault> {
        let positive = frame
            .read::<f64>(::piperine_abi::shape::index::ReadPosition::at(0u32))?;
        let negative = frame
            .read::<f64>(::piperine_abi::shape::index::ReadPosition::at(1u32))?;
        let resistance = frame
            .read::<f64>(::piperine_abi::shape::index::ReadPosition::at(2u32))?;
        let mut current = <f64 as ::core::default::Default>::default();
        let mut gradient = [0.0_f64; 3];
        self.current(positive, negative, resistance, &mut current, &mut gradient)?;
        frame.write(::piperine_abi::shape::index::WritePosition::at(0u32), &current)?;
        frame.partials(&gradient)
    }
    /// The position of `current` in the functions of the shape.
    const CURRENT: ::piperine_abi::shape::index::FunctionIndex = ::piperine_abi::shape::index::FunctionIndex::at(
        0u32,
    );
    /// Adds the code of the device to `shape`.
    fn declare_code(
        shape: &mut ::piperine_abi::shape::builder::ShapeBuilder,
        tables: &ResistorTables,
    ) {
        shape.function(Self::current_specification(tables));
    }
    /// Runs the function at `function`; an index that names none is a fault.
    fn evaluate_function(
        &self,
        function: ::piperine_abi::shape::index::FunctionIndex,
        frame: &mut ::piperine_abi::lens::FunctionFrameLens<'_>,
    ) -> ::core::result::Result<(), ::piperine_abi::device::Fault> {
        match function {
            Self::CURRENT => self.current_from_frame(frame),
            other => {
                ::core::result::Result::Err(
                    ::piperine_abi::device::Fault::unknown_function(other),
                )
            }
        }
    }
    /// Runs the reaction at `reaction`; an index that names none is a fault.
    fn run_reaction(
        &self,
        reaction: ::piperine_abi::shape::index::ReactionIndex,
        frame: &mut ::piperine_abi::lens::ReactionFrameLens<'_>,
    ) -> ::core::result::Result<
        ::piperine_abi::device::ReactionOutcome,
        ::piperine_abi::device::Fault,
    > {
        match reaction {
            other => {
                ::core::result::Result::Err(
                    ::piperine_abi::device::Fault::unknown_reaction(other),
                )
            }
        }
    }
}
