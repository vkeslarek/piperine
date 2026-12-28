//! [`ReadTable`]: where the reads of one function of one instance come from, and where their bytes lie in those a call
//! takes. What the shape settles is kept once for every instance that has the same ([`ShapeReads`]): each read's bytes, the
//! discrete pin it reads, and for a param of a param net where the param lies in the net. The instance keeps the slot of
//! its param net and the sources of its other reads, so what it adds does not grow with its params.

use std::collections::HashSet;
use std::ops::Range;
use std::sync::Arc;

use piperine_abi::shape::index::DiscretePinIndex;

use super::plan::{DevicePlanSource, ReadChange};

/// One read as bind found it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct BoundRead {
    /// Where its bytes come from.
    pub source: DevicePlanSource,
    /// Its byte length.
    pub length: usize,
    /// The discrete pin it reads, in any aspect; `None` for any other read.
    pub pin: Option<DiscretePinIndex>,
}

/// Where the source of one read is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum ReadHome {
    /// In the param net of the instance, from this byte on.
    Field(u32),
    /// Among the instance's own sources, at this position.
    Own(u32),
}

/// What the shape settles of one read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct DeclaredReadPlace {
    /// The first of its bytes in those of the function.
    start: u32,
    /// Its byte length.
    length: u32,
    /// The discrete pin it reads.
    pin: Option<DiscretePinIndex>,
    /// Where its source is kept.
    home: ReadHome,
}

impl DeclaredReadPlace {
    /// Its bytes in those of the function.
    fn cell(&self) -> Range<usize> {
        self.start as usize..(self.start + self.length) as usize
    }
}

/// The part of a [`ReadTable`] that instances share.
#[derive(Debug, PartialEq, Eq, Hash)]
pub(crate) struct ShapeReads {
    /// By read position.
    places: Box<[DeclaredReadPlace]>,
    /// The positions of the params of the param net, in order.
    fields: Box<[u32]>,
    /// The position of each of the instance's own sources.
    owned: Box<[u32]>,
}

/// The shared parts made so far in one bind.
#[derive(Debug, Default)]
pub(crate) struct ReadShapes(HashSet<Arc<ShapeReads>>);

impl ReadShapes {
    /// The one kept that equals `made`.
    fn share(&mut self, made: ShapeReads) -> Arc<ShapeReads> {
        if let Some(kept) = self.0.get(&made) {
            return Arc::clone(kept);
        }
        let kept = Arc::new(made);
        self.0.insert(Arc::clone(&kept));
        kept
    }
}

/// The reads of one function of one instance, by read position.
#[derive(Debug)]
pub(crate) struct ReadTable {
    /// What instances share.
    shape: Arc<ShapeReads>,
    /// The slot of the instance's param net; 0 when no read is a param of one.
    block: u32,
    /// The sources of the other reads.
    own: Box<[DevicePlanSource]>,
    /// The bytes of all the reads.
    length: usize,
}

impl ReadTable {
    /// The table of `reads`, its shared part taken from `shapes`.
    pub(crate) fn of(reads: &[BoundRead], shapes: &mut ReadShapes) -> ReadTable {
        let block = reads.iter().find_map(|read| match read.source {
            DevicePlanSource::Field { slot, .. } => Some(slot),
            _ => None,
        });
        let (mut places, mut fields, mut owned, mut own, mut length) = (Vec::with_capacity(reads.len()), Vec::new(), Vec::new(), Vec::new(), 0usize);
        for (position, read) in (0u32..).zip(reads) {
            let home = match read.source {
                DevicePlanSource::Field { slot, offset, size } if Some(slot) == block && size as usize == read.length => {
                    fields.push(position);
                    ReadHome::Field(offset)
                }
                source => {
                    owned.push(position);
                    own.push(source);
                    ReadHome::Own(own.len() as u32 - 1)
                }
            };
            places.push(DeclaredReadPlace { start: length as u32, length: read.length as u32, pin: read.pin, home });
            length += read.length;
        }
        let made = ShapeReads { places: places.into(), fields: fields.into(), owned: owned.into() };
        ReadTable { shape: shapes.share(made), block: block.unwrap_or(0), own: own.into(), length }
    }

    /// How many reads the function has.
    pub(crate) fn len(&self) -> usize {
        self.shape.places.len()
    }

    /// The slot of the instance's param net, when a read is a param of it.
    pub(crate) fn param_slot(&self) -> Option<u32> {
        (!self.shape.fields.is_empty()).then_some(self.block)
    }

