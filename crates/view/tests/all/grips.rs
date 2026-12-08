//! Dragging an object's handles: the state machine the board and the library editors
//! share.

use model::*;
use view::grips::{GripCursor, GripEdit, GripInput, Grips};
use view::handles::Grip;
use view::interaction::SnapKeys;

const TOL: Coord = 300_000;

fn line() -> Shape {
    Shape::line(Point::mm(0.0, 0.0), Point::mm(10.0, 0.0), 200_000)
}

/// The pointer at `world` (a screen point per millimetre, times ten).
fn at(world: Point) -> GripInput {
    let screen = [world.x as f32 / 1e5, world.y as f32 / 1e5];
    GripInput { at: Some((screen, world)), over: true, tol: TOL, ..Default::default() }
}

/// Snapping to a 1 mm grid, nothing else.
fn grid(p: Point) -> (Point, Option<Point>) {
    let r = |v: Coord| (v as f64 / 1e6).round() as Coord * 1_000_000;
    (Point::new(r(p.x), r(p.y)), None)
}

#[test]
fn a_handle_is_dragged_in_one_undo_group() {
    let shape = line();
    let mut grips = Grips::default();
    // Nothing selected: no handles, the pointer isn't taken.
    let out = grips.pointer(None::<&Shape>, &at(Point::mm(10.0, 0.0)), grid);
    assert!(!out.took && out.handles.is_empty());
    // Hovering the end shows it hot; the pointer is still the selection's.
    let end = Point::mm(10.1, 0.1);
    let out = grips.pointer(Some(&shape), &at(end), grid);
    assert_eq!((out.took, out.hot, out.cursor), (false, Some(Grip::LineEnd(1)), Some(GripCursor::Grab)));
    assert_eq!(out.handles.len(), 2);
    // Away from the handles: drawn, none hot.
    let out = grips.pointer(Some(&shape), &at(Point::mm(5.0, 3.0)), grid);
    assert_eq!((out.took, out.hot, out.handles.len()), (false, None, 2));

    // A press takes the pointer; a move within the slop changes nothing.
    let out = grips.pointer(Some(&shape), &GripInput { pressed: true, down: true, ..at(end) }, grid);
    assert!(out.took && out.started && out.edit.is_none());
    assert!(grips.is_dragging());
    let near = Point::mm(10.3, 0.1);
    let out = grips.pointer(Some(&shape), &GripInput { down: true, ..at(near) }, grid);
    assert!(out.took && out.edit.is_none() && grips.position().is_none());
    assert_eq!(out.cursor, Some(GripCursor::Grabbing));

    // Further: steps made from the shape as it was, all in one group, the handle keeping
    // its offset from the pointer (pressed 0.1 mm off, it goes to 14.9 → 15 on the grid).
    let out = grips.pointer(Some(&shape), &GripInput { down: true, ..at(Point::mm(15.0, 2.1)) }, grid);
    let Some(GripEdit::Step(first, group)) = out.edit else { panic!("{:?}", out.edit) };
    assert_eq!(first, Shape::line(Point::mm(0.0, 0.0), Point::mm(15.0, 2.0), 200_000));
    assert_eq!(grips.position(), Some(Point::mm(15.0, 2.0)));
    let out = grips.pointer(Some(&first), &GripInput { down: true, ..at(Point::mm(20.1, 5.1)) }, grid);
    assert_eq!(out.edit, Some(GripEdit::Step(Shape::line(Point::ZERO, Point::mm(20.0, 5.0), 200_000), group)));

    // Released: the group closes, and the handles are back.
    let out = grips.pointer(Some(&first), &at(Point::mm(20.1, 5.1)), grid);
    assert_eq!((out.took, out.edit), (true, Some(GripEdit::End)));
    assert!(!grips.is_dragging());
}

#[test]
fn a_press_without_a_move_edits_nothing() {
    let shape = line();
    let mut grips = Grips::default();
    let end = Point::mm(10.0, 0.0);
    grips.pointer(Some(&shape), &GripInput { pressed: true, down: true, ..at(end) }, grid);
    let out = grips.pointer(Some(&shape), &at(end), grid);
    assert_eq!((out.took, out.edit), (true, None), "no undo group to close");
    // The pointer off the canvas (over a panel) starts nothing.
    let out = grips.pointer(Some(&shape), &GripInput { pressed: true, down: true, over: false, ..at(end) }, grid);
    assert!(!out.took && !grips.is_dragging());
}

#[test]
fn a_dragged_handle_snaps_to_objects_then_angles_then_the_grid() {
    let shape = line();
    let pad = Point::mm(14.7, 3.3);
    fn onto(p: Point) -> (Point, Option<Point>) {
        (grid(p).0, Some(Point::mm(14.7, 3.3)))
    }
    let drag = |keys: SnapKeys, snap: fn(Point) -> (Point, Option<Point>), to: Point| {
        let mut grips = Grips::default();
        let end = Point::mm(10.0, 0.0);
        grips.pointer(Some(&shape), &GripInput { pressed: true, down: true, ..at(end) }, grid);
        let out = grips.pointer(Some(&shape), &GripInput { down: true, keys, ..at(to) }, snap);
        match out.edit {
            Some(GripEdit::Step(Shape::Line { b, .. }, _)) => b,
            other => panic!("{other:?}"),
        }
    };
    let free = SnapKeys::default();
    // An object point near wins over the grid.
    assert_eq!(drag(free, onto, Point::mm(14.6, 3.4)), pad);
    // Alt: the grid only.
    let alt = SnapKeys { grid_only: true, ..Default::default() };
    assert_eq!(drag(alt, onto, Point::mm(14.6, 3.4)), Point::mm(15.0, 3.0));
    // Nothing near: straight from the other end when close to that line.
    assert_eq!(drag(free, grid, Point::mm(15.0, 0.2)), Point::mm(15.0, 0.0));
}

#[test]
fn a_double_click_removes_a_corner() {
    let corner = |x, y| Point::mm(x, y);
    let square = Shape::Polygon {
        points: vec![corner(0.0, 0.0), corner(10.0, 0.0), corner(10.0, 10.0), corner(0.0, 10.0)],
        width: 200_000,
        fill: false,
        dash: None,
    };
    let mut grips = Grips::default();
    let click = GripInput { double_clicked: true, ..at(corner(10.0, 10.0)) };
    let out = grips.pointer(Some(&square), &click, grid);
    let Some(GripEdit::Replace(Shape::Polygon { points, .. })) = &out.edit else { panic!("{:?}", out.edit) };
    assert_eq!(points.len(), 3);
    assert!(out.took && out.hot.is_none() && !grips.is_dragging());
    // A triangle keeps its corners.
    let triangle = out.edit.map(|e| match e {
        GripEdit::Replace(s) => s,
        _ => unreachable!(),
    });
    let out = grips.pointer(triangle.as_ref(), &GripInput { double_clicked: true, ..at(corner(0.0, 0.0)) }, grid);
    assert!(matches!(out.edit, Some(GripEdit::Refused(_))), "{:?}", out.edit);
    // An edge's midpoint is no corner: the click is taken, nothing changes.
    let out = grips.pointer(Some(&square), &GripInput { double_clicked: true, ..at(corner(5.0, 0.0)) }, grid);
    assert_eq!((out.took, out.edit), (true, None));
}
