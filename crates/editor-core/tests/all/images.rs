//! Images on the board and on sheets: placing, moving, deleting, copying.

use editor_core::clip;
use editor_core::{Command, CommandError, Editor};
use model::*;

const SVG: &str = "<svg xmlns='http://www.w3.org/2000/svg' width='20' height='10'><rect width='20' height='10'/></svg>";

fn at(x: f64, y: f64) -> Placement {
    Placement {
        pos: Point::mm(x, y),
        size: Size { w: mm(4.0), h: mm(2.0) },
        rotation: Angle::ZERO,
        mirror: false,
        invert: false,
    }
}

/// A board image and a schematic image of one file.
fn editor_with_images() -> (Editor, Id, Id, Id) {
    let mut ed = Editor::new(Project::new("t"));
    let file = ImageFile { id: Id::new(), name: "logo.svg".into(), svg: SVG.into() };
    let sheet = ed.project().schematic.root_sheet().unwrap();
    let board = BoardImage { id: Id::new(), image: file.id, layer: LayerId::TOP_SILK, at: at(10.0, 10.0) };
    let sch = SchImage { id: Id::new(), image: file.id, sheet, at: at(50.0, 50.0) };
    let (f, b, s) = (file.id, board.id, sch.id);
    ed.execute(Command::Insert {
        objects: vec![Object::Image(file), Object::BoardImage(board), Object::SchImage(sch)],
    })
    .unwrap();
    (ed, f, b, s)
}

#[test]
fn images_move_turn_and_check_their_references() {
    let (mut ed, file, board, sch) = editor_with_images();
    ed.execute(Command::Rotate {
        ids: vec![ObjectId::BoardImage(board)],
        center: Point::mm(0.0, 0.0),
        angle: Angle::DEG90,
        keep_connected: false,
    })
    .unwrap();
    let b = ed.project().board.images.get(board).unwrap();
    assert_eq!((b.at.pos, b.at.rotation), (Point::mm(-10.0, 10.0), Angle::DEG90));
    // Board objects don't mirror; schematic images do.
    assert!(
        ed.execute(Command::Mirror { ids: vec![ObjectId::BoardImage(board)], axis_x: 0, keep_connected: false })
            .is_err()
    );
    ed.execute(Command::Mirror { ids: vec![ObjectId::SchImage(sch)], axis_x: 0, keep_connected: false }).unwrap();
    let s = ed.project().schematic.images.get(sch).unwrap();
    assert_eq!((s.at.pos, s.at.mirror), (Point::mm(-50.0, 50.0), true));

    let missing = BoardImage { id: Id::new(), image: Id::new(), layer: LayerId::TOP_SILK, at: at(0.0, 0.0) };
    assert!(matches!(
        ed.execute(Command::Insert { objects: vec![Object::BoardImage(missing)] }),
        Err(CommandError::NotFound(_))
    ));
    let flat = BoardImage {
        id: Id::new(),
        image: file,
        layer: LayerId::TOP_SILK,
        at: Placement { size: Size { w: mm(1.0), h: 0 }, ..at(0.0, 0.0) },
    };
    assert!(ed.execute(Command::Insert { objects: vec![Object::BoardImage(flat)] }).is_err());
    let clash = ImageFile { id: Id::new(), name: "LOGO.svg".into(), svg: SVG.into() };
    assert!(ed.execute(Command::Insert { objects: vec![Object::Image(clash)] }).is_err(), "names are unique");
    let folder = ImageFile { id: Id::new(), name: "a/b.svg".into(), svg: SVG.into() };
    assert!(ed.execute(Command::Insert { objects: vec![Object::Image(folder)] }).is_err());
    assert!(ed.project().validate().is_empty());
}

