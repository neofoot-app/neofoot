//! Not in the original: the player's account (Discord), one for the whole app and optional. The
//! app holds it and drives it every frame ([`Account::tick`]), so a login begun on one screen ends
//! on any other; the opening screen has its card, and the multiplayer screen reads it.

use neofoot_i18n::{Args, Translator};
use eframe::egui::{self, Color32, Rect, RichText, Stroke, pos2, vec2};

use crate::notices::DISCORD_BLURPLE;
use crate::online::identity::{Identity, OfficialAccount};
use crate::online::net::{self, DiscordPollReply, OfficialProfile, Pending};
use crate::screens::controls::{self, Kind};
use crate::screens::modkit::{GOLD, GREEN};
use crate::screens::widgets;
use crate::{glyphs, theme};

/// How long the login in the browser is waited for, and how often it is asked about.
const LOGIN_WAIT: f64 = 180.0;
const LOGIN_POLL: f64 = 1.5;
/// The width kept for the buttons of the card.
const BUTTON_ROOM: f32 = 175.0;

pub struct Account {
    pub identity: Identity,
    pub profile: Option<OfficialProfile>,
    profile_pending: Option<Pending<OfficialProfile>>,
    profile_loaded: bool,
    /// Until when the login in the browser is waited for; 0 when there is none.
    waiting_until: f64,
    next_poll: f64,
    poll_pending: Option<Pending<DiscordPollReply>>,
    avatar_url: String,
    avatar_pending: Option<Pending<Vec<u8>>>,
    avatar_texture: Option<egui::TextureHandle>,
}

impl Account {
    /// The account kept on this device. Development: `BF_NAME` gives the name.
    pub fn load() -> Self {
        let mut identity = Identity::load();
        if let Ok(name) = std::env::var("BF_NAME") {
            identity.name = name;
        }
        Account::new(identity)
    }

    fn new(identity: Identity) -> Self {
        Account {
            identity,
            profile: None,
            profile_pending: None,
            profile_loaded: false,
            waiting_until: 0.0,
            next_poll: 0.0,
            poll_pending: None,
            avatar_url: String::new(),
            avatar_pending: None,
            avatar_texture: None,
        }
    }

    /// The player has a name for the rooms.
    pub fn named(&self) -> bool {
        !self.identity.name.trim().is_empty()
    }

    /// Waiting for the login in the browser.
    pub fn waiting(&self) -> bool {
        self.waiting_until > 0.0
    }

    /// Asks the server for the profile again (rooms, points and titles).
    pub fn refresh(&mut self) {
        self.profile_loaded = false;
    }

    /// Once per frame, whatever the screen.
    pub fn tick(&mut self, ctx: &egui::Context) {
        self.tick_login(ctx);
        self.tick_profile(ctx);
        self.tick_avatar(ctx);
    }

    pub fn start_login(&mut self, ctx: &egui::Context) {
        if let Some(url) = net::discord_auth_url(&self.identity.key) {
            ctx.open_url(egui::OpenUrl::new_tab(url));
            let now = crate::online::clock();
            self.waiting_until = now + LOGIN_WAIT;
            self.next_poll = now + LOGIN_POLL;
            self.poll_pending = None;
        }
    }

    fn cancel_login(&mut self) {
        self.waiting_until = 0.0;
        self.poll_pending = None;
    }

    /// The name stays: it is the rooms', with or without an account.
    fn logout(&mut self) {
        self.identity.account = None;
        self.identity.save();
        self.profile = None;
        self.profile_pending = None;
        self.profile_loaded = false;
    }

    fn logged_in(&mut self, reply: DiscordPollReply) {
        if self.identity.name.trim().is_empty() {
            self.identity.name = reply.handle.clone();
        }
        self.identity.account = Some(OfficialAccount {
            id: reply.account_id,
            handle: reply.handle,
            provider: if reply.provider.is_empty() { "discord".to_owned() } else { reply.provider },
            token: reply.token,
            avatar_url: reply.avatar_url,
        });
        self.cancel_login();
        self.refresh();
    }

    fn tick_login(&mut self, ctx: &egui::Context) {
        if !self.waiting() {
            return;
        }
        if let Some(result) = self.poll_pending.as_ref().and_then(net::take) {
            self.poll_pending = None;
            if let Ok(reply) = result
                && !reply.pending
                && !reply.token.is_empty()
            {
                self.logged_in(reply);
                self.identity.save();
                return;
            }
        }
        let now = crate::online::clock();
        if now >= self.waiting_until {
            self.cancel_login();
            return;
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(500));
        if self.poll_pending.is_none() && now >= self.next_poll {
            self.next_poll = now + LOGIN_POLL;
            self.poll_pending = net::poll_discord_auth(ctx, &self.identity.key);
        }
    }

