//! Editing several selected objects at once (the Properties panel): the properties all of
//! them have, their shared value (or none when they differ), and one command setting it
//! on all of them.
//!
//! Positions are left out on purpose: one position for several objects would stack them.
//! Reference and value texts whose symbol or footprint is selected too ride along with
//! it and don't count.

use editor_core::Command;
use model::*;

/// A property several kinds of objects can share.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Prop {
    /// Tracks and drawings (their line width).
    Width,
    /// Tracks and zones: a copper layer.
    CopperLayer,
    /// Board drawings (not the outline) and board texts: any layer but the outline.
    Layer,
    /// Rectangles, circles and polygons.
    Filled,
    /// Rectangles.
    CornerRadius,
    /// Drawings not filled.
    Dashed,
    /// Dashed drawings: the dash and gap lengths.
    DashLength,
    GapLength,
    /// Tracks, vias and footprints.
    Locked,
    ViaDiameter,
    ViaDrill,
    /// Schematic and board texts, reference and value texts.
    TextSize,
    TextBold,
    /// Reference and value texts.
    Visible,
    /// Symbols and footprints.
    Rotation,
    /// Symbols.
    Mirrored,
}

impl Prop {
    /// In the order the panel shows them.
    pub const ALL: [Prop; 16] = [
        Prop::CopperLayer,
        Prop::Layer,
        Prop::Width,
        Prop::Filled,
        Prop::CornerRadius,
        Prop::Dashed,
        Prop::DashLength,
        Prop::GapLength,
        Prop::ViaDiameter,
        Prop::ViaDrill,
        Prop::TextSize,
        Prop::TextBold,
        Prop::Visible,
        Prop::Rotation,
        Prop::Mirrored,
        Prop::Locked,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Prop::Width => "Width",
            Prop::CopperLayer | Prop::Layer => "Layer",
            Prop::Filled => "Filled",
            Prop::CornerRadius => "Corner radius",
            Prop::Dashed => "Dashed",
            Prop::DashLength => "Dash",
            Prop::GapLength => "Gap",
            Prop::Locked => "Locked",
            Prop::ViaDiameter => "Via diameter",
            Prop::ViaDrill => "Via drill",
            Prop::TextSize => "Text size",
            Prop::TextBold => "Bold",
            Prop::Visible => "Visible",
            Prop::Rotation => "Rotation",
            Prop::Mirrored => "Mirrored",
        }
    }
}

/// A property's value.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Value {
    Length(Coord),
    Layer(LayerId),
    Flag(bool),
    Angle(Angle),
}

/// The property `prop` of `object`, if it has it.
fn get(object: &Object, prop: Prop) -> Option<Value> {
    use Object as O;
    Some(match (prop, object) {
        (Prop::Width, O::Track(t)) => Value::Length(t.width),
        (Prop::Width | Prop::Filled | Prop::CornerRadius | Prop::Dashed | Prop::DashLength | Prop::GapLength, _) => {
            shape_get(shape_of(object)?, prop)?
        }
        (Prop::Layer, O::BoardGraphic(g)) if g.layer != LayerId::OUTLINE => Value::Layer(g.layer),
        (Prop::Layer, O::BoardText(t)) => Value::Layer(t.layer),
        (Prop::Layer, O::BoardImage(i)) => Value::Layer(i.layer),
        (Prop::CopperLayer, O::Track(t)) => Value::Layer(t.layer),
        (Prop::CopperLayer, O::Zone(z)) => Value::Layer(z.layer),
        (Prop::Locked, O::Track(t)) => Value::Flag(t.locked),
        (Prop::Locked, O::Via(v)) => Value::Flag(v.locked),
        (Prop::Locked, O::Footprint(f)) => Value::Flag(f.locked),
        (Prop::ViaDiameter, O::Via(v)) => Value::Length(v.diameter),
        (Prop::ViaDrill, O::Via(v)) => Value::Length(v.drill),
        (Prop::TextSize | Prop::TextBold, _) => {
            let text = match object {
                O::SchText(t) => &t.text,
                O::BoardText(t) => &t.text,
                O::SymbolField(f) => &f.text,
                O::FootprintField(f) => &f.text,
                _ => return None,
            };
            if prop == Prop::TextSize { Value::Length(text.size) } else { Value::Flag(text.bold) }
        }
        (Prop::Visible, O::SymbolField(f)) => Value::Flag(!f.hidden),
        (Prop::Visible, O::FootprintField(f)) => Value::Flag(!f.hidden),
        (Prop::Rotation, O::Symbol(s)) => Value::Angle(s.rotation),
        (Prop::Rotation, O::Footprint(f)) => Value::Angle(f.rotation),
        (Prop::Mirrored, O::Symbol(s)) => Value::Flag(s.mirror),
        (Prop::Rotation, O::BoardImage(i)) => Value::Angle(i.at.rotation),
        (Prop::Rotation, O::SchImage(i)) => Value::Angle(i.at.rotation),
        (Prop::Mirrored, O::BoardImage(i)) => Value::Flag(i.at.mirror),
        (Prop::Mirrored, O::SchImage(i)) => Value::Flag(i.at.mirror),
        _ => return None,
    })
}

