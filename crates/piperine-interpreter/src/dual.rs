//! Forward-mode dual numbers: a value and its derivatives against the slots of one function.
//! An empty tangent means every derivative is zero, so arithmetic among constants allocates
//! nothing.

use std::ops::{Add, Div, Mul, Neg, Sub};

/// A value and its tangent, one entry per differentiable read of the running function.
#[derive(Debug, Clone, PartialEq)]
pub struct InterpreterDual {
    /// The primal value.
    pub value: f64,
    /// Derivatives with respect to the function's differentiable reads.
    pub derivatives: Vec<f64>,
}

impl InterpreterDual {
    /// A value with no dependence on any read.
    pub fn constant(value: f64) -> InterpreterDual {
        InterpreterDual { value, derivatives: Vec::new() }
    }

    /// The read in `slot` of `slots`: derivative 1 against itself, 0 against the rest.
    pub fn seeded(value: f64, slot: usize, slots: usize) -> InterpreterDual {
        let mut derivatives = vec![0.0; slots];
        derivatives[slot] = 1.0;
        InterpreterDual { value, derivatives }
    }

    /// The tangent entry of `slot`; zero when the tangent is empty or shorter.
    pub fn tangent(&self, slot: usize) -> f64 {
        self.derivatives.get(slot).copied().unwrap_or(0.0)
    }

    /// `f(v)` with derivative `scale · d`.
    fn chain(&self, v: f64, scale: f64) -> InterpreterDual {
        InterpreterDual { value: v, derivatives: self.derivatives.iter().map(|x| scale * x).collect() }
    }

    /// `a·self.d + b·other.d`, entry by entry; an empty side is zero.
    fn combine(&self, a: f64, other: &InterpreterDual, b: f64) -> Vec<f64> {
        if self.derivatives.is_empty() && other.derivatives.is_empty() {
            return Vec::new();
        }
        let n = self.derivatives.len().max(other.derivatives.len());
        (0..n).map(|i| a * self.tangent(i) + b * other.tangent(i)).collect()
    }

    /// The exponential and its derivative, `exp(value)`.
    pub fn exp(&self) -> InterpreterDual {
        let e = self.value.exp();
        self.chain(e, e)
    }

    /// The natural logarithm and its derivative, `1 / value`.
    pub fn ln(&self) -> InterpreterDual {
        self.chain(self.value.ln(), 1.0 / self.value)
    }

    /// The square root and its derivative, `0.5 / sqrt(value)`.
    pub fn sqrt(&self) -> InterpreterDual {
        let s = self.value.sqrt();
        self.chain(s, 0.5 / s)
    }

    /// The derivative is `sign(v)`; at exactly zero it is zero.
    pub fn abs(&self) -> InterpreterDual {
        let sign = if self.value > 0.0 {
            1.0
        } else if self.value < 0.0 {
            -1.0
        } else {
            0.0
        };
        self.chain(self.value.abs(), sign)
    }
}

impl Add for InterpreterDual {
    type Output = InterpreterDual;
    fn add(self, rhs: InterpreterDual) -> InterpreterDual {
        InterpreterDual { value: self.value + rhs.value, derivatives: self.combine(1.0, &rhs, 1.0) }
    }
}

impl Sub for InterpreterDual {
    type Output = InterpreterDual;
    fn sub(self, rhs: InterpreterDual) -> InterpreterDual {
        InterpreterDual { value: self.value - rhs.value, derivatives: self.combine(1.0, &rhs, -1.0) }
    }
}

impl Mul for InterpreterDual {
    type Output = InterpreterDual;
    fn mul(self, rhs: InterpreterDual) -> InterpreterDual {
        InterpreterDual { value: self.value * rhs.value, derivatives: self.combine(rhs.value, &rhs, self.value) }
    }
}

impl Div for InterpreterDual {
    type Output = InterpreterDual;
    fn div(self, rhs: InterpreterDual) -> InterpreterDual {
        let q = self.value / rhs.value;
        InterpreterDual { value: q, derivatives: self.combine(1.0 / rhs.value, &rhs, -q / rhs.value) }
    }
}

