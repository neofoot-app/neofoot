//! Not in the original: the news on the opening screen: the project's announcements (the feed of
//! `crate::notices`) and what changed in each version, read from the releases.

use neofoot_i18n::{Translator, args};
use eframe::egui::{self, Align2, RichText, Stroke, pos2, vec2};

use crate::notices::{self, parse_version};
use crate::screens::{controls, widgets};
use crate::{format, glyphs, motion, theme};

/// The versions listed; the window of the updates has them all.
const VERSIONS: usize = 8;
const HEADER_HEIGHT: f32 = 48.0;

/// A version in the news.
#[derive(Clone)]
struct Entry {
    version: String,
    /// `YYYY-MM-DD`
    date: String,
    notes: Notes,
}

#[derive(Default)]
pub struct News {
    entries: Vec<Entry>,
    /// The version whose notes are open.
    open: Option<usize>,
    /// The entries were read from the releases once.
    read: bool,
}

impl News {
    /// Reads the releases when they arrive.
    fn load(&mut self, ctx: &egui::Context) {
        if self.read {
            return;
        }
        let entries = source::entries(ctx);
        if !entries.is_empty() {
            self.read = true;
            self.entries = entries;
            self.open = Some(0);
        }
    }

    /// The panel, `height` tall with its own scroll, or as tall as its text. True when all the
    /// versions were asked for.
    pub fn show(&mut self, ui: &mut egui::Ui, t: &Translator, height: Option<f32>) -> bool {
        self.load(ui.ctx());
        let mut all = false;
        egui::Frame::new().fill(theme::PANEL).stroke(Stroke::new(1.0, theme::BORDER)).corner_radius(12).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            let (header, _) = ui.allocate_exact_size(vec2(ui.available_width(), HEADER_HEIGHT), egui::Sense::hover());
            let icon = egui::Rect::from_center_size(pos2(header.left() + 26.0, header.center().y), vec2(18.0, 18.0));
            widgets::paint_icon(ui.painter(), icon, glyphs::MEGAPHONE, theme::ACCENT);
            ui.painter().text(pos2(icon.right() + 9.0, header.center().y), Align2::LEFT_CENTER, t.text("news-title", None), theme::bold(16.0), theme::TEXT);
            ui.painter().hline(header.x_range(), header.bottom(), Stroke::new(1.0, theme::BORDER));
            let right = egui::UiBuilder::new().max_rect(header.shrink2(vec2(12.0, 0.0))).layout(egui::Layout::right_to_left(egui::Align::Center));
            all = controls::compact_button(&mut ui.new_child(right), &t.text("news-all", None), controls::Kind::Secondary, true).clicked();
            match height {
                Some(height) => {
                    let body = vec2(ui.available_width(), height - HEADER_HEIGHT - 2.0);
                    ui.allocate_ui(body, |ui| {
                        egui::ScrollArea::vertical().id_salt("news").auto_shrink([false, false]).max_height(body.y).show(ui, |ui| self.body(ui, t));
                    });
                }
                None => self.body(ui, t),
            }
        });
        all
    }

    fn body(&mut self, ui: &mut egui::Ui, t: &Translator) {
        egui::Frame::new().inner_margin(egui::Margin::symmetric(16, 14)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            for (i, notice) in notices::news().iter().enumerate() {
                if i > 0 {
                    ui.add_space(8.0);
                }
                announcement(ui, t, notice);
            }
            if ui.min_rect().height() > 1.0 {
                ui.add_space(14.0);
            }
            if self.entries.is_empty() {
                let key = if source::loading() { "news-loading" } else { "news-unavailable" };
                ui.label(RichText::new(t.text(key, None)).font(theme::regular(13.0)).color(theme::MUTED));
            }
            for i in 0..self.entries.len() {
                if i > 0 {
                    ui.add_space(6.0);
                }
                let open = self.open == Some(i);
                if version_row(ui, t, &self.entries[i], open, i == 0).clicked() {
                    self.open = if open { None } else { Some(i) };
                }
                if open {
                    egui::Frame::new().inner_margin(egui::Margin { left: 12, right: 12, top: 12, bottom: 10 }).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        self.entries[i].notes.items(ui);
                    });
                }
            }
        });
    }
}

