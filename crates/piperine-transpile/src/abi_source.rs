//! The sources of `piperine-abi`, embedded (design "AbiSource"): generated code links the
//! ABI as an `rlib` built from these with `rustc` alone, so a user needs no `cargo` and no
//! checkout. `tests/abi_source.rs` compares the table with the crate's directory, so a new ABI
//! file cannot be left out.

use std::path::Path;

use crate::error::TranspileError;

/// The embedded ABI crate.
#[derive(Clone, Copy, Debug)]
pub struct AbiSource;

impl AbiSource {
    /// Every file of `crates/piperine-abi/src`, a path relative to it, as (path, text); `lib.rs` is the crate root.
    pub const FILES: &'static [(&'static str, &'static str)] = &[
        ("caller.rs", include_str!("../../piperine-abi/src/caller.rs")),
        ("caller/created_shape.rs", include_str!("../../piperine-abi/src/caller/created_shape.rs")),
        ("caller/failure_message.rs", include_str!("../../piperine-abi/src/caller/failure_message.rs")),
        ("caller/status_rule.rs", include_str!("../../piperine-abi/src/caller/status_rule.rs")),
        ("device.rs", include_str!("../../piperine-abi/src/device.rs")),
        ("difference.rs", include_str!("../../piperine-abi/src/difference.rs")),
        ("function_kind.rs", include_str!("../../piperine-abi/src/function_kind.rs")),
        ("layout.rs", include_str!("../../piperine-abi/src/layout.rs")),
        ("lens.rs", include_str!("../../piperine-abi/src/lens.rs")),
        ("lib.rs", include_str!("../../piperine-abi/src/lib.rs")),
        ("raw.rs", include_str!("../../piperine-abi/src/raw.rs")),
        ("raw/analog_tables.rs", include_str!("../../piperine-abi/src/raw/analog_tables.rs")),
        ("raw/code.rs", include_str!("../../piperine-abi/src/raw/code.rs")),
        ("raw/constants.rs", include_str!("../../piperine-abi/src/raw/constants.rs")),
        ("raw/frames.rs", include_str!("../../piperine-abi/src/raw/frames.rs")),
        ("raw/library.rs", include_str!("../../piperine-abi/src/raw/library.rs")),
        ("raw/pins.rs", include_str!("../../piperine-abi/src/raw/pins.rs")),
        ("raw/shape.rs", include_str!("../../piperine-abi/src/raw/shape.rs")),
        ("raw/specified.rs", include_str!("../../piperine-abi/src/raw/specified.rs")),
        ("raw/views.rs", include_str!("../../piperine-abi/src/raw/views.rs")),
        ("seconds.rs", include_str!("../../piperine-abi/src/seconds.rs")),
        ("shape.rs", include_str!("../../piperine-abi/src/shape.rs")),
        ("shape/builder.rs", include_str!("../../piperine-abi/src/shape/builder.rs")),
        ("shape/frame_lengths.rs", include_str!("../../piperine-abi/src/shape/frame_lengths.rs")),
        ("shape/index.rs", include_str!("../../piperine-abi/src/shape/index.rs")),
        ("shape/kept.rs", include_str!("../../piperine-abi/src/shape/kept.rs")),
        ("shape/specification.rs", include_str!("../../piperine-abi/src/shape/specification.rs")),
        ("shape/view.rs", include_str!("../../piperine-abi/src/shape/view.rs")),
        ("shape/write_floats.rs", include_str!("../../piperine-abi/src/shape/write_floats.rs")),
        ("shape/written.rs", include_str!("../../piperine-abi/src/shape/written.rs")),
        ("thunk.rs", include_str!("../../piperine-abi/src/thunk.rs")),
        ("validate.rs", include_str!("../../piperine-abi/src/validate.rs")),
        ("validate/access.rs", include_str!("../../piperine-abi/src/validate/access.rs")),
        ("validate/aspect_facts.rs", include_str!("../../piperine-abi/src/validate/aspect_facts.rs")),
        ("validate/entries.rs", include_str!("../../piperine-abi/src/validate/entries.rs")),
        ("validate/parameter_value.rs", include_str!("../../piperine-abi/src/validate/parameter_value.rs")),
        ("validate/refusal.rs", include_str!("../../piperine-abi/src/validate/refusal.rs")),
        ("validate/specification.rs", include_str!("../../piperine-abi/src/validate/specification.rs")),
        ("verify.rs", include_str!("../../piperine-abi/src/verify.rs")),
    ];

    /// Writes every file into `dir` (created if absent); `dir/lib.rs` is what
    /// `Rustc::rlib` builds.
    pub fn write_to(dir: &Path) -> Result<(), TranspileError> {
        let fail = |e: std::io::Error| TranspileError::Cache { directory: dir.to_path_buf(), cause: e.to_string() };
        std::fs::create_dir_all(dir).map_err(fail)?;
        for (name, text) in AbiSource::FILES {
            let target = dir.join(name);
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent).map_err(fail)?;
            }
            std::fs::write(target, text).map_err(fail)?;
        }
        Ok(())
    }
}
