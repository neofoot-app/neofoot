//! Not in the original: the news on the opening screen: the project's announcements (the feed of
//! `crate::notices`) and what changed in each version, read from the releases.

use neofoot_i18n::{Translator, args};
use eframe::egui::{self, Align2, RichText, Stroke, pos2, vec2};

use crate::notices::{self, parse_version};
use crate::screens::controls;
use crate::{format, motion, theme};

/// The versions listed; the window of the updates has them all.
const VERSIONS: usize = 8;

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

    /// The announcements and the versions, as wide as the room. True when all the versions were
    /// asked for.
    pub fn show(&mut self, ui: &mut egui::Ui, t: &Translator) -> bool {
        self.load(ui.ctx());
        ui.spacing_mut().item_spacing.y = 0.0;
        for notice in &notices::news() {
            announcement(ui, t, notice);
            ui.add_space(12.0);
        }
        if self.entries.is_empty() {
            let key = if source::loading() { "news-loading" } else { "news-unavailable" };
            ui.add_space(8.0);
            ui.label(RichText::new(t.text(key, None)).font(theme::regular(14.0)).color(theme::MUTED));
        }
        for i in 0..self.entries.len() {
            let open = self.open == Some(i);
            if version_row(ui, t, &self.entries[i], open, i == 0).clicked() {
                self.open = if open { None } else { Some(i) };
            }
            if open {
                ui.add_space(10.0);
                self.entries[i].notes.columns(ui);
                ui.add_space(22.0);
            }
            ui.painter().hline(ui.max_rect().x_range(), ui.cursor().top(), Stroke::new(1.0, theme::BORDER.gamma_multiply(0.7)));
        }
        ui.add_space(16.0);
        controls::compact_button(ui, &t.text("news-all", None), controls::Kind::Secondary, true).clicked()
    }
}

/// An announcement of the project, with its link.
fn announcement(ui: &mut egui::Ui, t: &Translator, notice: &notices::Notice) {
    let color = notice.kind.color();
    let frame = egui::Frame::new().fill(color.gamma_multiply(0.12)).corner_radius(8).inner_margin(egui::Margin { left: 20, right: 16, top: 14, bottom: 14 });
    let rect = frame
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.add(egui::Label::new(RichText::new(notice.title.resolve(t)).font(theme::bold(16.0)).color(theme::TEXT)).wrap());
            if let Some(body) = &notice.body {
                ui.add(egui::Label::new(RichText::new(body.resolve(t)).font(theme::regular(13.5)).color(theme::MUTED)).wrap());
            }
            if let Some((label, notices::Action::Url(url))) = &notice.action {
                ui.add_space(4.0);
                if ui.link(RichText::new(label.resolve(t)).font(theme::bold(13.0)).color(theme::TEXT_BLUE)).clicked() {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(url));
                }
            }
        })
        .response
        .rect;
    ui.painter().rect_filled(egui::Rect::from_min_size(rect.min, vec2(4.0, rect.height())), 2.0, color);
}

/// A version to open or close: its number, title and date.
fn version_row(ui: &mut egui::Ui, t: &Translator, entry: &Entry, open: bool, newest: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 56.0), egui::Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, open, &entry.version));
    let hover = motion::toward(ui.ctx(), response.id, response.hovered(), motion::HOVER);
    let p = ui.painter();
    let ink = motion::mix(if open { theme::TEXT } else { theme::MUTED }, theme::TEXT, hover);
    let number = p.layout_no_wrap(entry.version.clone(), theme::bold(13.0), theme::TEXT);
    let pill = egui::Rect::from_min_size(pos2(rect.left(), rect.center().y - 12.0), vec2(number.size().x + 18.0, 24.0));
    p.rect_filled(pill, 6.0, if newest { theme::ACCENT } else { theme::CARD });
    p.galley(pill.center() - number.size() / 2.0, number, theme::TEXT);
    let date = if entry.date.is_empty() { String::new() } else { format::iso_date_medium(t, &entry.date) };
    let date = p.text(pos2(rect.right(), rect.center().y), Align2::RIGHT_CENTER, date, theme::regular(13.0), theme::MUTED);
    let title = if entry.notes.title.is_empty() { t.text("changes-version", Some(&args([("version", entry.version.clone())]))) } else { entry.notes.title.clone() };
    let mut job = egui::text::LayoutJob::simple_singleline(title, theme::bold(if open { 17.0 } else { 14.0 }), ink);
    job.wrap = egui::text::TextWrapping::truncate_at_width((date.left() - pill.right() - 28.0).max(0.0));
    let title = p.layout_job(job);
    p.galley(pos2(pill.right() + 14.0, rect.center().y - title.size().y / 2.0), title, ink);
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

    /// The items in as many columns as the width takes, each in the shortest one so far.
    fn columns(&self, ui: &mut egui::Ui) {
        const GAP: f32 = 36.0;
        let count = ((ui.available_width() + GAP) / (360.0 + GAP)).floor().clamp(1.0, 4.0) as usize;
        let width = (ui.available_width() - GAP * (count as f32 - 1.0)) / count as f32;
        let origin = ui.cursor().min;
        let mut heights = vec![0.0_f32; count];
        for (topic, text) in &self.items {
            let column = (0..count).fold(0, |best, i| if heights[i] < heights[best] { i } else { best });
            for (part, font, color) in [(topic, theme::bold(14.0), theme::TEXT), (text, theme::regular(13.5), theme::MUTED)] {
                if part.is_empty() {
                    continue;
                }
                let galley = ui.painter().layout(part.clone(), font, color, width);
                let at = origin + vec2(column as f32 * (width + GAP), heights[column]);
                heights[column] += galley.size().y + 3.0;
                ui.painter().galley(at, galley, color);
            }
            heights[column] += 15.0;
        }
        let height = heights.iter().fold(0.0_f32, |a, &b| a.max(b));
        ui.allocate_exact_size(vec2(ui.available_width(), height), egui::Sense::hover());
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
