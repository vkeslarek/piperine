//! A device's pins by table (ABI §4): the continuous, the discrete and the event pins are three tables, and a pin is
//! named by its place, the table it is in and its row there. What bind made of each pin, and what the engine reads of
//! it, are held the same way: one vector per table, indexed by the typed index of the table.

use std::ops::Index;

use piperine_abi::shape::index::{ContinuousPinIndex, DiscretePinIndex, EventPinIndex};

/// Where a pin of a shape is: its table and its row in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PinPlace {
    /// A row of the continuous pin table.
    Continuous(ContinuousPinIndex),
    /// A row of the discrete pin table.
    Discrete(DiscretePinIndex),
    /// A row of the event pin table.
    Event(EventPinIndex),
}

/// One value per pin of a shape, held by table: the row of a pin in its table is its place in the vector.
#[derive(Clone, Debug, PartialEq)]
pub struct PinTables<T> {
    /// One value per continuous pin.
    pub continuous: Vec<T>,
    /// One value per discrete pin.
    pub discrete: Vec<T>,
    /// One value per event pin.
    pub event: Vec<T>,
}

impl<T> Default for PinTables<T> {
    fn default() -> Self {
        Self { continuous: Vec::new(), discrete: Vec::new(), event: Vec::new() }
    }
}

impl<T> PinTables<T> {
    /// The value of the pin at `place`; `None` past the end of its table.
    pub fn get(&self, place: PinPlace) -> Option<&T> {
        match place {
            PinPlace::Continuous(index) => self.continuous.get(index.position() as usize),
            PinPlace::Discrete(index) => self.discrete.get(index.position() as usize),
            PinPlace::Event(index) => self.event.get(index.position() as usize),
        }
    }

    /// The value of the pin at `place`, to change; `None` past the end of its table.
    pub fn get_mut(&mut self, place: PinPlace) -> Option<&mut T> {
        match place {
            PinPlace::Continuous(index) => self.continuous.get_mut(index.position() as usize),
            PinPlace::Discrete(index) => self.discrete.get_mut(index.position() as usize),
            PinPlace::Event(index) => self.event.get_mut(index.position() as usize),
        }
    }

    /// Every pin with its place: the continuous table, then the discrete, then the event table, each in row order.
    pub fn iter(&self) -> impl Iterator<Item = (PinPlace, &T)> {
        let continuous = self.continuous.iter().enumerate().map(|(row, value)| (PinPlace::Continuous(ContinuousPinIndex::at(row as u32)), value));
        let discrete = self.discrete.iter().enumerate().map(|(row, value)| (PinPlace::Discrete(DiscretePinIndex::at(row as u32)), value));
        let event = self.event.iter().enumerate().map(|(row, value)| (PinPlace::Event(EventPinIndex::at(row as u32)), value));
        continuous.chain(discrete).chain(event)
    }

    /// Whether every table has as many rows as the same table of `other`.
    pub fn has_the_rows_of<U>(&self, other: &PinTables<U>) -> bool {
        (self.continuous.len(), self.discrete.len(), self.event.len()) == (other.continuous.len(), other.discrete.len(), other.event.len())
    }

    /// The table of the pin at `place`, to add a row to or change one.
    pub fn table_mut(&mut self, place: PinPlace) -> &mut Vec<T> {
        match place {
            PinPlace::Continuous(_) => &mut self.continuous,
            PinPlace::Discrete(_) => &mut self.discrete,
            PinPlace::Event(_) => &mut self.event,
        }
    }

    /// One value per pin made from this one's, in the same places.
    pub fn map<U>(&self, mut make: impl FnMut(&T) -> U) -> PinTables<U> {
        PinTables {
            continuous: self.continuous.iter().map(&mut make).collect(),
            discrete: self.discrete.iter().map(&mut make).collect(),
            event: self.event.iter().map(&mut make).collect(),
        }
    }
}

impl<T> Index<PinPlace> for PinTables<T> {
    type Output = T;

    /// The value of the pin at `place`. A place past the end of its table is a broken invariant of bind, which made
    /// one value per row of each table, and panics.
    fn index(&self, place: PinPlace) -> &T {
        match place {
            PinPlace::Continuous(index) => &self.continuous[index.position() as usize],
            PinPlace::Discrete(index) => &self.discrete[index.position() as usize],
            PinPlace::Event(index) => &self.event[index.position() as usize],
        }
    }
}
