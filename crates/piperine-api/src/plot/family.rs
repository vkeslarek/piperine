//! `Plot::family`: the plot of the points of a sweep, one curve for each point and signal, over the analysis's own abscissa,
//! on one set of axes. A curve is labelled by the values its point sets.

use super::{Plot, PlotMember};
use crate::failure::Failure;
use crate::host_value::HostValue;
use crate::request::RequestAnalysis;
use crate::table::Table;

impl Plot {
    /// The plot of `points`, each the values a point of a sweep sets and the table of its run of `analysis`: what
    /// [`Plot::of`] draws of one table, drawn of them all on shared axes, each signal labelled
    /// `<signal> (<path> = <value>, ..)`. The points need not share their abscissae. The failures are [`Plot::of`]'s.
    pub fn family(points: &[(Vec<(String, HostValue)>, Table)], analysis: &RequestAnalysis) -> Result<Plot, Failure> {
        let members = points.iter().map(|(values, table)| PlotMember::of(PlotMember::suffix_of(values), table)).collect::<Result<Vec<_>, Failure>>()?;
        Plot::drawn(&members, analysis)
    }
}

impl PlotMember {
    /// `<path> = <value>, ..`, each value as a host writes it.
    fn suffix_of(values: &[(String, HostValue)]) -> String {
        let each: Vec<String> = values.iter().map(|(path, value)| format!("{path} = {}", value.shown())).collect();
        each.join(", ")
    }
}

#[cfg(test)]
mod tests {
    use crate::failure::Failure;
    use crate::host_value::HostValue;
    use crate::plot::Plot;
    use crate::request::{RequestAnalysis, RequestGrid};
    use crate::table::{Table, TableCell};

    /// The points these tests plot.
    struct Members;

    impl Members {
        /// The point that sets `Top.r` to `r`, with `rows` of reals under `columns`.
        fn point(r: f64, columns: &[&str], rows: &[&[f64]]) -> (Vec<(String, HostValue)>, Table) {
            let column = |name: &&str| match (name.strip_prefix("mag(").and_then(|rest| rest.strip_suffix(')')), name.strip_prefix("phase(").and_then(|rest| rest.strip_suffix(')'))) {
                (Some(signal), _) => crate::table::TableColumn::magnitude(signal, Some(0)),
                (_, Some(signal)) => crate::table::TableColumn::phase(signal, Some(0)),
                _ => crate::table::TableColumn::from(*name),
            };
            let table = Table::of(columns.iter().map(column).collect(), rows.iter().map(|row| row.iter().map(|v| TableCell::Real(*v)).collect()).collect());
            (vec![("Top.r".to_string(), HostValue::Real(r))], table)
        }
    }

    #[test]
    fn a_family_has_a_curve_per_point_over_its_own_abscissae_on_shared_axes() {
        // the plot area is x = 70..780, y = 430..20 (CLI-22 AC 3); the shared axes are time 0..4 and value 0..8, so the
        // second point's curve, time 0..2 at 4, is at y = 430 - 410 * 4 / 8 = 225 and ends at x = 70 + 710 * 2 / 4 = 425
        let points = [Members::point(1e3, &["time", "v"], &[&[0.0, 0.0], &[4.0, 8.0]]), Members::point(2e3, &["time", "v"], &[&[0.0, 4.0], &[2.0, 4.0]])];
        let analysis = RequestAnalysis::Transient { stop: 4.0, max_step: None, print_step: None, from: None };
        let plot = Plot::family(&points, &analysis).unwrap_or_else(|f| panic!("{f}"));
        let panel = &plot.panels[0];
        assert_eq!(panel.series.iter().map(|s| s.label.as_str()).collect::<Vec<_>>(), ["v (Top.r = 1000)", "v (Top.r = 2000)"]);
        assert_eq!((panel.horizontal_axis.min, panel.horizontal_axis.max), (0.0, 4.0));
        assert_eq!((panel.vertical_axis.min, panel.vertical_axis.max), (0.0, 8.0));
        assert_eq!(panel.series[0].runs, [vec![(70.0, 430.0), (780.0, 20.0)]]);
        assert_eq!(panel.series[1].runs, [vec![(70.0, 225.0), (425.0, 225.0)]]);
    }

    #[test]
    fn an_ac_family_has_each_point_in_both_panels() {
        let columns = ["freq", "mag(Top.out)", "phase(Top.out)"];
        let points = [Members::point(1e3, &columns, &[&[1e3, 1.0, 0.0], &[1e5, 0.1, -90.0]]), Members::point(2e3, &columns, &[&[1e3, 0.5, -45.0], &[1e5, 0.01, -90.0]])];
        let analysis = RequestAnalysis::Ac { from: 1e3, to: 1e5, grid: RequestGrid::PerDecade(1) };
        let plot = Plot::family(&points, &analysis).unwrap_or_else(|f| panic!("{f}"));
        assert_eq!(plot.panels.len(), 2);
        for panel in &plot.panels {
            assert_eq!(panel.series.iter().map(|s| s.label.as_str()).collect::<Vec<_>>(), ["Top.out (Top.r = 1000)", "Top.out (Top.r = 2000)"]);
        }
        // the magnitude axis spans both points: 0 dB of the first and -40 dB of the second
        assert_eq!((plot.panels[0].vertical_axis.min, plot.panels[0].vertical_axis.max), (-40.0, 0.0));
    }

    #[test]
    fn a_family_of_no_point_has_nothing_to_draw() {
        let analysis = RequestAnalysis::Transient { stop: 1.0, max_step: None, print_step: None, from: None };
        match Plot::family(&[], &analysis) {
            Err(Failure::Backend(message)) => assert!(message.contains("no row"), "{message}"),
            other => panic!("no row to plot, found {other:?}"),
        }
    }
}
