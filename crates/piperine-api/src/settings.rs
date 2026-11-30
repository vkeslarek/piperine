//! The runtime selection of a run: the backend and the compiler settings, chosen by the one
//! precedence every host shares. The command-line flag (the Python keyword) is read first, then
//! `PIPERINE_BACKEND`, then the run table's `backend` key, then `rust`; the settings read
//! `PIPERINE_RUSTC` and the cache directory. The library prints nothing.

use crate::backend::Backend;
use crate::failure::Failure;
pub use piperine_transpile::Settings;

/// The variable that names a backend when no flag or keyword does.
pub const BACKEND_VARIABLE: &str = "PIPERINE_BACKEND";

/// Why a runtime selection failed.
#[derive(Debug)]
pub enum SelectionError {
    /// The explicitly selected backend (a command-line flag or a Python keyword) is no backend:
    /// the caller's usage error.
    Flag(Failure),
    /// The environment variable, the run table's key or the settings failed.
    Other(Failure),
}

impl SelectionError {
    /// The failure, whichever place selected it.
    pub fn into_failure(self) -> Failure {
        match self {
            SelectionError::Flag(failure) | SelectionError::Other(failure) => failure,
        }
    }
}

/// The backend and settings of one run.
#[derive(Debug, Clone, PartialEq)]
pub struct RuntimeSelection {
    /// The selected backend.
    pub backend: Backend,
    /// The compiler and cache settings.
    pub settings: Settings,
}

impl RuntimeSelection {
    /// The selection of this process's environment: the flag (a Python keyword), then
    /// `PIPERINE_BACKEND`, then the run's `backend` key, then `rust`; the settings from
    /// `PIPERINE_RUSTC`, the cache variables and the platform defaults.
    pub fn from_environment(flag: Option<&str>, key: Option<&str>) -> Result<RuntimeSelection, SelectionError> {
        RuntimeSelection::resolve(flag, key, &|name| std::env::var(name).ok())
    }

    /// The backend alone of this process's environment: the flag, then `PIPERINE_BACKEND`, then
    /// the run's `backend` key, then `rust`. A caller that already holds its settings reads only
    /// this, so no environment setting outside the backend is touched.
    pub fn backend_from_environment(flag: Option<&str>, key: Option<&str>) -> Result<Backend, SelectionError> {
        RuntimeSelection::backend_resolve(flag, key, &|name| std::env::var(name).ok())
    }

    /// [`RuntimeSelection::backend_from_environment`] over `lookup`, so a test names the
    /// variables it reads and never mutates the process environment.
    pub fn backend_resolve(flag: Option<&str>, key: Option<&str>, lookup: &dyn Fn(&str) -> Option<String>) -> Result<Backend, SelectionError> {
        let variable = lookup(BACKEND_VARIABLE).filter(|value| !value.is_empty());
        match flag {
            Some(text) => Backend::parse(text).map_err(SelectionError::Flag),
            None => Backend::choose(None, variable.as_deref(), key).map_err(SelectionError::Other),
        }
    }

