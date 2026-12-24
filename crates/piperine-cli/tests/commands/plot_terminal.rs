//! `--plot -` through the binary: the text plot on standard output after the table or the `wrote` line, for one run and
//! for a sweep, from the flag and from the run's key, and no file named `-`.

use std::process::Output;

use super::process::PiperineProcess;
use super::project_directories::ProjectDirectory;

/// What a run with a text plot printed.
struct Printed;

impl Printed {
    /// The lines of a command that exited 0.
    fn lines(out: &Output) -> Vec<String> {
        PiperineProcess::stdout_of(out).lines().map(str::to_string).collect()
    }

    /// The line that is `line`, which is there once.
    fn at(lines: &[String], line: &str) -> usize {
        let found: Vec<usize> = lines.iter().enumerate().filter(|(_, l)| *l == line).map(|(i, _)| i).collect();
        assert_eq!(found.len(), 1, "`{line}` once in\n{}", lines.join("\n"));
        found[0]
    }

    /// The plot of the run `step` of `examples/rc`, from the line `value` on: the 1 V of `Step.vin` along the top of the
    /// 0..1 range, which `Step.vout`, drawn second, leaves from the bottom left and reaches at the right (1 - exp(-5) is
    /// within a row of 1).
    fn is_the_step(plot: &[String]) {
        let text = plot.join("\n");
        assert_eq!(plot[1], format!("1 +{}+", "-".repeat(96)), "{text}");
        assert_eq!(plot[24], format!("0 +{}+", "-".repeat(96)), "{text}");
        assert!(plot[2].starts_with("  |*") && plot[2].ends_with("+|"), "{text}");
        assert!(plot[23].starts_with("  |+"), "{text}");
        assert!(plot[25].contains(" time "), "{text}");
        assert_eq!(plot[26..], ["* Step.vin", "+ Step.vout"], "{text}");
    }
}

#[test]
fn a_text_plot_follows_the_table() {
    let project = ProjectDirectory::rc_copy();
    let lines = Printed::lines(&PiperineProcess::piperine_in(project.path(), &["run", "step", "--plot", "-"]));
    let header = lines.iter().position(|l| PiperineProcess::cells(l) == ["time", "Step.vin", "Step.vout"]).expect("the table's header");
    let plot = Printed::at(&lines, "value");
    // the six rows of `stop = 5e-6`, `print_step = 1e-6`, and nothing between them and the plot
    assert_eq!(plot - header - 1, 6, "{}", lines.join("\n"));
    Printed::is_the_step(&lines[plot..]);
}

#[test]
fn a_text_plot_follows_the_wrote_line_of_a_csv() {
    let project = ProjectDirectory::rc_copy();
    let lines = Printed::lines(&PiperineProcess::piperine_in(project.path(), &["run", "step", "--csv", "step.csv", "--plot", "-"]));
    let wrote = Printed::at(&lines, "wrote step.csv (6 rows)");
    assert_eq!(Printed::at(&lines, "value"), wrote + 1, "{}", lines.join("\n"));
    Printed::is_the_step(&lines[wrote + 1..]);
    assert!(project.path().join("step.csv").is_file());
}

#[test]
fn a_text_plot_is_at_most_100_columns() {
    let project = ProjectDirectory::rc_copy();
    let lines = Printed::lines(&PiperineProcess::piperine_in(project.path(), &["run", "step", "--plot", "-"]));
    let plot = &lines[Printed::at(&lines, "value")..];
    for line in plot {
        assert!(line.chars().count() <= 100 && !line.ends_with(' '), "`{line}`");
    }
    // the frame takes the whole width
    assert_eq!(plot[1].chars().count(), 100, "{}", plot.join("\n"));
}

#[test]
fn no_file_named_dash_is_written() {
    let project = ProjectDirectory::rc_copy();
    let lines = Printed::lines(&PiperineProcess::piperine_in(project.path(), &["run", "step", "--plot", "-"]));
    Printed::at(&lines, "value");
    assert!(!project.path().join("-").exists());
    assert!(!lines.iter().any(|l| l.starts_with("wrote ")), "{}", lines.join("\n"));
}

#[test]
fn a_sweep_draws_its_family_as_text() {
    // the run `family` of the batches is an `ac` over three values of `r1.r`: two frames and one curve for each point
    let lines = Printed::lines(&PiperineProcess::piperine_shared(&ProjectDirectory::fixture("batches"), &["run", "family", "--plot", "-"]));
    let text = lines.join("\n");
    let magnitude = Printed::at(&lines, "magnitude (dB)");
    assert!(magnitude < Printed::at(&lines, "phase (degrees)"), "{text}");
    let legend = &lines[lines.len() - 3..];
    for (line, (mark, value)) in legend.iter().zip([("* ", "1000"), ("+ ", "2000"), ("o ", "4000")]) {
        assert!(line.starts_with(mark) && line.contains("r1.r = ") && line.ends_with(&format!("{value})")), "{text}");
    }
}

#[test]
fn the_key_in_a_run_table_draws_it_too() {
    let project = ProjectDirectory::rc_copy();
    let manifest = project.path().join("Piperine.toml");
    let text = std::fs::read_to_string(&manifest).expect("the manifest");
    assert!(text.contains("print_step = 1e-6\n"), "{text}");
    std::fs::write(&manifest, text.replace("print_step = 1e-6\n", "print_step = 1e-6\nplot = \"-\"\n")).expect("the manifest");
    let lines = Printed::lines(&PiperineProcess::piperine_in(project.path(), &["run", "step"]));
    Printed::is_the_step(&lines[Printed::at(&lines, "value")..]);
    assert!(!project.path().join("-").exists());
}
