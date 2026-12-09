//! The simulation plot laid out without a painter: the chart's frame (the voltage
//! traces' part and a lane per logic trace), the grid with its tick labels on up to
//! three y axes, the traces and the logic lanes, as [`Mark`]s. The app paints them with
//! egui (with its cursors and readout on top), MCP into a scene for an agent's picture;
//! so both show the same plot.
//!
//! Coordinates are points, y down, in the frame the caller gives.

use std::collections::HashSet;

use render::Color;
use render::font::{HAlign, VAlign};
use sim::plot::{self, Axis, PlotData, Scale, Trace};
use view::style::Style;

/// Space for the axes' labels around the chart (a second right axis takes `RIGHT`
/// twice; without a right axis `NO_RIGHT` is left).
pub const LEFT: f32 = 64.0;
pub const RIGHT: f32 = 64.0;
pub const NO_RIGHT: f32 = 16.0;
pub const BOTTOM: f32 = 36.0;
pub const TOP: f32 = 10.0;

/// A logic lane's height next to voltage traces, its most when alone, and the gap
/// above the lanes.
const LANE_H: f32 = 26.0;
const LANE_MAX: f32 = 48.0;
const LANE_GAP: f32 = 6.0;

/// A rectangle, y down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub min: [f32; 2],
    pub max: [f32; 2],
}

impl Rect {
    pub fn new(min: [f32; 2], max: [f32; 2]) -> Rect {
        Rect { min, max }
    }

    pub fn width(&self) -> f32 {
        self.max[0] - self.min[0]
    }

    pub fn height(&self) -> f32 {
        self.max[1] - self.min[1]
    }

    pub fn center(&self) -> [f32; 2] {
        [(self.min[0] + self.max[0]) / 2.0, (self.min[1] + self.max[1]) / 2.0]
    }
}

/// Where the plot's parts go.
#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    /// The whole plot, its labels included.
    pub outer: Rect,
    /// The chart: the grid, traces and lanes.
    pub chart: Rect,
    /// The voltage traces' part of the chart, which the y axes span.
    pub analog: Rect,
    /// A lane per logic trace shown, at the chart's bottom: (trace index, lane).
    pub lanes: Vec<(usize, Rect)>,
}

impl Frame {
    /// The frame of `data` in `outer` (`None` if the chart would be too small).
    /// `text_width` measures a label as the painter will draw it: the left margin grows
    /// to fit the logic lanes' labels.
    pub fn new(
        outer: Rect,
        data: &PlotData,
        hidden: &HashSet<String>,
        text_width: impl Fn(&str) -> f32,
    ) -> Option<Frame> {
        let lane_labels = data
            .traces
            .iter()
            .filter(|t| t.logic.is_some() && !hidden.contains(&t.label))
            .map(|t| text_width(&t.label) + 12.0)
            .fold(0.0, f32::max);
        let left = LEFT.max(lane_labels).min(outer.width() / 3.0);
        let right = if !data.axis_unit(Axis::Right2).is_empty() {
            2.0 * RIGHT
        } else if !data.axis_unit(Axis::Right).is_empty() {
            RIGHT
        } else {
            NO_RIGHT
        };
        let chart = Rect::new([outer.min[0] + left, outer.min[1] + TOP], [outer.max[0] - right, outer.max[1] - BOTTOM]);
        if chart.width() < 40.0 || chart.height() < 40.0 {
            return None;
        }
        let (analog, lanes) = lanes(data, hidden, chart);
        Some(Frame { outer, chart, analog, lanes })
    }

    /// The x of value `v` on scale `x`.
    pub fn px(&self, x: &Scale, v: f64) -> f32 {
        self.chart.min[0] + x.frac(v) as f32 * self.chart.width()
    }

    /// The y of value `v` on a y scale (in the voltage traces' part).
    pub fn py(&self, y: &Scale, v: f64) -> f32 {
        self.analog.max[1] - y.frac(v) as f32 * self.analog.height()
    }
}

