//! Scope: the drives of a resolved carrier elaborated (docs/spec part II §4 rule 8, §5.2.1, §5.2.3): one per module that writes the
//! carrier, through the `impl Resolve` the arguments of its nature choose, and none, with no initial value, for a module that
//! writes nothing.

use piperine_ir::{Ir, IrReal, TypeConstant, ValueType};
use piperine_language_fixtures::elaboration::SourceElaboration;

/// The nets and the carriers of an elaborated design as the drives are read.
struct DriveReading {
    /// The elaborated design.
    ir: Ir,
}

impl DriveReading {
    /// A generic nature whose drives combine for every type: the last drive wins, every level low with none.
    const GENERIC: &str = "nature Wire<T: Repr>;\n\
                           impl<T: Repr> Discrete<T> for Wire<T> {}\n\
                           impl<T: Repr> Resolve<T> for Wire<T> { fn resolve<const N: usize>(d: [T; N]) -> T { d.iter().fold(T::decode([false; T::WIDTH]).unwrap(), |a, b| b) } }\n";

    /// A nature that sums `f64` drives.
    const TOTAL: &str = "nature Total; impl Discrete<f64> for Total {}\nimpl Resolve<f64> for Total { fn resolve<const N: usize>(d: [f64; N]) -> f64 { d.iter().sum() } }\n";

    /// The elaborated `Top` of `src`.
    fn of(src: &str) -> DriveReading {
        DriveReading { ir: SourceElaboration::ir(src, "Top") }
    }

    /// The type and the holders (instance paths, the host's drive `None`) of the drives of the net `path`; `None` for a net that
    /// combines none.
    fn drives(&self, path: &str) -> Option<(ValueType, Vec<Option<String>>)> {
        let net = self.ir.nets().find(|net| net.path() == path).unwrap_or_else(|| panic!("no net `{path}`"));
        let resolution = net.resolution()?;
        let holders = resolution.holders.iter().map(|holder| holder.as_ref().map(|holder| self.ir.instance(holder.instance).path().to_string())).collect();
        Some((resolution.driven.clone(), holders))
    }

    /// The initial value of the carrier `name` of the body `body`.
    fn start(&self, body: &str, name: &str) -> Option<TypeConstant> {
        let body = self.ir.bodies().find(|found| found.name() == body).unwrap_or_else(|| panic!("no body `{body}`"));
        body.carriers().iter().find(|carrier| carrier.name == name).unwrap_or_else(|| panic!("no carrier `{name}`")).initial_value
    }
}

#[test]
fn own01_ac3_nature_has_resolve_instantiation_generic_nature_included() {
    // one drive from each module that can name the carrier, two instances of `Leaf`; the `impl` of the generic nature is
    // chosen with its argument, so the net of `Wire<u8>` is driven with a `u8` and that of `Wire<bool>` with a `bool`
    let src = format!("{}module Leaf<T: Repr>(a: Wire<T>, in b: Bit<T>) {{ a = b; }}\n\
                       module Top() {{ signal w: Wire<u8>; signal f: Wire<bool>; signal i: Bit<u8> = 3; signal j: Bit = true;\n\
                       let x = Leaf(w, i); let y = Leaf(w, i); let z = Leaf(f, j); }}", DriveReading::GENERIC);
    let read = DriveReading::of(&src);
    assert_eq!(read.drives("Top.w"), Some((ValueType::UnsignedInteger(8), vec![Some("Top.x".to_string()), Some("Top.y".to_string())])));
    assert_eq!(read.drives("Top.f"), Some((ValueType::Bool, vec![Some("Top.z".to_string())])));

    // decided per instantiation: `Wire<u8>` has an `impl Resolve` and `Wire<bool>` has none, so the first combines two
    // drives and the second is a carrier of one driver, which a port states by a direction
    let partial = "nature Wire<T: Repr>;\nimpl<T: Repr> Discrete<T> for Wire<T> {}\n\
                   impl Resolve<u8> for Wire<u8> { fn resolve<const N: usize>(d: [u8; N]) -> u8 { d.iter().fold(0, |a, b| a | b) } }\n\
                   module Leaf(a: Wire<u8>) { a = 1; }\nmodule Flag(out o: Wire<bool>) { o = true; }\n";
    let read = DriveReading::of(&format!("{partial}module Top() {{ signal w: Wire<u8>; signal f: Wire<bool>; w = 2; let x = Leaf(w); let z = Flag(f); }}"));
    assert_eq!(read.drives("Top.w"), Some((ValueType::UnsignedInteger(8), vec![Some("Top".to_string()), Some("Top.x".to_string())])));
    assert_eq!(read.drives("Top.f"), None);

    // a generic definition that gives the carrier one driver has no instance whose nature combines drives
    let refused = SourceElaboration::run(&format!("{partial}module Cell<T: Repr>(in z: Bit<T>) {{ signal s: Wire<T>; s = z; }}\nmodule Top() {{ signal z: Bit<u8> = 3; let c = Cell(z); }}"), "Top").expect_err("one driver in the definition, several in the instance");
    assert_eq!(SourceElaboration::codes(&refused), ["E0187"], "{refused:?}");
    assert!(refused[0].diagnostic.message.starts_with("`s` is a `Wire<u8>` in this instance"), "{}", refused[0].diagnostic.message);
}

