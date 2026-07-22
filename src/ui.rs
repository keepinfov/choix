use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use adw::prelude::*;
use anyhow::Result;

use crate::{
    config::{Config, Layout, OptionSpec},
    state::State,
};

const APPLICATION_ID: &str = "dev.keepinfov.choix";

#[derive(Clone, Copy, Debug)]
pub struct Decision {
    pub option_index: usize,
    pub remember: bool,
}

pub fn ask(
    question: &str,
    options: &[OptionSpec],
    can_remember: bool,
    layout: &Layout,
) -> Option<Decision> {
    let application = adw::Application::builder()
        .application_id(APPLICATION_ID)
        .build();
    let decision = Rc::new(RefCell::new(None));
    let question = question.to_owned();
    let labels = options
        .iter()
        .map(|option| option.label.clone())
        .collect::<Vec<_>>();
    let row_sizes = layout.row_sizes(labels.len());

    application.connect_activate({
        let decision = Rc::clone(&decision);
        move |application| {
            gtk::Window::set_default_icon_name(APPLICATION_ID);
            let window = adw::ApplicationWindow::builder()
                .application(application)
                .title("choix")
                .resizable(false)
                .build();

            let toolbar = adw::ToolbarView::new();
            toolbar.add_top_bar(&adw::HeaderBar::new());

            let content = gtk::Box::builder()
                .orientation(gtk::Orientation::Vertical)
                .spacing(18)
                .margin_top(6)
                .margin_bottom(24)
                .margin_start(24)
                .margin_end(24)
                .build();

            let heading = gtk::Label::builder()
                .label(&question)
                .wrap(true)
                .justify(gtk::Justification::Center)
                .build();
            heading.add_css_class("title-2");
            content.append(&heading);

            // Built before the option buttons so their handlers can read it.
            let remember = if can_remember {
                let button = gtk::CheckButton::with_label("Remember this choice");
                button.set_active(true);
                button.set_halign(gtk::Align::Center);
                Some(button)
            } else {
                None
            };

            let option_rows = gtk::Box::builder()
                .orientation(gtk::Orientation::Vertical)
                .spacing(12)
                .build();

            let mut option_index = 0;
            for row_size in &row_sizes {
                let row = gtk::Box::builder()
                    .orientation(gtk::Orientation::Horizontal)
                    .spacing(12)
                    .homogeneous(true)
                    .build();

                for _ in 0..*row_size {
                    let index = option_index;
                    let button = gtk::Button::with_label(&labels[index]);
                    button.set_hexpand(true);
                    button.add_css_class("pill");

                    button.connect_clicked({
                        let application = application.clone();
                        let decision = Rc::clone(&decision);
                        let remember = remember.clone();
                        move |_| {
                            *decision.borrow_mut() = Some(Decision {
                                option_index: index,
                                remember: remember
                                    .as_ref()
                                    .is_some_and(gtk::CheckButton::is_active),
                            });
                            application.quit();
                        }
                    });

                    row.append(&button);
                    option_index += 1;
                }
                option_rows.append(&row);
            }
            content.append(&option_rows);

            if let Some(remember) = &remember {
                content.append(remember);
            }

            toolbar.set_content(Some(&content));
            window.set_content(Some(&toolbar));
            window.present();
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
        gtk::Window::set_default_icon_name(APPLICATION_ID);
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
