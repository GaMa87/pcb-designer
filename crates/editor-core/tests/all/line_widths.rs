//! DRC of drawings, images and texts on copper and silkscreen: minimum widths and text
//! height.

use editor_core::connectivity::Connectivity;
use editor_core::copper::BoardConnectivity;
use editor_core::{Command, Editor, drc};
use model::*;

fn findings(objects: Vec<Object>) -> Vec<drc::Violation> {
    let mut ed = Editor::new(Project::new("t"));
    ed.execute(Command::Insert { objects }).unwrap();
    let p = ed.project();
    let v = drc::run(p, &BoardConnectivity::build(p, &Connectivity::build(p)));
    v.into_iter().filter(|v| matches!(v.kind, ViolationKind::LineWidth | ViolationKind::TextHeight)).collect()
}

fn graphic(layer: LayerId, shape: Shape) -> Object {
    Object::BoardGraphic(BoardGraphic { id: Id::new(), layer, shape })
}

fn line(layer: LayerId, width: Coord) -> Object {
    graphic(layer, Shape::line(Point::ZERO, Point::mm(5.0, 0.0), width))
}

#[test]
fn lines_below_their_layers_minimum() {
    // Defaults: silkscreen 0.15 mm, copper the minimum track width (0.15 mm).
    assert!(findings(vec![line(LayerId::TOP_SILK, mm(0.15)), line(LayerId::TOP_COPPER, mm(0.2))]).is_empty());
    let v = findings(vec![line(LayerId::TOP_SILK, mm(0.1))]);
    assert_eq!(v.len(), 1);
    assert_eq!(v[0].kind, ViolationKind::LineWidth);
    assert_eq!(v[0].message, "Line on Top Silkscreen is 0.100 mm wide (minimum silkscreen width 0.150 mm)");
    let v = findings(vec![line(LayerId::BOTTOM_COPPER, mm(0.1))]);
    assert!(v[0].message.contains("minimum track width"), "{}", v[0].message);
    // Width 0 is drawn 0.1 mm wide.
    assert_eq!(findings(vec![line(LayerId::TOP_SILK, 0)]).len(), 1);
    // Other layers have no minimum.
    assert!(findings(vec![line(LayerId::TOP_FAB, mm(0.01))]).is_empty());
}

#[test]
fn filled_shapes_by_their_narrowest_part() {
    let rect =
        |h: f64| Shape::Rect { a: Point::ZERO, b: Point::mm(5.0, h), width: 0, fill: true, dash: None, radius: 0 };
    assert!(findings(vec![graphic(LayerId::TOP_SILK, rect(1.0))]).is_empty(), "a filled rectangle of width 0");
    assert_eq!(findings(vec![graphic(LayerId::TOP_SILK, rect(0.1))]).len(), 1);
    // A filled L whose foot is too thin.
    let l = Shape::Polygon {
        points: vec![
            Point::ZERO,
            Point::mm(5.0, 0.0),
            Point::mm(5.0, 0.1),
            Point::mm(1.0, 0.1),
            Point::mm(1.0, 3.0),
            Point::mm(0.0, 3.0),
        ],
        width: 0,
        fill: true,
        dash: None,
    };
    let v = findings(vec![graphic(LayerId::TOP_SILK, l.clone())]);
    assert_eq!(v.len(), 1);
    assert!(v[0].message.contains("parts thinner than 0.150 mm"), "{}", v[0].message);
    assert!(v[0].pos.x > mm(1.0), "at the foot: {:?}", v[0].pos);
    // An outline of 0.1 mm around it makes the foot 0.2 mm thick.
    let Shape::Polygon { points, .. } = l else { unreachable!() };
    let outlined = Shape::Polygon { points, width: mm(0.1), fill: true, dash: None };
    assert!(findings(vec![graphic(LayerId::TOP_SILK, outlined)]).is_empty());
}

#[test]
fn images_with_thin_strokes() {
    let svg = |stroke: f64| {
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="10mm" height="10mm" viewBox="0 0 10 10">
                <rect width="10" height="4"/><rect y="6" width="10" height="{stroke}"/></svg>"#
        )
    };
    let image = |s: String, layer: LayerId| {
        let file = ImageFile { id: Id::new(), name: "logo.svg".into(), svg: s };
        let at = Placement {
            pos: Point::ZERO,
            size: Size { w: mm(10.0), h: mm(10.0) },
            rotation: Angle::ZERO,
            mirror: false,
            invert: false,
        };
        let im = BoardImage { id: Id::new(), image: file.id, layer, at };
        vec![Object::Image(file), Object::BoardImage(im)]
    };
    assert!(findings(image(svg(0.2), LayerId::TOP_SILK)).is_empty());
    let v = findings(image(svg(0.1), LayerId::TOP_SILK));
    assert_eq!(v.len(), 1, "{v:?}");
    assert_eq!(v[0].message, "Image logo.svg on Top Silkscreen has parts thinner than 0.150 mm (silkscreen width)");
    assert!(findings(image(svg(0.1), LayerId::TOP_FAB)).is_empty());
}

#[test]
fn texts_below_the_minimum_height() {
    let text = |size: f64, layer: LayerId| {
        Object::BoardText(BoardText { id: Id::new(), layer, text: Text::new("R1", Point::ZERO, mm(size)) })
    };
    assert!(findings(vec![text(0.8, LayerId::TOP_SILK), text(0.5, LayerId::TOP_FAB)]).is_empty());
    let v = findings(vec![text(0.5, LayerId::BOTTOM_SILK), text(0.6, LayerId::TOP_COPPER)]);
    assert_eq!(v.len(), 2);
    assert!(v.iter().all(|v| v.kind == ViolationKind::TextHeight));
    assert!(
        v.iter().any(|v| v.message == "Text \"R1\" on Bottom Silkscreen is 0.500 mm high (minimum 0.800 mm)"),
        "{v:?}"
    );
}
