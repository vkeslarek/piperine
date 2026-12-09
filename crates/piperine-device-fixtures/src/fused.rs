//! Hand-written fused units (design.md §8.2, §8.5): a device with the pins a fused domain's unit has (`registers` with
//! its commit mask, `derived`, `fault`, `trigger`), and the engine's table of it. Each stands for a small domain of
//! members whose nets are slices of its state, so the engine's handling of a unit is tested without a compiled design.

use std::sync::OnceLock;

use piperine_abi::caller::DeviceHandle;
use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues, ReactionOutcome};
use piperine_abi::layout::{BIT, BYTE, LOW};
use piperine_abi::lens::{FunctionFrameLens, ReactionFrameLens};
use piperine_abi::raw::{List, RawDeviceType, ShapeField, ShapeLayout, Str, leaf};
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{CommitSiteIndex, FunctionIndex, ReactionIndex, ReadPosition, WritePosition};
use piperine_abi::shape::specification::{
    CommitSiteSpecification, DiscretePinFlag, DiscretePinSpecification, EventPinSpecification, FunctionSpecification, Linkage, Read, ReactionSpecification, Write,
};
use piperine_digital_solver::fused::{FusedMemberPlace, FusedRecordSite, FusedUnit, NetSlice};
use piperine_digital_solver::net::DigitalNetSpec;
use piperine_solver::device_authoring::{FusedDevice, FusedMemberNet, FusedStatePin, SliceField, SliceLayout};

use crate::binding::PlanBinding;
use crate::digital::CallCounts;
use crate::examples::ShapeParts;

static TWO_BYTES_FIELDS: [ShapeField; 1] = [ShapeField { name: Str::from_static("bytes"), leaf: leaf::U8, offset: 0, count: 2 }];
/// Two bytes: a register slot and its commit mask.
pub static TWO_BYTES: ShapeLayout = ShapeLayout { size: 2, align: 1, fields: List::from_slice(&TWO_BYTES_FIELDS) };

static MEMBER_FIELDS: [ShapeField; 1] = [ShapeField { name: Str::from_static("member"), leaf: leaf::U32, offset: 0, count: 1 }];
/// One `U32`: the ordinal of the member that faulted.
pub static MEMBER: ShapeLayout = ShapeLayout { size: 4, align: 4, fields: List::from_slice(&MEMBER_FIELDS) };

// ─── TwoSlotUnit ───────────────────────────────────────────────────────────

/// The unit of a domain of two members: a flip-flop `ff` (`q <- d` on a rising `clk`) and an inverter `inv`
/// (`nq = !q`). Its slots: `ff.q`, a register (byte 0 of `registers`, mask bit 0), and `inv.nq`, a definition (byte 0
/// of `derived`).
///
/// pins: registers=0 (PRIVATE, `[q, mask]`, init `[0, 0]`); derived=1 (PRIVATE BIT); clk=2 (PORT 0 BIT); d=3 (PORT 1
///       BIT); fault=4 (PRIVATE U32, QUIET); trigger=0 (PRIVATE event)
/// fn 0 "evaluate": reads [registers] writes [derived]; `nq = !q`
/// fn 1 "events":   reads [clk.VALUE, clk.PREVIOUS, clk.CHANGED] writes [trigger]; fires on a rising `clk`
/// reaction 0 "react": on [trigger] reads [d, registers] writes [S0 {registers}, S1 {fault}]; `registers <- [d, 1]`
pub struct TwoSlotUnit;
static TWO_SLOT_UNIT: OnceLock<RawDeviceType> = OnceLock::new();

