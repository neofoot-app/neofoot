//! Not in the original: the menu at the left edge of the window, the same on every screen outside
//! a career. The app draws it ([`frame`]) and gives the screen the room beside it; a screen only
//! has to use `menu::page` and `menu::header`, which know it is there ([`beside`]). A window
//! narrower than [`NARROW`] has no menu at the edge: the opening screen lists its entries
//! ([`SideMenu::list`]) and the other screens have their way back.

use std::path::{Path, PathBuf};

use neofoot_i18n::{Translator, args};
use neofoot_persistence::native::SaveMeta;
use eframe::egui::{self, Rect, Stroke, pos2, vec2};

use crate::Navigation;
use crate::career::{is_own_career, own_saves};
use crate::screens::account::Account;
use crate::screens::menu::{self, Glyph, SideIcon};
use crate::screens::opening::View;
use crate::{glyphs, theme};

const WIDTH: f32 = 290.0;
/// With the icons alone, for a screen that needs the width.
const RAIL: f32 = 68.0;
pub const NARROW: f32 = 860.0;
/// The strip over the screen: its title, and the account at the right.
const TOP: f32 = 78.0;
/// The room at both sides of a screen beside the menu.
pub const PAD: f32 = 36.0;
const GROUP_GAP: f32 = 13.0;
const VERSION: f32 = 34.0;

/// Where the menu leads, and what is on screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    NewGame,
    SavedGame,
    Multiplayer,
    View(View),
    Editor,
    Patches,
    Support,
}

impl Place {
    fn navigation(self) -> Navigation {
        match self {
            Place::NewGame => Navigation::NewGame,
            Place::SavedGame => Navigation::SavedGame,
            Place::Multiplayer => Navigation::Multiplayer,
            Place::View(view) => Navigation::View(view),
            Place::Editor => Navigation::Editor,
            Place::Patches => Navigation::Patches,
            Place::Support => Navigation::Support,
        }
    }

    /// Its icon, title and what it is for.
    fn entry(self) -> (SideIcon, &'static str, &'static str) {
        match self {
            Place::NewGame => (SideIcon::Menu(Glyph::Ball), "opening-new-game", "opening-new-game-detail"),
            Place::SavedGame => (SideIcon::Menu(Glyph::Folder), "opening-saved-game", "opening-saved-game-detail"),
            Place::Multiplayer => (SideIcon::Menu(Glyph::Users), "opening-multiplayer", "opening-multiplayer-detail"),
            Place::View(View::News) => (SideIcon::Icon(glyphs::MEGAPHONE), "news-title", ""),
            Place::View(View::Ranking) => (SideIcon::Icon(glyphs::TROPHY), "ranking-title", ""),
            Place::View(View::Profile) => (SideIcon::Icon(glyphs::COACHES), "profile-title", ""),
            Place::Editor => (SideIcon::Menu(Glyph::Edit), "opening-editor", "opening-editor-detail"),
            Place::Patches => (SideIcon::Menu(Glyph::Layers), "opening-patches", "opening-patches-detail"),
            Place::Support => (SideIcon::Menu(Glyph::Help), "opening-support", "opening-support-detail"),
        }
    }

    /// The icons alone beside it.
    fn wants_width(self) -> bool {
        self == Place::Editor
    }
}

const GROUPS: [&[Place]; 3] = [
    &[Place::NewGame, Place::SavedGame, Place::Multiplayer],
    &[Place::View(View::News), Place::View(View::Ranking), Place::View(View::Profile)],
    &[Place::Editor, Place::Patches, Place::Support],
];

/// The strip for the title of the screen drawn beside the menu.
#[derive(Clone, Copy)]
struct Title(Rect);

fn title_id() -> egui::Id {
    egui::Id::unique("side-menu-title")
}

/// The menu is at the left edge of the window: a screen needs no way back to it.
pub fn beside(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<Option<Title>>(title_id())).flatten().is_some()
}

/// Writes the screen's title over it; false when there is no menu, and the title is the screen's.
pub fn title(ui: &egui::Ui, text: &str) -> bool {
    let Some(Title(rect)) = ui.ctx().data(|d| d.get_temp::<Option<Title>>(title_id())).flatten() else { return false };
    // the screen's own painter stops at the top of its room
    let painter = ui.ctx().layer_painter(ui.layer_id()).with_clip_rect(rect);
    menu::one_line(&painter, pos2(rect.left(), rect.center().y + 4.0), text, theme::bold(28.0), theme::TEXT, rect.width());
    true
}

