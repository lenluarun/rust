//! Load and validate built-in, global and project profiles.
use crate::{engine::Engine, profile::Profile};
use serde::Deserialize;
use std::{
    ffi::OsString,
    fs, io,
    path::{Path, PathBuf},
};
use thiserror::Error;

/// Typed validation, lookup or filesystem failure.
#[derive(Debug, Error)]
pub enum ConfigError {
    /// Configuration data was invalid.
    #[error("{0}")]
    Invalid(String),
    /// A config file could not be accessed.
    #[error(transparent)]
    Io(#[from] io::Error),
}
/// Read boundary for config files. Missing files are optional.
pub trait ConfigSource {
    /// Read a UTF-8 document or return a filesystem error.
    fn read(&self, path: &Path) -> io::Result<String>;
}
/// Read configuration from the local filesystem.
pub struct LocalFiles;
impl ConfigSource for LocalFiles {
    fn read(&self, path: &Path) -> io::Result<String> {
        fs::read_to_string(path)
    }
}
#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Layer {
    stats: Stats,
    profiles: Vec<Profile>,
}
#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Stats {
    enabled: Option<bool>,
}
/// Starter config, also compiled into the offline executable.
pub const STARTER: &str = include_str!("profiles.toml");
/// Effective, validated configuration. Later definitions win on equal match scores.
pub struct Config {
    /// Available profiles in precedence order, lowest first.
    pub profiles: Vec<Profile>,
    /// Whether to append local statistics.
    pub stats: bool,
}
impl Config {
    /// Merge built-ins, then the supplied optional paths in order.
    pub fn load(source: &impl ConfigSource, paths: &[PathBuf]) -> Result<Self, ConfigError> {
        let mut config = Self {
            profiles: Vec::new(),
            stats: true,
        };
        config.merge(STARTER, false)?;
        for path in paths {
            match source.read(path) {
                Ok(doc) => config
                    .merge(&doc, true)
                    .map_err(|e| ConfigError::Invalid(format!("{}: {e}", path.display())))?,
                Err(e) if e.kind() == io::ErrorKind::NotFound => (),
                Err(e) => return Err(e.into()),
            }
        }
        Ok(config)
    }
    fn merge(&mut self, doc: &str, validate_regexes: bool) -> Result<(), ConfigError> {
        let layer: Layer = toml::from_str(doc).map_err(|e| ConfigError::Invalid(format!("{e}")))?;
        if let Some(on) = layer.stats.enabled {
            self.stats = on;
        }
        for p in layer.profiles {
            if p.name.trim().is_empty()
                || p.commands.is_empty()
                || p.commands
                    .iter()
                    .any(|s| !(1..=2).contains(&s.split_whitespace().count()))
            {
                return Err(ConfigError::Invalid(format!(
                    "invalid profile selectors for {}",
                    p.name
                )));
            }
            // Shipped expressions are compiled by the complete fixture suite.
            if validate_regexes {
                Engine::new(&p, false)
                    .map_err(|e| ConfigError::Invalid(format!("{}: {e}", p.name)))?;
            }
            self.profiles.retain(|existing| existing.name != p.name);
            self.profiles.push(p);
        }
        Ok(())
    }
    /// Resolve an explicit profile or automatically select the most specific match.
    pub fn select(
        &self,
        explicit: Option<&str>,
        program: &str,
        args: &[OsString],
    ) -> Result<&Profile, ConfigError> {
        if let Some(name) = explicit {
            self.profiles
                .iter()
                .find(|p| p.name == name)
                .ok_or_else(|| ConfigError::Invalid(format!("unknown profile: {name}")))
        } else {
            self.profiles
                .iter()
                .filter_map(|p| p.score(program, args).map(|s| (s, p)))
                .max_by_key(|(s, _)| *s)
                .map(|(_, p)| p)
                .ok_or_else(|| ConfigError::Invalid("no matching profile".into()))
        }
    }
}
/// Global config location following platform conventions.
pub fn global_path() -> Option<PathBuf> {
    directories::BaseDirs::new().map(|d| d.config_dir().join("rustycli/config.toml"))
}
/// Read global and current-directory configuration in precedence order.
pub fn current() -> Result<Config, ConfigError> {
    let paths = global_path()
        .into_iter()
        .chain(Some(PathBuf::from(".rustycli.toml")))
        .collect::<Vec<_>>();
    Config::load(&LocalFiles, &paths)
}
/// Atomically install the starter configuration. Existing files are preserved.
pub fn init(global: bool) -> io::Result<PathBuf> {
    use std::io::Write;
    let path = if global {
        global_path().ok_or_else(|| io::Error::other("user config directory unavailable"))?
    } else {
        PathBuf::from("./.rustycli.toml")
    };
    let dir = path.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(dir)?;
    let mut temp = tempfile::NamedTempFile::new_in(dir)?;
    temp.write_all(STARTER.as_bytes())?;
    temp.as_file().sync_all()?;
    temp.persist_noclobber(&path).map_err(|e| e.error)?;
    Ok(path)
}
