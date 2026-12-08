//! The Files panel of the browser build: a tree of the browser's storage (`model::fs`),
//! where folders are made, renamed and deleted, files come in (Upload, or dropped from
//! the computer onto a folder, folders with what's in them) and go out (Download, a
//! folder as a `.zip`).
//!
//! The logic is plain functions over `model::fs` (tested on the desktop, where it is the
//! real file system); the panel and the transfers exist in the browser only.

use std::path::{Component, Path, PathBuf};

use view::tree::Node;

use crate::file_browser;
use crate::file_dialog::Kind;
use crate::project_panel::path_hash;

/// What a tree row is.
#[derive(Clone, Debug, PartialEq)]
pub struct Info {
    pub path: PathBuf,
    pub kind: Entry,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Entry {
    Folder,
    /// A project folder (opening it opens the project).
    Project,
    /// A file and its size in bytes.
    File(u64),
}

pub type TreeNode = Node<u64, Info>;

/// The node of `path` in the tree.
pub fn node_id(path: &Path) -> u64 {
    path_hash(path)
}

/// The tree of `root`'s entries (hidden ones left out; folders first, by name). Folders
/// list their entries when `expanded` says so, and a level more (so the tree knows they
/// have any).
pub fn tree(root: &Path, expanded: &dyn Fn(u64) -> bool) -> Vec<TreeNode> {
    fn level(dir: &Path, expanded: &dyn Fn(u64) -> bool, deeper: bool) -> Vec<TreeNode> {
        file_browser::rows(dir, Kind::PickFile, &[])
            .into_iter()
            .map(|row| {
                let id = node_id(&row.path);
                let kind = if row.project {
                    Entry::Project
                } else if row.folder {
                    Entry::Folder
                } else {
                    Entry::File(model::fs::read(&row.path).map_or(0, |d| d.len() as u64))
                };
                let children = if row.folder && deeper { level(&row.path, expanded, expanded(id)) } else { Vec::new() };
                Node::new(id, row.name, Info { path: row.path, kind }).with_children(children)
            })
            .collect()
    }
    level(root, expanded, true)
}

/// `1.2 kB` and the like.
pub fn size_text(bytes: u64) -> String {
    match bytes {
        0..1000 => format!("{bytes} B"),
        1000..1_000_000 => format!("{:.1} kB", bytes as f64 / 1e3),
        _ => format!("{:.1} MB", bytes as f64 / 1e6),
    }
}

/// The folder something dropped on (or uploaded to) `path` goes into: a folder itself,
/// else the file's folder.
pub fn folder_of(path: &Path) -> PathBuf {
    if model::fs::is_dir(path) {
        path.to_path_buf()
    } else {
        path.parent().map_or(PathBuf::from("/"), Path::to_path_buf)
    }
}

/// Why `name` can't name an entry of `dir` (`current`: the entry renamed).
pub fn name_issue(dir: &Path, name: &str, current: Option<&Path>) -> Option<String> {
    let name = name.trim();
    if name.is_empty() {
        return Some("A name is needed".into());
    }
    if name.contains(['/', '\\']) || name == "." || name == ".." {
        return Some("A name can't contain / or \\, or be . or ..".into());
    }
    let path = dir.join(name);
    if Some(path.as_path()) != current && model::fs::exists(&path) {
        return Some(format!("{name} is already there"));
    }
    None
}

/// A path below a top folder, and its content (`None`: a folder).
type Below = (PathBuf, Option<Vec<u8>>);

/// Puts what came from the computer into `dir`: files by name, a folder's files and
/// (empty) folders as `Folder/sub/file` (`None`: a folder). Nothing replaces what is
/// there: a file or top folder whose name is taken becomes `name 2`. A loose `.zip` is
/// unpacked (as the file dialog's Upload does). Only plain relative paths (no `..`).
/// Returns what was added at the top of `dir`.
pub fn add_entries(dir: &Path, entries: Vec<(String, Option<Vec<u8>>)>) -> Result<Vec<PathBuf>, String> {
    let mut loose = Vec::new();
    // Each top folder, with its entries below it.
    let mut folders: Vec<(String, Vec<Below>)> = Vec::new();
    for (name, data) in entries {
        let path = Path::new(&name);
        if !path.components().all(|c| matches!(c, Component::Normal(_))) {
            continue;
        }
        let mut parts = path.components();
        let Some(top) = parts.next().map(|c| c.as_os_str().to_string_lossy().into_owned()) else { continue };
        let rest = parts.as_path().to_path_buf();
        match (rest.as_os_str().is_empty(), data) {
            (true, Some(data)) => loose.push((top, data)),
            (rest_empty, data) => {
                let below = if rest_empty { None } else { Some((rest, data)) };
                match folders.iter_mut().find(|(t, _)| *t == top) {
                    Some((_, list)) => list.extend(below),
                    None => folders.push((top, below.into_iter().collect())),
                }
            }
        }
    }
    let mut added = file_browser::add_uploads(dir, loose)?;
    for (top, below) in folders {
        let target = file_browser::unused(&dir.join(&top));
        model::fs::create_dir_all(&target).map_err(|e| format!("{top}: {e}"))?;
        for (path, data) in below {
            let path = target.join(path);
            let folder = if data.is_some() { path.parent().map(Path::to_path_buf) } else { Some(path.clone()) };
            if let Some(folder) = folder {
                model::fs::create_dir_all(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
            }
            if let Some(data) = data {
                model::fs::write(&path, data).map_err(|e| format!("{}: {e}", path.display()))?;
            }
        }
        added.push(target);
    }
    Ok(added)
}

/// What the panel asks the app (or itself) to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    OpenProject(PathBuf),
    ImportKicad(PathBuf),
    /// A new folder in this one (asks for its name).
    NewFolder(PathBuf),
    Rename(PathBuf),
    Delete(PathBuf),
    /// Files (`false`) or a folder (`true`) from the computer into this folder.
    Upload(PathBuf, bool),
    Download(PathBuf),
}

/// A context menu line: a label and what it does, or a separator (`None`).
pub type MenuEntry = Option<(&'static str, Act)>;

/// The context menu of an entry (the root `/` for the tree's empty space).
pub fn menu(path: &Path, kind: Entry) -> Vec<MenuEntry> {
    let p = || path.to_path_buf();
    let mut entries = Vec::new();
    match kind {
        Entry::Project => entries.extend([Some(("Open project", Act::OpenProject(p()))), None]),
        Entry::File(_) if path.extension().is_some_and(|e| e == "kicad_pro") => {
            entries.extend([Some(("Import KiCad project", Act::ImportKicad(p()))), None])
        }
        _ => {}
    }
    if !matches!(kind, Entry::File(_)) {
        entries.extend([
            Some(("New folder…", Act::NewFolder(p()))),
            Some(("Upload files…", Act::Upload(p(), false))),
            Some(("Upload folder…", Act::Upload(p(), true))),
        ]);
    }
    if path.parent().is_some() {
        let download = if matches!(kind, Entry::File(_)) { "Download" } else { "Download as .zip" };
        entries.extend([
            Some((download, Act::Download(p()))),
            None,
            Some(("Rename…", Act::Rename(p()))),
            Some(("Delete…", Act::Delete(p()))),
        ]);
    }
    if entries.last().is_some_and(Option::is_none) {
        entries.pop();
    }
    entries
}

#[cfg(target_arch = "wasm32")]
pub use panel::FilesPanel;

#[cfg(target_arch = "wasm32")]
mod panel {
    use std::path::{Path, PathBuf};

    use egui::{Color32, Sense, Ui, vec2};
    use view::tree::{Row, TreeState};

    use super::{Act, Entry, Info, TreeNode, add_entries, folder_of, menu, node_id, size_text, tree};
    use crate::icons::{self, Icon};
    use crate::project_panel::{chevron_paint, header_button, icon_color};
    use crate::theme;
    use crate::web::{Incoming, Received};

    const ROW: f32 = 22.0;
    const INDENT: f32 = 16.0;

    /// Files on their way in, and the folder they go to.
    struct Transfer {
        to: PathBuf,
        files: Incoming,
    }

    #[derive(Default)]
    pub struct FilesPanel {
        state: TreeState<u64>,
        transfers: Vec<Transfer>,
        /// What the last transfer or download did.
        message: Option<String>,
        /// The tree's area and its rows (folder of each) last frame, for drops.
        area: Option<egui::Rect>,
        rows: Vec<(egui::Rect, PathBuf)>,
    }

    impl FilesPanel {
        /// The folder the header's buttons act on: the selected one (a file's folder),
        /// else the root.
        fn target(&self, roots: &[TreeNode]) -> PathBuf {
            fn find(nodes: &[TreeNode], id: u64) -> Option<&TreeNode> {
                nodes.iter().find_map(|n| if n.id == id { Some(n) } else { find(&n.children, id) })
            }
            self.state.selected.and_then(|s| find(roots, s)).map_or(PathBuf::from("/"), |n| folder_of(&n.data.path))
        }

        fn roots(&self) -> Vec<TreeNode> {
            tree(Path::new("/"), &|id| self.state.is_expanded(id))
        }

        /// Header buttons, right to left after the hide button: collapse all, upload,
        /// new folder.
        pub fn header_ui(&mut self, ui: &mut Ui) -> Option<Act> {
            let mut act = None;
            if header_button(ui, Icon::CollapseAll, "Collapse all", false).clicked() {
                self.state.collapse_all();
            }
            let target = self.target(&self.roots());
            let shown = target.display().to_string();
            let upload = header_button(ui, Icon::Upload, &format!("Upload files or a folder into {shown}"), false);
            egui::Popup::menu(&upload).show(|ui| {
                ui.set_min_width(140.0);
                if ui.button("Files…").clicked() {
                    act = Some(Act::Upload(target.clone(), false));
                }
                if ui.button("Folder…").clicked() {
                    act = Some(Act::Upload(target.clone(), true));
                }
            });
            if header_button(ui, Icon::NewFolder, &format!("New folder in {shown}"), false).clicked() {
                act = Some(Act::NewFolder(target));
            }
            act
        }

        /// Starts a transfer from the computer into `to`.
        pub fn upload(&mut self, to: PathBuf, folder: bool) {
            self.transfers.push(Transfer { to, files: crate::web::pick_files(folder) });
        }

        pub fn download(&mut self, path: &Path) {
            match crate::file_browser::download(path) {
                Ok((name, data)) => crate::web::download(&name, &data),
                Err(e) => self.message = Some(format!("Download failed: {e}")),
            }
        }

        /// Selects and shows `path` (a new or renamed entry).
        pub fn reveal(&mut self, path: &Path) {
            let mut at = path.parent();
            while let Some(p) = at {
                self.state.set_expanded(node_id(p), true);
                at = p.parent();
            }
            self.state.select(node_id(path));
        }

        /// Each frame: files that arrived go where they were sent; a drop onto the panel
        /// (while it's `shown`) goes to the folder under it.
        pub fn receive(&mut self, shown: bool) {
            if let Some((pos, files)) = crate::web::take_drop() {
                // Dropped elsewhere: not for this panel.
                if let Some(to) = self.drop_target(pos).filter(|_| shown) {
                    self.transfers.push(Transfer { to, files });
                }
            }
            let mut i = 0;
            while i < self.transfers.len() {
                let t = &self.transfers[i];
                let Some(received) = t.files.borrow_mut().take() else {
                    i += 1;
                    continue;
                };
                let t = self.transfers.remove(i);
                self.message = match received {
                    Received::Files(entries) if entries.is_empty() => None,
                    Received::Files(entries) => match add_entries(&t.to, entries) {
                        Ok(added) => {
                            if let Some(last) = added.last() {
                                self.reveal(last);
                            }
                            let names: Vec<_> =
                                added.iter().filter_map(|p| p.file_name()).map(|n| n.to_string_lossy()).collect();
                            Some(format!("Added {} to {}", names.join(", "), t.to.display()))
                        }
                        Err(e) => Some(format!("Upload failed: {e}")),
                    },
                    Received::Failed(e) => Some(format!("Upload failed: {e}")),
                };
            }
        }

        /// The folder a drop at `pos` goes to: the folder row under it, a file's folder,
        /// the root below the rows; `None` outside the tree.
        fn drop_target(&self, pos: egui::Pos2) -> Option<PathBuf> {
            if !self.area?.contains(pos) {
                return None;
            }
            Some(self.rows.iter().find(|(r, _)| r.contains(pos)).map_or(PathBuf::from("/"), |(_, p)| p.clone()))
        }

        /// The tree. Returns what the user asked for.
        pub fn ui(&mut self, ui: &mut Ui) -> Option<Act> {
            let mut act = None;
            let roots = self.roots();
            let rows = self.state.rows(&roots);
            let width = ui.available_width();
            let hint = 3.0 * ROW;
            let height = (rows.len() as f32 * ROW + hint).max(ui.available_height());
            let (area, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
            let empty = ui.interact(area, crate::ids::unique("files_empty"), Sense::click());
            empty.context_menu(|ui| act = menu_ui(ui, menu(Path::new("/"), Entry::Folder)).or(act.take()));

            // Files dragged from the computer: the folder they'd go to is outlined.
            let dragging = ui.input(|i| !i.raw.hovered_files.is_empty());
            let over = crate::web::drag_position().filter(|_| dragging).and_then(|p| self.drop_target(p));

            self.area = Some(area);
            self.rows.clear();
            let clip = ui.clip_rect();
            for (i, row) in rows.iter().enumerate() {
                let rect = egui::Rect::from_min_size(area.min + vec2(0.0, i as f32 * ROW), vec2(width, ROW));
                self.rows.push((rect, folder_of(&row.node.data.path)));
                if !clip.intersects(rect) {
                    continue;
                }
                let target = over.as_ref().is_some_and(|o| *o == row.node.data.path);
                if let Some(a) = self.row_ui(ui, rect, row, target) {
                    act = Some(a);
                }
            }
            let bottom = area.top() + rows.len() as f32 * ROW;
            // Under the rows, so they never move: what's going on, or how files come in.
            let text = if !self.transfers.is_empty() {
                "Uploading…".to_string()
            } else if let Some(m) = &self.message {
                m.clone()
            } else {
                let empty = if rows.is_empty() { "Nothing stored yet. " } else { "" };
                format!("{empty}Drop files or folders onto a folder to add them.")
            };
            let hint = ui.painter().layout(text, egui::FontId::proportional(11.5), theme::text_dim(), width - 12.0);
            ui.painter().galley(egui::pos2(area.left() + 6.0, bottom + 8.0), hint, theme::text_dim());
            if over.as_deref() == Some(Path::new("/")) {
                let stroke = egui::Stroke::new(1.5, theme::accent());
                ui.painter().rect_stroke(area.shrink(1.0), 4.0, stroke, egui::StrokeKind::Inside);
            }
            act
        }

        fn row_ui(&mut self, ui: &mut Ui, rect: egui::Rect, row: &Row<u64, Info>, target: bool) -> Option<Act> {
            let mut act = None;
            let node = row.node;
            let info = &node.data;
            let r = ui.interact(rect, crate::ids::unique("files_row").with(node.id), Sense::click());
            let selected = self.state.selected == Some(node.id);
            let painter = ui.painter_at(rect);
            let visuals = ui.visuals();
            if selected {
                painter.rect_filled(rect, 4.0, visuals.selection.bg_fill);
            } else if r.hovered() {
                painter.rect_filled(rect, 4.0, visuals.widgets.hovered.weak_bg_fill);
            }
            if target {
                let stroke = egui::Stroke::new(1.5, theme::accent());
                painter.rect_stroke(rect.shrink(1.0), 4.0, stroke, egui::StrokeKind::Inside);
            }
            let mut x = rect.left() + 4.0 + row.depth as f32 * INDENT;
            let chevron = egui::Rect::from_center_size(egui::pos2(x + 7.0, rect.center().y), vec2(14.0, 14.0));
            if row.expandable {
                chevron_paint(&painter, chevron, row.expanded, theme::text_dim());
            }
            x += 16.0;
            let icon = match info.kind {
                Entry::Project => Icon::Project,
                Entry::Folder => Icon::Folder,
                Entry::File(_) => Icon::File,
            };
            let icon_rect = egui::Rect::from_center_size(egui::pos2(x + 8.0, rect.center().y), vec2(15.0, 15.0));
            let color = if icon == Icon::Project { icon_color(Icon::Board) } else { theme::text_dim() };
            icons::paint(&painter, icon_rect, icon, color);
            x += 21.0;
            let galley =
                painter.layout_no_wrap(node.label.clone(), egui::FontId::proportional(13.0), visuals.text_color());
            let label_w = galley.size().x;
            painter.galley(egui::pos2(x, rect.center().y - galley.size().y / 2.0), galley, Color32::PLACEHOLDER);
            if let Entry::File(size) = info.kind {
                let detail_x = x + label_w + 8.0;
                if rect.right() - 4.0 - detail_x > 40.0 {
                    painter.text(
                        egui::pos2(detail_x, rect.center().y),
                        egui::Align2::LEFT_CENTER,
                        size_text(size),
                        egui::FontId::proportional(11.5),
                        theme::text_dim(),
                    );
                }
            }
            if r.clicked() || r.secondary_clicked() {
                self.state.select(node.id);
                self.message = None;
                let on_chevron = r.interact_pointer_pos().is_some_and(|p| chevron.expand(3.0).contains(p));
                if r.clicked() && on_chevron && row.expandable {
                    self.state.toggle(node.id);
                }
            }
            if r.double_clicked() {
                match info.kind {
                    Entry::Project => act = Some(Act::OpenProject(info.path.clone())),
                    Entry::Folder => self.state.toggle(node.id),
                    Entry::File(_) => {
                        if let Some((_, a)) = menu(&info.path, info.kind).into_iter().flatten().next()
                            && matches!(a, Act::ImportKicad(_))
                        {
                            act = Some(a);
                        }
                    }
                }
            }
            r.context_menu(|ui| {
                if let Some(a) = menu_ui(ui, menu(&info.path, info.kind)) {
                    act = Some(a);
                }
            });
            act
        }
    }

    fn menu_ui(ui: &mut Ui, entries: Vec<super::MenuEntry>) -> Option<Act> {
        let mut act = None;
        for e in entries {
            match e {
                None => {
                    ui.separator();
                }
                Some((label, a)) => {
                    if ui.button(label).clicked() {
                        act = Some(a);
                        ui.close();
                    }
                }
            }
        }
        act
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(nodes: &[TreeNode]) -> Vec<String> {
        nodes.iter().map(|n| n.label.clone()).collect()
    }

    #[test]
    fn the_tree_lists_expanded_folders() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        std::fs::create_dir_all(root.join("b/inner/deep")).unwrap();
        std::fs::create_dir_all(root.join("a")).unwrap();
        std::fs::create_dir_all(root.join(".hidden")).unwrap();
        std::fs::write(root.join("z.txt"), "12345").unwrap();
        model::io::save_project(&model::Project::new("p"), root.join("proj")).unwrap();

        let collapsed = tree(root, &|_| false);
        assert_eq!(names(&collapsed), ["a", "b", "proj", "z.txt"]);
        assert_eq!(collapsed[3].data.kind, Entry::File(5));
        assert_eq!(collapsed[2].data.kind, Entry::Project);
        // A collapsed folder knows it has entries (one level), no more.
        assert_eq!(names(&collapsed[1].children), ["inner"]);
        assert!(collapsed[1].children[0].children.is_empty());
        assert!(collapsed[0].children.is_empty());

        let b = node_id(&root.join("b"));
        let open = tree(root, &|id| id == b);
        assert_eq!(names(&open[1].children[0].children), ["deep"]);
    }

    #[test]
    fn dropped_folders_keep_their_structure() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let entries = vec![
            ("amp/amp.kicad_pro".to_string(), Some(b"{}".to_vec())),
            ("amp/sub/x.kicad_sch".to_string(), Some(b"(x)".to_vec())),
            ("amp/empty".to_string(), None),
            ("amp".to_string(), None),
            ("notes.txt".to_string(), Some(b"n".to_vec())),
            ("../escape".to_string(), Some(b"no".to_vec())),
        ];
        let added = add_entries(dir, entries.clone()).unwrap();
        assert_eq!(added, [dir.join("notes.txt"), dir.join("amp")]);
        assert_eq!(std::fs::read(dir.join("amp/sub/x.kicad_sch")).unwrap(), b"(x)");
        assert!(dir.join("amp/empty").is_dir());
        assert!(!tmp.path().parent().unwrap().join("escape").exists());
        // Again: nothing is replaced.
        let again = add_entries(dir, entries).unwrap();
        assert_eq!(again, [dir.join("notes 2.txt"), dir.join("amp 2")]);
        assert_eq!(std::fs::read(dir.join("amp 2/amp.kicad_pro")).unwrap(), b"{}");
        // An empty folder on its own.
        assert_eq!(add_entries(dir, vec![("new".into(), None)]).unwrap(), [dir.join("new")]);
        assert!(dir.join("new").is_dir());
    }

    #[test]
    fn names_are_checked() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        std::fs::create_dir(dir.join("taken")).unwrap();
        assert!(name_issue(dir, " ", None).is_some());
        assert!(name_issue(dir, "a/b", None).is_some());
        assert!(name_issue(dir, "..", None).is_some());
        assert!(name_issue(dir, "taken", None).is_some());
        assert_eq!(name_issue(dir, "taken", Some(&dir.join("taken"))), None, "its own name");
        assert_eq!(name_issue(dir, "import", None), None);
        assert_eq!(folder_of(&dir.join("taken")), dir.join("taken"));
        assert_eq!(folder_of(&dir.join("taken/file.txt")), dir.join("taken"));
    }

    #[test]
    fn menus_fit_the_entry() {
        let acts = |path: &str, kind| -> Vec<Act> {
            menu(Path::new(path), kind).into_iter().flatten().map(|(_, a)| a).collect()
        };
        let root = acts("/", Entry::Folder);
        assert_eq!(
            root,
            [Act::NewFolder("/".into()), Act::Upload("/".into(), false), Act::Upload("/".into(), true)],
            "the root can't be renamed, deleted or downloaded"
        );
        let project = acts("/Projects/Amp", Entry::Project);
        assert_eq!(project[0], Act::OpenProject("/Projects/Amp".into()));
        assert!(project.contains(&Act::Download("/Projects/Amp".into())));
        let kicad = acts("/import/amp/amp.kicad_pro", Entry::File(10));
        assert_eq!(kicad[0], Act::ImportKicad("/import/amp/amp.kicad_pro".into()));
        assert!(!kicad.iter().any(|a| matches!(a, Act::NewFolder(_) | Act::Upload(..))), "not into a file");
        assert!(kicad.contains(&Act::Delete("/import/amp/amp.kicad_pro".into())));
        assert_eq!(size_text(999), "999 B");
        assert_eq!(size_text(12_345), "12.3 kB");
        assert_eq!(size_text(4_500_000), "4.5 MB");
    }
}