/// No menu this frame (a career, or a narrow window).
pub fn hide(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp::<Option<Title>>(title_id(), None));
}

pub struct SideMenu {
    /// This app's latest career, not a room's copy.
    latest: Option<(PathBuf, SaveMeta)>,
}

impl SideMenu {
    pub fn new() -> Self {
        SideMenu { latest: own_saves().into_iter().find(|(_, meta)| is_own_career(meta)) }
    }

    /// The career "Continuar" opens.
    pub fn latest(&self) -> Option<&Path> {
        self.latest.as_ref().map(|(path, _)| path.as_path())
    }

    /// Reads the latest career again.
    pub fn refresh(&mut self) {
        *self = SideMenu::new();
    }

    /// The menu around `add_contents`, which draws the screen at `place`: where the player asked
    /// to go in the menu, and what the screen answered.
    pub fn frame<R>(&self, ui: &mut egui::Ui, t: &Translator, account: &mut Account, place: Place, add_contents: impl FnOnce(&mut egui::Ui, &mut Account) -> R) -> (Navigation, R) {
        let area = ui.available_rect_before_wrap();
        let rail = place.wants_width();
        let (side, main) = area.split_left_right_at_x(area.left() + if rail { RAIL } else { WIDTH });
        ui.painter().rect_filled(main, 0.0, theme::OUTER);
        menu::backdrop(&ui.painter().with_clip_rect(main), main);
        let mut navigation = self.edge(&mut ui.new_child(egui::UiBuilder::new().max_rect(side)), t, place, rail);

        let (top, body) = main.split_top_bottom_at_y(main.top() + TOP);
        let corner = egui::UiBuilder::new().max_rect(top.with_max_x(top.right() - 18.0)).layout(egui::Layout::right_to_left(egui::Align::Center));
        let corner = &mut ui.new_child(corner);
        if account.corner(corner, t) && place != Place::View(View::Profile) {
            navigation = Navigation::View(View::Profile);
        }
        let title = top.with_min_x(top.left() + PAD).with_max_x(corner.min_rect().left() - 16.0);
        ui.ctx().data_mut(|d| d.insert_temp(title_id(), Some(Title(title))));
        let shown = add_contents(&mut ui.new_child(egui::UiBuilder::new().max_rect(body)), account);
        (navigation, shown)
    }

    /// The menu from the top to the bottom of the window.
    fn edge(&self, ui: &mut egui::Ui, t: &Translator, place: Place, rail: bool) -> Navigation {
        let mut navigation = Navigation::Stay;
        let area = ui.max_rect();
        ui.painter().rect_filled(area, 0.0, theme::HEADER);
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        ui.add_space(16.0);
        egui::Frame::new().inner_margin(egui::Margin::symmetric(if rail { 4 } else { 14 }, 0)).show(ui, |ui| {
            menu::brand_row(ui, t, &t.text("opening-subtitle", None));
            ui.add_space(16.0);
            self.first(ui, t, rail, &mut navigation);
        });
        // the exit, which the browser does not have, stays with the version at the bottom
        let exit = !cfg!(target_arch = "wasm32");
        let rows = self.groups().map(|g| g.len()).sum::<usize>() + usize::from(exit);
        let room = area.bottom() - ui.cursor().top() - GROUP_GAP * (GROUPS.len() as f32 + 1.0) - VERSION;
        let height = (room / rows as f32).clamp(38.0, 58.0);
        self.entries(ui, t, height, Some(place), &mut navigation);
        let bottom = if exit { height } else { 0.0 } + VERSION;
        ui.add_space((area.bottom() - ui.cursor().top() - bottom).max(0.0));
        self.last(ui, t, height, rail, &mut navigation);
        ui.painter().vline(area.right() - 0.5, area.y_range(), Stroke::new(1.0, theme::BORDER));
        navigation
    }

