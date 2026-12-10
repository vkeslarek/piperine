//! `ChildIndex` against the scan it replaces (FS-P3 AC 5): the position of a child in its parent's body by name, for
//! every body of the hand-built circuits and of a body that places a thousand children, two of one name.

use piperine_ir::{BodySpec, Child, Ir, IrBuilder, IrOrigin, InstanceSpec};
use piperine_ir_fixtures::circuits::HandCircuits;
use piperine_ir_fixtures::devices::Devices;
use piperine_plan::ChildIndex;

/// The designs the index is asked of, and the scan it is held to.
struct ChildScan;

impl ChildScan {
    /// The origin of every item of the hand-built body.
    fn origin() -> IrOrigin {
        IrOrigin { file: "child_index.rs".into(), line: 1, column: 1 }
    }

    /// An empty body named `name` that places `children`.
    fn spec(name: &str, children: Vec<Child>) -> BodySpec {
        BodySpec { name: name.into(), origin: ChildScan::origin(), params: Vec::new(), nodes: Vec::new(), branches: Vec::new(), limits: Vec::new(), stimuli: Vec::new(), locals: Vec::new(), analog: None, children }
    }

    /// `Top` placing a thousand `Leaf`s named `c0` to `c999`, and a second `c500` after them.
    fn wide() -> Ir {
        let mut b = IrBuilder::new();
        let leaf = b.body(ChildScan::spec("Leaf", Vec::new()));
        let placed = |name: String| Child { name, body: leaf, nodes: Vec::new(), params: Vec::new(), origin: ChildScan::origin() };
        let mut children: Vec<Child> = (0..1000).map(|k| placed(format!("c{k}"))).collect();
        children.push(placed("c500".into()));
        let top = b.body(ChildScan::spec("Top", children));
        let instance = b.instance(InstanceSpec { path: "Top".into(), name: "Top".into(), body: top, parent: None, nodes: Vec::new(), params: Vec::new(), origin: ChildScan::origin() });
        b.finish(instance)
    }

    /// The designs: the hand-built circuits, every device's design, and the wide body.
    fn designs() -> Vec<Ir> {
        vec![HandCircuits::divider(), HandCircuits::diode(), HandCircuits::rc_lowpass(), Devices::design_of_every_device(), ChildScan::wide()]
    }

    /// The first position among the children of `body` whose name is `name`, by a scan from the first.
    fn scan(ir: &Ir, body: piperine_ir::BodyId, name: &str) -> Option<usize> {
        ir.body(body).children().iter().position(|child| child.name == name)
    }

    /// Every name the index is asked of `body`: each child's, and one no child carries.
    fn names(ir: &Ir, body: piperine_ir::BodyId) -> Vec<String> {
        ir.body(body).children().iter().map(|child| child.name.clone()).chain(["absent".to_string()]).collect()
    }
}

#[test]
fn a_child_is_found_by_name_as_the_scan_finds_it() {
    for ir in ChildScan::designs() {
        let index = ChildIndex::of(&ir);
        for body in ir.bodies() {
            for name in ChildScan::names(&ir, body.id()) {
                assert_eq!(index.position(body.id(), &name), ChildScan::scan(&ir, body.id(), &name), "`{name}` of `{}`", body.name());
            }
        }
    }
    let wide = ChildScan::wide();
    let top = wide.top().body().id();
    assert_eq!(ChildIndex::of(&wide).position(top, "c500"), Some(500), "a name placed twice is found at its first place");
    assert_eq!(ChildIndex::of(&wide).position(top, "c999"), Some(999));
}