    /// The byte length of all of them, one after the other.
    pub(crate) fn length(&self) -> usize {
        self.length
    }

    /// The source of the read at `position`, which lies at `place`.
    fn source_at(&self, place: &DeclaredReadPlace) -> DevicePlanSource {
        match place.home {
            ReadHome::Field(offset) => DevicePlanSource::Field { slot: self.block, offset, size: place.length },
            ReadHome::Own(index) => self.own[index as usize],
        }
    }

    /// The source of the read at `position`.
    pub(crate) fn source(&self, position: usize) -> DevicePlanSource {
        self.source_at(&self.shape.places[position])
    }

    /// The bytes of the read at `position` in those of the function.
    pub(crate) fn cell(&self, position: usize) -> Range<usize> {
        self.shape.places[position].cell()
    }

    /// The discrete pin the read at `position` reads; `None` for any other read.
    pub(crate) fn pin(&self, position: usize) -> Option<DiscretePinIndex> {
        self.shape.places[position].pin
    }

    /// The source of every read, by position.
    pub(crate) fn sources(&self) -> impl Iterator<Item = DevicePlanSource> + '_ {
        self.shape.places.iter().map(|place| self.source_at(place))
    }

    /// The params of the param net, each with its bytes.
    fn fields(&self) -> impl Iterator<Item = (DevicePlanSource, Range<usize>)> + '_ {
        self.shape.fields.iter().map(|position| &self.shape.places[*position as usize]).map(|place| (self.source_at(place), place.cell()))
    }

    /// The other reads that change as `change` says, each with its bytes.
    fn owned(&self, change: ReadChange) -> impl Iterator<Item = (DevicePlanSource, Range<usize>)> + '_ {
        let owned = self.shape.owned.iter().zip(&self.own).filter(move |(_, source)| source.change() == change);
        owned.map(|(position, source)| (*source, self.shape.places[*position as usize].cell()))
    }

    /// The reads that change only with the discrete slots, each with its bytes.
    pub(crate) fn discrete(&self) -> impl Iterator<Item = (DevicePlanSource, Range<usize>)> + '_ {
        self.fields().chain(self.owned(ReadChange::Discrete))
    }

    /// The reads packed again at every call, each with its bytes. A read that never changes is in neither list and stays
    /// zero.
    pub(crate) fn solve(&self) -> impl Iterator<Item = (DevicePlanSource, Range<usize>)> + '_ {
        self.owned(ReadChange::Solve)
    }

    /// How many entries the table keeps for its instance alone.
    #[cfg(test)]
    pub(crate) fn own_entries(&self) -> usize {
        self.own.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The reads of a function of `params` params of the net in `block`, and of two unknowns.
    struct Function;

    impl Function {
        /// The table of the function.
        fn table(params: u32, block: u32, shapes: &mut ReadShapes) -> ReadTable {
            let param = |at: u32| BoundRead { source: DevicePlanSource::Field { slot: block, offset: 8 * at, size: 8 }, length: 8, pin: Some(DiscretePinIndex::at(at)) };
            let unknown = |at: usize| BoundRead { source: DevicePlanSource::Unknown(at), length: 8, pin: None };
            let reads: Vec<BoundRead> = (0..params).map(param).chain([unknown(block as usize), unknown(block as usize + 1)]).collect();
            ReadTable::of(&reads, shapes)
        }
    }

    #[test]
    fn what_an_instance_adds_does_not_grow_with_the_params() {
        for params in [1, 900] {
            let mut shapes = ReadShapes::default();
            let tables: Vec<ReadTable> = (0..100).map(|block| Function::table(params, block, &mut shapes)).collect();
            assert_eq!(shapes.0.len(), 1, "one shared part for the 100 instances of {params} params");
            assert!(tables.iter().all(|table| table.own_entries() == 2), "the two reads that are no params, of {params} params");
            let last = &tables[99];
            assert_eq!(last.source(0), DevicePlanSource::Field { slot: 99, offset: 0, size: 8 });
            assert_eq!(last.source(params as usize + 1), DevicePlanSource::Unknown(100));
            assert_eq!(last.length(), 8 * (params as usize + 2));
            assert_eq!(last.discrete().count(), params as usize);
            assert_eq!(last.solve().map(|(_, cell)| cell.start).collect::<Vec<_>>(), [8 * params as usize, 8 * params as usize + 8]);
        }
    }
}
