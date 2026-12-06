//! The LCSC source of the import window: LCSC's catalogue searched online through
//! EasyEDA Pro, parts fetched (and cached) for previews and import. Desktop only.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use easyeda::api::{Client, Hit, Page};
use easyeda::cache::Cache;
use easyeda::{Fetched, Imported};
use egui::RichText;
use view::LibraryDoc;
use view::item::Item;
use web_time::{Duration, Instant};

use crate::background::{self, Job};
use crate::fields::{self, hint};
use crate::nav_list;
use crate::preview::{Empty, Preview};
use crate::theme;

/// Results per page.
const PAGE_SIZE: u32 = 50;
/// The pause in typing after which the search runs.
const DEBOUNCE: Duration = Duration::from_millis(400);
/// Height of the preview boxes under the picks.
const PREVIEW_HEIGHT: f32 = 180.0;
/// Height of the names over the preview boxes.
const CAPTION_HEIGHT: f32 = 18.0;

/// A query and a page (from 1).
type SearchKey = (String, u32);

/// Parts fetched for the import, with those that failed.
pub struct Fetch {
    pub parts: Vec<Fetched>,
    pub errors: Vec<String>,
}

/// The previewed part, converted, shown from a scratch library.
#[derive(Default)]
struct Previews {
    /// The code `doc` holds.
    shown: Option<String>,
    doc: Option<LibraryDoc>,
    symbol: Option<Item>,
    footprint: Option<Item>,
    /// Why there is nothing to show (fetch or conversion failed).
    error: Option<String>,
    /// The conversion's warnings.
    warnings: Vec<String>,
    symbol_view: Preview,
    footprint_view: Preview,
}

pub struct LcscImport {
    client: Arc<Client>,
    cache: Arc<Cache>,
    query: String,
    /// When the query was last edited (the search runs after a pause).
    edited: Option<Instant>,
    /// What the results show (or are being searched for).
    searched: Option<SearchKey>,
    search: Option<(SearchKey, Job<Result<Page, String>>)>,
    page: Page,
    page_no: u32,
    error: Option<String>,
    /// The selected result or pick (its code): the previews show it.
    selected: Option<String>,
    picks: Vec<Hit>,
    /// A part being fetched for the preview.
    fetching: Option<(String, Job<Result<Fetched, String>>)>,
    /// Fetched parts (or why not), by code.
    fetched: BTreeMap<String, Result<Fetched, String>>,
    previews: Previews,
    /// The picks being fetched for the import, into the target library.
    importing: Option<(Option<u64>, Job<Fetch>)>,
}

/// The search field.
fn search_id() -> egui::Id {
    egui::Id::unique("lcsc_search")
}

/// Short form of JLCPCB's part class ("Basic Part" → "Basic").
fn class_label(class: &str) -> &str {
    class.trim().strip_suffix(" Part").unwrap_or(class.trim())
}

impl Default for LcscImport {
    fn default() -> Self {
        let dir = crate::settings::config_dir().unwrap_or_else(std::env::temp_dir).join("easyeda");
        LcscImport::new(Client::default(), dir)
    }
}

impl LcscImport {
    pub fn new(client: Client, cache: PathBuf) -> Self {
        LcscImport {
            client: Arc::new(client),
            cache: Arc::new(Cache::new(cache)),
            query: String::new(),
            edited: None,
            searched: None,
            search: None,
            page: Page::default(),
            page_no: 1,
            error: None,
            selected: None,
            picks: Vec::new(),
            fetching: None,
            fetched: BTreeMap::new(),
            previews: Previews::default(),
            importing: None,
        }
    }

    /// Search for `query` right away (startup automation).
    pub fn set_query(&mut self, query: &str) {
        self.query = query.to_string();
        self.edited = None;
        self.start_search((query.trim().to_string(), 1));
    }

    /// Drop the converted preview (the window closed).
    pub fn forget_previews(&mut self) {
        self.previews.shown = None;
        self.previews.doc = None;
    }

    fn start_search(&mut self, key: SearchKey) {
        self.searched = Some(key.clone());
        self.error = None;
        if key.0.is_empty() {
            self.search = None;
            self.page = Page::default();
            return;
        }
        let client = self.client.clone();
        let (q, page) = key.clone();
        let job = background::spawn(move || client.search(&q, page, PAGE_SIZE).map_err(|e| e.to_string()));
        self.search = Some((key, job));
    }

