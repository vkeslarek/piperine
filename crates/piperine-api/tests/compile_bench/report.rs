//! The lines the compile bench prints: a `COMPILE` per case, and its exact reading back.

use piperine_api::CompileStage;

use crate::measure::CompileMeasurement;

/// The `COMPILE` line of a measurement.
pub struct CompileLine;

impl CompileLine {
    /// `COMPILE <case> n=<size> cold_s= warm_s= load_s= check_s= elaborate_s= plan_s= print_s= build_s= library_s= bind_s= source_bytes= table_bytes= peak_kb=`, then `resident_kb=` (the process at the end of the cold open) and `probe=` (after a transient of ten cycles, `none` when it did not run).
    pub fn text(measurement: &CompileMeasurement) -> String {
        let mut line = format!("COMPILE {} n={} cold_s={:.3} warm_s={:.3}", measurement.case, measurement.size, measurement.cold_seconds, measurement.warm_seconds);
        for stage in CompileStage::ALL {
            line.push_str(&format!(" {}_s={:.3}", stage.name(), measurement.stage(stage)));
        }
        line.push_str(&format!(" source_bytes={} table_bytes={} peak_kb={}", measurement.source_bytes, measurement.table_bytes, measurement.peak_kibibytes));
        line.push_str(&format!(" resident_kb={} probe={}", measurement.resident_kibibytes, measurement.probe.map_or("none".to_string(), |value| value.to_string())));
        line
    }

    /// The measurement a line holds, wherever the line starts; `None` for any other line.
    pub fn read(line: &str) -> Option<CompileMeasurement> {
        // the harness prints `test <name> ... ` before the case's own line
        let mut words = line[line.find("COMPILE ")?..].split_whitespace();
        words.next()?;
        let case = words.next()?.to_string();
        let value = |word: Option<&str>, key: &str| -> Option<String> { word?.strip_prefix(key)?.strip_prefix('=').map(str::to_string) };
        let size = value(words.next(), "n")?.parse().ok()?;
        let cold_seconds = value(words.next(), "cold_s")?.parse().ok()?;
        let warm_seconds = value(words.next(), "warm_s")?.parse().ok()?;
        let mut stage_seconds = [0.0; 8];
        for stage in CompileStage::ALL {
            stage_seconds[stage as usize] = value(words.next(), &format!("{}_s", stage.name()))?.parse().ok()?;
        }
        let source_bytes = value(words.next(), "source_bytes")?.parse().ok()?;
        let table_bytes = value(words.next(), "table_bytes")?.parse().ok()?;
        let peak_kibibytes = value(words.next(), "peak_kb")?.parse().ok()?;
        let resident_kibibytes = value(words.next(), "resident_kb")?.parse().ok()?;
        let probe = value(words.next(), "probe")?.parse().ok();
        Some(CompileMeasurement { case, size, cold_seconds, warm_seconds, stage_seconds, source_bytes, table_bytes, peak_kibibytes, resident_kibibytes, probe })
    }

    /// The line of a case that was not measured: skipped over its budget, or failed.
    pub fn refused(case: &str, verdict: &str, reason: &str) -> String {
        format!("COMPILE {case} {verdict} ({reason})")
    }
}

#[cfg(test)]
mod tests {
    use piperine_api::CompileStage;

    use super::CompileLine;
    use crate::measure::CompileMeasurement;

    #[test]
    fn a_compile_line_names_every_stage_and_size() {
        let measurement = CompileMeasurement {
            case: "flops1000".into(),
            size: 1_000,
            cold_seconds: 12.5,
            warm_seconds: 0.25,
            stage_seconds: [0.1, 0.2, 0.3, 0.4, 0.5, 9.0, 0.6, 0.7],
            source_bytes: 123_456,
            table_bytes: 0,
            peak_kibibytes: 654_321,
            resident_kibibytes: 321_000,
            probe: Some(10),
        };
        let line = CompileLine::text(&measurement);
        for key in ["COMPILE flops1000", "n=1000", "cold_s=12.500", "warm_s=0.250", "source_bytes=123456", "table_bytes=0", "peak_kb=654321", "resident_kb=321000", "probe=10"] {
            assert!(line.contains(key), "`{key}` is not in {line}");
        }
        for stage in CompileStage::ALL {
            assert!(line.contains(&format!(" {}_s=", stage.name())), "the stage {} is not in {line}", stage.name());
        }
        assert_eq!(CompileLine::read(&line), Some(measurement), "the line reads back as it was written");
    }
}
