//! Editing the properties several selected objects share (Properties panel).

use model::*;
use view::Document;
use view::demo::demo_project;
use view::multi::{Prop, Value, any_locked_footprint, set_all, shared};

fn value(doc: &Document, ids: &[ObjectId], prop: Prop) -> Option<Option<Value>> {
    shared(doc.project(), ids).into_iter().find(|s| s.prop == prop).map(|s| s.value)
}

#[test]
fn tracks_share_their_width_and_take_a_new_one_in_one_step() {
    let mut doc = Document::new(demo_project());
    let tracks: Vec<Id> = doc.project().board.tracks.iter().map(|t| t.id).take(3).collect();
    assert!(tracks.len() >= 2);
    let ids: Vec<ObjectId> = tracks.iter().map(|&t| ObjectId::Track(t)).collect();
    // One wider: the width differs, the rest is shared.
    let mut t = doc.project().board.tracks.get(tracks[0]).unwrap().clone();
    t.width += mm(0.1);
    doc.execute(editor_core::Command::Update { objects: vec![Object::Track(t)] }).unwrap();
    assert_eq!(value(&doc, &ids, Prop::Width), Some(None), "differs");
    assert_eq!(value(&doc, &ids, Prop::Locked), Some(Some(Value::Flag(false))));
    assert!(value(&doc, &ids, Prop::CopperLayer).is_some());
    assert_eq!(value(&doc, &ids, Prop::ViaDiameter), None, "tracks have no via size");

    let cmd = set_all(doc.project(), &ids, Prop::Width, Value::Length(mm(0.6))).unwrap();
    doc.execute(cmd).unwrap();
    assert!(tracks.iter().all(|&t| doc.project().board.tracks.get(t).unwrap().width == mm(0.6)));
    assert_eq!(value(&doc, &ids, Prop::Width), Some(Some(Value::Length(mm(0.6)))));
    // Nothing to change: no command.
    assert!(set_all(doc.project(), &ids, Prop::Width, Value::Length(mm(0.6))).is_none());
    doc.undo();
    assert_eq!(value(&doc, &ids, Prop::Width), Some(None), "one undo step");
}

#[test]
fn tracks_vias_and_parts_share_locked_but_no_position() {
    let mut doc = Document::new(demo_project());
    let b = &doc.project().board;
    let fp = b.footprints.iter().next().unwrap().id;
    let mut ids = vec![ObjectId::Track(b.tracks.iter().next().unwrap().id), ObjectId::Footprint(fp)];
    // Its reference text rides along with the footprint: it doesn't count.
    let field = b.fields.iter().find(|f| f.footprint == fp).unwrap().id;
    ids.push(ObjectId::FootprintField(field));
    let props: Vec<Prop> = shared(doc.project(), &ids).into_iter().map(|s| s.prop).collect();
    assert_eq!(props, [Prop::Locked]);

    doc.execute(set_all(doc.project(), &ids, Prop::Locked, Value::Flag(true)).unwrap()).unwrap();
    assert_eq!(value(&doc, &ids, Prop::Locked), Some(Some(Value::Flag(true))));
    assert!(any_locked_footprint(doc.project(), &ids));
}

#[test]
fn texts_of_several_parts_share_size_and_visibility() {
    let mut doc = Document::new(demo_project());
    let ids: Vec<ObjectId> = doc.project().board.fields.iter().map(|f| ObjectId::FootprintField(f.id)).collect();
    assert!(ids.len() > 2);
    let props: Vec<Prop> = shared(doc.project(), &ids).into_iter().map(|s| s.prop).collect();
    assert_eq!(props, [Prop::TextSize, Prop::TextBold, Prop::Visible]);
    doc.execute(set_all(doc.project(), &ids, Prop::Visible, Value::Flag(false)).unwrap()).unwrap();
    assert!(doc.project().board.fields.iter().all(|f| f.hidden));
}

#[test]
fn via_sizes_keep_a_ring() {
    let mut doc = Document::new(Project::new("T"));
    for x in [0.0, 5.0] {
        let cmd = editor_core::Command::AddVia {
            pos: Point::mm(x, 0.0),
            diameter: Some(mm(0.6)),
            drill: Some(mm(0.3)),
            span: None,
        };
        doc.execute(cmd).unwrap();
    }
    let ids: Vec<ObjectId> = doc.project().board.vias.iter().map(|v| ObjectId::Via(v.id)).collect();
    doc.execute(set_all(doc.project(), &ids, Prop::ViaDrill, Value::Length(mm(1.0))).unwrap()).unwrap();
    assert!(doc.project().board.vias.iter().all(|v| v.drill == mm(0.55)));
}

