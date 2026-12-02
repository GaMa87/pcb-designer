//! The image being placed by the board's and the schematic's Image tools: an SVG file
//! read from disk, at its own size, turned and mirrored like other placed objects.

use std::sync::Arc;

use model::{Angle, Id, ImageFile, Object, Placement, Point, Project, Size};

/// An image waiting for clicks to place copies of it.
#[derive(Clone, Debug, PartialEq)]
pub struct ImagePlacing {
    /// The file name it gets in the project (made unique when it's added).
    pub name: String,
    pub svg: Arc<String>,
    pub size: Size,
    pub rotation: Angle,
    pub mirror: bool,
}

impl ImagePlacing {
    /// Ready to place `svg` (named after the file it came from), at its own size. An error
    /// when it isn't an SVG that can be drawn.
    pub fn new(name: &str, svg: String) -> Result<ImagePlacing, String> {
        let art = editor_core::art::convert(&svg, false);
        let art = art.as_ref().as_ref().map_err(|e| e.clone())?;
        Ok(ImagePlacing {
            name: name.to_string(),
            size: art.natural_size(),
            svg: Arc::new(svg),
            rotation: Angle::ZERO,
            mirror: false,
        })
    }

    /// Where a click at `pos` puts it.
    pub fn at(&self, pos: Point) -> Placement {
        Placement { pos, size: self.size, rotation: self.rotation, mirror: self.mirror, invert: false }
    }

    /// The project's file with this SVG, or a new one to insert (with a free name).
    pub fn file(&self, project: &Project) -> (Id, Option<Object>) {
        if let Some(f) = project.images.iter().find(|f| f.svg == *self.svg) {
            return (f.id, None);
        }
        let taken: Vec<&str> = project.images.iter().map(|f| f.name.as_str()).collect();
        let name = model::image::unique_name(&self.name, &taken);
        let f = ImageFile { id: Id::new(), name, svg: self.svg.to_string() };
        (f.id, Some(Object::Image(f)))
    }

    pub fn rotate(&mut self) {
        self.rotation = self.rotation.rotated_by(Angle::DEG90);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn natural_sizes() {
        let p = |w: &str, h: &str| {
            let svg = format!(
                "<svg xmlns='http://www.w3.org/2000/svg' width='{w}' height='{h}'><rect width='1' height='1'/></svg>"
            );
            ImagePlacing::new("x", svg).unwrap().size
        };
        assert_eq!(p("10mm", "5mm"), Size { w: 10_000_000, h: 5_000_000 });
        assert_eq!(p("96", "48"), Size { w: 25_400_000, h: 12_700_000 });
        assert_eq!(p("2000", "1000"), Size { w: 20_000_000, h: 10_000_000 }, "too large: 20 mm across");
        assert!(ImagePlacing::new("x", "nope".into()).is_err());
    }
}
