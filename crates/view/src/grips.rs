//! Dragging the handles of a selected object: the state machine both the board (zones,
//! keepouts, drawings) and the library editors (a symbol's or footprint's graphics) run.
//! The shell feeds the pointer and carries out the edits it gets back; it draws the
//! handles and sets the cursor.

use model::{Coord, Object, Point, Shape};

use crate::handles::{self, Grip, Handle};
use crate::interaction::SnapKeys;

/// How far the pointer moves (screen points) before a press on a handle is a drag.
const SLOP: f32 = 4.0;

/// What has handles: an object as it is, and what a handle does to it.
pub trait Gripped: Clone {
    fn handles(&self) -> Vec<Handle>;
    /// The points next to handle `grip`: it snaps to 0°/45°/90° from them.
    fn neighbours(&self, grip: Grip) -> Vec<Point>;
    /// This with handle `grip` at `to` (`None`: it can't go there).
    fn moved(&self, grip: Grip, to: Point) -> Option<Self>;
    /// This without the corner at `grip`.
    fn without_corner(&self, grip: Grip) -> Result<Self, String>;
}

impl Gripped for Object {
    fn handles(&self) -> Vec<Handle> {
        handles::handles(self)
    }

    fn neighbours(&self, grip: Grip) -> Vec<Point> {
        handles::neighbours(self, grip)
    }

    fn moved(&self, grip: Grip, to: Point) -> Option<Self> {
        handles::moved(self, grip, to)
    }

    fn without_corner(&self, grip: Grip) -> Result<Self, String> {
        handles::without_corner(self, grip)
    }
}

impl Gripped for Shape {
    fn handles(&self) -> Vec<Handle> {
        handles::shape_handles(self)
    }

    fn neighbours(&self, grip: Grip) -> Vec<Point> {
        handles::shape_neighbours(self, grip)
    }

    fn moved(&self, grip: Grip, to: Point) -> Option<Self> {
        handles::shape_moved(self, grip, to)
    }

    fn without_corner(&self, grip: Grip) -> Result<Self, String> {
        handles::shape_without_corner(self, grip)
    }
}

/// The pointer, as the shell sees it this frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct GripInput {
    /// Where it is: in screen points and in the canvas' world. `None`: nowhere known.
    pub at: Option<([f32; 2], Point)>,
    /// It is over the canvas (nothing covers it there).
    pub over: bool,
    /// The primary button went down this frame, is down, was double-clicked.
    pub pressed: bool,
    pub down: bool,
    pub double_clicked: bool,
    /// How near a handle counts as on it, and how near a snap point takes the handle.
    pub tol: Coord,
    pub keys: SnapKeys,
}

/// An edit for the shell to carry out.
#[derive(Clone, Debug, PartialEq)]
pub enum GripEdit<T> {
    /// A step of a drag: the object now, to apply in the undo group.
    Step(T, u64),
    /// The drag ended after moving: close its undo group.
    End,
    /// A corner was double-clicked away: the object without it, an undo step of its own.
    Replace(T),
    /// The corner can't go (a polygon keeps three).
    Refused(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GripCursor {
    /// Over a handle.
    Grab,
    /// Dragging one (the shell repaints until it ends).
    Grabbing,
}

/// What a frame's pointer did.
#[derive(Clone, Debug, PartialEq)]
pub struct GripOutcome<T> {
    /// The pointer was the handles': the selection's interaction leaves it alone.
    pub took: bool,
    pub edit: Option<GripEdit<T>>,
    /// The handles to draw (none while dragging: the object is redrawn instead), and
    /// the one under the pointer.
    pub handles: Vec<Handle>,
    pub hot: Option<Grip>,
    pub cursor: Option<GripCursor>,
    /// A drag began: the shell collects what it snaps to.
    pub started: bool,
}

impl<T> Default for GripOutcome<T> {
    fn default() -> Self {
        GripOutcome { took: false, edit: None, handles: Vec::new(), hot: None, cursor: None, started: false }
    }
}

struct Drag<T> {
    /// The object as it was when the drag began: every step is made from it.
    original: T,
    grip: Grip,
    /// From the pointer to the handle, so the handle doesn't jump to the pointer.
    offset: Point,
    group: u64,
    start: [f32; 2],
    moved: bool,
    /// Where the handle is (snapped), once it moved.
    at: Option<Point>,
}

/// The handles of one object and a drag of one of them.
pub struct Grips<T> {
    drag: Option<Drag<T>>,
}

impl<T> Default for Grips<T> {
    fn default() -> Self {
        Grips { drag: None }
    }
}

impl<T: Gripped> Grips<T> {
    pub fn is_dragging(&self) -> bool {
        self.drag.is_some()
    }

    /// Where the dragged handle is (snapped), once it moved: for a position readout.
    pub fn position(&self) -> Option<Point> {
        self.drag.as_ref().and_then(|d| d.at)
    }

    /// A frame's pointer. `target`: the one selected object with handles, when nothing
    /// else is going on (`None`: no handles are shown). `snap`: for the point a dragged
    /// handle would be at, its grid point and the object point it snaps to, if one is
    /// near.
    pub fn pointer(
        &mut self,
        target: Option<&T>,
        input: &GripInput,
        snap: impl FnOnce(Point) -> (Point, Option<Point>),
    ) -> GripOutcome<T> {
        let mut out = GripOutcome::default();
        if let Some(d) = &mut self.drag {
            out.took = true;
            if !input.down {
                out.edit = d.moved.then_some(GripEdit::End);
                self.drag = None;
                return out;
            }
            out.cursor = Some(GripCursor::Grabbing);
            let Some((screen, world)) = input.at else { return out };
            let far = (screen[0] - d.start[0]).hypot(screen[1] - d.start[1]) >= SLOP;
            if !d.moved && !far {
                return out;
            }
            d.moved = true;
            let raw = world + d.offset;
            let (grid, on) = snap(raw);
            let neighbours = d.original.neighbours(d.grip);
            let p = handles::snap_handle(raw, grid, on, &neighbours, input.tol, input.keys);
            d.at = Some(p);
            out.edit = d.original.moved(d.grip, p).map(|o| GripEdit::Step(o, d.group));
            return out;
        }
        let Some(target) = target else { return out };
        out.handles = target.handles();
        let at = input.at.filter(|_| input.over);
        let Some((hit, (screen, world))) = at.and_then(|at| Some((handles::hit(&out.handles, at.1, input.tol)?, at)))
        else {
            return out;
        };
        out.hot = Some(hit.grip);
        out.cursor = Some(GripCursor::Grab);
        if input.double_clicked {
            out.took = true;
            if hit.is_corner() {
                out.hot = None;
                out.edit = Some(match target.without_corner(hit.grip) {
                    Ok(o) => GripEdit::Replace(o),
                    Err(e) => GripEdit::Refused(e),
                });
            }
            return out;
        }
        if input.pressed {
            self.drag = Some(Drag {
                original: target.clone(),
                grip: hit.grip,
                offset: hit.pos - world,
                group: editor_core::new_group(),
                start: screen,
                moved: false,
                at: None,
            });
            out.took = true;
            out.started = true;
        }
        out
    }
}
