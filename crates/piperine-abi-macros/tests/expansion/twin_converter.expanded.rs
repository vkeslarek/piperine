/// The digital-to-analog converter of the corpus, its shape and its code declared by attribute.
pub struct ConverterTwin;
/// Where each entry of the converter's shape is.
pub struct ConverterTables {
    reference: DiscretePinIndex,
    code: DiscretePinIndex,
    output: ContinuousPinIndex,
    branch: ContinuousPinIndex,
    current: TermIndex,
    equation: TermIndex,
}
impl ConverterTables {
    /// Adds the entry of each field to `shape`, in field order, and returns where each one is.
    pub fn declare(shape: &mut ::piperine_abi::shape::builder::ShapeBuilder) -> Self {
        let reference = shape
            .discrete_pin(
                ::piperine_abi::shape::specification::DiscretePinSpecification::new(
                        "vref",
                        &F64,
                        ::piperine_abi::shape::specification::Linkage::parameter(),
                    )
                    .origin(::core::concat!(::core::file!(), ":", "16", ":", "5"))
                    .initial_value(
                        ::piperine_abi::raw::PlainOldData::as_bytes(&const { 1.0_f64 }),
                    ),
            );
        let code = shape
            .discrete_pin(
                ::piperine_abi::shape::specification::DiscretePinSpecification::new(
                        "code",
                        &BIT,
                        ::piperine_abi::shape::specification::Linkage::port(0),
                    )
                    .origin(::core::concat!(::core::file!(), ":", "18", ":", "5")),
            );
        let output = shape
            .continuous_pin(
                ::piperine_abi::shape::specification::ContinuousPinSpecification::new(
                        "out",
                        ::piperine_abi::shape::specification::Linkage::port(1),
                    )
                    .origin(::core::concat!(::core::file!(), ":", "20", ":", "5")),
            );
        let branch = shape
            .continuous_pin(
                ::piperine_abi::shape::specification::ContinuousPinSpecification::new(
                        "f",
                        ::piperine_abi::shape::specification::Linkage::private(),
                    )
                    .origin(::core::concat!(::core::file!(), ":", "22", ":", "5")),
            );
        let current = shape
            .term(
                ::piperine_abi::shape::specification::TermSpecification::new(
                        "i",
                        ::piperine_abi::shape::specification::TermOperator::Direct,
                        ::piperine_abi::shape::specification::TermEnd::Pin(output),
                        ::piperine_abi::shape::specification::TermEnd::Ground,
                    )
                    .origin(::core::concat!(::core::file!(), ":", "24", ":", "5")),
            );
        let equation = shape
            .term(
                ::piperine_abi::shape::specification::TermSpecification::new(
                        "eq",
                        ::piperine_abi::shape::specification::TermOperator::Direct,
                        ::piperine_abi::shape::specification::TermEnd::Pin(branch),
                        ::piperine_abi::shape::specification::TermEnd::Ground,
                    )
                    .origin(::core::concat!(::core::file!(), ":", "26", ":", "5")),
            );
        Self {
            reference,
            code,
            output,
            branch,
            current,
            equation,
        }
    }
}
impl ConverterTwin {
    /// The branch current and the equation that holds the output at `code · vref`.
    fn convert(
        &self,
        code: u8,
        output: f64,
        branch: f64,
        reference: f64,
        current: &mut f64,
        equation: &mut f64,
        current_gradient: &mut [f64; 1],
        equation_gradient: &mut [f64; 2],
    ) -> Result<(), Fault> {
        let level = f64::from(code);
        *current = branch;
        *equation = output - level * reference;
        *current_gradient = [1.0];
        *equation_gradient = [1.0, -level];
        Ok(())
    }
    /// What `convert` reads, writes and differentiates.
    fn convert_specification(
        tables: &ConverterTables,
    ) -> ::piperine_abi::shape::specification::FunctionSpecification<'static> {
        let mut specification = ::piperine_abi::shape::specification::FunctionSpecification::new(
                "dac",
            )
            .origin(::core::concat!(::core::file!(), ":", "36", ":", "8"));
        specification
            .read::<
                u8,
            >(
                ::piperine_abi::shape::specification::Read::discrete_pin_value(
                    tables.code,
                ),
            );
        let output = specification
            .read::<
                f64,
            >(
                ::piperine_abi::shape::specification::Read::continuous_pin_value(
                    tables.output,
                ),
            );
        let branch = specification
            .read::<
                f64,
            >(
                ::piperine_abi::shape::specification::Read::continuous_pin_value(
                    tables.branch,
                ),
            );
        let reference = specification
            .read::<
                f64,
            >(
                ::piperine_abi::shape::specification::Read::discrete_pin_value(
                    tables.reference,
                ),
            );
        let current = specification
            .write::<
                f64,
            >(::piperine_abi::shape::specification::Write::term_value(tables.current));
        let equation = specification
            .write::<
                f64,
            >(::piperine_abi::shape::specification::Write::term_value(tables.equation));
        specification.partial(current, branch);
        specification.partial(equation, output);
        specification.partial(equation, reference);
        specification
    }
    /// Unpacks the frame of `convert`, calls it and stores its results.
    fn convert_from_frame(
        &self,
        frame: &mut ::piperine_abi::lens::FunctionFrameLens<'_>,
    ) -> ::core::result::Result<(), ::piperine_abi::device::Fault> {
        let code = frame
            .read::<u8>(::piperine_abi::shape::index::ReadPosition::at(0u32))?;
        let output = frame
            .read::<f64>(::piperine_abi::shape::index::ReadPosition::at(1u32))?;
        let branch = frame
            .read::<f64>(::piperine_abi::shape::index::ReadPosition::at(2u32))?;
        let reference = frame
            .read::<f64>(::piperine_abi::shape::index::ReadPosition::at(3u32))?;
        let mut current = <f64 as ::core::default::Default>::default();
        let mut equation = <f64 as ::core::default::Default>::default();
        let mut current_gradient = [0.0_f64; 1];
        let mut equation_gradient = [0.0_f64; 2];
        self.convert(
            code,
            output,
            branch,
            reference,
            &mut current,
            &mut equation,
            &mut current_gradient,
            &mut equation_gradient,
        )?;
        frame.write(::piperine_abi::shape::index::WritePosition::at(0u32), &current)?;
        frame.write(::piperine_abi::shape::index::WritePosition::at(1u32), &equation)?;
        for (index, value) in current_gradient.into_iter().enumerate() {
            frame.partial(0usize + index, value)?;
        }
        for (index, value) in equation_gradient.into_iter().enumerate() {
            frame.partial(0usize + (1) + index, value)?;
        }
        ::core::result::Result::Ok(())
    }
    /// The position of `convert` in the functions of the shape.
    const CONVERT: ::piperine_abi::shape::index::FunctionIndex = ::piperine_abi::shape::index::FunctionIndex::at(
        0u32,
    );
    /// Adds the code of the device to `shape`.
    fn declare_code(
        shape: &mut ::piperine_abi::shape::builder::ShapeBuilder,
        tables: &ConverterTables,
    ) {
        shape.function(Self::convert_specification(tables));
    }
    /// Runs the function at `function`; an index that names none is a fault.
    fn evaluate_function(
        &self,
        function: ::piperine_abi::shape::index::FunctionIndex,
        frame: &mut ::piperine_abi::lens::FunctionFrameLens<'_>,
    ) -> ::core::result::Result<(), ::piperine_abi::device::Fault> {
        match function {
            Self::CONVERT => self.convert_from_frame(frame),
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
