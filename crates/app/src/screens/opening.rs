//! The opening screen (`a.gq`): new game, saved game, editor, patches and exit, in the app's own
//! look instead of the game's picture (`aiconsj/tela_inicial.jpg`). On the left the menu, with a
//! shortcut to the latest career of this app first; on the right the account, which is optional,
//! and the news. A narrow window has one column.

use std::path::PathBuf;

use neofoot_i18n::{Translator, args};
use neofoot_persistence::native::SaveMeta;
use eframe::egui::{self, vec2};

use crate::Navigation;
use crate::career::{Career, CareerError, is_own_career, own_saves};
use crate::format;
use crate::game_files::GameFiles;
use crate::screens::account::Account;
use crate::screens::menu::{self, Glyph};
use crate::screens::news::News;
use crate::theme;

/// The width of the two columns together, and of the menu; under `TWO_COLUMNS` there is only one.
const WIDTH: f32 = 1140.0;
const MENU_WIDTH: f32 = 410.0;
const GAP: f32 = 32.0;
const TWO_COLUMNS: f32 = 860.0;
/// The columns are this tall at most, and leave this much over and under them.
const TALLEST: f32 = 650.0;
const MARGIN: f32 = 36.0;
const FOOTER: f32 = 18.0;

pub struct OpeningScreen {
    /// This app's latest career, not a room's copy, read once when the screen opens.
    latest: Option<(PathBuf, SaveMeta)>,
    error: Option<String>,
    news: News,
    /// The window "Atualizações e versões".
    #[cfg(not(target_arch = "wasm32"))]
    updates: crate::screens::updates::Updates,
}

