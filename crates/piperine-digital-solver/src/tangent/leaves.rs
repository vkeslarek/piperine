//! Where the values of the nets hold reals, read from the layouts of their pins (ABI §1.6): a derivative belongs to a real, by
//! its byte, and every other byte of a value only says whether the value is the same.
//!
//! A real in a variant of an `enum`, `Option` included, shares its bytes with the other variants, so a layout cannot say when it is there: one that moves is
//! refused by name (LRM §23.3).

use std::ops::Range;

use piperine_abi::raw::{ShapeLayout, leaf};

use crate::net::{DigitalNetId, DigitalNetKind};
use crate::plan::DigitalPlan;

/// The bytes of a real inside a value, which has no alignment.
pub(crate) struct RealBytes;

impl RealBytes {
    /// The bytes of a real.
    pub(crate) const SIZE: u32 = 8;

    /// The real at byte `leaf` of `bytes`; `None` when it does not lie inside.
    pub(crate) fn at(bytes: &[u8], leaf: u32) -> Option<f64> {
        let at = leaf as usize;
        let bytes = bytes.get(at..at + RealBytes::SIZE as usize)?;
        bytes.try_into().ok().map(f64::from_le_bytes)
    }

    /// Adds `change` to the real at byte `leaf` of `bytes`, when it lies inside.
    pub(crate) fn displace(bytes: &mut [u8], leaf: u32, change: f64) {
        let Some(value) = RealBytes::at(bytes, leaf) else { return };
        let at = leaf as usize;
        bytes[at..at + RealBytes::SIZE as usize].copy_from_slice(&(value + change).to_le_bytes());
    }
}

/// One real a net holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct RealPlace {
    /// The net.
    pub(crate) net: DigitalNetId,
    /// The element of an array net; 0 for a net of one carrier.
    pub(crate) element: u64,
    /// The first byte of the real, from the start of the element or of the value.
    pub(crate) leaf: u32,
}

/// What the derivative of a real of a layout is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RealKind {
    /// It has one.
    Carried,
    /// It has none by rule: an `f32` of a record, which no derivative names.
    Silent,
    /// It is in a variant of an `enum`.
    Variant,
}

/// The reals of one layout.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct RealLeaves {
    /// The bytes of each, and what its derivative is.
    leaves: Vec<(Range<u32>, RealKind)>,
    /// Whether some byte belongs to no real, or the value has no byte at all: something of it can change without a derivative.
    discrete: bool,
    /// Whether it holds an `f32` that a derivative may not reach (design D23).
    narrow: bool,
}

impl RealLeaves {
    /// The reals of the net `net` of `plan`; a net with no layout holds none.
    pub(crate) fn of_net(plan: &DigitalPlan, net: DigitalNetId) -> RealLeaves {
        let spec = &plan.nets[net.0 as usize];
        let layout = (spec.kind == DigitalNetKind::Discrete).then(|| plan.net_layout(net)).flatten();
        layout.map_or(RealLeaves { discrete: true, ..RealLeaves::default() }, |layout| RealLeaves::of(layout, spec.record))
    }

    /// The reals of `layout`; those of a `record` all have a derivative, because each variant's lie apart (ABI §1.7).
    fn of(layout: &ShapeLayout<'_>, record: bool) -> RealLeaves {
        let names: Vec<&str> = layout.fields.iter().map(|field| field.name.as_str()).collect();
        let mut reals = RealLeaves { discrete: layout.size == 0, ..RealLeaves::default() };
        for field in layout.fields.iter() {
            let (size, kind) = match field.leaf {
                leaf::F64 if record => (RealBytes::SIZE, RealKind::Carried),
                leaf::F64 => (RealBytes::SIZE, RealLeaves::kind(&names, field.name.as_str())),
                leaf::F32 if record => (4, RealKind::Silent),
                other => {
                    reals.narrow |= other == leaf::F32;
                    reals.discrete = true;
                    continue;
                }
            };
            reals.leaves.extend((0..field.count).map(|at| (field.offset + at * size..field.offset + (at + 1) * size, kind)));
        }
        reals
    }

    /// What the real at the path `name` is, among the paths `names` of its layout: inside a variant when an enclosing `enum` has a
    /// tag, `<path>.tag` or `<path>` itself, and the next word of the path is a variant's.
    fn kind(names: &[&str], name: &str) -> RealKind {
        let starts = std::iter::once(0).chain(name.match_indices('.').map(|(at, _)| at + 1));
        for start in starts {
            let (enclosing, rest) = (name[..start].trim_end_matches('.'), &name[start..]);
            let Some((variant, _)) = rest.split_once('.') else { break };
            let tag = if enclosing.is_empty() { "tag".to_string() } else { format!("{enclosing}.tag") };
            let tagged = names.iter().any(|other| *other == tag || (!enclosing.is_empty() && *other == enclosing));
            if tagged && variant.starts_with(char::is_uppercase) {
                return RealKind::Variant;
            }
        }
        RealKind::Carried
    }

