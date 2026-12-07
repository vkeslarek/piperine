//! Every function of every M1 body against the partials verifier: at three bias points, with `rel_tol` 1e-6, each declared partial agrees with its
//! central difference; the diode's limit is probed where its value equals its proposed value, its previous value held at
//! the proposed value so `pnjlim` returns it.

use piperine_abi::caller::DeviceHandle;
use piperine_abi::raw::{RawRead, RawShape, aspect, linkage_kind};
use piperine_abi::shape::index::FunctionIndex;
use piperine_abi::shape::present_frames::PresentFrameMap;
use piperine_abi::shape::view::ShapeView;
use piperine_abi::verify::VerifyVerdict;

use crate::models;

use models::Models;

/// One bias point: the two node potentials and the flow of a branch's private pin.
struct Bias {
    first: f64,
    second: f64,
}

impl Bias {
    const POINTS: [Bias; 3] = [Bias { first: 0.30, second: 0.0 }, Bias { first: 0.55, second: 0.05 }, Bias { first: 0.62, second: 0.10 }];

    /// The value of a param by name, within what every body accepts.
    fn param(name: &str) -> f64 {
        match name {
            "is" => 1e-14,
            "n" => 1.0,
            "cj0" => 1e-12,
            "r" => 1000.0,
            "c" => 1e-9,
            "dc" => 1.5,
            "ac" => 1.0,
            other => panic!("no bias for param `{other}`"),
        }
    }

    /// The bytes of read `read` of a function of `shape`, `len` long.
    fn bytes(&self, shape: &RawShape<'_>, read: &RawRead, len: usize) -> Vec<u8> {
        let real = |v: f64| v.to_le_bytes().to_vec();
        let vd = self.first - self.second;
        let value = match read.aspect {
            aspect::CONTINUOUS_PIN_VALUE => {
                let pin = shape.continuous_pins.get(read.index as usize).expect("a continuous pin of the shape");
                match pin.linkage.linkage_kind {
                    linkage_kind::PORT => {
                        let ports = shape.continuous_pins.iter().filter(|p| p.linkage.linkage_kind == linkage_kind::PORT);
                        let at = ports.take_while(|p| p.name.as_str() != pin.name.as_str()).count();
                        if at == 0 { self.first } else { self.second }
                    }
                    _ => 0.002,
                }
            }
            aspect::DISCRETE_PIN_VALUE => {
                let pin = shape.discrete_pins.get(read.index as usize).expect("a discrete pin of the shape");
                match pin.linkage.linkage_kind {
                    linkage_kind::PARAMETER => Self::param(pin.name.as_str()),
                    linkage_kind::PRIVATE | linkage_kind::PORT => 0.002,
                    _ => 300.15,
                }
            }
            aspect::LIMIT_PREVIOUS => vd,
            aspect::LIMIT_AGE => 2.0,
            aspect::LIMIT_VALUE | aspect::LIMIT_PROPOSED | aspect::SMALL_SIGNAL_SOURCE_VALUE => vd,
            aspect::MINIMUM_CONDUCTANCE => 1e-12,
            aspect::SOURCE_SCALE => 1.0,
            aspect::TIME | aspect::FREQUENCY | aspect::EQUILIBRIUM | aspect::TICK | aspect::HORIZON => 0.0,
            other => panic!("a read of aspect {other}"),
        };
        match len {
            8 => real(value),
            1 => vec![value as u8],
            n => panic!("a read cell of {n} bytes"),
        }
    }
}

#[test]
fn every_core_function_passes_verify_partials() {
    let m = Models::all();
    let mut checked = 0;
    for body in ["Resistor", "Capacitor", "Vsource", "Isource", "Diode"] {
        let handle = DeviceHandle::create(m.module(body), &[]).unwrap_or_else(|e| panic!("create {body}: {e}"));
        let shape = handle.shape();
        let view = ShapeView::of(shape).unwrap_or_else(|refused| panic!("{body}: {refused}"));
        let frames = PresentFrameMap::of(&view);
        for (k, f) in shape.functions.iter().enumerate() {
            let lens = frames.read_lengths(FunctionIndex::at(k as u32)).expect("the function has read cells").to_vec();
            let mut exact = 0;
            for (i, bias) in Bias::POINTS.iter().enumerate() {
                let point: Vec<Vec<u8>> = f.reads.iter().zip(&lens).map(|(c, len)| bias.bytes(shape, c, *len)).collect();
                match VerifyVerdict::of_partials(&handle, k as u32, &point, 1e-6) {
                    Ok(VerifyVerdict::Exact) => exact += 1,
                    Ok(other) => panic!("{body} {} at point {i}: {other:?}", f.name.as_str()),
                    Err(e) => panic!("{body} {} at point {i} faulted: {e}", f.name.as_str()),
                }
            }
            assert_eq!(exact, 3, "{body} {}", f.name.as_str());
            checked += 1;
        }
    }
    // resistor 2, capacitor 2, vsource 2, isource 2, diode 5
    assert_eq!(checked, 13);
}
