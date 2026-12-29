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
fn an_array_of_resolved_carriers_gives_each_element_its_own_drives() {
    // §5.1.8, §5.2.1: `[McuPad; 4]` is four nets, and a module handed the array drives each of them by a generation `for`
    let pads = "nature McuPad; impl Discrete<Driven> for McuPad {}\n\
                impl Resolve<Driven> for McuPad { fn resolve<const N: usize>(drives: [Driven; N]) -> Driven { Driven::strongest(drives) } }\n\
                module McuLogic<const N: usize>(pin: [McuPad; N], in drive: [Bit; N]) { for k in 0..N { pin[k] = Driven::strong(drive[k]); } }\n\
                module Top() { signal pin: [McuPad; 4]; signal drive: [Bit; 4] = [false; 4]; let chip = McuLogic(pin, drive); }";
    let read = DriveReading::of(pads);
    for k in 0..4 {
        assert_eq!(read.drives(&format!("Top.pin[{k}]")).map(|(_, holders)| holders), Some(vec![Some("Top.chip".to_string())]), "element {k}");
    }

    // each module holds a drive of the elements it writes, and of no other: `Top` of element 0, `One` of the element it is
    // handed, `Pair` of the two of the row it is handed, and `Start` of each it gives an initial value
    let src = format!("{}module One(a: Total) {{ a = 2.0; }}\nmodule Pair(a: [Total; 2]) {{ a = [3.0, 4.0]; }}\nmodule Start(a: [Total; 2] = [5.0, 6.0]) {{ }}\n\
                       module Top() {{ signal w: [Total; 3]; signal g: [[Total; 2]; 2]; w[0] = 1.0; let x = One(w[1]); let y = Pair(g[1]); let z = Start(g[0]); }}", DriveReading::TOTAL);
    let read = DriveReading::of(&src);
    let holders = |path: &str| read.drives(path).map(|(_, holders)| holders);
    let by = |instance: &str| Some(vec![Some(instance.to_string())]);
    assert_eq!([holders("Top.w[0]"), holders("Top.w[1]"), holders("Top.w[2]")], [by("Top"), by("Top.x"), Some(Vec::new())]);
    assert_eq!([holders("Top.g[0][0]"), holders("Top.g[0][1]"), holders("Top.g[1][0]"), holders("Top.g[1][1]")], [by("Top.z"), by("Top.z"), by("Top.y"), by("Top.y")]);
    assert_eq!([read.start("Start", "a[0]"), read.start("Start", "a[1]")], [5.0, 6.0].map(|start| Some(TypeConstant::Real(IrReal::new(start)))));
    assert_eq!(read.start("Top", "w[2]"), None);

    // an element of a child's array takes a drive of the parent too (§5.2.2)
    let src = format!("{}module Holder() {{ pub signal q: Bit = false; pub signal w: [Total; 2]; w[0] = 1.0; }}\nmodule Top() {{ let c = Holder(); c.w[1] = 2.0; }}", DriveReading::TOTAL);
    let read = DriveReading::of(&src);
    assert_eq!(read.drives("Top.c.w[0]").map(|(_, holders)| holders), Some(vec![Some("Top.c".to_string())]));
    assert_eq!(read.drives("Top.c.w[1]").map(|(_, holders)| holders), Some(vec![Some("Top".to_string())]));
}

#[test]
fn a_child_whose_nature_is_a_parameter_takes_the_drives_of_the_nature_its_placement_gives() {
    // §4 rule 8, §5.2.2: the items of `Cells` are resolved by the bound of `W`; the drives `Top` writes of them are those of `Pad`,
    // the nature of the instance, for one carrier and for each element of an array
    let src = "nature Pad; impl Discrete<Driven> for Pad {}\n\
               impl Resolve<Driven> for Pad { fn resolve<const N: usize>(drives: [Driven; N]) -> Driven { Driven::strongest(drives) } }\n\
               module Cells<W: Nature + Resolve<Driven>>() { pub signal w: [W; 3]; pub signal one: W; w[0] = Driven::strong(true); one = Driven::Z; }\n\
               module Top() { let c = Cells::<Pad>(); c.w[1] = Driven::pull(true); c.one = Driven::pull(true); }";
    let read = DriveReading::of(src);
    let holders = |path: &str| read.drives(path).map(|(_, holders)| holders.into_iter().flatten().collect::<Vec<_>>());
    assert_eq!(holders("Top.c.w[0]"), Some(vec!["Top.c".to_string()]));
    assert_eq!(holders("Top.c.w[1]"), Some(vec!["Top".to_string()]));
    assert_eq!(holders("Top.c.w[2]"), Some(Vec::new()));
    assert_eq!(holders("Top.c.one"), Some(vec!["Top".to_string(), "Top.c".to_string()]));
}

