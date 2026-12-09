//! The Measure tool: between two points, or the clearance between two objects' edges.

use editor_core::DocCore;
use editor_core::clearance::{self, Gap};
use model::*;

use super::{Ctx, board_snap};
use crate::measure::{BoardSnap, Clearance, Measure};

#[derive(Clone, Debug, Default)]
pub(super) struct Measuring {
    pub measure: Measure,
    /// The Clearance mode ([`super::PcbSettings::clearance`]) and the gap it shows.
    pub clearance: Clearance,
    pub gap: Option<Gap>,
}

impl Measuring {
    /// Clear what is measured (the mode changed).
    pub fn clear(&mut self) {
        self.measure.clear();
        self.clearance.clear();
        self.gap = None;
    }

    /// The pointer left the canvas.
    pub fn leave(&mut self) {
        self.measure.hover(None, false);
        self.clearance.hover(None);
        if !self.clearance.is_pinned() {
            self.gap = None;
        }
    }

    /// The pointer at `raw` (grid: `snapped`): the clearance mode looks for an object
    /// edge within `tol`, the other snaps to the board's points. Returns the cursor.
    pub fn hover(
        &mut self,
        ctx: &Ctx,
        doc: &mut DocCore,
        snap: &mut Option<BoardSnap>,
        (raw, snapped): (Point, Point),
        tol: Coord,
        objects: bool,
    ) -> Point {
        if ctx.s.clearance {
            doc.current_copper();
            let (project, copper) = (doc.project(), doc.copper());
            self.clearance.hover(clearance::feature_at(project, copper, raw, ctx.s.layer, tol));
            self.gap = self.clearance.pair().and_then(|(a, b)| clearance::gap(project, copper, a, b));
            return raw;
        }
        let (q, on) = board_snap(snap, doc).snap(raw, snapped, tol, objects);
        self.measure.hover(Some(q), on);
        q
    }

    pub fn click(&mut self, ctx: &Ctx, doc: &mut DocCore, p: Point) -> Result<bool, String> {
        if ctx.s.clearance {
            if self.clearance.hover.is_none() {
                return Err("click copper, a drill hole or the board edge".into());
            }
            self.clearance.click();
            doc.current_copper();
            let (project, copper) = (doc.project(), doc.copper());
            self.gap = self.clearance.pair().and_then(|(a, b)| clearance::gap(project, copper, a, b));
        } else {
            self.measure.click(p);
        }
        Ok(false)
    }

    /// Escape: drop the measured points or objects. False when there were none.
    pub fn escape(&mut self, ctx: &Ctx) -> bool {
        let had = if ctx.s.clearance { self.clearance.escape() } else { self.measure.escape() };
        if had {
            self.gap = None;
        }
        had
    }
}
