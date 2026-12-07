//! The finite-difference verifier of declared partials (abi.md §8): purity
//! (F1) lets a function be re-run at perturbed inputs, so each declared
//! partial is compared with a central difference. It calls nothing but
//! `DeviceHandle::evaluate`.

use crate::caller::{CallError, DeviceHandle};
use crate::shape::index::{FunctionIndex, WritePosition};
use crate::shape::present_frames::PresentFrameMap;
use crate::shape::specification::{Aspect, FunctionSpecification, PartialSpecification};
use crate::shape::view::ShapeView;

/// One declared partial that disagrees with its finite difference.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mismatch {
    /// The partial's index in the function's `partials`.
    pub partial: u32,
    /// Derivative returned by the device for the seeded partial.
    pub declared: f64,
    /// Central finite-difference approximation of the derivative.
    pub finite: f64,
}

/// The verifier's answer for one function at one point.
#[derive(Clone, Debug, PartialEq)]
pub enum VerifyVerdict {
    /// Every declared partial agrees with its finite difference.
    Exact,
    /// The function writes limit input `limit` and its `LIMITED` differs from
    /// `PROPOSED` here: the point is skipped and nothing is compared (§8).
    Skipped {
        /// Index of the limit input whose proposed and limited values differ.
        limit: u32,
    },
    /// Declared partials that do not agree with their finite differences.
    Mismatch(Vec<Mismatch>),
}

impl VerifyVerdict {
    /// The little-endian `f64` at byte `at` of `bytes`.
    fn f64_at(bytes: &[u8], at: u32) -> f64 {
        let at = at as usize;
        f64::from_le_bytes(bytes[at..at + 8].try_into().expect("8 bytes"))
    }

    /// Verifies every declared partial of function `k` of `handle` at the point
    /// `input` (the bytes of each read cell). A partial passes when
    /// `|declared − finite| ≤ rel_tol · max(|declared|, |finite|)` plus the
    /// central difference's own round-off, `4 ε · max(|f(x+h)|, |f(x−h)|) / 2h`.
    /// The step is `h = 1e-6 · max(1, |x|)`. A non-finite declared value or
    /// finite difference is a mismatch, never a pass.
    /// A function that faults at the point returns its `CallError`.
    /// Kept for the parity host that verifies a device's declared partials (`piperine-parity` `tests/source_tables.rs`).
    pub fn of_partials(handle: &DeviceHandle, k: u32, input: &[Vec<u8>], rel_tol: f64) -> Result<VerifyVerdict, CallError> {
        let view = ShapeView::of(handle.shape()).map_err(|refused| FunctionCall::fault(format!("the shape is unreadable: {refused}")))?;
        let specification = view.tables().functions.get(k as usize).ok_or_else(|| FunctionCall::fault(format!("function {k} does not exist")))?;
        let call = FunctionCall { handle, function: FunctionIndex::at(k), frames: PresentFrameMap::of(&view), partials: specification.partials.len() };
        let (out, jacobian) = call.run(input, &vec![1u8; call.partials])?;
        if let Some(limit) = call.active_limit(specification, &out) {
            return Ok(VerifyVerdict::Skipped { limit });
        }
        let mut mismatches = Vec::new();
        for (position, partial) in specification.partials.iter().enumerate() {
            let declared = jacobian[position];
            let finite = call.finite_difference(partial, input)?;
            if Self::differs(declared, finite, rel_tol) {
                mismatches.push(Mismatch { partial: position as u32, declared, finite: finite.value });
            }
        }
        Ok(if mismatches.is_empty() { VerifyVerdict::Exact } else { VerifyVerdict::Mismatch(mismatches) })
    }

    /// Whether a declared partial and its central difference disagree beyond `rel_tol` and the difference's round-off,
    /// or either is not finite.
    fn differs(declared: f64, finite: FiniteDifference, rel_tol: f64) -> bool {
        let off = (declared - finite.value).abs() > rel_tol * declared.abs().max(finite.value.abs()) + finite.rounding_error;
        off || !declared.is_finite() || !finite.value.is_finite()
    }
}