#[test]
fn a_generated_array_of_resolved_carriers_with_a_gap_has_a_net_for_each_element_it_has() {
    // §8.2.7, §8.2.23, §5.2.1: iteration 1 declares no `w`, so the array has `w[0]` and `w[2]`, each a net with the drives of the
    // module, of the child it is handed to and of the parent that names it
    let cells = |body: &str| format!("{}module One(a: Total) {{ a = 10.0; }}\n\
                                      module Cells() {{ for k in 0..3 {{ if k != 1 {{ pub signal w: Total; w = 1.0; }} }} let one = One(w[2]); }}\n\
                                      module Top() {{ let c = Cells(); {body} }}\n", DriveReading::TOTAL);
    let read = DriveReading::of(&cells("c.w[2] = 5.0;"));
    let holders = |path: &str| read.drives(path).map(|(_, holders)| holders.into_iter().flatten().collect::<Vec<_>>());
    assert_eq!(holders("Top.c.w[0]"), Some(vec!["Top.c".to_string()]));
    assert_eq!(holders("Top.c.w[2]"), Some(vec!["Top".to_string(), "Top.c".to_string(), "Top.c.one".to_string()]));
    assert!(read.ir.nets().all(|net| net.path() != "Top.c.w[1]"), "iteration 1 declared no net");

    // the element no iteration declared, and the array as a whole, are no value in any form
    for body in ["c.w[1] = 5.0;", "signal r: Bit<f64>; r = c.w[1];", "signal r: [Bit<f64>; 3]; r = c.w;"] {
        let refused = SourceElaboration::run(&cells(body), "Top").expect_err(body);
        assert_eq!(SourceElaboration::codes(&refused), ["E0342"], "{body}: {refused:?}");
    }
    let whole = format!("{}module All(a: [Total; 3]) {{ a = [1.0, 2.0, 3.0]; }}\n\
                         module Top() {{ for k in 0..3 {{ if k != 1 {{ signal w: Total; w = 1.0; }} }} let all = All(w); }}\n", DriveReading::TOTAL);
    let refused = SourceElaboration::run(&whole, "Top").expect_err("the whole array has a gap");
    assert_eq!(SourceElaboration::codes(&refused), ["E0342"], "{refused:?}");
}

#[test]
fn two_drive_types_of_one_array_are_e0225() {
    // §5.2.15: every drive of a carrier holds one type, and the elements of an array are declared together
    let src = "nature Total; impl Discrete<f64> for Total {}\nimpl Resolve<f64> for Total { fn resolve<const N: usize>(d: [f64; N]) -> f64 { d.iter().sum() } }\n\
               impl Resolve<bool, f64> for Total { fn resolve<const N: usize>(d: [bool; N]) -> f64 { 0.0 } }\n\
               module Top() { signal w: [Total; 2]; w[0] = 1.0; w[1] = true; }";
    let refused = SourceElaboration::run(src, "Top").expect_err("two types");
    assert_eq!(SourceElaboration::codes(&refused), ["E0225"], "{refused:?}");
}

#[test]
fn own02_ac3_module_holds_no_drive_resolved_carrier_give() {
    // `Top` declares `w` and never writes it: it holds no drive and gives no initial value, and needs none for a drive type
    // with no `Default`; `Add` drives it, and the initial value of `Start` is the first commit of a drive of its own
    let src = format!("{}module Add(a: Total) {{ a = 2.0; }}\nmodule Start(a: Total = 1.0) {{ }}\nmodule Look(a: Total, out r: Bit<f64>) {{ r = a; }}\n\
                       module Top() {{ signal w: Total; signal r: Bit<f64>; let x = Add(w); let y = Start(w); let z = Look(w, r); }}", DriveReading::TOTAL);
    let read = DriveReading::of(&src);
    assert_eq!(read.drives("Top.w"), Some((ValueType::F64, vec![Some("Top.x".to_string()), Some("Top.y".to_string())])));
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
