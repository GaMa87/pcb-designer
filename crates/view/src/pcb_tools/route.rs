//! The Route and Via tools: tracks with their rule checks, the router's pushes and the
//! vias L adds while routing.

use editor_core::Command;
use editor_core::DocCore;
use editor_core::copper::layer_bit;
use editor_core::route_check::{Clash, Probe};
use editor_core::router::{self, RouteMode, Routed};
use model::*;

use super::{Ctx, PcbGhost, PcbSettings, chord_points, snap_to_copper};
use crate::bend::Posture;

/// A via at the end of the leg being drawn.
struct ArmedVia {
    to: LayerId,
    span: Option<[LayerId; 2]>,
    diameter: Coord,
    layers: editor_core::copper::LayerMask,
}

/// The inputs of a clash check of a track leg: route revision, net, layer, width, the
/// leg's segments, how the leg is laid and the layer of a via at its end.
type RouteKey = (u64, Option<String>, LayerId, Coord, Vec<(Point, Point, Option<Point>)>, RouteMode, Option<LayerId>);

/// The Route tool.
#[derive(Clone, Debug, Default)]
pub(super) struct Route {
    /// Start of the track segment being routed.
    pub start: Option<Point>,
    /// Net being routed.
    pub net: Option<String>,
    /// The rule the leg (or the via at its end) breaks.
    pub clash: Option<Clash>,
    /// What `clash` was checked for (only checked again on changes).
    checked: Option<RouteKey>,
    /// The leg as the router lays it (Walk around mode).
    routed: Option<Routed>,
    /// The via the last L added: where, the layer the track came from and the route
    /// revision after it (taken back by the next L if nothing changed since).
    via_added: Option<(Point, LayerId, u64)>,
    /// The layer the via at the end of the leg being drawn goes to (L with
    /// [`PcbSettings::via_at_cursor`]): it follows the pointer and the click places it.
    via_to: Option<LayerId>,
}

/// The track width: the tool's, else the class's of `net` (the design rules' without).
pub(super) fn track_width(s: &PcbSettings, doc: &DocCore, net: Option<&str>) -> Coord {
    s.width.unwrap_or_else(|| doc.project().board.rules.for_net(net).track_width)
}

fn via_diameter(doc: &DocCore, net: Option<&str>) -> Coord {
    doc.project().board.rules.for_net(net).via_diameter
}

impl Route {
    pub fn width(&self, s: &PcbSettings, doc: &DocCore) -> Coord {
        track_width(s, doc, self.net.as_deref())
    }

    /// Segments of the track leg from `start` to `p`: (start, end, point on an arc).
    fn leg(s: &PcbSettings, posture: &Posture, start: Point, p: Point) -> Vec<(Point, Point, Option<Point>)> {
        crate::bend::segments(start, p, s.corners, posture.second(s.bend))
    }

    /// The layer the via at the end of the leg being drawn goes to (L armed it).
    pub fn via_to(&self) -> Option<LayerId> {
        self.via_to.filter(|_| self.start.is_some())
    }

    /// The via at the end of the leg being drawn, if L armed one.
    fn armed_via(&self, s: &PcbSettings, doc: &DocCore) -> Option<ArmedVia> {
        let to = self.via_to()?;
        let span = s.via_pair.then_some([s.layer, to]).filter(|s| !is_through(s));
        Some(ArmedVia {
            to,
            span,
            diameter: via_diameter(doc, self.net.as_deref()),
            layers: span_mask(doc.project(), span),
        })
    }

    /// Where the router stopped short of the pointer (Walk around mode).
    pub fn stopped_short(&self, s: &PcbSettings) -> Option<&Routed> {
        self.routed.as_ref().filter(|r| s.route_mode != RouteMode::Highlight && !r.reached)
    }