/// `object` with `prop` set to `value` (unchanged when it hasn't the property or the
/// value is of another kind). Via sizes keep the drill 0.05 mm inside the diameter.
fn set(object: &mut Object, prop: Prop, value: Value) {
    use Object as O;
    const RING: Coord = 50_000;
    match (prop, object, value) {
        (Prop::Width, O::Track(t), Value::Length(w)) => t.width = w,
        (
            Prop::Width | Prop::Filled | Prop::CornerRadius | Prop::Dashed | Prop::DashLength | Prop::GapLength,
            object,
            value,
        ) => {
            if let Some(shape) = shape_of_mut(object) {
                shape_set(shape, prop, value);
            }
        }
        (Prop::Layer, O::BoardGraphic(g), Value::Layer(l)) if g.layer != LayerId::OUTLINE && l != LayerId::OUTLINE => {
            g.layer = l
        }
        (Prop::Layer, O::BoardText(t), Value::Layer(l)) if l != LayerId::OUTLINE => t.layer = l,
        (Prop::Layer, O::BoardImage(i), Value::Layer(l)) if l != LayerId::OUTLINE => i.layer = l,
        (Prop::CopperLayer, O::Track(t), Value::Layer(l)) => t.layer = l,
        (Prop::CopperLayer, O::Zone(z), Value::Layer(l)) => z.layer = l,
        (Prop::Locked, O::Track(t), Value::Flag(b)) => t.locked = b,
        (Prop::Locked, O::Via(v), Value::Flag(b)) => v.locked = b,
        (Prop::Locked, O::Footprint(f), Value::Flag(b)) => f.locked = b,
        (Prop::ViaDiameter, O::Via(v), Value::Length(d)) => v.diameter = d.max(v.drill + RING),
        (Prop::ViaDrill, O::Via(v), Value::Length(d)) => v.drill = d.min(v.diameter - RING),
        (Prop::TextSize | Prop::TextBold, object, value) => {
            let text = match object {
                O::SchText(t) => &mut t.text,
                O::BoardText(t) => &mut t.text,
                O::SymbolField(f) => &mut f.text,
                O::FootprintField(f) => &mut f.text,
                _ => return,
            };
            match (prop, value) {
                (Prop::TextSize, Value::Length(s)) => text.size = s,
                (Prop::TextBold, Value::Flag(b)) => text.bold = b,
                _ => {}
            }
        }
        (Prop::Visible, O::SymbolField(f), Value::Flag(b)) => f.hidden = !b,
        (Prop::Visible, O::FootprintField(f), Value::Flag(b)) => f.hidden = !b,
        (Prop::Rotation, O::Symbol(s), Value::Angle(a)) => s.rotation = a,
        (Prop::Rotation, O::Footprint(f), Value::Angle(a)) => f.rotation = a,
        (Prop::Mirrored, O::Symbol(s), Value::Flag(b)) => s.mirror = b,
        (Prop::Rotation, O::BoardImage(i), Value::Angle(a)) => i.at.rotation = a,
        (Prop::Rotation, O::SchImage(i), Value::Angle(a)) => i.at.rotation = a,
        (Prop::Mirrored, O::BoardImage(i), Value::Flag(b)) => i.at.mirror = b,
        (Prop::Mirrored, O::SchImage(i), Value::Flag(b)) => i.at.mirror = b,
        _ => {}
    }
}

/// A drawing's shape (schematic and board drawings).
fn shape_of(object: &Object) -> Option<&Shape> {
    match object {
        Object::SchGraphic(g) => Some(&g.shape),
        Object::BoardGraphic(g) => Some(&g.shape),
        _ => None,
    }
}

fn shape_of_mut(object: &mut Object) -> Option<&mut Shape> {
    match object {
        Object::SchGraphic(g) => Some(&mut g.shape),
        Object::BoardGraphic(g) => Some(&mut g.shape),
        _ => None,
    }
}

