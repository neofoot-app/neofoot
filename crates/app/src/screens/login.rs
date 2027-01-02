//! Not in the original: the window that logs into the account of the official rooms, with the
//! Discord or with an email and a password. A new account and a forgotten password go through a
//! code sent by email (`server/relay/src/email-auth.ts`).

use neofoot_i18n::Translator;
use eframe::egui::{self, Color32, RichText, vec2};

use crate::online::identity::OfficialAccount;
use crate::online::net::{self, EmailReply, Pending};
use crate::screens::account::discord_cta_button;
use crate::screens::controls::{self, Kind};
use crate::screens::widgets;
use crate::theme;

const WIDTH: f32 = 340.0;
const MIN_PASSWORD: usize = 8;
/// The server sends one message a minute to the same address.
const RESEND: f64 = 60.0;
/// A server that says nothing for this long is not answering.
const GIVE_UP: f64 = 20.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Page {
    #[default]
    Enter,
    Register,
    Forgot,
    /// The code of a new account.
    Confirm,
    /// The code and the new password.
    Reset,
}

impl Page {
    /// Title, explanation and main button.
    fn texts(self) -> [&'static str; 3] {
        match self {
            Page::Enter => ["login-title", "login-detail", "login-enter"],
            Page::Register => ["login-register-title", "login-register-detail", "login-register"],
            Page::Forgot => ["login-forgot-title", "login-forgot-detail", "login-send-code"],
            Page::Confirm => ["login-confirm-title", "login-code-detail", "login-confirm"],
            Page::Reset => ["login-reset-title", "login-code-detail", "login-reset"],
        }
    }

    fn action(self) -> &'static str {
        match self {
            Page::Enter => "login",
            Page::Register => "register",
            Page::Forgot => "forgot",
            Page::Confirm => "verify",
            Page::Reset => "reset",
        }
    }

    fn has_email(self) -> bool {
        matches!(self, Page::Enter | Page::Register | Page::Forgot)
    }

    fn has_password(self) -> bool {
        matches!(self, Page::Enter | Page::Register | Page::Reset)
    }
}

pub enum LoginEvent {
    /// The player chose the Discord, which goes on in the browser.
    Discord,
    Account(OfficialAccount),
}

#[derive(Default)]
pub struct Login {
    pub open: bool,
    page: Page,
    email: String,
    password: String,
    code: String,
    /// The name in the rooms, asked with a new account when the player has none yet.
    nick: String,
    /// The key of what went wrong.
    error: Option<&'static str>,
    pending: Option<Pending<EmailReply>>,
    asked_at: f64,
    /// When the last code was asked for.
    sent_at: f64,
    /// The page just opened: the cursor goes to its first field.
    focus: bool,
}

/// The server's word for a refusal, as a text's key.
fn error_key(word: &str) -> &'static str {
    match word {
        "off" => "login-error-off",
        "email" => "login-error-email",
        "password" => "login-error-password",
        "taken" => "login-error-taken",
        "unverified" => "login-error-unverified",
        "wrong" => "login-error-wrong",
        "code" => "login-error-code",
        "wait" => "login-error-wait",
        "limit" => "login-error-limit",
        "send" => "login-error-send",
        _ => "login-error-connection",
    }
}

impl Login {
    /// Opens where it was: a player who left to read the code finds its field again.
    pub fn open(&mut self) {
        self.open = true;
        self.error = None;
        self.focus = true;
    }

    fn go(&mut self, page: Page) {
        self.page = page;
        self.focus = true;
        self.code.clear();
        self.password.clear();
        self.error = None;
    }

