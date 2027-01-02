//! Not in the original: the player's account (Discord, or email and password), one for the whole app and optional. The
//! app holds it and drives it every frame ([`Account::tick`]), so a login begun on one screen ends
//! on any other; the opening screen has it in its corner and in the profile, and the multiplayer screen reads it.

use neofoot_i18n::Translator;
use eframe::egui::{self, Color32, Rect, RichText, Stroke, pos2, vec2};

use crate::notices::DISCORD_BLURPLE;
use crate::online::identity::{Identity, OfficialAccount};
use crate::online::net::{self, DiscordPollReply, OfficialProfile, Pending};
use crate::screens::controls::{self, Kind};
use crate::screens::login::{Login, LoginEvent};
use crate::screens::modkit::{GOLD, GREEN};
use crate::screens::widgets;
use crate::{glyphs, motion, theme};

/// How long the login in the browser is waited for, and how often it is asked about.
const LOGIN_WAIT: f64 = 180.0;
const LOGIN_POLL: f64 = 1.5;

pub struct Account {
    pub identity: Identity,
    pub profile: Option<OfficialProfile>,
    profile_pending: Option<Pending<OfficialProfile>>,
    profile_loaded: bool,
    /// The window that asks how to log in.
    login: Login,
    /// Until when the login in the browser is waited for; 0 when there is none.
    waiting_until: f64,
    /// Ask once for a login finished elsewhere: in the browser, "Voltar ao NeoFoot" opens the
    /// game anew, and the tab that started the login sleeps while it is behind the others.
    check_login: bool,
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
            login: Login::default(),
            waiting_until: 0.0,
            check_login: true,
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

    pub fn open_login(&mut self) {
        self.login.open();
    }

    /// Once per frame, whatever the screen, and before it: the login window takes the keys first.
    pub fn tick(&mut self, ctx: &egui::Context, t: &Translator) {
        match self.login.show(ctx, t, self.identity.name.trim()) {
            Some(LoginEvent::Discord) => self.start_login(ctx),
            Some(LoginEvent::Account(account)) => {
                self.enter(account);
                self.identity.save();
            }
            None => {}
        }
        self.tick_login(ctx);
        self.tick_profile(ctx);
        self.tick_avatar(ctx);
    }

    fn start_login(&mut self, ctx: &egui::Context) {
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
    pub fn logout(&mut self) {
        self.identity.account = None;
        self.identity.save();
        self.profile = None;
        self.profile_pending = None;
        self.profile_loaded = false;
    }

    fn logged_in(&mut self, reply: DiscordPollReply) {
        self.enter(OfficialAccount {
            id: reply.account_id,
            handle: reply.handle,
            provider: if reply.provider.is_empty() { "discord".to_owned() } else { reply.provider },
            token: reply.token,
            avatar_url: reply.avatar_url,
        });
    }

    fn enter(&mut self, account: OfficialAccount) {
        if self.identity.name.trim().is_empty() {
            self.identity.name = account.handle.clone();
        }
        self.identity.account = Some(account);
        self.login.open = false;
        self.cancel_login();
        self.refresh();
    }

    fn tick_login(&mut self, ctx: &egui::Context) {
        if self.identity.account.is_some() {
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
        if self.waiting() {
            if now >= self.waiting_until {
                self.waiting_until = 0.0;
                self.check_login = true;
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(500));
            }
        }
        let due = self.check_login || (self.waiting() && now >= self.next_poll);
        if self.poll_pending.is_none() && due {
            self.check_login = false;
            self.next_poll = now + LOGIN_POLL;
            // another tab of the game may have taken the login
            if let Some(account) = Identity::load().account {
                self.identity.account = Some(account);
                self.cancel_login();
                self.refresh();
                return;
            }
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
            // the session is over: the password was changed on another device
            if matches!(&result, Err(e) if e.starts_with("401")) {
                self.logout();
                return;
            }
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
    pub fn display_name(&self) -> &str {
        match &self.identity.account {
            Some(account) if !self.named() => &account.handle,
            _ => self.identity.name.trim(),
        }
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

    /// The account at the top right corner of the opening screen, laid out from the right: the
    /// login, or who is logged in. True when the player asked for the profile.
    pub fn corner(&mut self, ui: &mut egui::Ui, t: &Translator) -> bool {
        if self.identity.account.is_some() {
            return self.chip(ui).on_hover_text(t.text("profile-title", None)).clicked();
        }
        if self.waiting() {
            self.waiting_controls(ui, t);
        } else {
            self.login_button(ui, t);
        }
        false
    }

    /// The button of the login, or why there is none.
    fn login_button(&mut self, ui: &mut egui::Ui, t: &Translator) {
        if net::relay_url().is_none() {
            ui.label(RichText::new(t.text("online-account-no-server", None)).font(theme::regular(12.0)).color(theme::MUTED));
        } else if controls::button(ui, &t.text("login-title", None), Kind::Primary, true).on_hover_text(t.text("online-account-login-detail", None)).clicked() {
            self.open_login();
        }
    }

    /// The picture and the name, to click.
    fn chip(&self, ui: &mut egui::Ui) -> egui::Response {
        let name = ui.painter().layout_no_wrap(self.display_name().to_owned(), theme::bold(14.0), theme::TEXT);
        let (rect, response) = ui.allocate_exact_size(vec2(name.size().x + 66.0, 46.0), egui::Sense::click());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, self.display_name()));
        let hover = motion::toward(ui.ctx(), response.id, response.hovered(), motion::HOVER);
        ui.painter().rect_filled(rect, 23.0, theme::HOVER.gamma_multiply(hover));
        let picture = Rect::from_center_size(pos2(rect.right() - 24.0, rect.center().y), vec2(36.0, 36.0));
        paint_avatar(ui, picture, self.avatar_texture.as_ref(), self.display_name(), true);
        ui.painter().galley(pos2(rect.left() + 14.0, rect.center().y - name.size().y / 2.0), name, theme::TEXT);
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    }

    /// The field of the name shown in the rooms.
    pub fn name_field(&mut self, ui: &mut egui::Ui, t: &Translator) {
        let edit = egui::TextEdit::singleline(&mut self.identity.name)
            .desired_width(190.0)
            .char_limit(24)
            .font(theme::regular(13.0))
            .margin(vec2(10.0, 6.0))
            .hint_text(t.text("online-your-name-hint", None));
        let response = ui.add(edit);
        if response.lost_focus() || response.changed() {
            self.identity.save();
        }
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
