//! Images (SVG) placed on the board and on schematic sheets.
//!
//! An image's file lives once in the project ([`ImageFile`], saved as
//! `images/<name>` in the project folder); placed copies ([`BoardImage`], [`SchImage`])
//! refer to it by id. They are drawn in one colour: the board's layer, or the schematic
//! frame's. Which parts of the SVG are ink is decided when it is converted (`editor-core`'s
//! `art` module): dark paint is ink, light paint cuts it out, `invert` swaps the two.

use serde::{Deserialize, Serialize};

use crate::board::LayerId;
use crate::geom::{Angle, Point, Size, Transform};
use crate::id::Id;

/// An SVG file of the project. `name` is its file name in the project's `images/` folder,
/// unique in the project.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct ImageFile {
    pub id: Id,
    pub name: String,
    /// The SVG's text. A project saves it as its own file (`project.pcbproj` lists only
    /// ids and names); as an object (clipboard, MCP, undo) it carries the text.
    #[serde(default)]
    pub svg: String,
}

/// Where and how large an image is drawn: centred on `pos`, its document scaled
/// (unevenly, if need be) to `size`, mirrored, then turned by `rotation`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Placement {
    pub pos: Point,
    pub size: Size,
    #[serde(default, skip_serializing_if = "is_zero_angle")]
    pub rotation: Angle,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub mirror: bool,
    /// Light paint is ink instead of dark paint.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub invert: bool,
}

fn is_zero_angle(a: &Angle) -> bool {
    *a == Angle::ZERO
}

impl Placement {
    /// From the image's own coordinates (centred on the origin, at `size`) to the
    /// board's or sheet's.
    pub fn transform(&self) -> Transform {
        Transform::new(self.pos, self.rotation, self.mirror)
    }

    /// Moved, turned or mirrored by `t` (mirroring toggles `mirror`).
    pub fn transformed(&self, t: &Transform) -> Placement {
        let mut at = *self;
        at.pos = t.point(self.pos);
        if t.mirror {
            // M ∘ R(θ) = R(-θ) ∘ M: rotation negates, mirror toggles.
            at.rotation = Angle::deg(-self.rotation.degrees()).rotated_by(t.rotation);
            at.mirror = !self.mirror;
        } else {
            at.rotation = self.rotation.rotated_by(t.rotation);
        }
        at
    }

    /// The corners of the image's box, counterclockwise from its lower left one (before
    /// mirroring).
    pub fn corners(&self) -> [Point; 4] {
        let (w, h) = (self.size.w / 2, self.size.h / 2);
        let t = self.transform();
        [Point::new(-w, -h), Point::new(w, -h), Point::new(w, h), Point::new(-w, h)].map(|p| t.point(p))
    }
}

/// An image on a board layer: silkscreen, copper (without a net), or any other.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct BoardImage {
    pub id: Id,
    /// The [`ImageFile`].
    pub image: Id,
    pub layer: LayerId,
    #[serde(flatten)]
    pub at: Placement,
}

/// An image on a schematic sheet, in the frame's colour.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct SchImage {
    pub id: Id,
    /// The [`ImageFile`].
    pub image: Id,
    pub sheet: Id,
    #[serde(flatten)]
    pub at: Placement,
}

crate::library::has_id!(ImageFile, BoardImage, SchImage);

/// `name` made a usable file name (no folders, ends in `.svg`) that none of `taken` has.
pub fn unique_name(name: &str, taken: &[&str]) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let base = base.strip_suffix(".svg").or_else(|| base.strip_suffix(".SVG")).unwrap_or(base);
    let base: String = base.chars().map(|c| if c.is_control() || ":*?\"<>|".contains(c) { '_' } else { c }).collect();
    let base = match base.trim() {
        "" | "." | ".." => "image".to_string(),
        b => b.to_string(),
    };
    let free = |n: &str| !taken.iter().any(|t| t.eq_ignore_ascii_case(n));
    let first = format!("{base}.svg");
    if free(&first) {
        return first;
    }
    (2..).map(|i| format!("{base}-{i}.svg")).find(|n| free(n)).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unique_names() {
        assert_eq!(unique_name("logo.svg", &[]), "logo.svg");
        assert_eq!(unique_name("/a/b/Logo.SVG", &["x.svg"]), "Logo.svg");
        assert_eq!(unique_name("logo", &["LOGO.svg", "logo-2.svg"]), "logo-3.svg");
        assert_eq!(unique_name("a:b?.svg", &[]), "a_b_.svg");
        assert_eq!(unique_name("..", &[]), "image.svg");
    }
}
