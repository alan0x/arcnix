use arcnix_core::desktop::server_apps::DesktopApp;
use glory::render::NodeId;

use crate::i18n::desktop as i18n;
use crate::server_desktop::Target;
use crate::software::user_apps_ui::Folder;
use crate::*;

fn matching_apps(s: &State, query: &str) -> Vec<DesktopApp> {
    let query = query.to_lowercase();
    let language = desktop_system_settings::language(s);
    server_desktop::launchable(s)
        .into_iter()
        .filter(|&app| {
            let label = server_desktop::target(app).label();
            let english = crate::i18n::translate_for(label, Language::English).to_lowercase();
            let localized = crate::i18n::translate_for(label, language).to_lowercase();
            query
                .split_whitespace()
                .all(|word| english.contains(word) || localized.contains(word))
        })
        .collect()
}

fn launch(ui: &Ui, app: DesktopApp) {
    if !ui.state.with(|s| {
        server_desktop::visible(s)
            && matches!(s.dialog, None | Some(Dialog::Launcher))
            && server_desktop::launchable(s).contains(&app)
    }) {
        return;
    }
    if ui.state.with(|s| s.dialog == Some(Dialog::Launcher)) {
        ui.close_dialog();
    }
    if ui.state.with(|s| s.dialog.is_none()) {
        match server_desktop::target(app) {
            Target::Page(page) => {
                ui.open_desktop_app(page);
                if page.is_files() {
                    files_tabs::leave_apps(ui);
                }
            }
            Target::UserApp(user) => ui.launch_user_app(user, Folder::Home),
        }
    }
}

fn search(ui: Ui, query: Cage<String>, field: Option<Cage<Option<NodeId>>>) -> impl Widget {
    let state = ui.state;
    let mut input = sapid::text_field()
        .unstyled()
        .name(i18n::bind("Search apps"))
        .placeholder(i18n::bind("Search apps"))
        .value(query)
        .on_value_change(move |value| query.revise(|current| *current = value))
        .on_commit(move |value| {
            if !value.trim().is_empty()
                && let Some(app) = state.with(|s| matching_apps(s, &value).first().copied())
            {
                launch(&ui, app);
            }
        });
    if let Some(field) = field {
        input = input.node_ref(field);
    }
    row()
        .class(if field.is_some() {
            "desktop-app-catalog-search"
        } else {
            "files-location-search"
        })
        .fill((icons::glyph(Icon::Search), input))
}

fn catalog_tile(ui: Ui, app: DesktopApp, in_files: bool) -> impl Widget {
    let state = ui.state;
    let target = server_desktop::target(app);
    let label = i18n::bind(target.label());
    let open = ui.clone();
    let tile = sapid::button()
        .class(format!("desktop-app-catalog-item {}", target.class()))
        .name(label.clone())
        .fill((
            text().class("desktop-app-icon").content(""),
            text().class("desktop-app-label").content(label.clone()),
        ))
        .on_press(move || launch(&open, app));
    if in_files || matches!(target, Target::UserApp(_)) {
        return fragment(tile);
    }
    let dock = arcnix_core::desktop::desktop_customization::DockItem::App(app);
    let pin = ui.clone();
    let desktop = ui.clone();
    fragment(
        sapid::context_menu(format!("launcher-{}", target.class()))
            .name(label.clone())
            .target_name(label)
            .target(tile)
            .item(
                sapid::menu_item("pin")
                    .label(i18n::bind(state.map(move |s| {
                        if desktop_customization_ui::dock_pinned(s, dock) {
                            "Unpin from Dock"
                        } else {
                            "Pin to Dock"
                        }
                        .to_owned()
                    })))
                    .enabled(state.map(server_apps_ui::preferences_ready))
                    .on_activate(move || desktop_customization_ui::toggle_dock_pin(&pin, dock)),
            )
            .item(
                sapid::menu_item("desktop")
                    .label(i18n::bind(state.map(move |s| {
                        if desktop_customization_ui::shortcut_visible(s, app) {
                            "Hide from desktop"
                        } else {
                            "Show on desktop"
                        }
                        .to_owned()
                    })))
                    .enabled(state.map(server_apps_ui::preferences_ready))
                    .on_activate(move || {
                        let show =
                            !state.with(|s| desktop_customization_ui::shortcut_visible(s, app));
                        desktop_customization_ui::set_shortcut_visible(&desktop, app, show);
                    }),
            ),
    )
}

fn catalog(ui: Ui, query: Cage<String>, in_files: bool) -> impl Widget {
    widget(move |scope| {
        let state = ui.state;
        let matches = scope.bond(move || state.with(|s| matching_apps(s, &query.get())));
        col()
            .class("desktop-app-catalog-scroll")
            .fill((
                col().class("desktop-app-catalog-grid").fill(
                    each(matches)
                        .key(|app| server_desktop::target(*app).class())
                        .children({
                            let ui = ui.clone();
                            move |item| catalog_tile(ui.clone(), item.value.get(), in_files)
                        }),
                ),
                when(scope.bond(move || matches.with(Vec::is_empty)), move || {
                    when(in_files, || {
                        files_ui::empty_state(Icon::Search, "No matching apps", "files-apps-empty")
                    })
                    .otherwise(|| {
                        text()
                            .class("desktop-app-catalog-empty")
                            .content(i18n::bind("No matching apps"))
                    })
                }),
            ))
            .show_in(scope)
    })
}

