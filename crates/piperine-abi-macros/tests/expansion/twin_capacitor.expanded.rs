/// The capacitor of the corpus, its shape and its code declared by attribute.
pub struct CapacitorTwin;
/// Where each entry of a capacitor's shape is.
pub struct CapacitorTables {
    capacitance: DiscretePinIndex,
    positive: ContinuousPinIndex,
    negative: ContinuousPinIndex,
    charge: TermIndex,
}
impl CapacitorTables {
    /// Adds the entry of each field to `shape`, in field order, and returns where each one is.
    pub fn declare(shape: &mut ::piperine_abi::shape::builder::ShapeBuilder) -> Self {
        let capacitance = shape
            .discrete_pin(
                ::piperine_abi::shape::specification::DiscretePinSpecification::new(
                        "c",
                        &F64,
                        ::piperine_abi::shape::specification::Linkage::parameter(),
                    )
                    .origin(::core::concat!(::core::file!(), ":", "16", ":", "5"))
                    .initial_value(
                        ::piperine_abi::raw::PlainOldData::as_bytes(
                            &const { 1.0e-6_f64 },
                        ),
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
        let charge = shape
            .term(
                ::piperine_abi::shape::specification::TermSpecification::new(
                        "q",
                        ::piperine_abi::shape::specification::TermOperator::TimeDerivative,
                        ::piperine_abi::shape::specification::TermEnd::Pin(positive),
                        ::piperine_abi::shape::specification::TermEnd::Pin(negative),
                    )
                    .origin(::core::concat!(::core::file!(), ":", "22", ":", "5")),
            );
        Self {
            capacitance,
            positive,
            negative,
            charge,
        }
    }
}
impl CapacitorTwin {
    /// The charge of the capacitor and its gradient against the potentials and the capacitance.
    fn charge(
        &self,
        positive: f64,
        negative: f64,
        capacitance: f64,
        charge: &mut f64,
        gradient: &mut [f64; 3],
    ) -> Result<(), Fault> {
        let voltage = positive - negative;
        *charge = capacitance * voltage;
        *gradient = [capacitance, -capacitance, voltage];
        Ok(())
    }
    /// What `charge` reads, writes and differentiates.
    fn charge_specification(
        tables: &CapacitorTables,
    ) -> ::piperine_abi::shape::specification::FunctionSpecification<'static> {
        let mut specification = ::piperine_abi::shape::specification::FunctionSpecification::new(
                "q",
            )
            .origin(::core::concat!(::core::file!(), ":", "32", ":", "8"));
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
        let capacitance = specification
            .read::<
                f64,
            >(
                ::piperine_abi::shape::specification::Read::discrete_pin_value(
                    tables.capacitance,
                ),
            );
        let charge = specification
            .write::<
                f64,
            >(::piperine_abi::shape::specification::Write::term_value(tables.charge));
        specification.partial(charge, positive);
        specification.partial(charge, negative);
        specification.partial(charge, capacitance);
        specification
    }
    /// Unpacks the frame of `charge`, calls it and stores its results.
    fn charge_from_frame(
        &self,
        frame: &mut ::piperine_abi::lens::FunctionFrameLens<'_>,
    ) -> ::core::result::Result<(), ::piperine_abi::device::Fault> {
        let positive = frame
            .read::<f64>(::piperine_abi::shape::index::ReadPosition::at(0u32))?;
        let negative = frame
            .read::<f64>(::piperine_abi::shape::index::ReadPosition::at(1u32))?;
        let capacitance = frame
            .read::<f64>(::piperine_abi::shape::index::ReadPosition::at(2u32))?;
        let mut charge = <f64 as ::core::default::Default>::default();
        let mut gradient = [0.0_f64; 3];
        self.charge(positive, negative, capacitance, &mut charge, &mut gradient)?;
        frame.write(::piperine_abi::shape::index::WritePosition::at(0u32), &charge)?;
        frame.partials(&gradient)
    }
    /// The position of `charge` in the functions of the shape.
    const CHARGE: ::piperine_abi::shape::index::FunctionIndex = ::piperine_abi::shape::index::FunctionIndex::at(
        0u32,
    );
    /// Adds the code of the device to `shape`.
    fn declare_code(
        shape: &mut ::piperine_abi::shape::builder::ShapeBuilder,
        tables: &CapacitorTables,
    ) {
        shape.function(Self::charge_specification(tables));
    }
    /// Runs the function at `function`; an index that names none is a fault.
    fn evaluate_function(
        &self,
        function: ::piperine_abi::shape::index::FunctionIndex,
        frame: &mut ::piperine_abi::lens::FunctionFrameLens<'_>,
    ) -> ::core::result::Result<(), ::piperine_abi::device::Fault> {
        match function {
            Self::CHARGE => self.charge_from_frame(frame),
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
