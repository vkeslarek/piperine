//! What the owner reads of a device's pins when it binds them: `ShapeView` gives each pin in the vocabulary of the
//! specification, held by table as every binding, seed and host write is keyed: by the pin's place in its table. The
//! owner never reads a raw pin.

use piperine_abi::layout::{F64, NONE};
use piperine_abi::raw::RawShape;
use piperine_abi::shape::index::DiscretePinIndex;
use piperine_abi::shape::specification::{DiscretePinFlag, Linkage, LinkageKind};
use piperine_abi::shape::view::ShapeView;
use piperine_abi::raw::ShapeLayout;
use piperine_digital_solver::pin_tables::PinTables;

/// Which pin table a pin is a row of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BindPinTable {
    /// A continuous pin.
    Continuous,
    /// A discrete pin.
    Discrete,
    /// An event pin.
    Event,
}

/// One pin as the owner binds it.
#[derive(Clone, Debug)]
pub(crate) struct BindPin<'s> {
    /// The pin's name.
    pub name: &'s str,
    /// The unit of the pin; empty when none is given.
    pub unit: &'s str,
    /// The table the pin is in.
    pub table: BindPinTable,
    /// The net the pin is on.
    pub linkage: Linkage,
    /// The layout of the bytes the net holds (an event pin and a continuous pin hold none, or one real).
    pub layout: &'s ShapeLayout<'s>,
    /// The number of elements of an array pin; 0 for one carrier.
    pub element_count: u64,
    /// The `discrete_pin_flag::*` bits set.
    pub flags: u32,
    /// What the net holds when an analysis starts from initial values.
    pub initial_value: Option<&'s [u8]>,
    /// Where Newton starts a continuous pin, and the hold of an operating point.
    pub hold_potential: Option<f64>,
    /// The absolute tolerance on a node.
    pub potential_tolerance: Option<f64>,
    /// The absolute tolerance on a branch unknown.
    pub flow_tolerance: Option<f64>,
}

impl BindPin<'_> {
    /// Whether the pin has `flag` set.
    pub fn has(&self, flag: DiscretePinFlag) -> bool {
        self.flags & flag.bit() != 0
    }

    /// Whether the pin is a parameter the host writes by name.
    pub fn is_parameter(&self) -> bool {
        self.linkage.kind() == LinkageKind::Parameter
    }

    /// Whether the net may be left open.
    pub fn is_optional(&self) -> bool {
        self.linkage.is_optional()
    }
}

/// The pins of one shape, by table.
#[derive(Clone, Debug)]
pub(crate) struct BindShapePins<'s> {
    /// The pins, by table.
    pins: PinTables<BindPin<'s>>,
}

impl<'s> BindShapePins<'s> {
    /// Reads the pins of `shape` through the view; the refusal names the entry the vocabulary has no word for.
    pub fn of(shape: &'s RawShape<'s>) -> Result<Self, String> {
        let view = ShapeView::of(shape).map_err(|refused| refused.to_string())?;
        let continuous = view.continuous_pins().map(|(_, pin)| Self::continuous(pin)).collect();
        let discrete = view.discrete_pins().map(|(_, pin)| Self::discrete(pin)).collect();
        let event = view.event_pins().map(|(_, pin)| Self::event(pin)).collect();
        Ok(Self { pins: PinTables { continuous, discrete, event } })
    }

    /// A continuous pin.
    fn continuous(pin: &piperine_abi::shape::specification::ContinuousPinSpecification<'s>) -> BindPin<'s> {
        BindPin {
            name: pin.name,
            table: BindPinTable::Continuous,
            unit: pin.unit,
            linkage: pin.linkage,
            layout: &F64,
            element_count: 0,
            flags: 0,
            initial_value: None,
            hold_potential: pin.hold_potential,
            potential_tolerance: pin.potential_tolerance,
            flow_tolerance: pin.flow_tolerance,
        }
    }

    /// A discrete pin.
    fn discrete(pin: &piperine_abi::shape::specification::DiscretePinSpecification<'s>) -> BindPin<'s> {
        BindPin {
            name: pin.name,
            table: BindPinTable::Discrete,
            unit: pin.unit,
            linkage: pin.linkage,
            layout: pin.layout,
            element_count: pin.element_count.unwrap_or(0),
            flags: pin.flags,
            initial_value: pin.initial_value,
            hold_potential: None,
            potential_tolerance: None,
            flow_tolerance: None,
        }
    }

    /// An event pin: no bytes.
    fn event(pin: &piperine_abi::shape::specification::EventPinSpecification<'s>) -> BindPin<'s> {
        BindPin {
            name: pin.name,
            table: BindPinTable::Event,
            unit: "",
            linkage: pin.linkage,
            layout: &NONE,
            element_count: 0,
            flags: 0,
            initial_value: None,
            hold_potential: None,
            potential_tolerance: None,
            flow_tolerance: None,
        }
    }

    /// The pins, by table.
    pub fn pins(&self) -> &PinTables<BindPin<'s>> {
        &self.pins
    }

    /// The parameter pin named `name` and its row in the discrete table, the only table that holds a parameter.
    pub fn parameter(&self, name: &str) -> Option<(DiscretePinIndex, &BindPin<'s>)> {
        let found = self.pins.discrete.iter().enumerate().find(|(_, pin)| pin.is_parameter() && pin.name == name);
        found.map(|(row, pin)| (DiscretePinIndex::at(row as u32), pin))
    }

    /// The names of the parameter pins, in order.
    pub fn parameter_names(&self) -> Vec<&'s str> {
        self.pins.discrete.iter().filter(|pin| pin.is_parameter()).map(|pin| pin.name).collect()
    }
}
