//! The shape of a cosim device of `McuIo`'s interface (ABI §2, §6), written by hand, and the one difference
//! from it each mismatch device carries (`McuIoDifference`, one per `E0373` cause).
//!
//! The ports, in the field order of `McuIo`: `drive`, `pull`, `sense`, `watch` (`U8` × 64, out, initial 2, 0, 1, 0),
//! `level` (`U8` × 64, in), `edge` (`U32` × 64, in), `adc_sample` (`U8` × 16, out, initial 0), `adc_convert` (`U32` × 16,
//! out, initial 0), `adc_done` and `adc_code` (`U32` × 16, in), `dac_code` (`U32` × 4, out, initial 0), and the single
//! `U8` ports `pads`, `adc_channels`, `dac_channels`, `adc_bits`, `dac_bits`, `brown_out` (in). The params `lookahead` and
//! `watchdog` (`F64`, defaults 1 ms and 10 s), `isolated` and `enforce_limits` (`BOOL`, default 0), all `STRUCTURAL`. The
//! private pins `transient` (`ANALYSIS_TRANSIENT`), `resolution` (`RESOLUTION`) and `serial` (`RECORD_STREAM`,
//! `{ text: TEXT × 256 }`). The events `start` and `wake`; one reaction `run`, `IRREVERSIBLE`, triggered by both, reading
//! `transient`, with a commit site on each `out` port, on `serial` and on `wake` (`REPLACES_PENDING`).

use piperine_abi::layout::{BIT, BYTE, F64};
use piperine_abi::raw::{List, ShapeField, ShapeLayout, Str, leaf};
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{CommitSiteIndex, DiscretePinIndex, ReadPosition};
use piperine_abi::shape::specification::{
    CommitSiteSpecification, ContinuousPinSpecification, DiscretePinFlag, DiscretePinSpecification, EventPinSpecification, Linkage, Read,
    ReactionSpecification,
};

/// The bytes of the `serial` record's text.
pub const SERIAL_CAPACITY: u32 = 256;

static WORD_FIELDS: [ShapeField; 1] = [ShapeField { name: Str::from_static("v"), leaf: leaf::U32, offset: 0, count: 1 }];
/// `{ v: U32 }`: the layout of the ports of counts and codes.
pub static WORD: ShapeLayout = ShapeLayout { size: 4, align: 4, fields: List::from_slice(&WORD_FIELDS) };

static HALF_WORD_FIELDS: [ShapeField; 1] = [ShapeField { name: Str::from_static("v"), leaf: leaf::U16, offset: 0, count: 1 }];
/// `{ v: U16 }`: the layout of `drive` in the device whose layout differs.
pub static HALF_WORD: ShapeLayout = ShapeLayout { size: 2, align: 2, fields: List::from_slice(&HALF_WORD_FIELDS) };

static SINGLE_FIELDS: [ShapeField; 1] = [ShapeField { name: Str::from_static("v"), leaf: leaf::F32, offset: 0, count: 1 }];
/// `{ v: F32 }`: the layout of `lookahead` in the device whose param layout differs.
pub static SINGLE: ShapeLayout = ShapeLayout { size: 4, align: 4, fields: List::from_slice(&SINGLE_FIELDS) };

static SERIAL_FIELDS: [ShapeField; 1] = [ShapeField { name: Str::from_static("text"), leaf: leaf::TEXT, offset: 0, count: SERIAL_CAPACITY }];
/// `{ text: TEXT × 256 }`: one line of serial output (D6).
pub static SERIAL: ShapeLayout = ShapeLayout { size: SERIAL_CAPACITY, align: 1, fields: List::from_slice(&SERIAL_FIELDS) };

/// The one way a mismatch device differs from the device of `McuIo`'s shape; `None` is that device.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum McuIoDifference {
    /// The device of `McuIo`'s shape.
    None,
    /// One port fewer: no `brown_out`.
    PortCount,
    /// `drive` is `U16`, not `U8`.
    Layout,
    /// `drive` has 8 elements, not 64.
    ElementCount,
    /// `drive` starts at 0, not 2.
    InitialValue,
    /// No reaction commits `drive`, an `out` port.
    OutPortNeverCommitted,
    /// The reaction commits `level`, an `in` port.
    InPortCommitted,
    /// The param `lookahead` is named `look_ahead`.
    ParameterName,
    /// The param `lookahead` is `F32`, not `F64`.
    ParameterLayout,
    /// The reaction `run` is not `IRREVERSIBLE`.
    ReactionNotIrreversible,
    /// `brown_out` is a continuous pin, not a discrete one.
    ContinuousPort,
}