    /// What the leg to `p` adds: the router's path (straight segments; the leg's own
    /// when the router left it as it was), else the leg.
    fn route_segments(
        &self,
        s: &PcbSettings,
        posture: &Posture,
        start: Point,
        p: Point,
    ) -> Vec<(Point, Point, Option<Point>)> {
        let leg = Self::leg(s, posture, start, p);
        match &self.routed {
            Some(r) if s.route_mode != RouteMode::Highlight && r.points != chord_points(start, &leg) => {
                r.points.windows(2).map(|w| (w[0], w[1], None)).collect()
            }
            _ => leg,
        }
    }

    /// The cursor at `raw` (grid: `snapped`): on copper within `tol` when snapping to
    /// objects. Returns it and whether it is on copper.
    pub fn hover(
        &mut self,
        ctx: &mut Ctx,
        doc: &mut DocCore,
        (raw, snapped): (Point, Point),
        tol: Coord,
        objects: bool,
    ) -> (Point, bool) {
        let (q, on) = if objects {
            let (q, item) = snap_to_copper(doc, raw, snapped, ctx.s.layer, tol);
            (q, item.is_some())
        } else {
            (snapped, false)
        };
        self.update_clash(ctx, doc, Some(q));
        (q, on)
    }

    /// Check what a click at `cursor` would add.
    pub fn update_clash(&mut self, ctx: &mut Ctx, doc: &mut DocCore, cursor: Option<Point>) {
        let Some(p) = cursor else {
            self.clash = None;
            return;
        };
        let layer = ctx.s.layer;
        let segments = match self.start {
            Some(start) => Self::leg(ctx.s, ctx.posture, start, p),
            None => vec![(p, p, None)],
        };
        let mode = ctx.s.route_mode;
        let width = self.width(ctx.s, doc);
        let key = (doc.route_revision(), self.net.clone(), layer, width, segments, mode, self.via_to);
        if self.checked.as_ref() == Some(&key) {
            return;
        }
        self.checked = Some(key);
        self.clash = None;
        self.routed = None;
        // The router works on the board without the last step's pushes.
        doc.clear_route_preview();
        let Some(start) = self.start else { return };
        if mode != RouteMode::Highlight {
            let points = chord_points(start, &Self::leg(ctx.s, ctx.posture, start, p));
            let via = self.armed_via(ctx.s, doc);
            doc.route_copper();
            let (project, copper) = doc.route_base();
            let pushing = via.as_ref().map(|v| (v.diameter, v.layers));
            let routed = router::route(project, copper, mode, layer, width, self.net.as_deref(), &points, pushing);
            // The via at where the leg ends: its own rules (what can't be pushed).
            if let (Some(v), Some(&end)) = (&via, routed.points.last()) {
                let shove = mode == RouteMode::Shove;
                let net = self.net.as_deref();
                self.clash = router::check_via(project, copper, layer, net, end, v.diameter, v.layers, shove);
            }
            let commands = routed.shoved.commands(project);
            let shown = if commands.is_empty() { Ok(()) } else { doc.set_route_preview(commands) };
            self.routed = Some(match shown {
                Ok(()) => routed,
                // Not expected: the router's pushes are valid commands.
                Err(message) => Routed {
                    points: vec![start],
                    reached: false,
                    blocked: Some(Clash { at: start, message }),
                    shoved: Default::default(),
                },
            });
        } else {
            let mut probes: Vec<Probe> = Self::leg(ctx.s, ctx.posture, start, p)
                .into_iter()
                .map(|(a, b, mid)| Probe::Track { layer, a, b, mid, width })
                .collect();
            if probes.is_empty() {
                return;
            }
            if let Some(v) = self.armed_via(ctx.s, doc) {
                probes.push(Probe::Via { pos: p, diameter: v.diameter, layers: v.layers });
            }
            self.clash = doc.route_clash(&probes, self.net.as_deref(), &[(layer, start), (layer, p)]);
        }
    }