    fn tick_profile(&mut self, ctx: &egui::Context) {
        let Some(account) = &mut self.identity.account else { return };
        if !std::mem::replace(&mut self.profile_loaded, true) {
            self.profile_pending = net::official_profile(ctx, &account.token);
        }
        if let Some(result) = self.profile_pending.as_ref().and_then(net::take) {
            self.profile_pending = None;
            if let Ok(profile) = result {
                if !profile.avatar_url.is_empty() && account.avatar_url != profile.avatar_url {
                    account.avatar_url = profile.avatar_url.clone();
                    self.identity.save();
                }
                self.profile = Some(profile);
            }
        }
    }

    fn tick_avatar(&mut self, ctx: &egui::Context) {
        let wanted = self.identity.account.as_ref().map_or("", |a| a.avatar_url.as_str());
        if wanted != self.avatar_url {
            self.avatar_url = wanted.to_owned();
            self.avatar_texture = None;
            self.avatar_pending = (!self.avatar_url.is_empty()).then(|| net::fetch_bytes(ctx, &self.avatar_url));
        }
        if let Some(result) = self.avatar_pending.as_ref().and_then(net::take) {
            self.avatar_pending = None;
            if let Ok(bytes) = result
                && let Some(image) = decode_circular_avatar(&bytes, 88)
            {
                self.avatar_texture = Some(ctx.load_texture("discord-avatar", image, egui::TextureOptions::LINEAR));
            }
        }
    }

    /// The name on screen: the rooms', or the account's.
    fn display_name(&self) -> &str {
        match &self.identity.account {
            Some(account) if !self.named() => &account.handle,
            _ => self.identity.name.trim(),
        }
    }

    /// The profile in one line.
    pub fn stats(&self, t: &Translator) -> String {
        let Some(profile) = &self.profile else { return t.text("online-account-connected", None) };
        let mut args = Args::new();
        args.set("rooms", profile.active_rooms.len() as i64);
        args.set("points", i64::from(profile.score));
        args.set("titles", i64::from(profile.titles));
        t.text("online-account-stats", Some(&args))
    }

    pub fn avatar(&self, ui: &mut egui::Ui, size: f32) {
        let (rect, _) = ui.allocate_exact_size(vec2(size, size), egui::Sense::hover());
        paint_avatar(ui, rect, self.avatar_texture.as_ref(), self.display_name(), self.identity.account.is_some());
    }

    /// What shows while the login is waited for; laid out from the right.
    pub fn waiting_controls(&mut self, ui: &mut egui::Ui, t: &Translator) {
        if controls::compact_button(ui, &t.text("dialog-cancel", None), Kind::Secondary, true).clicked() {
            self.cancel_login();
        }
        ui.add_space(6.0);
        ui.label(RichText::new(t.text("online-account-waiting", None)).font(theme::bold(12.0)).color(GOLD));
    }

    /// The card of the opening screen: the login, which is optional, or who is logged in.
    pub fn card(&mut self, ui: &mut egui::Ui, t: &Translator) {
        egui::Frame::new()
            .fill(theme::PANEL)
            .stroke(Stroke::new(1.0, if self.identity.account.is_some() { theme::BORDER } else { DISCORD_BLURPLE.gamma_multiply(0.45) }))
            .corner_radius(12)
            .inner_margin(egui::Margin::symmetric(16, 12))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let logged = self.identity.account.is_some();
                let (title, detail) = if logged {
                    (self.display_name().to_owned(), self.stats(t))
                } else if self.waiting() {
                    (t.text("online-account-waiting", None), t.text("online-account-waiting-detail", None))
                } else {
                    let detail = if net::relay_url().is_some() { "online-account-login-detail" } else { "online-account-no-server" };
                    (t.text("online-account-login-title", None), t.text(detail, None))
                };
                // as tall as the text beside the icon and the widest of the buttons
                let room = (ui.available_width() - 44.0 - 24.0 - BUTTON_ROOM).max(80.0);
                let lines = ui.painter().layout(detail.clone(), theme::regular(12.0), theme::MUTED, room).size().y;
                let block = 21.0 + lines;
                let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), block.max(44.0)), egui::Sense::hover());
                let icon = Rect::from_center_size(pos2(row.left() + 22.0, row.center().y), vec2(44.0, 44.0));
                if logged {
                    paint_avatar(ui, icon, self.avatar_texture.as_ref(), &title, true);
                } else {
                    ui.painter().circle_filled(icon.center(), 22.0, DISCORD_BLURPLE.gamma_multiply(0.22));
                    widgets::paint_icon(ui.painter(), icon.shrink(11.0), glyphs::DISCORD, Color32::from_rgb(0xa5, 0xad, 0xff));
                }
                // from the right: the buttons, and the text takes the rest
                let right = &mut ui.new_child(egui::UiBuilder::new().max_rect(row).layout(egui::Layout::right_to_left(egui::Align::Center)));
                if logged {
                    if controls::compact_button(right, &t.text("online-hub-logout", None), Kind::Secondary, true).clicked() {
                        self.logout();
                    }
                } else if self.waiting() {
                    if controls::compact_button(right, &t.text("dialog-cancel", None), Kind::Secondary, true).clicked() {
                        self.cancel_login();
                    }
                } else if net::relay_url().is_some() && discord_cta_button(right, &t.text("online-hub-login-discord", None)).clicked() {
                    self.start_login(right.ctx());
                }
                let text = Rect::from_min_max(pos2(icon.right() + 12.0, row.top()), pos2(right.min_rect().left() - 12.0, row.bottom()));
                let text = &mut ui.new_child(egui::UiBuilder::new().max_rect(text).layout(egui::Layout::top_down(egui::Align::Min)));
                text.spacing_mut().item_spacing.y = 3.0;
                text.add_space(((row.height() - block) / 2.0).max(0.0));
                text.add(egui::Label::new(RichText::new(title).font(theme::bold(15.0)).color(theme::TEXT)).truncate());
                text.add(egui::Label::new(RichText::new(detail).font(theme::regular(12.0)).color(theme::MUTED)).wrap());
            });
    }
}

