//! `TwinAnswers`: what a device answers to the same read bytes, as text: the bytes and partials of each function and the
//! commits and flow of each reaction.

use piperine_abi::caller::DeviceHandle;
use piperine_abi::validate::Access;

/// The answers of one instance over a fixed set of read points.
pub struct TwinAnswers;

impl TwinAnswers {
    /// How many points each function and reaction is asked at.
    const POINTS: usize = 4;

    /// Read bytes for cells of the lengths `lens` at point `point`: an `F64` is a moderate positive real that moves with the
    /// read and the point, a byte alternates between 0 and 1 over the points and the reads, any other cell is zeros.
    fn point(lens: &[usize], point: usize) -> Vec<Vec<u8>> {
        lens.iter()
            .enumerate()
            .map(|(read, len)| match len {
                8 => (0.3 + 0.13 * read as f64 + 0.21 * point as f64).to_le_bytes().to_vec(),
                1 => vec![((point + read) % 2) as u8],
                other => vec![0u8; *other],
            })
            .collect()
    }

    /// The answers of every function and reaction of `handle`, one line per point.
    pub fn of(handle: &mut DeviceHandle) -> Vec<String> {
        let mut lines = Self::functions(handle);
        lines.extend(Self::reactions(handle));
        lines
    }

    /// One line per function and point: the bytes of each write and the bits of each partial.
    fn functions(handle: &DeviceHandle) -> Vec<String> {
        let shape = handle.shape();
        let mut lines = Vec::new();
        for (k, function) in shape.functions.iter().enumerate() {
            let reads = shape.cell_lens(&function.reads, Access::FunctionRead).expect("the reads of a function are cells of the shape");
            let writes = shape.cell_lens(&function.writes, Access::FunctionWrite).expect("the writes of a function are cells of the shape");
            let partials = function.partials.len();
            for point in 0..Self::POINTS {
                let input = Self::point(&reads, point);
                let mut output: Vec<Vec<u8>> = writes.iter().map(|len| vec![0u8; *len]).collect();
                let mut jacobian = vec![0.0; partials];
                let slices: Vec<&[u8]> = input.iter().map(Vec::as_slice).collect();
                let mut buffers: Vec<&mut [u8]> = output.iter_mut().map(Vec::as_mut_slice).collect();
                let result = handle.evaluate(k as u32, &slices, &mut buffers, &vec![1u8; partials], &mut jacobian);
                let bits: Vec<u64> = jacobian.iter().map(|partial| partial.to_bits()).collect();
                lines.push(format!("function {k} point {point}: {:?} writes={output:?} partials={bits:?}", result.map_err(|error| error.message)));
            }
        }
        lines
    }

    /// One line per reaction and point: the commits it made in order and what it asked of the analysis.
    fn reactions(handle: &mut DeviceHandle) -> Vec<String> {
        let reactions = handle.shape().reactions.len();
        let mut lines = Vec::new();
        for k in 0..reactions {
            let reads = {
                let shape = handle.shape();
                let reaction = shape.reactions.iter().nth(k).expect("the reaction is in the shape");
                shape.cell_lens_of(&reaction.reads, &reaction.elements, Access::ReactionRead).expect("the reads of a reaction are cells of the shape")
            };
            for point in 0..Self::POINTS {
                let input = Self::point(&reads, point);
                let slices: Vec<&[u8]> = input.iter().map(Vec::as_slice).collect();
                let mut commits = Vec::new();
                let flow = handle.react(k as u32, &slices, &mut |commit| {
                    commits.push(format!("{commit:?}"));
                    piperine_abi::raw::status::OK
                });
                lines.push(format!("reaction {k} point {point}: {:?} commits={commits:?}", flow.map_err(|error| error.message)));
            }
        }
        lines
    }
}
