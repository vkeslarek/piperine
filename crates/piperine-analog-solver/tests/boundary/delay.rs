//! `DELAY` terms read by the order their model names (§14.6, ABI §6.1): over an accepted history, `Quadratic` reads
//! the quadratic through the two neighbouring points and the point before them, so a quadratic is read back exactly, inside
//! the accepted history and inside the present step; `Mixed` reads that quadratic unless it leaves the range of the three
//! values, the line then; `Linear` reads the line. Every point and time is a small dyadic number, so each value is exact.

use piperine_abi::shape::specification::DelayInterpolation;
use piperine_analog_solver::device::Delayed;

/// The histories of these tests.
struct Histories;

impl Histories {
    /// The accepted points `points`, with a bound no read here reaches past.
    fn of(points: &[(f64, f64)]) -> Delayed {
        let mut history = Delayed::default();
        for &(t, v) in points {
            history.push(t, v, 100.0);
        }
        history
    }

    /// `v = t²` at 0, 1 and 2.
    fn square() -> Delayed {
        Self::of(&[(0.0, 0.0), (1.0, 1.0), (2.0, 4.0)])
    }
}

#[test]
fn sm25_ac2_quadratic_order_reads_a_quadratic_back() {
    // SM-25 AC 2: at 1.5, between 1 and 2 with 0 before them, the quadratic is 1.5² = 2.25, where the line gives 2.5
    let square = Histories::square();
    assert_eq!(square.at(1.5, 3.0, DelayInterpolation::Quadratic, 9.0), (2.25, 0.0));
    assert_eq!(square.at(1.5, 3.0, DelayInterpolation::Linear, 9.0), (2.5, 0.0));
    // inside the present step, from 2 to 3: the points 1 and 2 and the current value; at 2.5 the history weighs
    // `-1/8 · 1 + 3/4 · 4` and the current value 3/8, so the current 9 = 3² reads 6.25 = 2.5²
    let (history, weight) = square.at(2.5, 3.0, DelayInterpolation::Quadratic, 9.0);
    assert_eq!((history, weight), (2.875, 0.375));
    assert_eq!(history + weight * 9.0, 6.25);
    // the line inside the present step weighs the last point and the current value alone
    assert_eq!(square.at(2.5, 3.0, DelayInterpolation::Linear, 9.0), (2.0, 0.5));
    // between the first two points no point is before them: the read is the line
    assert_eq!(square.at(0.5, 3.0, DelayInterpolation::Quadratic, 9.0), (0.5, 0.0));
}

#[test]
fn sm25_ac3_mixed_order_is_linear_where_the_quadratic_leaves_the_range() {
    // SM-25 AC 3: through (0, 1), (1, 0), (2, 0) the quadratic at 1.5 is -1/8, below the range [0, 1] of the three values,
    // so `Mixed` reads the line, 0; `Quadratic` keeps -1/8
    let dip = Histories::of(&[(0.0, 1.0), (1.0, 0.0), (2.0, 0.0)]);
    assert_eq!(dip.at(1.5, 3.0, DelayInterpolation::Quadratic, 0.0), (-0.125, 0.0));
    assert_eq!(dip.at(1.5, 3.0, DelayInterpolation::Mixed, 0.0), (0.0, 0.0));
    // a quadratic within the range is kept: 2.25 lies in [0, 4]
    assert_eq!(Histories::square().at(1.5, 3.0, DelayInterpolation::Mixed, 9.0), (2.25, 0.0));
    // inside the present step the current value is one of the three: with (1, 1), (2, 0) and a current 0 at 3, the quadratic
    // at 2.5 is -1/8, below [0, 1], so the read is the line, half the current value; a current 4 makes the range [0, 4], which
    // holds the quadratic `-1/8 + 3/8 · 4` = 11/8, so it is kept
    let step = Histories::of(&[(1.0, 1.0), (2.0, 0.0)]);
    assert_eq!(step.at(2.5, 3.0, DelayInterpolation::Mixed, 0.0), (0.0, 0.5));
    assert_eq!(step.at(2.5, 3.0, DelayInterpolation::Quadratic, 0.0), (-0.125, 0.375));
    assert_eq!(step.at(2.5, 3.0, DelayInterpolation::Mixed, 4.0), (-0.125, 0.375));
}