impl McuIoDifference {
    /// Every device, the one of `McuIo`'s shape first.
    pub const ALL: [McuIoDifference; 11] = [
        McuIoDifference::None,
        McuIoDifference::PortCount,
        McuIoDifference::Layout,
        McuIoDifference::ElementCount,
        McuIoDifference::InitialValue,
        McuIoDifference::OutPortNeverCommitted,
        McuIoDifference::InPortCommitted,
        McuIoDifference::ParameterName,
        McuIoDifference::ParameterLayout,
        McuIoDifference::ReactionNotIrreversible,
        McuIoDifference::ContinuousPort,
    ];

    /// The name of the device type that carries this difference: the `model` a test names.
    pub const fn device_name(self) -> &'static str {
        match self {
            McuIoDifference::None => "mcu_io",
            McuIoDifference::PortCount => "port_count_differs",
            McuIoDifference::Layout => "layout_differs",
            McuIoDifference::ElementCount => "element_count_differs",
            McuIoDifference::InitialValue => "initial_value_differs",
            McuIoDifference::OutPortNeverCommitted => "out_port_never_committed",
            McuIoDifference::InPortCommitted => "in_port_committed",
            McuIoDifference::ParameterName => "parameter_name_differs",
            McuIoDifference::ParameterLayout => "parameter_layout_differs",
            McuIoDifference::ReactionNotIrreversible => "reaction_not_irreversible",
            McuIoDifference::ContinuousPort => "continuous_port",
        }
    }
}

/// The pins of the shape a reaction reads and commits, by role.
#[derive(Clone, Copy, Debug)]
pub struct McuIoPins {
    /// The read of `transient` in `run`.
    pub transient: ReadPosition,
    /// The commit site on `serial`.
    pub serial: CommitSiteIndex,
}

/// Builds the shape of one device of `McuIo`'s interface with its one difference.
pub struct McuIoShape {
    /// The builder the pins are declared on.
    builder: ShapeBuilder,
    /// The difference this shape carries.
    difference: McuIoDifference,
    /// The ports a reaction commits, in port order, each with the byte size of one element.
    committed: Vec<(DiscretePinIndex, u32)>,
}

impl McuIoShape {
    /// The frozen shape of the device that carries `difference`, with the positions its reaction uses.
    pub fn frozen(difference: McuIoDifference) -> (SharedShape, McuIoPins) {
        let mut shape = McuIoShape { builder: ShapeBuilder::new(), difference, committed: Vec::new() };
        shape.ports();
        shape.parameters();
        let pins = shape.reaction();
        let frozen = shape.builder.freeze().unwrap_or_else(|refused| panic!("the {} shape freezes: {refused}", difference.device_name()));
        (frozen, pins)
    }

