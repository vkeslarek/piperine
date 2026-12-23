//! The fourth term operator, `CONVOLUTION` (ABI §6.1.1): its constant, the two compaction tolerances of `Term` (and the word of a
//! delay's interpolation after them) and
//! the four kernel aspects hold the values of the specification; a convolution term with its kernel, steady-gain and
//! response functions freezes and reads back; and each case of conditions 4 and 5 of ABI §7.3 and of V7 (b) refuses
//! its shape with the rule and the entry named.

use std::mem::{offset_of, size_of};

use piperine_abi::layout::F64;
use piperine_abi::raw::{RawShape, RawTerm, aspect, delay_interpolation, term_operator};
use piperine_abi::shape::builder::{ShapeBuilder, ShapeRefused, SharedShape};
use piperine_abi::shape::index::{ContinuousPinIndex, DiscretePinIndex, TermIndex};
use piperine_abi::shape::specification::{
    ContinuousPinSpecification, DiscretePinSpecification, FunctionSpecification, Linkage, Read, DelayInterpolation, TermEnd, TermOperator, TermSpecification,
    ToleranceSource, Write,
};
use piperine_abi::shape::view::ShapeView;
use piperine_abi::validate::Rule;

/// The pins and the term of a convolution device, and how its three kernel functions are written.
struct ConvolutionDevice {
    builder: ShapeBuilder,
    input: ContinuousPinIndex,
    tau: DiscretePinIndex,
    term: TermIndex,
}

/// Which function of the device a case writes differently.
#[derive(Clone, Copy, PartialEq, Eq)]
enum KernelFunction {
    /// The function that writes `TERM_KERNEL_VALUE`.
    Kernel,
    /// The function that writes `TERM_STEADY_GAIN`.
    SteadyGain,
    /// The function that writes `TERM_RESPONSE`.
    Response,
}

impl ConvolutionDevice {
    /// A port `input`, a parameter `tau` and a `CONVOLUTION` term `line` from `input` to ground with operator
    /// `operator`, its compaction tolerances given by `tau` (relative) and the session (absolute); the term's value
    /// function `value` reads the port and writes the value with its partial.
    fn with_operator(operator: TermOperator) -> ConvolutionDevice {
        let mut builder = ShapeBuilder::new();
        let input = builder.continuous_pin(ContinuousPinSpecification::new("input", Linkage::port(0)).origin("line.msl:1:1"));
        let tau = builder.discrete_pin(DiscretePinSpecification::new("tau", &F64, Linkage::parameter()).origin("line.msl:2:1"));
        let term = builder.term(
            TermSpecification::new("line", operator, TermEnd::Pin(input), TermEnd::Ground)
                .origin("line.msl:3:1")
                .compaction_relative_tolerance(ToleranceSource::Pin(tau)),
        );
        let mut value = FunctionSpecification::new("value").origin("line.msl:4:1");
        let read = value.read::<f64>(Read::continuous_pin_value(input));
        let written = value.write::<f64>(Write::term_value(term));
        value.partial(written, read);
        builder.function(value);
        ConvolutionDevice { builder, input, tau, term }
    }

    /// The device with a `CONVOLUTION` term.
    fn new() -> ConvolutionDevice {
        Self::with_operator(TermOperator::Convolution)
    }

