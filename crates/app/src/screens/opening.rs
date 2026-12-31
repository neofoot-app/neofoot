//! The opening screen (`a.gq`): new game, saved game, editor, patches and exit, in the app's own
//! look instead of the game's picture (`aiconsj/tela_inicial.jpg`). At the left edge the menu, as
//! tall as the window, with a shortcut to the latest career of this app first; beside it the news,
//! the ranking or the profile, with the account at the top right. A narrow window has one column.

use std::path::PathBuf;

use neofoot_i18n::{Translator, args};
use neofoot_persistence::native::SaveMeta;
use eframe::egui::{self, RichText, Stroke, pos2, vec2};

use crate::Navigation;
use crate::career::{Career, CareerError, is_own_career, own_saves};
use crate::game_files::GameFiles;
use crate::screens::account::Account;
use crate::screens::menu::{self, Glyph, SideIcon};
use crate::screens::news::News;
use crate::screens::profile;
use crate::screens::ranking::Ranking;
use crate::{glyphs, theme};

/// The menu at the left edge; a window narrower than `NARROW` has everything in one column.
const SIDE: f32 = 290.0;
const NARROW: f32 = 860.0;
/// The room at both sides of what is beside the menu, and the height of its top.
const PAD: f32 = 36.0;
const TOP: f32 = 78.0;

/// What is on screen beside the menu.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
    #[default]
    News,
    Ranking,
    Profile,
}

impl View {
    fn title(self) -> &'static str {
        match self {
            View::News => "news-title",
            View::Ranking => "ranking-title",
            View::Profile => "profile-title",
        }
    }
}

/// What an entry of the menu does.
enum Entry {
    Go(fn() -> Navigation),
    View(View),
}

pub struct OpeningScreen {
    /// This app's latest career, not a room's copy, read once when the screen opens.
    latest: Option<(PathBuf, SaveMeta)>,
    error: Option<String>,
    view: View,
    news: News,
    ranking: Ranking,
    /// The window "Atualizações e versões".
    #[cfg(not(target_arch = "wasm32"))]
    updates: crate::screens::updates::Updates,
}

impl OpeningScreen {
    pub fn new() -> Self {
        OpeningScreen {
            latest: own_saves().into_iter().find(|(_, meta)| is_own_career(meta)),
            error: None,
            view: View::default(),
            news: News::default(),
            ranking: Ranking::default(),
            #[cfg(not(target_arch = "wasm32"))]
            updates: crate::screens::updates::Updates::default(),
        }
    }

