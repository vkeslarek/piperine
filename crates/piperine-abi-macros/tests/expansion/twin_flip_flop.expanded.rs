/// The D flip-flop of the corpus, its shape and its code declared by attribute.
pub struct FlipFlopTwin;
/// Where each entry of the flip-flop's shape is.
pub struct FlipFlopTables {
    clock: DiscretePinIndex,
    data: DiscretePinIndex,
    stored: DiscretePinIndex,
    rise: EventPinIndex,
}
impl FlipFlopTables {
    /// Adds the entry of each field to `shape`, in field order, and returns where each one is.
    pub fn declare(shape: &mut ::piperine_abi::shape::builder::ShapeBuilder) -> Self {
        let clock = shape
            .discrete_pin(
                ::piperine_abi::shape::specification::DiscretePinSpecification::new(
                        "clk",
                        &BIT,
                        ::piperine_abi::shape::specification::Linkage::port(0),
                    )
                    .origin(::core::concat!(::core::file!(), ":", "16", ":", "5")),
            );
        let data = shape
            .discrete_pin(
                ::piperine_abi::shape::specification::DiscretePinSpecification::new(
                        "d",
                        &BIT,
                        ::piperine_abi::shape::specification::Linkage::port(1),
                    )
                    .origin(::core::concat!(::core::file!(), ":", "18", ":", "5")),
            );
        let stored = shape
            .discrete_pin(
                ::piperine_abi::shape::specification::DiscretePinSpecification::new(
                        "q",
                        &BIT,
                        ::piperine_abi::shape::specification::Linkage::port(2),
                    )
                    .origin(::core::concat!(::core::file!(), ":", "20", ":", "5"))
                    .initial_value(
                        ::piperine_abi::raw::PlainOldData::as_bytes(&const { LOW }),
                    ),
            );
        let rise = shape
            .event_pin(
                ::piperine_abi::shape::specification::EventPinSpecification::new(
                        "rise",
                        ::piperine_abi::shape::specification::Linkage::private(),
                    )
                    .origin(::core::concat!(::core::file!(), ":", "22", ":", "5")),
            );
        Self { clock, data, stored, rise }
    }
}
impl FlipFlopTwin {
    /// Fires `rise` when the clock goes from low to high.
    fn sense_edge(
        &self,
        now: u8,
        previous: u8,
        changed: u8,
        fired: &mut u8,
    ) -> Result<(), Fault> {
        *fired = u8::from(changed == 1 && now == 1 && previous == 0);
        Ok(())
    }
    /// What `sense_edge` reads, writes and differentiates.
    fn sense_edge_specification(
        tables: &FlipFlopTables,
    ) -> ::piperine_abi::shape::specification::FunctionSpecification<'static> {
        let mut specification = ::piperine_abi::shape::specification::FunctionSpecification::new(
                "rise",
            )
            .origin(::core::concat!(::core::file!(), ":", "32", ":", "8"));
        specification
            .read::<
                u8,
            >(
                ::piperine_abi::shape::specification::Read::discrete_pin_value(
                    tables.clock,
                ),
            );
        specification
            .read::<
                u8,
            >(
                ::piperine_abi::shape::specification::Read::discrete_pin_previous(
                    tables.clock,
                ),
            );
        specification
            .read::<
                u8,
            >(
                ::piperine_abi::shape::specification::Read::discrete_pin_changed(
                    tables.clock,
                ),
            );
        specification
            .write::<
                u8,
            >(::piperine_abi::shape::specification::Write::event_pin_fired(tables.rise));
        specification
    }
    /// Unpacks the frame of `sense_edge`, calls it and stores its results.
    fn sense_edge_from_frame(
        &self,
        frame: &mut ::piperine_abi::lens::FunctionFrameLens<'_>,
    ) -> ::core::result::Result<(), ::piperine_abi::device::Fault> {
        let now = frame
            .read::<u8>(::piperine_abi::shape::index::ReadPosition::at(0u32))?;
        let previous = frame
            .read::<u8>(::piperine_abi::shape::index::ReadPosition::at(1u32))?;
        let changed = frame
            .read::<u8>(::piperine_abi::shape::index::ReadPosition::at(2u32))?;
        let mut fired = <u8 as ::core::default::Default>::default();
        self.sense_edge(now, previous, changed, &mut fired)?;
        frame.write(::piperine_abi::shape::index::WritePosition::at(0u32), &fired)?;
        ::core::result::Result::Ok(())
    }
    /// Stores the data on the rising edge, with no delay.
    fn sample(
        &self,
        data: u8,
        stored: CommitSiteHandle<'_, '_>,
    ) -> Result<ReactionOutcome, Fault> {
        stored.commit(&data, 0.0)?;
        Ok(ReactionOutcome::Continue)
    }
    /// What `sample` is triggered by, reads and commits to.
    fn sample_specification(
        tables: &FlipFlopTables,
    ) -> ::piperine_abi::shape::specification::ReactionSpecification<'static> {
        let mut specification = ::piperine_abi::shape::specification::ReactionSpecification::new(
                "sample",
            )
            .origin(::core::concat!(::core::file!(), ":", "45", ":", "8"));
        specification.triggered_by(tables.rise);
        specification
            .read::<
                u8,
            >(
                ::piperine_abi::shape::specification::Read::discrete_pin_value(
                    tables.data,
                ),
            );
        specification
            .commit_site(
                ::piperine_abi::shape::specification::CommitSiteSpecification::new(
                    ::piperine_abi::shape::specification::Write::discrete_pin_value(
                        tables.stored,
                    ),
                    0,
                    1,
                ),
            );
        specification
    }
    /// Unpacks the frame of `sample` and calls it.
    fn sample_from_frame(
        &self,
        frame: &mut ::piperine_abi::lens::ReactionFrameLens<'_>,
    ) -> ::core::result::Result<
        ::piperine_abi::device::ReactionOutcome,
        ::piperine_abi::device::Fault,
    > {
        let data = frame
            .read::<u8>(::piperine_abi::shape::index::ReadPosition::at(0u32))?;
        let stored = frame
            .commit_site(::piperine_abi::shape::index::CommitSiteIndex::at(0u32));
        self.sample(data, stored)
    }
    /// The position of `sense_edge` in the functions of the shape.
    const SENSE_EDGE: ::piperine_abi::shape::index::FunctionIndex = ::piperine_abi::shape::index::FunctionIndex::at(
        0u32,
    );
    /// The position of `sample` in the reactions of the shape.
    const SAMPLE: ::piperine_abi::shape::index::ReactionIndex = ::piperine_abi::shape::index::ReactionIndex::at(
        0u32,
    );
    /// Adds the code of the device to `shape`.
    fn declare_code(
        shape: &mut ::piperine_abi::shape::builder::ShapeBuilder,
        tables: &FlipFlopTables,
    ) {
        shape.function(Self::sense_edge_specification(tables));
        shape.reaction(Self::sample_specification(tables));
    }
    /// Runs the function at `function`; an index that names none is a fault.
    fn evaluate_function(
        &self,
        function: ::piperine_abi::shape::index::FunctionIndex,
        frame: &mut ::piperine_abi::lens::FunctionFrameLens<'_>,
    ) -> ::core::result::Result<(), ::piperine_abi::device::Fault> {
        match function {
            Self::SENSE_EDGE => self.sense_edge_from_frame(frame),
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
            Self::SAMPLE => self.sample_from_frame(frame),
            other => {
                ::core::result::Result::Err(
                    ::piperine_abi::device::Fault::unknown_reaction(other),
                )
            }
        }
    }
}
