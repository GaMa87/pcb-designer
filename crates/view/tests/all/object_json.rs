//! Every kind of object survives a JSON round trip as `Object` (the shape used by commands,
//! MCP and the undo log), i.e. no object field collides with the `type` tag.

use model::*;
use view::demo::demo_project;

#[test]
fn every_object_kind_round_trips() {
    let mut p = demo_project();
    let sheet = p.schematic.root_sheet().unwrap();
    p.put(Object::Junction(Junction { id: Id::new(), sheet, pos: Point::mm(1.0, 2.0) }), None);
    p.put(Object::NoConnect(NoConnect { id: Id::new(), sheet, pos: Point::mm(1.0, 4.0) }), None);
    p.put(Object::PowerFlag(PowerFlag { id: Id::new(), sheet, pos: Point::mm(1.0, 6.0), rotation: Angle::ZERO }), None);
    p.put(Object::BusWire(BusWire { id: Id::new(), sheet, a: Point::mm(0.0, 0.0), b: Point::mm(0.0, 5.08) }), None);
    p.put(
        Object::BusEntry(BusEntry { id: Id::new(), sheet, pos: Point::mm(0.0, 2.54), dir: EntryDir::DownLeft }),
        None,
    );
    let shape = Shape::Line { a: Point::ZERO, b: Point::mm(5.0, 0.0), width: mm(0.2), dash: Some(Dash::default()) };
    p.put(Object::SchGraphic(SchGraphic { id: Id::new(), sheet, shape }), None);
    let text = Text::new("REV A", Point::mm(3.0, 3.0), mm(1.0));
    p.put(Object::BoardText(BoardText { id: Id::new(), layer: LayerId::TOP_SILK, text }), None);
    let mut k = Keepout::new(vec![LayerId::TOP_COPPER], vec![Point::ZERO, Point::mm(1.0, 0.0), Point::mm(0.0, 1.0)]);
    k.holes = vec![vec![Point::mm(0.1, 0.1), Point::mm(0.3, 0.1), Point::mm(0.1, 0.3)]];
    p.put(Object::Keepout(k), None);
    let image = Id::new();
    let svg = "<svg xmlns='http://www.w3.org/2000/svg' width='4' height='2'/>".to_string();
    p.put(Object::Image(ImageFile { id: image, name: "logo.svg".into(), svg }), None);
    let at = Placement {
        pos: Point::mm(2.0, 2.0),
        size: Size { w: mm(4.0), h: mm(2.0) },
        rotation: Angle::DEG90,
        mirror: true,
        invert: true,
    };
    p.put(Object::BoardImage(BoardImage { id: Id::new(), image, layer: LayerId::TOP_SILK, at }), None);
    p.put(Object::SchImage(SchImage { id: Id::new(), image, sheet, at }), None);

    for &kind in ObjectKind::ALL {
        let objects: Vec<Object> = p.objects(kind).collect();
        assert!(!objects.is_empty(), "test project has no {kind:?}");
        for o in objects {
            let json = serde_json::to_string(&o).unwrap();
            let back: Object = serde_json::from_str(&json).unwrap_or_else(|e| panic!("{kind:?}: {e}\n{json}"));
            assert_eq!(back, o, "{kind:?}");
            let tag = serde_json::to_value(kind).unwrap();
            assert_eq!(serde_json::from_str::<serde_json::Value>(&json).unwrap()["type"], tag);
        }
    }
}