/// A shape's property: filled only for those that can be, the line style only for
/// unfilled ones (a filled shape is drawn solid), dash lengths only for dashed ones.
fn shape_get(shape: &Shape, prop: Prop) -> Option<Value> {
    let can_fill = matches!(shape, Shape::Circle { .. } | Shape::Rect { .. } | Shape::Polygon { .. });
    let dash = shape.dash().filter(|_| !shape.filled());
    Some(match prop {
        Prop::Width => Value::Length(shape.stroke_width()),
        Prop::Filled if can_fill => Value::Flag(shape.filled()),
        Prop::CornerRadius => match shape {
            Shape::Rect { radius, .. } => Value::Length(*radius),
            _ => return None,
        },
        Prop::Dashed if !shape.filled() => Value::Flag(dash.is_some()),
        Prop::DashLength => Value::Length(dash?.dash),
        Prop::GapLength => Value::Length(dash?.gap),
        _ => return None,
    })
}

fn shape_set(shape: &mut Shape, prop: Prop, value: Value) {
    let filled = shape.filled();
    match (prop, value, shape) {
        (Prop::Width, Value::Length(w), s) => match s {
            Shape::Line { width, .. }
            | Shape::Arc { width, .. }
            | Shape::Circle { width, .. }
            | Shape::Rect { width, .. }
            | Shape::Polygon { width, .. } => *width = w,
        },
        (
            Prop::Filled,
            Value::Flag(b),
            Shape::Circle { fill, .. } | Shape::Rect { fill, .. } | Shape::Polygon { fill, .. },
        ) => *fill = b,
        (Prop::CornerRadius, Value::Length(r), Shape::Rect { radius, .. }) => *radius = r.max(0),
        (Prop::Dashed, Value::Flag(b), s) if !filled => {
            let dash = s.dash_mut();
            if b != dash.is_some() {
                *dash = b.then(Dash::default);
            }
        }
        (Prop::DashLength, Value::Length(l), s) if !filled => {
            if let Some(d) = s.dash_mut() {
                d.dash = l;
            }
        }
        (Prop::GapLength, Value::Length(l), s) if !filled => {
            if let Some(d) = s.dash_mut() {
                d.gap = l;
            }
        }
        _ => {}
    }
}

/// A track is among the selected objects (a width has the design rules' minimum).
pub fn any_track(ids: &[ObjectId]) -> bool {
    ids.iter().any(|id| matches!(id, ObjectId::Track(_)))
}

/// The selected objects that count: without reference and value texts whose symbol or
/// footprint is selected too.
fn objects(project: &Project, ids: &[ObjectId]) -> Vec<Object> {
    let owner_selected = |id: &ObjectId| match id {
        ObjectId::SymbolField(f) => {
            project.schematic.fields.get(*f).is_some_and(|f| ids.contains(&ObjectId::Symbol(f.symbol)))
        }
        ObjectId::FootprintField(f) => {
            project.board.fields.get(*f).is_some_and(|f| ids.contains(&ObjectId::Footprint(f.footprint)))
        }
        _ => false,
    };
    ids.iter().filter(|id| !owner_selected(id)).filter_map(|&id| project.get(id)).collect()
}

/// A property all the selected objects have.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shared {
    pub prop: Prop,
    /// Their value when all agree (`None`: they differ).
    pub value: Option<Value>,
    /// The first object's value (where an edit of differing values starts).
    pub first: Value,
}

/// The properties every selected object has.
pub fn shared(project: &Project, ids: &[ObjectId]) -> Vec<Shared> {
    let objects = objects(project, ids);
    if objects.is_empty() {
        return Vec::new();
    }
    Prop::ALL
        .into_iter()
        .filter_map(|prop| {
            let values: Vec<Value> = objects.iter().map(|o| get(o, prop)).collect::<Option<_>>()?;
            let same = values.windows(2).all(|w| w[0] == w[1]);
            Some(Shared { prop, value: same.then_some(values[0]), first: values[0] })
        })
        .collect()
}

/// Whether a selected footprint is locked (its rotation can't change).
pub fn any_locked_footprint(project: &Project, ids: &[ObjectId]) -> bool {
    ids.iter()
        .any(|id| matches!(id, ObjectId::Footprint(f) if project.board.footprints.get(*f).is_some_and(|f| f.locked)))
}

/// Set `prop` to `value` on every selected object that has it, as one command (`None`
/// when nothing would change).
pub fn set_all(project: &Project, ids: &[ObjectId], prop: Prop, value: Value) -> Option<Command> {
    let objects: Vec<Object> = objects(project, ids)
        .into_iter()
        .filter_map(|mut o| {
            get(&o, prop)?;
            let before = o.clone();
            set(&mut o, prop, value);
            (o != before).then_some(o)
        })
        .collect();
    (!objects.is_empty()).then_some(Command::Update { objects })
}
