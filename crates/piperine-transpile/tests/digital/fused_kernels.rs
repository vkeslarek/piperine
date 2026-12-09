//! The kernels of a fused unit (design.md §8.3): every definition and every event head of a member of the bench
//! cases and of `Dpwm` prints as one kernel over the flat state, and no kernel carries a hidden known flag (the
//! model of `explicit-unknowns` is kept).

use piperine_transpile::print::fused::KernelPrinter;

use crate::fused_source::FusedDesign;

/// The kernels of the domains of one design.
struct DomainKernels;

impl DomainKernels {
    /// The text of every definition and event-head kernel of the domains of `design`, one per run.
    fn function_kernels(design: &FusedDesign) -> Vec<String> {
        let mut texts = Vec::new();
        for domain in &design.fusion.domains {
            for run in domain.schedule.definitions.iter().chain(&domain.schedule.events) {
                let body = design.ir().body(run.body);
                let plan = design.plans()[run.body.index()].as_ref().expect("a member's body runs");
                let printer = KernelPrinter::new(body, plan);
                texts.push(printer.function_kernel(run.kernel as usize).unwrap_or_else(|e| panic!("{}: {} kernel {}: {e}", design.name, body.name(), run.kernel)));
            }
        }
        texts
    }
}

#[test]
fn the_generated_digital_code_has_no_hidden_known_flag() {
    for design in FusedDesign::bench_cases() {
        assert!(!design.fusion.domains.is_empty(), "{}: {}", design.name, design.fusion.report(design.ir()).text());
        let kernels = DomainKernels::function_kernels(&design);
        assert!(!kernels.is_empty(), "{}: every case has an event head", design.name);
        for text in kernels {
            assert!(text.contains("work_[row_["), "{}: a kernel reads the flat state through its row:\n{text}", design.name);
            assert!(!text.contains("cx_"), "{}: a kernel reads no frame:\n{text}", design.name);
            assert!(!text.to_ascii_lowercase().contains("known"), "{}: no hidden known flag:\n{text}", design.name);
        }
    }
}
