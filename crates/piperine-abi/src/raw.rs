//! The C contract of abi.md §3: every struct `#[repr(C)]`
//! with its fields in the listed order, every enumeration a group of named
//! `u32` constants. Values start at 1 (flags at bit 0), so an all-zero entry
//! never carries a valid kind. Beside it, the one typed view of a cell's
//! bytes (`PlainOldData`, with `from_bytes`, `from_bytes_mut` and `as_bytes`) the lenses use.
//!
//! One file per section of the contract: `views`, `calls`, `shape`, `constants`; every path is re-exported here. Beside them, until the
//! raw layout flips, stand the structs and constants of the specification (`library`, `pins`, `analog_tables`, `code`, `frames`,
//! and the groups at the end of `constants`) and `specified`, which measures each of them.

mod analog_tables;
mod calls;
mod code;
mod constants;
mod frames;
mod library;
mod pins;
mod shape;
mod specified;
mod views;

pub use analog_tables::*;
pub use calls::*;
pub use code::*;
pub use constants::*;
pub use frames::*;
pub use library::*;
pub use pins::*;
pub use shape::*;
pub use specified::*;
pub use views::*;

#[cfg(test)]
mod tests {
    use super::*;
    use core::mem::offset_of;

    /// The comparison the layout tests share.
    struct LayoutChecks;

    impl LayoutChecks {
        /// One struct of the table: its measured size and alignment against the C
        /// layout, and each field's measured offset against the expected one.
        fn check(name: &str, size: (usize, usize), align: (usize, usize), fields: &[(&str, usize, usize)]) {
            assert_eq!(size.0, size.1, "size_of::<{name}>()");
            assert_eq!(align.0, align.1, "align_of::<{name}>()");
            for (field, got, want) in fields {
                assert_eq!(got, want, "offset of {name}.{field}");
            }
        }
    }
    
