//! A bounded command surface for windows that opt in through App::RESPONSIVE.

use super::{App, COMPACT_WIDTH, ShellAct, Window};
use crate::commands::Item;
use crate::doc::Document;
use crate::i18n::{tr, trf};
use crate::{icons, keys, layout, style};
use eframe::egui;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Sheet {
    Menu,
    Tabs,
    More,
    Messages,
    History,
}

pub(super) fn tools_width<T>(ui: &egui::Ui, items: &[Item<T>], icons: bool) -> f32 {
    let gap = if icons {
        2.0
    } else {
        ui.spacing().item_spacing.x
    };
    items
        .iter()
        .map(|item| match item {
            Item::Separator => 16.0 + gap * 2.0,
            Item::Command(c) => style::tool_width(ui, c.label, icons, false).ceil() + gap,
            Item::Menu(m) => style::tool_width(ui, m.label, icons, true).ceil() + gap,
        })
        .sum()
}

fn icon(ui: &mut egui::Ui, glyph: &str, label: &str) -> bool {
    let side = layout::target(ui);
    let response = ui.add_sized(
        [side, side],
        egui::Button::new(glyph).frame(false).truncate(),
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
    response.on_hover_text(label).clicked()
}

impl<A: App> Window<A> {
    pub(super) fn narrow(&mut self, ui: &egui::Ui, items: &[Item<A::Act>]) -> bool {
        if !A::RESPONSIVE {
            return false;
        }
        let width = ui.available_width();
        let compact = width < COMPACT_WIDTH;
        let nav = self.shell.has_nav();
        let search = if !self.shell.has_search() || (nav && !compact) {
            0.0
        } else if self.shell.active_search().is_some_and(|s| s.open) {
            style::at_least(ui, 260.0)
        } else {
            style::at_least(ui, 40.0)
        };
        let path = if nav && compact {
            style::at_least(ui, 240.0)
        } else {
            0.0
        };
        self.sheet.is_some()
            || ui.input(|i| i.has_touch_screen())
            || width < style::at_least(ui, 780.0)
            || ui.available_height() < style::at_least(ui, 440.0)
            || tools_width(ui, items, compact) + search + path + 32.0 > width
    }

    pub(super) fn compact_header(&mut self, ui: &mut egui::Ui, acts: &mut Vec<A::Act>) {
        let hint = self.shell.search_hint_now();
        let searching = self.shell.active_search().is_some_and(|s| s.open);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            ui.spacing_mut().interact_size.y = layout::TOUCH;
            if icon(ui, icons::MENU, tr("Menu")) {
                self.sheet = Some(Sheet::Menu);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if icon(ui, icons::ELLIPSIS, tr("More")) {
                    self.sheet = Some(Sheet::More);
                }
                if searching {
                    if !self.shell.search_history.is_empty()
                        && icon(ui, icons::UNFOLDED, tr("Recent searches"))
                    {
                        self.sheet = Some(Sheet::History);
                    }
                    if icon(ui, icons::CLOSE, tr("Clear and close (Esc)")) {
                        if let Some(search) = self.shell.active_search() {
                            search.open = false;
                            if !search.text.trim().is_empty() {
                                acts.push(ShellAct::SearchCleared.into());
                            }
                            search.text.clear();
                        }
                    } else {
                        let width = ui.available_width().max(1.0);
                        self.shell.edit_search(ui, acts, hint, width, true);
                    }
                    return;
                }
                if !hint.is_empty()
                    && icon(ui, icons::FIND, tr(hint))
                    && let Some(s) = self.shell.active_search()
                {
                    s.focus = true;
                    s.open = true;
                }
                let title = self.shell.active_doc().map_or_else(
                    || tr("All tabs").to_owned(),
                    |d| {
                        if d.dirty() {
                            format!("* {}", d.title())
                        } else {
                            d.title()
                        }
                    },
                );
                let tab = ui.add_sized(
                    [ui.available_width(), layout::target(ui)],
                    egui::Button::new(format!("{title} {}", icons::UNFOLDED)).truncate(),
                );
                tab.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tr("All tabs"))
                });
                if tab.clicked() {
                    self.sheet = Some(Sheet::Tabs);
                }
            });
        });
    }

    pub(super) fn compact_status(&mut self, ui: &mut egui::Ui) {
        let message = self.app.messages(&self.shell);
        let text = match message.as_ref() {
            Some(m) => format!(
                "{} {}",
                if m.error {
                    icons::ERROR
                } else {
                    icons::WARNING
                },
                m.summary
            ),
            None => self.shell.status.clone(),
        };
        if ui
            .add_sized(
                [ui.available_width(), layout::TOUCH],
                egui::Button::new(text).truncate(),
            )
            .clicked()
        {
            self.sheet = Some(if message.is_some() {
                Sheet::Messages
            } else {
                Sheet::More
            });
        }
    }

    fn tab_choices(&self, ui: &mut egui::Ui, acts: &mut Vec<A::Act>) {
        let active = self.shell.active;
        if layout::action(ui, tr(A::NEW_HINT), false, true).clicked() {
            acts.push(ShellAct::New.into());
        }
        for (i, doc) in self.shell.docs.iter().enumerate() {
            let title = format!(
                "{}{}  {}",
                if doc.dirty() { "* " } else { "" },
                i + 1,
                doc.title()
            );
            if layout::action(ui, &title, i == active, true).clicked() {
                acts.push(ShellAct::Activate(i).into());
            }
        }
        if self.shell.docs.is_empty() {
            return;
        }
        ui.separator();
        let left = trf(
            "Move the tab left ({keys})",
            &[("keys", &keys::TAB_LEFT.text)],
        );
        let right = trf(
            "Move the tab right ({keys})",
            &[("keys", &keys::TAB_RIGHT.text)],
        );
        let close = trf("Close ({keys})", &[("keys", &keys::CLOSE.text)]);
        if layout::action(ui, &left, false, active > 0).clicked() {
            acts.push(ShellAct::MoveTab(active, active - 1).into());
        }
        if layout::action(ui, &right, false, active + 1 < self.shell.docs.len()).clicked() {
            acts.push(ShellAct::MoveTab(active, active + 1).into());
        }
        if layout::action(ui, &close, false, true).clicked() {
            acts.push(ShellAct::CloseTab(active, false).into());
        }
    }

    fn path_choices(&self, ui: &mut egui::Ui, acts: &mut Vec<A::Act>) {
        let Some(nav) = self.app.nav(&self.shell) else {
            return;
        };
        if let Some((back, forward, prev, next)) = nav.history {
            if layout::action(ui, tr("Back (Alt+Left)"), false, back).clicked() {
                acts.push(prev);
            }
            if layout::action(ui, tr("Forward (Alt+Right)"), false, forward).clicked() {
                acts.push(next);
            }
        }
        for (label, act) in nav.crumbs {
            if layout::action(ui, &label, false, act.is_some()).clicked()
                && let Some(act) = act
            {
                acts.push(act);
            }
        }
        if let Some((marked, act)) = nav.star {
            let text = if marked {
                tr("Remove the bookmark (Ctrl+B)")
            } else {
                tr("Bookmark this (Ctrl+B)")
            };
            if layout::action(ui, text, marked, true).clicked() {
                acts.push(act);
            }
        }
    }

    fn more(&self, ui: &mut egui::Ui, acts: &mut Vec<A::Act>, items: Vec<Item<A::Act>>) {
        for item in items {
            match item {
                Item::Separator => {
                    ui.separator();
                }
                Item::Command(c) => {
                    if layout::action(ui, c.label, c.pressed, c.act.is_some()).clicked()
                        && let Some(act) = c.act
                    {
                        acts.push(act);
                    }
                }
                Item::Menu(m) => {
                    egui::CollapsingHeader::new(m.label)
                        .id_salt(("command", m.id))
                        .show(ui, |ui| {
                            self.app.menu_popup(&self.shell, m.id, ui, acts);
                        });
                }
            }
        }
        self.path_choices(ui, acts);
        ui.separator();
        ui.label(&self.shell.status);
        if let Some((text, path)) = &self.shell.shown_file
            && text == &self.shell.status
            && layout::action(ui, tr("Open the folder"), false, true).clicked()
        {
            acts.push(ShellAct::ShowInFolder(path.clone()).into());
        }
        for text in self.app.status_left(&self.shell) {
            ui.label(text);
        }
        self.app.status_right(&self.shell, ui);
    }

    pub(super) fn show_sheet(
        &mut self,
        ctx: &egui::Context,
        acts: &mut Vec<A::Act>,
        items: Vec<Item<A::Act>>,
    ) {
        let Some(sheet) = self.sheet else { return };
        let before = acts.len();
        let response = layout::dialog(ctx, egui::Id::new(("shell-sheet", sheet)), 480., |ui| {
            if layout::action(ui, tr("Cancel"), false, true).clicked() {
                self.sheet = None;
            }
            match sheet {
                Sheet::Menu => self.app.menu(&self.shell, ui, acts),
                Sheet::Tabs => self.tab_choices(ui, acts),
                Sheet::More => {
                    if self.shell.active_search().is_some_and(|s| s.open)
                        && layout::action(ui, tr("All tabs"), false, true).clicked()
                    {
                        self.sheet = Some(Sheet::Tabs);
                    }
                    self.more(ui, acts, items);
                }
                Sheet::Messages => {
                    if let Some(message) = self.app.messages(&self.shell) {
                        ui.label(message.summary);
                        if layout::action(ui, tr("Hide the messages"), false, true).clicked() {
                            acts.push(message.clear);
                        }
                        self.app.messages_body(&self.shell, ui, acts);
                    }
                }
                Sheet::History => {
                    for i in 0..self.shell.search_history.len() {
                        let text = &self.shell.search_history[i];
                        if layout::action(ui, text, false, true).clicked() {
                            let text = text.clone();
                            if let Some(search) = self.shell.active_search() {
                                search.text = text;
                                search.focus = true;
                            }
                            self.sheet = None;
                            break;
                        }
                    }
                }
            }
        });
        if response.should_close() || acts.len() != before {
            self.sheet = None;
        }
    }
}
