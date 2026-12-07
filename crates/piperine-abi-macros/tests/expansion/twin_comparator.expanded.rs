/// The comparator of the corpus, its shape and its code declared by attribute.
pub struct ComparatorTwin;
/// Where each entry of the comparator's shape is.
pub struct ComparatorTables {
    positive_input: ContinuousPinIndex,
    negative_input: ContinuousPinIndex,
    output: DiscretePinIndex,
    rising_event: EventPinIndex,
    falling_event: EventPinIndex,
    rising: CrossingIndex,
    falling: CrossingIndex,
}
impl ComparatorTables {
    /// Adds the entry of each field to `shape`, in field order, and returns where each one is.
    pub fn declare(shape: &mut ::piperine_abi::shape::builder::ShapeBuilder) -> Self {
        let positive_input = shape
            .continuous_pin(
                ::piperine_abi::shape::specification::ContinuousPinSpecification::new(
                        "inp",
                        ::piperine_abi::shape::specification::Linkage::port(0),
                    )
                    .origin(::core::concat!(::core::file!(), ":", "16", ":", "5")),
            );
        let negative_input = shape
            .continuous_pin(
                ::piperine_abi::shape::specification::ContinuousPinSpecification::new(
                        "inn",
                        ::piperine_abi::shape::specification::Linkage::port(1),
                    )
                    .origin(::core::concat!(::core::file!(), ":", "18", ":", "5")),
            );
        let output = shape
            .discrete_pin(
                ::piperine_abi::shape::specification::DiscretePinSpecification::new(
                        "out",
                        &BIT,
                        ::piperine_abi::shape::specification::Linkage::port(2),
                    )
                    .origin(::core::concat!(::core::file!(), ":", "20", ":", "5"))
                    .initial_value(
                        ::piperine_abi::raw::PlainOldData::as_bytes(&const { LOW }),
                    ),
            );
        let rising_event = shape
            .event_pin(
                ::piperine_abi::shape::specification::EventPinSpecification::new(
                        "up",
                        ::piperine_abi::shape::specification::Linkage::private(),
                    )
                    .origin(::core::concat!(::core::file!(), ":", "22", ":", "5")),
            );
        let falling_event = shape
            .event_pin(
                ::piperine_abi::shape::specification::EventPinSpecification::new(
                        "down",
                        ::piperine_abi::shape::specification::Linkage::private(),
                    )
                    .origin(::core::concat!(::core::file!(), ":", "24", ":", "5")),
            );
        let rising = shape
            .crossing(
                ::piperine_abi::shape::specification::CrossingSpecification::new(
                        "up",
                        rising_event,
                    )
                    .origin(::core::concat!(::core::file!(), ":", "26", ":", "5")),
            );
        let falling = shape
            .crossing(
                ::piperine_abi::shape::specification::CrossingSpecification::new(
                        "down",
                        falling_event,
                    )
                    .origin(::core::concat!(::core::file!(), ":", "28", ":", "5")),
            );
        Self {
            positive_input,
            negative_input,
            output,
            rising_event,
            falling_event,
            rising,
            falling,
        }
    }
}
impl ComparatorTwin {
    /// The error of the inputs, which crosses zero upward as `rising` and downward as `falling`.
    fn error(
        &self,
        positive: f64,
        negative: f64,
        upward: &mut f64,
        downward: &mut f64,
        upward_gradient: &mut [f64; 2],
        downward_gradient: &mut [f64; 2],
    ) -> Result<(), Fault> {
        let difference = positive - negative;
        *upward = difference;
        *downward = -difference;
        *upward_gradient = [1.0, -1.0];
        *downward_gradient = [-1.0, 1.0];
        Ok(())
    }
    /// What `error` reads, writes and differentiates.
    fn error_specification(
        tables: &ComparatorTables,
    ) -> ::piperine_abi::shape::specification::FunctionSpecification<'static> {
        let mut specification = ::piperine_abi::shape::specification::FunctionSpecification::new(
                "e",
            )
            .origin(::core::concat!(::core::file!(), ":", "38", ":", "8"));
        let positive = specification
            .read::<
                f64,
            >(
                ::piperine_abi::shape::specification::Read::continuous_pin_value(
                    tables.positive_input,
                ),
            );
        let negative = specification
            .read::<
                f64,
            >(
                ::piperine_abi::shape::specification::Read::continuous_pin_value(
                    tables.negative_input,
                ),
            );
        let upward = specification
            .write::<
                f64,
            >(
                ::piperine_abi::shape::specification::Write::crossing_value(
                    tables.rising,
                ),
            );
        let downward = specification
            .write::<
                f64,
            >(
                ::piperine_abi::shape::specification::Write::crossing_value(
                    tables.falling,
                ),
            );
        specification.partial(upward, positive);
        specification.partial(upward, negative);
        specification.partial(downward, positive);
        specification.partial(downward, negative);
        specification
    }
    /// Unpacks the frame of `error`, calls it and stores its results.
    fn error_from_frame(
        &self,
        frame: &mut ::piperine_abi::lens::FunctionFrameLens<'_>,
    ) -> ::core::result::Result<(), ::piperine_abi::device::Fault> {
        let positive = frame
            .read::<f64>(::piperine_abi::shape::index::ReadPosition::at(0u32))?;
        let negative = frame
            .read::<f64>(::piperine_abi::shape::index::ReadPosition::at(1u32))?;
        let mut upward = <f64 as ::core::default::Default>::default();
        let mut downward = <f64 as ::core::default::Default>::default();
        let mut upward_gradient = [0.0_f64; 2];
        let mut downward_gradient = [0.0_f64; 2];
        self.error(
            positive,
            negative,
            &mut upward,
            &mut downward,
            &mut upward_gradient,
            &mut downward_gradient,
        )?;
        frame.write(::piperine_abi::shape::index::WritePosition::at(0u32), &upward)?;
        frame.write(::piperine_abi::shape::index::WritePosition::at(1u32), &downward)?;
        for (index, value) in upward_gradient.into_iter().enumerate() {
            frame.partial(0usize + index, value)?;
        }
        for (index, value) in downward_gradient.into_iter().enumerate() {
            frame.partial(0usize + (2) + index, value)?;
        }
        ::core::result::Result::Ok(())
    }
    /// Drives the output high when the error crosses upward.
    fn up(&self, output: CommitSiteHandle<'_, '_>) -> Result<ReactionOutcome, Fault> {
        output.commit(&HIGH, 0.0)?;
        Ok(ReactionOutcome::Continue)
    }
    /// What `up` is triggered by, reads and commits to.
    fn up_specification(
        tables: &ComparatorTables,
    ) -> ::piperine_abi::shape::specification::ReactionSpecification<'static> {
        let mut specification = ::piperine_abi::shape::specification::ReactionSpecification::new(
                "up",
            )
            .origin(::core::concat!(::core::file!(), ":", "57", ":", "8"));
        specification.triggered_by(tables.rising_event);
        specification
            .commit_site(
                ::piperine_abi::shape::specification::CommitSiteSpecification::new(
                    ::piperine_abi::shape::specification::Write::discrete_pin_value(
                        tables.output,
                    ),
                    0,
                    1,
                ),
            );
        specification
    }
    /// Unpacks the frame of `up` and calls it.
    fn up_from_frame(
        &self,
        frame: &mut ::piperine_abi::lens::ReactionFrameLens<'_>,
    ) -> ::core::result::Result<
        ::piperine_abi::device::ReactionOutcome,
        ::piperine_abi::device::Fault,
    > {
        let output = frame
            .commit_site(::piperine_abi::shape::index::CommitSiteIndex::at(0u32));
        self.up(output)
    }
    /// Drives the output low when the error crosses downward.
    fn down(&self, output: CommitSiteHandle<'_, '_>) -> Result<ReactionOutcome, Fault> {
        output.commit(&LOW, 0.0)?;
        Ok(ReactionOutcome::Continue)
    }
    /// What `down` is triggered by, reads and commits to.
    fn down_specification(
        tables: &ComparatorTables,
    ) -> ::piperine_abi::shape::specification::ReactionSpecification<'static> {
        let mut specification = ::piperine_abi::shape::specification::ReactionSpecification::new(
                "down",
            )
            .origin(::core::concat!(::core::file!(), ":", "67", ":", "8"));
        specification.triggered_by(tables.falling_event);
        specification
            .commit_site(
                ::piperine_abi::shape::specification::CommitSiteSpecification::new(
                    ::piperine_abi::shape::specification::Write::discrete_pin_value(
                        tables.output,
                    ),
                    0,
                    1,
                ),
            );
        specification
    }
    /// Unpacks the frame of `down` and calls it.
    fn down_from_frame(
        &self,
        frame: &mut ::piperine_abi::lens::ReactionFrameLens<'_>,
    ) -> ::core::result::Result<
        ::piperine_abi::device::ReactionOutcome,
        ::piperine_abi::device::Fault,
    > {
        let output = frame
            .commit_site(::piperine_abi::shape::index::CommitSiteIndex::at(0u32));
        self.down(output)
    }
    /// The position of `error` in the functions of the shape.
    const ERROR: ::piperine_abi::shape::index::FunctionIndex = ::piperine_abi::shape::index::FunctionIndex::at(
        0u32,
    );
    /// The position of `up` in the reactions of the shape.
    const UP: ::piperine_abi::shape::index::ReactionIndex = ::piperine_abi::shape::index::ReactionIndex::at(
        0u32,
    );
    /// The position of `down` in the reactions of the shape.
    const DOWN: ::piperine_abi::shape::index::ReactionIndex = ::piperine_abi::shape::index::ReactionIndex::at(
        1u32,
    );
    /// Adds the code of the device to `shape`.
    fn declare_code(
        shape: &mut ::piperine_abi::shape::builder::ShapeBuilder,
        tables: &ComparatorTables,
    ) {
        shape.function(Self::error_specification(tables));
        shape.reaction(Self::up_specification(tables));
        shape.reaction(Self::down_specification(tables));
    }
    /// Runs the function at `function`; an index that names none is a fault.
    fn evaluate_function(
        &self,
        function: ::piperine_abi::shape::index::FunctionIndex,
        frame: &mut ::piperine_abi::lens::FunctionFrameLens<'_>,
    ) -> ::core::result::Result<(), ::piperine_abi::device::Fault> {
        match function {
            Self::ERROR => self.error_from_frame(frame),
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
            Self::UP => self.up_from_frame(frame),
            Self::DOWN => self.down_from_frame(frame),
            other => {
                ::core::result::Result::Err(
                    ::piperine_abi::device::Fault::unknown_reaction(other),
                )
            }
        }
    }
}