fn decode_circular_avatar(bytes: &[u8], size: u32) -> Option<egui::ColorImage> {
    let img = image::load_from_memory(bytes).ok()?;
    let side = img.width().min(img.height());
    let x = (img.width() - side) / 2;
    let y = (img.height() - side) / 2;
    let cropped = img.crop_imm(x, y, side, side).resize_exact(size, size, image::imageops::FilterType::Lanczos3);
    let mut rgba = cropped.to_rgba8();
    let center = (size as f32 - 1.0) * 0.5;
    let radius = size as f32 * 0.5;
    for (px, py, pixel) in rgba.enumerate_pixels_mut() {
        let dx = px as f32 - center;
        let dy = py as f32 - center;
        let dist = (dx * dx + dy * dy).sqrt();
        if dist >= radius {
            pixel.0[3] = 0;
        } else if dist > radius - 1.2 {
            let cov = (radius - dist) / 1.2;
            pixel.0[3] = ((pixel.0[3] as f32) * cov).round() as u8;
        }
    }
    Some(egui::ColorImage::from_rgba_unmultiplied([size as usize, size as usize], rgba.as_raw()))
}

fn paint_avatar(ui: &egui::Ui, rect: Rect, texture: Option<&egui::TextureHandle>, name: &str, online: bool) {
    let p = ui.painter();
    let center = rect.center();
    let r = rect.width().min(rect.height()) * 0.5;
    if let Some(tex) = texture {
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        p.image(tex.id(), rect, uv, Color32::WHITE);
    } else {
        let fill = if online { DISCORD_BLURPLE.gamma_multiply(0.32) } else { theme::CARD };
        p.circle_filled(center, r, fill);
        let initial = name.trim().chars().next().unwrap_or('?').to_uppercase().to_string();
        let galley = p.layout_no_wrap(initial, theme::bold(r * 0.85), Color32::WHITE);
        p.galley(center - galley.size() * 0.5, galley, Color32::WHITE);
    }
    let ring = if online { GOLD.gamma_multiply(0.75) } else { theme::BORDER };
    p.circle_stroke(center, r, Stroke::new(1.5, ring));
    if online {
        let dot_center = pos2(rect.right() - 5.0, rect.bottom() - 5.0);
        p.circle_filled(dot_center, 5.5, theme::PANEL);
        p.circle_filled(dot_center, 3.8, GREEN);
    }
}

pub fn discord_cta_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(label.to_owned(), theme::bold(13.0), Color32::WHITE);
    let icon = 15.0;
    let size = vec2(galley.size().x + icon + 8.0 + 24.0, 32.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    let fill = if response.hovered() {
        Color32::from_rgb(106, 118, 252)
    } else {
        DISCORD_BLURPLE
    };
    let p = ui.painter();
    p.rect_filled(rect, 8.0, fill);
    let icon_rect = Rect::from_min_size(pos2(rect.left() + 12.0, rect.center().y - icon * 0.5), vec2(icon, icon));
    widgets::paint_glyph(p, icon_rect, glyphs::DISCORD, Color32::WHITE);
    p.galley(pos2(icon_rect.right() + 7.0, rect.center().y - galley.size().y * 0.5), galley, Color32::WHITE);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reply(handle: &str) -> DiscordPollReply {
        DiscordPollReply { account_id: "1".into(), handle: handle.into(), token: "token".into(), ..Default::default() }
    }

    #[test]
    fn the_login_names_who_has_no_name_and_keeps_the_name_there_is() {
        let mut account = Account::new(Identity::default());
        account.waiting_until = 10.0;
        account.logged_in(reply("handle"));
        assert!(!account.waiting());
        assert_eq!(account.identity.name, "handle");
        assert_eq!(account.identity.account.as_ref().map(|a| a.provider.as_str()), Some("discord"));

        let mut account = Account::new(Identity { name: "Coach".into(), ..Default::default() });
        account.logged_in(reply("handle"));
        assert_eq!(account.display_name(), "Coach");
        account.identity.name.clear();
        assert_eq!(account.display_name(), "handle");
    }
}
