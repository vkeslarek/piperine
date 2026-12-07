//! What the owner reads of a device's pins when it binds them: `ShapeView` gives each pin in the vocabulary of the
//! specification, `PresentNumbering` gives it the present index every binding, seed and host write is keyed by. The
//! owner never reads a raw pin.

use piperine_abi::layout::{F64, NONE};
use piperine_abi::raw::RawShape;
use piperine_abi::shape::present_numbering::PinRow;
use piperine_abi::shape::specification::{DiscretePinFlag, Linkage, LinkageKind};
use piperine_abi::shape::view::ShapeView;
use piperine_abi::raw::ShapeLayout;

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

/// The pins of one shape, in present order.
#[derive(Clone, Debug)]
pub(crate) struct BindShapePins<'s> {
    /// The pins, by present index.
    pins: Vec<BindPin<'s>>,
}

impl<'s> BindShapePins<'s> {
    /// Reads the pins of `shape` through the view; the refusal names the entry the vocabulary has no word for.
    pub fn of(shape: &'s RawShape<'s>) -> Result<Self, String> {
        let view = ShapeView::of(shape).map_err(|refused| refused.to_string())?;
        let continuous: Vec<_> = view.continuous_pins().map(|(_, pin)| pin.clone()).collect();
        let discrete: Vec<_> = view.discrete_pins().map(|(_, pin)| pin.clone()).collect();
        let event: Vec<_> = view.event_pins().map(|(_, pin)| pin.clone()).collect();
        let mut pins = Vec::new();
        for present in 0..(continuous.len() + discrete.len() + event.len()) as u32 {
            let row = view.numbering().row(present).ok_or_else(|| format!("pin {present} is outside its shape"))?;
            pins.push(match row {
                PinRow::Continuous(index) => Self::continuous(&continuous[index.position() as usize]),
                PinRow::Discrete(index) => Self::discrete(&discrete[index.position() as usize]),
                PinRow::Event(index) => Self::event(&event[index.position() as usize]),
            });
        }
        Ok(Self { pins })
    }

    /// A continuous pin.
    fn continuous(pin: &piperine_abi::shape::specification::ContinuousPinSpecification<'s>) -> BindPin<'s> {
        BindPin {
            name: pin.name,
            table: BindPinTable::Continuous,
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

    /// The pins, by present index.
    pub fn pins(&self) -> &[BindPin<'s>] {
        &self.pins
    }

    /// The parameter pin named `name` and its present index.
    pub fn parameter(&self, name: &str) -> Option<(usize, &BindPin<'s>)> {
        self.pins.iter().enumerate().find(|(_, pin)| pin.is_parameter() && pin.name == name)
    }

    /// The names of the parameter pins, in order.
    pub fn parameter_names(&self) -> Vec<&'s str> {
        self.pins.iter().filter(|pin| pin.is_parameter()).map(|pin| pin.name).collect()
    }
}