/// The chart split into the voltage traces' part and a lane per logic trace shown: the
/// lanes at the bottom (at most 60 % of the height), or the whole chart when there are
/// only logic traces.
fn lanes(data: &PlotData, hidden: &HashSet<String>, chart: Rect) -> (Rect, Vec<(usize, Rect)>) {
    let shown = |t: &&Trace| !hidden.contains(&t.label);
    let logic: Vec<usize> =
        data.traces.iter().enumerate().filter(|(_, t)| t.logic.is_some() && shown(t)).map(|(i, _)| i).collect();
    if logic.is_empty() {
        return (chart, Vec::new());
    }
    let analog = data.traces.iter().filter(shown).any(|t| t.logic.is_none());
    let n = logic.len() as f32;
    let h = if analog { LANE_H.min(chart.height() * 0.6 / n) } else { (chart.height() / n).min(LANE_MAX) };
    let top = if analog { chart.max[1] - h * n } else { chart.min[1] };
    let rows = logic
        .into_iter()
        .enumerate()
        .map(|(k, i)| {
            let y = top + k as f32 * h;
            (i, Rect::new([chart.min[0], y], [chart.max[0], y + h]))
        })
        .collect();
    let bottom = if analog { top - LANE_GAP } else { chart.min[1] };
    (Rect::new(chart.min, [chart.max[0], bottom]), rows)
}

/// Something to paint.
#[derive(Clone, Debug, PartialEq)]
pub enum Mark {
    /// A polyline, dashed 6 on, 4 off.
    Line {
        points: Vec<[f32; 2]>,
        width: f32,
        color: Color,
        dashed: bool,
    },
    Rect {
        rect: Rect,
        radius: f32,
        fill: Option<Color>,
        stroke: Option<(f32, Color)>,
    },
    Dot {
        at: [f32; 2],
        radius: f32,
        color: Color,
    },
    /// A label: `at` is its anchor, the alignments say which of its points that is.
    Text {
        text: String,
        at: [f32; 2],
        h: HAlign,
        v: VAlign,
        color: Color,
    },
}

/// A trace's colour and whether it's dashed (phases, and signals past the palette's 8
/// colours). A sweep's steps fade towards the chart's background ([`PlotData::color`]).
pub fn trace_style(data: &PlotData, t: &Trace, style: &Style) -> (Color, bool) {
    let (index, fade) = data.color(t);
    let (c, bg) = (style.trace_color(index).0, style.pal().plot_bg.0);
    let mix = |k: usize| (c[k] as f32 + (bg[k] as f32 - c[k] as f32) * fade).round() as u8;
    (Color([mix(0), mix(1), mix(2), c[3]]), t.dashed || index >= 8)
}

/// Each trace's points between `x`'s ends, decimated per pixel column of a chart
/// `columns` wide (values, not points).
pub fn decimate(data: &PlotData, x: &Scale, columns: usize) -> Vec<Vec<[f64; 2]>> {
    let col = |v: f64| (x.frac(v) * columns as f64).floor() as i64;
    data.traces.iter().map(|t| plot::decimate(&data.x, &t.y, x.lo, x.hi, columns, col)).collect()
}

/// How the plot is drawn.
pub struct Look<'a> {
    pub style: &'a Style,
    /// Traces faded (a run that is out of date).
    pub dim: bool,
    /// Traces not shown, by label.
    pub hidden: &'a HashSet<String>,
}

