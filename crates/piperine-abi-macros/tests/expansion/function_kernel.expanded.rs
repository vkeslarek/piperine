impl Gate {
    /// The second integral of an exponential kernel at the lag.
    fn kernel(&self, lag: f64, tau: f64, value: &mut f64) -> Result<(), Fault> {
        *value = lag - tau * (1.0 - (-lag / tau).exp());
        Ok(())
    }
    /// What `kernel` reads, writes and differentiates.
    fn kernel_specification() -> ::piperine_abi::shape::specification::FunctionSpecification<
        'static,
    > {
        let mut specification = ::piperine_abi::shape::specification::FunctionSpecification::new(
                "kernel",
            )
            .origin(::core::concat!(::core::file!(), ":", "3", ":", "12"));
        specification
            .read::<
                f64,
            >(::piperine_abi::shape::specification::Read::term_kernel_lag(Self::LINE));
        specification
            .read::<
                f64,
            >(::piperine_abi::shape::specification::Read::discrete_pin_value(Self::TAU));
        specification
            .write::<
                f64,
            >(
                ::piperine_abi::shape::specification::Write::term_kernel_value(
                    Self::LINE,
                ),
            );
        specification
    }
    /// Unpacks the frame of `kernel`, calls it and stores its results.
    fn kernel_from_frame(
        &self,
        frame: &mut ::piperine_abi::lens::FunctionFrameLens<'_>,
    ) -> ::core::result::Result<(), ::piperine_abi::device::Fault> {
        let lag = frame
            .read::<f64>(::piperine_abi::shape::index::ReadPosition::at(0u32))?;
        let tau = frame
            .read::<f64>(::piperine_abi::shape::index::ReadPosition::at(1u32))?;
        let mut value = <f64 as ::core::default::Default>::default();
        self.kernel(lag, tau, &mut value)?;
        frame.write(::piperine_abi::shape::index::WritePosition::at(0u32), &value)?;
        ::core::result::Result::Ok(())
    }
}
