//! The last period of a run: the steps a Fourier table is computed from, kept beside the run's own table, whatever that table
//! keeps (`print_step`, `from`, a table file).

use piperine_solver::prelude::Seconds;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use piperine_solver::prelude::{StepObserver, StepView};

use crate::failure::Failure;
use crate::fourier::{Fourier, FourierTable};
use crate::probe::Column;
use crate::recorder::{Read, Tap};
use crate::request::FourierRequest;
use crate::table::{Table, TableCell};

/// The accepted steps of the last period of a fundamental, of the printed analog signals: the steps at or after
/// `latest - 1/fundamental` and the one before them, however long the run.
pub(super) struct FourierWindow {
    /// The fundamental and the count of harmonics.
    request: FourierRequest,
    /// Where each signal sits in a step, as the run's recorder resolved it.
    columns: Vec<Column>,
    /// The name of each signal, as the run's table names its column.
    labels: Vec<String>,
    /// The time and the values of each step kept, oldest first.
    steps: VecDeque<(f64, Vec<TableCell>)>,
    /// The first step that could not be read: no step is kept after it.
    failure: Option<Failure>,
}

impl FourierWindow {
    /// A window over the signals `columns`, named `labels` (one each, in order), for the tables of `request`.
    pub(super) fn new(request: FourierRequest, columns: Vec<Column>, labels: Vec<String>) -> FourierWindow {
        FourierWindow { request, columns, labels, steps: VecDeque::new(), failure: None }
    }

    /// One accepted step at `time`, its values read by `read`; the steps the last period no longer reaches are dropped.
    fn step(&mut self, time: f64, read: &Read<'_>) {
        if self.failure.is_some() {
            return;
        }
        let cells = self
            .columns
            .iter()
            .zip(&self.labels)
            .map(|(column, label)| read(column)?.ok_or_else(|| Failure::Backend(format!("the step at {time} holds no value for `{label}`"))))
            .collect::<Result<Vec<_>, Failure>>();
        match cells {
            Ok(cells) => self.steps.push_back((time, cells)),
            Err(failure) => {
                self.failure = Some(failure);
                return;
            }
        }
        let start = time - 1.0 / self.request.fundamental;
        // the oldest step goes once the one after it is itself before the start: that one is then the step before the window
        while self.steps.get(1).is_some_and(|(second, _)| *second < start) {
            self.steps.pop_front();
        }
    }

    /// The Fourier table of each signal over the last period kept, in print order. A run that ended before one period,
    /// which a `finish` of the model does, is `P0010` naming `fourier` and the time it ended.
    pub(super) fn tables(&mut self) -> Result<Vec<FourierTable>, Failure> {
        if let Some(failure) = self.failure.take() {
            return Err(failure);
        }
        let period = 1.0 / self.request.fundamental;
        let first = self.steps.front().map(|(time, _)| *time);
        let end = self.steps.back().map_or(0.0, |(time, _)| *time);
        // the slack is the rounding of `end - period`, as `Fourier::of` reads it
        if !first.is_some_and(|first| first <= end - period + Fourier::SPAN_SLACK * period) {
            let message = format!("`fourier`: the run ended at {end}, before one period of {period} was kept", end = Seconds(end), period = Seconds(period));
            return Err(Failure::Host { code: "P0010", message });
        }
        let mut columns = vec!["time".to_string()];
        columns.extend(self.labels.iter().cloned());
        let rows = self
            .steps
            .iter()
            .map(|(time, cells)| std::iter::once(TableCell::Real(*time)).chain(cells.iter().cloned()).collect())
            .collect();
        let table = Table::new(columns, rows);
        self.labels.iter().map(|label| Fourier::of(&table, label, &self.request)).collect()
    }
}

/// The step observer of a run with `fourier`: each step goes to the run's recorder and to the window.
pub(super) struct WindowTap {
    /// The steps of the last period.
    pub(super) window: Rc<RefCell<FourierWindow>>,
    /// The recorder's observer.
    pub(super) next: Tap,
}

impl StepObserver for WindowTap {
    fn step(&mut self, step: &StepView<'_>) {
        self.next.step(step);
        self.window.borrow_mut().step(step.time(), &|column| Tap::cell(column, step));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_keeps_one_period_of_steps() {
        // HAN-05 AC 3: 10 000 steps of 1 us at 1 kHz leave the 1000 steps of a period, its two ends and the one before
        let mut window = FourierWindow::new(FourierRequest::new(1e3), vec![Column::Unknown { index: Some(0), minus: None }], vec!["v".into()]);
        for index in 0..10_000 {
            window.step(f64::from(index) * 1e-6, &|_| Ok(Some(TableCell::Real(1.0))));
        }
        assert!(window.steps.len() <= 1002, "{} steps held", window.steps.len());
        assert!(window.steps.len() >= 1000, "{} steps held", window.steps.len());
    }
}
