impl Gate {
    /// The current through the resistor and its gradient against `p`, `n` and `r`.
    fn current(
        &self,
        p: f64,
        n: f64,
        r: f64,
        i: &mut f64,
        gradient: &mut [f64; 3],
    ) -> Result<(), Fault> {
        let v = p - n;
        *i = v / r;
        *gradient = [1.0 / r, -1.0 / r, -v / (r * r)];
        Ok(())
    }
    /// What `current` reads, writes and differentiates.
    fn current_specification() -> ::piperine_abi::shape::specification::FunctionSpecification<
        'static,
    > {
        let mut specification = ::piperine_abi::shape::specification::FunctionSpecification::new(
                "current",
            )
            .origin(::core::concat!(::core::file!(), ":", "3", ":", "12"));
        let p = specification
            .read::<
                f64,
            >(::piperine_abi::shape::specification::Read::continuous_pin_value(Self::P));
        let n = specification
            .read::<
                f64,
            >(::piperine_abi::shape::specification::Read::continuous_pin_value(Self::N));
        let r = specification
            .read::<
                f64,
            >(::piperine_abi::shape::specification::Read::discrete_pin_value(Self::R));
        let i = specification
            .write::<
                f64,
            >(::piperine_abi::shape::specification::Write::term_value(Self::I));
        specification.partial(i, p);
        specification.partial(i, n);
        specification.partial(i, r);
        specification
    }
    /// Unpacks the frame of `current`, calls it and stores its results.
    fn current_from_frame(
        &self,
        frame: &mut ::piperine_abi::lens::FunctionFrameLens<'_>,
    ) -> ::core::result::Result<(), ::piperine_abi::device::Fault> {
        let p = frame.read::<f64>(::piperine_abi::shape::index::ReadPosition::at(0u32))?;
        let n = frame.read::<f64>(::piperine_abi::shape::index::ReadPosition::at(1u32))?;
        let r = frame.read::<f64>(::piperine_abi::shape::index::ReadPosition::at(2u32))?;
        let mut i = <f64 as ::core::default::Default>::default();
        let mut gradient = [0.0_f64; 3];
        self.current(p, n, r, &mut i, &mut gradient)?;
        frame.write(::piperine_abi::shape::index::WritePosition::at(0u32), &i)?;
        frame.partials(&gradient)
    }
}
