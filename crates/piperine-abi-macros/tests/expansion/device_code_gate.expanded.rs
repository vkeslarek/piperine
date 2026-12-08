impl Gate {
    /// The level of the inputs.
    fn level(&self, a: u8, y: &mut u8) -> Result<(), Fault> {
        *y = a;
        Ok(())
    }
    /// What `level` reads, writes and differentiates.
    fn level_specification(
        tables: &GateTables,
    ) -> ::piperine_abi::shape::specification::FunctionSpecification<'static> {
        let mut specification = ::piperine_abi::shape::specification::FunctionSpecification::new(
                "level",
            )
            .origin(::core::concat!(::core::file!(), ":", "5", ":", "16"));
        specification
            .read::<
                u8,
            >(::piperine_abi::shape::specification::Read::discrete_pin_value(tables.a));
        specification
            .write::<
                u8,
            >(::piperine_abi::shape::specification::Write::discrete_pin_value(tables.y));
        specification
    }
    /// Unpacks the frame of `level`, calls it and stores its results.
    fn level_from_frame(
        &self,
        frame: &mut ::piperine_abi::lens::FunctionFrameLens<'_>,
    ) -> ::core::result::Result<(), ::piperine_abi::device::Fault> {
        let a = frame.read::<u8>(::piperine_abi::shape::index::ReadPosition::at(0u32))?;
        let mut y = <u8 as ::core::default::Default>::default();
        self.level(a, &mut y)?;
        frame.write(::piperine_abi::shape::index::WritePosition::at(0u32), &y)?;
        ::core::result::Result::Ok(())
    }
    /// A constant that is no code.
    const WIDTH: usize = 1;
    fn change(&self, changed: u8, rise: &mut u8) -> Result<(), Fault> {
        *rise = changed;
        Ok(())
    }
    /// What `change` reads, writes and differentiates.
    fn change_specification(
        tables: &GateTables,
    ) -> ::piperine_abi::shape::specification::FunctionSpecification<'static> {
        let mut specification = ::piperine_abi::shape::specification::FunctionSpecification::new(
                "edge",
            )
            .origin(::core::concat!(::core::file!(), ":", "18", ":", "16"));
        specification
            .read::<
                u8,
            >(
                ::piperine_abi::shape::specification::Read::discrete_pin_changed(
                    tables.a,
                ),
            );
        specification
            .write::<
                u8,
            >(::piperine_abi::shape::specification::Write::event_pin_fired(tables.rise));
        specification
    }
    /// Unpacks the frame of `change`, calls it and stores its results.
    fn change_from_frame(
        &self,
        frame: &mut ::piperine_abi::lens::FunctionFrameLens<'_>,
    ) -> ::core::result::Result<(), ::piperine_abi::device::Fault> {
        let changed = frame
            .read::<u8>(::piperine_abi::shape::index::ReadPosition::at(0u32))?;
        let mut rise = <u8 as ::core::default::Default>::default();
        self.change(changed, &mut rise)?;
        frame.write(::piperine_abi::shape::index::WritePosition::at(0u32), &rise)?;
        ::core::result::Result::Ok(())
    }
    /// Counts the rising edges.
    fn count(
        &self,
        a: u8,
        y: CommitSiteHandle<'_, '_>,
    ) -> Result<ReactionOutcome, Fault> {
        y.commit(&a, 0.0)?;
        Ok(ReactionOutcome::Continue)
    }
    /// What `count` is triggered by, reads and commits to.
    fn count_specification(
        tables: &GateTables,
    ) -> ::piperine_abi::shape::specification::ReactionSpecification<'static> {
        let mut specification = ::piperine_abi::shape::specification::ReactionSpecification::new(
                "count",
            )
            .origin(::core::concat!(::core::file!(), ":", "29", ":", "16"));
        specification.triggered_by(tables.rise);
        specification
            .read::<
                u8,
            >(::piperine_abi::shape::specification::Read::discrete_pin_value(tables.a));
        specification
            .commit_site(
                ::piperine_abi::shape::specification::CommitSiteSpecification::new(
                    ::piperine_abi::shape::specification::Write::discrete_pin_value(
                        tables.y,
                    ),
                    0,
                    1,
                ),
            );
        specification
    }
    /// Unpacks the frame of `count` and calls it.
    fn count_from_frame(
        &self,
        frame: &mut ::piperine_abi::lens::ReactionFrameLens<'_>,
    ) -> ::core::result::Result<
        ::piperine_abi::device::ReactionOutcome,
        ::piperine_abi::device::Fault,
    > {
        let a = frame.read::<u8>(::piperine_abi::shape::index::ReadPosition::at(0u32))?;
        let y = frame
            .commit_site(::piperine_abi::shape::index::CommitSiteIndex::at(0u32));
        self.count(a, y)
    }
    /// The position of `level` in the functions of the shape.
    const LEVEL: ::piperine_abi::shape::index::FunctionIndex = ::piperine_abi::shape::index::FunctionIndex::at(
        0u32,
    );
    /// The position of `change` in the functions of the shape.
    const CHANGE: ::piperine_abi::shape::index::FunctionIndex = ::piperine_abi::shape::index::FunctionIndex::at(
        1u32,
    );
    /// The position of `count` in the reactions of the shape.
    const COUNT: ::piperine_abi::shape::index::ReactionIndex = ::piperine_abi::shape::index::ReactionIndex::at(
        0u32,
    );
    /// Adds the code of the device to `shape`.
    fn declare_code(
        shape: &mut ::piperine_abi::shape::builder::ShapeBuilder,
        tables: &GateTables,
    ) {
        shape.function(Self::level_specification(tables));
        shape.function(Self::change_specification(tables));
        shape.reaction(Self::count_specification(tables));
    }
    /// Runs the function at `function`; an index that names none is a fault.
    fn evaluate_function(
        &self,
        function: ::piperine_abi::shape::index::FunctionIndex,
        frame: &mut ::piperine_abi::lens::FunctionFrameLens<'_>,
    ) -> ::core::result::Result<(), ::piperine_abi::device::Fault> {
        match function {
            Self::LEVEL => self.level_from_frame(frame),
            Self::CHANGE => self.change_from_frame(frame),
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
            Self::COUNT => self.count_from_frame(frame),
            other => {
                ::core::result::Result::Err(
                    ::piperine_abi::device::Fault::unknown_reaction(other),
                )
            }
        }
    }
}
