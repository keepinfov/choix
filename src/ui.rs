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
    layout: &Layout,
    custom_css: &str,
    image: Option<&std::path::Path>,
) -> Option<Decision> {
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
    let row_sizes = layout.row_sizes(options.len());
    let custom_css = custom_css.to_owned();
    let image = image.map(|p| p.to_path_buf());

    application.connect_activate({
        let decision = Rc::clone(&decision);
        let hold = Rc::clone(&hold);
        move |application| {
            install_css(&custom_css);

            let content = gtk::Box::builder()
                .orientation(gtk::Orientation::Vertical)
                .spacing(18)
                .build();
            content.add_css_class("choix-content");

            if let Some(path) = &image {
                let picture = gtk::Picture::for_filename(path);
                picture.set_halign(gtk::Align::Center);
                picture.add_css_class("choix-image");
                content.append(&picture);
            }

            let heading = gtk::Label::builder()
                .label(&question)
                .wrap(true)
                .justify(gtk::Justification::Center)
                .max_width_chars(30)
                .build();
            heading.add_css_class("title-2");
            content.append(&heading);

            // Option buttons in config order, top to bottom (per layout).
            let option_rows = gtk::Box::builder()
                .orientation(gtk::Orientation::Vertical)
                .spacing(12)
                .build();

            let mut buttons: Vec<(usize, gtk::Button)> = Vec::new();
            let mut option_index = 0;
            for row_size in &row_sizes {
                let row = gtk::Box::builder()
                    .orientation(gtk::Orientation::Horizontal)
                    .spacing(12)
                    .homogeneous(true)
                    .build();

                for _ in 0..*row_size {
                    let button = gtk::Button::with_label(&options[option_index].label);
                    button.set_hexpand(true);
                    button.add_css_class("pill");
                    if options[option_index].suggested {
                        button.add_css_class("suggested-action");
                    }
                    row.append(&button);
                    buttons.push((option_index, button));
                    option_index += 1;
                }
                option_rows.append(&row);
            }
            content.append(&option_rows);

            // Checkboxes (toggles + optional "remember") below the actions.
            let mut toggle_checks: Vec<(ToggleSpec, gtk::CheckButton)> = Vec::new();
            let remember = if !toggles.is_empty() || can_remember {
                let extra = gtk::Box::builder()
                    .orientation(gtk::Orientation::Vertical)
                    .spacing(6)
                    .build();
                for toggle in &toggles {
                    let check = gtk::CheckButton::with_label(&toggle.label);
                    check.set_active(toggle.default);
                    check.set_halign(gtk::Align::Center);
                    extra.append(&check);
                    toggle_checks.push((toggle.clone(), check));
                }
                let remember = if can_remember {
                    let check = gtk::CheckButton::with_label("Remember this choice");
                    check.set_active(true);
                    check.set_halign(gtk::Align::Center);
                    extra.append(&check);
                    Some(check)
                } else {
                    None
                };
                content.append(&extra);
                remember
            } else {
                None
            };

            let dialog = adw::Dialog::builder()
                .title("choix")
                .content_width(372)
                .child(&content)
                .build();

            let default_button = buttons
                .iter()
                .find(|(index, _)| options[*index].suggested)
                .or_else(|| buttons.first())
                .map(|(_, button)| button.clone());
            if let Some(button) = &default_button {
                // Initial keyboard focus / Return key go to the suggested option.
                dialog.set_focus(Some(button));
                dialog.set_default_widget(Some(button));
            }

            for (index, button) in buttons {
                button.connect_clicked({
                    let dialog = dialog.clone();
                    let decision = Rc::clone(&decision);
                    let remember = remember.clone();
                    let toggle_checks = toggle_checks.clone();
                    move |_| {
                        *decision.borrow_mut() = Some(Decision {
                            option_index: index,
                            remember: remember.as_ref().is_some_and(gtk::CheckButton::is_active),
                            toggles: toggle_checks
                                .iter()
                                .map(|(_, check)| check.is_active())
                                .collect(),
                        });
                        dialog.close();
                    }
                });
            }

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
    let Some(display) = gtk::gdk::Display::default() else {
        return;
    };
    let provider = gtk::CssProvider::new();
    let mut css = String::from(
        ".choix-content { padding: 18px 24px 24px 24px; }
.choix-image { min-height: 48px; }
",
    );
    if !custom_css.trim().is_empty() {
        css.push('\n');
        css.push_str(custom_css);
    }
    provider.load_from_data(&css);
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