    /// Collect finished jobs; returns the fetched import when it is done.
    pub fn poll(&mut self, ctx: &egui::Context) -> Option<(Option<u64>, Fetch)> {
        if self.search.as_ref().is_some_and(|(_, j)| j.is_finished()) {
            let (key, job) = self.search.take().unwrap();
            if self.searched.as_ref() == Some(&key) {
                match job.join() {
                    Ok(Ok(page)) => {
                        self.page = page;
                        self.page_no = key.1;
                    }
                    Ok(Err(e)) => self.error = Some(e),
                    Err(_) => self.error = Some("the search failed".into()),
                }
            }
        }
        if self.fetching.as_ref().is_some_and(|(_, j)| j.is_finished()) {
            let (code, job) = self.fetching.take().unwrap();
            let r = job.join().unwrap_or_else(|_| Err("the download failed".into()));
            self.fetched.insert(code, r);
        }
        // The selected part is fetched (one at a time) for its preview.
        if self.fetching.is_none()
            && let Some(code) = &self.selected
            && !self.fetched.contains_key(code)
        {
            let (client, cache, c) = (self.client.clone(), self.cache.clone(), code.clone());
            let job = background::spawn(move || cache.fetch(&client, &c).map_err(|e| e.to_string()));
            self.fetching = Some((code.clone(), job));
        }
        let mut done = None;
        if self.importing.as_ref().is_some_and(|(_, j)| j.is_finished()) {
            let (target, job) = self.importing.take().unwrap();
            let fetch =
                job.join().unwrap_or_else(|_| Fetch { parts: Vec::new(), errors: vec!["the download failed".into()] });
            // Fetched for the import: also previewable now.
            for f in &fetch.parts {
                self.fetched.insert(f.code.clone(), Ok(f.clone()));
            }
            done = Some((target, fetch));
        }
        if self.search.is_some() || self.fetching.is_some() || self.importing.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        done
    }

    /// The parts picked, fetched (and cached) in the background.
    fn start_import(&mut self, target: Option<u64>) {
        let codes: Vec<String> = self.picks.iter().map(|h| h.code.clone()).collect();
        let (client, cache) = (self.client.clone(), self.cache.clone());
        let job = background::spawn(move || {
            let mut out = Fetch { parts: Vec::new(), errors: Vec::new() };
            for code in codes {
                match cache.fetch(&client, &code) {
                    Ok(f) => out.parts.push(f),
                    Err(e) => out.errors.push(format!("{code}: {e}")),
                }
            }
            out
        });
        self.importing = Some((target, job));
    }

    /// Clear the picks after an import (the application shows the result).
    pub fn finish(&mut self) {
        self.picks.clear();
    }

    fn pick(&mut self, hit: &Hit) {
        if !self.picks.iter().any(|p| p.code == hit.code) {
            self.picks.push(hit.clone());
        }
    }

    /// Convert the previewed part when the selection or what was fetched changed.
    fn update_previews(&mut self) {
        let p = &mut self.previews;
        let code = self.selected.clone();
        let fetched = code.as_ref().and_then(|c| self.fetched.get(c));
        // Waiting for the fetch: nothing to convert yet.
        let key = code.clone().filter(|_| fetched.is_some());
        if p.doc.is_some() && p.shown == key {
            return;
        }
        let mut lib = model::Library::new("LCSC preview");
        p.symbol = None;
        p.footprint = None;
        p.error = None;
        p.warnings.clear();
        match fetched {
            Some(Ok(f)) => {
                let Imported { symbols, footprints, warnings, errors, .. } = easyeda::import(std::slice::from_ref(f));
                p.error = errors.into_iter().next();
                p.warnings = warnings;
                if let Some(s) = symbols.into_iter().next() {
                    p.symbol = Some(Item::Symbol(s.id));
                    lib.symbols.insert(s);
                }
                if let Some(fp) = footprints.into_iter().next() {
                    p.footprint = Some(Item::Footprint(fp.id));
                    lib.footprints.insert(fp);
                }
            }
            Some(Err(e)) => p.error = Some(e.clone()),
            None => {}
        }
        p.doc = Some(LibraryDoc::new(lib));
        p.symbol_view.invalidate();
        p.footprint_view.invalidate();
        p.shown = key;
    }

    /// The source's part of the window; `target` is the library imported into.
    pub fn contents(
        &mut self,
        ui: &mut egui::Ui,
        libraries: &[(u64, String)],
        target: &mut Option<u64>,
    ) -> Option<crate::kicad_import::ImportAction> {
        ui.horizontal_wrapped(|ui| {
            let text = "LCSC's catalogue, with symbols and footprints from EasyEDA's library, searched online.";
            ui.label(RichText::new(text).color(theme::text_dim()));
        });
        ui.separator();

        let bottom_height = ui.spacing().interact_size.y + 3.0 * ui.spacing().item_spacing.y + 6.0;
        let height = (ui.available_height() - bottom_height).max(PREVIEW_HEIGHT + 120.0);
        let size = egui::vec2(ui.available_width(), height);
        ui.allocate_ui_with_layout(size, egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.set_min_height(height);
            ui.columns(2, |cols| {
                self.search_ui(&mut cols[0]);
                self.selection_ui(&mut cols[1]);
            });
        });
        ui.separator();

