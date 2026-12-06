//! Conversion of hand-made EasyEDA Pro documents (in EasyEDA's format; not EasyEDA's
//! library data).

use easyeda::{Fetched, footprint, import, symbol};
use model::*;
use serde_json::json;

const NOTICE: &str = "Example notice: keep this with the data.";

/// A two-unit symbol: unit 1 has IN (input), OUT, GND twice on one spot (stacked) and NC
/// twice elsewhere (renamed); its pins are 50 mil off the 100 mil grid in y.
fn symbol_doc() -> String {
    [
        r#"["DOCTYPE","SYMBOL","1.1"]"#.to_string(),
        format!(r#"["HEAD",{{"originX":0,"originY":0,"version":"2","license":"{NOTICE}"}}]"#),
        r#"["PART","DUAL.1",{"BBOX":[-20,-25,20,25]}]"#.into(),
        r#"["RECT","e1",-10,25,10,-25,0,0,0,"st1",0]"#.into(),
        r#"["PIN","e2",1,null,-20,15,10,0,null,0,0,1]"#.into(),
        r#"["ATTR","e3","e2","NAME","IN",false,true,0,0,0,"st3",0]"#.into(),
        r#"["ATTR","e4","e2","NUMBER","1",false,true,0,0,0,"st3",0]"#.into(),
        r#"["ATTR","e5","e2","Pin Type","IN",false,false,0,0,0,"st3",0]"#.into(),
        r#"["PIN","e6",1,null,20,15,10,180,null,0,0,1]"#.into(),
        r#"["ATTR","e7","e6","NAME","OUT",false,true,0,0,0,"st3",0]"#.into(),
        r#"["ATTR","e8","e6","NUMBER","2",false,false,0,0,0,"st3",0]"#.into(),
        r#"["ATTR","e9","e6","Pin Type","OUT",false,false,0,0,0,"st3",0]"#.into(),
        r#"["PIN","e10",1,null,0,-35,10,90,null,0,0,1]"#.into(),
        r#"["ATTR","e11","e10","NAME","GND",false,true,0,0,0,"st3",0]"#.into(),
        r#"["ATTR","e12","e10","NUMBER","3",false,true,0,0,0,"st3",0]"#.into(),
        r#"["PIN","e13",1,null,0,-35,10,90,null,0,0,1]"#.into(),
        r#"["ATTR","e14","e13","NAME","GND",false,true,0,0,0,"st3",0]"#.into(),
        r#"["ATTR","e15","e13","NUMBER","4",false,true,0,0,0,"st3",0]"#.into(),
        r#"["PIN","e16",1,null,-20,-15,10,0,null,0,0,1]"#.into(),
        r#"["ATTR","e17","e16","NAME","NC",false,true,0,0,0,"st3",0]"#.into(),
        r#"["ATTR","e18","e16","NUMBER","5",false,true,0,0,0,"st3",0]"#.into(),
        r#"["PIN","e19",1,null,20,-15,10,180,null,0,0,1]"#.into(),
        r#"["ATTR","e20","e19","NAME","NC",false,true,0,0,0,"st3",0]"#.into(),
        r#"["ATTR","e21","e19","NUMBER","6",false,true,0,0,0,"st3",0]"#.into(),
        r#"["PART","DUAL.2",{"BBOX":[-10,-10,10,10]}]"#.into(),
        r#"["POLY","e22",[-5,-5,5,0,-5,5,-5,-5],false,"st1",0]"#.into(),
        r#"["PIN","e23",1,null,-20,0,10,0,null,0,0,1]"#.into(),
        r#"["ATTR","e24","e23","NAME","",false,true,0,0,0,"st3",0]"#.into(),
        r#"["ATTR","e25","e23","NUMBER","7",false,true,0,0,0,"st3",0]"#.into(),
        r#"["ARC","e26",0,10,7.0710678,7.0710678,10,0,"st1",0]"#.into(),
        r#"["BEZIER","e27",[0,0,1,1,2,2,3,3],"st1",0]"#.into(),
    ]
    .join("\n")
}

/// A footprint: SMD rect pad 1, round-rect 2 on the back, THT circle 3, oval slot 4
/// (hole turned by 90°), a non-plated hole, a polygon pad 6, an exposed pad 7 with paste
/// drawn over it, silkscreen with an arc, a filled body outline and a 3D pin outline.
fn footprint_doc() -> String {
    [
        r#"["DOCTYPE","FOOTPRINT","1.8"]"#.to_string(),
        format!(r#"["HEAD",{{"editorVersion":"2","title":"TEST-FP","license":"{NOTICE}"}}]"#),
        r#"["CANVAS",0,0,"mm",10,10,0.03937,0.03937]"#.into(),
        r#"["PAD","e1",0,"",1,"1",-100,50,0,null,["RECT",40,20,0],[],0,0,0,1,0,null,null,null,null,0]"#.into(),
        r#"["PAD","e2",0,"",2,"2",100,50,90,null,["RECT",40,20,25],[],0,0,0,1,0,null,null,null,null,0]"#.into(),
        r#"["PAD","e3",0,"",12,"3",-100,-50,0,["ROUND",30,30],["ELLIPSE",60,60],[],0,0,0,1,0,null,null,null,null,0]"#.into(),
        r#"["PAD","e4",0,"",12,"4",100,-50,0,["SLOT",50,30],["OVAL",50,80],[],0,0,90,1,0,null,null,null,null,0]"#.into(),
        r#"["PAD","e5",0,"",12,"",0,-150,0,["ROUND",40,40],["ELLIPSE",40,40],[],0,0,0,0,0,null,null,null,null,0]"#.into(),
        r#"["PAD","e6",0,"",1,"6",0,150,0,["ROUND",0,0],["POLY",[-10,140,"L",10,140,10,160,-10,160,-10,140]],[],0,0,0,1,0,null,null,null,null,0]"#.into(),
        r#"["PAD","e7",0,"",1,"7",0,0,0,null,["RECT",80,80,0],[],0,0,0,1,0,null,null,null,null,0]"#.into(),
        r#"["FILL","e8",0,"",7,0,0,[[-30,-30,"L",30,-30,30,30,-30,30,-30,-30]],0]"#.into(),
        r#"["POLY","e9",0,"",3,10,[-150,100,"L",150,100,"ARC",90,200,50],0]"#.into(),
        r#"["FILL","e10",0,"",48,0,0,[[-140,-90,"L",140,-90,140,90,-140,90,-140,-90]],0]"#.into(),
        r#"["FILL","e11",0,"",50,0,0,[["CIRCLE",0,0,5]],0]"#.into(),
        r#"["POLY","e12",0,"",14,10,[0,0,"L",10,10],0]"#.into(),
        r#"["STRING","e13",0,"",3,0,0,"text"]"#.into(),
    ]
    .join("\n")
}

fn mm(v: f64) -> Coord {
    (v * 1e6).round() as Coord
}

fn mil(v: f64) -> Coord {
    (v * 25_400.0).round() as Coord
}

#[test]
fn symbols_convert_with_units_pins_and_numbers() {
    let s = symbol::convert(&symbol_doc(), "C1", "DUAL").unwrap();
    assert_eq!(s.units.len(), 2);
    assert_eq!(s.unit_names, ["A", "B"]);
    assert_eq!((s.units[0].name.as_str(), s.units[1].name.as_str()), ("DUAL A", "DUAL B"));
    let u = &s.units[0];
    let pin = |n: &str| u.pins.iter().find(|p| p.name == n).unwrap_or_else(|| panic!("pin {n}"));
    // 10 mil units, moved 50 mil down so the pins are on the 100 mil grid.
    assert_eq!(pin("IN").pos, Point::new(mm(-5.08), mm(2.54)));
    assert_eq!(pin("IN").length, mm(2.54));
    assert_eq!(pin("IN").kind, PinKind::Input);
    assert_eq!(pin("OUT").kind, PinKind::Output);
    assert_eq!(pin("OUT").direction, Angle::deg(180.0));
    assert!(!pin("OUT").show_pad, "its number is hidden");
    assert_eq!(pin("GND").kind, PinKind::Passive);
    // GND twice on one spot: one pin with both numbers; NC twice: renamed by number.
    assert_eq!(u.pins.len(), 5);
    let gnd = pin("GND").id;
    let numbers: Vec<&str> = s.numbers.iter().filter(|n| n.1 == gnd).map(|n| n.2.as_str()).collect();
    assert_eq!(numbers, ["3", "4"]);
    assert!(u.pins.iter().any(|p| p.name == "NC_5") && u.pins.iter().any(|p| p.name == "NC_6"));
    for p in u.pins.iter() {
        assert_eq!((p.pos.x % mm(2.54), p.pos.y % mm(2.54)), (0, 0), "{} on the grid", p.name);
    }
    assert!(u.texts.iter().any(|t| t.text == "${REF}") && u.texts.iter().any(|t| t.text == "${VALUE}"));
    // Unit B: a nameless pin takes its number, the arc goes through its middle point.
    let b = &s.units[1];
    assert_eq!(b.pins.iter().next().unwrap().name, "7");
    assert!(!b.pins.iter().next().unwrap().show_name);
    assert!(b.graphics.iter().any(|g| matches!(g, Shape::Polygon { .. })), "{:?}", b.graphics);
    let Some(Shape::Arc { center, radius, sweep, .. }) = b.graphics.iter().find(|g| matches!(g, Shape::Arc { .. }))
    else {
        panic!("no arc: {:?}", b.graphics);
    };
    assert!((*center - Point::ZERO).length() < 3.0 && (radius - mm(2.54)).abs() < 3, "{center:?} {radius}");
    assert!((sweep + 90.0).abs() < 1e-3, "clockwise from the top to the right: {sweep}");
    assert_eq!(s.warnings, ["1 bezier shape(s) skipped"]);
    // The same document gives the same ids (re-imports update in place).
    assert_eq!(
        symbol::convert(&symbol_doc(), "C1", "DUAL").unwrap().units[0].pins.iter().next().unwrap().id,
        u.pins.iter().next().unwrap().id
    );
}

#[test]
fn footprints_convert_pads_layers_and_courtyard() {
    let f = footprint::convert(&footprint_doc(), "uuid-1", "TEST-FP").unwrap();
    let fp = &f.footprint;
    let pad = |n: &str| fp.pads.iter().find(|p| p.name == n).unwrap_or_else(|| panic!("pad {n}"));
    assert_eq!(pad("1").pos, Point::new(mil(-100.0), mil(50.0)));
    assert_eq!((pad("1").shape.clone(), pad("1").size), (PadShape::Rect, Size::new(mil(40.0), mil(20.0))));
    assert!(matches!(pad("1").kind, PadKind::Smd) && !pad("1").back);
    assert_eq!(pad("2").shape, PadShape::RoundRect { ratio: 0.25 });
    assert!(pad("2").back);
    assert_eq!(pad("2").rotation, Angle::deg(90.0));
    assert_eq!(pad("3").shape, PadShape::Circle);
    assert_eq!(pad("3").kind, PadKind::ThroughHole { drill: Size::new(mil(30.0), mil(30.0)) });
    // The slot is turned with its hole: along the oval's long side.
    assert_eq!(pad("4").shape, PadShape::Oval);
    assert_eq!(pad("4").kind, PadKind::ThroughHole { drill: Size::new(mil(30.0), mil(50.0)) });
    assert_eq!(pad("").kind, PadKind::NonPlatedHole { drill: Size::new(mil(40.0), mil(40.0)) });
    // A polygon pad, relative to its position; a hole of size 0 is none.
    let PadShape::Polygon { points } = &pad("6").shape else { panic!("{:?}", pad("6").shape) };
    assert!(points.contains(&Point::new(mil(-10.0), mil(-10.0))) && points.len() == 4, "{points:?}");
    assert!(matches!(pad("6").kind, PadKind::Smd));
    // Paste drawn over the exposed pad: it has none of its own.
    assert!(!pad("7").paste && pad("1").paste);
    let on = |l: FootprintLayer| fp.graphics.iter().filter(move |g| g.layer == l);
    assert_eq!(on(FootprintLayer::SolderPaste).count(), 1);
    // Silkscreen: a line, then an arc to (200, 50) sweeping 90° counterclockwise, so
    // about (200, 100).
    let silk: Vec<&Shape> = on(FootprintLayer::Silkscreen).map(|g| &g.shape).collect();
    assert!(matches!(silk[0], Shape::Line { width, .. } if *width == mil(10.0)), "{silk:?}");
    let Shape::Arc { center, radius, sweep, .. } = silk[1] else { panic!("{silk:?}") };
    let near = |a: Point, b: Point| (a - b).length() < 3.0;
    assert!(near(*center, Point::new(mil(200.0), mil(100.0))) && (radius - mil(50.0)).abs() < 3, "{center:?} {radius}");
    assert!((sweep - 90.0).abs() < 1e-3, "{sweep}");
    // The filled body is an outline on the fabrication layer; the 3D pin outline is left out.
    let fab: Vec<&Shape> = on(FootprintLayer::Fabrication).map(|g| &g.shape).collect();
    assert!(matches!(fab[..], [Shape::Polygon { fill: false, .. }]), "{fab:?}");
    // A courtyard around pads and body.
    let court: Vec<&Shape> = on(FootprintLayer::Courtyard).map(|g| &g.shape).collect();
    let Shape::Rect { a, b, .. } = court[0] else { panic!("{court:?}") };
    assert!(a.x < mil(-140.0) && b.x > mil(140.0) && a.y < mil(-150.0) && b.y > mil(160.0), "{a:?} {b:?}");
    assert!(fp.texts.iter().any(|t| t.text.text == "${REF}" && t.layer == FootprintLayer::Silkscreen));
    assert_eq!(f.warnings, ["1 shape(s) on EasyEDA layer 14 skipped", "1 string record(s) skipped"]);
}

fn device(code: &str) -> serde_json::Value {
    json!({
        "uuid": "dev-1",
        "display_title": "DUAL-TITLE",
        "description": "A test part",
        "creator": {"nickname": "LCSC"},
        "footprint": {"display_title": "TEST-FP"},
        "attributes": {
            "Supplier Part": code,
            "Manufacturer": "ACME",
            "Manufacturer Part": "DUAL-1",
            "Datasheet": "https://example.com/dual.pdf",
            "JLCPCB Part Class": "Extended Part",
            "Designator": "U?",
            "Symbol": "sym-1",
            "Footprint": "fp-1",
        }
    })
}

#[test]
fn parts_connect_pads_to_pins_and_keep_their_source() {
    let item = Fetched {
        code: "C1".into(),
        device: device("C1"),
        symbol: Some(symbol_doc()),
        footprint: Some(footprint_doc()),
    };
    let out = import(std::slice::from_ref(&item));
    assert!(out.errors.is_empty(), "{:?}", out.errors);
    assert_eq!((out.symbols.len(), out.footprints.len(), out.parts.len()), (2, 1, 1));
    let part = &out.parts[0];
    assert_eq!((part.name.as_str(), part.prefix.as_str(), part.default_value.as_str()), ("DUAL-1", "U", "DUAL-1"));
    assert_eq!(part.properties["LCSC"], "C1");
    assert_eq!(part.properties["MPN"], "DUAL-1");
    assert_eq!(part.properties["Manufacturer"], "ACME");
    assert_eq!(part.properties["JLCPCB part class"], "Extended Part");
    // Pads 1–7 by number: 1, 2, 3 (GND), 4 (GND, stacked), 6 (NC_6), 7 (unit B); not 5's
    // pad (none) nor the nameless hole.
    let v = &part.variants[0];
    assert_eq!(v.footprint, Some(out.footprints[0].id));
    assert_eq!(v.connections.len(), 6);
    assert!(out.warnings.iter().any(|w| w.contains("pad(s) of TEST-FP have no pin")), "{:?}", out.warnings);
    // Every object keeps the source and the notice, verbatim.
    let a = part.attribution.as_ref().unwrap();
    assert_eq!((a.source.as_str(), a.reference.as_str(), a.notice.as_str()), (easyeda::part::OFFICIAL, "C1", NOTICE));
    assert!(a.links.iter().any(|l| l == "https://easyeda.com") && a.links.iter().any(|l| l.contains("C1")));
    assert_eq!(out.footprints[0].attribution.as_ref().unwrap().reference, "TEST-FP");
    assert!(out.symbols.iter().all(|s| s.attribution.as_ref().is_some_and(|a| a.notice == NOTICE)));
    // Into a library, and again: updated in place.
    let mut lib = view::LibraryDoc::new(Library::new("LCSC"));
    let (added, _) = lib.upsert(out.symbols.clone(), out.footprints.clone(), out.parts.clone()).unwrap();
    assert_eq!(added, 4);
    assert!(lib.library().validate().is_empty(), "{:?}", lib.library().validate());
    let again = import(&[item]);
    assert_eq!(lib.upsert(again.symbols, again.footprints, again.parts).unwrap(), (0, 4));

    // Without a footprint: a "no footprint" variant; without a symbol: an error.
    let bare = Fetched { code: "C2".into(), device: device("C2"), symbol: Some(symbol_doc()), footprint: None };
    let none = Fetched { code: "C3".into(), device: device("C3"), symbol: None, footprint: None };
    let out = import(&[bare, none]);
    assert_eq!(out.parts.len(), 1);
    assert_eq!(out.parts[0].variants[0].footprint, None);
    assert_eq!(out.errors, ["C3: no symbol"]);
}

#[test]
fn encrypted_documents_decrypt() {
    use aes_gcm::aead::{Aead, KeyInit};
    use std::io::Write;
    let key = [7u8; 32];
    let iv = [9u8; 12];
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    gz.write_all(footprint_doc().as_bytes()).unwrap();
    let plain = gz.finish().unwrap();
    let cipher = aes_gcm::Aes256Gcm::new_from_slice(&key).unwrap();
    let sealed = cipher.encrypt(&aes_gcm::Nonce::try_from(&iv[..]).unwrap(), &plain[..]).unwrap();
    let hex = |b: &[u8]| b.iter().map(|x| format!("{x:02x}")).collect::<String>();
    assert_eq!(easyeda::api::decrypt(&sealed, &hex(&key), &hex(&iv)).unwrap(), footprint_doc());
    assert!(easyeda::api::decrypt(&sealed, &hex(&[8u8; 32]), &hex(&iv)).is_err(), "wrong key");
}

#[test]
fn manufacturers_lose_their_chinese_name() {
    use easyeda::part::manufacturer;
    assert_eq!(manufacturer("TI(德州仪器)"), "TI");
    assert_eq!(manufacturer("HXY MOSFET(华轩阳电子)"), "HXY MOSFET");
    assert_eq!(manufacturer("Analog Devices (ADI)"), "Analog Devices (ADI)");
    assert_eq!(manufacturer("UNI-ROYAL(厚声)"), "UNI-ROYAL");
}
