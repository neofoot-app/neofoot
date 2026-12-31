//! The opening screen (`a.gq`), in the app's own look instead of the game's picture
//! (`aiconsj/tela_inicial.jpg`): the news, the ranking or the profile beside the side menu
//! (`crate::screens::side_menu`), or under its entries in a narrow window.

use neofoot_i18n::Translator;
use eframe::egui;

use crate::Navigation;
use crate::screens::account::Account;
use crate::screens::menu;
use crate::screens::news::News;
use crate::screens::profile;
use crate::screens::ranking::Ranking;
use crate::screens::side_menu::{self, SideMenu};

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

#[derive(Default)]
pub struct OpeningScreen {
    pub view: View,
    news: News,
    ranking: Ranking,
}

impl OpeningScreen {
    pub fn on(view: View) -> Self {
        OpeningScreen { view, ..OpeningScreen::default() }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, t: &Translator, account: &mut Account, menu: &SideMenu) -> Navigation {
        let mut navigation = Navigation::Stay;
        menu::page(ui, 760.0, |ui| {
            if !side_menu::beside(ui.ctx()) {
                navigation = self.narrow_top(ui, t, account, menu);
            }
            menu::header(ui, t, &t.text(self.view.title(), None), "", false);
            #[cfg(not(target_arch = "wasm32"))]
            {
                let asked = crate::screens::updates::banner(ui, t);
                if asked.open_window {
                    navigation = Navigation::Versions;
                }
                if asked.restart {
                    crate::updater::restart(ui.ctx());
                }
            }
            match self.view {
                View::News => {
                    if self.news.show(ui, t) {
                        navigation = Navigation::Versions;
                    }
                }
                View::Ranking => self.ranking.show(ui, t, account),
                View::Profile => {
                    if profile::show(ui, t, account) {
                        navigation = Navigation::MyRooms;
                    }
                }
            }
            ui.add_space(28.0);
        });
        navigation
    }

    /// In one column: the account, and the entries of the menu over the news or the way back.
    fn narrow_top(&self, ui: &mut egui::Ui, t: &Translator, account: &mut Account, menu: &SideMenu) -> Navigation {
        let mut navigation = Navigation::Stay;
        ui.add_space(8.0);
        let (top, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 46.0), egui::Sense::hover());
        let corner = egui::UiBuilder::new().max_rect(top).layout(egui::Layout::right_to_left(egui::Align::Center));
        if account.corner(&mut ui.new_child(corner), t) {
            navigation = Navigation::View(View::Profile);
        }
        if self.view != View::News {
            let left = egui::UiBuilder::new().max_rect(top).layout(egui::Layout::left_to_right(egui::Align::Center));
            if menu::back(&mut ui.new_child(left), t) {
                navigation = Navigation::View(View::News);
            }
            return navigation;
        }
        match menu.list(ui, t) {
            Navigation::Stay => navigation,
            to => to,
        }
    }
}
