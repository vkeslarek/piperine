pub struct ConvolutionTables {
    input: ContinuousPinIndex,
    tolerance: DiscretePinIndex,
    line: TermIndex,
}
impl ConvolutionTables {
    /// Adds the entry of each field to `shape`, in field order, and returns where each one is.
    pub fn declare(shape: &mut ::piperine_abi::shape::builder::ShapeBuilder) -> Self {
        let input = shape
            .continuous_pin(
                ::piperine_abi::shape::specification::ContinuousPinSpecification::new(
                        "input",
                        ::piperine_abi::shape::specification::Linkage::port(0),
                    )
                    .origin(::core::concat!(::core::file!(), ":", "4", ":", "13")),
            );
        let tolerance = shape
            .discrete_pin(
                ::piperine_abi::shape::specification::DiscretePinSpecification::new(
                        "tolerance",
                        &F64,
                        ::piperine_abi::shape::specification::Linkage::parameter(),
                    )
                    .origin(::core::concat!(::core::file!(), ":", "6", ":", "13")),
            );
        let line = shape
            .term(
                ::piperine_abi::shape::specification::TermSpecification::new(
                        "line",
                        ::piperine_abi::shape::specification::TermOperator::Convolution,
                        ::piperine_abi::shape::specification::TermEnd::Pin(input),
                        ::piperine_abi::shape::specification::TermEnd::Ground,
                    )
                    .origin(::core::concat!(::core::file!(), ":", "8", ":", "13"))
                    .compaction_relative_tolerance(
                        ::piperine_abi::shape::specification::ToleranceSource::Pin(
                            tolerance,
                        ),
                    )
                    .compaction_absolute_tolerance(
                        ::piperine_abi::shape::specification::ToleranceSource::SessionDefault,
                    ),
            );
        Self { input, tolerance, line }
    }
}