    #[test]
    fn struct_layouts_match_the_abi() {
        assert_eq!(size_of::<usize>(), 8, "the table is for a 64-bit target");
    
        LayoutChecks::check("Str", (size_of::<Str>(), 16), (align_of::<Str>(), 8), &[
            ("ptr", offset_of!(Str, pointer), 0),
            ("len", offset_of!(Str, len), 8),
        ]);
        LayoutChecks::check("Bytes", (size_of::<Bytes>(), 16), (align_of::<Bytes>(), 8), &[
            ("ptr", offset_of!(Bytes, pointer), 0),
            ("len", offset_of!(Bytes, len), 8),
        ]);
        LayoutChecks::check("List", (size_of::<List<Pin>>(), 24), (align_of::<List<Pin>>(), 8), &[
            ("ptr", offset_of!(List<Pin>, pointer), 0),
            ("len", offset_of!(List<Pin>, len), 8),
            ("stride", offset_of!(List<Pin>, stride), 16),
        ]);
        LayoutChecks::check("Library", (size_of::<Library>(), 64), (align_of::<Library>(), 8), &[
            ("size", offset_of!(Library, size), 0),
            ("minor", offset_of!(Library, minor), 4),
            ("name", offset_of!(Library, name), 8),
            ("build", offset_of!(Library, build), 24),
            ("modules", offset_of!(Library, modules), 40),
        ]);
        LayoutChecks::check("Module", (size_of::<CallModule>(), 64), (align_of::<CallModule>(), 8), &[
            ("name", offset_of!(CallModule, name), 0),
            ("prototype", offset_of!(CallModule, prototype), 16),
            ("data", offset_of!(CallModule, data), 24),
            ("create", offset_of!(CallModule, create), 32),
            ("destroy", offset_of!(CallModule, destroy), 40),
            ("eval", offset_of!(CallModule, eval), 48),
            ("react", offset_of!(CallModule, react), 56),
        ]);
        LayoutChecks::check("Value", (size_of::<CallValue>(), 24), (align_of::<CallValue>(), 8), &[
            ("pin", offset_of!(CallValue, pin), 0),
            ("bytes", offset_of!(CallValue, bytes), 8),
        ]);
        LayoutChecks::check("Created", (size_of::<Created>(), 24), (align_of::<Created>(), 8), &[
            ("status", offset_of!(Created, status), 0),
            ("instance", offset_of!(Created, instance), 8),
            ("shape", offset_of!(Created, shape), 16),
        ]);
        LayoutChecks::check("Instance", (size_of::<CallInstance>(), 0), (align_of::<CallInstance>(), 1), &[]);
        LayoutChecks::check("Note", (size_of::<Note>(), 256), (align_of::<Note>(), 4), &[
            ("code", offset_of!(Note, code), 0),
            ("len", offset_of!(Note, len), 4),
            ("text", offset_of!(Note, text), 8),
        ]);
        LayoutChecks::check("Shape", (size_of::<RawShape>(), 152), (align_of::<RawShape>(), 8), &[
            ("size", offset_of!(RawShape, size), 0),
            ("pins", offset_of!(RawShape, pins), 8),
            ("terms", offset_of!(RawShape, terms), 32),
            ("inputs", offset_of!(RawShape, inputs), 56),
            ("watches", offset_of!(RawShape, watches), 80),
            ("functions", offset_of!(RawShape, functions), 104),
            ("reactions", offset_of!(RawShape, reactions), 128),
        ]);
        LayoutChecks::check("Pin", (size_of::<Pin>(), 144), (align_of::<Pin>(), 8), &[
            ("name", offset_of!(Pin, name), 0),
            ("origin", offset_of!(Pin, origin), 16),
            ("kind", offset_of!(Pin, kind), 32),
            ("role", offset_of!(Pin, role), 36),
            ("global", offset_of!(Pin, global), 40),
            ("flags", offset_of!(Pin, flags), 44),
            ("layout", offset_of!(Pin, layout), 48),
            ("unit", offset_of!(Pin, unit), 80),
            ("init", offset_of!(Pin, initial_value), 96),
            ("check", offset_of!(Pin, check), 112),
            ("abstol", offset_of!(Pin, abstol), 120),
            ("count", offset_of!(Pin, count), 136),
        ]);
        LayoutChecks::check("Layout", (size_of::<ShapeLayout>(), 32), (align_of::<ShapeLayout>(), 8), &[
            ("size", offset_of!(ShapeLayout, size), 0),
            ("align", offset_of!(ShapeLayout, align), 4),
            ("fields", offset_of!(ShapeLayout, fields), 8),
        ]);
        LayoutChecks::check("Field", (size_of::<ShapeField>(), 32), (align_of::<ShapeField>(), 8), &[
            ("name", offset_of!(ShapeField, name), 0),
            ("leaf", offset_of!(ShapeField, leaf), 16),
            ("offset", offset_of!(ShapeField, offset), 20),
            ("count", offset_of!(ShapeField, count), 24),
        ]);
        LayoutChecks::check("Term", (size_of::<ShapeTerm>(), 56), (align_of::<ShapeTerm>(), 8), &[
            ("name", offset_of!(ShapeTerm, name), 0),
            ("origin", offset_of!(ShapeTerm, origin), 16),
            ("op", offset_of!(ShapeTerm, op), 32),
            ("plus", offset_of!(ShapeTerm, plus), 36),
            ("minus", offset_of!(ShapeTerm, minus), 40),
            ("abstol", offset_of!(ShapeTerm, abstol), 44),
            ("max", offset_of!(ShapeTerm, max), 48),
        ]);
        LayoutChecks::check("Input", (size_of::<Input>(), 40), (align_of::<Input>(), 8), &[
            ("name", offset_of!(Input, name), 0),
            ("origin", offset_of!(Input, origin), 16),
            ("kind", offset_of!(Input, kind), 32),
        ]);
        LayoutChecks::check("Watch", (size_of::<Watch>(), 88), (align_of::<Watch>(), 8), &[
            ("name", offset_of!(Watch, name), 0),
            ("origin", offset_of!(Watch, origin), 16),
            ("kind", offset_of!(Watch, kind), 32),
            ("layout", offset_of!(Watch, layout), 40),
            ("event", offset_of!(Watch, event), 72),
            ("ttol", offset_of!(Watch, ttol), 76),
            ("etol", offset_of!(Watch, etol), 80),
        ]);
        LayoutChecks::check("Cell", (size_of::<ShapeCell>(), 12), (align_of::<ShapeCell>(), 4), &[
            ("kind", offset_of!(ShapeCell, kind), 0),
            ("index", offset_of!(ShapeCell, index), 4),
            ("part", offset_of!(ShapeCell, part), 8),
        ]);
        LayoutChecks::check("Partial", (size_of::<Partial>(), 16), (align_of::<Partial>(), 4), &[
            ("write", offset_of!(Partial, write), 0),
            ("to", offset_of!(Partial, to), 4),
            ("read", offset_of!(Partial, read), 8),
            ("at", offset_of!(Partial, at), 12),
        ]);
        LayoutChecks::check("Function", (size_of::<ShapeFunction>(), 136), (align_of::<ShapeFunction>(), 8), &[
            ("name", offset_of!(ShapeFunction, name), 0),
            ("origin", offset_of!(ShapeFunction, origin), 16),
            ("flags", offset_of!(ShapeFunction, flags), 32),
            ("reads", offset_of!(ShapeFunction, reads), 40),
            ("writes", offset_of!(ShapeFunction, writes), 64),
            ("partials", offset_of!(ShapeFunction, partials), 88),
            ("elements", offset_of!(ShapeFunction, elements), 112),
        ]);
        LayoutChecks::check("Reaction", (size_of::<ShapeReaction>(), 136), (align_of::<ShapeReaction>(), 8), &[
            ("name", offset_of!(ShapeReaction, name), 0),
            ("origin", offset_of!(ShapeReaction, origin), 16),
            ("flags", offset_of!(ShapeReaction, flags), 32),
            ("on", offset_of!(ShapeReaction, on), 40),
            ("reads", offset_of!(ShapeReaction, reads), 64),
            ("writes", offset_of!(ShapeReaction, writes), 88),
            ("elements", offset_of!(ShapeReaction, elements), 112),
        ]);
        LayoutChecks::check("Statement", (size_of::<ShapeStatement>(), 24), (align_of::<ShapeStatement>(), 8), &[
            ("pin", offset_of!(ShapeStatement, pin), 0),
            ("offset", offset_of!(ShapeStatement, offset), 4),
            ("len", offset_of!(ShapeStatement, len), 8),
            ("flags", offset_of!(ShapeStatement, flags), 12),
            ("min_after", offset_of!(ShapeStatement, min_after), 16),
        ]);
        LayoutChecks::check("Eval", (size_of::<CallEval>(), 48), (align_of::<CallEval>(), 8), &[
            ("size", offset_of!(CallEval, size), 0),
            ("input", offset_of!(CallEval, input), 8),
            ("output", offset_of!(CallEval, output), 16),
            ("seed", offset_of!(CallEval, seed), 24),
            ("jac", offset_of!(CallEval, jacobian), 32),
            ("note", offset_of!(CallEval, note), 40),
        ]);
        LayoutChecks::check("React", (size_of::<CallReact>(), 40), (align_of::<CallReact>(), 8), &[
            ("size", offset_of!(CallReact, size), 0),
            ("input", offset_of!(CallReact, input), 8),
            ("host", offset_of!(CallReact, host), 16),
            ("host_data", offset_of!(CallReact, host_data), 24),
            ("note", offset_of!(CallReact, note), 32),
        ]);
        LayoutChecks::check("Host", (size_of::<Host>(), 24), (align_of::<Host>(), 8), &[
            ("size", offset_of!(Host, size), 0),
            ("commit", offset_of!(Host, commit), 8),
            ("commit_element", offset_of!(Host, commit_element), 16),
        ]);
        LayoutChecks::check("ArrayView", (size_of::<ArrayView>(), 32), (align_of::<ArrayView>(), 8), &[
            ("context", offset_of!(ArrayView, context), 0),
            ("count", offset_of!(ArrayView, count), 8),
            ("size", offset_of!(ArrayView, size), 16),
            ("read", offset_of!(ArrayView, read), 24),
        ]);
    }
}