impl OpeningScreen {
    pub fn new() -> Self {
        OpeningScreen {
            latest: own_saves().into_iter().find(|(_, meta)| is_own_career(meta)),
            error: None,
            news: News::default(),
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

    pub fn show(&mut self, ui: &mut egui::Ui, t: &Translator, files: &GameFiles, account: &mut Account) -> Navigation {
        let mut navigation = Navigation::Stay;
        menu::page(ui, WIDTH, |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            if ui.available_width() < TWO_COLUMNS {
                ui.add_space(24.0);
                self.menu(ui, t, files, &mut navigation, None);
                ui.add_space(24.0);
                self.side(ui, t, account, None);
                ui.add_space(24.0);
                return;
            }
            let room = ui.available_height();
            let height = (room - 2.0 * MARGIN).clamp(self.menu_height(), TALLEST);
            ui.add_space(((room - height) / 2.0).max(12.0));
            let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), egui::Sense::hover());
            let (left, right) = area.split_left_right_at_x(area.left() + MENU_WIDTH);
            self.menu(&mut ui.new_child(egui::UiBuilder::new().max_rect(left)), t, files, &mut navigation, Some(left.bottom()));
            self.side(&mut ui.new_child(egui::UiBuilder::new().max_rect(right.with_min_x(right.left() + GAP))), t, account, Some(area.bottom()));
        });
        #[cfg(not(target_arch = "wasm32"))]
        if self.updates.window(&ui.ctx().clone(), t, files) {
            crate::updater::restart(ui.ctx());
        }
        navigation
    }

    /// What the column of the menu needs, with nothing cut.
    fn menu_height(&self) -> f32 {
        let rows = if self.latest.is_some() { 4.0 } else { 3.0 };
        let error = if self.error.is_some() { 60.0 } else { 0.0 };
        menu::BRAND_HEIGHT + 24.0 + error + rows * (menu::ROW_HEIGHT + 8.0) + 10.0 + 2.0 * (menu::TILE_HEIGHT + 8.0) + 10.0 + FOOTER
    }

    /// The left column: the name and the buttons; the version and the exit end at `bottom`.
    fn menu(&mut self, ui: &mut egui::Ui, t: &Translator, files: &GameFiles, navigation: &mut Navigation, bottom: Option<f32>) {
        // the room left over makes the buttons taller
        let spare = bottom.map_or(0.0, |b| b - ui.cursor().top() - self.menu_height()).max(0.0);
        let row = menu::ROW_HEIGHT + (spare * 0.18).min(20.0);
        let tile = menu::TILE_HEIGHT + (spare * 0.14).min(12.0);
        menu::brand_row(ui, t, &t.text("opening-subtitle", None));
        ui.add_space(24.0);
        if let Some(e) = &self.error {
            menu::error(ui, e);
        }
        if let Some((path, meta)) = &self.latest {
            let detail = t.text(
                "opening-continue-detail",
                Some(&args([("club", meta.club.clone()), ("season", meta.season.to_string()), ("date", format::iso_date_medium(t, &meta.date))])),
            );
            if menu::row_sized(ui, row, Glyph::Play, &t.text("opening-continue", None), &detail, true, true).clicked() {
                match Career::open(path, files) {
                    Ok(c) => *navigation = Navigation::OpenCareer(c),
                    Err(CareerError::Read(why)) => self.error = Some(t.text("start-error-read", Some(&args([("reason", why)])))),
                    Err(CareerError::NotPortedYet(what)) => self.error = Some(what),
                }
            }
        }
        if menu::row_sized(ui, row, Glyph::Ball, &t.text("opening-new-game", None), &t.text("opening-new-game-detail", None), self.latest.is_none(), true).clicked() {
            *navigation = Navigation::NewGame;
        }
        if menu::row_sized(ui, row, Glyph::Folder, &t.text("opening-saved-game", None), &t.text("opening-saved-game-detail", None), false, true).clicked() {
            *navigation = Navigation::SavedGame;
        }
        if menu::row_sized(ui, row, Glyph::Users, &t.text("opening-multiplayer", None), &t.text("opening-multiplayer-detail", None), false, true).clicked() {
            *navigation = Navigation::Multiplayer;
        }
        ui.add_space(10.0);
        let half = (ui.available_width() - 8.0) / 2.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            if menu::tile(ui, vec2(half, tile), Glyph::Edit, &t.text("opening-editor", None), &t.text("opening-editor-detail", None)).clicked() {
                *navigation = Navigation::Editor;
            }
            if menu::tile(ui, vec2(half, tile), Glyph::Layers, &t.text("opening-patches", None), &t.text("opening-patches-detail", None)).clicked() {
                *navigation = Navigation::Patches;
            }
        });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            // in the browser there is neither an updater nor an exit
            let width = if cfg!(target_arch = "wasm32") { ui.available_width() } else { half };
            if menu::tile(ui, vec2(width, tile), Glyph::Help, &t.text("opening-support", None), &t.text("opening-support-detail", None)).clicked() {
                *navigation = Navigation::Support;
            }
            #[cfg(not(target_arch = "wasm32"))]
            if menu::tile(ui, vec2(half, tile), Glyph::Power, &t.text("opening-exit", None), "").clicked() {
                *navigation = Navigation::Exit;
            }
        });
        ui.add_space(bottom.map_or(10.0, |b| (b - ui.cursor().top() - FOOTER).max(10.0)));
        let (footer, _) = ui.allocate_exact_size(vec2(ui.available_width(), FOOTER), egui::Sense::hover());
        let version = t.text("opening-version", Some(&args([("version", env!("CARGO_PKG_VERSION").to_owned())])));
        ui.painter().text(footer.left_bottom() + vec2(2.0, -2.0), egui::Align2::LEFT_BOTTOM, version, theme::regular(12.0), theme::MUTED);
    }

    /// The right column: an update there is, the account and the news, down to `bottom`.
    fn side(&mut self, ui: &mut egui::Ui, t: &Translator, account: &mut Account, bottom: Option<f32>) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let asked = ui.scope(|ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 4.0);
                crate::screens::updates::banner(ui, t)
            });
            self.updates.open |= asked.inner.open_window;
            if asked.inner.restart {
                crate::updater::restart(ui.ctx());
            }
        }
        account.card(ui, t);
        ui.add_space(14.0);
        let height = bottom.map(|b| (b - ui.cursor().top()).max(160.0));
        if self.news.show(ui, t, height) {
            #[cfg(not(target_arch = "wasm32"))]
            {
                self.updates.open = true;
            }
            #[cfg(target_arch = "wasm32")]
            ui.ctx().open_url(egui::OpenUrl::new_tab("https://github.com/neofoot-app/neofoot/releases"));
        }
    }
}