    /// The function `which` as the specification writes it: the kernel reads the lag and `tau`, the steady gain reads
    /// `tau`, the response reads the frequency and `tau`.
    fn function(&self, which: KernelFunction) -> FunctionSpecification<'static> {
        let mut function = FunctionSpecification::new(Self::name(which)).origin("line.msl:5:1");
        match which {
            KernelFunction::Kernel => {
                function.read::<f64>(Read::term_kernel_lag(self.term));
                function.read::<f64>(Read::discrete_pin_value(self.tau));
                function.write::<f64>(Write::term_kernel_value(self.term));
            }
            KernelFunction::SteadyGain => {
                function.read::<f64>(Read::discrete_pin_value(self.tau));
                function.write::<f64>(Write::term_steady_gain(self.term));
            }
            KernelFunction::Response => {
                function.read::<f64>(Read::frequency());
                function.read::<f64>(Read::discrete_pin_value(self.tau));
                function.write::<[f64; 2]>(Write::term_response(self.term));
            }
        }
        function
    }

    /// The name of the function `which`.
    fn name(which: KernelFunction) -> &'static str {
        match which {
            KernelFunction::Kernel => "kernel",
            KernelFunction::SteadyGain => "steady",
            KernelFunction::Response => "response",
        }
    }

    /// The device with the three kernel functions, `changed` replacing the one it names.
    fn frozen_with(mut self, changed: Option<(KernelFunction, FunctionSpecification<'static>)>) -> Result<SharedShape, ShapeRefused> {
        for which in [KernelFunction::Kernel, KernelFunction::SteadyGain, KernelFunction::Response] {
            match &changed {
                Some((replaced, function)) if *replaced == which => self.builder.function(function.clone()),
                _ => self.builder.function(self.function(which)),
            };
        }
        self.builder.freeze()
    }

    /// The device with the three kernel functions and `extra` added after them.
    fn frozen_with_extra(mut self, extra: FunctionSpecification<'static>) -> Result<SharedShape, ShapeRefused> {
        for which in [KernelFunction::Kernel, KernelFunction::SteadyGain, KernelFunction::Response] {
            self.builder.function(self.function(which));
        }
        self.builder.function(extra);
        self.builder.freeze()
    }

    /// The rule, table, entry and detail a refused freeze names.
    fn refusal(frozen: Result<SharedShape, ShapeRefused>) -> (Rule, &'static str, String, String) {
        match frozen {
            Err(ShapeRefused::Validation(refusal)) => (refusal.rule, refusal.table, refusal.name, refusal.detail),
            Err(other) => panic!("refused before validation: {other}"),
            Ok(_) => panic!("the shape freezes"),
        }
    }

    /// Reads a frozen shape through its raw pointer.
    fn raw(shape: &SharedShape) -> &RawShape<'_> {
        // SAFETY: the pointer stays valid while `shape` lives, which outlives the returned borrow.
        unsafe { &*shape.as_raw() }
    }
}