/// An announcement of the project, with its link.
fn announcement(ui: &mut egui::Ui, t: &Translator, notice: &notices::Notice) {
    let color = notice.kind.color();
    egui::Frame::new()
        .fill(color.gamma_multiply(0.12))
        .stroke(Stroke::new(1.0, color.gamma_multiply(0.45)))
        .corner_radius(10)
        .inner_margin(egui::Margin::symmetric(14, 12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.add(egui::Label::new(RichText::new(notice.title.resolve(t)).font(theme::bold(14.0)).color(theme::TEXT)).wrap());
            if let Some(body) = &notice.body {
                ui.add(egui::Label::new(RichText::new(body.resolve(t)).font(theme::regular(13.0)).color(theme::MUTED)).wrap());
            }
            if let Some((label, notices::Action::Url(url))) = &notice.action {
                ui.add_space(4.0);
                if ui.link(RichText::new(label.resolve(t)).font(theme::bold(13.0))).clicked() {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(url));
                }
            }
        });
}

/// A version to open or close: its number, title and date.
fn version_row(ui: &mut egui::Ui, t: &Translator, entry: &Entry, open: bool, newest: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 42.0), egui::Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, open, &entry.version));
    let hover = motion::toward(ui.ctx(), response.id, response.hovered(), motion::HOVER);
    let p = ui.painter();
    p.rect_filled(rect, 8.0, motion::mix(theme::CARD, theme::HOVER, hover));
    let color = if newest { theme::ACCENT } else { theme::MUTED };
    let number = p.layout_no_wrap(entry.version.clone(), theme::bold(12.0), if newest { theme::TEXT } else { theme::MUTED });
    let pill = egui::Rect::from_min_size(pos2(rect.left() + 10.0, rect.center().y - 11.0), vec2(number.size().x + 16.0, 22.0));
    p.rect_filled(pill, 6.0, color.gamma_multiply(if newest { 0.45 } else { 0.18 }));
    p.galley(pill.center() - number.size() / 2.0, number, theme::TEXT);
    let date = if entry.date.is_empty() { String::new() } else { format::iso_date_medium(t, &entry.date) };
    let date = p.text(pos2(rect.right() - 12.0, rect.center().y), Align2::RIGHT_CENTER, date, theme::regular(12.0), theme::MUTED);
    let title = if entry.notes.title.is_empty() { t.text("changes-version", Some(&args([("version", entry.version.clone())]))) } else { entry.notes.title.clone() };
    let mut job = egui::text::LayoutJob::simple_singleline(title, theme::bold(13.5), theme::TEXT);
    job.wrap = egui::text::TextWrapping::truncate_at_width((date.left() - pill.right() - 24.0).max(0.0));
    let title = p.layout_job(job);
    p.galley(pos2(pill.right() + 12.0, rect.center().y - title.size().y / 2.0), title, theme::TEXT);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// On the desktop, the releases the updater has read.
#[cfg(not(target_arch = "wasm32"))]
mod source {
    use super::{Entry, Notes, VERSIONS, egui};
    use crate::updater::{self, Phase};

    pub fn entries(_: &egui::Context) -> Vec<Entry> {
        updater::read(|s| {
            let releases = s.releases.iter().filter(|r| !r.prerelease).take(VERSIONS);
            releases.map(|r| Entry { version: r.version.to_string(), date: r.date.clone(), notes: Notes::read(&r.notes) }).collect()
        })
    }

    pub fn loading() -> bool {
        updater::read(|s| matches!(s.phase, Phase::Checking))
    }
}

/// In the browser there is no updater: the releases are asked for once.
#[cfg(target_arch = "wasm32")]
mod source {
    use std::sync::{Mutex, OnceLock};

    use super::{Entry, Notes, VERSIONS, egui};

    #[derive(serde::Deserialize)]
    struct GhRelease {
        tag_name: String,
        body: Option<String>,
        published_at: Option<String>,
    }

    /// `None` until the answer comes.
    static ENTRIES: OnceLock<Mutex<Option<Vec<Entry>>>> = OnceLock::new();

    pub fn entries(ctx: &egui::Context) -> Vec<Entry> {
        let entries = ENTRIES.get_or_init(|| {
            let ctx = ctx.clone();
            let url = format!("https://api.github.com/repos/neofoot-app/neofoot/releases?per_page={VERSIONS}");
            ehttp::fetch(ehttp::Request::get(url), move |result| {
                let list: Vec<GhRelease> = result.ok().filter(|r| r.ok).and_then(|r| serde_json::from_slice(&r.bytes).ok()).unwrap_or_default();
                let entries = list.into_iter().map(|r| Entry {
                    version: r.tag_name.trim_start_matches('v').to_owned(),
                    date: r.published_at.unwrap_or_default().chars().take(10).collect(),
                    notes: Notes::read(&r.body.unwrap_or_default()),
                });
                if let Some(Ok(mut slot)) = ENTRIES.get().map(|e| e.lock()) {
                    *slot = Some(entries.collect());
                }
                ctx.request_repaint();
            });
            Mutex::new(None)
        });
        entries.lock().ok().and_then(|e| e.clone()).unwrap_or_default()
    }