#[test]
fn the_last_copy_takes_the_file_along() {
    let (mut ed, file, board, sch) = editor_with_images();
    assert!(matches!(
        ed.execute(Command::Delete { ids: vec![ObjectId::Image(file)] }),
        Err(CommandError::Forbidden(_))
    ));
    ed.execute(Command::Delete { ids: vec![ObjectId::BoardImage(board)] }).unwrap();
    assert!(ed.project().images.contains(file), "still on the schematic");
    ed.execute(Command::Delete { ids: vec![ObjectId::SchImage(sch)] }).unwrap();
    assert!(ed.project().images.is_empty());
    ed.undo();
    assert!(ed.project().images.contains(file));
    assert!(ed.project().schematic.images.contains(sch));
    assert!(ed.project().validate().is_empty());
}

#[test]
fn copies_carry_their_file() {
    let (mut ed, file, board, sch) = editor_with_images();
    // Within the project the file is shared.
    let (c, _) = clip::copy(ed.project(), &[ObjectId::BoardImage(board)], Point::ZERO).unwrap();
    assert_eq!(c.content.len(), 1);
    ed.execute(Command::Paste { clip: c, sheet: None, at: Point::mm(5.0, 0.0) }).unwrap();
    assert_eq!(ed.project().images.len(), 1);
    assert_eq!(ed.project().board.images.len(), 2);
    assert!(ed.project().board.images.iter().all(|i| i.image == file));

    // Into another project it brings it along, through the clipboard's text.
    let (c, _) = clip::copy(ed.project(), &[ObjectId::SchImage(sch)], Point::ZERO).unwrap();
    let c = clip::Clip::from_text(&c.to_text()).unwrap().unwrap();
    let mut other = Editor::new(Project::new("other"));
    let taken =
        ImageFile { id: Id::new(), name: "logo.svg".into(), svg: "<svg xmlns='http://www.w3.org/2000/svg'/>".into() };
    other.execute(Command::Insert { objects: vec![Object::Image(taken)] }).unwrap();
    other.execute(Command::Paste { clip: c, sheet: None, at: Point::ZERO }).unwrap();
    let p = other.project();
    let pasted = p.schematic.images.iter().next().unwrap();
    let f = p.images.get(pasted.image).unwrap();
    assert_eq!((f.name.as_str(), f.svg.as_str()), ("logo-2.svg", SVG), "a free name for a different file");
    assert!(p.validate().is_empty(), "{:?}", p.validate());
}

#[test]
fn deleting_a_sheet_deletes_its_images() {
    let mut ed = Editor::new(Project::new("t"));
    let root = ed.project().schematic.root_sheet().unwrap();
    let sub = Sheet {
        id: Id::new(),
        name: "Sub".into(),
        parent: Some(root),
        pos: Point::ZERO,
        size: Size { w: mm(20.0), h: mm(10.0) },
        page: Page::default(),
        title_block: None,
    };
    let file = ImageFile { id: Id::new(), name: "x.svg".into(), svg: SVG.into() };
    let image = SchImage { id: Id::new(), image: file.id, sheet: sub.id, at: at(1.0, 1.0) };
    let sub_id = sub.id;
    ed.execute(Command::Insert { objects: vec![Object::Sheet(sub), Object::Image(file), Object::SchImage(image)] })
        .unwrap();
    ed.execute(Command::Delete { ids: vec![ObjectId::Sheet(sub_id)] }).unwrap();
    assert!(ed.project().schematic.images.is_empty());
    assert!(ed.project().images.is_empty());
}

#[test]
fn drc_reports_images_that_leave_no_mark() {
    let (mut ed, file, board, _) = editor_with_images();
    let copper = editor_core::copper::BoardConnectivity::default();
    let images = |p: &Project| {
        editor_core::drc::run(p, &copper).into_iter().filter(|v| v.kind == ViolationKind::Image).collect::<Vec<_>>()
    };
    assert!(images(ed.project()).is_empty());
    let mut f = ed.project().images.get(file).unwrap().clone();
    f.svg = String::new();
    ed.execute(Command::Update { objects: vec![Object::Image(f)] }).unwrap();
    let found = images(ed.project());
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].objects, [ObjectId::BoardImage(board)]);
    assert!(found[0].message.contains("missing"), "{}", found[0].message);
}
