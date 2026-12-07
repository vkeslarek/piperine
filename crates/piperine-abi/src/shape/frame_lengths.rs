//! The byte length of every buffer of a call's frame (ABI §15.1.3): one per read and one per write, in the shape's
//! own order, each the length the shape gives its aspect. A caller checks the buffers it hands a call against them,
//! and a thunk cuts the frame it receives with them.

use crate::shape::index::{FunctionIndex, ReactionIndex};
use crate::shape::specification::{TypedRead, TypedWrite};
use crate::shape::view::ShapeView;

/// The buffer lengths of one function's frame.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct FunctionLengths {
    /// The byte length of each read, in read order.
    reads: Vec<usize>,
    /// The byte length of each write, in write order: a stimulus strength is one write of 16 bytes.
    writes: Vec<usize>,
    /// The number of partials.
    partials: usize,
}

/// The buffer lengths of the frame of every function and reaction of a shape.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FrameLengths {
    /// The lengths of each function's frame.
    functions: Vec<FunctionLengths>,
    /// The byte length of each read of each reaction.
    reactions: Vec<Vec<usize>>,
}

impl FrameLengths {
    /// The frame lengths of the shape `view` reads.
    pub fn of(view: &ShapeView<'_>) -> FrameLengths {
        let tables = view.tables();
        let functions = tables
            .functions
            .iter()
            .map(|function| FunctionLengths {
                reads: Self::read_lengths(&function.reads),
                writes: Self::write_lengths(&function.writes),
                partials: function.partials.len(),
            })
            .collect();
        let reactions = tables.reactions.iter().map(|reaction| Self::read_lengths(&reaction.reads)).collect();
        FrameLengths { functions, reactions }
    }

    /// The byte length of each read of `reads`.
    fn read_lengths(reads: &[TypedRead]) -> Vec<usize> {
        reads.iter().map(|typed| typed.byte_length as usize).collect()
    }

    /// The byte length of each write of `writes`.
    fn write_lengths(writes: &[TypedWrite]) -> Vec<usize> {
        writes.iter().map(|typed| typed.byte_length as usize).collect()
    }

    /// The byte length of each read of a function; `None` past the function table.
    pub fn read_lengths_of(&self, function: FunctionIndex) -> Option<&[usize]> {
        self.functions.get(function.position() as usize).map(|lengths| lengths.reads.as_slice())
    }

    /// The byte length of each write of a function; `None` past the function table.
    pub fn write_lengths_of(&self, function: FunctionIndex) -> Option<&[usize]> {
        self.functions.get(function.position() as usize).map(|lengths| lengths.writes.as_slice())
    }

    /// The number of partials a function declares; `None` past the function table.
    pub fn partials_of(&self, function: FunctionIndex) -> Option<usize> {
        self.functions.get(function.position() as usize).map(|lengths| lengths.partials)
    }

    /// The byte length of each read of a reaction; `None` past the reaction table.
    pub fn reaction_read_lengths_of(&self, reaction: ReactionIndex) -> Option<&[usize]> {
        self.reactions.get(reaction.position() as usize).map(Vec::as_slice)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shape::builder::ShapeBuilder;
    use crate::shape::specification::{
        ContinuousPinSpecification, FunctionSpecification, Linkage, Read, SmallSignalSourceKind, SmallSignalSourceSpecification, TermEnd, TermOperator,
        TermSpecification, Write,
    };

    #[test]
    fn a_stimulus_strength_is_one_write_of_two_reals_in_the_shape_order() {
        let mut builder = ShapeBuilder::new();
        let p = builder.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)));
        let i = builder.term(TermSpecification::new("i", TermOperator::Direct, TermEnd::Pin(p), TermEnd::Ground));
        let shot = builder.small_signal_source(SmallSignalSourceSpecification::new("shot", SmallSignalSourceKind::Noise));
        let drive = builder.small_signal_source(SmallSignalSourceSpecification::new("drive", SmallSignalSourceKind::Stimulus));
        let mut function = FunctionSpecification::new("f");
        let v = function.read::<f64>(Read::continuous_pin_value(p));
        let strength = function.write_bytes(Write::small_signal_source_strength(drive), 16);
        function.write::<f64>(Write::step_bound());
        let current = function.write::<f64>(Write::term_value(i));
        function.write::<f64>(Write::small_signal_source_strength(shot));
        function.partial_at(strength, 8, v, 0);
        function.partial(current, v);
        builder.function(function);
        let shared = builder.freeze().expect("the shape freezes");
        let view = ShapeView::of(shared.raw()).expect("the view reads the shape");
        let lengths = FrameLengths::of(&view);
        let f = FunctionIndex::at(0);
        assert_eq!(lengths.read_lengths_of(f), Some([8].as_slice()));
        assert_eq!(lengths.write_lengths_of(f), Some([16, 8, 8, 8].as_slice()));
        assert_eq!(lengths.partials_of(f), Some(2));
        assert_eq!((lengths.read_lengths_of(FunctionIndex::at(1)), lengths.reaction_read_lengths_of(ReactionIndex::at(0))), (None, None));
    }
}
