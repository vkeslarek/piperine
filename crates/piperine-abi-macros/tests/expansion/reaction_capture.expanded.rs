impl FlipFlop {
    /// Captures `d` into `q` on the rising edge of the clock.
    fn capture(
        &self,
        d: u8,
        q: CommitSiteHandle<'_, '_>,
    ) -> Result<ReactionOutcome, Fault> {
        q.commit(&d, 0.0)?;
        Ok(ReactionOutcome::Continue)
    }
    /// What `capture` is triggered by, reads and commits to.
    fn capture_specification() -> ::piperine_abi::shape::specification::ReactionSpecification<
        'static,
    > {
        let mut specification = ::piperine_abi::shape::specification::ReactionSpecification::new(
                "capture",
            )
            .origin(::core::concat!(::core::file!(), ":", "3", ":", "12"));
        specification.triggered_by(Self::RISE);
        specification.irreversible();
        specification
            .read::<
                u8,
            >(::piperine_abi::shape::specification::Read::discrete_pin_value(Self::D));
        specification
            .commit_site(
                ::piperine_abi::shape::specification::CommitSiteSpecification::new(
                        ::piperine_abi::shape::specification::Write::discrete_pin_value(
                            Self::Q,
                        ),
                        0,
                        1,
                    )
                    .replaces_pending()
                    .minimum_delay(Self::LEAST),
            );
        specification
    }
    /// Unpacks the frame of `capture` and calls it.
    fn capture_from_frame(
        &self,
        frame: &mut ::piperine_abi::lens::ReactionFrameLens<'_>,
    ) -> ::core::result::Result<
        ::piperine_abi::device::ReactionOutcome,
        ::piperine_abi::device::Fault,
    > {
        let d = frame.read::<u8>(::piperine_abi::shape::index::ReadPosition::at(0u32))?;
        let q = frame
            .commit_site(::piperine_abi::shape::index::CommitSiteIndex::at(0u32));
        self.capture(d, q)
    }
}
