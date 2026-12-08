//! `TwinPair` and `TwinCatalogue`: a macro-authored device beside its hand-written fixture, and the six of them.

use piperine_abi::caller::DeviceHandle;
use piperine_abi::device::DeviceImplementation;
use piperine_abi::raw::RawDeviceType;
use piperine_device_fixtures::circuit::{Capacitor, Diode, Resistor};
use piperine_device_fixtures::digital::DataFlipFlop;
use piperine_device_fixtures::mixed_design::{BitDigitalToAnalog, Comparator};
use piperine_device_fixtures::partials::PartialsCheck;

use crate::answers::TwinAnswers;
use crate::capacitor::CapacitorTwin;
use crate::comparator::ComparatorTwin;
use crate::converter::ConverterTwin;
use crate::diode::DiodeTwin;
use crate::flip_flop::FlipFlopTwin;
use crate::origin::OriginReading;
use crate::projection::ShapeProjection;
use crate::resistor::ResistorTwin;

/// A device written with the attributes beside the fixture it twins.
pub struct TwinPair {
    /// The name of the device in the corpus.
    pub name: &'static str,
    /// The device written with the attributes.
    twin: &'static RawDeviceType,
    /// The hand-written fixture.
    fixture: &'static RawDeviceType,
    /// The file of the twin in `tests/twins`, without the extension.
    pub source: &'static str,
}

impl TwinPair {
    /// The pair of the device type `D` written with the attributes and the hand-written `fixture`.
    pub fn of<D: DeviceImplementation>(name: &'static str, source: &'static str, fixture: &'static RawDeviceType) -> Self {
        let twin: &'static RawDeviceType = Box::leak(Box::new(RawDeviceType::implemented_by::<D>(name)));
        Self { name, twin, fixture, source }
    }

    /// An instance of `module` at its default values.
    fn instance(module: &'static RawDeviceType, name: &str) -> DeviceHandle {
        DeviceHandle::create(module, &[]).unwrap_or_else(|error| panic!("create {name}: {error}"))
    }

    /// The projection of the twin's shape.
    pub fn twin_shape(&self) -> Vec<String> {
        ShapeProjection::of(Self::instance(self.twin, self.name).shape())
    }

    /// The projection of the fixture's shape.
    pub fn fixture_shape(&self) -> Vec<String> {
        ShapeProjection::of(Self::instance(self.fixture, self.name).shape())
    }

    /// The origin of each entry of the twin's shape, read against the twin's source.
    pub fn twin_origins(&self) -> Vec<OriginReading> {
        OriginReading::of_the_entries(Self::instance(self.twin, self.name).shape(), self.source)
    }

    /// What the twin answers.
    pub fn twin_answers(&self) -> Vec<String> {
        TwinAnswers::of(&mut Self::instance(self.twin, self.name))
    }

    /// What the fixture answers.
    pub fn fixture_answers(&self) -> Vec<String> {
        TwinAnswers::of(&mut Self::instance(self.fixture, self.name))
    }

    /// The twin's functions pass the partials verifier.
    pub fn verify_partials(&self) {
        PartialsCheck::verify_every_function(self.name, self.twin);
    }
}

/// The twins of the corpus.
pub struct TwinCatalogue;

impl TwinCatalogue {
    /// Every twin: the three analog devices, then the digital and mixed ones.
    pub fn all() -> Vec<TwinPair> {
        vec![
            TwinPair::of::<ResistorTwin>("R", "resistor", Resistor::module()),
            TwinPair::of::<CapacitorTwin>("C", "capacitor", Capacitor::module()),
            TwinPair::of::<DiodeTwin>("D", "diode", Diode::module()),
            TwinPair::of::<FlipFlopTwin>("dff", "flip_flop", DataFlipFlop::module()),
            TwinPair::of::<ComparatorTwin>("Comparator", "comparator", Comparator::module()),
            TwinPair::of::<ConverterTwin>("Dac", "converter", BitDigitalToAnalog::module()),
        ]
    }
}