    /// The seventeen ports of `McuIo`, as this difference changes them.
    fn ports(&mut self) {
        let drive_layout = if self.difference == McuIoDifference::Layout { &HALF_WORD } else { &BYTE };
        let drive_count = if self.difference == McuIoDifference::ElementCount { 8 } else { 64 };
        let drive_initial: &'static [u8] = match (self.difference, drive_layout.size) {
            (McuIoDifference::InitialValue, _) => &[0],
            (_, 2) => &[2, 0],
            _ => &[2],
        };
        let drive = self.port(0, "drive", drive_layout, drive_count, Some(drive_initial));
        if self.difference != McuIoDifference::OutPortNeverCommitted {
            self.committed.push((drive, drive_layout.size));
        }
        for (position, name, initial) in [(1, "pull", &[0]), (2, "sense", &[1]), (3, "watch", &[0])] {
            let port = self.port(position, name, &BYTE, 64, Some(initial));
            self.committed.push((port, 1));
        }
        let level = self.port(4, "level", &BYTE, 64, None);
        if self.difference == McuIoDifference::InPortCommitted {
            self.committed.push((level, 1));
        }
        self.port(5, "edge", &WORD, 64, None);
        let sample = self.port(6, "adc_sample", &BYTE, 16, Some(&[0]));
        self.committed.push((sample, 1));
        let convert = self.port(7, "adc_convert", &WORD, 16, Some(&[0, 0, 0, 0]));
        self.committed.push((convert, 4));
        self.port(8, "adc_done", &WORD, 16, None);
        self.port(9, "adc_code", &WORD, 16, None);
        let dac = self.port(10, "dac_code", &WORD, 4, Some(&[0, 0, 0, 0]));
        self.committed.push((dac, 4));
        for (position, name) in [(11, "pads"), (12, "adc_channels"), (13, "dac_channels"), (14, "adc_bits"), (15, "dac_bits")] {
            self.port(position, name, &BYTE, 0, None);
        }
        match self.difference {
            McuIoDifference::PortCount => {}
            McuIoDifference::ContinuousPort => {
                self.builder.continuous_pin(ContinuousPinSpecification::new("brown_out", Linkage::port(16)).origin("mcu_io:brown_out"));
            }
            _ => {
                self.port(16, "brown_out", &BYTE, 0, None);
            }
        }
    }

    /// A discrete port at `position`; an element count of 0 is a single value.
    fn port(
        &mut self,
        position: u32,
        name: &'static str,
        layout: &'static ShapeLayout<'static>,
        element_count: u64,
        initial: Option<&'static [u8]>,
    ) -> DiscretePinIndex {
        let mut pin = DiscretePinSpecification::new(name, layout, Linkage::port(position)).origin(name);
        if element_count > 0 {
            pin = pin.element_count(element_count);
        }
        if let Some(bytes) = initial {
            pin = pin.initial_value(bytes);
        }
        self.builder.discrete_pin(pin)
    }

    /// The four params, as this difference changes `lookahead`.
    fn parameters(&mut self) {
        static MILLISECOND: [u8; 8] = 1.0e-3_f64.to_le_bytes();
        static TEN_SECONDS: [u8; 8] = 10.0_f64.to_le_bytes();
        static MILLISECOND_SINGLE: [u8; 4] = 1.0e-3_f32.to_le_bytes();
        static NO: [u8; 1] = [0];
        let ahead: (&'static str, &'static ShapeLayout<'static>, &'static [u8]) = match self.difference {
            McuIoDifference::ParameterName => ("look_ahead", &F64, &MILLISECOND),
            McuIoDifference::ParameterLayout => ("lookahead", &SINGLE, &MILLISECOND_SINGLE),
            _ => ("lookahead", &F64, &MILLISECOND),
        };
        for (name, layout, default) in [ahead, ("watchdog", &F64, &TEN_SECONDS), ("isolated", &BIT, &NO), ("enforce_limits", &BIT, &NO)] {
            self.builder.discrete_pin(
                DiscretePinSpecification::new(name, layout, Linkage::parameter()).origin(name).flag(DiscretePinFlag::Structural).initial_value(default),
            );
        }
    }

    /// The private pins, the events and the reaction `run`.
    fn reaction(&mut self) -> McuIoPins {
        let transient = self.builder.discrete_pin(DiscretePinSpecification::new("transient", &BIT, Linkage::analysis_transient()).origin("transient"));
        self.builder.discrete_pin(DiscretePinSpecification::new("resolution", &F64, Linkage::resolution()).origin("resolution"));
        let serial = self.builder.discrete_pin(
            DiscretePinSpecification::new("serial", &SERIAL, Linkage::private()).origin("serial").flag(DiscretePinFlag::RecordStream),
        );
        let start = self.builder.event_pin(EventPinSpecification::new("start", Linkage::start()).origin("start"));
        let wake = self.builder.event_pin(EventPinSpecification::new("wake", Linkage::private()).origin("wake"));
        let mut run = ReactionSpecification::new("run").origin("run");
        for event in [start, wake] {
            run.triggered_by(event);
        }
        if self.difference != McuIoDifference::ReactionNotIrreversible {
            run.irreversible();
        }
        let transient_read = run.read::<u8>(Read::discrete_pin_value(transient));
        for (port, size) in &self.committed {
            run.commit_site(CommitSiteSpecification::discrete_pin(*port, 0, *size));
        }
        let serial_site = run.commit_site(CommitSiteSpecification::discrete_pin(serial, 0, SERIAL_CAPACITY));
        run.commit_site(CommitSiteSpecification::event_pin(wake).replaces_pending());
        self.builder.reaction(run);
        McuIoPins { transient: transient_read, serial: serial_site }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_device_shape_freezes() {
        for difference in McuIoDifference::ALL {
            let (shape, _) = McuIoShape::frozen(difference);
            let raw = shape.raw();
            let ports = raw.discrete_pins.iter().filter(|pin| pin.linkage.port_position < 17 && pin.linkage.linkage_kind == piperine_abi::raw::linkage_kind::PORT).count()
                + raw.continuous_pins.len();
            let expected = if difference == McuIoDifference::PortCount { 16 } else { 17 };
            assert_eq!(ports, expected, "{}: the ports of McuIo", difference.device_name());
            let irreversible = raw.reactions.iter().all(|reaction| reaction.flags & piperine_abi::raw::reaction_flag::IRREVERSIBLE != 0);
            assert_eq!(irreversible, difference != McuIoDifference::ReactionNotIrreversible, "{}: IRREVERSIBLE", difference.device_name());
        }
    }
}
