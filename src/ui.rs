use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use adw::prelude::*;
use anyhow::Result;

use crate::{
    config::{Config, Layout, OptionSpec, ToggleSpec},
    state::State,
};

const APPLICATION_ID: &str = "dev.keepinfov.choix";

#[derive(Clone, Debug)]
pub struct Decision {
    pub option_index: usize,
    pub remember: bool,
    pub toggles: Vec<bool>,
}

pub fn ask(
    question: &str,
    options: &[OptionSpec],
    toggles: &[ToggleSpec],
    can_remember: bool,
    _layout: &Layout,
    custom_css: &str,
) -> Option<Decision> {
    // GNOME HIG / libadwaita: a question with a few responses is an alert
    // dialog (AdwAlertDialog). It handles heading typography, max width,
    // response ordering (horizontal, compact vertical when they don't fit),
    // Enter = default response, Esc = close response.
    let application = adw::Application::builder()
        .application_id(APPLICATION_ID)
        .build();
    let decision: Rc<RefCell<Option<Decision>>> = Rc::new(RefCell::new(None));
    // `Application::hold()` returns a guard that releases on drop; keep it
    // alive for the whole run, otherwise the app quits as soon as activate()
    // returns (standalone dialog windows are not GtkApplication windows).
    let hold: Rc<RefCell<Option<gtk::gio::ApplicationHoldGuard>>> = Rc::new(RefCell::new(None));
    let question = question.to_owned();
    let options = options.to_vec();
    let toggles = toggles.to_vec();
    let custom_css = custom_css.to_owned();

    application.connect_activate({
        let decision = Rc::clone(&decision);
        let hold = Rc::clone(&hold);
        move |application| {
            install_css(&custom_css);

            let dialog = adw::AlertDialog::builder().heading(&question).build();

            // Extra child: profile toggles + optional "remember" checkbox.
            let mut toggle_checks: Vec<(ToggleSpec, gtk::CheckButton)> = Vec::new();
            let remember = if !toggles.is_empty() || can_remember {
                let extra = gtk::Box::builder()
                    .orientation(gtk::Orientation::Vertical)
                    .spacing(6)
                    .build();
                for toggle in &toggles {
                    let check = gtk::CheckButton::with_label(&toggle.label);
                    check.set_active(toggle.default);
                    extra.append(&check);
                    toggle_checks.push((toggle.clone(), check));
                }
                let remember = if can_remember {
                    let check = gtk::CheckButton::with_label("Remember this choice");
                    check.set_active(true);
                    extra.append(&check);
                    Some(check)
                } else {
                    None
                };
                dialog.set_extra_child(Some(&extra));
                remember
            } else {
                None
            };

            for (index, option) in options.iter().enumerate() {
                let id = index.to_string();
                dialog.add_response(&id, &option.label);
                if option.suggested {
                    dialog.set_response_appearance(&id, adw::ResponseAppearance::Suggested);
                }
            }
            // Initial focus / Enter go to the suggested option, else the first.
            let default_index = options.iter().position(|o| o.suggested).unwrap_or(0);
            dialog.set_default_response(Some(&default_index.to_string()));
            dialog.set_close_response("close");

            dialog.connect_response(None, {
                let decision = Rc::clone(&decision);
                let toggle_checks = toggle_checks.clone();
                let remember = remember.clone();
                let option_count = options.len();
                move |_dialog: &adw::AlertDialog, response: &str| {
                    if let Ok(index) = response.parse::<usize>() {
                        if index < option_count {
                            *decision.borrow_mut() = Some(Decision {
                                option_index: index,
                                remember: remember
                                    .as_ref()
                                    .is_some_and(gtk::CheckButton::is_active),
                                toggles: toggle_checks
                                    .iter()
                                    .map(|(_, check)| check.is_active())
                                    .collect(),
                            });
                        }
                    }
                }
            });
            dialog.connect_closed({
                let application = application.clone();
                move |_| application.quit()
            });

            *hold.borrow_mut() = Some(application.hold());
            dialog.present(None::<&gtk::Widget>);
        }
    });

    application.run_with_args::<&str>(&[]);
    let result = decision.borrow().clone();
    result
}

fn install_css(custom_css: &str) {
    if custom_css.trim().is_empty() {
        return;
    }
    let Some(display) = gtk::gdk::Display::default() else {
        return;
    };
    let provider = gtk::CssProvider::new();
    provider.load_from_data(custom_css);
    gtk::style_context_add_provider_for_display(
        &display,
        &provider,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
}

pub fn panel(config: &Config, state: State) -> Result<()> {
    let application = adw::Application::builder()
        .application_id(APPLICATION_ID)
        .build();
    let custom_css = config.custom_css();
    let config = config.clone();
    let state = Rc::new(RefCell::new(state));

    application.connect_activate(move |application| {
        gtk::Window::set_default_icon_name(APPLICATION_ID);
        install_css(&custom_css);
        let window = adw::ApplicationWindow::builder()
            .application(application)
            .title("choix")
            .default_width(520)
            .default_height(600)
            .build();
        let toolbar = adw::ToolbarView::new();
        let header = adw::HeaderBar::new();
        header.add_css_class("flat");
        let page = adw::PreferencesPage::new();

        toolbar.add_top_bar(&header);
        toolbar.set_content(Some(&page));
        window.set_content(Some(&toolbar));

        let mut profile_names = config.profiles.keys().cloned().collect::<Vec<_>>();
        profile_names.sort();

        for profile_name in profile_names {
            let group = adw::PreferencesGroup::builder()
                .title(&profile_name)
                .build();
            let mut entries = state
                .borrow()
                .choices_for(&profile_name)
                .map(|choices| {
                    choices
                        .iter()
                        .map(|(key, label)| (key.clone(), label.clone()))
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            entries.sort_by(|left, right| left.0.cmp(&right.0));
            let remaining = Rc::new(Cell::new(entries.len()));

            if entries.is_empty() {
                add_placeholder(&group);
            } else {
                for (key, label) in entries {
                    let row = adw::ActionRow::builder()
                        .title(&key)
                        .subtitle(&label)
                        .build();
                    let reset = gtk::Button::with_label("Reset");
                    reset.set_valign(gtk::Align::Center);
                    row.add_suffix(&reset);
                    group.add(&row);

                    reset.connect_clicked({
                        let group = group.clone();
                        let profile_name = profile_name.clone();
                        let key = key.clone();
                        let remaining = Rc::clone(&remaining);
                        let row = row.clone();
                        let state = Rc::clone(&state);
                        move |button| {
                            state.borrow_mut().forget(&profile_name, &key);
                            if let Err(error) = state.borrow().save() {
                                button
                                    .set_tooltip_text(Some(&format!("Could not save: {error:#}")));
                                return;
                            }

                            group.remove(&row);
                            remaining.set(remaining.get() - 1);
                            if remaining.get() == 0 {
                                add_placeholder(&group);
                            }
                        }
                    });
                }
            }

            page.add(&group);
        }

        window.present();
    });

    application.run_with_args::<&str>(&[]);
    Ok(())
}

fn add_placeholder(group: &adw::PreferencesGroup) {
    let row = adw::ActionRow::builder()
        .title("No remembered choices")
        .build();
    row.set_sensitive(false);
    group.add(&row);
}