    /// The first bytes of the reals with a derivative that lie inside `range`, in order.
    pub(crate) fn carried(&self, range: Range<u32>) -> impl Iterator<Item = u32> + '_ {
        let inside = move |bytes: &Range<u32>| bytes.start >= range.start && bytes.end <= range.end;
        self.leaves.iter().filter(move |(bytes, kind)| *kind == RealKind::Carried && inside(bytes)).map(|(bytes, _)| bytes.start)
    }

    /// Whether a value of the layout can change where no derivative tells.
    pub(crate) fn is_discrete(&self) -> bool {
        self.discrete || self.leaves.iter().any(|(_, kind)| *kind != RealKind::Carried)
    }

    /// Whether some real has a derivative.
    pub(crate) fn is_real(&self) -> bool {
        self.leaves.iter().any(|(_, kind)| *kind == RealKind::Carried)
    }

    /// Whether it holds an `f32` that a derivative may not reach.
    pub(crate) fn is_narrow(&self) -> bool {
        self.narrow
    }

    /// Whether `one` and `other`, written from byte `offset` on, differ in reals alone.
    pub(crate) fn same_but_reals(&self, offset: u32, one: &[u8], other: &[u8]) -> bool {
        let written = offset..offset + one.len() as u32;
        let whole = |bytes: &Range<u32>| bytes.start >= written.start && bytes.end <= written.end;
        let of_a_real = |at: u32| self.leaves.iter().any(|(bytes, _)| bytes.contains(&at) && whole(bytes));
        one.len() == other.len() && (0..one.len()).all(|at| one[at] == other[at] || of_a_real(offset + at as u32))
    }

    /// By how much each real with a derivative differs between the values `one` and `other` of the layout, in order; `None` when
    /// anything else of them differs, or a real is not finite: such a value does not move, it jumps.
    pub(crate) fn moved(&self, one: &[u8], other: &[u8]) -> Option<Vec<f64>> {
        let carried = |at: u32| self.leaves.iter().any(|(bytes, kind)| *kind == RealKind::Carried && bytes.contains(&at));
        if one.len() != other.len() || (0..one.len()).any(|at| one[at] != other[at] && !carried(at as u32)) {
            return None;
        }
        let whole = 0..one.len() as u32;
        self.carried(whole).map(|leaf| Some((RealBytes::at(other, leaf)? - RealBytes::at(one, leaf)?).abs()).filter(|size| size.is_finite())).collect()
    }

    /// Whether a real in a variant of an `enum` differs between `one` and `other`, written from byte `offset` on.
    pub(crate) fn variant_differs(&self, offset: u32, one: &[u8], other: &[u8]) -> bool {
        let differs = |bytes: &Range<u32>| match bytes.start.checked_sub(offset) {
            Some(at) => RealBytes::at(one, at).map(f64::to_bits) != RealBytes::at(other, at).map(f64::to_bits),
            None => false,
        };
        self.leaves.iter().any(|(bytes, kind)| *kind == RealKind::Variant && differs(bytes))
    }
}

/// What the derivatives need to know of one net.
#[derive(Clone, Debug, Default, PartialEq)]
struct NetReals {
    /// Its reals.
    leaves: RealLeaves,
    /// The bytes of one element of an array net; `None` for a net of one carrier.
    element_size: Option<u32>,
    /// The runs of elements of an array net the analog side reads.
    analog_windows: Vec<(u64, u64)>,
}

/// The reals of every net of a design, by net id.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct RealTable {
    /// The nets.
    nets: Vec<NetReals>,
    /// What a net the table has no entry for holds.
    none: RealLeaves,
}

impl RealTable {
    /// The reals of the nets of `plan`.
    pub(crate) fn of(plan: &DigitalPlan) -> RealTable {
        let nets = plan.nets.iter().enumerate().map(|(index, spec)| {
            NetReals {
                leaves: RealLeaves::of_net(plan, DigitalNetId(index as u32)),
                element_size: (spec.count > 0).then_some(spec.size),
                analog_windows: spec.analog_windows.clone(),
            }
        });
        RealTable { nets: nets.collect(), none: RealLeaves::default() }
    }

    /// The reals of `net`.
    pub(crate) fn leaves(&self, net: DigitalNetId) -> &RealLeaves {
        self.nets.get(net.0 as usize).map_or(&self.none, |held| &held.leaves)
    }

    /// Whether `net` is an array net.
    pub(crate) fn is_array(&self, net: DigitalNetId) -> bool {
        self.element_size(net).is_some()
    }

    /// The elements of `net` the analog side reads; element 0 of a net of one carrier.
    pub(crate) fn analog_elements(&self, net: DigitalNetId) -> impl Iterator<Item = u64> + '_ {
        let held = self.nets.get(net.0 as usize);
        let windows = held.filter(|held| held.element_size.is_some()).map(|held| held.analog_windows.as_slice());
        let scalar = windows.is_none().then_some(0);
        scalar.into_iter().chain(windows.unwrap_or(&[]).iter().flat_map(|&(first, length)| first..first + length))
    }

    /// The bytes of an element of `net`; `None` for a net of one carrier.
    fn element_size(&self, net: DigitalNetId) -> Option<u32> {
        self.nets.get(net.0 as usize).and_then(|held| held.element_size)
    }

    /// The real `byte` bytes from the start of the whole value of `net`, every element of an array net one after the other.
    pub(crate) fn place(&self, net: DigitalNetId, byte: u32) -> RealPlace {
        match self.element_size(net).filter(|size| *size > 0) {
            Some(size) => RealPlace { net, element: u64::from(byte / size), leaf: byte % size },
            None => RealPlace { net, element: 0, leaf: byte },
        }
    }

    /// Where the real at `place` is from the start of the whole value of its net; `None` past what a byte can name.
    pub(crate) fn byte(&self, place: RealPlace) -> Option<u32> {
        let start = place.element.checked_mul(u64::from(self.element_size(place.net).unwrap_or(0)))?;
        u32::try_from(start + u64::from(place.leaf)).ok()
    }
}
