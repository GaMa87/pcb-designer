//! Drawings, texts and images on copper layers: copper without a net that other copper
//! (zone fills, tracks, the router) keeps its clearance from.

use editor_core::clearance::{self, Feature};
use editor_core::connectivity::Connectivity;
use editor_core::copper::{BoardConnectivity, CopperItem, Geo, text_box};
use editor_core::route_check::{self, Probe};
use editor_core::{Command, Editor, drc};
use model::*;

fn square(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<Point> {
    vec![Point::mm(x0, y0), Point::mm(x1, y0), Point::mm(x1, y1), Point::mm(x0, y1)]
}

fn board(objects: Vec<Object>) -> Editor {
    let mut ed = Editor::new(Project::new("t"));
    ed.execute(Command::Insert { objects }).unwrap();
    ed
}

fn copper(ed: &Editor) -> BoardConnectivity {
    let p = ed.project();
    BoardConnectivity::build(p, &Connectivity::build(p))
}

fn filled_rect(layer: LayerId, a: Point, b: Point) -> BoardGraphic {
    BoardGraphic { id: Id::new(), layer, shape: Shape::Rect { a, b, width: 0, fill: true, dash: None, radius: 0 } }
}

fn zone_filled_at(bc: &BoardConnectivity, p: Point) -> bool {
    bc.items.iter().any(|c| matches!(c.item, CopperItem::Zone { .. }) && c.geo.contains(p))
}

#[test]
fn zone_fills_keep_clear_of_copper_drawings_texts_and_images() {
    let zone = Zone::new(LayerId::TOP_COPPER, "", square(0.0, 0.0, 40.0, 20.0));
    let g = filled_rect(LayerId::TOP_COPPER, Point::mm(5.0, 5.0), Point::mm(8.0, 8.0));
    let text = BoardText {
        id: Id::new(),
        layer: LayerId::TOP_COPPER,
        text: Text::new("LOGO", Point::mm(15.0, 5.0), mm(2.0)).aligned(HAlign::Left, VAlign::Bottom),
    };
    let file = ImageFile { id: Id::new(), name: "a.svg".into(), svg: String::new() };
    let image = BoardImage {
        id: Id::new(),
        image: file.id,
        layer: LayerId::TOP_COPPER,
        at: Placement {
            pos: Point::mm(30.0, 10.0),
            size: Size { w: mm(4.0), h: mm(2.0) },
            rotation: Angle::ZERO,
            mirror: false,
            invert: false,
        },
    };
    // The same drawing on silkscreen is no obstacle.
    let silk = filled_rect(LayerId::TOP_SILK, Point::mm(5.0, 12.0), Point::mm(8.0, 15.0));
    let ed = board(vec![
        Object::Zone(zone),
        Object::BoardGraphic(g),
        Object::BoardText(text),
        Object::Image(file),
        Object::BoardImage(image),
        Object::BoardGraphic(silk),
    ]);
    let bc = copper(&ed);
    let clear = ed.project().board.rules.clearance;
    assert!(zone_filled_at(&bc, Point::mm(2.0, 2.0)));
    // The rectangle and its clearance.
    assert!(!zone_filled_at(&bc, Point::mm(6.5, 6.5)));
    assert!(!zone_filled_at(&bc, Point::mm(8.0, 6.5) + Point::new(clear / 2, 0)));
    assert!(zone_filled_at(&bc, Point::mm(8.0, 6.5) + Point::new(clear * 2, 0)));
    // The text's box: 4 characters of 2 mm cap height, about 6.6 mm wide.
    assert!(!zone_filled_at(&bc, Point::mm(16.0, 6.0)));
    assert!(!zone_filled_at(&bc, Point::mm(21.0, 6.0)));
    assert!(zone_filled_at(&bc, Point::mm(23.0, 6.0)));
    // The image's box.
    assert!(!zone_filled_at(&bc, Point::mm(28.5, 9.5)));
    assert!(!zone_filled_at(&bc, Point::mm(31.9, 10.9)));
    assert!(zone_filled_at(&bc, Point::mm(30.0, 12.0) + Point::new(0, clear * 2)));
    // Silkscreen.
    assert!(zone_filled_at(&bc, Point::mm(6.5, 13.5)));
}

#[test]
fn copper_drawings_connect_nothing() {
    let g = filled_rect(LayerId::TOP_COPPER, Point::mm(0.0, 0.0), Point::mm(10.0, 10.0));
    let a = Track::straight(LayerId::TOP_COPPER, Point::mm(-5.0, 5.0), Point::mm(2.0, 5.0), mm(0.25));
    let b = Track::straight(LayerId::TOP_COPPER, Point::mm(8.0, 5.0), Point::mm(15.0, 5.0), mm(0.25));
    let (ta, tb, gid) = (a.id, b.id, g.id);
    let ed = board(vec![Object::BoardGraphic(g), Object::Track(a), Object::Track(b)]);
    let bc = copper(&ed);
    let d = bc.items.iter().find(|c| matches!(c.item, CopperItem::Drawing { .. })).unwrap();
    assert_eq!(d.item.object(), ObjectId::BoardGraphic(gid));
    assert_eq!((d.net, d.flag), (None, None));
    let island = |t: Id| bc.get(CopperItem::Track(t)).unwrap().island;
    assert_ne!(island(ta), island(tb), "the drawing doesn't join them");
    assert_ne!(island(ta), d.island);
    assert!(bc.at(Point::mm(5.0, 5.0), LayerId::TOP_COPPER).is_none(), "nothing to route from");
    assert!(bc.nearest_anchor(Point::mm(0.0, 0.0), LayerId::TOP_COPPER, mm(1.0)).is_none());
}

#[test]
fn drc_flags_copper_too_close_to_a_drawing_but_not_drawings_among_themselves() {
    let g = filled_rect(LayerId::TOP_COPPER, Point::mm(0.0, 0.0), Point::mm(10.0, 10.0));
    let h = BoardGraphic {
        id: Id::new(),
        layer: LayerId::TOP_COPPER,
        shape: Shape::line(Point::mm(5.0, 5.0), Point::mm(5.0, 15.0), mm(0.5)),
    };
    let t = Track::straight(LayerId::TOP_COPPER, Point::mm(10.1, 2.0), Point::mm(20.0, 2.0), mm(0.1));
    let ed = board(vec![Object::BoardGraphic(g), Object::BoardGraphic(h), Object::Track(t)]);
    let v = drc::run(ed.project(), &copper(&ed));
    let clearance: Vec<_> = v.iter().filter(|v| v.kind == ViolationKind::Clearance).collect();
    assert_eq!(clearance.len(), 1, "{clearance:?}");
    assert!(clearance[0].message.contains("copper drawing"), "{}", clearance[0].message);
}

#[test]
fn routes_keep_clear_of_copper_drawings() {
    let g = filled_rect(LayerId::TOP_COPPER, Point::mm(0.0, 0.0), Point::mm(10.0, 10.0));
    let ed = board(vec![Object::BoardGraphic(g)]);
    let bc = copper(&ed);
    let probe = |y: f64| Probe::Track {
        layer: LayerId::TOP_COPPER,
        a: Point::mm(-5.0, y),
        b: Point::mm(15.0, y),
        mid: None,
        width: mm(0.2),
    };
    let ends = |y: f64| [(LayerId::TOP_COPPER, Point::mm(-5.0, y))];
    let clash = route_check::check(ed.project(), &bc, &[probe(5.0)], None, &ends(5.0)).expect("across the drawing");
    assert_eq!(clash.message, "touches a copper drawing");
    assert!(route_check::check(ed.project(), &bc, &[probe(12.0)], None, &ends(12.0)).is_none());
    // On another layer it's no obstacle.
    let bottom = Probe::Track {
        layer: LayerId::BOTTOM_COPPER,
        a: Point::mm(-5.0, 5.0),
        b: Point::mm(15.0, 5.0),
        mid: None,
        width: 1,
    };
    assert!(route_check::check(ed.project(), &bc, &[bottom], None, &[]).is_none());
}

#[test]
fn clearance_is_measured_from_copper_drawings() {
    let g = filled_rect(LayerId::TOP_COPPER, Point::mm(0.0, 0.0), Point::mm(10.0, 10.0));
    let t = Track::straight(LayerId::TOP_COPPER, Point::mm(11.0, 2.0), Point::mm(20.0, 2.0), mm(0.2));
    let (gid, tid) = (g.id, t.id);
    let ed = board(vec![Object::BoardGraphic(g), Object::Track(t)]);
    let (p, bc) = (ed.project(), copper(&ed));
    let f = clearance::feature_at(p, &bc, Point::mm(5.0, 5.0), LayerId::TOP_COPPER, 0).unwrap();
    assert_eq!(f, Feature::Drawing { object: ObjectId::BoardGraphic(gid) });
    let gap = clearance::gap(p, &bc, f, Feature::Track { id: tid }).unwrap();
    assert!((gap.distance - mm(0.9) as f64).abs() < 10.0, "{gap:?}");
    assert_eq!(gap.rule, Some(p.board.rules.clearance));
    assert!(clearance::name(p, &bc, f).starts_with("copper drawing"));
}

#[test]
fn text_boxes_follow_alignment_rotation_and_mirroring() {
    let bounds = |g: Geo| g.bounds();
    let t = Text::new("AB", Point::ZERO, mm(1.0)).aligned(HAlign::Left, VAlign::Bottom);
    let b = bounds(text_box(&t, false).unwrap());
    assert!(b.min.x == 0 && b.max.x > mm(1.6) && b.max.x < mm(1.7), "{b:?}");
    assert!(b.max.y == mm(1.0) && b.min.y < 0, "a descender below the baseline: {b:?}");
    let m = bounds(text_box(&t, true).unwrap());
    assert_eq!((m.min.x, m.max.x), (-b.max.x, 0), "mirrored about the anchor");
    let turned = Text { rotation: Angle::DEG90, ..t.clone() };
    let r = bounds(text_box(&turned, false).unwrap());
    assert!(r.min.y.abs() <= 1 && (r.max.y - b.max.x).abs() <= 1, "{r:?}");
    assert!(text_box(&Text::new(" ", Point::ZERO, mm(1.0)), false).is_none());
}
