//! Hand-made EasyEDA Pro documents for tests (in EasyEDA's format, not EasyEDA's library
//! data, which must not be committed).

use serde_json::json;

/// The licence notice of the sample documents.
pub const NOTICE: &str = "Example notice: keep this with the data.";

/// A two-unit symbol: unit 1 has IN (input), OUT, GND twice on one spot (stacked) and NC
/// twice elsewhere (renamed); its pins are 50 mil off the 100 mil grid in y.
pub fn symbol_doc() -> String {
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
pub fn footprint_doc() -> String {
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

/// A device (attributes) of LCSC part `code` with those documents.
pub fn device(code: &str) -> serde_json::Value {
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

/// A sample part: [`device`], [`symbol_doc`] and [`footprint_doc`].
pub fn fetched(code: &str) -> crate::Fetched {
    crate::Fetched {
        code: code.into(),
        device: device(code),
        symbol: Some(symbol_doc()),
        footprint: Some(footprint_doc()),
    }
}