pub(crate) fn files(ui: Ui, window: u32) -> impl Widget {
    widget(move |scope| {
        let query = scope.cage(String::new());
        let open = ui.clone();
        let back = ui.clone();
        col()
            .class("desktop-app-catalog files-apps-catalog")
            .fill((
                row()
                    .class("files-window-tools files-location-toolbar files-apps-toolbar")
                    .fill((
                        i18n::icon_action("Back to folder", Icon::ChevronRight)
                            .class("icon-button files-history-back")
                            .on_press(move || {
                                if files_ui::activate_window(&back, window) {
                                    files_tabs::leave_apps(&back);
                                }
                            }),
                        search(ui.clone(), query, None),
                        when(ui.state.map(|s| s.local_desktop.is_none()), move || {
                            let open = open.clone();
                            i18n::text_action("App Center", Icon::AppCenter)
                                .on_press(move || launch(&open, DesktopApp::AppCenter))
                        }),
                    )),
                catalog(ui.clone(), query, true),
            ))
            .show_in(scope)
    })
}

fn launcher_locations(ui: Ui, query: Cage<String>) -> impl Widget {
    let state = ui.state;
    when(query.map(|q| q.trim().is_empty()), move || {
        let ui = ui.clone();
        when(
            state.map(|s| {
                s.sftp_available
                    && desktop_customization_ui::appearance(s)
                        .dock
                        .launcher_locations
            }),
            move || {
                let open = ui.clone();
                row()
                    .class("launcher-locations")
                    .fill(files_ui::location_links(
                        state,
                        |_| "",
                        false,
                        move |path| {
                            if open.state.with(|s| {
                                s.dialog == Some(Dialog::Launcher) && s.file_pending.is_none()
                            }) {
                                open.close_dialog();
                                files_tabs::new_window(
                                    &open,
                                    files_tabs::WindowStart::Directory(path),
                                );
                            }
                        },
                    ))
            },
        )
    })
}

fn launcher_power(ui: Ui) -> impl Widget {
    when(
        ui.state.map(|s| {
            desktop_customization_ui::appearance(s).dock.launcher_power
                && desktop_power::supported(s)
        }),
        move || desktop_power::menu(ui.clone(), desktop_power::MenuLocation::Launcher),
    )
}

pub(crate) fn dialog(ui: Ui) -> impl Widget {
    when(
        ui.state.map(|s| s.dialog == Some(Dialog::Launcher)),
        move || {
            let ui = ui.clone();
            widget(move |scope| {
                let query = scope.cage(String::new());
                let field = scope.cage(None);
                let mounted = scope.mount_with(|| {
                    modal_with_header(
                        ui.clone(),
                        "Launcher",
                        search(ui.clone(), query, Some(field)),
                        col().class("desktop-app-catalog").fill((
                            catalog(ui.clone(), query, false),
                            launcher_locations(ui.clone(), query),
                        )),
                        launcher_power(ui.clone()),
                    )
                })?;
                scope.retain(mounted)?;
                if let Some(id) = field.get() {
                    scope.action(glory::render::Action::Focus(id))?;
                }
                Ok(())
            })
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::automation::copilot_panel::tests::Bench;
    use crate::software::user_apps_ui::tests::found;

    /// Octoscode is in the list and its search only for an account that has it, after Arcnix's own
    /// applications. It opens the review, and no window.
    #[test]
    fn octoscode_is_listed_where_it_can_be_opened() {
        let bench = Bench::showing(|ui| {
            let query = ui.scope.cage(String::new());
            catalog(ui, query, false)
        });
        let state = bench.ui.state;
        let listed = |bench: &Bench| {
            let listed = state.with(|s| matching_apps(s, "octos") == [DesktopApp::Octoscode]);
            assert_eq!(bench.offers("Octoscode"), listed);
            listed
        };
        state.revise(|s| {
            s.workbench.active = server_desktop::Tab::Desktop;
            s.dialog = Some(Dialog::Launcher);
        });
        assert!(!listed(&bench), "not looked for yet");
        for (octoscode, octos) in [(false, false), (false, true), (true, false)] {
            state.revise(|s| {
                let found = found(octoscode, octos);
                s.octoscode_discovery.answer_for_test(found);
            });
            assert!(!listed(&bench));
        }
        state.revise(|s| s.octoscode_discovery.answer_for_test(found(true, true)));
        assert_eq!(listed(&bench), octoscode_ui::AVAILABLE);
        state.with(|s| {
            assert_eq!(matching_apps(s, "code")[0], DesktopApp::Code, "as before");
        });

        launch(&bench.ui, DesktopApp::Octoscode);
        state.with(|s| {
            let dialog = if octoscode_ui::AVAILABLE {
                Some(Dialog::Octoscode)
            } else {
                Some(Dialog::Launcher)
            };
            assert!(s.dialog == dialog);
            assert!(s.workbench.apps.is_empty() && s.workbench.windows.is_empty());
            assert_eq!(s.terminal.session_count(), 0);
        });
        // On this computer's own desktop there is none.
        state.revise(|s| s.local_desktop = Some(local_desktop::Target::Native));
        assert!(!listed(&bench));
    }
}