impl TwoSlotUnit {
    /// The shape of `TwoSlotUnit`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let registers = builder.discrete_pin(DiscretePinSpecification::new("registers", &TWO_BYTES, Linkage::private()).initial_value(&[0, 0]));
        let derived = builder.discrete_pin(DiscretePinSpecification::new("derived", &BIT, Linkage::private()));
        let clk = builder.discrete_pin(DiscretePinSpecification::new("clk", &BIT, Linkage::port(0)));
        let data = builder.discrete_pin(DiscretePinSpecification::new("d", &BIT, Linkage::port(1)));
        let fault = builder.discrete_pin(DiscretePinSpecification::new("fault", &MEMBER, Linkage::private()).flag(DiscretePinFlag::Untracked));
        let trigger = builder.event_pin(EventPinSpecification::new("trigger", Linkage::private()));
        let mut evaluate = FunctionSpecification::new("evaluate");
        evaluate.read::<u16>(Read::discrete_pin_value(registers));
        evaluate.write::<u8>(Write::discrete_pin_value(derived));
        builder.function(evaluate);
        let mut events = FunctionSpecification::new("events");
        events.read::<u8>(Read::discrete_pin_value(clk));
        events.read::<u8>(Read::discrete_pin_previous(clk));
        events.read::<u8>(Read::discrete_pin_changed(clk));
        events.write::<u8>(Write::event_pin_fired(trigger));
        builder.function(events);
        let mut react = ReactionSpecification::new("react");
        react.triggered_by(trigger);
        react.read::<u8>(Read::discrete_pin_value(data));
        react.read::<u16>(Read::discrete_pin_value(registers));
        react.commit_site(CommitSiteSpecification::discrete_pin(registers, 0, 2));
        react.commit_site(CommitSiteSpecification::discrete_pin(fault, 0, 4));
        builder.reaction(react);
        builder.freeze().expect("the two-slot unit's shape freezes")
    }

    /// The module of the device.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<TwoSlotUnit>(&TWO_SLOT_UNIT, "two_slot_unit")
    }

    /// An instance of the device.
    pub fn handle() -> DeviceHandle {
        DeviceHandle::create(TwoSlotUnit::module(), &[]).expect("a fixture device creates")
    }

    /// The member nets of the unit placed at `path`, in slot order: `ff.q` and `inv.nq`, one byte each, bound to no pin.
    pub fn members() -> Vec<DigitalNetSpec> {
        vec![DigitalNetSpec::discrete("ff.q", 1, 1), DigitalNetSpec::discrete("inv.nq", 1, 1)]
    }

    /// The engine's table of the unit placed at `path` among `nets`, bound by `PlanBinding` (its private pins on
    /// `<path>.<pin>`) with the member nets of `members`.
    pub fn table(nets: &[DigitalNetSpec], path: &str) -> FusedUnit {
        let net = |name: &str| PlanBinding::net_in(nets, name);
        let (registers, derived) = (net(&format!("{path}.registers")), net(&format!("{path}.derived")));
        FusedUnit {
            registers: Some(registers),
            derived: Some(derived),
            fault: Some(net(&format!("{path}.fault"))),
            trigger: Some(net(&format!("{path}.trigger"))),
            evaluate_fault: None,
            replay: None,
            mask: (1, 1),
            slots: vec![
                NetSlice { net: net("ff.q"), state: registers, offset: 0, length: 1, mask_bit: Some(0), previous: None, initial: Some(LOW.to_vec()) },
                NetSlice { net: net("inv.nq"), state: derived, offset: 0, length: 1, mask_bit: None, previous: None, initial: None },
            ],
            sites: Vec::new(),
            members: vec!["ff".to_string(), "inv".to_string()],
            places: vec![FusedMemberPlace::default(); 2],
            definitions: Vec::new(),
        }
    }
}

impl TwoSlotUnit {
    /// What the unit stands for, as `CircuitBuilder::fused_device` takes it: `ff.q` at byte 0 of `registers` (mask bit
    /// 0, initial low) and `inv.nq` at byte 0 of `derived`, both one `BOOL`.
    pub fn device() -> FusedDevice {
        let bit = SliceLayout { size: 1, align: 1, fields: vec![SliceField { name: "v".to_string(), leaf: leaf::BOOL, offset: 0, count: 1 }] };
        let slot = |name: &str, pin: FusedStatePin, mask_bit: Option<u32>, initial: Option<Vec<u8>>| FusedMemberNet {
            name: name.to_string(),
            pin,
            offset: 0,
            layout: bit.clone(),
            initial,
            mask_bit,
            previous: None,
        };
        FusedDevice {
            slots: vec![slot("ff.q", FusedStatePin::Registers, Some(0), Some(LOW.to_vec())), slot("inv.nq", FusedStatePin::Derived, None, None)],
            sites: Vec::new(),
            members: vec!["ff".to_string(), "inv".to_string()],
            places: vec![FusedMemberPlace::default(); 2],
            definitions: Vec::new(),
            mask: (1, 1),
            params: Vec::new(),
            least_delay: None,
        }
    }
}

impl DeviceImplementation for TwoSlotUnit {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, TwoSlotUnit::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((TwoSlotUnit, Self::default_shape().clone()))
    }

    fn evaluate(&self, function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        if function.position() == 0 {
            let registers = frame.read::<u16>(ReadPosition::at(0))?.to_le_bytes();
            return frame.write(WritePosition::at(0), &u8::from(registers[0] == 0));
        }
        let (now, previous, changed) = (frame.read::<u8>(ReadPosition::at(0))?, frame.read::<u8>(ReadPosition::at(1))?, frame.read::<u8>(ReadPosition::at(2))?);
        frame.write(WritePosition::at(0), &u8::from(changed == 1 && now == 1 && previous == 0))
    }

    fn react(&self, _: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        let data = frame.read::<u8>(ReadPosition::at(0))?;
        frame.commit_site(CommitSiteIndex::at(0)).commit(&u16::from_le_bytes([data, 1]), 0.0)?;
        Ok(ReactionOutcome::Continue)
    }
}

