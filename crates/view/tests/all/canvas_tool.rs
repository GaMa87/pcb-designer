//! The placers driven through [`CanvasTool`], as the app's canvases do: a pointer (raw
//! and grid point, screen scale, keys), then a press.

use editor_core::Command;
use model::*;
use view::canvas_tool::{CanvasTool, PcbTarget, Pointer, SchTarget};
use view::pcb_tools::{PcbPlacer, PcbTool};
use view::sch_tools::{SchPlacer, SchTool};
use view::view::ViewId;
use view::{Document, SnapKeys, ViewSet};

/// The pointer at `raw`, its grid point on a 1 mm grid, 0.01 mm a screen point.
fn at(raw: Point) -> Pointer {
    let grid = Point::new(
        (raw.x as f64 / 1e6).round() as Coord * 1_000_000,
        (raw.y as f64 / 1e6).round() as Coord * 1_000_000,
    );
    Pointer { raw, grid, pixel: 10_000.0, keys: SnapKeys::default() }
}

#[test]
fn board_tools_click_where_the_pointer_snapped() {
    let mut doc = Document::new(Project::new("T"));
    let mut t = PcbPlacer::default();
    t.set_tool(PcbTool::Outline);
    let mut target = PcbTarget { doc: &mut doc, typing: false };
    t.pointer(&mut target, Some(at(Point::mm(0.2, 0.3))));
    t.press(&mut target, false).unwrap();
    t.pointer(&mut target, Some(at(Point::mm(29.9, 20.1))));
    t.press(&mut target, false).unwrap();
    let g = doc.project().board.graphics.iter().next().expect("an outline");
    assert_eq!(g.shape.bounds().width(), mm(30.0) + 100_000, "between grid points");

    // A refused via goes in on a double click's second press.
    t.set_tool(PcbTool::Via);
    let mut target = PcbTarget { doc: &mut doc, typing: false };
    t.pointer(&mut target, Some(at(Point::mm(30.0, 20.0))));
    t.press(&mut target, false).unwrap_err();
    t.press(&mut target, true).unwrap();
    assert_eq!(doc.project().board.vias.len(), 1);

    // The Text tool hands its text over to type; no ghost while one is typed.
    t.set_tool(PcbTool::Text);
    let mut target = PcbTarget { doc: &mut doc, typing: false };
    t.pointer(&mut target, Some(at(Point::mm(10.0, 10.0))));
    assert!(t.press(&mut target, false).unwrap().text.is_some());
    let mut target = PcbTarget { doc: &mut doc, typing: true };
    t.pointer(&mut target, Some(at(Point::mm(12.0, 10.0))));
    assert!(t.ghosts(&doc).is_empty());
}

#[test]
fn schematic_tools_snap_to_connections() {
    let mut doc = Document::new(Project::new("T"));
    let sheet = doc.project().schematic.root_sheet().unwrap();
    doc.execute(Command::AddWire { sheet: Some(sheet), points: vec![Point::mm(0.0, 0.0), Point::mm(10.16, 0.0)] })
        .unwrap();
    let mut views = ViewSet::new(&doc);
    let mut t = SchPlacer::default();
    t.set_tool(SchTool::Junction);
    // Off the grid but near the wire's end: the junction goes on the end.
    let near = Point::mm(10.16, 0.0) + Point::new(30_000, 20_000);
    let mut target = SchTarget { doc: &mut doc, views: &mut views, view: ViewId::Sheet(sheet), typing: false };
    t.pointer(&mut target, Some(at(near)));
    t.press(&mut target, false).unwrap();
    let j = doc.project().schematic.junctions.iter().next().expect("a junction");
    assert_eq!(j.pos, Point::mm(10.16, 0.0));

    // Alt (the grid only): the grid point.
    let mut target = SchTarget { doc: &mut doc, views: &mut views, view: ViewId::Sheet(sheet), typing: false };
    let grid_only = Pointer { keys: SnapKeys { grid_only: true, ..Default::default() }, ..at(near) };
    t.pointer(&mut target, Some(grid_only));
    t.press(&mut target, false).unwrap();
    assert!(doc.project().schematic.junctions.iter().any(|j| j.pos == Point::mm(10.0, 0.0)));
}

#[test]
fn a_press_while_typing_only_finishes_the_text() {
    // The schematic.
    let mut doc = Document::new(Project::new("T"));
    let sheet = doc.project().schematic.root_sheet().unwrap();
    let mut views = ViewSet::new(&doc);
    let mut t = SchPlacer::default();
    t.set_tool(SchTool::Text);
    let mut target = SchTarget { doc: &mut doc, views: &mut views, view: ViewId::Sheet(sheet), typing: false };
    t.pointer(&mut target, Some(at(Point::mm(10.0, 10.0))));
    let text = t.press(&mut target, false).unwrap().text.expect("a text to type");
    views.begin_new_text(&mut doc, text);
    let mut target = SchTarget { doc: &mut doc, views: &mut views, view: ViewId::Sheet(sheet), typing: true };
    t.pointer(&mut target, Some(at(Point::mm(30.0, 10.0))));
    assert!(t.ghosts().is_empty(), "no ghost over the text typed");
    assert_eq!(t.press(&mut target, false).unwrap().text, None, "no new text while one is typed");

    // The board, the same.
    let mut doc = Document::new(Project::new("T"));
    let mut t = PcbPlacer::default();
    t.set_tool(PcbTool::Text);
    let mut target = PcbTarget { doc: &mut doc, typing: true };
    t.pointer(&mut target, Some(at(Point::mm(30.0, 10.0))));
    assert_eq!(t.press(&mut target, false).unwrap().text, None);
}