    pub fn loading() -> bool {
        ENTRIES.get().and_then(|e| e.lock().ok().map(|e| e.is_none())).unwrap_or(true)
    }
}

/// A release's notes as the window shows them: its title and its items, each with the subject
/// it starts with ("Online: ..."), if any.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Notes {
    pub title: String,
    pub items: Vec<(String, String)>,
}

impl Notes {
    /// The longest beginning of an item taken as its subject.
    const LONGEST_TOPIC: usize = 48;

    pub fn read(notes: &str) -> Notes {
        let mut lines: Vec<String> = Vec::new();
        let mut title = String::new();
        // a line that is not an item goes on with the one before, until a blank line
        let mut going = false;
        for line in notes.lines() {
            let line = line.trim().replace("**", "").replace('`', "");
            let heading = line.starts_with('#');
            let text = line.trim_start_matches('#').trim();
            // GitHub's own list of pull requests, down to the end
            if text.starts_with("What's Changed") || text.starts_with("Full Changelog") {
                break;
            }
            if text.is_empty() {
                going = false;
            } else if let Some(item) = text.strip_prefix("- ").or_else(|| text.strip_prefix("* ")) {
                lines.push(item.trim().to_owned());
                going = true;
            } else if title.is_empty() && lines.is_empty() {
                title = text.to_owned();
            } else if going && !heading {
                let last = lines.last_mut().expect("an item is going on");
                last.push(' ');
                last.push_str(text);
            } else {
                lines.push(text.to_owned());
                going = !heading;
            }
        }
        let items = lines
            .into_iter()
            .map(|line| match line.split_once(": ") {
                Some((topic, text)) if topic.chars().count() <= Self::LONGEST_TOPIC => (topic.to_owned(), capitalized(text)),
                _ => (String::new(), line),
            })
            .collect();
        Notes { title: capitalized(without_version(&title)), items }
    }

    /// The items one under the other, a line between them.
    pub fn items(&self, ui: &mut egui::Ui) {
        ui.spacing_mut().item_spacing.y = 3.0;
        for (i, (topic, text)) in self.items.iter().enumerate() {
            if i > 0 {
                ui.add_space(8.0);
                let y = ui.cursor().top();
                ui.painter().hline(ui.max_rect().x_range(), y, Stroke::new(1.0, theme::BORDER.gamma_multiply(0.6)));
                ui.add_space(9.0);
            }
            if !topic.is_empty() {
                ui.add(egui::Label::new(egui::RichText::new(topic).font(theme::bold(13.0))).wrap());
            }
            if !text.is_empty() {
                ui.add(egui::Label::new(egui::RichText::new(text).font(theme::regular(13.0)).color(theme::MUTED)).wrap());
            }
        }
    }
}

/// "v0.3.0: new screens" and "feat: new screens (v0.3.0)" without the version, already on screen.
fn without_version(title: &str) -> &str {
    let mut title = title;
    if let Some((before, after)) = title.split_once(": ")
        && (parse_version(before).is_some() || ["feat", "fix", "chore"].contains(&before))
    {
        title = after;
    }
    match title.rsplit_once(" (") {
        Some((before, version)) if version.strip_suffix(')').and_then(parse_version).is_some() => before,
        _ => title,
    }
}

fn capitalized(text: &str) -> String {
    let mut chars = text.trim().chars();
    chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(topic: &str, text: &str) -> (String, String) {
        (topic.to_owned(), text.to_owned())
    }

    #[test]
    fn the_notes_are_read_by_subject() {
        let notes = Notes::read("v1.2.3: new screens\n\n- **Squad**: a new column,\n  with icons.\n- One more thing.\n\n**Full Changelog**: https://example.com/v1.2.2...v1.2.3");
        assert_eq!(notes, Notes { title: "New screens".into(), items: vec![item("Squad", "A new column, with icons."), item("", "One more thing.")] });
    }

    #[test]
    fn the_list_of_pull_requests_is_left_out() {
        assert_eq!(Notes::read("## What's Changed\n* A change by @someone in https://example.com/1\n\n**Full Changelog**: https://example.com"), Notes::default());
        assert_eq!(Notes::read(""), Notes::default());
    }

    #[test]
    fn the_title_loses_the_version() {
        assert_eq!(without_version("feat: updates and saves (v0.2.34)"), "updates and saves");
        assert_eq!(without_version("Goals (and more)"), "Goals (and more)");
    }
}