/// A central difference and its own round-off, `4 ε · max(|f(x+h)|, |f(x−h)|) / 2h`.
#[derive(Clone, Copy)]
struct FiniteDifference {
    /// `(f(x+h) − f(x−h)) / 2h`.
    value: f64,
    /// The round-off of the difference.
    rounding_error: f64,
}

/// One function of an instance called at points around the verified one, through its present frames.
struct FunctionCall<'a> {
    /// The instance.
    handle: &'a DeviceHandle,
    /// The function verified.
    function: FunctionIndex,
    /// The present cells of the instance's shape.
    frames: PresentFrameMap,
    /// How many partials the function declares.
    partials: usize,
}

impl FunctionCall<'_> {
    /// A fault the verifier reports itself, with `message`.
    fn fault(message: String) -> CallError {
        CallError { status: crate::raw::status::FAULT, code: 0, message }
    }

    /// The function at `input` with the partials `seed` asks for: the bytes of each write cell and the partials.
    fn run(&self, input: &[Vec<u8>], seed: &[u8]) -> Result<(Vec<Vec<u8>>, Vec<f64>), CallError> {
        let lengths = self.frames.write_lengths(self.function).unwrap_or_default();
        let mut out: Vec<Vec<u8>> = lengths.iter().map(|length| vec![0u8; *length]).collect();
        let mut jacobian = vec![0.0; self.partials];
        let reads: Vec<&[u8]> = input.iter().map(Vec::as_slice).collect();
        let mut outs: Vec<&mut [u8]> = out.iter_mut().map(Vec::as_mut_slice).collect();
        self.handle.evaluate(self.function.position(), &reads, &mut outs, seed, &mut jacobian)?;
        Ok((out, jacobian))
    }

    /// The present cell where write `write` starts.
    fn first_cell(&self, write: usize) -> usize {
        self.frames.write_cells(self.function, WritePosition::at(write as u32)).map_or(usize::MAX, |cells| cells[0].cell as usize)
    }

    /// ABI §8: the first limit the function writes whose value differs from its proposed value in `out`, if any.
    fn active_limit(&self, specification: &FunctionSpecification<'_>, out: &[Vec<u8>]) -> Option<u32> {
        let writes = &specification.writes;
        writes.iter().enumerate().filter(|(_, proposed)| proposed.write.aspect() == Aspect::LimitProposed).find_map(|(proposed_at, proposed)| {
            let value_at = writes.iter().position(|w| w.write.aspect() == Aspect::LimitValue && w.write.index() == proposed.write.index())?;
            let differs = VerifyVerdict::f64_at(&out[self.first_cell(proposed_at)], 0) != VerifyVerdict::f64_at(&out[self.first_cell(value_at)], 0);
            differs.then(|| proposed.write.index())
        })
    }

    /// The central difference of the written value `partial` names against its read, with the step `h = 1e-6 · max(1, |x|)`.
    fn finite_difference(&self, partial: &PartialSpecification, input: &[Vec<u8>]) -> Result<FiniteDifference, CallError> {
        let read = partial.read.position() as usize;
        let x = VerifyVerdict::f64_at(&input[read], partial.read_offset);
        let h = 1e-6 * x.abs().max(1.0);
        let moved = |value: f64| -> Vec<Vec<u8>> {
            let mut moved = input.to_vec();
            let at = partial.read_offset as usize;
            moved[read][at..at + 8].copy_from_slice(&value.to_le_bytes());
            moved
        };
        let cells = self.frames.write_cells(self.function, partial.write).unwrap_or_default();
        let written = cells.iter().rev().find(|cell| cell.byte_offset <= partial.write_offset).copied().unwrap_or_default();
        let (cell, offset) = (written.cell as usize, partial.write_offset - written.byte_offset);
        let zero_seed = vec![0u8; self.partials];
        let (xp, xm) = (x + h, x - h);
        let (plus, _) = self.run(&moved(xp), &zero_seed)?;
        let (minus, _) = self.run(&moved(xm), &zero_seed)?;
        let (fp, fm) = (VerifyVerdict::f64_at(&plus[cell], offset), VerifyVerdict::f64_at(&minus[cell], offset));
        Ok(FiniteDifference { value: (fp - fm) / (xp - xm), rounding_error: 4.0 * f64::EPSILON * fp.abs().max(fm.abs()) / (xp - xm) })
    }
}
