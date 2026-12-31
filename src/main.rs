mod config;
mod state;
mod ui;

use std::{
    ffi::OsString,
    os::unix::process::CommandExt,
    process::{self, Command},
};

use anyhow::{Context, Result};
use clap::{Args, Parser, Subcommand};

use crate::{
    config::{expand_path, Config, OptionSpec, Profile, ToggleSpec},
    state::State,
};

#[derive(Debug, Parser)]
#[command(version, about)]
struct Cli {
    #[command(subcommand)]
    command: Option<CliCommand>,
}

#[derive(Debug, Subcommand)]
enum CliCommand {
    /// Ask a question, reusing and optionally remembering a prior answer.
    Ask(AskArgs),
    /// Show and reset remembered choices.
    Panel,
    /// Ask a one-shot question without reading or writing remembered choices.
    Menu(MenuArgs),
}

#[derive(Debug, Args)]
struct AskArgs {
    #[arg(long)]
    profile: String,
    #[arg(long)]
    key: String,
    #[arg(long)]
    app: Option<String>,
    #[arg(required = true, num_args = 1.., trailing_var_arg = true, allow_hyphen_values = true)]
    command: Vec<OsString>,
}

#[derive(Debug, Args)]
struct MenuArgs {
    #[arg(long)]
    profile: String,
    #[arg(long)]
    app: Option<String>,
    #[arg(long)]
    key: Option<String>,
    #[arg(required = true, num_args = 1.., trailing_var_arg = true, allow_hyphen_values = true)]
    command: Vec<OsString>,
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    match cli.command.unwrap_or(CliCommand::Panel) {
        CliCommand::Ask(args) => run_ask(args),
        CliCommand::Panel => run_panel(),
        CliCommand::Menu(args) => run_menu(args),
    }
}

fn run_ask(args: AskArgs) -> Result<()> {
    let config = load_config_or_exit();
    let profile = profile_or_exit(&config, &args.profile);
    let app = args.app.as_deref().unwrap_or(&args.key);
    let mut state = State::load().context("could not load remembered choices")?;

    if profile.remember {
        if let Some(option) = remembered_option(&state, &args.profile, &args.key, &profile) {
            let active = profile
                .toggles
                .iter()
                .map(|toggle| toggle.default)
                .collect::<Vec<_>>();
            let prefix = toggles_prefix(&profile.toggles, &active);
            return exec_option(option, &args.command, app, &args.key, &prefix);
        }
    }

    let question = substitute(&profile.question, "%CMD%", app, &args.key);
    let custom_css = config.custom_css_for(&profile);
    let image = profile.image.as_deref().map(expand_path);
    let Some(decision) = ui::ask(
        &question,
        &profile.options,
        &profile.toggles,
        profile.remember,
        &profile.layout,
        &custom_css,
        image.as_deref(),
    ) else {
        process::exit(130);
    };

    let option = profile.options[decision.option_index].clone();
    if profile.remember && decision.remember {
        state.remember(&args.profile, &args.key, &option.label);
        state.save().context("could not save remembered choice")?;
    }

    let prefix = toggles_prefix(&profile.toggles, &decision.toggles);
    exec_option(&option, &args.command, app, &args.key, &prefix)
}

fn run_menu(args: MenuArgs) -> Result<()> {
    let config = load_config_or_exit();
    let profile = profile_or_exit(&config, &args.profile);
    let key = args.key.as_deref().unwrap_or("");
    let app = args.app.as_deref().unwrap_or(key);
    let question = substitute(&profile.question, "%CMD%", app, key);
    let custom_css = config.custom_css_for(&profile);
    let image = profile.image.as_deref().map(expand_path);

    let Some(decision) = ui::ask(
        &question,
        &profile.options,
        &profile.toggles,
        false,
        &profile.layout,
        &custom_css,
        image.as_deref(),
    ) else {
        process::exit(130);
    };

    let prefix = toggles_prefix(&profile.toggles, &decision.toggles);
    exec_option(
        &profile.options[decision.option_index],
        &args.command,
        app,
        key,
        &prefix,
    )
}

fn run_panel() -> Result<()> {
    let config = load_config_or_exit();
    let state = State::load().context("could not load remembered choices")?;
    ui::panel(&config, state)
}

fn load_config_or_exit() -> Config {
    match Config::load() {
        Ok(config) => config,
        Err(error) => exit_with_error(error, 2),
    }
}

fn profile_or_exit(config: &Config, name: &str) -> Profile {
    match config.profiles.get(name) {
        Some(profile) => profile.clone(),
        None => exit_with_error(anyhow::anyhow!("profile '{name}' was not found"), 2),
    }
}

fn exit_with_error(error: anyhow::Error, code: i32) -> ! {
    eprintln!("choix: {error:#}");
    process::exit(code);
}

fn remembered_option<'a>(
    state: &State,
    profile_name: &str,
    key: &str,
    profile: &'a Profile,
) -> Option<&'a OptionSpec> {
    let label = state.choice(profile_name, key)?;
    profile.options.iter().find(|option| option.label == label)
}

fn toggles_prefix(toggles: &[ToggleSpec], active: &[bool]) -> String {
    let mut prefix = String::new();
    for (toggle, is_active) in toggles.iter().zip(active.iter()) {
        if *is_active {
            prefix.push_str(&toggle.env);
            prefix.push(' ');
        }
    }
    prefix
}

fn exec_option(
    option: &OptionSpec,
    command: &[OsString],
    app: &str,
    key: &str,
    env_prefix: &str,
) -> Result<()> {
    let command = command
        .iter()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect::<Vec<_>>();
    let command = shell_words::join(command);
    let script = format!("{env_prefix}{}", substitute(&option.exec, &command, app, key));
    let error = Command::new("sh").arg("-c").arg(script).exec();
    Err(error).context("could not execute selected command")
}

fn substitute(template: &str, command: &str, app: &str, key: &str) -> String {
    template
        .replace("%APP%", app)
        .replace("%KEY%", key)
        .replace("%CMD%", command)
}

#[cfg(test)]
mod tests {
    use super::substitute;

    #[test]
    fn substitutes_all_placeholders() {
        assert_eq!(
            substitute("%APP%:%KEY%:%CMD%:%APP%", "echo hi", "Browser", "web"),
            "Browser:web:echo hi:Browser"
        );
    }
}