    /// Development (`BF_SCREEN=updates`): the window of the updates already open.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn with_updates_open() -> Self {
        let mut screen = OpeningScreen::new();
        screen.updates.open = true;
        screen
    }

    /// Development (`BF_SCREEN=ranking` and `profile`): another view beside the menu.
    pub fn on(view: View) -> Self {
        OpeningScreen { view, ..OpeningScreen::new() }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, t: &Translator, files: &GameFiles, account: &mut Account) -> Navigation {
        let mut navigation = Navigation::Stay;
        egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::OUTER)).show(ui, |ui| {
            let area = ui.max_rect();
            if area.width() < NARROW {
                self.narrow(ui, t, files, account, &mut navigation);
                return;
            }
            let (side, main) = area.split_left_right_at_x(area.left() + SIDE);
            menu::backdrop(&ui.painter().with_clip_rect(main), main);
            self.menu(&mut ui.new_child(egui::UiBuilder::new().max_rect(side)), t, files, &mut navigation, true);
            let (top, body) = main.split_top_bottom_at_y(main.top() + TOP);
            let top = top.shrink2(vec2(PAD, 0.0));
            ui.painter().text(pos2(top.left(), top.center().y + 4.0), egui::Align2::LEFT_CENTER, t.text(self.view.title(), None), theme::bold(28.0), theme::TEXT);
            let corner = egui::UiBuilder::new().max_rect(top.with_max_x(main.right() - 18.0)).layout(egui::Layout::right_to_left(egui::Align::Center));
            if account.corner(&mut ui.new_child(corner), t) {
                self.view = View::Profile;
            }
            let ui = &mut ui.new_child(egui::UiBuilder::new().max_rect(body));
            egui::ScrollArea::vertical().id_salt(("opening", self.view.title())).auto_shrink([false, false]).show(ui, |ui| {
                egui::Frame::new().inner_margin(egui::Margin { left: PAD as i8, right: PAD as i8, top: 4, bottom: 28 }).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    self.view(ui, t, account, &mut navigation);
                });
            });
        });
        #[cfg(not(target_arch = "wasm32"))]
        if self.updates.window(&ui.ctx().clone(), t, files) {
            crate::updater::restart(ui.ctx());
        }
        navigation
    }

    /// One column: the menu and the news under it, or another view with the way back.
    fn narrow(&mut self, ui: &mut egui::Ui, t: &Translator, files: &GameFiles, account: &mut Account, navigation: &mut Navigation) {
        menu::backdrop(ui.painter(), ui.max_rect());
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            egui::Frame::new().inner_margin(egui::Margin::symmetric(16, 12)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                let (top, _) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), egui::Sense::hover());
                let corner = egui::UiBuilder::new().max_rect(top).layout(egui::Layout::right_to_left(egui::Align::Center));
                if account.corner(&mut ui.new_child(corner), t) {
                    self.view = View::Profile;
                }
                if self.view == View::News {
                    self.menu(ui, t, files, navigation, false);
                    ui.add_space(20.0);
                } else {
                    let left = egui::UiBuilder::new().max_rect(top).layout(egui::Layout::left_to_right(egui::Align::Center));
                    if menu::back(&mut ui.new_child(left), t) {
                        self.view = View::News;
                    }
                    ui.add_space(14.0);
                }
                ui.label(RichText::new(t.text(self.view.title(), None)).font(theme::bold(26.0)).color(theme::TEXT));
                ui.add_space(12.0);
                self.view(ui, t, account, navigation);
            });
        });
    }

    fn view(&mut self, ui: &mut egui::Ui, t: &Translator, account: &mut Account, navigation: &mut Navigation) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let asked = crate::screens::updates::banner(ui, t);
            self.updates.open |= asked.open_window;
            if asked.restart {
                crate::updater::restart(ui.ctx());
            }
        }
        if let Some(e) = &self.error {
            menu::error(ui, e);
        }
        match self.view {
            View::News => {
                if self.news.show(ui, t) {
                    self.open_versions(ui.ctx());
                }
            }
            View::Ranking => self.ranking.show(ui, t, account),
            View::Profile => {
                if profile::show(ui, t, account) {
                    *navigation = Navigation::MyRooms;
                }
            }
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn open_versions(&mut self, _: &egui::Context) {
        self.updates.open = true;
    }

    /// In the browser there is no window of the updates: the project's page has the versions.
    #[cfg(target_arch = "wasm32")]
    fn open_versions(&mut self, ctx: &egui::Context) {
        ctx.open_url(egui::OpenUrl::new_tab("https://github.com/neofoot-app/neofoot/releases"));
    }

    /// The menu: from the top to the bottom of the window at its left edge (`fill`), or as tall as
    /// its entries.
    fn menu(&mut self, ui: &mut egui::Ui, t: &Translator, files: &GameFiles, navigation: &mut Navigation, fill: bool) {
        let area = ui.max_rect();
        if fill {
            ui.painter().rect_filled(area, 0.0, theme::HEADER);
        }
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        ui.add_space(if fill { 16.0 } else { 4.0 });
        egui::Frame::new().inner_margin(egui::Margin::symmetric(if fill { 14 } else { 0 }, 0)).show(ui, |ui| {
            menu::brand_row(ui, t, &t.text("opening-subtitle", None));
            ui.add_space(16.0);
            if let Some((path, meta)) = &self.latest {
                let detail = t.text(
                    "opening-continue-detail",
                    Some(&args([("club", meta.club.clone()), ("season", meta.season.to_string())])),
                );
                if menu::row(ui, Glyph::Play, &t.text("opening-continue", None), &detail, true, true).clicked() {
                    match Career::open(path, files) {
                        Ok(c) => *navigation = Navigation::OpenCareer(c),
                        Err(CareerError::Read(why)) => self.error = Some(t.text("start-error-read", Some(&args([("reason", why)])))),
                        Err(CareerError::NotPortedYet(what)) => self.error = Some(what),
                    }
                }
            } else if menu::row(ui, Glyph::Ball, &t.text("opening-new-game", None), &t.text("opening-new-game-detail", None), true, true).clicked() {
                *navigation = Navigation::NewGame;
            }
        });

        let mut game = vec![
            (SideIcon::Menu(Glyph::Folder), "opening-saved-game", "opening-saved-game-detail", Entry::Go(|| Navigation::SavedGame)),
            (SideIcon::Menu(Glyph::Users), "opening-multiplayer", "opening-multiplayer-detail", Entry::Go(|| Navigation::Multiplayer)),
        ];
        if self.latest.is_some() {
            game.insert(0, (SideIcon::Menu(Glyph::Ball), "opening-new-game", "opening-new-game-detail", Entry::Go(|| Navigation::NewGame)));
        }
        let groups = [
            game,
            vec![
                (SideIcon::Icon(glyphs::MEGAPHONE), "news-title", "", Entry::View(View::News)),
                (SideIcon::Icon(glyphs::TROPHY), "ranking-title", "", Entry::View(View::Ranking)),
                (SideIcon::Icon(glyphs::COACHES), "profile-title", "", Entry::View(View::Profile)),
            ],
            vec![
                (SideIcon::Menu(Glyph::Edit), "opening-editor", "opening-editor-detail", Entry::Go(|| Navigation::Editor)),
                (SideIcon::Menu(Glyph::Layers), "opening-patches", "opening-patches-detail", Entry::Go(|| Navigation::Patches)),
                (SideIcon::Menu(Glyph::Help), "opening-support", "opening-support-detail", Entry::Go(|| Navigation::Support)),
            ],
        ];
        const GROUP_GAP: f32 = 13.0;
        const VERSION: f32 = 34.0;
        // the exit, which the browser does not have, stays with the version at the bottom
        let exit = !cfg!(target_arch = "wasm32");
        let rows = groups.iter().map(Vec::len).sum::<usize>() + usize::from(exit);
        let room = area.bottom() - ui.cursor().top() - GROUP_GAP * (groups.len() as f32 + 1.0) - VERSION;
        let height = if fill { (room / rows as f32).clamp(38.0, 58.0) } else { 48.0 };
        for (i, group) in groups.into_iter().enumerate() {
            if i > 0 {
                ui.add_space(6.0);
                ui.painter().hline(ui.max_rect().x_range(), ui.cursor().top(), Stroke::new(1.0, theme::BORDER));
                ui.add_space(7.0);
            }
            for (icon, title, tip, entry) in group {
                let active = matches!(entry, Entry::View(view) if view == self.view);
                let tip = if tip.is_empty() { String::new() } else { t.text(tip, None) };
                if menu::side_row(ui, height, icon, &t.text(title, None), &tip, active).clicked() {
                    match entry {
                        Entry::Go(to) => *navigation = to(),
                        Entry::View(view) => self.view = view,
                    }
                }
            }
        }
        if fill {
            let bottom = height * f32::from(u8::from(exit)) + VERSION;
            ui.add_space((area.bottom() - ui.cursor().top() - bottom).max(0.0));
        }
        if fill {
            ui.painter().vline(area.right() - 0.5, area.y_range(), Stroke::new(1.0, theme::BORDER));
        }
        if exit && menu::side_row(ui, height, SideIcon::Menu(Glyph::Power), &t.text("opening-exit", None), "", false).clicked() {
            *navigation = Navigation::Exit;
        }
        // the version opens the window of the updates
        let version = t.text("opening-version", Some(&args([("version", env!("CARGO_PKG_VERSION").to_owned())])));
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), VERSION), egui::Sense::click());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &version));
        let color = if response.hovered() { theme::TEXT } else { theme::MUTED };
        ui.painter().text(pos2(rect.left() + 23.0, rect.center().y), egui::Align2::LEFT_CENTER, version, theme::regular(12.0), color);
        if response.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(t.text("news-all", None)).clicked() {
            self.open_versions(ui.ctx());
        }
    }
}
