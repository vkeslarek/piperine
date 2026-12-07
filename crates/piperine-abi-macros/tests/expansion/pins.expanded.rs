/// Where each pin of a gate is.
pub struct GateTables {
    /// The input.
    input: ContinuousPinIndex,
    threshold: DiscretePinIndex,
    trigger: EventPinIndex,
}
impl GateTables {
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
                    .origin(::core::concat!(::core::file!(), ":", "6", ":", "13"))
                    .unit("V")
                    .potential_tolerance(1.0e-6),
            );
        let threshold = shape
            .discrete_pin(
                ::piperine_abi::shape::specification::DiscretePinSpecification::new(
                        "threshold",
                        &F64,
                        ::piperine_abi::shape::specification::Linkage::parameter()
                            .optional(),
                    )
                    .origin(::core::concat!(::core::file!(), ":", "8", ":", "13"))
                    .initial_value(
                        ::piperine_abi::raw::PlainOldData::as_bytes(&const { 1.0e3_f64 }),
                    )
                    .flag(
                        ::piperine_abi::shape::specification::DiscretePinFlag::Structural,
                    ),
            );
        let trigger = shape
            .event_pin(
                ::piperine_abi::shape::specification::EventPinSpecification::new(
                        "clock",
                        ::piperine_abi::shape::specification::Linkage::start(),
                    )
                    .origin(::core::concat!(::core::file!(), ":", "10", ":", "13")),
            );
        Self { input, threshold, trigger }
    }
}