#[test]
fn the_convolution_constants_and_the_term_layout_hold_the_values_of_the_specification() {
    assert_eq!(term_operator::CONVOLUTION, 4);
    assert_eq!(TermOperator::Convolution.value(), 4);
    assert_eq!((aspect::TERM_KERNEL_LAG, aspect::TERM_KERNEL_VALUE, aspect::TERM_STEADY_GAIN, aspect::TERM_RESPONSE), (25, 26, 27, 28));
    assert_eq!(size_of::<RawTerm<'static>>(), 64);
    assert_eq!((offset_of!(RawTerm, maximum_delay), offset_of!(RawTerm, compaction_relative_tolerance), offset_of!(RawTerm, compaction_absolute_tolerance)), (48, 52, 56));
    // SM-25: the word at @60, the padding before, holds how a delay reads its history
    assert_eq!(offset_of!(RawTerm, interpolation), 60);
    assert_eq!((delay_interpolation::LINEAR, delay_interpolation::QUADRATIC, delay_interpolation::MIXED), (1, 2, 3));
    let each = [DelayInterpolation::Linear, DelayInterpolation::Quadratic, DelayInterpolation::Mixed].map(DelayInterpolation::value);
    assert_eq!(each, [1, 2, 3]);
    assert_eq!(DelayInterpolation::default(), DelayInterpolation::Linear);
}

#[test]
fn a_convolution_term_with_its_three_functions_freezes_and_reads_back() {
    let device = ConvolutionDevice::new();
    let tau = device.tau;
    let shape = device.frozen_with(None).expect("the convolution device freezes");
    let raw = ConvolutionDevice::raw(&shape);
    let term = raw.terms.get(0).expect("one term");
    assert_eq!((term.operator, term.compaction_relative_tolerance, term.compaction_absolute_tolerance), (4, tau.position(), u32::MAX - 1));
    let view = ShapeView::of(raw).expect("the view reads the shape");
    let (_, read) = view.terms().next().expect("one term");
    assert_eq!(read.operator, TermOperator::Convolution);
    assert_eq!((read.compaction_relative_tolerance, read.compaction_absolute_tolerance), (ToleranceSource::Pin(tau), ToleranceSource::SessionDefault));
    let response = raw.functions.get(3).expect("the response function");
    assert_eq!(response.writes.get(0).map(|write| (write.aspect, write.index)), Some((aspect::TERM_RESPONSE, 0)));
}

#[test]
fn a_response_written_as_one_real_is_refused_for_its_byte_length() {
    let device = ConvolutionDevice::new();
    let mut response = FunctionSpecification::new("response");
    response.write::<f64>(Write::term_response(device.term));
    let refused = device.frozen_with(Some((KernelFunction::Response, response))).expect_err("16 bytes");
    assert!(matches!(&refused, ShapeRefused::ByteLength(mismatch) if mismatch.expected == Some(16) && mismatch.given == 8), "{refused}");
}

#[test]
fn a_kernel_function_that_reads_what_condition_four_does_not_allow_is_refused() {
    let device = ConvolutionDevice::new();
    let (input, term) = (device.input, device.term);
    let reads_pin = {
        let mut kernel = FunctionSpecification::new("kernel");
        kernel.read::<f64>(Read::term_kernel_lag(term));
        kernel.read::<f64>(Read::continuous_pin_value(input));
        kernel.write::<f64>(Write::term_kernel_value(term));
        kernel
    };
    let (rule, table, name, detail) = ConvolutionDevice::refusal(device.frozen_with(Some((KernelFunction::Kernel, reads_pin))));
    assert_eq!((rule, table, name.as_str()), (Rule::AccessNotAllowed, "functions", "kernel"));
    assert!(detail.contains("condition 4"), "{detail}");
    for read in [Read::time(), Read::frequency(), Read::equilibrium(), Read::minimum_conductance()] {
        let device = ConvolutionDevice::new();
        let term = device.term;
        let mut kernel = FunctionSpecification::new("kernel");
        kernel.read::<f64>(Read::term_kernel_lag(term));
        kernel.read::<f64>(read);
        kernel.write::<f64>(Write::term_kernel_value(term));
        let (rule, _, name, _) = ConvolutionDevice::refusal(device.frozen_with(Some((KernelFunction::Kernel, kernel))));
        assert_eq!((rule, name.as_str()), (Rule::AccessNotAllowed, "kernel"), "{:?}", read.aspect());
    }
}

#[test]
fn a_steady_gain_that_reads_the_frequency_and_a_response_that_reads_the_time_are_refused() {
    let device = ConvolutionDevice::new();
    let term = device.term;
    let mut steady = FunctionSpecification::new("steady");
    steady.read::<f64>(Read::frequency());
    steady.write::<f64>(Write::term_steady_gain(term));
    let (rule, _, name, _) = ConvolutionDevice::refusal(device.frozen_with(Some((KernelFunction::SteadyGain, steady))));
    assert_eq!((rule, name.as_str()), (Rule::AccessNotAllowed, "steady"));
    let device = ConvolutionDevice::new();
    let term = device.term;
    let mut response = FunctionSpecification::new("response");
    response.read::<f64>(Read::time());
    response.write::<[f64; 2]>(Write::term_response(term));
    let (rule, _, name, _) = ConvolutionDevice::refusal(device.frozen_with(Some((KernelFunction::Response, response))));
    assert_eq!((rule, name.as_str()), (Rule::AccessNotAllowed, "response"));
}

#[test]
fn a_kernel_function_that_writes_more_or_declares_a_partial_is_refused() {
    let device = ConvolutionDevice::new();
    let term = device.term;
    let mut kernel = FunctionSpecification::new("kernel");
    kernel.read::<f64>(Read::term_kernel_lag(term));
    kernel.write::<f64>(Write::term_kernel_value(term));
    kernel.write::<f64>(Write::step_bound());
    let (rule, _, name, detail) = ConvolutionDevice::refusal(device.frozen_with(Some((KernelFunction::Kernel, kernel))));
    assert_eq!((rule, name.as_str()), (Rule::AccessNotAllowed, "kernel"));
    assert!(detail.contains("something else"), "{detail}");
    let device = ConvolutionDevice::new();
    let term = device.term;
    let mut kernel = FunctionSpecification::new("kernel");
    let lag = kernel.read::<f64>(Read::term_kernel_lag(term));
    let value = kernel.write::<f64>(Write::term_kernel_value(term));
    kernel.partial(value, lag);
    let (rule, _, name, detail) = ConvolutionDevice::refusal(device.frozen_with(Some((KernelFunction::Kernel, kernel))));
    assert_eq!((rule, name.as_str()), (Rule::AccessNotAllowed, "kernel"));
    assert!(detail.contains("partial"), "{detail}");
}

#[test]
fn a_function_that_reads_the_lag_and_writes_no_kernel_value_is_refused() {
    let device = ConvolutionDevice::new();
    let (input, term) = (device.input, device.term);
    let mut other = FunctionSpecification::new("other");
    other.read::<f64>(Read::term_kernel_lag(term));
    other.read::<f64>(Read::continuous_pin_value(input));
    other.write::<f64>(Write::step_bound());
    let (rule, _, name, detail) = ConvolutionDevice::refusal(device.frozen_with_extra(other));
    assert_eq!((rule, name.as_str()), (Rule::AccessNotAllowed, "other"));
    assert!(detail.contains("TERM_KERNEL_LAG"), "{detail}");
}

#[test]
fn a_convolution_term_without_one_writer_of_each_kernel_aspect_is_refused_at_the_term() {
    let device = ConvolutionDevice::new();
    let second = device.function(KernelFunction::SteadyGain);
    let (rule, table, name, detail) = ConvolutionDevice::refusal(device.frozen_with_extra(second));
    assert_eq!((rule, table, name.as_str()), (Rule::AccessNotAllowed, "terms", "line"));
    assert!(detail.contains("2 functions that write its TERM_STEADY_GAIN") && detail.contains("condition 5"), "{detail}");
    let mut device = ConvolutionDevice::new();
    device.builder.function(device.function(KernelFunction::Kernel));
    device.builder.function(device.function(KernelFunction::Response));
    let (rule, table, name, detail) = ConvolutionDevice::refusal(device.builder.freeze());
    assert_eq!((rule, table, name.as_str()), (Rule::AccessNotAllowed, "terms", "line"));
    assert!(detail.contains("0 functions that write its TERM_STEADY_GAIN"), "{detail}");
}

#[test]
fn a_kernel_aspect_of_a_term_of_another_operator_is_refused() {
    for operator in [TermOperator::Direct, TermOperator::TimeDerivative, TermOperator::Delay] {
        let device = ConvolutionDevice::with_operator(operator);
        let (rule, table, name, detail) = ConvolutionDevice::refusal(device.frozen_with(None));
        assert_eq!((rule, table, name.as_str()), (Rule::AccessNotAllowed, "functions", "kernel"), "{operator:?}");
        assert!(detail.contains("whose operator is not CONVOLUTION"), "{detail}");
    }
}

#[test]
fn a_compaction_tolerance_that_names_no_real_or_no_pin_is_refused() {
    let mut builder = ShapeBuilder::new();
    let flag = builder.discrete_pin(DiscretePinSpecification::new("flag", &piperine_abi::layout::BIT, Linkage::private()));
    builder.term(TermSpecification::new("line", TermOperator::Direct, TermEnd::Ground, TermEnd::Ground).compaction_absolute_tolerance(ToleranceSource::Pin(flag)));
    let (rule, table, name, detail) = ConvolutionDevice::refusal(builder.freeze());
    assert_eq!((rule, table, name.as_str()), (Rule::ValueNotAsRequired, "terms", "line"));
    assert!(detail.contains("compaction_absolute_tolerance"), "{detail}");
    let mut builder = ShapeBuilder::new();
    builder.term(TermSpecification::new("line", TermOperator::Direct, TermEnd::Ground, TermEnd::Ground).compaction_relative_tolerance(ToleranceSource::Pin(DiscretePinIndex::at(7))));
    let (rule, table, name, detail) = ConvolutionDevice::refusal(builder.freeze());
    assert_eq!((rule, table, name.as_str()), (Rule::IndexOutOfRange, "terms", "line"));
    assert!(detail.contains("compaction_relative_tolerance"), "{detail}");
}
