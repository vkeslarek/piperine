//! A foreign descriptor against the interface of its external module (Part III §8.5.11): each way a fixture device
//! differs from `McuIo`'s interface is `E0373` naming the module and what differs, in the order of the check (ports,
//! directions, listed params, `IRREVERSIBLE`), and the device of `McuIo`'s shape passes, a port's initial value of
//! one element standing for every element of its array.

use piperine_language_fixtures::elaboration::SourceElaboration;
use piperine_mcu_fixtures::fixture_library::McuFixtureLibrary;
use piperine_mcu_fixtures::mcu_io_shape::McuIoDifference;
use piperine_plan::BodyPlan;
use piperine_transpile::{DescriptorCheck, ExternalLibrary, TranspileError};

/// The interface of the firmware core over `McuIo`, its `drive` starting at 2 written for each element.
const CORE: &str = "\
struct McuIo {
    out drive: [Bit<u8>; 16] = [2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2],
    out pull: [Bit<u8>; 16] = [0; 16],
    in level: [Bit<u8>; 16] = [0; 16],
    out adc_request: [Bit<u32>; 4] = [0; 4],
    in adc_reply: [Bit<u32>; 4] = [0; 4],
    in adc_code: [Bit<u32>; 4] = [0; 4],
    out dac_code: [Bit<u32>; 2] = [0; 2],
    in adc_bits: Bit<u8> = 12,
    in dac_bits: Bit<u8> = 8,
}
";

/// The check of one fixture device against the interface of `Core`.
struct DescriptorCase;

impl DescriptorCase {
    /// The outcome of checking the device that carries `difference`, linked by `model`, against `Core`'s interface.
    fn check(difference: McuIoDifference) -> Result<(), TranspileError> {
        DescriptorCase::check_against(CORE, difference)
    }

    /// The outcome of checking the device that carries `difference` against the interface of `Core` over the bundle
    /// `bundle` (the text of a `struct McuIo`).
    fn check_against(bundle: &str, difference: McuIoDifference) -> Result<(), TranspileError> {
        let library = McuFixtureLibrary::path(McuFixtureLibrary::DEVICES);
        let source = format!(
            "{bundle}#[link(\"{}\", model = \"{}\")]\nextern \"cosim\" module Core(io: McuIo) {{ call_cost: f64 = 1u; loop_cost: f64 = 1u; lookahead: f64 = 1m; watchdog: f64 = 10.0; }}\n\
             module Top() {{ signal io: McuIo; let core = Core(io); }}\n",
            library.display(),
            difference.device_name()
        );
        let ir = SourceElaboration::ir(&source, "Top");
        let core = ir.bodies().find(|body| body.name() == "Core").expect("the body of `Core`");
        let interface = BodyPlan::interface(core).unwrap_or_else(|e| panic!("{e}"));
        let cache = tempfile::tempdir().expect("a cache directory");
        let opened = ExternalLibrary::open(core, &piperine_transpile::Cache::at(cache.path()).unwrap_or_else(|e| panic!("{e}"))).unwrap_or_else(|e| panic!("{e}"));
        let device = opened.device_type(core).unwrap_or_else(|e| panic!("{e}"));
        DescriptorCheck::check(core, &interface, device)
    }

    /// The cause of the `E0373` the device of `difference` is refused with, after checking it names `Core` and the
    /// device type.
    fn refusal(difference: McuIoDifference) -> String {
        DescriptorCase::refusal_against(CORE, difference)
    }

    /// The cause of the `E0373` the device of `difference` is refused with against the bundle `bundle`, after checking it
    /// names `Core` and the device type.
    fn refusal_against(bundle: &str, difference: McuIoDifference) -> String {
        match DescriptorCase::check_against(bundle, difference) {
            Err(TranspileError::External { code, module, cause, .. }) => {
                assert_eq!((code, module.as_str()), ("E0373", "Core"), "{cause}");
                let named = format!("the device type `{}` ", difference.device_name());
                cause.strip_prefix(&named).unwrap_or_else(|| panic!("names the device type: {cause}")).to_string()
            }
            Err(other) => panic!("an E0373, not {other}"),
            Ok(()) => panic!("{} passes", difference.device_name()),
        }
    }
}

#[test]
fn port_difference_is_e0373_naming_the_port() {
    assert_eq!(DescriptorCase::refusal(McuIoDifference::PortCount), "lacks port 8 `io.dac_bits` (the library has 8 ports, the interface 9)");
    assert_eq!(
        DescriptorCase::refusal(McuIoDifference::Layout),
        "lays out port 0 `io.drive` as 2 bytes aligned to 2 [leaf 3 at 0 x1], the interface as 1 bytes aligned to 1 [leaf 2 at 0 x1]"
    );
    assert_eq!(DescriptorCase::refusal(McuIoDifference::ElementCount), "gives port 0 `io.drive` 8 elements, the interface 16");
    let cause = DescriptorCase::refusal(McuIoDifference::InitialValue);
    assert_eq!(cause, format!("starts port 0 `io.drive` at {:?}, the interface at {:?}", [0u8; 16], [2u8; 16]));
    // the device of `McuIo`'s shape against an interface with one port fewer, and against one in another order
    let fewer = CORE.replace("    in dac_bits: Bit<u8> = 8,\n", "");
    assert_eq!(DescriptorCase::refusal_against(&fewer, McuIoDifference::None), "has port 8 `dac_bits` that the interface lacks (the library has 9 ports, the interface 8)");
    let (pull, level) = ("    out pull: [Bit<u8>; 16] = [0; 16],\n", "    in level: [Bit<u8>; 16] = [0; 16],\n");
    let reordered = CORE.replace(pull, "").replace(level, &format!("{level}{pull}"));
    assert_ne!(reordered, CORE, "`level` before `pull`");
    assert_eq!(DescriptorCase::refusal_against(&reordered, McuIoDifference::None), "commits port 1 `io.level`, an `in` port, in its reaction `run`");
}

#[test]
fn direction_difference_is_e0373() {
    assert_eq!(DescriptorCase::refusal(McuIoDifference::OutPortNeverCommitted), "never commits port 0 `io.drive`, an `out` port");
    assert_eq!(DescriptorCase::refusal(McuIoDifference::InPortCommitted), "commits port 2 `io.level`, an `in` port, in its reaction `run`");
}

#[test]
fn listed_param_difference_is_e0373() {
    assert_eq!(
        DescriptorCase::refusal(McuIoDifference::ParameterName),
        "has no parameter `call_cost` (it has [\"call_time\", \"loop_cost\", \"lookahead\", \"watchdog\"])"
    );
    assert_eq!(
        DescriptorCase::refusal(McuIoDifference::ParameterLayout),
        "lays out the parameter `call_cost` as 4 bytes aligned to 4 [leaf 10 at 0 x1], the module as 8 bytes aligned to 8 [leaf 11 at 0 x1]"
    );
}

#[test]
fn reaction_without_irreversible_is_e0373() {
    assert_eq!(DescriptorCase::refusal(McuIoDifference::ReactionNotIrreversible), "has the reaction `run`, which is not IRREVERSIBLE");
}

#[test]
fn continuous_port_is_e0373() {
    assert_eq!(DescriptorCase::refusal(McuIoDifference::ContinuousPort), "makes port 8 `io.dac_bits` the continuous pin `dac_bits`, not a discrete pin");
}

#[test]
fn good_descriptor_passes() {
    // the library writes `drive`'s initial value as one element, the interface as sixteen
    assert_eq!(DescriptorCase::check(McuIoDifference::None), Ok(()));
}