    /// L: the next copper layer `next`, the cursor at `cursor`. While routing, a via joins
    /// the layers at the current end of the track (through, or just the two layers:
    /// [`PcbSettings::via_pair`]); with [`PcbSettings::via_at_cursor`] the leg to the
    /// pointer is laid first, so the via goes there (and the layer stays: returns
    /// false). The via the last L added goes again if the track hasn't gone on since
    /// (and the pointer is still on it): back on the layer it came from, the track needs
    /// none.
    pub fn next_layer(
        &mut self,
        ctx: &mut Ctx,
        doc: &mut DocCore,
        cursor: Option<Point>,
        layers: &[LayerId],
    ) -> Result<bool, String> {
        let cur = ctx.s.layer;
        let next_of = |l: LayerId| {
            let i = layers.iter().position(|&x| x == l).unwrap_or(0);
            layers[(i + 1) % layers.len().max(1)]
        };
        let next = next_of(cur);
        let pending = self.via_added.take();
        if ctx.s.via_at_cursor
            && let (Some(start), Some(cursor)) = (self.start, cursor)
            && cursor != start
        {
            // A via at the end of the leg, to the next layer after the one it goes to now;
            // back to the leg's own layer: none. The click places it.
            let to = next_of(self.via_to.unwrap_or(cur));
            self.via_to = (to != cur).then_some(to);
            self.checked = None;
            self.update_clash(ctx, doc, Some(cursor));
            return Ok(false);
        }
        if let Some(p) = self.start {
            let mut from = cur;
            if let Some((at, orig, revision)) = pending
                && at == p
                && doc.route_revision() == revision
            {
                // Take it back (with what it pushed aside): the track goes on from `orig`.
                doc.undo();
                from = orig;
            }
            if next != from
                && let Err(e) = self.add_via(ctx, doc, p, from, next)
            {
                ctx.s.layer = from;
                return Err(e);
            }
        }
        Ok(true)
    }

    /// Join layers `from` and `to` at `p`, the end of the track being routed, with a via
    /// (unless a via or pad there joins them already).
    fn add_via(&mut self, ctx: &Ctx, doc: &mut DocCore, p: Point, from: LayerId, to: LayerId) -> Result<(), String> {
        use editor_core::copper::CopperItem;
        let (cur, next) = (from, to);
        // Not needed on a via or a through-hole pad joining both layers already.
        let both = layer_bit(cur) | layer_bit(next);
        let joined = doc.current_copper().items.iter().any(|c| {
            matches!(c.item, CopperItem::Via(_) | CopperItem::Pad { .. })
                && c.anchors[0] == p
                && c.layers & both == both
        });
        if joined {
            return Ok(());
        }
        let span = ctx.s.via_pair.then_some([cur, next]).filter(|s| !is_through(s));
        let diameter = via_diameter(doc, self.net.as_deref());
        let layers = span_mask(doc.project(), span);
        let add = Command::AddVia { pos: p, diameter: None, drill: None, span };
        if ctx.s.route_mode == RouteMode::Shove {
            // The via pushes aside what it can.
            doc.drop_route_preview();
            doc.route_copper();
            let (project, copper) = doc.route_base();
            let shoved = router::shove_via(project, copper, cur, self.net.as_deref(), p, diameter, layers);
            let commands = match shoved {
                Ok(s) => s.commands(project),
                Err(c) if !ctx.allows_violations() => return Err(format!("No via here: {}", c.message)),
                Err(_) => Vec::new(),
            };
            let group = crate::interaction::new_group();
            let mut result = Ok(());
            for c in std::iter::once(add).chain(commands) {
                if let Err(e) = doc.execute_grouped(c, Some(group)) {
                    result = Err(e.to_string());
                    break;
                }
            }
            if result.is_err() {
                doc.retract(group);
            }
            doc.close_group();
            result?;
        } else {
            let via = Probe::Via { pos: p, diameter, layers };
            if let Some(c) = doc.route_clash(&[via], self.net.as_deref(), &[(cur, p)])
                && !ctx.allows_violations()
            {
                return Err(format!("No via here: {}", c.message));
            }
            doc.execute(add).map_err(|e| e.to_string())?;
        }
        self.via_added = Some((p, from, doc.route_revision()));
        Ok(())
    }