/// The plot of `data` in `frame` on the scales `x` and `ys` (one per [`Axis`]), with
/// `decimated` from [`decimate`].
pub fn marks(
    data: &PlotData,
    frame: &Frame,
    (x, ys): (Scale, [Scale; 3]),
    decimated: &[Vec<[f64; 2]>],
    look: &Look,
) -> Vec<Mark> {
    let pal = look.style.pal();
    let (grid, text) = (pal.plot_grid, pal.plot_text);
    let (chart, analog) = (frame.chart, frame.analog);
    let mut out = vec![Mark::Rect { rect: chart, radius: 4.0, fill: Some(pal.plot_bg), stroke: None }];
    let label = |out: &mut Vec<Mark>, s: String, at: [f32; 2], h: HAlign, v: VAlign, color: Color| {
        out.push(Mark::Text { text: s, at, h, v, color });
    };
    let line =
        |a: [f32; 2], b: [f32; 2], color: Color| Mark::Line { points: vec![a, b], width: 1.0, color, dashed: false };

    // Grid and tick labels.
    for (v, s) in x.labelled_ticks(((chart.width() / 90.0) as usize).max(2), data.x_unit) {
        let p = frame.px(&x, v);
        out.push(line([p, chart.min[1]], [p, chart.max[1]], grid));
        label(&mut out, s, [p, chart.max[1] + 4.0], HAlign::Center, VAlign::Top, text);
    }
    let bottom = [chart.center()[0], frame.outer.max[1] - 2.0];
    label(&mut out, data.x_label.clone(), bottom, HAlign::Center, VAlign::Bottom, text);
    if analog.height() >= 1.0 {
        for (i, axis) in Axis::ALL.into_iter().enumerate() {
            let unit = data.axis_unit(axis);
            if unit.is_empty() {
                continue;
            }
            let s = &ys[i];
            for (v, tick) in s.labelled_ticks(((analog.height() / 40.0) as usize).max(2), unit) {
                let p = frame.py(s, v);
                if axis == Axis::Left {
                    out.push(line([chart.min[0], p], [chart.max[0], p], grid));
                    label(&mut out, tick, [chart.min[0] - 6.0, p], HAlign::Right, VAlign::Center, text);
                } else {
                    let further = if axis == Axis::Right2 { RIGHT } else { 0.0 };
                    label(&mut out, tick, [chart.max[0] + 6.0 + further, p], HAlign::Left, VAlign::Center, text);
                }
            }
        }
    }
    out.push(Mark::Rect { rect: chart, radius: 4.0, fill: None, stroke: Some((1.0, grid)) });

    // The voltage traces, with a dot per sample when they are far apart.
    let visible = plot::visible(&data.x, x.lo, x.hi).len();
    let dots = visible > 0 && chart.width() / visible as f32 > 8.0;
    let fade = |c: Color, k: f32| Color([c.0[0], c.0[1], c.0[2], (c.0[3] as f32 * k).round() as u8]);
    let color_of = |t: &Trace| {
        let (c, dashed) = trace_style(data, t, look.style);
        (if look.dim { fade(c, 0.35) } else { c }, dashed)
    };
    for (t, pts) in data.traces.iter().zip(decimated) {
        if look.hidden.contains(&t.label) || t.logic.is_some() {
            continue;
        }
        let s = &ys[t.axis.index()];
        let (color, dashed) = color_of(t);
        let points: Vec<[f32; 2]> = pts.iter().map(|p| [frame.px(&x, p[0]), frame.py(s, p[1])]).collect();
        for piece in clip_polyline(&points, analog) {
            out.push(Mark::Line { points: piece, width: 1.5, color, dashed });
        }
        if dots {
            out.extend(points.iter().filter(|p| inside(**p, analog)).map(|&at| Mark::Dot { at, radius: 2.5, color }));
        }
    }

    // The logic traces, each in its lane: the high and low levels joined by vertical
    // edges, high filled lightly; where it switches more than once per pixel, a solid
    // bar. The trace's label sits left of its lane.
    for &(i, lane) in &frame.lanes {
        let t = &data.traces[i];
        let Some(threshold) = t.logic else { continue };
        let (color, _) = color_of(t);
        out.push(line([chart.min[0], lane.min[1]], [chart.max[0], lane.min[1]], grid));
        let at = [chart.min[0] - 6.0, lane.center()[1]];
        label(&mut out, t.label.clone(), at, HAlign::Right, VAlign::Center, color);
        let pad = (lane.height() * 0.18).clamp(3.0, 8.0);
        let (high_y, low_y) = (lane.min[1] + pad, lane.max[1] - pad);
        let mut points: Vec<[f32; 2]> = Vec::new();
        // The pixel column of the last bar drawn for a burst of edges.
        let mut busy: Option<f32> = None;
        for (a, b, high) in plot::logic_runs(&data.x, &t.y, x.lo, x.hi, threshold) {
            let (pa, pb) = (frame.px(&x, a), frame.px(&x, b));
            if pb - pa < 1.0 {
                let column = pa.floor();
                if busy != Some(column) {
                    busy = Some(column);
                    points.extend([[column, low_y], [column, high_y]]);
                }
                continue;
            }
            busy = None;
            if high {
                let (l, r) = (pa.max(lane.min[0]), pb.min(lane.max[0]));
                if r > l {
                    let rect = Rect::new([l, high_y], [r, low_y]);
                    out.push(Mark::Rect { rect, radius: 0.0, fill: Some(fade(color, 0.15)), stroke: None });
                }
            }
            let y = if high { high_y } else { low_y };
            points.extend([[pa, y], [pb, y]]);
        }
        for piece in clip_polyline(&points, lane) {
            out.push(Mark::Line { points: piece, width: 1.5, color, dashed: false });
        }
    }
    out
}

