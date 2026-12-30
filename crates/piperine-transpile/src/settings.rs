//! Every value the transpiler reads from the environment, in one place (design
//! "Settings"). [`Settings::resolve`] is pure over a lookup, so tests pass a table and never
//! mutate the process environment; [`Settings::from_environment`] is the one reader, and
//! [`Mirror::from_environment`] the one of the server the pinned toolchain comes from.

use std::path::PathBuf;

use crate::cache::CacheLimit;
use crate::error::TranspileError;
use crate::linker::LinkerChoice;

/// The compiler named by the user, if any, the cache directory and the bytes it may hold.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    /// `PIPERINE_RUSTC`; `None` means `rustc` on `PATH`.
    pub rustc: Option<PathBuf>,
    /// The cache directory.
    pub cache: PathBuf,
    /// `PIPERINE_CACHE_LIMIT`: the bytes the entries of the cache may hold.
    pub limit: CacheLimit,
    /// `PIPERINE_LINKER`; `None` means `cc` when it answers, else the compiler's own.
    pub linker: Option<LinkerChoice>,
}

impl Settings {
    /// Settings with the compiler `rustc` and the cache directory `cache`, bounded by the default.
    pub fn new(rustc: Option<PathBuf>, cache: PathBuf) -> Settings {
        Settings { rustc, cache, limit: CacheLimit::DEFAULT, linker: None }
    }

    /// The settings of the process environment.
    pub fn from_environment() -> Result<Settings, TranspileError> {
        Settings::resolve(&|name| std::env::var(name).ok())
    }

    /// The settings `lookup` gives; an empty value counts as unset. The cache directory is
    /// the first of: `PIPERINE_CACHE_DIR` itself, `$XDG_CACHE_HOME/piperine`,
    /// `$HOME/.cache/piperine`, `%LOCALAPPDATA%\piperine`; none of the four is an
    /// `TranspileError::Setting`. `PIPERINE_CACHE_LIMIT` is the bound of the cache, a value that does not parse a
    /// `TranspileError::Setting` naming it, and the default when unset.
    pub fn resolve(lookup: &dyn Fn(&str) -> Option<String>) -> Result<Settings, TranspileError> {
        let get = |name: &str| lookup(name).filter(|v| !v.is_empty());
        let rustc = get("PIPERINE_RUSTC").map(PathBuf::from);
        let cache = if let Some(dir) = get("PIPERINE_CACHE_DIR") {
            PathBuf::from(dir)
        } else if let Some(xdg) = get("XDG_CACHE_HOME") {
            PathBuf::from(xdg).join("piperine")
        } else if let Some(home) = get("HOME") {
            PathBuf::from(home).join(".cache").join("piperine")
        } else if let Some(local) = get("LOCALAPPDATA") {
            PathBuf::from(local).join("piperine")
        } else {
            return Err(TranspileError::Setting {
                name: "PIPERINE_CACHE_DIR",
                value: String::new(),
                valid: "a directory; or set XDG_CACHE_HOME, HOME or LOCALAPPDATA for the default",
            });
        };
        let limit = match get(CacheLimit::SETTING) {
            Some(text) => CacheLimit::parse(&text)?,
            None => CacheLimit::DEFAULT,
        };
        let linker = get(LinkerChoice::SETTING).map(|text| LinkerChoice::parse(&text)).transpose()?;
        Ok(Settings { rustc, cache, limit, linker })
    }
}

/// Where the pinned toolchain's archives are fetched from: `PIPERINE_TOOLCHAIN_MIRROR`
/// (`https://…`, `http://…` or `file://…`), else the Rust distribution server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mirror {
    base: String,
}

impl Mirror {
    /// The Rust distribution server used when no mirror is configured.
    pub const DEFAULT: &'static str = "https://static.rust-lang.org/dist";

    /// A mirror at `base`, a trailing `/` dropped.
    pub fn new(base: &str) -> Mirror {
        Mirror { base: base.trim_end_matches('/').to_string() }
    }

