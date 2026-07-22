use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use adw::prelude::*;
use anyhow::Result;

use crate::{config::Config, config::OptionSpec, state::State};

const APPLICATION_ID: &str = "dev.keepinfov.choix";

#[derive(Clone, Copy, Debug)]
pub struct Decision {
    pub option_index: usize,
    pub remember: bool,
}

pub fn ask(question: &str, options: &[OptionSpec], can_remember: bool) -> Option<Decision> {
    let application = adw::Application::builder()
        .application_id(APPLICATION_ID)
        .build();
    let decision = Rc::new(RefCell::new(None));
    let question = question.to_owned();
    let labels = options
        .iter()
        .map(|option| option.label.clone())
        .collect::<Vec<_>>();

    application.connect_activate({
        let decision = Rc::clone(&decision);
        move |application| {
            let window = adw::ApplicationWindow::builder()
                .application(application)
                .default_width(1)
                .default_height(1)
                .build();
            let dialog = adw::MessageDialog::builder()
                .transient_for(&window)
                .modal(true)
                .heading(&question)
                .build();
            let remember = gtk::CheckButton::with_label("Remember this choice");
            remember.set_active(can_remember);
            remember.set_visible(can_remember);
            dialog.set_extra_child(Some(&remember));

            for (index, label) in labels.iter().enumerate() {
                dialog.add_response(&response_id(index), label);
            }
            if let Some(index) = labels.len().checked_sub(1) {
                dialog.set_default_response(Some(&response_id(index)));
            }

            dialog.connect_response(None, {
                let application = application.clone();
                let decision = Rc::clone(&decision);
                move |dialog, response| {
                    if let Some(index) = parse_response_id(response) {
                        *decision.borrow_mut() = Some(Decision {
                            option_index: index,
                            remember: can_remember && remember.is_active(),
                        });
                    }
                    dialog.close();
                    application.quit();
                }
            });

            window.present();
            dialog.present();
        }
    });

    application.run_with_args::<&str>(&[]);
    let result = *decision.borrow();
    result
}

pub fn panel(config: &Config, state: State) -> Result<()> {
    let application = adw::Application::builder()
        .application_id(APPLICATION_ID)
        .build();
    let config = config.clone();
    let state = Rc::new(RefCell::new(state));

    application.connect_activate(move |application| {
        let window = adw::ApplicationWindow::builder()
            .application(application)
            .title("choix")
            .default_width(520)
            .default_height(600)
            .build();
        let toolbar = adw::ToolbarView::new();
        let header = adw::HeaderBar::new();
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

fn response_id(index: usize) -> String {
    format!("option-{index}")
}

fn parse_response_id(response: &str) -> Option<usize> {
    response.strip_prefix("option-")?.parse().ok()
}