fn inside(p: [f32; 2], r: Rect) -> bool {
    p[0] >= r.min[0] && p[0] <= r.max[0] && p[1] >= r.min[1] && p[1] <= r.max[1]
}

/// The parts of a polyline inside `r` (a point that isn't finite breaks it too).
pub fn clip_polyline(points: &[[f32; 2]], r: Rect) -> Vec<Vec<[f32; 2]>> {
    let mut pieces: Vec<Vec<[f32; 2]>> = Vec::new();
    let mut current: Vec<[f32; 2]> = Vec::new();
    let mut flush = |current: &mut Vec<[f32; 2]>| {
        if current.len() >= 2 {
            pieces.push(std::mem::take(current));
        }
        current.clear();
    };
    for w in points.windows(2) {
        let finite = |p: [f32; 2]| p[0].is_finite() && p[1].is_finite();
        let clipped = if finite(w[0]) && finite(w[1]) { clip_segment(w[0], w[1], r) } else { None };
        match clipped {
            Some((a, b)) => {
                if current.last() != Some(&a) {
                    flush(&mut current);
                    current.push(a);
                }
                current.push(b);
                // Left the rectangle: the next part starts a new piece.
                if b != w[1] {
                    flush(&mut current);
                }
            }
            None => flush(&mut current),
        }
    }
    flush(&mut current);
    pieces
}

