//! Not in the original: what an official room is about (the league, the rules and the week's
//! announcement), over the career when the player enters it. The text comes ready from the server
//! (`server/relay/src/weeks.ts`), which changes it without a new version of the game.

use eframe::egui::{self, Color32, RichText, Stroke, vec2};
use neofoot_i18n::Translator;
use serde::Deserialize;

use crate::motion::{self, DialogSize};
use crate::online::net::{self, Pending};
use crate::screens::career::CareerScreen;
use crate::screens::controls::{self, Kind};
use crate::screens::modkit::GOLD;
use crate::screens::widgets;
use crate::theme;

/// How long the club picker waits for the text of a slow server.
const WAIT: f64 = 4.0;

#[derive(Clone, Debug, Default, Deserialize)]
pub struct Item {
    pub title: String,
    pub text: String,
}

/// `brief` of `GET /official/room/<code>`.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct RoomBrief {
    /// Shown by itself once per player.
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub subtitle: String,
    #[serde(default)]
    pub announcement: Option<Item>,
    #[serde(default)]
    pub sections: Vec<Item>,
}

/// The brief of the room the player is in.
#[derive(Default)]
pub struct BriefState {
    asked_at: Option<f64>,
    pending: Option<Pending<Option<RoomBrief>>>,
    brief: Option<RoomBrief>,
    open: bool,
}

impl BriefState {
    /// There is a text to open from the room's panel.
    pub fn ready(&self) -> bool {
        self.brief.is_some()
    }

    pub fn open(&mut self) {
        self.open = true;
    }

    /// It is on the screen, or about to be: the club is picked after it.
    pub fn first(&self) -> bool {
        self.open || (self.pending.is_some() && self.asked_at.is_some_and(|at| crate::online::clock() - at < WAIT))
    }

    fn arrived(&mut self, brief: RoomBrief) {
        self.open = !crate::notices::was_seen(&seen_id(&brief));
        self.brief = Some(brief);
    }
}

fn seen_id(brief: &RoomBrief) -> String {
    format!("brief-{}", brief.id)
}

pub fn window(s: &mut CareerScreen, ctx: &egui::Context, t: &Translator) {
    let Some(online) = s.online.as_ref() else { return };
    if !online.rules().official {
        return;
    }
    let state = &mut s.room_state.brief;
    if state.asked_at.is_none() {
        state.asked_at = Some(crate::online::clock());
        state.pending = net::room_brief(ctx, &online.code);
    }
    // a server without the text, or no answer: the room goes on without it
    if let Some(result) = state.pending.as_ref().and_then(net::take) {
        state.pending = None;
        if let Ok(Some(brief)) = result {
            state.arrived(brief);
        }
    }
    let Some(brief) = state.brief.clone() else { return };
    let mut open = state.open;
    let frame = egui::Frame::new().fill(theme::PANEL);
    motion::dialog(ctx, "online-room-brief", &mut open, DialogSize::Small, frame, |ui, open| {
        if show(ui, t, &brief) {
            *open = false;
        }
    });
    if state.open && !open {
        crate::notices::remember(&seen_id(&brief));
    }
    state.open = open;
}

/// The text. True when he is done with it.
fn show(ui: &mut egui::Ui, t: &Translator, brief: &RoomBrief) -> bool {
    let mut done = false;
    ui.spacing_mut().item_spacing.y = 4.0;
    ui.horizontal(|ui| {
        ui.label(RichText::new(&brief.title).font(theme::bold(20.0)).color(Color32::WHITE));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| done = widgets::close_button(ui));
    });
    if !brief.subtitle.is_empty() {
        ui.label(RichText::new(&brief.subtitle).font(theme::regular(13.0)).color(theme::MUTED));
    }
    ui.add_space(10.0);
    if let Some(news) = &brief.announcement {
        egui::Frame::new().fill(GOLD.gamma_multiply(0.12)).stroke(Stroke::new(1.0, GOLD)).corner_radius(10).inner_margin(egui::Margin::symmetric(16, 13)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add(egui::Label::new(RichText::new(&news.title).font(theme::bold(16.0)).color(GOLD)).wrap());
            ui.add(egui::Label::new(RichText::new(&news.text).font(theme::regular(13.5)).color(Color32::WHITE)).wrap());
        });
        ui.add_space(12.0);
    }
    for item in &brief.sections {
        ui.label(RichText::new(&item.title).font(theme::bold(13.5)).color(Color32::WHITE));
        ui.add(egui::Label::new(RichText::new(&item.text).font(theme::regular(13.0)).color(theme::MUTED)).wrap());
        ui.add_space(7.0);
    }
    ui.add_space(6.0);
    ui.allocate_ui_with_layout(vec2(ui.available_width(), 34.0), egui::Layout::right_to_left(egui::Align::Center), |ui| {
        done |= controls::button(ui, &t.text("online-brief-done", None), Kind::Primary, true).clicked();
    });
    done
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_room_without_the_text_opens_nothing_and_an_old_server_is_no_error() {
        #[derive(Deserialize)]
        struct Reply {
            #[serde(default)]
            brief: Option<RoomBrief>,
        }
        assert!(serde_json::from_str::<Reply>(r#"{"room":{}}"#).unwrap().brief.is_none());
        let reply: Reply = serde_json::from_str(r#"{"brief":{"id":"w","title":"Liga","announcement":null,"sections":[{"title":"a","text":"b"}],"later":1}}"#).unwrap();
        let mut state = BriefState::default();
        assert!(!state.first() && !state.ready());
        state.arrived(reply.brief.unwrap());
        assert!(state.first() && state.ready());
    }
}