        ui.horizontal_wrapped(|ui| {
            ui.label("Import into");
            let mut options: Vec<(Option<u64>, String)> = vec![(None, "New library".into())];
            options.extend(libraries.iter().map(|(k, n)| (Some(*k), n.clone())));
            if target.is_some_and(|t| !libraries.iter().any(|l| l.0 == t)) {
                *target = None;
            }
            if let Some(t) = fields::combo(ui, "lcsc_target", target, &options) {
                *target = t;
            }
            let n = self.picks.len();
            if self.importing.is_some() {
                ui.spinner();
                ui.label(RichText::new(format!("Fetching {n} part(s)…")).color(theme::text_dim()));
            } else {
                let label = format!("Import {n} part{}", if n == 1 { "" } else { "s" });
                if ui.add_enabled(n > 0, egui::Button::new(RichText::new(label).strong())).clicked() {
                    self.start_import(*target);
                }
                if n > 0 && ui.button("Clear").clicked() {
                    self.picks.clear();
                }
            }
        });
        None
    }

    fn search_ui(&mut self, ui: &mut egui::Ui) {
        let field_keys = nav_list::field_keys(ui, search_id());
        let hint_text = "Search LCSC, e.g. \"ne555\", \"0603 10k\", or a part number: \"C25804\"";
        let r = fields::search_field(ui, &mut self.query, |e| e.id(search_id()).hint_text(hint_text));
        let key = (self.query.trim().to_string(), 1);
        if r.changed() {
            self.edited = Some(Instant::now());
        }
        let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let due = self.edited.is_some_and(|t| t.elapsed() >= DEBOUNCE);
        if self.edited.is_some() && !due {
            ui.ctx().request_repaint_after(DEBOUNCE);
        }
        if (due || enter) && self.searched.as_ref().map(|s| &s.0) != Some(&key.0) {
            self.edited = None;
            self.start_search(key);
        } else if due {
            self.edited = None;
        }

        // Status: searching, failed, or what was found, with the pages.
        ui.horizontal(|ui| {
            if self.search.is_some() {
                ui.spinner();
                ui.label(RichText::new("Searching…").color(theme::text_dim()));
            } else if let Some(e) = &self.error {
                ui.label(RichText::new(e).color(theme::warn()));
            } else if self.searched.as_ref().is_some_and(|s| !s.0.is_empty()) {
                let total = self.page.total.max(self.page.hits.len());
                let text = match total {
                    0 => "No parts found".to_string(),
                    1 => "1 part".to_string(),
                    n => format!("{n} parts"),
                };
                ui.label(RichText::new(text).color(theme::text_dim()));
            }
            let pages = self.page.pages.max(1) as u32;
            if pages > 1 && self.search.is_none() {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let q = self.searched.as_ref().map(|s| s.0.clone()).unwrap_or_default();
                    let mut go = None;
                    if ui.add_enabled(self.page_no < pages, egui::Button::new("Next")).clicked() {
                        go = Some(self.page_no + 1);
                    }
                    ui.label(format!("Page {} of {pages}", self.page_no));
                    if ui.add_enabled(self.page_no > 1, egui::Button::new("Previous")).clicked() {
                        go = Some(self.page_no - 1);
                    }
                    if let Some(p) = go {
                        self.start_search((q, p));
                    }
                });
            }
        });

        let hits = &self.page.hits;
        let selected = hits.iter().position(|h| self.selected.as_ref() == Some(&h.code));
        let mut add = None;
        const MARGIN: i8 = 2;
        let height = ui.available_height() - 2.0 * f32::from(MARGIN);
        let out = egui::Frame::NONE
            .fill(theme::panel_dark())
            .corner_radius(4)
            .inner_margin(egui::Margin::same(MARGIN))
            .show(ui, |ui| {
                ui.set_min_height(height);
                nav_list::show(
                    ui,
                    egui::Id::unique("lcsc_results"),
                    hits.len(),
                    selected,
                    height,
                    false,
                    field_keys,
                    |ui, i| {
                        let h = &hits[i];
                        if ui.button("Add").clicked() {
                            add = Some(i);
                        }
                        hit_row(ui, h);
                    },
                )
            })
            .inner;
        if out.escape {
            ui.memory_mut(|m| m.request_focus(search_id()));
        }
        if let Some(i) = out.select {
            self.selected = Some(self.page.hits[i].code.clone());
        }
        if let Some(i) = out.activate.or(add) {
            let hit = self.page.hits[i].clone();
            self.pick(&hit);
        }
    }

    /// The picks above the preview strip.
    fn selection_ui(&mut self, ui: &mut egui::Ui) {
        let list_height = ui.available_height() - PREVIEW_HEIGHT - CAPTION_HEIGHT - 2.0 * ui.spacing().item_spacing.y;
        ui.allocate_ui(egui::vec2(ui.available_width(), list_height), |ui| {
            ui.set_min_height(list_height);
            self.picks_ui(ui);
        });
        self.preview_ui(ui);
    }

    fn picks_ui(&mut self, ui: &mut egui::Ui) {
        fields::section(ui, "To import", None);
        if self.picks.is_empty() {
            hint(ui, "Add parts: each becomes a part with its symbol and footprint.");
            return;
        }
        let mut remove = None;
        egui::ScrollArea::vertical()
            .id_salt("lcsc_picks")
            .max_height(ui.available_height())
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (i, h) in self.picks.iter().enumerate() {
                    ui.horizontal(|ui| {
                        if ui.button("Remove").clicked() {
                            remove = Some(i);
                        }
                        let is_selected = self.selected.as_ref() == Some(&h.code);
                        let text = format!("{}  {}", h.code, h.title);
                        let b = egui::Button::selectable(is_selected, text).truncate();
                        if ui.add(b).on_hover_text(&h.description).clicked() {
                            self.selected = Some(h.code.clone());
                        }
                        nav_list::dim(ui, &detail(h));
                    });
                }
            });
        if let Some(i) = remove {
            self.picks.remove(i);
        }
    }

    /// Symbol and footprint of the selected part side by side.
    fn preview_ui(&mut self, ui: &mut egui::Ui) {
        self.update_previews();
        let loading = self.selected.is_some() && self.previews.shown.is_none();
        let p = &mut self.previews;
        let Some(doc) = &p.doc else { return };
        let gap = ui.spacing().item_spacing.x;
        let size = egui::vec2(((ui.available_width() - gap) / 2.0).max(60.0), PREVIEW_HEIGHT);
        ui.allocate_ui(egui::vec2(ui.available_width(), CAPTION_HEIGHT), |ui| {
            ui.set_min_height(CAPTION_HEIGHT);
            ui.horizontal(|ui| {
                if loading {
                    ui.spinner();
                    ui.label(RichText::new("Fetching…").color(theme::text_dim()));
                } else if let Some(w) = p.warnings.first() {
                    let more = p.warnings.len() - 1;
                    let text = if more > 0 { format!("{w} (+{more})") } else { w.clone() };
                    ui.add(egui::Label::new(RichText::new(text).color(theme::warn())).truncate())
                        .on_hover_text(p.warnings.join("\n"));
                }
            });
        });
        let (symbol_hint, footprint_hint) = match (&p.shown, loading) {
            (_, true) => ("", ""),
            (None, _) => ("Click a search result or a pick to preview it", ""),
            (Some(_), _) => ("No symbol", "No footprint"),
        };
        let empty = |hint| p.error.as_deref().map_or(Empty::Hint(hint), Empty::Error);
        let (symbol_empty, footprint_empty) = (empty(symbol_hint), empty(footprint_hint));
        ui.horizontal(|ui| {
            p.symbol_view.ui(ui, &doc.doc, p.symbol, size, symbol_empty);
            p.footprint_view.ui(ui, &doc.doc, p.footprint, size, footprint_empty);
        });
    }
}