/// The part of segment `a`–`b` inside `r` (Liang–Barsky).
fn clip_segment(a: [f32; 2], b: [f32; 2], r: Rect) -> Option<([f32; 2], [f32; 2])> {
    let d = [b[0] - a[0], b[1] - a[1]];
    let (mut t0, mut t1) = (0.0f32, 1.0f32);
    for (p, q) in [(-d[0], a[0] - r.min[0]), (d[0], r.max[0] - a[0]), (-d[1], a[1] - r.min[1]), (d[1], r.max[1] - a[1])]
    {
        if p == 0.0 {
            if q < 0.0 {
                return None;
            }
        } else {
            let t = q / p;
            if p < 0.0 {
                t0 = t0.max(t);
            } else {
                t1 = t1.min(t);
            }
        }
    }
    if t0 > t1 {
        return None;
    }
    let at = |t: f32| {
        if t == 0.0 {
            a
        } else if t == 1.0 {
            b
        } else {
            [a[0] + d[0] * t, a[1] + d[1] * t]
        }
    };
    Some((at(t0), at(t1)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn trace(label: &str, unit: &'static str, axis: Axis, signal: usize, y: Vec<f64>) -> Trace {
        Trace { label: label.into(), unit, axis, dashed: false, signal, step: 0, y, logic: None }
    }

    /// A volt, an amp and a watt trace (three axes) and a logic one.
    fn data() -> PlotData {
        let x: Vec<f64> = (0..100).map(|i| i as f64 * 1e-3).collect();
        let wave: Vec<f64> = x.iter().map(|t| (t * 50.0).sin()).collect();
        let square: Vec<f64> = x.iter().map(|t| if (t * 40.0).fract() < 0.5 { 0.0 } else { 5.0 }).collect();
        let mut clock = trace("V(CLK)", "V", Axis::Left, 3, square);
        clock.logic = Some(2.5);
        PlotData {
            x_label: "Time".into(),
            x_unit: "s",
            log_x: false,
            traces: vec![
                trace("V(OUT)", "V", Axis::Left, 0, wave.clone()),
                trace("I(R1.1)", "A", Axis::Right, 1, wave.iter().map(|v| v * 1e-3).collect()),
                trace("P(R1)", "W", Axis::Right2, 2, wave.iter().map(|v| v * v).collect()),
                clock,
            ],
            x,
            missing: Vec::new(),
            steps: Vec::new(),
        }
    }

    fn texts(marks: &[Mark]) -> Vec<(&str, [f32; 2])> {
        marks
            .iter()
            .filter_map(|m| if let Mark::Text { text, at, .. } = m { Some((text.as_str(), *at)) } else { None })
            .collect()
    }

    #[test]
    fn three_axes_and_a_logic_lane() {
        let data = data();
        let hidden = HashSet::new();
        let width = |s: &str| s.len() as f32 * 6.0;
        let frame = Frame::new(Rect::new([0.0, 0.0], [800.0, 400.0]), &data, &hidden, width).unwrap();
        // Room for the lane's label left of the chart.
        assert_eq!(frame.chart.min[0], LEFT);
        let mut long = data.clone();
        long.traces[3].label = "V(Net-(U1-Pad12))".into();
        let wide = Frame::new(Rect::new([0.0, 0.0], [800.0, 400.0]), &long, &hidden, width).unwrap();
        assert_eq!(wide.chart.min[0], 17.0 * 6.0 + 12.0);
        // Room for two right axes, and one lane under the voltage traces.
        assert_eq!(frame.chart.max[0], 800.0 - 2.0 * RIGHT);
        assert_eq!(frame.lanes.len(), 1);
        assert_eq!(frame.lanes[0].0, 3);
        assert!(frame.analog.max[1] < frame.lanes[0].1.min[1]);

        let x = Scale::new(0.0, 0.099, false);
        let ys = Axis::ALL.map(|a| {
            let (lo, hi) = plot::fit_y(&data, a, x.lo, x.hi, &hidden).unwrap();
            Scale::new(lo, hi, false)
        });
        let decimated = decimate(&data, &x, frame.chart.width() as usize);
        let style = view::style::Style::default();
        let marks = marks(&data, &frame, (x, ys), &decimated, &Look { style: &style, dim: false, hidden: &hidden });
        let texts = texts(&marks);
        // Each axis has its unit's tick labels in its own column.
        let column = |unit: &str| {
            let xs: Vec<f32> = texts.iter().filter(|(t, _)| t.ends_with(unit)).map(|(_, at)| at[0]).collect();
            assert!(!xs.is_empty(), "no {unit} ticks in {texts:?}");
            xs[0]
        };
        assert_eq!(column("A"), frame.chart.max[0] + 6.0);
        assert_eq!(column("W"), frame.chart.max[0] + 6.0 + RIGHT);
        // The third axis' trace is drawn against its own scale: it stays in the chart
        // and reaches near its top (the fit leaves some headroom).
        let lines = |color: Color| {
            marks.iter().filter_map(move |m| match m {
                Mark::Line { points, color: c, width, .. } if *c == color && *width == 1.5 => Some(points),
                _ => None,
            })
        };
        let power = trace_style(&data, &data.traces[2], &style).0;
        let top = lines(power).flatten().map(|p| p[1]).fold(f32::MAX, f32::min);
        let a = frame.analog;
        assert!(top >= a.min[1] && top < a.min[1] + 0.1 * a.height(), "top {top} vs {a:?}");
        // The logic trace: its label left of its lane, its levels inside it.
        let clock = trace_style(&data, &data.traces[3], &style).0;
        let lane = frame.lanes[0].1;
        assert!(texts.iter().any(|(t, at)| *t == "V(CLK)" && at[1] == lane.center()[1]));
        let levels: Vec<[f32; 2]> = lines(clock).flatten().copied().collect();
        assert!(!levels.is_empty());
        assert!(levels.iter().all(|p| p[1] >= lane.min[1] && p[1] <= lane.max[1]));
    }

    #[test]
    fn polylines_are_clipped_to_the_rectangle() {
        let r = Rect::new([0.0, 0.0], [10.0, 10.0]);
        // In, out over the top, back in: two pieces, cut at the edge.
        let pieces = clip_polyline(&[[1.0, 5.0], [5.0, 5.0], [5.0, -5.0], [8.0, -5.0], [8.0, 5.0]], r);
        assert_eq!(pieces, vec![vec![[1.0, 5.0], [5.0, 5.0], [5.0, 0.0]], vec![[8.0, 0.0], [8.0, 5.0]]]);
        // A point that isn't finite breaks the line; all outside gives nothing.
        assert_eq!(clip_polyline(&[[1.0, 1.0], [2.0, f32::NAN], [3.0, 3.0]], r), Vec::<Vec<[f32; 2]>>::new());
        assert!(clip_polyline(&[[20.0, 1.0], [30.0, 1.0]], r).is_empty());
    }
}
