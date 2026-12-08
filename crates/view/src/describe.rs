//! Short names of objects for lists the user picks from ("Track · GND · Top Copper").

use editor_core::copper::CopperItem;
use model::*;

use editor_core::DocCore;

/// What `id` is, with what tells it apart from its neighbours: its reference, net or
/// layer.
pub fn name(doc: &DocCore, id: ObjectId) -> String {
    let p = doc.project();
    let layer = |l: LayerId| p.board.layers.iter().find(|x| x.id == l).map_or(String::new(), |x| x.name.clone());
    let refdes = |component: Id| p.schematic.components.get(component).map_or("?".into(), |c| c.refdes.clone());
    let wire_net = || doc.connectivity().net_of(id).map(|n| n.name.clone());
    let copper_net = |item| doc.copper().net_of(item).map(str::to_string);
    let image_name = |image: Option<Id>| image.and_then(|i| p.images.get(i)).map_or(String::new(), |i| i.name.clone());
    let parts: Vec<String> = match id {
        ObjectId::Sheet(s) => vec!["Sheet".into(), p.schematic.sheets.get(s).map_or(String::new(), |s| s.name.clone())],
        ObjectId::Component(c) => vec!["Component".into(), refdes(c)],
        ObjectId::Symbol(s) => {
            let c = p.schematic.symbols.get(s).and_then(|s| p.schematic.components.get(s.component));
            vec!["Symbol".into(), c.map_or("?".into(), |c| format!("{} {}", c.refdes, c.value))]
        }
        ObjectId::Wire(_) => vec![Some("Wire".into()), wire_net()].into_iter().flatten().collect(),
        ObjectId::BusWire(_) => vec!["Bus".into()],
        ObjectId::BusEntry(_) => vec!["Bus entry".into()],
        ObjectId::Junction(_) => vec![Some("Junction".into()), wire_net()].into_iter().flatten().collect(),
        ObjectId::NoConnect(_) => vec!["No-connect flag".into()],
        ObjectId::PowerFlag(_) => vec!["Power flag".into()],
        ObjectId::Label(l) => vec!["Label".into(), p.schematic.labels.get(l).map_or(String::new(), |l| l.name.clone())],
        ObjectId::SchText(t) => {
            vec!["Text".into(), p.schematic.texts.get(t).map_or(String::new(), |t| excerpt(&t.text.text))]
        }
        ObjectId::SchGraphic(g) => {
            vec![p.schematic.graphics.get(g).map_or("Graphic", |g| shape_name(&g.shape)).into()]
        }
        ObjectId::SymbolField(f) => match p.schematic.fields.get(f) {
            Some(f) => {
                let c = p.schematic.symbols.get(f.symbol).map(|s| s.component);
                vec![format!("{} text", f.label()), c.map_or("?".into(), refdes)]
            }
            None => vec!["Text".into()],
        },
        ObjectId::Footprint(f) => {
            vec!["Footprint".into(), p.board.footprints.get(f).map_or("?".into(), |f| refdes(f.component))]
        }
        ObjectId::FootprintField(f) => match p.board.fields.get(f) {
            Some(f) => {
                let c = p.board.footprints.get(f.footprint).map(|f| f.component);
                vec![format!("{} text", f.label()), c.map_or("?".into(), refdes)]
            }
            None => vec!["Text".into()],
        },
        ObjectId::Track(t) => {
            let track = p.board.tracks.get(t);
            let kind = if track.is_some_and(|t| t.mid.is_some()) { "Arc track" } else { "Track" };
            [Some(kind.into()), copper_net(CopperItem::Track(t)), track.map(|t| layer(t.layer))]
                .into_iter()
                .flatten()
                .collect()
        }
        ObjectId::Via(v) => [Some("Via".into()), copper_net(CopperItem::Via(v))].into_iter().flatten().collect(),
        ObjectId::Zone(z) => match p.board.zones.get(z) {
            Some(z) if z.net.is_empty() => vec!["Zone".into(), layer(z.layer)],
            Some(z) => vec!["Zone".into(), doc.copper().zone_net(z).to_string(), layer(z.layer)],
            None => vec!["Zone".into()],
        },
        ObjectId::Keepout(_) => vec!["Keepout".into()],
        ObjectId::BoardGraphic(g) => match p.board.graphics.get(g) {
            Some(g) => vec![shape_name(&g.shape).into(), layer(g.layer)],
            None => vec!["Graphic".into()],
        },
        ObjectId::BoardText(t) => match p.board.texts.get(t) {
            Some(t) => vec!["Text".into(), excerpt(&t.text.text), layer(t.layer)],
            None => vec!["Text".into()],
        },
        ObjectId::LibSymbol(_) => vec!["Symbol".into()],
        ObjectId::LibFootprint(_) => vec!["Footprint".into()],
        ObjectId::LibPart(_) => vec!["Part".into()],
        ObjectId::SchImage(i) => vec!["Image".into(), image_name(p.schematic.images.get(i).map(|i| i.image))],
        ObjectId::BoardImage(i) => match p.board.images.get(i) {
            Some(i) => vec!["Image".into(), image_name(Some(i.image)), layer(i.layer)],
            None => vec!["Image".into()],
        },
        ObjectId::Image(i) => vec!["Image file".into(), image_name(Some(i))],
    };
    parts.into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ")
}

/// A drawing's kind: "Line", "Arc", "Circle", "Rectangle" or "Polygon".
pub fn shape_name(s: &Shape) -> &'static str {
    match s {
        Shape::Line { .. } => "Line",
        Shape::Arc { .. } => "Arc",
        Shape::Circle { .. } => "Circle",
        Shape::Rect { .. } => "Rectangle",
        Shape::Polygon { .. } => "Polygon",
    }
}

/// The first line of a text, cut to 24 characters, in quotes.
fn excerpt(text: &str) -> String {
    let line = text.lines().next().unwrap_or("");
    let cut: String = line.chars().take(24).collect();
    let more = cut.len() < line.len() || text.lines().nth(1).is_some();
    format!("“{cut}{}”", if more { "…" } else { "" })
}
