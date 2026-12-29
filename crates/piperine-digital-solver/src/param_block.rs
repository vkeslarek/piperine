//! The params of an instance in one net, the **param net** (ABI §5): where each param lies in it. A param has no net of
//! its own; it is named by an id above [`DigitalNetId::PARAMS`] that says which run of which param net it is, so the
//! host reads, writes and observes it by name as it does a net, and nothing is kept per param and per instance.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

use crate::net::DigitalNetId;

/// One param of a shape, as it lies in the shape's param net.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParamField {
    /// The pin's name.
    pub name: String,
    /// The pin's row in the discrete pin table.
    pub pin: u32,
    /// The first byte of the param in the block.
    pub offset: u32,
    /// The bytes of the param.
    pub size: u32,
}

impl ParamField {
    /// The bytes of the block the param takes.
    pub fn range(&self) -> Range<usize> {
        self.offset as usize..(self.offset + self.size) as usize
    }
}

/// The layout of the param net of one shape, made once for the shape.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct BlockShape {
    fields: Vec<ParamField>,
    by_name: HashMap<String, u32>,
    size: u32,
    align: u32,
}

impl BlockShape {
    /// The block of the params `params`, each its name, pin row, size and alignment, one after another in the order
    /// given, each at the first offset its alignment allows.
    pub fn of<'n>(params: impl IntoIterator<Item = (&'n str, u32, u32, u32)>) -> BlockShape {
        let mut block = BlockShape { align: 1, ..BlockShape::default() };
        for (name, pin, size, align) in params {
            let align = align.max(1);
            let offset = block.size.next_multiple_of(align);
            block.by_name.insert(name.to_string(), block.fields.len() as u32);
            block.fields.push(ParamField { name: name.to_string(), pin, offset, size });
            block.size = offset + size;
            block.align = block.align.max(align);
        }
        block
    }

    /// The params, in the order of their bytes.
    pub fn fields(&self) -> &[ParamField] {
        &self.fields
    }

    /// The place among [`BlockShape::fields`] of the param named `name`.
    pub fn position(&self, name: &str) -> Option<usize> {
        self.by_name.get(name).map(|at| *at as usize)
    }

    /// The bytes of the whole block.
    pub fn size(&self) -> u32 {
        self.size
    }

    /// The alignment of the block, the largest of its params.
    pub fn align(&self) -> u32 {
        self.align
    }
}

/// The param net of one instance.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParamBlock {
    /// The net that holds the params.
    pub net: DigitalNetId,
    /// The instance, by its position in the plan.
    pub instance: u32,
    /// The instance's path.
    pub path: String,
    /// Where each param lies.
    pub shape: Arc<BlockShape>,
    /// Which params have a value given or an initial value of their pin, one bit each.
    seeded: Vec<u64>,
    /// The ordinal of the first param among those of the design.
    first: u32,
}

impl ParamBlock {
    /// Whether param `field` starts with a value given or with its pin's initial value, and not with zero bytes.
    pub fn is_seeded(&self, field: usize) -> bool {
        self.seeded.get(field / 64).is_some_and(|word| word & (1 << (field % 64)) != 0)
    }

    /// The id that names param `field` of this block.
    pub fn id(&self, field: usize) -> DigitalNetId {
        DigitalNetId(DigitalNetId::PARAMS + self.first + field as u32)
    }
}

/// The param of an instance an id names.
#[derive(Clone, Copy, Debug)]
pub struct ParamPlace<'a> {
    /// The block the param is in.
    pub block: &'a ParamBlock,
    /// The param.
    pub field: &'a ParamField,
    /// The param's place among the block's.
    pub position: usize,
}

/// The param nets of a design.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ParamBlocks {
    blocks: Vec<ParamBlock>,
    by_path: HashMap<String, u32>,
    by_net: HashMap<DigitalNetId, u32>,
    params: u32,
}

impl ParamBlocks {
    /// Adds the param net `net` of the instance at position `instance` and path `path`, laid out as `shape`, with
    /// `seeded` the params that start with a value.
    pub fn add(&mut self, net: DigitalNetId, instance: u32, path: &str, shape: Arc<BlockShape>, seeded: impl IntoIterator<Item = usize>) {
        let mut bits = vec![0u64; shape.fields.len().div_ceil(64)];
        for field in seeded {
            bits[field / 64] |= 1 << (field % 64);
        }
        let first = self.params;
        self.params += shape.fields.len() as u32;
        let at = self.blocks.len() as u32;
        self.by_path.insert(path.to_string(), at);
        self.by_net.insert(net, at);
        self.blocks.push(ParamBlock { net, instance, path: path.to_string(), shape, seeded: bits, first });
    }

    /// The param nets, in the order added.
    pub fn blocks(&self) -> &[ParamBlock] {
        &self.blocks
    }

    /// Whether no instance has a param net.
    pub fn is_empty(&self) -> bool {
        self.blocks.is_empty()
    }

    /// The param net of the instance at `path`.
    pub fn of_path(&self, path: &str) -> Option<&ParamBlock> {
        self.by_path.get(path).map(|at| &self.blocks[*at as usize])
    }

    /// The block `net` is the param net of.
    pub fn of_net(&self, net: DigitalNetId) -> Option<&ParamBlock> {
        self.by_net.get(&net).map(|at| &self.blocks[*at as usize])
    }

    /// The param `id` names; `None` for the id of a net.
    pub fn param(&self, id: DigitalNetId) -> Option<ParamPlace<'_>> {
        let ordinal = id.0.checked_sub(DigitalNetId::PARAMS)?;
        let at = self.blocks.partition_point(|block| block.first <= ordinal).checked_sub(1)?;
        let block = &self.blocks[at];
        let position = (ordinal - block.first) as usize;
        let field = block.shape.fields.get(position)?;
        Some(ParamPlace { block, field, position })
    }

    /// The id of the param `name` of the instance at `path`.
    pub fn find(&self, path: &str, name: &str) -> Option<DigitalNetId> {
        let block = self.of_path(path)?;
        block.shape.position(name).map(|field| block.id(field))
    }

    /// The id of the param whose whole name, `<instance path>.<param>`, is `name`.
    pub fn find_named(&self, name: &str) -> Option<DigitalNetId> {
        let (path, param) = name.rsplit_once('.')?;
        self.find(path, param)
    }

    /// The whole name of the param `id` names, `<instance path>.<param>`.
    pub fn name(&self, id: DigitalNetId) -> Option<String> {
        self.param(id).map(|place| format!("{}.{}", place.block.path, place.field.name))
    }
}
