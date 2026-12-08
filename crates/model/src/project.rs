//! Project: embedded library + schematic + board.

use std::collections::HashMap;
use std::path::PathBuf;

use crate::board::Board;
use crate::id::Id;
use crate::image::ImageFile;
use crate::library::Library;
use crate::schematic::Schematic;
use crate::store::Store;

#[derive(Clone, Debug, PartialEq)]
pub struct Project {
    pub name: String,
    /// Copies of all parts (with their symbols and footprints) used by the design.
    pub library: Library,
    pub schematic: Schematic,
    pub board: Board,
    /// Library files the project takes parts from (External Libraries), in the order the
    /// user added them. Absolute in memory; `project.pcbproj` stores them relative to the
    /// project folder.
    pub libraries: Vec<PathBuf>,
    /// The images (SVG files) the schematic and board show, saved in the project folder's
    /// `images/`.
    pub images: Store<ImageFile>,
}

impl Project {
    /// Empty project with one sheet and a two layer board.
    pub fn new(name: impl Into<String>) -> Self {
        Project {
            name: name.into(),
            library: Library { name: "Project Library".into(), ..Default::default() },
            schematic: Schematic::new(),
            board: Board::default(),
            libraries: Vec::new(),
            images: Store::default(),
        }
    }

    /// Integrity problems: every object's own ([`Project::check_object`]) and those between
    /// objects (a component's footprint on the board, the sheet tree). An empty list means
    /// the project is consistent.
    pub fn validate(&self) -> Vec<String> {
        let mut issues = self.library.validate();
        let sch = &self.schematic;
        let mut footprints_per_component: HashMap<Id, usize> = HashMap::new();
        for f in self.board.footprints.iter() {
            *footprints_per_component.entry(f.component).or_default() += 1;
        }
        for c in sch.components.iter() {
            let variant = self.library.parts.get(c.part).and_then(|p| p.variant(c.variant));
            // On the board exactly when the variant has a footprint.
            let on_board = variant.is_none_or(|v| v.footprint.is_some());
            match footprints_per_component.get(&c.id) {
                None if on_board => issues.push(format!("component {}: no footprint on board", c.refdes)),
                Some(_) if !on_board => {
                    issues.push(format!("component {}: on the board with a no-footprint variant", c.refdes))
                }
                Some(n) if *n > 1 => issues.push(format!("component {}: {n} footprints on board", c.refdes)),
                _ => {}
            }
        }
        issues.extend(sch.sheet_issues());
        // Every object's own references and values.
        for &kind in crate::ObjectKind::ALL {
            for o in self.objects(kind) {
                if let Err(issue) = self.check_object(&o) {
                    issues.push(format!("{:?}: {issue}", o.id()));
                }
            }
        }
        issues
    }
}

/// A footprint's reference or value text as it is on the board ([`Project::placed_field`]).
#[derive(Clone, Debug, PartialEq)]
pub struct PlacedField<'a> {
    pub field: &'a crate::FootprintField,
    pub footprint: &'a crate::FootprintInstance,
    /// The board layer it is on (the footprint's side, or the other for a `back` field).
    pub layer: crate::LayerId,
    /// The text in board coordinates, readable (never upside down), reading what the
    /// component's reference or value is ("?" and nothing without a component).
    pub text: crate::Text,
}

impl Project {
    /// `field` as it is on the board: where, on which layer, reading what. `None` for
    /// a hidden field and one whose footprint is gone. Everything that shows or writes
    /// these texts asks here: the painter, Gerber, the design rule check.
    pub fn placed_field<'a>(&'a self, field: &'a crate::FootprintField) -> Option<PlacedField<'a>> {
        if field.hidden {
            return None;
        }
        let footprint = self.board.footprints.get(field.footprint)?;
        let component = self.schematic.components.get(footprint.component);
        let (refdes, value) = component.map_or(("?", ""), |c| (c.refdes.as_str(), c.value.as_str()));
        let mut text = field.text.transformed(&footprint.transform()).upright();
        text.text = crate::fill_fields(&text.text, refdes, value);
        Some(PlacedField { field, footprint, layer: field.board_layer(footprint.side), text })
    }

    /// The visible reference and value texts of all footprints, placed.
    pub fn placed_fields(&self) -> impl Iterator<Item = PlacedField<'_>> {
        self.board.fields.iter().filter_map(|f| self.placed_field(f))
    }
}
