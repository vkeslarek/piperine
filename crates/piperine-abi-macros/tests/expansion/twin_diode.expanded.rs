/// The diode of the corpus, its shape and its code declared by attribute.
pub struct DiodeTwin;
/// Where each entry of a diode's shape is.
pub struct DiodeTables {
    saturation_current: DiscretePinIndex,
    positive: ContinuousPinIndex,
    negative: ContinuousPinIndex,
    current: TermIndex,
}
impl DiodeTables {
    /// Adds the entry of each field to `shape`, in field order, and returns where each one is.
    pub fn declare(shape: &mut ::piperine_abi::shape::builder::ShapeBuilder) -> Self {
        let saturation_current = shape
            .discrete_pin(
                ::piperine_abi::shape::specification::DiscretePinSpecification::new(
                        "is_sat",
                        &F64,
                        ::piperine_abi::shape::specification::Linkage::parameter(),
                    )
                    .origin(::core::concat!(::core::file!(), ":", "19", ":", "5"))
                    .initial_value(
                        ::piperine_abi::raw::PlainOldData::as_bytes(
                            &const { 1.0e-14_f64 },
                        ),
                    ),
            );
        let positive = shape
            .continuous_pin(
                ::piperine_abi::shape::specification::ContinuousPinSpecification::new(
                        "p",
                        ::piperine_abi::shape::specification::Linkage::port(0),
                    )
                    .origin(::core::concat!(::core::file!(), ":", "21", ":", "5")),
            );
        let negative = shape
            .continuous_pin(
                ::piperine_abi::shape::specification::ContinuousPinSpecification::new(
                        "n",
                        ::piperine_abi::shape::specification::Linkage::port(1),
                    )
                    .origin(::core::concat!(::core::file!(), ":", "23", ":", "5")),
            );
        let current = shape
            .term(
                ::piperine_abi::shape::specification::TermSpecification::new(
                        "i",
                        ::piperine_abi::shape::specification::TermOperator::Direct,
                        ::piperine_abi::shape::specification::TermEnd::Pin(positive),
                        ::piperine_abi::shape::specification::TermEnd::Pin(negative),
                    )
                    .origin(::core::concat!(::core::file!(), ":", "25", ":", "5")),
            );
        Self {
            saturation_current,
            positive,
            negative,
            current,
        }
    }
}
impl DiodeTwin {
    /// The current through the diode and its gradient against the potentials and the saturation current.
    fn current(
        &self,
        positive: f64,
        negative: f64,
        saturation_current: f64,
        current: &mut f64,
        gradient: &mut [f64; 3],
    ) -> Result<(), Fault> {
        let voltage = positive - negative;
        let exponential = (voltage / THERMAL_VOLTAGE).exp();
        let conductance = saturation_current / THERMAL_VOLTAGE * exponential;
        *current = saturation_current * (exponential - 1.0);
        *gradient = [conductance, -conductance, exponential - 1.0];
        Ok(())
    }
    /// What `current` reads, writes and differentiates.
    fn current_specification(
        tables: &DiodeTables,
    ) -> ::piperine_abi::shape::specification::FunctionSpecification<'static> {
        let mut specification = ::piperine_abi::shape::specification::FunctionSpecification::new(
                "i",
            )
            .origin(::core::concat!(::core::file!(), ":", "35", ":", "8"));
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
        let saturation_current = specification
            .read::<
                f64,
            >(
                ::piperine_abi::shape::specification::Read::discrete_pin_value(
                    tables.saturation_current,
                ),
            );
        let current = specification
            .write::<
                f64,
            >(::piperine_abi::shape::specification::Write::term_value(tables.current));
        specification.partial(current, positive);
        specification.partial(current, negative);
        specification.partial(current, saturation_current);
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
        let saturation_current = frame
            .read::<f64>(::piperine_abi::shape::index::ReadPosition::at(2u32))?;
        let mut current = <f64 as ::core::default::Default>::default();
        let mut gradient = [0.0_f64; 3];
        self.current(
            positive,
            negative,
            saturation_current,
            &mut current,
            &mut gradient,
        )?;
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
        tables: &DiodeTables,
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
