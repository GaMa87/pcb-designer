//! A project with one set of views of it: what tests, examples and the command line use.
//! (The app keeps the two apart: the project in its session, the views in its window.)

use std::cell::{Ref, RefCell};
use std::path::Path;

use editor_core::{ChangeSet, Command, CommandError, DocCore};
use model::io::FileError;
use model::{LayerId, ObjectId, Point, Project, Rect};

use crate::sim_overlay::SimOverlay;
use crate::text_edit::{EditKey, Mods, NewText, TextEdit};
use crate::view::{View, ViewId};
use crate::view_set::{ProjectTarget, ViewSet};

/// A [`DocCore`] and a [`ViewSet`] following it. It derefs to the core: edit that, and
/// the views are up to date whenever they are looked at.
pub struct Document {
    pub core: DocCore,
    /// In a cell so that reading a view can bring it up to date.
    views: RefCell<ViewSet>,
}

impl std::ops::Deref for Document {
    type Target = DocCore;

    fn deref(&self) -> &DocCore {
        &self.core
    }
}

impl std::ops::DerefMut for Document {
    fn deref_mut(&mut self) -> &mut DocCore {
        &mut self.core
    }
}

impl From<Document> for DocCore {
    fn from(doc: Document) -> DocCore {
        doc.core
    }
}

impl Document {
    pub fn new(project: Project) -> Self {
        Document::of(DocCore::new(project))
    }

    /// `core` with views of it, drawn when first looked at.
    pub fn of(core: DocCore) -> Self {
        Document { core, views: RefCell::new(ViewSet::undrawn()) }
    }

    /// Open a project folder, or the folder of the `project.pcbproj` `path` names.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, FileError> {
        Ok(Document::of(DocCore::open(path)?))
    }

    /// [`DocCore::execute`] (here too, so that the command can be made from the project
    /// in the same expression).
    pub fn execute(&mut self, command: Command) -> Result<ChangeSet, CommandError> {
        self.core.execute(command)
    }

    /// Whether the views were looked at yet (and so are drawn).
    pub fn is_drawn(&self) -> bool {
        self.views.borrow().is_drawn()
    }

    /// The core and its views, to work on both.
    pub fn parts(&mut self) -> (&mut DocCore, &mut ViewSet) {
        (&mut self.core, self.views.get_mut())
    }

    /// What a shell does every frame: [`DocCore::update_connectivity`], then the views
    /// follow ([`ViewSet::set_busy`], [`ViewSet::sync`]). Returns true if anything was
    /// recomputed or redrawn.
    pub fn update_connectivity(&mut self, busy: bool) -> bool {
        let (core, views) = self.parts();
        views.set_busy(busy);
        let recomputed = core.update_connectivity(busy);
        let redrawn = views.sync(core);
        recomputed || redrawn
    }

    /// The view of the root sheet.
    pub fn root(&self) -> ViewId {
        ViewId::root(self.project())
    }

    /// A sheet's view or the board, up to date. A sheet that doesn't exist gets an empty
    /// view.
    pub fn view(&self, id: ViewId) -> Ref<'_, View> {
        // Borrowed already: by a view read before, with nothing edited since.
        if let Ok(mut views) = self.views.try_borrow_mut() {
            views.view(&self.core, id);
        }
        Ref::map(self.views.borrow(), |v| v.drawn(id))
    }

    pub fn view_mut(&mut self, id: ViewId) -> &mut View {
        let (core, views) = self.parts();
        views.view_mut(core, id)
    }

    /// The views of all sheets.
    pub fn sheet_views(&mut self) -> &[View] {
        let (core, views) = self.parts();
        views.sheet_views(core)
    }

    pub fn target(&mut self, view: ViewId) -> ProjectTarget<'_> {
        let (core, views) = self.parts();
        views.target(core, view)
    }

    pub fn text_edit(&mut self) -> Option<(ViewId, &TextEdit)> {
        self.views.get_mut().text_edit()
    }

    pub fn begin_text_edit(&mut self, view: ViewId, id: ObjectId, at: Point) -> bool {
        let (core, views) = self.parts();
        views.begin_text_edit(core, view, id, at)
    }

    pub fn begin_new_text(&mut self, new: NewText) {
        let (core, views) = self.parts();
        views.begin_new_text(core, new)
    }

    pub fn with_text_edit<R>(&mut self, f: impl FnOnce(&mut TextEdit) -> R) -> Option<R> {
        self.views.get_mut().with_text_edit(f)
    }

    pub fn text_edit_key(&mut self, key: EditKey, mods: Mods) -> Result<(), String> {
        let (core, views) = self.parts();
        views.text_edit_key(core, key, mods)
    }

    pub fn commit_text_edit(&mut self) -> Result<(), String> {
        let (core, views) = self.parts();
        views.commit_text_edit(core)
    }

    pub fn cancel_text_edit(&mut self) {
        let (core, views) = self.parts();
        views.cancel_text_edit(core)
    }

    pub fn restyle(&mut self) {
        let (core, views) = self.parts();
        views.restyle(core)
    }

    pub fn restyle_editor(&mut self, editor: crate::style::Editor) {
        let (core, views) = self.parts();
        views.restyle_editor(core, editor)
    }

    pub fn set_sim_overlay(&mut self, o: SimOverlay) {
        let (core, views) = self.parts();
        views.set_sim_overlay(core, o)
    }

    pub fn update_net_labels(&mut self, visible: Rect, zoom: f64) -> bool {
        let (core, views) = self.parts();
        views.update_net_labels(core, visible, zoom)
    }

    pub fn highlight_nets(&mut self, nets: &[String]) {
        let (core, views) = self.parts();
        views.highlight_nets(core, nets)
    }

    pub fn set_layer_focus(&mut self, layer: LayerId, focus: crate::view::LayerFocus) -> bool {
        let (core, views) = self.parts();
        views.set_layer_focus(core, layer, focus)
    }
}
