//! Cross-probing: what to select in one view for a selection in the other (the two
//! editors' selections are kept in sync).

use editor_core::connectivity::Connectivity;
use editor_core::copper::{BoardConnectivity, CopperItem};
use model::*;
use rustc_hash::FxHashSet as HashSet;

use crate::view::{ViewId, ViewKind};

/// The other view's side of a selection.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Probe {
    /// Objects of the other view, to select there.
    pub objects: Vec<ObjectId>,
    /// Nets of the selection, highlighted on the board.
    pub nets: Vec<String>,
}

/// The other view's side of `selection` in view `from`:
/// * schematic symbols → their footprints; wires, labels and junctions → their nets'
///   tracks and vias on the board;
/// * board footprints → their symbols; tracks and vias → their nets' wires, labels and
///   junctions in the schematic.
pub fn cross_probe(
    project: &Project,
    conn: &Connectivity,
    copper: &BoardConnectivity,
    from: ViewKind,
    selection: &[ObjectId],
) -> Probe {
    let mut probe = Probe::default();
    let mut nets: Vec<String> = Vec::new();
    // The selected parts' components, matched against the other side in one pass.
    let mut components: HashSet<Id> = HashSet::default();
    for &id in selection {
        match (from, id) {
            (ViewKind::Schematic, ObjectId::Symbol(s)) => {
                components.extend(project.schematic.symbols.get(s).map(|s| s.component));
            }
            (ViewKind::Schematic, ObjectId::Wire(_) | ObjectId::Label(_) | ObjectId::Junction(_)) => {
                nets.extend(conn.net_of(id).map(|n| n.name.clone()));
            }
            (ViewKind::Board, ObjectId::Footprint(f)) => {
                components.extend(project.board.footprints.get(f).map(|f| f.component));
            }
            (ViewKind::Board, ObjectId::Track(t)) => {
                nets.extend(copper.net_of(CopperItem::Track(t)).map(str::to_string))
            }
            (ViewKind::Board, ObjectId::Via(v)) => nets.extend(copper.net_of(CopperItem::Via(v)).map(str::to_string)),
            _ => {}
        }
    }
    if !components.is_empty() {
        match from {
            ViewKind::Schematic => probe.objects.extend(
                project
                    .board
                    .footprints
                    .iter()
                    .filter(|f| components.contains(&f.component))
                    .map(|f| ObjectId::Footprint(f.id)),
            ),
            ViewKind::Board => probe.objects.extend(
                project
                    .schematic
                    .symbols
                    .iter()
                    .filter(|s| components.contains(&s.component))
                    .map(|s| ObjectId::Symbol(s.id)),
            ),
        }
    }
    nets.sort();
    nets.dedup();
    match from {
        ViewKind::Board => {
            for name in &nets {
                if let Some(net) = conn.net(name) {
                    probe.objects.extend(net.wires.iter().map(|&w| ObjectId::Wire(w)));
                    probe.objects.extend(net.labels.iter().map(|&l| ObjectId::Label(l)));
                    probe.objects.extend(net.junctions.iter().map(|&j| ObjectId::Junction(j)));
                }
            }
        }
        ViewKind::Schematic if !nets.is_empty() => {
            // One pass over the copper, however many nets.
            let indices: HashSet<u32> = nets.iter().filter_map(|n| copper.net_index(n)).collect();
            for c in copper.items.iter().filter(|c| c.net.is_some_and(|n| indices.contains(&n))) {
                match c.item {
                    CopperItem::Track(t) => probe.objects.push(ObjectId::Track(t)),
                    CopperItem::Via(v) => probe.objects.push(ObjectId::Via(v)),
                    _ => {}
                }
            }
        }
        ViewKind::Schematic => {}
    }
    probe.nets = nets;
    probe.objects.sort();
    probe.objects.dedup();
    probe
}

/// What view `to` selects when the selection in view `from` changes to `selection` (the
/// editors' selections are kept in sync): the board takes the counterpart; a sheet takes
/// the counterpart on it when the board's selection changed, and nothing when another
/// sheet's did (one schematic selection at a time). `probe` is [`cross_probe`] of the
/// selection.
pub fn synced_selection(project: &Project, from: ViewId, probe: &Probe, to: ViewId) -> Vec<ObjectId> {
    match (from, to) {
        (_, ViewId::Board) => probe.objects.clone(),
        (ViewId::Board, ViewId::Sheet(s)) => {
            let sch = &project.schematic;
            probe.objects.iter().copied().filter(|&id| sch.sheet_of(id) == Some(s)).collect()
        }
        (ViewId::Sheet(_), ViewId::Sheet(_)) => Vec::new(),
    }
}
