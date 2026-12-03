//! Parts of filled shapes (images, filled polygons) too thin for a minimum width: what
//! a morphological opening removes. The shapes are shrunk by half the width (thinner
//! parts vanish), grown back, and compared with the original. A shrink by a little less
//! than half keeps parts exactly as wide as the minimum. Sharp corners lose a little to
//! the rounding as well; pieces too small to be more than that are ignored.

use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::float::simplify::SimplifyShape;
use i_overlay::float::single::SingleFloatOverlay;
use i_overlay::mesh::float::outline::offset::OutlineOffset;
use i_overlay::mesh::float::style::{LineJoin, OutlineStyle};
use model::*;

type Contour = Vec<[f64; 2]>;

fn area(c: &[[f64; 2]]) -> f64 {
    let n = c.len();
    (0..n).map(|i| c[i][0] * c[(i + 1) % n][1] - c[(i + 1) % n][0] * c[i][1]).sum::<f64>() / 2.0
}

fn oriented(p: &[Point], ccw: bool) -> Contour {
    let mut c: Contour = p.iter().map(|q| [q.x as f64, q.y as f64]).collect();
    if (area(&c) > 0.0) != ccw {
        c.reverse();
    }
    c
}

/// A smaller angle step rounds closer to the true offset.
const ROUND: f64 = 0.1;

/// The parts of `shapes` (each `[outline, holes…]`, any winding, may overlap) narrower
/// than `width`, grown by `grow` first (a stroke around a filled polygon). Returns a
/// point in each such part, the largest part first.
pub fn thin_parts(shapes: &[Vec<Vec<Point>>], width: Coord, grow: Coord) -> Vec<Point> {
    if width <= 0 {
        return Vec::new();
    }
    let input: Vec<Vec<Contour>> = shapes
        .iter()
        .filter_map(|s| {
            let (outer, holes) = s.split_first()?;
            (outer.len() >= 3).then(|| {
                std::iter::once(oriented(outer, true)).chain(holes.iter().map(|h| oriented(h, false))).collect()
            })
        })
        .collect();
    if input.is_empty() {
        return Vec::new();
    }
    let mut ink: Vec<Vec<Contour>> = input.simplify_shape(FillRule::NonZero);
    if grow > 0 {
        ink = ink.outline(&OutlineStyle::new(grow as f64).line_join(LineJoin::Round(ROUND)));
    }
    let r = width as f64 / 2.0;
    let shrunk: Vec<Vec<Contour>> = ink.outline(&OutlineStyle::new(-0.98 * r).line_join(LineJoin::Round(ROUND)));
    let opened: Vec<Vec<Contour>> = if shrunk.is_empty() {
        Vec::new()
    } else {
        shrunk.outline(&OutlineStyle::new(r).line_join(LineJoin::Round(ROUND)))
    };
    let lost = if opened.is_empty() { ink } else { ink.overlay(&opened, OverlayRule::Difference, FillRule::NonZero) };
    // A right-angled corner loses about 0.05 width², a 45° one 0.3 width².
    let min_area = 0.5 * width as f64 * width as f64;
    let mut pieces: Vec<(f64, Point)> = lost
        .iter()
        .filter_map(|s| {
            let (outer, holes) = s.split_first()?;
            let a = area(outer).abs() - holes.iter().map(|h| area(h).abs()).sum::<f64>();
            (a > min_area).then(|| (a, inside(outer)))
        })
        .collect();
    pieces.sort_by(|x, y| y.0.total_cmp(&x.0));
    pieces.into_iter().map(|(_, p)| p).collect()
}

/// A point of the piece: its vertex nearest to its centroid (a thin piece's centroid
/// may lie outside it).
fn inside(c: &[[f64; 2]]) -> Point {
    let n = c.len() as f64;
    let (cx, cy) = (c.iter().map(|p| p[0]).sum::<f64>() / n, c.iter().map(|p| p[1]).sum::<f64>() / n);
    let p = c
        .iter()
        .min_by(|a, b| ((a[0] - cx).hypot(a[1] - cy)).total_cmp(&(b[0] - cx).hypot(b[1] - cy)))
        .copied()
        .unwrap_or([cx, cy]);
    Point::new(p[0].round() as Coord, p[1].round() as Coord)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<Vec<Point>> {
        vec![vec![Point::mm(x0, y0), Point::mm(x1, y0), Point::mm(x1, y1), Point::mm(x0, y1)]]
    }

    #[test]
    fn thin_bars_are_found_and_wide_ones_pass() {
        let w = mm(0.15);
        assert!(thin_parts(&[rect(0.0, 0.0, 5.0, 2.0)], w, 0).is_empty(), "wide, square corners");
        assert!(thin_parts(&[rect(0.0, 0.0, 5.0, 0.15)], w, 0).is_empty(), "exactly the minimum");
        let thin = thin_parts(&[rect(0.0, 0.0, 5.0, 0.1)], w, 0);
        assert_eq!(thin.len(), 1);
        // A square with a thin bar sticking out: the bar.
        let both = thin_parts(&[rect(0.0, 0.0, 2.0, 2.0), rect(2.0, 1.0, 6.0, 1.1)], w, 0);
        assert_eq!(both.len(), 1);
        assert!(both[0].x > mm(2.0), "{both:?}");
        // Grown by a stroke, the thin bar is wide enough.
        assert!(thin_parts(&[rect(0.0, 0.0, 5.0, 0.1)], w, mm(0.05)).is_empty());
        // A ring with a thin wall (a hole in a square).
        let ring = vec![
            vec![Point::mm(0.0, 0.0), Point::mm(3.0, 0.0), Point::mm(3.0, 3.0), Point::mm(0.0, 3.0)],
            vec![Point::mm(0.05, 0.5), Point::mm(2.5, 0.5), Point::mm(2.5, 2.5), Point::mm(0.05, 2.5)],
        ];
        let wall = thin_parts(&[ring], w, 0);
        assert_eq!(wall.len(), 1);
        assert!(wall[0].x < mm(0.1), "{wall:?}");
    }
}