    /// What is missing before asking the server.
    fn missing(&self, name: &str) -> Option<&'static str> {
        if self.page == Page::Register && name.is_empty() && self.nick.trim().is_empty() {
            Some("login-error-nick")
        } else if self.page.has_email() && !self.email.contains('@') {
            Some("login-error-email")
        } else if matches!(self.page, Page::Confirm | Page::Reset) && self.code.len() != 6 {
            Some("login-error-code-length")
        } else if self.page == Page::Enter && self.password.is_empty() {
            Some("login-error-wrong")
        } else if matches!(self.page, Page::Register | Page::Reset) && self.password.chars().count() < MIN_PASSWORD {
            Some("login-error-password")
        } else {
            None
        }
    }

    fn submit(&mut self, ctx: &egui::Context, name: &str) {
        self.error = self.missing(name);
        if self.error.is_none() {
            self.ask(ctx, self.page.action(), name);
        }
    }

    fn ask(&mut self, ctx: &egui::Context, action: &str, name: &str) {
        self.asked_at = crate::online::clock();
        if matches!(action, "register" | "forgot") {
            self.sent_at = self.asked_at;
        }
        let name = if name.is_empty() { self.nick.trim() } else { name };
        self.pending = net::email_auth(ctx, action, self.email.trim(), &self.password, &self.code, name);
        if self.pending.is_none() {
            self.error = Some("login-error-connection");
        }
    }

    fn answered(&mut self, result: Result<EmailReply, String>) -> Option<OfficialAccount> {
        match result {
            Ok(reply) if !reply.token.is_empty() => {
                *self = Login::default();
                return Some(OfficialAccount { id: reply.account_id, handle: reply.handle, provider: "email".to_owned(), token: reply.token, avatar_url: String::new() });
            }
            Ok(_) => match self.page {
                // the password waits for the code: asking for another one sends it again
                Page::Register => {
                    self.page = Page::Confirm;
                    self.code.clear();
                    self.focus = true;
                }
                Page::Forgot => self.go(Page::Reset),
                _ => {}
            },
            Err(word) => {
                if word == "unverified" {
                    self.go(Page::Forgot);
                }
                self.error = Some(error_key(&word));
            }
        }
        None
    }

    /// The window, when it is open. `name` is the player's in the rooms, for a new account.
    pub fn show(&mut self, ctx: &egui::Context, t: &Translator, name: &str) -> Option<LoginEvent> {
        if let Some(result) = self.pending.as_ref().and_then(net::take) {
            self.pending = None;
            if let Some(account) = self.answered(result) {
                return Some(LoginEvent::Account(account));
            }
        }
        if self.pending.is_some() {
            if crate::online::clock() - self.asked_at > GIVE_UP {
                self.pending = None;
                self.error = Some("login-error-connection");
            }
            ctx.request_repaint_after(std::time::Duration::from_millis(500));
        }
        // taken from the screen under the window, which it would leave
        if self.open && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            self.open = false;
        }
        if !self.open {
            return None;
        }
        let mut event = None;
        let frame = egui::Frame::new().fill(theme::PANEL).stroke(egui::Stroke::new(1.0, theme::BORDER)).corner_radius(12).inner_margin(22);
        egui::Modal::new(egui::Id::unique("login")).backdrop_color(Color32::from_black_alpha(140)).frame(frame).show(ctx, |ui| {
            // a narrow phone still has the frame and a margin around it
            ui.set_width(WIDTH.min(ctx.content_rect().width() - 64.0));
            ui.spacing_mut().item_spacing.y = 6.0;
            let [title, detail, main] = self.page.texts();
            ui.horizontal(|ui| {
                ui.label(RichText::new(t.text(title, None)).font(theme::bold(18.0)).color(theme::TEXT));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if widgets::close_button(ui) {
                        self.open = false;
                    }
                });
            });
            let detail = t.text(detail, Some(&neofoot_i18n::args([("email", self.email.trim().to_owned())])));
            ui.add(egui::Label::new(RichText::new(detail).font(theme::regular(12.5)).color(theme::MUTED)).wrap());
            ui.add_space(8.0);

            let idle = self.pending.is_none();
            let mut enter = false;
            ui.add_enabled_ui(idle, |ui| {
                if self.page == Page::Enter {
                    ui.vertical_centered(|ui| {
                        if discord_cta_button(ui, &t.text("online-hub-login-discord", None)).clicked() {
                            event = Some(LoginEvent::Discord);
                            self.open = false;
                        }
                        ui.add_space(4.0);
                        ui.label(RichText::new(t.text("login-or-email", None)).font(theme::regular(12.0)).color(theme::MUTED));
                    });
                }
                if self.page == Page::Register && name.is_empty() {
                    enter |= field(ui, &t.text("login-nick", None), &mut self.nick, 24, false, std::mem::take(&mut self.focus));
                }
                if self.page.has_email() {
                    enter |= field(ui, &t.text("login-email", None), &mut self.email, 120, false, std::mem::take(&mut self.focus));
                }
                if !self.page.has_email() {
                    enter |= field(ui, &t.text("login-code", None), &mut self.code, 12, false, std::mem::take(&mut self.focus));
                    self.code.retain(|c| c.is_ascii_digit());
                    self.code.truncate(6);
                }
                if self.page.has_password() {
                    let label = if self.page == Page::Enter { "login-password" } else { "login-new-password" };
                    enter |= field(ui, &t.text(label, None), &mut self.password, 128, true, false);
                }
            });
            if let Some(error) = self.error {
                ui.add(egui::Label::new(RichText::new(t.text(error, None)).font(theme::regular(12.5)).color(theme::BAD)).wrap());
            }
            ui.add_space(6.0);
            let main = if idle { main } else { "login-busy" };
            let clicked = ui.vertical_centered(|ui| controls::wide_button(ui, &t.text(main, None), Kind::Primary, idle).clicked()).inner;
            if (clicked || enter) && idle {
                self.submit(ctx, name);
            }
            ui.add_space(2.0);
            if idle {
                self.other_ways(ui, t, name);
            }
        });
        event
    }

    /// The links under the main button.
    fn other_ways(&mut self, ui: &mut egui::Ui, t: &Translator, name: &str) {
        ui.horizontal(|ui| match self.page {
            Page::Enter => {
                if link(ui, &t.text("login-go-register", None)) {
                    self.go(Page::Register);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if link(ui, &t.text("login-go-forgot", None)) {
                        self.go(Page::Forgot);
                    }
                });
            }
            Page::Register | Page::Forgot => {
                if link(ui, &t.text("login-go-enter", None)) {
                    self.go(Page::Enter);
                }
            }
            Page::Confirm | Page::Reset => {
                if link(ui, &t.text("login-other-email", None)) {
                    self.go(if self.page == Page::Confirm { Page::Register } else { Page::Forgot });
                }
                let left = (self.sent_at + RESEND - crate::online::clock()).ceil();
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if left > 0.0 {
                        let text = t.text("login-resend-in", Some(&neofoot_i18n::args([("seconds", left as i64)])));
                        ui.label(RichText::new(text).font(theme::regular(12.5)).color(theme::MUTED));
                        ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
                    } else if link(ui, &t.text("login-resend", None)) {
                        self.error = None;
                        let action = if self.page == Page::Confirm { "register" } else { "forgot" };
                        self.ask(ui.ctx(), action, name);
                    }
                });
            }
        });
    }
}

