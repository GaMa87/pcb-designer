# Performance (Apple M4, release)

Budget: about 10k footprints at 60 fps, an edit → board → GPU update within one frame.

| Measurement (10k components unless noted) | Result |
|---|---|
| Schematic connectivity, full rebuild | ~13 ms |
| Board copper connectivity (20k pads) | ~6 ms |
| Zone fill + connectivity + render, whole-board zone | 0.10 s (2k) / 0.54 s (10k) |
| DRC, routed stress board (all clean) | 3 ms (2k) / 14 ms (10k) |
| Redraw users of one library edit (3,333 capacitors) | ~21 ms + 18 ms (old full rebuild ~200 ms) |
| Drag step | ~0.035 ms |
| Drag step, symbol with wires (replayed from the start) | ~0.5 ms |
| Drag step, footprint with tracks (connectivity deferred while dragging) | ~0.2 ms |
| Both canvases animated, ~3 M primitives (stroke font era) | 90–170 fps uncapped |
| GPU frame, 10k board at 3200×2000 offscreen: TrueType texts (~2.9 M instances) / stroke font (0.6 M) | 3.9 ms / 1.1–1.4 ms |

Measure with `edit_bench` (`cargo run -p view --release --example edit_bench`) and
`--stress N`. The stress board (`demo::stress_project`) is routed: a top track per
chain link, the GND rows' ends on vias and a bottom track, a bottom GND zone; DRC finds
nothing on it (`stress_is_valid`). Building it takes ~4.8 s at 10k.

## Later

Things decided to do later. Remove an entry when it's done; add what a change defers.

- Ratsnest of huge nets (7k-pad GND, ~2.3 ms): incremental MST or a worker thread.
- Viewport culling per chunk and level of detail for tiny primitives.
- Same-layer transparency (render each layer to a texture, then composite).
- Incremental schematic connectivity (full rebuild today).
- Drawing symbols as shared, transformed instances (per-instance redraw is the floor of
  library edits).
- `Store` bulk removals (O(n) each), linear scans for refdes numbering and sync lookups.
- Cache the project tree nodes if big libraries make the per-frame rebuild slow.
