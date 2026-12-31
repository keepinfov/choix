use std::{collections::HashMap, env, fs, path::PathBuf};

use anyhow::{anyhow, Context, Result};
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize)]
pub struct Config {
    pub profiles: HashMap<String, Profile>,
    /// Inline CSS applied to the chooser UI (dialogs and panel).
    #[serde(default)]
    pub css: Option<String>,
    /// Path to a CSS file applied after `css` (a leading ~ is expanded).
    #[serde(default)]
    pub css_file: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Profile {
    pub question: String,
    #[serde(default = "default_true")]
    pub remember: bool,
    #[serde(default)]
    pub layout: Layout,
    #[serde(default)]
    pub toggles: Vec<ToggleSpec>,
    /// Optional picture (e.g. a logo) shown above the question.
    #[serde(default)]
    pub image: Option<String>,
    /// Per-profile CSS, applied after the global css/css_file.
    #[serde(default)]
    pub css: Option<String>,
    #[serde(default)]
    pub css_file: Option<String>,
    pub options: Vec<OptionSpec>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case", deny_unknown_fields)]
pub enum Layout {
    Adaptive {
        #[serde(default = "default_max_columns")]
        max_columns: usize,
    },
    Rows {
        rows: Vec<usize>,
    },
}

#[derive(Clone, Debug, Deserialize)]
pub struct OptionSpec {
    pub label: String,
    pub exec: String,
    #[serde(default)]
    pub suggested: bool,
}

#[derive(Clone, Debug, Deserialize)]
pub struct ToggleSpec {
    pub label: String,
    pub env: String,
    #[serde(default)]
    pub default: bool,
}

/// Expand a leading `~/` to the user's home directory.
pub fn expand_path(path: &str) -> PathBuf {
    if let Some(rest) = path.strip_prefix("~/") {
        if let Some(home) = env::var_os("HOME") {
            return PathBuf::from(home).join(rest);
        }
    }
    PathBuf::from(path)
}

fn load_css(inline: &Option<String>, file: &Option<String>) -> String {
    let mut css = inline.clone().unwrap_or_default();
    if let Some(path) = file {
        let path = expand_path(path);
        match fs::read_to_string(&path) {
            Ok(contents) => {
                css.push('\n');
                css.push_str(&contents);
            }
            Err(error) => {
                eprintln!("choix: could not read css_file {}: {error}", path.display());
            }
        }
    }
    css
}

fn default_true() -> bool {
    true
}

fn default_max_columns() -> usize {
    2
}

impl Default for Layout {
    fn default() -> Self {
        Self::Adaptive {
            max_columns: default_max_columns(),
        }
    }
}

impl Layout {
    pub fn row_sizes(&self, option_count: usize) -> Vec<usize> {
        match self {
            Self::Adaptive { max_columns } => {
                let full_rows = option_count / max_columns;
                let remainder = option_count % max_columns;
                let mut rows = vec![*max_columns; full_rows];
                if remainder != 0 {
                    rows.push(remainder);
                }
                rows
            }
            Self::Rows { rows } => rows.clone(),
        }
    }

    fn validate(&self, profile_name: &str, option_count: usize) -> Result<()> {
        match self {
            Self::Adaptive { max_columns: 0 } => Err(anyhow!(
                "profile '{profile_name}' has an adaptive layout with max_columns = 0"
            )),
            Self::Adaptive { .. } => Ok(()),
            Self::Rows { rows } if rows.is_empty() => Err(anyhow!(
                "profile '{profile_name}' has a rows layout with no rows"
            )),
            Self::Rows { rows } if rows.contains(&0) => Err(anyhow!(
                "profile '{profile_name}' has a rows layout containing a zero-sized row"
            )),
            Self::Rows { rows } => {
                let configured = rows.iter().try_fold(0usize, |total, row| {
                    total.checked_add(*row).ok_or_else(|| {
                        anyhow!("profile '{profile_name}' has row sizes whose sum overflows")
                    })
                })?;
                if configured != option_count {
                    return Err(anyhow!(
                        "profile '{profile_name}' layout covers {configured} options, but the profile defines {option_count}"
                    ));
                }
                Ok(())
            }
        }
    }
}

impl Config {
    /// Global user CSS: inline `css` first, then the contents of `css_file`.
    pub fn custom_css(&self) -> String {
        load_css(&self.css, &self.css_file)
    }

    /// Global CSS followed by the profile's own css/css_file.
    pub fn custom_css_for(&self, profile: &Profile) -> String {
        let mut css = self.custom_css();
        let extra = load_css(&profile.css, &profile.css_file);
        if !extra.is_empty() {
            css.push('\n');
            css.push_str(&extra);
        }
        css
    }

    pub fn load() -> Result<Self> {
        let path = config_path()?;
        let contents = fs::read_to_string(&path)
            .with_context(|| format!("could not read config at {}", path.display()))?;
        let config: Self = toml::from_str(&contents)
            .with_context(|| format!("could not parse config at {}", path.display()))?;
        config
            .validate()
            .with_context(|| format!("invalid config at {}", path.display()))?;
        Ok(config)
    }

    fn validate(&self) -> Result<()> {
        for (name, profile) in &self.profiles {
            profile.layout.validate(name, profile.options.len())?;
            for toggle in &profile.toggles {
                if toggle.env.trim().is_empty() {
                    return Err(anyhow!(
                        "profile '{name}' has a toggle '{}' without an env assignment",
                        toggle.label
                    ));
                }
            }
        }
        Ok(())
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

#[cfg(test)]
mod tests {
    use super::{Config, Layout};

    fn parse_config(layout: &str, option_count: usize) -> anyhow::Result<Config> {
        let options = (0..option_count)
            .map(|index| {
                format!("[[profiles.test.options]]\nlabel = \"Option {index}\"\nexec = \"true\"\n")
            })
            .collect::<String>();
        let config = toml::from_str::<Config>(&format!(
            "[profiles.test]\nquestion = \"Choose\"\n{layout}\n{options}"
        ))?;
        config.validate()?;
        Ok(config)
    }

    #[test]
    fn defaults_to_two_adaptive_columns() {
        let config = parse_config("", 5).unwrap();
        assert_eq!(config.profiles["test"].layout.row_sizes(5), [2, 2, 1]);
    }

    #[test]
    fn parses_adaptive_layout() {
        let config = parse_config("layout = { mode = \"adaptive\", max_columns = 3 }", 5).unwrap();
        assert_eq!(config.profiles["test"].layout.row_sizes(5), [3, 2]);
    }

    #[test]
    fn parses_explicit_rows() {
        let config = parse_config("layout = { mode = \"rows\", rows = [2, 1] }", 3).unwrap();
        assert_eq!(config.profiles["test"].layout.row_sizes(3), [2, 1]);
    }

    #[test]
    fn rejects_zero_adaptive_columns() {
        let error =
            parse_config("layout = { mode = \"adaptive\", max_columns = 0 }", 3).unwrap_err();
        assert!(error.to_string().contains("max_columns = 0"));
    }

    #[test]
    fn rejects_empty_explicit_rows() {
        let error = parse_config("layout = { mode = \"rows\", rows = [] }", 3).unwrap_err();
        assert!(error.to_string().contains("no rows"));
    }

    #[test]
    fn rejects_zero_sized_explicit_row() {
        let error = parse_config("layout = { mode = \"rows\", rows = [2, 0, 1] }", 3).unwrap_err();
        assert!(error.to_string().contains("zero-sized row"));
    }

    #[test]
    fn rejects_rows_that_do_not_cover_every_option() {
        let error = parse_config("layout = { mode = \"rows\", rows = [2, 1] }", 4).unwrap_err();
        assert!(error
            .to_string()
            .contains("layout covers 3 options, but the profile defines 4"));
    }

    #[test]
    fn rejects_fields_from_the_other_layout_mode() {
        let error = parse_config(
            "layout = { mode = \"adaptive\", max_columns = 2, rows = [2, 1] }",
            3,
        )
        .unwrap_err();
        assert!(error.to_string().contains("unknown field"));
    }

    #[test]
    fn adaptive_layout_handles_no_options() {
        assert!(Layout::default().row_sizes(0).is_empty());
    }
}