    /// A click at `p`: starts a track, adds a leg (and the via L armed at its end), ends
    /// on copper or at the same point again. Returns true when the track ended.
    pub fn click(&mut self, ctx: &mut Ctx, doc: &mut DocCore, p: Point) -> Result<bool, String> {
        let layer = ctx.s.layer;
        let Some(start) = self.start else {
            self.start = Some(p);
            self.via_to = None;
            ctx.posture.start();
            let copper = doc.route_copper();
            self.net = copper.item_at(p, layer).and_then(|c| copper.net_of(c.item)).map(str::to_string);
            return Ok(false);
        };
        if start == p {
            self.start = None;
            self.via_to = None;
            return Ok(true);
        }
        ctx.refuse(&self.clash, p)?;
        let segs = self.route_segments(ctx.s, ctx.posture, start, p);
        let Some(&(_, end, _)) = segs.last() else {
            let why = self.routed.as_ref().and_then(|r| r.blocked.as_ref());
            return Err(why.map_or("No room for a track here".into(), |c| format!("No room: {}", c.message)));
        };
        let p = end;
        let ends = doc.route_copper().item_at(p, layer).is_some();
        let points = std::iter::once(start).chain(segs.iter().map(|s| s.1)).collect();
        let mids = segs.iter().map(|s| s.2).collect();
        let width = Some(self.width(ctx.s, doc));
        // With the via at its end (not on copper: the track ends there) and what both
        // pushed (the preview), as one undo step.
        let mut commands = vec![Command::AddTrack { layer, points, width, mids }];
        let via = self.armed_via(ctx.s, doc).filter(|_| !ends);
        if let Some(v) = &via {
            commands.push(Command::AddVia { pos: p, diameter: None, drill: None, span: v.span });
        }
        doc.commit_route(commands).map_err(|e| e.to_string())?;
        if let Some(v) = via {
            ctx.s.layer = v.to;
        }
        self.via_to = None;
        ctx.posture.start();
        self.clash = None;
        self.checked = None;
        self.routed = None;
        if ends {
            self.start = None;
            self.net = None;
        } else {
            self.start = Some(p);
            if self.net.is_none() {
                // Started in free space: the net is known once connected.
                let copper = doc.current_copper();
                self.net = copper.item_at(p, layer).and_then(|c| copper.net_of(c.item)).map(str::to_string);
            }
        }
        Ok(ends)
    }

    /// Escape: the armed via goes, else the track being routed ends. False when there
    /// was neither.
    pub fn escape(&mut self) -> bool {
        if self.via_to.take().is_some() {
            self.checked = None;
            return true; // the via goes, the track goes on
        }
        if self.start.take().is_some() {
            self.net = None;
            return true;
        }
        false
    }

    pub fn ghosts(
        &self,
        (s, posture): (&PcbSettings, &Posture),
        doc: &DocCore,
        p: Point,
        on_copper: bool,
        g: &mut Vec<PcbGhost>,
    ) {
        if let Some(start) = self.start {
            let width = self.width(s, doc);
            let bad = self.clash.is_some();
            let segs = self.route_segments(s, posture, start, p);
            let end = segs.last().map_or(start, |s| s.1);
            let layer = s.layer;
            g.extend(segs.into_iter().map(|(a, b, mid)| PcbGhost::Track { layer, a, b, mid, width, bad }));
            if let Some(v) = self.armed_via(s, doc) {
                g.push(PcbGhost::Via { pos: end, diameter: v.diameter, bad });
            }
        }
        if on_copper {
            g.push(PcbGhost::Target(p));
        }
        g.extend(self.clash.as_ref().map(|c| PcbGhost::Clash(c.at)));
        // Where the router stopped: the leg ends here.
        if let Some(r) = self.stopped_short(s) {
            g.extend(r.points.last().map(|&q| PcbGhost::Clash(q)));
        }
    }
}