/// A search result's row: code, title, package, manufacturer and JLCPCB's class.
fn hit_row(ui: &mut egui::Ui, h: &Hit) {
    nav_list::dim(ui, &h.code);
    let class = class_label(&h.class);
    if !class.is_empty() {
        let color = if class == "Extended" { theme::text_dim() } else { theme::success() };
        ui.add(egui::Label::new(RichText::new(class).small().color(color)).selectable(false));
    }
    let title = ui.add(egui::Label::new(&h.title).truncate().selectable(false));
    let tip = [&h.manufacturer, &h.package, &h.description]
        .iter()
        .filter(|s| !s.is_empty())
        .map(|s| s.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    if !tip.is_empty() {
        title.on_hover_text(tip);
    }
    nav_list::dim(ui, &detail(h));
}

/// Package and manufacturer of a part.
fn detail(h: &Hit) -> String {
    [&h.package, &h.manufacturer].iter().filter(|s| !s.is_empty()).map(|s| s.as_str()).collect::<Vec<_>>().join(" · ")
}

#[cfg(test)]
mod tests {
    use super::class_label;

    #[test]
    fn classes_are_shortened() {
        assert_eq!(class_label("Basic Part"), "Basic");
        assert_eq!(class_label("Extended Part"), "Extended");
        assert_eq!(class_label(""), "");
    }
}
