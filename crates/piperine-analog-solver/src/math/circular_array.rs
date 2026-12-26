//! `CircularArrayBuffer2` — a fixed-capacity circular history of solution
//! rows: the integration scheme's time window with zero hot-path
//! allocation.
use crate::math::initial_value::InitialValue;
use crate::math::linear::AsIndex;
use crate::math::number::NumberScalar;
use ndarray::{Array1, Array2, ArrayView1, ArrayViewMut1};
use num_traits::Zero;

/// Fixed-capacity history of equally sized solution rows, newest first by lookback.
#[derive(Debug)]
pub struct CircularArrayBuffer2<V> {
    buffer: Array2<V>,
    cursor: usize,
    count: usize,
}

impl<V: Clone> Clone for CircularArrayBuffer2<V> {
    fn clone(&self) -> Self {
        let Self { buffer, cursor, count } = self;
        Self { buffer: buffer.clone(), cursor: *cursor, count: *count }
    }

    /// Copies into the rows it has: a checkpoint is taken at every step.
    fn clone_from(&mut self, source: &Self) {
        let Self { buffer, cursor, count } = source;
        self.buffer.clone_from(buffer);
        (self.cursor, self.count) = (*cursor, *count);
    }
}

impl<V: Zero + Clone> CircularArrayBuffer2<V> {
    /// Returns an empty history with nonzero row capacity and the given row width.
    pub fn new(capacity: usize, size: usize) -> Self {
        assert!(capacity > 0, "Capacity must be non-zero");
        Self {
            buffer: Array2::zeros((capacity, size)),
            cursor: 0,
            count: 0,
        }
    }

    /// Appends a solution row, overwriting the oldest row when full.
    pub fn push(&mut self, values: &ArrayView1<V>) {
        assert_eq!(
            values.len(),
            self.buffer.ncols(),
            "Push size does not match number of variables"
        );

        let mut row = self.buffer.row_mut(self.cursor);
        row.assign(values);

        self.cursor = (self.cursor + 1) % self.buffer.nrows();

        if self.count < self.buffer.nrows() {
            self.count += 1;
        }
    }

    /// Returns a row by lookback from the newest, or `None` outside the history.
    pub fn view(&self, lookback: usize) -> Option<ArrayView1<'_, V>> {
        if lookback > self.count {
            None
        } else {
            let idx = self.get_physical_index(lookback);
            Some(self.buffer.row(idx?))
        }
    }

    /// Returns a mutable row by lookback from the newest, or `None` outside the history.
    pub fn view_mut(&mut self, lookback: usize) -> Option<ArrayViewMut1<'_, V>> {
        let idx = self.get_physical_index(lookback);
        Some(self.buffer.row_mut(idx?))
    }

    /// Returns the newest solution row, or `None` for an empty history.
    pub fn latest(&self) -> Option<ArrayView1<'_, V>> {
        if self.count == 0 { None } else { self.view(0) }
    }

    /// Returns the newest solution row mutably, or `None` for an empty history.
    pub fn latest_mut(&mut self) -> Option<ArrayViewMut1<'_, V>> {
        if self.count == 0 {
            None
        } else {
            self.view_mut(0)
        }
    }

    /// Returns the number of stored solution rows.
    pub fn len(&self) -> usize {
        self.count
    }

    /// Returns the number of variables in each solution row.
    pub fn size(&self) -> usize {
        self.buffer.ncols()
    }

    /// Returns whether the history has no solution rows.
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// Maps a valid lookback to its backing row, or returns `None`.
    fn get_physical_index(&self, lookback: usize) -> Option<usize> {
        if lookback >= self.count || self.count == 0 {
            None
        } else {
            let capacity = self.buffer.nrows();
            // Safe: lookback < count, and cursor is always < capacity
            Some((self.cursor + capacity - 1 - lookback) % capacity)
        }
    }
}

impl<V: NumberScalar> CircularArrayBuffer2<V> {
    /// Overlays `initial_values` on the latest row of the history, pushed as a new row.
    pub fn apply_current_voltage<A: AsIndex>(&mut self, initial_values: Vec<InitialValue<A, V>>) {
        // Overlay the initial values on the latest state (e.g. user `ic`
        // on top of the DC point) rather than zeroing unrelated nodes.
        let base = self
            .latest()
            .map(|row| row.to_owned())
            .unwrap_or_else(|| Array1::zeros(self.size()));
        self.push(&base.view());

        let size = self.size();
        if let Some(mut row) = self.latest_mut() {
            for iv in initial_values {
                if let Some(idx) = iv.reference.as_index() {
                    // Indices out of bounds here mean the circuit builder passed
                    // an initial value referencing a variable the buffer does
                    // not know about — a programming invariant, not a runtime
                    // user-input error. `debug_assert!` keeps the loud failure
                    // in tests and dev builds while staying out of the way in
                    // release (AGENTS.md: never panic on user input).
                    debug_assert!(
                        idx < size,
                        "Initial Value index {} is out of bounds for buffer size {}",
                        idx,
                        size
                    );
                    if let Some(cell) = row.get_mut(idx) {
                        *cell = iv.value;
                    }
                }
            }
        }
    }
}