#[test]
fn own01_ac3_a_parameter_of_the_impl_the_carried_type_does_not_fix_is_e0203() {
    // the `impl` is chosen by what the carrier holds, so a parameter `X` that `V` does not fix has no value
    let src = "nature Wire<T: Repr>;\nimpl<T: Repr> Discrete<T> for Wire<T> {}\n\
               impl<X: Repr, T: Repr> Resolve<X, T> for Wire<T> { fn resolve<const N: usize>(d: [X; N]) -> T { T::decode([false; T::WIDTH]).unwrap() } }\n\
               module Top() { signal w: Wire<u8>; }";
    let refused = SourceElaboration::run(src, "Top").expect_err("the parameter `X` has no value");
    assert_eq!(SourceElaboration::codes(&refused), ["E0203"], "{refused:?}");
    assert!(refused[0].diagnostic.message.contains("the parameter `X` is not fixed by `V`"), "{}", refused[0].diagnostic.message);
}

#[test]
fn own02_ac3_module_holds_no_drive_resolved_carrier_give() {
    // `Top` declares `w` and never writes it: it holds no drive and gives no initial value, and needs none for a drive type
    // with no `Default`; `Add` drives it, and the initial value of `Start` is the first commit of a drive of its own
    let src = format!("{}module Add(a: Total) {{ a = 2.0; }}\nmodule Start(a: Total = 1.0) {{ }}\nmodule Look(a: Total, out r: Bit<f64>) {{ r = a; }}\n\
                       module Top() {{ signal w: Total; signal r: Bit<f64>; let x = Add(w); let y = Start(w); let z = Look(w, r); }}", DriveReading::TOTAL);
    let read = DriveReading::of(&src);
    assert_eq!(read.drives("Top.w"), Some((ValueType::Real, vec![Some("Top.x".to_string()), Some("Top.y".to_string())])));
    assert_eq!(read.start("Top", "w"), None);
    assert_eq!(read.start("Look", "a"), None);
    assert_eq!(read.start("Start", "a"), Some(TypeConstant::Real(IrReal::new(1.0))));

    let edge = "#[derive(Repr, PartialEq)]\nenum Edge { Down, Up }\nnature Line; impl Discrete<bool> for Line {}\n\
                impl Resolve<Edge, bool> for Line { fn resolve<const N: usize>(d: [Edge; N]) -> bool { d.iter().any(|e| e == Edge::Up) } }\n\
                module Drive(a: Line = Edge::Up) { }\nmodule Top() { signal w: Line; let x = Drive(w); }";
    let read = DriveReading::of(edge);
    assert_eq!(read.start("Top", "w"), None, "`Edge` has no `Default`, and the module that holds no drive needs none");
    assert_eq!(read.drives("Top.w").map(|(_, holders)| holders), Some(vec![Some("Top.x".to_string())]));
}