    /// The entries of the menu in the column of a narrow window.
    pub fn list(&self, ui: &mut egui::Ui, t: &Translator) -> Navigation {
        let mut navigation = Navigation::Stay;
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            menu::brand_row(ui, t, &t.text("opening-subtitle", None));
            ui.add_space(16.0);
            self.first(ui, t, false, &mut navigation);
            self.entries(ui, t, 48.0, None, &mut navigation);
            self.last(ui, t, 48.0, false, &mut navigation);
        });
        navigation
    }

    /// The large button on top: the latest career, or a new one when there is none.
    fn first(&self, ui: &mut egui::Ui, t: &Translator, rail: bool, navigation: &mut Navigation) {
        let (glyph, title, detail, to) = match &self.latest {
            Some((_, meta)) => {
                let detail = t.text("opening-continue-detail", Some(&args([("club", meta.club.clone()), ("season", meta.season.to_string())])));
                (Glyph::Play, "opening-continue", detail, Navigation::Continue)
            }
            None => (Glyph::Ball, "opening-new-game", t.text("opening-new-game-detail", None), Navigation::NewGame),
        };
        let title = t.text(title, None);
        let response = menu::row(ui, glyph, &title, &detail, true, true);
        let response = if rail { response.on_hover_text(format!("{title}\n{detail}")) } else { response };
        if response.clicked() {
            *navigation = to;
        }
    }

    /// The groups of entries; the new game is not repeated when it is the button on top.
    fn groups(&self) -> impl Iterator<Item = &'static [Place]> {
        let skip = usize::from(self.latest.is_none());
        GROUPS.into_iter().enumerate().map(move |(i, group)| if i == 0 { &group[skip..] } else { group })
    }

    fn entries(&self, ui: &mut egui::Ui, t: &Translator, height: f32, on: Option<Place>, navigation: &mut Navigation) {
        let rail = ui.available_width() <= RAIL;
        for (i, group) in self.groups().enumerate() {
            if i > 0 {
                ui.add_space(6.0);
                ui.painter().hline(ui.max_rect().x_range(), ui.cursor().top(), Stroke::new(1.0, theme::BORDER));
                ui.add_space(GROUP_GAP - 6.0);
            }
            for &place in group {
                let (icon, title, detail) = place.entry();
                let title = t.text(title, None);
                let tip = if rail { title.clone() } else if detail.is_empty() { String::new() } else { t.text(detail, None) };
                // the one on screen stays as it is
                if menu::side_row(ui, height, icon, &title, &tip, on == Some(place)).clicked() && on != Some(place) {
                    *navigation = place.navigation();
                }
            }
        }
    }

    /// The exit and the version, which opens the list of the versions.
    fn last(&self, ui: &mut egui::Ui, t: &Translator, height: f32, rail: bool, navigation: &mut Navigation) {
        if !cfg!(target_arch = "wasm32") {
            let title = t.text("opening-exit", None);
            if menu::side_row(ui, height, SideIcon::Menu(Glyph::Power), &title, if rail { &title } else { "" }, false).clicked() {
                *navigation = Navigation::Exit;
            }
        }
        let number = env!("CARGO_PKG_VERSION");
        let text = if rail { number.to_owned() } else { t.text("opening-version", Some(&args([("version", number.to_owned())]))) };
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), VERSION), egui::Sense::click());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &text));
        let color = if response.hovered() { theme::TEXT } else { theme::MUTED };
        let (at, align) = if rail { (rect.center(), egui::Align2::CENTER_CENTER) } else { (pos2(rect.left() + 23.0, rect.center().y), egui::Align2::LEFT_CENTER) };
        ui.painter().text(at, align, text, theme::regular(12.0), color);
        if response.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(t.text("news-all", None)).clicked() {
            *navigation = Navigation::Versions;
        }
    }
}

impl Default for SideMenu {
    fn default() -> Self {
        SideMenu::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_entry_has_its_texts() {
        let keys = neofoot_i18n::keys(neofoot_i18n::DEFAULT_LOCALE);
        for place in GROUPS.into_iter().flatten() {
            let (_, title, detail) = place.entry();
            assert!(keys.contains_key(title), "{title}");
            assert!(detail.is_empty() || keys.contains_key(detail), "{detail}");
        }
    }

    #[test]
    fn the_new_game_is_there_once() {
        let menu = SideMenu { latest: None };
        assert!(menu.groups().flatten().all(|&p| p != Place::NewGame));
        let menu = SideMenu { latest: Some((PathBuf::new(), SaveMeta::default())) };
        assert_eq!(menu.groups().flatten().filter(|&&p| p == Place::NewGame).count(), 1);
    }
}