    /// [`RuntimeSelection::from_environment`] over `lookup`, so a test names the variables it
    /// reads and never mutates the process environment. An empty value counts as unset.
    pub fn resolve(flag: Option<&str>, key: Option<&str>, lookup: &dyn Fn(&str) -> Option<String>) -> Result<RuntimeSelection, SelectionError> {
        let backend = RuntimeSelection::backend_resolve(flag, key, lookup)?;
        let settings = Settings::resolve(lookup).map_err(|error| SelectionError::Other(Failure::Backend(error.to_string())))?;
        Ok(RuntimeSelection { backend, settings })
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::path::PathBuf;

    use super::{RuntimeSelection, SelectionError, BACKEND_VARIABLE};
    use crate::backend::Backend;
    use crate::failure::Failure;

    /// A selection over a table of variables.
    struct SelectionTable;

    impl SelectionTable {
        fn resolve(table: &[(&str, &str)], flag: Option<&str>, key: Option<&str>) -> Result<RuntimeSelection, SelectionError> {
            let map: HashMap<String, String> = table.iter().map(|(name, value)| (name.to_string(), value.to_string())).collect();
            RuntimeSelection::resolve(flag, key, &|name| map.get(name).cloned())
        }
    }

    /// A table that has a cache and no named compiler.
    const HOME: (&str, &str) = ("HOME", "/home/u");

    #[test]
    fn the_flag_then_the_variable_then_the_key_then_rust() {
        // CLI-04 AC 7 over every presence pattern: each place names a backend no earlier place
        // names, so the winner shows which place was read.
        let cases: [(Option<&str>, Option<&str>, Option<&str>, Backend); 8] = [
            (None, None, None, Backend::Rust),
            (None, None, Some("interp"), Backend::Interpreter),
            (None, Some("rust"), None, Backend::Rust),
            (None, Some("interp"), Some("rust"), Backend::Interpreter),
            (Some("interp"), None, None, Backend::Interpreter),
            (Some("interp"), None, Some("rust"), Backend::Interpreter),
            (Some("interp"), Some("rust"), None, Backend::Interpreter),
            (Some("rust"), Some("interp"), Some("interp"), Backend::Rust),
        ];
        for (flag, variable, key, want) in cases {
            let mut table = vec![HOME];
            if let Some(variable) = variable {
                table.push((BACKEND_VARIABLE, variable));
            }
            let selected = SelectionTable::resolve(&table, flag, key).unwrap_or_else(|error| panic!("{flag:?} {variable:?} {key:?}: {}", error.into_failure()));
            assert_eq!(selected.backend, want, "flag {flag:?}, variable {variable:?}, key {key:?}");
            assert_eq!(selected.settings.cache, PathBuf::from("/home/u/.cache/piperine"), "the settings follow the same lookup");
        }
    }

    #[test]
    fn the_backend_alone_reads_the_same_three_places() {
        // the commands that already hold their settings (build, test, info) read only the
        // backend, through the same precedence
        let table = [(BACKEND_VARIABLE, "interp")];
        let map: HashMap<String, String> = table.iter().map(|(name, value)| (name.to_string(), value.to_string())).collect();
        let resolve = |flag: Option<&str>, key: Option<&str>| RuntimeSelection::backend_resolve(flag, key, &|name| map.get(name).cloned());
        assert_eq!(resolve(Some("rust"), Some("interp")).unwrap_or_else(|error| panic!("{}", error.into_failure())), Backend::Rust);
        assert_eq!(resolve(None, Some("rust")).unwrap_or_else(|error| panic!("{}", error.into_failure())), Backend::Interpreter);
        let none: HashMap<String, String> = HashMap::new();
        assert_eq!(
            RuntimeSelection::backend_resolve(None, Some("rust"), &|name| none.get(name).cloned()).unwrap_or_else(|error| panic!("{}", error.into_failure())),
            Backend::Rust
        );
        assert_eq!(
            RuntimeSelection::backend_resolve(None, None, &|name| none.get(name).cloned()).unwrap_or_else(|error| panic!("{}", error.into_failure())),
            Backend::Rust
        );
    }

    #[test]
    fn a_bad_flag_is_the_flags_error_and_a_bad_variable_or_key_is_the_hosts() {
        for (flag, variable, key) in [(Some("x"), None, None), (None, Some("x"), None), (None, None, Some("x"))] {
            let mut table = vec![HOME];
            if let Some(variable) = variable {
                table.push((BACKEND_VARIABLE, variable));
            }
            match SelectionTable::resolve(&table, flag, key) {
                Err(SelectionError::Flag(failure)) if flag.is_some() => {
                    assert!(failure.to_string().contains("`x`") && matches!(failure, Failure::Host { code: "P0010", .. }), "{failure}");
                }
                Err(SelectionError::Other(failure)) if flag.is_none() => {
                    assert!(failure.to_string().contains("`x`") && matches!(failure, Failure::Host { code: "P0010", .. }), "{failure}");
                }
                other => panic!("{flag:?} {variable:?} {key:?}: {other:?}"),
            }
        }
    }

    #[test]
    fn a_named_compiler_and_the_cache_are_kept_in_the_settings() {
        let table = [HOME, ("PIPERINE_RUSTC", "/opt/rustc"), ("PIPERINE_CACHE_DIR", "/cache")];
        let selected = SelectionTable::resolve(&table, None, None).unwrap_or_else(|error| panic!("{}", error.into_failure()));
        assert_eq!(selected.backend, Backend::Rust);
        assert_eq!(selected.settings.rustc, Some(PathBuf::from("/opt/rustc")));
        assert_eq!(selected.settings.cache, PathBuf::from("/cache"));
        // an empty name is unset, exactly as `Settings::resolve` reads it
        let selected = SelectionTable::resolve(&[HOME, ("PIPERINE_RUSTC", "")], None, None).unwrap_or_else(|error| panic!("{}", error.into_failure()));
        assert_eq!(selected.settings.rustc, None);
    }

    #[test]
    fn a_settings_failure_is_the_hosts_backend_failure() {
        match SelectionTable::resolve(&[], None, None) {
            Err(SelectionError::Other(Failure::Backend(message))) => {
                assert!(message.contains("PIPERINE_CACHE_DIR"), "the setting:\n{message}");
                assert!(message.contains("XDG_CACHE_HOME"), "the alternatives:\n{message}");
            }
            other => panic!("a settings failure, found {other:?}"),
        }
    }
}
