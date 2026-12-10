//! The compiler settings of a run: `PIPERINE_RUSTC` and the cache directory, read from the environment by every host
//! alike. A host maps a settings failure to `Failure::Backend`. The library prints nothing.

pub use piperine_transpile::Settings;

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::path::PathBuf;

    use super::Settings;
    use crate::failure::Failure;

    /// Settings over a table of variables, a failure mapped as every host maps it.
    struct SettingsTable;

    impl SettingsTable {
        fn resolve(table: &[(&str, &str)]) -> Result<Settings, Failure> {
            let map: HashMap<String, String> = table.iter().map(|(name, value)| (name.to_string(), value.to_string())).collect();
            Settings::resolve(&|name| map.get(name).cloned()).map_err(|error| Failure::Backend(error.to_string()))
        }
    }

    /// A table that has a cache and no named compiler.
    const HOME: (&str, &str) = ("HOME", "/home/u");

    #[test]
    fn a_named_compiler_and_the_cache_are_kept_in_the_settings() {
        let settings = SettingsTable::resolve(&[HOME, ("PIPERINE_RUSTC", "/opt/rustc"), ("PIPERINE_CACHE_DIR", "/cache")]).unwrap_or_else(|error| panic!("{error:?}"));
        assert_eq!(settings.rustc, Some(PathBuf::from("/opt/rustc")));
        assert_eq!(settings.cache, PathBuf::from("/cache"));
        // an empty name is unset, exactly as `Settings::resolve` reads it
        let settings = SettingsTable::resolve(&[HOME, ("PIPERINE_RUSTC", "")]).unwrap_or_else(|error| panic!("{error:?}"));
        assert_eq!(settings.rustc, None);
        // with no cache variable the cache is under the home directory
        assert_eq!(settings.cache, PathBuf::from("/home/u/.cache/piperine"));
    }

    #[test]
    fn a_settings_failure_is_the_hosts_backend_failure() {
        match SettingsTable::resolve(&[]) {
            Err(Failure::Backend(message)) => {
                assert!(message.contains("PIPERINE_CACHE_DIR"), "the setting:\n{message}");
                assert!(message.contains("XDG_CACHE_HOME"), "the alternatives:\n{message}");
            }
            other => panic!("a settings failure, found {other:?}"),
        }
    }
}
