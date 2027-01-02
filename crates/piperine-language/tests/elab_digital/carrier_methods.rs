//! The carrier methods `changed` and `prev` on the parts of a carrier (docs/spec part II §5.1.7, part IV §13 rule 13): on
//! an element of an array of carriers, on a field of a bundle, and on a param name, each giving the change or the previous
//! value of that part alone.

use piperine_ir::EventSource;
use piperine_language_fixtures::elaboration::SourceElaboration;

#[test]
fn name04_ac2_changed_prev_called_field_element_discrete_carrier() {
    let source = "struct Pipe { out q: Bit<u8> = 0, in d: Bit<u8> = 0 }\n\
                  module Top(in clk: Bit, p: flip Pipe) {\n\
                  scale: u8 = 2;\n\
                  signal mem: [Bit<u8>; 4] = [0; 4];\n\
                  signal seen: Bit<u8> = 0;\n\
                  signal flag: Bit = false;\n}\n\
                  digital for Top {\n\
                  on clk.rise() { seen <- mem[1].prev() + p.q.prev() + scale.prev(); flag <- mem[2].changed() || p.q.changed() || scale.changed(); }\n\
                  on mem[3].changed() { emit(\"mem\"); }\n\
                  on p.q.changed() { emit(\"field\"); }\n}";
    let ir = SourceElaboration::ir(source, "Top");
    let body = ir.bodies().find(|body| body.name() == "Top").expect("Top");
    let mem = body.carriers().iter().position(|carrier| carrier.name == "mem").expect("mem") as u32;
    let events: Vec<_> = body.events().iter().map(|event| event.source.clone()).collect();
    // the event of an element is the element's own, never the whole array's
    assert!(events.contains(&EventSource::ElementChanged { carrier: mem, element: 3 }), "{events:?}");
    assert!(!events.contains(&EventSource::Changed(mem)), "the array itself has no change: {events:?}");
    // `mem[2].changed()` is the element's own change, `p.q.changed()` the field's, `scale.changed()` the param's
    let field = body.carriers().iter().position(|carrier| carrier.name == "p.q").expect("p.q") as u32;
    for wanted in [EventSource::ElementChanged { carrier: mem, element: 2 }, EventSource::Changed(field), EventSource::ParamChanged(0)] {
        assert!(events.contains(&wanted), "{wanted:?} in {events:?}");
    }
    let text = ir.to_string();
    for needle in ["mem[", "p.q", ".prev"] {
        assert!(text.contains(needle), "the body reads `{needle}`:\n{text}");
    }
}