/// A labeled text field as wide as the window; true when Enter was pressed in it.
fn field(ui: &mut egui::Ui, label: &str, value: &mut String, limit: usize, secret: bool, focus: bool) -> bool {
    let label = ui.label(RichText::new(label).font(theme::bold(12.0)).color(theme::MUTED));
    let edit = egui::TextEdit::singleline(value).desired_width(f32::INFINITY).char_limit(limit).password(secret).font(theme::regular(14.0)).margin(vec2(10.0, 8.0));
    let response = ui.add(edit).labelled_by(label.id);
    if focus {
        response.request_focus();
    }
    response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))
}

fn link(ui: &mut egui::Ui, text: &str) -> bool {
    ui.link(RichText::new(text).font(theme::regular(12.5)).color(theme::TEXT_BLUE)).clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn on(page: Page) -> Login {
        Login { open: true, page, email: "ana@example.com".into(), password: "password123".into(), code: "123456".into(), ..Default::default() }
    }

    #[test]
    fn a_new_account_waits_for_the_code_and_then_logs_in() {
        let mut login = on(Page::Register);
        assert!(login.answered(Ok(EmailReply { sent: true, ..Default::default() })).is_none());
        assert_eq!(login.page, Page::Confirm);
        assert_eq!(login.password, "password123", "asking for another code needs it");
        let account = login.answered(Ok(EmailReply { token: "t".into(), handle: "Ana".into(), ..Default::default() })).unwrap();
        assert_eq!((account.provider.as_str(), account.handle.as_str()), ("email", "Ana"));
        assert!(!login.open && login.password.is_empty());
    }

    #[test]
    fn the_answers_lead_to_the_right_page() {
        let mut login = on(Page::Forgot);
        login.answered(Ok(EmailReply { sent: true, ..Default::default() }));
        assert_eq!((login.page, login.password.as_str()), (Page::Reset, ""));
        let mut login = on(Page::Enter);
        login.answered(Err("unverified".into()));
        assert_eq!((login.page, login.error), (Page::Forgot, Some("login-error-unverified")));
        login.answered(Err("502 Bad Gateway".into()));
        assert_eq!(login.error, Some("login-error-connection"));
    }

    #[test]
    fn what_is_missing_is_said_before_asking() {
        assert_eq!(on(Page::Enter).missing("Ana"), None);
        assert_eq!(Login { email: "ana".into(), ..on(Page::Forgot) }.missing("Ana"), Some("login-error-email"));
        assert_eq!(Login { password: "short".into(), ..on(Page::Register) }.missing("Ana"), Some("login-error-password"));
        assert_eq!(on(Page::Register).missing(""), Some("login-error-nick"));
        assert_eq!(Login { nick: "Ana".into(), ..on(Page::Register) }.missing(""), None);
        assert_eq!(Login { code: "123".into(), ..on(Page::Confirm) }.missing("Ana"), Some("login-error-code-length"));
    }
}