    /// The mirror this process's environment names, else the Rust distribution server.
    pub fn from_environment() -> Mirror {
        Mirror::resolve(&|name| std::env::var(name).ok())
    }

    /// The mirror `lookup` gives for `PIPERINE_TOOLCHAIN_MIRROR` (an empty value counts as unset),
    /// else [`Mirror::DEFAULT`].
    pub fn resolve(lookup: &dyn Fn(&str) -> Option<String>) -> Mirror {
        Mirror::new(&lookup("PIPERINE_TOOLCHAIN_MIRROR").filter(|v| !v.is_empty()).unwrap_or_else(|| Mirror::DEFAULT.to_string()))
    }

    /// The URL of the archive `file`.
    pub fn url_of(&self, file: &str) -> String {
        format!("{}/{file}", self.base)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::path::PathBuf;

    use super::{Mirror, Settings};
    use crate::error::TranspileError;

    /// The settings a table of variables resolves to.
    struct SettingsTable;

    impl SettingsTable {
        fn resolve(table: &[(&str, &str)]) -> Result<Settings, TranspileError> {
            let map: HashMap<String, String> = table.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
            Settings::resolve(&|name| map.get(name).cloned())
        }
    }

    // RS-04 AC 9: PIPERINE_CACHE_DIR, else $XDG_CACHE_HOME/piperine, else
    // $HOME/.cache/piperine, else %LOCALAPPDATA%\piperine.
    #[test]
    fn the_cache_directory_follows_the_four_rules() {
        let all = [
            ("PIPERINE_CACHE_DIR", "/pc"),
            ("XDG_CACHE_HOME", "/xdg"),
            ("HOME", "/home/u"),
            ("LOCALAPPDATA", "/local"),
        ];
        assert_eq!(SettingsTable::resolve(&all).unwrap().cache, PathBuf::from("/pc"));
        assert_eq!(SettingsTable::resolve(&all[1..]).unwrap().cache, PathBuf::from("/xdg/piperine"));
        assert_eq!(SettingsTable::resolve(&all[2..]).unwrap().cache, PathBuf::from("/home/u/.cache/piperine"));
        assert_eq!(SettingsTable::resolve(&all[3..]).unwrap().cache, PathBuf::from("/local/piperine"));
        // an empty value is unset
        assert_eq!(
            SettingsTable::resolve(&[("PIPERINE_CACHE_DIR", ""), ("HOME", "/home/u")]).unwrap().cache,
            PathBuf::from("/home/u/.cache/piperine")
        );
        // none of the four: an error naming the setting
        assert!(matches!(SettingsTable::resolve(&[]), Err(TranspileError::Setting { name: "PIPERINE_CACHE_DIR", .. })));
    }

    // RS-03 AC 1: PIPERINE_RUSTC, else `rustc` on PATH (None here).
    #[test]
    fn the_compiler_is_the_variable_then_the_path() {
        let home = ("HOME", "/h");
        assert_eq!(SettingsTable::resolve(&[("PIPERINE_RUSTC", "/opt/rustc"), home]).unwrap().rustc, Some(PathBuf::from("/opt/rustc")));
        assert_eq!(SettingsTable::resolve(&[home]).unwrap().rustc, None);
        assert_eq!(SettingsTable::resolve(&[("PIPERINE_RUSTC", ""), home]).unwrap().rustc, None);
    }

    #[test]
    fn the_mirror_is_the_variable_then_the_rust_distribution_server() {
        let mirror = |value: Option<&str>| Mirror::resolve(&|_| value.map(str::to_string));
        assert_eq!(mirror(None).url_of("a.tar.gz"), "https://static.rust-lang.org/dist/a.tar.gz");
        assert_eq!(mirror(Some("")).url_of("a.tar.gz"), "https://static.rust-lang.org/dist/a.tar.gz");
        assert_eq!(mirror(Some("file:///srv/dist/")).url_of("a.tar.gz"), "file:///srv/dist/a.tar.gz");
    }
}