// ─── PassChain ─────────────────────────────────────────────────────────────

/// A chain of passes, as a domain whose register feeds its own trigger: on a rising `clk` each pass commits
/// `q <- q + 1` and records the new `q`, and a change of `q` triggers the next pass, until `q` reaches `limit`; the pass
/// that finds `q` at `limit` records `0xFF` and commits no register, so the chain ends. With `span` 1 a call runs one
/// pass, as the event engine runs the device; with `span` above 1 it runs up to `span` passes and hands them back as
/// groups, as a fused unit does (each opened by a statement-0 commit, a zero-length one for the record-only pass). A
/// pass that would make `q` equal `fault_at` faults: the first pass of a call commits the member ordinal 0 through
/// `fault` and fails; a later one ends the call before it.
///
/// pins: registers=0 (PRIVATE, `[q, mask]`, init `[0, 0]`); clk=1 (PORT 0 BIT); limit=2 (PORT 1 BYTE); span=3 (PORT 2
///       BYTE); log=4 (PORT 3 BYTE, RECORD); fault=5 (PRIVATE U32, QUIET); fault_at=6 (PORT 4 BYTE); trigger=0 (PRIVATE
///       event)
/// fn 0 "events": reads [clk.VALUE, clk.PREVIOUS, clk.CHANGED, registers, registers.CHANGED] writes [trigger]
/// reaction 0 "react": on [trigger] reads [registers, limit, span, fault_at] writes [S0 {registers}, S1 {fault}, S2 {log}]
pub struct PassChain;
static PASS_CHAIN: OnceLock<RawDeviceType> = OnceLock::new();

/// What one call of `PassChain` reads.
struct ChainCall {
    /// `q` when the call starts.
    q: u8,
    /// Where the chain ends.
    limit: u8,
    /// The most passes one call runs.
    span: u8,
    /// The `q` whose pass faults; 0 for none.
    fault_at: u8,
}

