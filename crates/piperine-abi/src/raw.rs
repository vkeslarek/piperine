//! The C contract of ABI §1 to §3: every struct `#[repr(C)]`
//! with its fields in the listed order, every enumeration a group of named
//! `u32` constants. Values start at 1 (flags at bit 0), so an all-zero entry
//! never carries a valid kind. Beside it, the one typed view of a cell's
//! bytes (`PlainOldData`, with `from_bytes`, `from_bytes_mut` and `as_bytes`) the lenses use.
//!
//! One file per section of the contract: `views`, `library`, `shape`, `pins`, `analog_tables`, `code`, `frames`,
//! `constants`, and `specified`, which measures each struct of the specification; every path is re-exported here.

mod analog_tables;
mod code;
mod constants;
mod frames;
mod library;
mod pins;
mod shape;
mod specified;
mod views;

pub use analog_tables::*;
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
        LayoutChecks::check("List", (size_of::<List<ShapeField>>(), 24), (align_of::<List<ShapeField>>(), 8), &[
            ("ptr", offset_of!(List<ShapeField>, pointer), 0),
            ("len", offset_of!(List<ShapeField>, len), 8),
            ("stride", offset_of!(List<ShapeField>, stride), 16),
        ]);
        LayoutChecks::check("Library", (size_of::<RawLibrary>(), 64), (align_of::<RawLibrary>(), 8), &[
            ("size", offset_of!(RawLibrary, size), 0),
            ("minor", offset_of!(RawLibrary, minor), 4),
            ("name", offset_of!(RawLibrary, name), 8),
            ("build", offset_of!(RawLibrary, build), 24),
            ("device_types", offset_of!(RawLibrary, device_types), 40),
        ]);
        LayoutChecks::check("DeviceType", (size_of::<RawDeviceType>(), 64), (align_of::<RawDeviceType>(), 8), &[
            ("name", offset_of!(RawDeviceType, name), 0),
            ("default_shape", offset_of!(RawDeviceType, default_shape), 16),
            ("data", offset_of!(RawDeviceType, data), 24),
            ("create", offset_of!(RawDeviceType, create), 32),
            ("destroy", offset_of!(RawDeviceType, destroy), 40),
            ("evaluate", offset_of!(RawDeviceType, evaluate), 48),
            ("react", offset_of!(RawDeviceType, react), 56),
        ]);
        LayoutChecks::check("ParameterValue", (size_of::<RawParameterValue>(), 24), (align_of::<RawParameterValue>(), 8), &[
            ("discrete_pin", offset_of!(RawParameterValue, discrete_pin), 0),
            ("bytes", offset_of!(RawParameterValue, bytes), 8),
        ]);
        LayoutChecks::check("Created", (size_of::<RawCreated>(), 24), (align_of::<RawCreated>(), 8), &[
            ("status", offset_of!(RawCreated, status), 0),
            ("instance", offset_of!(RawCreated, instance), 8),
            ("shape", offset_of!(RawCreated, shape), 16),
        ]);
        LayoutChecks::check("Instance", (size_of::<RawInstance>(), 0), (align_of::<RawInstance>(), 1), &[]);
        LayoutChecks::check("FailureMessage", (size_of::<RawFailureMessage>(), 256), (align_of::<RawFailureMessage>(), 4), &[
            ("code", offset_of!(RawFailureMessage, code), 0),
            ("length", offset_of!(RawFailureMessage, length), 4),
            ("text", offset_of!(RawFailureMessage, text), 8),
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
        LayoutChecks::check("FunctionFrame", (size_of::<RawFunctionFrame>(), 48), (align_of::<RawFunctionFrame>(), 8), &[
            ("size", offset_of!(RawFunctionFrame, size), 0),
            ("reads", offset_of!(RawFunctionFrame, reads), 8),
            ("writes", offset_of!(RawFunctionFrame, writes), 16),
            ("wanted", offset_of!(RawFunctionFrame, wanted), 24),
            ("partials", offset_of!(RawFunctionFrame, partials), 32),
            ("message", offset_of!(RawFunctionFrame, message), 40),
        ]);
        LayoutChecks::check("ReactionFrame", (size_of::<RawReactionFrame>(), 40), (align_of::<RawReactionFrame>(), 8), &[
            ("size", offset_of!(RawReactionFrame, size), 0),
            ("reads", offset_of!(RawReactionFrame, reads), 8),
            ("commit_queue", offset_of!(RawReactionFrame, commit_queue), 16),
            ("commit_queue_context", offset_of!(RawReactionFrame, commit_queue_context), 24),
            ("message", offset_of!(RawReactionFrame, message), 32),
        ]);
        LayoutChecks::check("CommitQueue", (size_of::<RawCommitQueue>(), 16), (align_of::<RawCommitQueue>(), 8), &[
            ("size", offset_of!(RawCommitQueue, size), 0),
            ("commit", offset_of!(RawCommitQueue, commit), 8),
        ]);
        LayoutChecks::check("ArrayView", (size_of::<RawArrayView>(), 32), (align_of::<RawArrayView>(), 8), &[
            ("context", offset_of!(RawArrayView, context), 0),
            ("element_count", offset_of!(RawArrayView, element_count), 8),
            ("element_size", offset_of!(RawArrayView, element_size), 16),
            ("read", offset_of!(RawArrayView, read), 24),
        ]);
    }
}
