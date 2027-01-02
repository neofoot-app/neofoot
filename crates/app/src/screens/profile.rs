//! Not in the original: the player's profile, beside the menu of the opening screen: the picture,
//! the name used in the online rooms, the account and the official rooms the player is in. The
//! points are the ranking's (`crate::screens::ranking`).

use neofoot_i18n::{Translator, args};
use eframe::egui::{self, RichText};

use crate::screens::account::Account;
use crate::screens::controls::{self, Kind};
use crate::theme;

fn title(ui: &mut egui::Ui, text: &str) {
    ui.add_space(34.0);
    ui.label(RichText::new(text).font(theme::bold(17.0)).color(theme::TEXT));
    ui.add_space(10.0);
}

fn note(ui: &mut egui::Ui, text: String) {
    ui.add(egui::Label::new(RichText::new(text).font(theme::regular(13.5)).color(theme::MUTED)).wrap());
}

/// True when the player asked for the online rooms.
pub fn show(ui: &mut egui::Ui, t: &Translator, account: &mut Account) -> bool {
    let mut rooms = false;
    let handle = account.identity.account.as_ref().map(|a| a.handle.clone());
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        account.avatar(ui, 88.0);
        ui.add_space(20.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.add_space(16.0);
            let name = if account.display_name().is_empty() { t.text("profile-no-name", None) } else { account.display_name().to_owned() };
            ui.label(RichText::new(name).font(theme::bold(26.0)).color(theme::TEXT));
            let line = match &handle {
                Some(handle) => t.text(if account.identity.account.as_ref().is_some_and(|a| a.provider == "email") { "profile-email" } else { "profile-discord" }, Some(&args([("handle", handle.clone())]))),
                None => t.text("profile-no-account", None),
            };
            ui.label(RichText::new(line).font(theme::regular(13.5)).color(theme::MUTED));
        });
    });

    title(ui, &t.text("online-your-name", None));
    account.name_field(ui, t);
    ui.add_space(8.0);
    note(ui, t.text("online-your-name-detail", None));

    if handle.is_some() {
        title(ui, &t.text("profile-rooms", None));
        let active = account.profile.as_ref().map(|p| p.active_rooms.as_slice());
        match active {
            None => note(ui, t.text("profile-rooms-unknown", None)),
            Some([]) => note(ui, t.text("profile-rooms-none", None)),
            Some(list) => {
                for room in list {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&room.title).font(theme::bold(14.0)).color(theme::TEXT));
                        ui.add_space(12.0);
                        ui.label(RichText::new(&room.code).font(theme::regular(13.0)).color(theme::MUTED));
                    });
                    ui.add_space(8.0);
                }
            }
        }
        ui.add_space(10.0);
        rooms = controls::button(ui, &t.text("profile-open-rooms", None), Kind::Secondary, true).clicked();
    }

    title(ui, &t.text("profile-account", None));
    if handle.is_some() {
        if controls::button(ui, &t.text("online-hub-logout", None), Kind::Secondary, true).clicked() {
            account.logout();
        }
    } else {
        // the login itself is at the top right corner
        note(ui, t.text("online-account-login-detail", None));
    }
    rooms
}
