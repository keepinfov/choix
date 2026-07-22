use std::{collections::HashMap, fs, io::ErrorKind, path::PathBuf};

use anyhow::{anyhow, Context, Result};

pub type Choices = HashMap<String, HashMap<String, String>>;

#[derive(Clone, Debug, Default)]
pub struct State {
    choices: Choices,
}

impl State {
    pub fn load() -> Result<Self> {
        let path = state_path()?;
        let contents = match fs::read_to_string(&path) {
            Ok(contents) => contents,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Self::default()),
            Err(error) => {
                return Err(error)
                    .with_context(|| format!("could not read state at {}", path.display()))
            }
        };

        let choices = toml::from_str(&contents)
            .with_context(|| format!("could not parse state at {}", path.display()))?;
        Ok(Self { choices })
    }

    pub fn choice(&self, profile: &str, key: &str) -> Option<&str> {
        self.choices
            .get(profile)
            .and_then(|choices| choices.get(key))
            .map(String::as_str)
    }

    pub fn choices_for(&self, profile: &str) -> Option<&HashMap<String, String>> {
        self.choices.get(profile)
    }

    pub fn remember(&mut self, profile: &str, key: &str, label: &str) {
        self.choices
            .entry(profile.to_owned())
            .or_default()
            .insert(key.to_owned(), label.to_owned());
    }

    pub fn forget(&mut self, profile: &str, key: &str) {
        let remove_profile = if let Some(choices) = self.choices.get_mut(profile) {
            choices.remove(key);
            choices.is_empty()
        } else {
            false
        };

        if remove_profile {
            self.choices.remove(profile);
        }
    }

    pub fn save(&self) -> Result<()> {
        let path = state_path()?;
        let parent = path
            .parent()
            .ok_or_else(|| anyhow!("state path has no parent directory"))?;
        fs::create_dir_all(parent)
            .with_context(|| format!("could not create state directory {}", parent.display()))?;
        let contents =
            toml::to_string_pretty(&self.choices).context("could not serialize state")?;
        fs::write(&path, contents)
            .with_context(|| format!("could not write state at {}", path.display()))
    }
}

fn state_path() -> Result<PathBuf> {
    dirs::config_dir()
        .map(|directory| directory.join("choix/state.toml"))
        .ok_or_else(|| anyhow!("could not determine the user config directory"))
}