/// The Via tool.
#[derive(Clone, Debug, Default)]
pub(super) struct Via {
    /// The net under the cursor (its class sizes the via).
    net: Option<String>,
    /// The rule the via at the cursor breaks.
    pub clash: Option<Clash>,
    /// What `clash` was checked for: route revision, position, span.
    checked: Option<(u64, Point, [LayerId; 2])>,
}

impl Via {
    /// Check what a click at `p` would add.
    pub fn update_clash(&mut self, ctx: &Ctx, doc: &mut DocCore, p: Point) {
        let key = (doc.route_revision(), p, ctx.s.via_span);
        if self.checked == Some(key) {
            return;
        }
        self.checked = Some(key);
        doc.clear_route_preview();
        let layers = span_mask(doc.project(), tool_span(ctx.s, doc));
        // The via takes the net of the copper under it.
        let under: Vec<LayerId> = doc.project().board.copper_layers().map(|l| l.id).collect();
        let copper = doc.current_copper();
        let found = under
            .into_iter()
            .filter(|&l| layers & layer_bit(l) != 0)
            .find_map(|l| copper.at(p, l).map(|c| (l, copper.net_of(c.item).map(str::to_string))));
        let (ends, net) = match found {
            Some((l, net)) => (vec![(l, p)], net),
            None => (Vec::new(), None),
        };
        let diameter = via_diameter(doc, net.as_deref());
        self.clash = doc.route_clash(&[Probe::Via { pos: p, diameter, layers }], net.as_deref(), &ends);
        self.net = net;
    }

    pub fn click(&mut self, ctx: &mut Ctx, doc: &mut DocCore, p: Point) -> Result<bool, String> {
        ctx.refuse(&self.clash, p)?;
        let span = tool_span(ctx.s, doc);
        doc.execute(Command::AddVia { pos: p, diameter: None, drill: None, span }).map_err(|e| e.to_string())?;
        self.update_clash(ctx, doc, p);
        Ok(false)
    }

    pub fn ghosts(&self, doc: &DocCore, p: Point, g: &mut Vec<PcbGhost>) {
        let diameter = via_diameter(doc, self.net.as_deref());
        g.push(PcbGhost::Via { pos: p, diameter, bad: self.clash.is_some() });
        g.extend(self.clash.as_ref().map(|c| PcbGhost::Clash(c.at)));
    }
}

/// Span of the via tool's vias (`None`: through).
fn tool_span(s: &PcbSettings, doc: &DocCore) -> Option<[LayerId; 2]> {
    let span = s.via_span;
    let on_board = |l: LayerId| doc.project().board.copper_layers().any(|c| c.id == l);
    (span[0] != span[1] && on_board(span[0]) && on_board(span[1]) && !is_through(&span)).then_some(span)
}

/// Spans top to bottom.
fn is_through(span: &[LayerId; 2]) -> bool {
    let (lo, hi) = (span[0].0.min(span[1].0), span[0].0.max(span[1].0));
    lo == LayerId::TOP_COPPER.0 && hi == LayerId::BOTTOM_COPPER.0
}

/// Copper layers of a via spanning `span` (`None`: all).
fn span_mask(project: &Project, span: Option<[LayerId; 2]>) -> editor_core::copper::LayerMask {
    let [a, b] = span.unwrap_or([LayerId::TOP_COPPER, LayerId::BOTTOM_COPPER]);
    let (lo, hi) = (a.0.min(b.0), a.0.max(b.0));
    project.board.copper_layers().filter(|l| (lo..=hi).contains(&l.id.0)).fold(0, |m, l| m | layer_bit(l.id))
}