/// Drawings share width, layer and line style; filled only when all can fill, dash
/// lengths only when all are dashed. The board outline keeps its layer.
#[test]
fn drawings_share_width_layer_fill_and_line_style() {
    let mut doc = Document::new(Project::new("T"));
    let silk = LayerId::TOP_SILK;
    let graphic = |layer, shape| BoardGraphic { id: Id::new(), layer, shape };
    let rect = graphic(
        silk,
        Shape::Rect { a: Point::ZERO, b: Point::mm(2.0, 1.0), width: mm(0.15), fill: false, dash: None, radius: 0 },
    );
    let circle = graphic(
        silk,
        Shape::Circle { center: Point::mm(5.0, 0.0), radius: mm(1.0), width: mm(0.15), fill: true, dash: None },
    );
    let line = graphic(silk, Shape::line(Point::ZERO, Point::mm(3.0, 0.0), mm(0.2)));
    let outline = graphic(LayerId::OUTLINE, Shape::rect(Point::ZERO, Point::mm(10.0, 10.0), mm(0.1)));
    let objects = [&rect, &circle, &line, &outline].map(|g| Object::BoardGraphic(g.clone())).to_vec();
    doc.execute(editor_core::Command::Insert { objects }).unwrap();
    let id = |g: &BoardGraphic| ObjectId::BoardGraphic(g.id);

    let shapes = [id(&rect), id(&circle)];
    assert_eq!(value(&doc, &shapes, Prop::Width), Some(Some(Value::Length(mm(0.15)))));
    assert_eq!(value(&doc, &shapes, Prop::Filled), Some(None), "mixed");
    assert_eq!(value(&doc, &shapes, Prop::Layer), Some(Some(Value::Layer(silk))));
    assert_eq!(value(&doc, &shapes, Prop::Dashed), None, "a filled one is solid");
    // Unfilled, both can be dashed; then their dash lengths show.
    doc.execute(set_all(doc.project(), &shapes, Prop::Filled, Value::Flag(false)).unwrap()).unwrap();
    assert_eq!(value(&doc, &shapes, Prop::Dashed), Some(Some(Value::Flag(false))));
    assert_eq!(value(&doc, &shapes, Prop::DashLength), None);
    doc.execute(set_all(doc.project(), &shapes, Prop::Dashed, Value::Flag(true)).unwrap()).unwrap();
    doc.execute(set_all(doc.project(), &shapes, Prop::GapLength, Value::Length(mm(0.3))).unwrap()).unwrap();
    let gap = |g: &BoardGraphic| doc.project().board.graphics.get(g.id).unwrap().shape.dash().unwrap().gap;
    assert_eq!((gap(&rect), gap(&circle)), (mm(0.3), mm(0.3)));
    assert_eq!(value(&doc, &shapes, Prop::DashLength), Some(Some(Value::Length(Dash::default().dash))));

    // Rectangles have a corner radius; with a circle there's none to share.
    assert_eq!(value(&doc, &shapes, Prop::CornerRadius), None);
    let rects = [id(&rect)];
    doc.execute(set_all(doc.project(), &rects, Prop::CornerRadius, Value::Length(mm(0.4))).unwrap()).unwrap();
    assert_eq!(value(&doc, &rects, Prop::CornerRadius), Some(Some(Value::Length(mm(0.4)))));

    // A line can't fill: no Filled row with it, but the rest.
    let with_line = [id(&rect), id(&line)];
    assert_eq!(value(&doc, &with_line, Prop::Filled), None);
    assert_eq!(value(&doc, &with_line, Prop::Width), Some(None));
    doc.execute(set_all(doc.project(), &with_line, Prop::Layer, Value::Layer(LayerId::BOTTOM_SILK)).unwrap()).unwrap();
    assert_eq!(value(&doc, &with_line, Prop::Layer), Some(Some(Value::Layer(LayerId::BOTTOM_SILK))));
    // With the outline selected there's no Layer row.
    assert_eq!(value(&doc, &[id(&rect), id(&outline)], Prop::Layer), None);
    // The outline has a width like the rest.
    assert!(value(&doc, &[id(&rect), id(&outline)], Prop::Width).is_some());
}
