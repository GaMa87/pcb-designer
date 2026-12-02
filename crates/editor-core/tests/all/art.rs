//! SVG images as monochrome ink.

use editor_core::art::{Art, Shape, convert_uncached};
use model::{Angle, Placement, Point, Size};

fn svg(body: &str) -> String {
    format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100" viewBox="0 0 100 100">{body}</svg>"#)
}

fn art(body: &str) -> Art {
    convert_uncached(&svg(body), false).unwrap()
}

/// Signed area of a contour.
fn contour_area(c: &[[f64; 2]]) -> f64 {
    (0..c.len())
        .map(|i| {
            let (a, b) = (c[i], c[(i + 1) % c.len()]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum::<f64>()
        / 2.0
}

/// The area of ink: outlines minus holes.
fn area(a: &Art) -> f64 {
    a.shapes
        .iter()
        .map(|s: &Shape| {
            let outer = contour_area(&s[0]).abs();
            outer - s[1..].iter().map(|h| contour_area(h).abs()).sum::<f64>()
        })
        .sum()
}

/// Whether (x, y) (SVG coordinates, y down) is inked.
fn inked(a: &Art, x: f64, y: f64) -> bool {
    let p = [x - a.width / 2.0, a.height / 2.0 - y];
    let inside = |c: &[[f64; 2]]| {
        let mut odd = false;
        for i in 0..c.len() {
            let (a, b) = (c[i], c[(i + 1) % c.len()]);
            if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) {
                odd = !odd;
            }
        }
        odd
    };
    a.shapes.iter().any(|s| inside(&s[0]) && !s[1..].iter().any(|h| inside(h)))
}

fn close(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn dark_fill_is_ink_and_is_centred_with_y_up() {
    let a = art(r##"<rect x="0" y="0" width="50" height="20" fill="black"/>"##);
    assert_eq!((a.width, a.height), (100.0, 100.0));
    assert!(a.warnings.is_empty(), "{:?}", a.warnings);
    assert!(close(area(&a), 1000.0, 1e-6));
    // The top left corner of the SVG is up and left of the centre.
    let xs: Vec<f64> = a.shapes[0][0].iter().map(|p| p[0]).collect();
    let ys: Vec<f64> = a.shapes[0][0].iter().map(|p| p[1]).collect();
    assert!(close(xs.iter().cloned().fold(f64::MAX, f64::min), -50.0, 1e-6));
    assert!(close(ys.iter().cloned().fold(f64::MIN, f64::max), 50.0, 1e-6));
    assert!(close(ys.iter().cloned().fold(f64::MAX, f64::min), 30.0, 1e-6));
}

#[test]
fn light_paint_cuts_out_and_invert_swaps() {
    let body = r##"<rect width="100" height="100" fill="#fff"/>
        <rect x="10" y="10" width="80" height="80" fill="#222"/>
        <circle cx="50" cy="50" r="20" fill="white"/>"##;
    let a = art(body);
    assert!(inked(&a, 15.0, 15.0));
    assert!(!inked(&a, 50.0, 50.0), "the white circle cuts a hole");
    assert!(!inked(&a, 5.0, 5.0), "white on nothing leaves no mark");
    let expected = 6400.0 - std::f64::consts::PI * 400.0;
    assert!(close(area(&a), expected, 2.0), "{}", area(&a));

    let inv = convert_uncached(&svg(body), true).unwrap();
    assert!(inked(&inv, 5.0, 5.0));
    assert!(inked(&inv, 50.0, 50.0));
    assert!(!inked(&inv, 15.0, 15.0));
}

#[test]
fn even_odd_and_nonzero_fill_rules() {
    // Two nested squares drawn the same way round.
    let d = "M10 10 H90 V90 H10 Z M30 30 H70 V70 H30 Z";
    let eo = art(&format!(r##"<path d="{d}" fill-rule="evenodd"/>"##));
    assert!(!inked(&eo, 50.0, 50.0));
    assert!(close(area(&eo), 6400.0 - 1600.0, 1e-6));
    let nz = art(&format!(r##"<path d="{d}"/>"##));
    assert!(inked(&nz, 50.0, 50.0));
    assert!(close(area(&nz), 6400.0, 1e-6));
}

#[test]
fn strokes_cover_their_width_and_dashes_gaps() {
    let a = art(r##"<line x1="10" y1="50" x2="90" y2="50" stroke="black" stroke-width="4"/>"##);
    assert!(close(area(&a), 320.0, 1e-3), "{}", area(&a));
    assert!(inked(&a, 50.0, 51.5) && !inked(&a, 50.0, 53.0));

    let round =
        art(r##"<line x1="10" y1="50" x2="90" y2="50" stroke="black" stroke-width="4" stroke-linecap="round"/>"##);
    assert!(close(area(&round), 320.0 + std::f64::consts::PI * 4.0, 0.1), "{}", area(&round));

    let dashed =
        art(r##"<line x1="0" y1="50" x2="100" y2="50" stroke="black" stroke-width="2" stroke-dasharray="10 10"/>"##);
    assert!(close(area(&dashed), 100.0, 1e-3), "{}", area(&dashed));
    assert!(inked(&dashed, 5.0, 50.0) && !inked(&dashed, 15.0, 50.0));

    // A filled shape with an outline: the stroke adds its outer half.
    let both = art(r##"<rect x="20" y="20" width="60" height="60" fill="black" stroke="black" stroke-width="10"/>"##);
    assert!(close(area(&both), 70.0 * 70.0, 1e-3), "{}", area(&both));
    // A white outline on black cuts its inner half away.
    let white = art(r##"<rect x="20" y="20" width="60" height="60" fill="black" stroke="white" stroke-width="10"/>"##);
    assert!(close(area(&white), 50.0 * 50.0, 1e-3), "{}", area(&white));
}

#[test]
fn nested_transforms_and_viewbox() {
    let a = convert_uncached(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="20mm" height="10mm" viewBox="0 0 200 100">
            <g transform="translate(100 50)"><g transform="rotate(45) scale(2)">
                <rect x="-5" y="-5" width="10" height="10"/>
            </g></g></svg>"##,
        false,
    )
    .unwrap();
    // 20 mm at 96 dpi; the viewBox scales by its ratio.
    let px = 20.0 / 25.4 * 96.0;
    assert!(close(a.width, px, 1e-3) && close(a.height, px / 2.0, 1e-3), "{} {}", a.width, a.height);
    let s = px / 200.0;
    assert!(close(area(&a), 400.0 * s * s, 1e-3), "{}", area(&a));
    // A diamond around the centre: its tip is at 20·√2/2 along x.
    let max_x = a.shapes[0][0].iter().map(|p| p[0]).fold(f64::MIN, f64::max);
    assert!(close(max_x, 10.0 * 2f64.sqrt() * s, 1e-3), "{max_x}");
}

#[test]
fn opacity_and_gradients() {
    let faint = art(r##"<rect width="50" height="50" fill="black" fill-opacity="0.3"/>"##);
    assert!(faint.shapes.is_empty());
    let group = art(r##"<g opacity="0.4"><rect width="50" height="50" fill="black"/></g>"##);
    assert!(group.shapes.is_empty());
    let dark = art(
        r##"<defs><linearGradient id="g"><stop offset="0" stop-color="black"/><stop offset="1" stop-color="#555"/></linearGradient></defs>
        <rect width="50" height="50" fill="url(#g)"/>"##,
    );
    assert!(close(area(&dark), 2500.0, 1e-6));
    let light = art(
        r##"<defs><linearGradient id="g"><stop offset="0" stop-color="#ccc"/><stop offset="1" stop-color="white"/></linearGradient></defs>
        <rect width="50" height="50" fill="url(#g)"/>"##,
    );
    assert!(light.shapes.is_empty());
}

#[test]
fn clip_paths_clip() {
    let a = art(r##"<defs><clipPath id="c"><rect x="0" y="0" width="50" height="100"/></clipPath></defs>
        <rect x="60" y="0" width="40" height="10"/>
        <g clip-path="url(#c)"><rect width="100" height="100"/><rect x="0" y="0" width="100" height="10" fill="white"/></g>"##);
    assert!(inked(&a, 25.0, 50.0));
    assert!(!inked(&a, 75.0, 50.0), "clipped away");
    assert!(inked(&a, 80.0, 5.0), "outside the clip, the white rect doesn't cut");
    assert!(!inked(&a, 25.0, 5.0));
    assert!(close(area(&a), 50.0 * 90.0 + 400.0, 1e-3), "{}", area(&a));
}

#[test]
fn what_lies_outside_the_page_is_cut_off() {
    let a = art(r#"<rect x="90" y="-10" width="20" height="20"/><rect x="200" y="200" width="5" height="5"/>"#);
    assert!(close(area(&a), 100.0, 1e-6), "{}", area(&a));
}

#[test]
fn curves_are_smooth() {
    let a = art(r##"<circle cx="50" cy="50" r="40"/>"##);
    let exact = std::f64::consts::PI * 1600.0;
    assert!((area(&a) - exact).abs() / exact < 1e-4, "{}", area(&a));
}

#[test]
fn what_is_left_out_is_named() {
    let a = art(r##"<text x="10" y="10">Hi</text><rect width="10" height="10"/>"##);
    assert!(a.warnings.iter().any(|w| w.contains("text")), "{:?}", a.warnings);
    assert!(close(area(&a), 100.0, 1e-6));
    let blank = art(r##"<rect width="10" height="10" fill="white"/>"##);
    assert_eq!(blank.warnings, ["nothing dark to draw"]);
    assert!(convert_uncached("not svg", false).is_err());
    assert!(convert_uncached("", false).is_err());
}

#[test]
fn placing_scales_turns_and_moves() {
    let a = art(r##"<rect x="0" y="0" width="50" height="100"/>"##);
    let at = Placement {
        pos: Point::new(1_000_000, 0),
        size: Size { w: 10_000_000, h: 20_000_000 },
        rotation: Angle::DEG90,
        mirror: false,
        invert: false,
    };
    let placed = a.place(&at);
    // The left half (x −5..0 mm, y −10..10 mm) turned a quarter: y −5..0, x −10..10, moved 1 mm.
    let xs: Vec<i64> = placed[0][0].iter().map(|p| p.x).collect();
    let ys: Vec<i64> = placed[0][0].iter().map(|p| p.y).collect();
    assert_eq!((*xs.iter().min().unwrap(), *xs.iter().max().unwrap()), (-9_000_000, 11_000_000));
    assert_eq!((*ys.iter().min().unwrap(), *ys.iter().max().unwrap()), (-5_000_000, 0));
    assert_eq!(a.size_at_width(10_000_000), Size { w: 10_000_000, h: 10_000_000 });
}
