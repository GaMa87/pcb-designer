//! What the shell's canvas tells the active placing tool, the same for the schematic, the
//! board and library items: where the pointer is, and that it was pressed. Each placer
//! snaps the pointer its own way and says what the click left for the shell to do.

use editor_core::DocCore;
use model::{Coord, Point};

use crate::interaction::SnapKeys;
use crate::item::ItemTarget;
use crate::pcb_tools::{PcbPlacer, PcbTool};
use crate::sch_tools::{SchPlacer, SchTool};
use crate::text_edit::NewText;
use crate::tools::{Placer, Tool};
use crate::view::ViewId;
use crate::view_set::ViewSet;

/// Where the pointer is on a canvas.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pointer {
    /// Where it is, unsnapped.
    pub raw: Point,
    /// Its grid point (the fine grid and Ctrl as the canvas says).
    pub grid: Point,
    /// How many nm a screen point is.
    pub pixel: f64,
    /// The snapping keys held.
    pub keys: SnapKeys,
}

impl Pointer {
    /// How far the pointer snaps to objects: a few screen points.
    pub fn tol(&self) -> Coord {
        (8.0 * self.pixel) as Coord
    }
}

/// What a click left for the shell to do.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Clicked {
    /// A text to type in place ([`crate::ViewSet::begin_new_text`]).
    pub text: Option<NewText>,
}

/// A placing tool as the canvas drives it.
pub trait CanvasTool {
    /// What the tool works on.
    type Target<'a>;

    /// The pointer moved (`None`: it left the canvas).
    fn pointer(&mut self, target: &mut Self::Target<'_>, p: Option<Pointer>);

    /// A press where the pointer last was; `again`: the second of a double click.
    fn press(&mut self, target: &mut Self::Target<'_>, again: bool) -> Result<Clicked, String>;
}

/// The schematic tools' target: the document and the view of the sheet worked on.
pub struct SchTarget<'a> {
    pub doc: &'a mut DocCore,
    pub views: &'a mut ViewSet,
    pub view: ViewId,
    /// A text was being typed when the press came (the Text tool shows no ghost then,
    /// and the press only finishes it).
    pub typing: bool,
}

impl CanvasTool for SchPlacer {
    type Target<'a> = SchTarget<'a>;

    fn pointer(&mut self, t: &mut SchTarget<'_>, p: Option<Pointer>) {
        let at = p.map(|p| {
            self.steer(p.raw, p.pixel);
            if p.keys.objects() {
                // Pins, wires and labels within a few screen points, like routing does to
                // copper; Alt: the grid only, Ctrl: nowhere.
                self.snap(t.doc.project(), t.views.view(t.doc, t.view), p.raw, p.grid, p.tol())
            } else {
                p.grid
            }
        });
        // No "Text" ghost over the text being typed, and a press only finishes it.
        let typing = t.typing && self.tool() == SchTool::Text;
        self.hover(t.doc, at.filter(|_| !typing));
    }

    fn press(&mut self, t: &mut SchTarget<'_>, _again: bool) -> Result<Clicked, String> {
        let Some(p) = self.position() else { return Ok(Clicked::default()) };
        let placed = self.click(t.doc, p)?;
        Ok(Clicked { text: placed.text })
    }
}

/// The board tools' target: the document, and whether a text is being typed.
pub struct PcbTarget<'a> {
    pub doc: &'a mut DocCore,
    /// A text was being typed when the press came (the Text tool shows no ghost then,
    /// and the press only finishes it).
    pub typing: bool,
}

impl CanvasTool for PcbPlacer {
    type Target<'a> = PcbTarget<'a>;

    fn pointer(&mut self, t: &mut PcbTarget<'_>, p: Option<Pointer>) {
        let tol = p.map_or(0, |p| p.tol());
        if let Some(p) = p {
            self.steer(p.raw, p.pixel);
            self.keys = p.keys;
        }
        // No "Text" ghost over the text being typed, and a press only finishes it.
        let typing = t.typing && self.tool() == PcbTool::Text;
        self.hover(t.doc, p.filter(|_| !typing).map(|p| (p.raw, p.grid)), tol);
    }

    fn press(&mut self, t: &mut PcbTarget<'_>, again: bool) -> Result<Clicked, String> {
        // A second press soon after at the same spot adds what the first was refused.
        self.again = again;
        let r = self.click(t.doc);
        let text = self.take_new_text();
        r.map(|_| Clicked { text })
    }
}

impl CanvasTool for Placer {
    type Target<'a> = ItemTarget<'a>;

    fn pointer(&mut self, t: &mut ItemTarget<'_>, p: Option<Pointer>) {
        let draws = matches!(self.tool, Tool::Line | Tool::Rect | Tool::Circle | Tool::Arc | Tool::Polygon);
        let at = p.map(|p| match t.view.content() {
            // Drawing tools snap to pins, pads and vertices too (Alt: the grid only, Ctrl:
            // nowhere).
            Some(c) if draws && p.keys.objects() => {
                crate::measure::snap(p.raw, p.grid, c.snap_points(), None, p.tol(), true).0
            }
            _ => p.grid,
        });
        self.hover(at);
    }

    fn press(&mut self, t: &mut ItemTarget<'_>, _again: bool) -> Result<Clicked, String> {
        let Some(p) = self.position() else { return Ok(Clicked::default()) };
        self.click(t.doc, t.view, p)?;
        Ok(Clicked::default())
    }
}
