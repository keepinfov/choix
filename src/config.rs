use std::{collections::HashMap, env, fs, path::PathBuf};

use anyhow::{anyhow, Context, Result};
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize)]
pub struct Config {
    pub profiles: HashMap<String, Profile>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Profile {
    pub question: String,
    #[serde(default = "default_true")]
    pub remember: bool,
    pub options: Vec<OptionSpec>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct OptionSpec {
    pub label: String,
    pub exec: String,
}

fn default_true() -> bool {
    true
}

impl Config {
    pub fn load() -> Result<Self> {
        let path = config_path()?;
        let contents = fs::read_to_string(&path)
            .with_context(|| format!("could not read config at {}", path.display()))?;
        toml::from_str(&contents)
            .with_context(|| format!("could not parse config at {}", path.display()))
    }
}

fn config_path() -> Result<PathBuf> {
    if let Some(path) = env::var_os("CHOIX_CONFIG") {
        return Ok(PathBuf::from(path));
    }

    let system = PathBuf::from("/etc/choix/config.toml");
    if system.is_file() {
        return Ok(system);
    }

    if let Some(config_dir) = dirs::config_dir() {
        let user = config_dir.join("choix/config.toml");
        if user.is_file() {
            return Ok(user);
        }
    }

    Err(anyhow!(
        "no config found (checked /etc/choix/config.toml and the user config directory)"
    ))
}
