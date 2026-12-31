//! Not in the original: the ranking of the official rooms, beside the menu of the opening screen.
//! Anyone sees it; who has an account sees the seasons played too.

use neofoot_i18n::{Args, Translator};
use eframe::egui::{self, Align2, Color32, RichText, Stroke, pos2, vec2};

use crate::online::net::{self, LeaderboardRow, Pending};
use crate::screens::account::Account;
use crate::screens::controls::{self, Kind};
use crate::screens::modkit::GOLD;
use crate::screens::multiplayer::official_rules_guide;
use crate::theme;

const SILVER: Color32 = Color32::from_rgb(200, 208, 220);
const BRONZE: Color32 = Color32::from_rgb(205, 138, 82);
const ROW: f32 = 46.0;

#[derive(Default)]
pub struct Ranking {
    asked: bool,
    pending: Option<Pending<Vec<LeaderboardRow>>>,
    /// `None` until an answer comes; the error stands for the last call only.
    rows: Option<Vec<LeaderboardRow>>,
    failed: bool,
}

fn number(t: &Translator, key: &str, count: i64) -> String {
    let mut args = Args::new();
    args.set("count", count);
    t.text(key, Some(&args))
}

impl Ranking {
    fn ask(&mut self, ctx: &egui::Context) {
        self.asked = true;
        self.failed = false;
        self.pending = net::official_ranking(ctx);
    }

    fn poll(&mut self, ctx: &egui::Context) {
        if !self.asked {
            self.ask(ctx);
        }
        if let Some(result) = self.pending.as_ref().and_then(net::take) {
            self.pending = None;
            match result {
                Ok(rows) => self.rows = Some(rows),
                Err(_) => self.failed = true,
            }
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, t: &Translator, account: &Account) {
        self.poll(ui.ctx());
        ui.spacing_mut().item_spacing.y = 0.0;
        // the button at the right, and the text in the rest of the width
        let (top, _) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), egui::Sense::hover());
        let right = &mut ui.new_child(egui::UiBuilder::new().max_rect(top).layout(egui::Layout::right_to_left(egui::Align::Center)));
        let free = self.pending.is_none() && net::relay_url().is_some();
        if controls::compact_button(right, &t.text("online-refresh", None), Kind::Secondary, free).clicked() && free {
            self.ask(right.ctx());
        }
        let left = egui::UiBuilder::new().max_rect(top.with_max_x(right.min_rect().left() - 14.0));
        let detail = RichText::new(t.text("ranking-detail", None)).font(theme::regular(13.5)).color(theme::MUTED);
        ui.new_child(left).add(egui::Label::new(detail).wrap());
        ui.add_space(14.0);
        let me = account.identity.account.as_ref().map(|a| a.id.as_str());
        match &self.rows {
            Some(rows) if !rows.is_empty() => table(ui, t, rows, me),
            other => {
                let key = if net::relay_url().is_none() {
                    "online-account-no-server"
                } else if self.failed {
                    "ranking-failed"
                } else if other.is_some() {
                    "ranking-empty"
                } else {
                    "ranking-loading"
                };
                ui.add_space(12.0);
                ui.add(egui::Label::new(RichText::new(t.text(key, None)).font(theme::regular(14.0)).color(theme::TEXT)).wrap());
                ui.add_space(12.0);
            }
        }
        if let Some(profile) = account.profile.as_ref().filter(|p| !p.trophies.is_empty()) {
            ui.add_space(28.0);
            ui.label(RichText::new(t.text("ranking-mine", None)).font(theme::bold(17.0)).color(theme::TEXT));
            ui.add_space(8.0);
            for season in &profile.trophies {
                let line = format!("{} · {}", season.league_name, season.club_name);
                row(ui, season.position, &line, "", ["", "", &number(t, "ranking-points", i64::from(season.score))], false);
            }
        }
        ui.add_space(28.0);
        official_rules_guide(ui);
    }
}

fn table(ui: &mut egui::Ui, t: &Translator, rows: &[LeaderboardRow], me: Option<&str>) {
    for r in rows {
        let titles = number(t, "ranking-titles", i64::from(r.titles));
        let seasons = number(t, "ranking-seasons", i64::from(r.rooms_played));
        let points = number(t, "ranking-points", i64::from(r.score));
        row(ui, r.rank as i32, &r.handle, &r.best_club, [&titles, &seasons, &points], me == Some(r.account_id.as_str()));
    }
}

/// A line: the position, the name with something under it, and three columns at the right.
fn row(ui: &mut egui::Ui, position: i32, name: &str, detail: &str, right: [&str; 3], mine: bool) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), egui::Sense::hover());
    let p = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    if mine {
        p.rect_filled(rect, 6.0, theme::SELECTION);
    }
    p.hline(rect.x_range(), rect.bottom() - 0.5, Stroke::new(1.0, theme::BORDER.gamma_multiply(0.7)));
    let color = match position {
        1 => GOLD,
        2 => SILVER,
        3 => BRONZE,
        _ => theme::MUTED,
    };
    let y = rect.center().y;
    p.text(pos2(rect.left() + 26.0, y), Align2::CENTER_CENTER, position, theme::bold(16.0), color);
    let mut x = rect.right() - 12.0;
    for (i, text) in right.iter().enumerate().rev() {
        let (font, color) = if i == 2 { (theme::bold(15.0), GOLD) } else { (theme::regular(13.0), theme::MUTED) };
        p.text(pos2(x, y), Align2::RIGHT_CENTER, text, font, color);
        x -= 115.0;
    }
    let room = (x - rect.left() - 56.0).max(60.0);
    let line = |text: &str, font, color| {
        let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), font, color);
        job.wrap = egui::text::TextWrapping::truncate_at_width(room);
        p.layout_job(job)
    };
    let name = line(name, theme::bold(14.5), theme::TEXT);
    if detail.is_empty() {
        p.galley(pos2(rect.left() + 56.0, y - name.size().y / 2.0), name, theme::TEXT);
    } else {
        p.galley(pos2(rect.left() + 56.0, y - 18.0), name, theme::TEXT);
        p.galley(pos2(rect.left() + 56.0, y + 2.0), line(detail, theme::regular(12.0), theme::MUTED), theme::MUTED);
    }
}
