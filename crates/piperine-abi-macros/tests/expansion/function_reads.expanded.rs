impl Gate {
    /// Whether the input is above the threshold of the selected channel.
    fn sense(&self, input: f64, threshold: f64, memory: ArrayView) -> Result<(), Fault> {
        self.compare(input, threshold, memory)
    }
    /// What `sense` reads, writes and differentiates.
    fn sense_specification() -> ::piperine_abi::shape::specification::FunctionSpecification<
        'static,
    > {
        let mut specification = ::piperine_abi::shape::specification::FunctionSpecification::new(
                "sense:input",
            )
            .origin(::core::concat!(::core::file!(), ":", "3", ":", "12"));
        specification
            .read::<
                f64,
            >(
                ::piperine_abi::shape::specification::Read::continuous_pin_value(
                    Self::INPUT,
                ),
            );
        specification
            .read::<
                f64,
            >(
                ::piperine_abi::shape::specification::Read::discrete_pin_value(
                        Self::THRESHOLD,
                    )
                    .element(2),
            );
        specification
            .read_array(
                ::piperine_abi::shape::specification::Read::discrete_pin_value(
                    Self::MEMORY,
                ),
            );
        specification.owns_limit_correction();
        specification
    }
    /// Unpacks the frame of `sense`, calls it and stores its results.
    fn sense_from_frame(
        &self,
        frame: &mut ::piperine_abi::lens::FunctionFrameLens<'_>,
    ) -> ::core::result::Result<(), ::piperine_abi::device::Fault> {
        let input = frame
            .read::<f64>(::piperine_abi::shape::index::ReadPosition::at(0u32))?;
        let threshold = frame
            .read::<f64>(::piperine_abi::shape::index::ReadPosition::at(1u32))?;
        let memory: ArrayView = frame
            .array(::piperine_abi::shape::index::ReadPosition::at(2u32))?;
        self.sense(input, threshold, memory)
    }
}
