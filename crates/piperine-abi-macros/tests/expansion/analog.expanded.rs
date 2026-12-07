pub struct AnalogTables {
    input: ContinuousPinIndex,
    output: ContinuousPinIndex,
    tolerance: DiscretePinIndex,
    tick: EventPinIndex,
    charge: TermIndex,
    voltage_limit: LimitIndex,
    thermal: SmallSignalSourceIndex,
    zero: CrossingIndex,
    bias: OperatingPointVariableIndex,
    history: TraceIndex,
}
impl AnalogTables {
    /// Adds the entry of each field to `shape`, in field order, and returns where each one is.
    pub fn declare(
        shape: &mut ::piperine_abi::shape::builder::ShapeBuilder<'_>,
    ) -> Self {
        let input = shape
            .continuous_pin(
                ::piperine_abi::shape::specification::ContinuousPinSpecification::new(
                        "input",
                        ::piperine_abi::shape::specification::Linkage::port(0),
                    )
                    .origin(::core::concat!(::core::file!(), ":", "4", ":", "13")),
            );
        let output = shape
            .continuous_pin(
                ::piperine_abi::shape::specification::ContinuousPinSpecification::new(
                        "output",
                        ::piperine_abi::shape::specification::Linkage::port(1),
                    )
                    .origin(::core::concat!(::core::file!(), ":", "6", ":", "13")),
            );
        let tolerance = shape
            .discrete_pin(
                ::piperine_abi::shape::specification::DiscretePinSpecification::new(
                        "tolerance",
                        &F64,
                        ::piperine_abi::shape::specification::Linkage::parameter(),
                    )
                    .origin(::core::concat!(::core::file!(), ":", "8", ":", "13")),
            );
        let tick = shape
            .event_pin(
                ::piperine_abi::shape::specification::EventPinSpecification::new(
                        "tick",
                        ::piperine_abi::shape::specification::Linkage::start(),
                    )
                    .origin(::core::concat!(::core::file!(), ":", "10", ":", "13")),
            );
        let charge = shape
            .term(
                ::piperine_abi::shape::specification::TermSpecification::new(
                        "charge",
                        ::piperine_abi::shape::specification::TermOperator::TimeDerivative,
                        ::piperine_abi::shape::specification::TermEnd::Pin(input),
                        ::piperine_abi::shape::specification::TermEnd::Ground,
                    )
                    .origin(::core::concat!(::core::file!(), ":", "12", ":", "13"))
                    .state_tolerance(
                        ::piperine_abi::shape::specification::ToleranceSource::Pin(
                            tolerance,
                        ),
                    )
                    .maximum_delay(
                        ::piperine_abi::shape::specification::ToleranceSource::SessionDefault,
                    ),
            );
        let voltage_limit = shape
            .limit(
                ::piperine_abi::shape::specification::LimitSpecification::new("junction")
                    .origin(::core::concat!(::core::file!(), ":", "14", ":", "13")),
            );
        let thermal = shape
            .small_signal_source(
                ::piperine_abi::shape::specification::SmallSignalSourceSpecification::new(
                        "thermal",
                        ::piperine_abi::shape::specification::SmallSignalSourceKind::Noise,
                    )
                    .origin(::core::concat!(::core::file!(), ":", "16", ":", "13")),
            );
        let zero = shape
            .crossing(
                ::piperine_abi::shape::specification::CrossingSpecification::new(
                        "zero",
                        tick,
                    )
                    .origin(::core::concat!(::core::file!(), ":", "18", ":", "13"))
                    .time_tolerance(
                        ::piperine_abi::shape::specification::ToleranceSource::Pin(
                            tolerance,
                        ),
                    ),
            );
        let bias = shape
            .operating_point_variable(
                ::piperine_abi::shape::specification::OperatingPointVariableSpecification::new(
                        "bias",
                        &F64,
                    )
                    .origin(::core::concat!(::core::file!(), ":", "20", ":", "13")),
            );
        let history = shape
            .trace(
                ::piperine_abi::shape::specification::TraceSpecification::new(
                        "history",
                        &F64,
                    )
                    .origin(::core::concat!(::core::file!(), ":", "22", ":", "13")),
            );
        Self {
            input,
            output,
            tolerance,
            tick,
            charge,
            voltage_limit,
            thermal,
            zero,
            bias,
            history,
        }
    }
}