impl PassChain {
    /// The shape of `PassChain`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let registers = builder.discrete_pin(DiscretePinSpecification::new("registers", &TWO_BYTES, Linkage::private()).initial_value(&[0, 0]));
        let clk = builder.discrete_pin(DiscretePinSpecification::new("clk", &BIT, Linkage::port(0)));
        let limit = builder.discrete_pin(DiscretePinSpecification::new("limit", &BYTE, Linkage::port(1)));
        let span = builder.discrete_pin(DiscretePinSpecification::new("span", &BYTE, Linkage::port(2)));
        let log = builder.discrete_pin(DiscretePinSpecification::new("log", &BYTE, Linkage::port(3)).flag(DiscretePinFlag::RecordStream));
        let fault = builder.discrete_pin(DiscretePinSpecification::new("fault", &MEMBER, Linkage::private()).flag(DiscretePinFlag::Untracked));
        let fault_at = builder.discrete_pin(DiscretePinSpecification::new("fault_at", &BYTE, Linkage::port(4)));
        let trigger = builder.event_pin(EventPinSpecification::new("trigger", Linkage::private()));
        let mut events = FunctionSpecification::new("events");
        events.read::<u8>(Read::discrete_pin_value(clk));
        events.read::<u8>(Read::discrete_pin_previous(clk));
        events.read::<u8>(Read::discrete_pin_changed(clk));
        events.read::<u16>(Read::discrete_pin_value(registers));
        events.read::<u8>(Read::discrete_pin_changed(registers));
        events.write::<u8>(Write::event_pin_fired(trigger));
        builder.function(events);
        let mut react = ReactionSpecification::new("react");
        react.triggered_by(trigger);
        react.read::<u16>(Read::discrete_pin_value(registers));
        react.read::<u8>(Read::discrete_pin_value(limit));
        react.read::<u8>(Read::discrete_pin_value(span));
        react.read::<u8>(Read::discrete_pin_value(fault_at));
        react.commit_site(CommitSiteSpecification::discrete_pin(registers, 0, 2));
        react.commit_site(CommitSiteSpecification::discrete_pin(fault, 0, 4));
        react.commit_site(CommitSiteSpecification::discrete_pin(log, 0, 1));
        builder.reaction(react);
        builder.freeze().expect("the pass chain's shape freezes")
    }

    /// The module of the device.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<PassChain>(&PASS_CHAIN, "pass_chain")
    }

    /// An instance of the device.
    pub fn handle() -> DeviceHandle {
        DeviceHandle::create(PassChain::module(), &[]).expect("a fixture device creates")
    }

    /// The engine's table of the chain placed at `path` among `nets` as a fused unit of one member, itself: no slot,
    /// the record of statement 2 made by the member's reaction 0 statement 2.
    pub fn table(nets: &[DigitalNetSpec], path: &str) -> FusedUnit {
        let net = |pin: &str| PlanBinding::net_in(nets, &format!("{path}.{pin}"));
        FusedUnit {
            registers: Some(net("registers")),
            derived: None,
            fault: Some(net("fault")),
            trigger: Some(net("trigger")),
            evaluate_fault: None,
            replay: None,
            mask: (1, 1),
            slots: Vec::new(),
            sites: vec![FusedRecordSite { statement: 2, reaction: 0, member_statement: 2 }],
            members: vec![path.to_string()],
            places: vec![FusedMemberPlace::default()],
            definitions: Vec::new(),
        }
    }

    /// The member net of the chain `member` that a unit standing for it holds: `{member}.registers`, the member's own
    /// register net, two bytes bound to no pin.
    pub fn members(member: &str) -> Vec<DigitalNetSpec> {
        vec![DigitalNetSpec::discrete(&format!("{member}.registers"), 2, 1)]
    }

    /// The engine's table of the chain placed at `path` as the unit of the one member `member`: the member's register
    /// net `{member}.registers` is the slot of the unit's whole `registers` (mask bit 0, initial `[0, 0]`), and the
    /// record of statement 2 is the member's reaction 0 statement 2.
    pub fn member_table(nets: &[DigitalNetSpec], path: &str, member: &str) -> FusedUnit {
        let mut table = PassChain::table(nets, path);
        let registers = table.registers.expect("the chain reacts");
        let net = PlanBinding::net_in(nets, &format!("{member}.registers"));
        table.slots = vec![NetSlice { net, state: registers, offset: 0, length: 2, mask_bit: Some(0), previous: None, initial: Some(vec![0, 0]) }];
        table.members = vec![member.to_string()];
        table
    }

    /// Runs the passes of one call; the first pass's fault is the call's.
    fn passes(call: ChainCall, frame: &mut ReactionFrameLens<'_>) -> Result<(), Fault> {
        let mut q = call.q;
        let span = call.span.max(1);
        for pass in 0..span {
            if q >= call.limit {
                if span > 1 {
                    frame.commit_site(CommitSiteIndex::at(0)).commit_bytes_at(0, &[], 0.0)?;
                }
                return frame.commit_site(CommitSiteIndex::at(2)).commit(&0xFFu8, 0.0);
            }
            let next = q + 1;
            if next == call.fault_at {
                if pass > 0 {
                    return Ok(());
                }
                frame.commit_site(CommitSiteIndex::at(1)).commit(&0u32, 0.0)?;
                return Err(Fault::new(9, "the chain faulted"));
            }
            frame.commit_site(CommitSiteIndex::at(0)).commit(&u16::from_le_bytes([next, 1]), 0.0)?;
            frame.commit_site(CommitSiteIndex::at(2)).commit(&next, 0.0)?;
            q = next;
        }
        Ok(())
    }
}

impl DeviceImplementation for PassChain {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, PassChain::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((PassChain, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let (now, previous, changed) = (frame.read::<u8>(ReadPosition::at(0))?, frame.read::<u8>(ReadPosition::at(1))?, frame.read::<u8>(ReadPosition::at(2))?);
        let q = frame.read::<u16>(ReadPosition::at(3))?.to_le_bytes()[0];
        let moved = frame.read::<u8>(ReadPosition::at(4))?;
        let rose = changed == 1 && now == 1 && previous == 0;
        frame.write(WritePosition::at(0), &u8::from(rose || (moved == 1 && q != 0)))
    }

    fn react(&self, _: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        CallCounts::bump("pass_chain", true);
        let call = ChainCall {
            q: frame.read::<u16>(ReadPosition::at(0))?.to_le_bytes()[0],
            limit: frame.read::<u8>(ReadPosition::at(1))?,
            span: frame.read::<u8>(ReadPosition::at(2))?,
            fault_at: frame.read::<u8>(ReadPosition::at(3))?,
        };
        PassChain::passes(call, frame)?;
        Ok(ReactionOutcome::Continue)
    }
}