impl Neg for InterpreterDual {
    type Output = InterpreterDual;
    fn neg(self) -> InterpreterDual {
        self.chain(-self.value, -1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::InterpreterDual;

    const POINTS: [(f64, f64); 3] = [(0.5, 2.0), (1.7, -0.3), (3.0, 4.5)];

    /// The dual-number arithmetic oracle: tolerant comparison and seeded operand pairs.
    struct DualOracle;

    impl DualOracle {
        fn close(a: f64, b: f64) -> bool {
            (a - b).abs() <= 1e-12 * a.abs().max(b.abs()).max(1.0)
        }

        /// `x` seeded in slot 0 and `y` in slot 1 of two.
        fn pair(x: f64, y: f64) -> (InterpreterDual, InterpreterDual) {
            (InterpreterDual::seeded(x, 0, 2), InterpreterDual::seeded(y, 1, 2))
        }
    }

    #[test]
    fn add_and_sub_follow_the_sum_rule() {
        for (x, y) in POINTS {
            let (a, b) = DualOracle::pair(x, y);
            let s = a.clone() + b.clone();
            assert_eq!((s.value, s.derivatives), (x + y, vec![1.0, 1.0]));
            let t = a - b;
            assert_eq!((t.value, t.derivatives), (x - y, vec![1.0, -1.0]));
        }
    }

    #[test]
    fn mul_follows_the_product_rule() {
        for (x, y) in POINTS {
            let (a, b) = DualOracle::pair(x, y);
            let p = a * b;
            assert!(DualOracle::close(p.value, x * y));
            assert!(DualOracle::close(p.derivatives[0], y) && DualOracle::close(p.derivatives[1], x));
        }
    }

    #[test]
    fn div_follows_the_quotient_rule() {
        for (x, y) in POINTS {
            let (a, b) = DualOracle::pair(x, y);
            let q = a / b;
            assert!(DualOracle::close(q.value, x / y));
            assert!(DualOracle::close(q.derivatives[0], 1.0 / y) && DualOracle::close(q.derivatives[1], -x / (y * y)));
        }
    }

    #[test]
    fn neg_flips_value_and_tangent() {
        for (x, _) in POINTS {
            let n = -InterpreterDual::seeded(x, 0, 1);
            assert_eq!((n.value, n.derivatives), (-x, vec![-1.0]));
        }
    }

    #[test]
    fn exp_ln_sqrt_have_their_analytic_derivatives() {
        for (x, _) in POINTS {
            let a = InterpreterDual::seeded(x, 0, 1);
            let e = a.exp();
            assert!(DualOracle::close(e.value, x.exp()) && DualOracle::close(e.derivatives[0], x.exp()));
            let l = a.ln();
            assert!(DualOracle::close(l.value, x.ln()) && DualOracle::close(l.derivatives[0], 1.0 / x));
            let s = a.sqrt();
            assert!(DualOracle::close(s.value, x.sqrt()) && DualOracle::close(s.derivatives[0], 0.5 / x.sqrt()));
        }
    }

    #[test]
    fn the_chain_rule_composes() {
        // d/dx exp(x * x) = 2x exp(x^2)
        for (x, _) in POINTS {
            let a = InterpreterDual::seeded(x, 0, 1);
            let r = (a.clone() * a).exp();
            assert!(DualOracle::close(r.derivatives[0], 2.0 * x * (x * x).exp()));
        }
    }

    #[test]
    fn abs_has_the_derivative_of_sign() {
        for (x, _) in POINTS {
            let pos = InterpreterDual::seeded(x, 0, 1).abs();
            assert_eq!((pos.value, pos.derivatives), (x, vec![1.0]));
            let neg = InterpreterDual::seeded(-x, 0, 1).abs();
            assert_eq!((neg.value, neg.derivatives), (x, vec![-1.0]));
        }
        assert_eq!(InterpreterDual::seeded(0.0, 0, 1).abs().derivatives, vec![0.0]);
    }

    #[test]
    fn constants_allocate_no_tangent() {
        let (a, b) = (InterpreterDual::constant(2.0), InterpreterDual::constant(3.0));
        for r in [a.clone() + b.clone(), a.clone() - b.clone(), a.clone() * b.clone(), a.clone() / b, -a.clone(), a.exp()] {
            assert!(r.derivatives.is_empty() && r.derivatives.capacity() == 0);
        }
    }

    #[test]
    fn a_constant_among_seeded_keeps_the_tangent_of_the_seeded() {
        let x = InterpreterDual::seeded(3.0, 1, 2);
        let r = InterpreterDual::constant(2.0) * x;
        assert_eq!((r.value, r.derivatives.clone()), (6.0, vec![0.0, 2.0]));
        assert_eq!(r.tangent(5), 0.0);
    }
}
