# App (`app`)

- **`PcbApp` state:** the project document is `doc()` / `doc_mut()` (it lives in the
  Project Library's `LibraryEditor`); sites that borrow other fields at the same time
  use the field path `self.project.lib.doc`. Loaded libraries are `Libraries`
  (`by_key`, `add`, `remove`, `sync` with the project's list, `resync` after a save).
  The tab tree is drawn by `TreeBehavior`, which borrows fields one by one; what it
  can't do itself goes into `deferred` (`Deferred`: close a tab, enter a sheet, open
  another item, Gerber actions), handled right after the tree is drawn.
- **Library item tabs** (`library.rs`): a `LibraryEditor` is a loaded library (document,
  issues, message) with its `ItemTab`s, one per open part, symbol or footprint (camera,
  selection, tool, array mode, part form); at most one tab per item. Libraries have no
  tab of their own. `ItemEditor` borrows a tab with its library (`LibraryEditor::editor`,
  `PcbApp::editor`) and holds the editing code. Tab ids (`Tab::Item`, `Focus::Item`)
  are unique in the run. Undo is the library's, shared by its tabs; an undo or redo
  brings the tab of an item it changed to the front (`front_tab_of`). A tab never shows
  another item, except the preview: "Edit footprint" and "New part" in a tab ask for
  another tab (`ItemTab::navigate`).
  - `open_item` is the one way in: the item's tab if it has one, else the preview tab
    (its tile gets a new `ItemTab`, even across libraries; it may hold a simulation's
    output, see "Output tabs" in [simulation.md](simulation.md)) or a new tab right after the
    tab used last. A single click or arrow key in the Project panel previews
    (`project_panel::preview`), Enter and double-click open; everything else opens
    normal tabs; agents open none. A preview that covers the focused tab takes focus
    (else focus falls to another view and the Project panel's selection follows it
    away).
  - A preview becomes normal on a double-click of its tab or an edit made in it: the
    library's revision is compared around the tab's canvas (`pane_ui`), its panels and
    its actions (`keep_if_edited`), not undo/redo, so undo, MCP and Project panel edits
    don't count.
  - The limit (`Settings::max_library_tabs`, 1–50, default 10) counts item tabs of all
    libraries. `item_tabs::to_close` picks: hidden before visible, least recently used
    (`ItemTab::used`, from `tab_clock`; the focused tab is touched each frame) first,
    the preview last; never the focused or just opened one. Closing loses nothing.
  - `maintain_item_tabs` (each frame, `drop_orphan_tabs`) closes tabs of deleted items
    and drops `ItemTab`s without a tile; state and tiles must stay one-to-one.
- **Layout:** sheets and the PCB are tabs (View → Side by side splits them); a sheet's
  tab is titled with its name, the root's "Schematic". Panels and
  tab groups are rounded with 6 pt gaps of window background. GPU canvases can't be
  clipped, so their corners are masked afterwards (`theme::round_corners`).
- **Tabs:** every tab closes. A closed view keeps its pane (camera, selection);
  `show_view` / `insert_tab` reopen it in its remembered group (`view_groups`). Gotcha:
  `TileId`s are sequential, so `set_layout` clears `view_groups`.
- **Panes** (`Panes`): one per view, made on first use, sheet panes share their grid.
  `sheet_view()` is the sheet worked on (the active one, else the last shown); new
  sheets, placed parts and `focus_schematic` go there. After a revision change,
  `close_missing_sheets` closes tabs and drops panes of deleted sheets. Schematic tools
  follow the pointer: hovering a sheet's canvas while placing switches
  `SchPlacer::sheet` there (`switch_sheet` clears the old preview). Double-clicking a
  sheet symbol opens its tab. Deleting a non-empty sheet asks first (`confirm_sheet_delete`).
- **Move to sheet** (`sheet_picker.rs`): the action (no default key) opens a dialog of
  sheet paths with a filter, without the current sheet and selected sheets' subtrees.
  The move and the carry on the target sheet share one undo group, so Esc undoes the
  move. Sub-sheets dragged in the Project tree onto a sheet re-parent
  (`project_panel::can_drop_sheet`: not onto itself, its subtree or its parent; not
  while searching).
- **Canvas context menu** (`menu::canvas_menu`): a right click (no drag; right drag pans)
  selects the object under the pointer unless it's selected, and opens clipboard,
  rotate/mirror (flip on the board), delete and Move to sheet; one schematic part
  selected adds "Place remaining units" (`Deferred::PlaceRemaining`) and "Tune R1".
  Picks run as `Deferred::Action` after the tiles are drawn. The findings tooltip waits
  while a popup is open (it covered the menu).
- **Floating tool bars** (`toolbar.rs`, icons in `icons.rs`) are drawn after the
  canvas and sense click-and-drag, so presses never reach the canvas. View buttons
  (layers, grid/snap, fit) sit at the bottom left. Buttons show 24 pt icons 4 pt inside
  their fill, like the side bars' buttons: a dock button is 32 pt (`DOCK_BUTTON`, bar
  40 pt), a tool bar button 34 pt (`toolbar::BUTTON`, its fill 1 pt inside so
  neighbours' fills don't touch); the header and view buttons follow `BUTTON`.
  A `ToolButton` with a `flyout` (`toolbar::group`: the drawing tools, `draw_tools`, and
  the schematic's label / no connect / power flag) shows the
  active tool of its list, else the one picked last (`ui.data`, `id.with("picked")`),
  with a corner arrow and no tooltip (it would cover the column). Hovering opens the list
  as a column in a Foreground `Area` to its right; it stays open while the pointer is on
  the button, the column (its rect from last frame, `id.with("column")`) or the gap
  between them. Tooltips of the column's buttons open to the right (`RectAlign::RIGHT_START`).
- **Usage hints** are in the status bar (right side, truncated), not over the canvas:
  `PcbPlacer::status_hint` (with the route clash / stops-short warnings), `Tool::hint` /
  `SchTool::hint`, `ItemTab::status_hint`, `GerberPane::status_hint`, as
  `view::hint::Hint`. `PcbApp::status_hint` picks the editor: the focused item tab, else
  the project view hovered last frame (the status bar is drawn before the canvases), else
  the Gerber tab or the active view. It's computed from state, not left by the canvas.
  The status bar has no editor title (the tabs say it) and no grid; at its right is the
  unit picker (`unit_picker`; the unit is global). Pointer position and grid are
  `toolbar::canvas_readout` at each editor canvas's bottom right (not the previews'), in
  the proportional body font; while dragging it shows, in the strong text colour, the
  dragged position instead (`Interaction::drag_position`: the grabbed object's anchor
  plus the snapped offset; a handle drag's snapped point, `Grips::position`; every tool's but Select's snapped cursor, `position()` of `SchPlacer`,
  `PcbPlacer` and `Placer`, only on the canvas under the pointer), `Unit::cursor_decimals` (mm 2, mil 1, in 3). A unit change
  (status bar or settings: `units::set_unit` only) is caught after the frame, which
  saves the settings and rounds every editor's grid (`PcbApp::round_grids`).
- **Icons** (`icons.rs`) are SVG files: generic ones copied from Tabler
  (`crates/app/icons/tabler/`, MIT, with its licence), electronics ones our own in
  Tabler's style (`crates/app/icons/`: 24×24 viewBox, stroke 2, round caps and joins).
  Everything is drawn in `currentColor`; faint parts use `fill-opacity` /
  `stroke-opacity`, a cut-out ring `#000`. `paint` replaces `currentColor` with white,
  rasterises with resvg (no text, so `default-features = false`) once per icon and pixel
  size (cached as textures in the context's temp data), snaps the square to pixels and
  tints it. So colours stay theme colours: there are no per-theme icon variants. A new
  icon is a file plus a line in the `icons!` table; the test renders every icon and
  checks it is non-empty and white only.
- **Tool windows** (`dock.rs`): icon bars on both edges, never opened automatically.
  Each bar has a top and a bottom `Group`; the left bar also holds the bottom area's group
  at its foot. One open panel per group; a side's two groups stack with a split
  (`left_split` / `right_split`). `Dock` keeps the groups' panel order and the open
  panel per group; `normalize` (on load) puts every panel in exactly one group (new
  panels go to `Panel::default_group`, and open there when they are open by default and
  the group shows nothing else: how saved browser layouts got the Files panel). Open by
  default (`Dock::default`, also View → Reset panel layout): Project, Properties over
  Parts (Files on the web); a saved layout keeps what it had. Buttons sense click-and-drag: `dock_drag` holds
  the dragged panel, the bars record `DropZone`s each frame and `dock_drag_ui` (after
  both bars) draws the indicator and on release moves it (`drop_target`: the nearest
  group of the bar under the pointer; `move_panel`'s index counts the bar's buttons, the
  panel goes before the button at it). View → Reset panel layout keeps the sizes and
  shows hidden panels. Hidden panels (`Dock::hidden`, View → Panels, `Cmd::PanelInBar`)
  keep their place in their group but have no button (`Dock::bar`) and are never open;
  `show` (a panel's shortcut) un-hides. A bar without buttons isn't drawn, except while
  a panel button is dragged (so it can be dropped there). Saved
  in settings when no pointer button is down; scripted runs never save settings.
  Panels: Project (⌘1), Messages (⌘3, unseen-problems badge), Properties (the active
  tool's settings while a tool other than select is active, `App::tool_active`, or an
  item tab's array form or drawing tool; there is no Tool settings panel any more:
  `Panel::ToolSettings` and `Action::PanelToolSettings` stay, never available, so saved
  layouts and keymaps naming them still parse), Board setup, Overview, Schematic setup, Nets (⌘9), Parts (⌘0), Agent activity (unbound). Panel content is drawn through `dock::fixed_size`, which clips
  overflow: egui grows a resizable panel to fit wider content and keeps that size, and
  grids overflow for a frame when they reuse the column widths of the previous
  selection.
- **Messages panel** (`messages.rs`): one tab per `Category` (Schematic: ERC; Board:
  live shorts, flagged copper and the last DRC; Libraries: the loaded libraries' issues),
  the tab headers in the title bar (`panel_frame_ui`), or on a row of their own when the
  panel is narrower than `TABS_WIDTH` plus the title. `status` counts each category's
  findings that aren't excluded by severity (shorts in the short rule's severity,
  flagged copper one warning, library issues warnings); the badge is a check, else the
  count in the colour of the worst, on a faint tint of it (`theme::badge_fill` /
  `BADGE_TINT`; the bar button's bubble is the same, opaque over the icon, red when the
  current problems include errors: `Unseen::errors`, from `status` while the panel is
  closed). Opening the panel on a fine tab switches to one with
  problems (`tab_to_open`). The tab is session only. ERC and DRC findings show as a
  table (`messages::findings_table`, `Row`): collapsible groups per (severity, rule)
  (`CollapsingState`, open by default, at most `SHOWN` rows each; ERC rules ranked by
  `ErcRule::ALL`), rows sorted by message within one so they don't move when ignored,
  and an Ignore column right after the Finding column, which is as wide as its widest
  content (`finding_column_width`: messages and group titles measured each frame, the
  title with room for "n ignored" so it doesn't jump). Shades: rows none, group rows
  `theme::table_group`, column titles `table_header`; both titles bold (`theme::bold_text`, clickable for the group). A row's severity icon sits in
  the `indent`-wide column of a group's arrow (both after `row_padding`, the space right
  of the checkboxes) and its text starts where the group title
  does (the button's padding taken back). A row's checkbox excludes or includes its finding, a group's
  (indeterminate when mixed) all of the group's. Excluded findings stay in their group,
  dimmed. Exclusion comments are kept in files and MCP (`exclude_findings`) but the
  panel no longer edits or shows them.
- **Parts panel** (`parts_ui.rs`): `rows` lists, per library (Project Library first,
  Built-in last; libraries without such parts left out), the parts the last active
  editor places: `!is_board_part` for the schematic, board parts for the board. Search:
  every word in name, category, description, default value or properties. Under each library: a
  `Row::Category` per category (natural order, indented), its parts nested, then the
  uncategorised parts. Rows go through `nav_list::show_with_menu`; the selection is a
  (library key, part id), keys skip the library and category rows, a click on one folds
  it (`toggled`: a set of `Fold`s changed from the default, libraries open and
  categories closed; not while searching, when everything with matches is open). Labels
  in rows truncate: an overflowing row would widen the panel's ui, so the preview takes
  the width from before the list. Under the search field: "Import libraries", or per
  source what it has for the query (`KicadMatches`; `LcscMatches` from
  `LcscImport::match_count`, a search of page size 1 after a pause, separate from the
  window's); a click opens the window on that source (`open_searching`). Actions are the Project
  panel's `Act`s (`Place` imports into the Project Library like the tree). Placing
  surrenders the field's and list's focus so the canvas gets R / X / Esc. Drag and drop
  (the Parts panel and the Project tree's part rows): part rows sense clicks and drags
  in one widget (`nav_list::show_with_menu`'s `draggable`, `Output::drag_started`). Not
  a drag-only widget on top of the row: egui's hit test then drops the click widget
  below, and a drag-only widget counts as dragged on press, so a click never selects.
  A drag start is `Act::DragPart` → `App::part_drag` (`PartDrag`). The
  canvas isn't `hovered` while another widget is dragged, so `view_ui` takes
  `contains_pointer` of a canvas of the right kind (`drop_here`: sheets for schematic
  parts, the board for board parts) as hovering: it marks `over`, feeds the tool the
  pointer, and a release there is the placing click (`place_click`). After the tiles,
  `update_part_drag` starts the Place tool (`place_part`, focus surrendered) when the
  drag enters such a canvas, shows the part's name at the pointer elsewhere, and on a
  release anywhere else ends the tool it started. P is
  `SchFindPart` / `PcbFindPart` (two actions, as an action has one context); power ports
  moved to ⌘P. The preview is `preview::Preview`, invalidated when the library changes.
  A link between the search field and the list (`kicad_link`, always visible) counts
  the KiCad libraries' matches of the query
  (symbols, or footprints on the board; `KicadImport::match_count`, cached per query,
  at most `MATCH_LIMIT`) and opens the import window with the query. The catalog is
  scanned on a background thread the first time (reading every `.kicad_sym` takes
  seconds); `catalog()` joins that scan instead of starting another. Library rows get
  their own background through `nav_list::show_with_menu`'s `fill`.
- **Nets panel** (`nets_ui.rs`): rows from the schematic netlist (pins, sheets) and the
  board's ratsnest by net index (routed, n unrouted, no pads), cached per document
  revision and drawn with `show_rows`. A click is `PcbApp::select_net`: the net's
  wires, labels and junctions on the sheet worked on (else the first sheet with any;
  the parts when it has no wires); with the board active the board selects the net's
  tracks and vias too. A double click also fits the active view.
  Rows show the net class; the context menu assigns one (`NetsAct::SetClass`).
- **Board setup** (`pcb_ui::board_setup`): the Default class's sizes and the board
  rules, then a card per net class (name and nets commit on Enter / focus loss through
  `committed_text`; sizes live while dragging, one undo group), then DRC severities,
  then "Reset to defaults" (rules and severities in one undo group; not the layer
  count, net classes or DRC exclusions).
- **Agent activity** (`activity_ui.rs`, `Agent::activity`, at most 500): each call's
  request name (snake case of the `Request` variant, not always the tool's name), its
  `describe`, the `Debug` arguments and `mcp::Outcome` (`handle` returns it: the result
  text, truncated, the error, or `Deferred` for calls the app answers later), plus the
  undo step when the revision changed. Every call's responder goes through an
  `mcp::Relay`; `Agent::poll_answers` (every frame, busy or not) passes deferred answers
  on and writes them into their entry (by `seq`), so Result shows "waiting" only until
  they arrive. Session only. Rows are a table under column
  titles (When, Tool, Result, What; `Columns`: fixed columns as wide as their widest
  entry, the titles indented by the rows' expand arrows, `spacing.indent`); What is
  the summary, an error's first line and the undo step, truncated. The panel's header
  (`agent_switch.rs`) holds, after a gap behind the title: "Access", a switch that runs
  `Cmd::ToggleAgent` (a red dot and its tooltip tell why a start failed), and a
  read-only text field in the UI font, as wide as the URL in both states (shrinking in
  a narrow panel), with the URL the server listens on or "Access is disabled", then a
  copy button for the URL (disabled while off) and, while on, the number of calls
  (`activity_ui::count`). Clear sits at the right of the column titles. The body shows a failed start's error.
  While the server runs, the panel's bar button has a green dot (`Badge::Live`, tooltip with the
  URL; the status bar shows nothing).
- **Properties of several objects** (`view::multi`): `shared` lists the `Prop`s every
  selected object has (getter per `(Prop, Object)`), with the value when all agree;
  `set_all` sets one on all of them as a single `Update`. Positions are deliberately
  not a `Prop`. Reference and value texts whose owner is selected too are skipped (else
  a part plus its text would share nothing). Via sizes keep a 0.05 mm ring per via;
  rotation is disabled when a selected footprint is locked. Drawings (`shape_get` /
  `shape_set`): `Width` (shared with tracks; the rules' minimum only with a track),
  `Layer` (any but the outline; outline drawings have none), `Filled` (rect, circle,
  polygon), `Dashed` (unfilled ones), `DashLength` / `GapLength` (dashed ones). The
  selection summary names kinds with `kind_name`. The panel shows differing
  values as "mixed" (`units::drag_mixed`, combos with `None`, indeterminate checkboxes).
  Library elements use the same `Prop` / `Value` (`shared_elems`, `set_elems` on an
  item's `Content`): pins (`PinType`, `PinLength`, `ShowPinName`, `ShowPadName`), pads
  (`PadShape` / `PadType` as kinds without parameters: a new rounded rectangle gets
  ratio 0.25, a new hole the single pad form's drill; `CornerRatio`, sizes and drills
  as separate widths and heights, `Back` only for SMD, `Rotation`), footprint drawings
  and texts (`FootprintLayer`, `Back`). The library panel (`library::shared_row`, with
  `Fields::length_mixed` / `number_mixed` so drags group) adds the pads' mask and paste
  rows (`opening_rows`, mixed-aware); the schematic/board panel ignores library values.
- **Text fields** commit through `fields::committed`: Enter (multi-line: ⌘Enter) or
  focus loss, Esc drops the edit. It keeps the edit in egui temp data while focused and
  commits whenever it finds an edit without focus: a click elsewhere drops the focus
  before the field is drawn, so a "reset the buffer while unfocused" check ahead of the
  field (as most fields had) lost the edit. DragValues commit on their own. Fields that
  add something (a parameter, a property) add on Enter too (`fields::entered`).
- **Properties** (`properties.rs`): a symbol and a footprint both have the component's
  Footprint variant combo (`variant_combo`); on the board it leaves out "no footprint"
  variants, which would delete the selected footprint. Text fields keep their typed
  text in buffers keyed by (object, field): the object must be a selected one (others'
  buffers are dropped each frame), and fields being edited are tracked explicitly (focus
  can move to a field drawn earlier in the frame before the edited one sees it go).
- **Project tree** (`project_panel.rs`): project (the root sheet as "Schematic" with its
  sub-sheets nested by name, PCB, Simulation, Project Library, Outputs › Gerber), Built-in Library (read-only),
  External Libraries; new sheets come from the + menu or a sheet's menu (name dialog,
  then the symbol follows the cursor); menus and activation are pure functions returning `Act`s.
  Inside a library's Parts, Symbols and Footprints groups, `categorized` puts a folder
  per category first (`NodeId::Category(owner, group, text_hash(name))`, natural
  order), then the uncategorised items. Items carry their category as `Node::keywords`,
  so the tree search finds a category's items (it shows them, not every folder child).
  "Rename category…" on a folder is `LibraryDoc::rename_category`: one `Update` of all
  the group's items in it. The Category fields (part form; symbol and footprint
  summaries) are `Fields::category`, with suggestions from `fields::categories`: the
  library's and the Built-in library's (cached). Gotcha: egui
  drops focus on Esc before widgets run unless the focused widget's event filter claims
  Esc.
- **Main menu** (`menu.rs`): described once as data, drawn by egui (`bar_ui`) or, on
  macOS, natively with muda (`native_menu.rs`). Gotcha: macOS menus take their key
  equivalents before the window sees the key, so only ⌘ shortcuts become key
  equivalents, and picking one replays its shortcut as an egui key press (keymap context
  and typing rules still apply). The native menu syncs every frame, in place when only
  texts or states change. winit's default menu is off.
- **Help menu, About** (`about.rs`): Documentation opens the Pages site, links open in a
  new tab in the browser (eframe's `links` feature opens them on the desktop). About is
  our dialog, in the app menu on macOS (replacing the system's panel) and in Help
  elsewhere; `--show about` opens it. Check for updates (desktop only) asks GitHub's
  `releases/latest` with `ureq` in the background and compares the numeric parts of the
  tag with `CARGO_PKG_VERSION` (`is_newer`).
- **macOS window** (`title_bar.rs`): transparent title bar with full-size content; our
  strip shows the icon, the project name and "— Edited". Height and button extent come
  from the `NSWindow` (32 pt on macOS 26). The system drags the window by its title bar
  area, which the strip covers: no `StartDrag` (gotcha: with it two drags run, and the
  window jumps away from the pointer when it moves to a screen of another scale; winit
  starts its drag from `NSApp.currentEvent`, not the press). Double-click follows
  `AppleActionOnDoubleClick`; no strip in full screen; `setDocumentEdited` for the dot.
  Every window has it: the others get the same window style (`window_builder`). Only the
  first has an `eframe::Frame` to take the `NSWindow` from; another window's is the
  application's key window the first time its viewport is focused (checked against the
  viewport's outer size, so a file dialog isn't taken for it), kept in a `MainThread`;
  until then (a window restored from the workspace and not clicked yet) the strip uses
  `Chrome::DEFAULT` and shows no dot.
  The window appearance follows the app theme. Gotcha: `theme::apply` pins egui's theme,
  or a window appearance change swaps our visuals for egui's defaults. Gotcha: winit
  delivers a click on an unfocused window as press, release, release; in one frame egui
  saw a double-click and zoomed. `pointer_filter.rs` drops releases without a press.
- **Windows window** (`win_title_bar.rs`): our strip (icon, the egui menus, the project
  name with a dot when unsaved, min/max/close) in place of the system title bar, with the
  native frame kept (shadow, rounded corners, resize borders outside the window, Snap).
  A `SetWindowSubclass` over winit's window procedure, installed on the first frame:
  `WM_NCCALCSIZE` lets the default proc compute the frame, then puts the top back (inset by
  the frame height when maximized: the window then reaches past the screen's edge);
  `WM_NCHITTEST` answers from the `Layout` the strip publishes each frame (physical
  pixels of the client area; pure, unit-tested): the top frame height resizes (not when
  maximized), the window buttons are `HTMINBUTTON`/`HTMAXBUTTON`/`HTCLOSE` (Snap layouts
  need `HTMAXBUTTON`), the menu buttons `HTCLIENT`, the rest `HTCAPTION` (drag,
  double-click, system menu by Windows), everything `HTCLIENT` while an egui popup is
  open (so a click closes it). Gotchas: mouse input on the window buttons comes as
  `WM_NC*` messages egui never sees, so the subclass tracks hover (`TrackMouseEvent`
  with `TME_NONCLIENT` for the leave) and the press, repaints through a stored
  `egui::Context`, and posts `WM_SYSCOMMAND` on release; it swallows the button
  down/double-click messages, as Windows' default handling would draw classic buttons.
  egui's `MenuBar` takes the full width: `menu::bar_ui` returns its buttons' extent for
  the hit test. The title bar turning into client area grows the client by its height:
  `install` shrinks the window (or its restored placement when maximized) by that much,
  so the saved size stays the size. `SetTheme` follows the app theme (DWM border, system
  menu). Not tested on Windows 10 (DWM draws no top border there for this layout).
- **App icon:** `cargo run -p render --example app_icon -- crates/app/assets/icon.png`
  (committed; deterministic). Drawn on black and white to recover alpha; the squircle is
  two offset triangle fans so their hairline gaps cover each other. Used as the window
  icon everywhere. The `.app` (`scripts/bundle-macos.sh`) has the Liquid Glass icon
  instead: `crates/app/macos/AppIcon.icon`, an Icon Composer document (`icon.json`: a
  solder-mask green gradient fill and one glass group: the opaque copper layer
  `Assets/copper.svg` on the full 1024 canvas, the artwork scaled by 1024/824, with holes
  for the drills, over `drills.svg`, dark circles a little larger than the holes, so the
  copper keeps its glass edge around them). Xcode 26's `actool`
  compiles it into `Assets.car` (`CFBundleIconName`) and an `AppIcon.icns` for older
  macOS; without it (Command Line Tools only) the script falls back to the flat PNG.
  Edit it in Icon Composer (in Xcode's `Contents/Applications`) or by hand. Gotcha: the
  glass closes an open stroked SVG path with a visible hairline chord, so each trace
  segment is its own `<line>`. `swift scripts/icon-preview.swift APP OUT` draws the
  bundle's icon as macOS shows it, without installing.
  Unbundled (`cargo run`) macOS shows the app as `pcb-designer`; `setProcessName` and an
  embedded `__info_plist` don't change that.
- **Clipboard:** egui-winit turns ⌘/Ctrl+X/C/V into `Event::Cut/Copy/Paste(text)`, not
  key events; `Keymap::triggered` maps them back to their shortcuts, and
  `Shortcut::event` does the reverse for native menu picks and scripts (so text fields
  still get them). Writing goes through `ctx.copy_text` (`copy_out`, end of frame);
  reading uses the paste event's text, else `arboard` (`clipboard.rs`). A paste goes to
  the view under the pointer; `carry_clip` re-pastes it on another sheet when the
  pointer moves there. Scripts touch the real system clipboard.
- **Keymap** (`keymap.rs`): actions are global or per context (library, schematic,
  board); contexts may share keys. `ToolMeasure` (M) and `ToolSelect` are global. The
  Gerber tab has no context of its own: `Focus::Gerber` (set by clicking or opening it)
  routes M, Select, Esc and fit to it (`gerber_action`) and blocks the other view keys.
  `PcbApp::focus` (`Project`, `Library(key)`, `Gerber`) picks who takes keys; `active`
  is the project pane and stays meaningful under any focus (paste target, sheet
  worked on). `follow_visible_tabs` (every frame) drops focus from hidden tabs. `works_while_typing` for window-level actions.
  While an egui widget has the keyboard (a field, the project tree, a list), only those
  run. egui lets a widget's focus go on a click elsewhere, not on a press that becomes a
  drag, so a press on a canvas takes the keyboard itself (`canvas::take_keyboard` in
  `Canvas::ui`): else a part dragged right after a click in the tree can't be undone.
- **Settings** (`settings.rs`, `PCB_DESIGNER_CONFIG` overrides the folder): theme, unit,
  recent projects, changed key bindings, MCP port and start-on-launch, library cache
  folder, the Settings window's page and size, the most library tabs. The panels, the
  window frame and all remembered tool settings are the project's (workspace): older
  files' `dock`, `window` and `tools` are ignored, so the next save drops them.
  Saves merge (`Settings::save_changes`, `PcbApp::settings_base`): each top-level field
  this app changed since it loaded or last saved is written over the file's, the rest
  is kept, and `recent` is merged, so several running instances don't undo each other.
  Other instances' changes aren't applied live (only at the next start).
  One broken field makes the whole file fall back to defaults.
- **Settings window** (`settings_ui.rs`): a category list with a search field, the page
  on the right; changes apply at once and come back to the app as `Changes`. Search:
  each row is in `ENTRIES` (page, label, keywords; `Rows::row` looks its keywords up by
  label, so a new row needs an entry), keymap rows match by action name and shortcut
  text. `--show settings:PAGE` opens it (screenshots). `MIN_SIZE` is wide enough for
  the widest page (Appearance's UI scale buttons): egui grows a window to its content, so
  a narrower minimum made switching pages widen the window. A wider page needs it raised;
  text of unbounded length (paths, messages) wraps or sits in fixed-width fields.
- **Remembered tool settings** (`view::tool_memory`): `SchSettings`, `PcbSettings`,
  `tools::Settings` and `ArrayForm` serialize their style fields; transient ones
  (rotation, the next name, the routing layer, the zone net) are `#[serde(skip)]` and come
  back from the struct's `Default` (container-level `#[serde(default)]`).
  Kept as untyped JSON values by family (`PcbApp::tools`, so one that no longer parses
  falls back alone), saved in the project's workspace. `sync_tool_memory` (every
  frame) stores what differs from the defaults, saves the workspace a second after the
  last change and hands library editor changes to the other editors
  (`ItemTab::recall`). `set_tools` applies a project's (missing families: defaults);
  Settings → Tools' reset uses it too. A new settings field is remembered unless
  skipped.
- **UI scale** is egui's zoom factor (`Settings::ui_scale`, 80–200 %); egui's own ⌘+/⌘−
  zoom keys are off (`zoom_with_keyboard`), those keys zoom the canvas.
- **Layer colours** (`view::style::LayerColor`, `Styles::layer_colors`): changed board
  layer colours per theme, part of every `Style` (`Style::board_layer_color`, so board,
  footprint editor, Gerber viewer and MCP renders follow); a change sets the styles
  anew and restyles. Stored as hex strings in the settings. Schematic colours are fixed.
  The page edits one theme's (`SettingsWindow::colors_of`, at first the PCB editor's),
  reading them from a `Style` of that theme (the chrome keeps the app's).
  Edited with `color_edit` (app): a swatch with our own picker popup (egui's has a copy
  button whose glyph our fonts lack) and the hex code, editable (pasted codes apply while
  typing, `#` optional).
- **Several windows:** File → New window (`Action::NewWindow`, Cmd+Shift+N) opens a
  new project in a window of this process ([windows.md](windows.md), "Several projects"). The Dock menu's New
  Window (`native_menu::dock_menu`) adds `applicationDockMenu:` to winit's
  `WinitApplicationDelegate` class at runtime (`class_addMethod`) and returns a muda
  menu, whose item comes back through muda's events. Gotcha: that relies on winit's
  delegate class name. A taken MCP port (another instance) moves the server to the next
  free one (up to 20 tries, `Agent::note` says so).
  Opening (Open, Open recent, Open example) asks This Window / New Window
  (`ask::open_where`), except in a blank window (`is_blank`: untitled, unmodified, no
  symbols, wires, footprints…). `Settings::last_project` (and `reopen`) are written
  even when unchanged (`save_changes_always`), so the instance that quit last wins; a
  start without a project (`Startup::Last`) opens them. The headless server starts
  empty.
- **Window** size, position, maximized and fullscreen are tracked every frame
  (`track_window`) and saved in `on_exit` (eframe persistence stays off). Scripted and
  screenshot runs keep 1600×1000 and never write settings or workspaces. A position on a
  screen that is gone is left to the OS (macOS keeps titled windows on screen).
- **Project name** (`Project.name`, `name` in `project.pcbproj`; independent of the
  folder's name): changed by `SetProjectName` through `Setup` (undoable). A project still
  named "Untitled" (`app::UNTITLED`) takes its folder's name when saved (`save_to`), an
  undo step of its own.
- **Workspace** (`workspace.rs`, `PROJECT/.pcb-designer/workspace.json`, the folder has
  a `.gitignore` of `*`): the tab tree as `Node` (tab groups with the front tab, splits
  with shares), tabs by `TabRef` (sheet id, board, item tabs by library file, item and
  preview flag, Gerber), each pane's camera and hidden layers (by layer name; a new view hides
  `view::HIDDEN_BY_DEFAULT`), the item
  tabs' cameras least recently used first (`items`, their recency), the routing layer,
  the Project panel's expanded nodes (`tree`: `TreeRef`, `NodeId` with libraries as
  `LibRef`, sorted; absent: the defaults, applied once per project through
  `ProjectPanel::expanded_set`), the panels (`dock`), the window frame (`window`, read
  in `desktop::main` for the startup project via `workspace::window_of`; opening another
  project in a running window doesn't move it) and the remembered tool settings
  (`tools`, every family, the library editors' too: libraries are shared, their tool
  choices needn't be).
  Projects without them (new ones) start with the defaults (`PcbApp::dock` is
  `Dock::default`, the window the OS's or cascaded). Panel changes save the workspace
  once a resize is done. Scripted and screenshot runs don't apply a project's dock or
  tools (`--panel`, predictable tools).
  Saved on save, before another project replaces it and in `on_exit`; restored in
  `replace_document` and at startup (not with `--side-by-side`). Tabs that no longer
  resolve (deleted sheets, libraries not loaded) are dropped; a layout with nothing left
  keeps the default tree.
- **UI fonts** (`theme::install_fonts`): egui's defaults plus JetBrains Mono (the canvas
  font's bytes, `font::REGULAR`) as the last fallback of both families, for
  arrows and ⌘ ⇧ ⌥ (so `format_shortcut` shows symbols, not "Cmd+"). ↺ and other
  symbols are still missing: `theme::tests::ui_strings_have_glyphs` scans the string
  literals of `app` and `view` and fails on a character without a glyph.
- **Panel forms** (`fields.rs`): panels and windows draw in a `form_scope` (the dock
  wraps `panel_ui`, `theme` wraps window contents): every `fields::grid` in it shares
  one label column, last frame's widest `fields::label` (at most 45 % of the width,
  longer labels wrap; a change repaints). In a grid (`IN_GRID`, a thread local) value
  widgets fill the value column: `fill`, `combo_box`, `units::drag`, `Fields::number`,
  `Fields::text_hint`, `SiFields::field` (their `width` is for outside grids);
  `pair` splits it in halves, `sized` gives a field less room (a button after it). Use
  these, not `egui::ComboBox` / `ui.add(DragValue)`, in grids. Text: `subject` (a section
  title with a dim subtitle: the selection or tool; tool settings reserve it with `reserve_subject` and draw it
  last, since the tool sets its help), `section` (bold 14 pt, no space at the panel
  top), `collapsing` / `collapsing_note` (long lists, rarely edited sections such
  as a component's Simulation; closed at first, with a note saying what's inside), `hint` (one line), `info_button` (help longer than
  a line: hover shows it, a click pins it). Every `CollapsingState` header goes through
  `collapsing_header`, which toggles on a click anywhere on the header (a click area
  registered after it, so on top of its widgets and the arrow; egui's own toggles on the
  arrow only); `egui::CollapsingHeader` already does. Bodies are unindented
  (`body_unindented`, `show_unindented`): no line on their left, so an open section looks
  like a plain one. The arrow starts where the labels around do: `collapsing_header`
  narrows egui's `indent` (the arrow's button) to the arrow while drawing the header,
  `tight_arrow` does it around an `egui::CollapsingHeader` (there it's the arrow plus the
  gap before the title, which starts at `indent`). `check_row` (boolean: label left, bare
  box), `search_field` + `summary` (list panels). Every search or filter field is
  `clearable`: a round × inside its right end while it has text (the field's right
  margin keeps text clear of it; added after the field so it gets the click; a click
  clears, keeps the focus and marks the field changed). The Settings window keeps its own
  wide layout (`Rows`), the part form its own field widths. Panel titles, tab titles and
  section titles share `theme::TITLE_SIZE`; panel title rows and the tab bar have the
  `panel_header` shade and `TITLE_ROW_HEIGHT` (the dock paints the shade behind the row
  once it's laid out), the
  active tab the panel's colour.
- **Dialogs:** use `theme::dialog` (modal, accent title; bold is faked by
  `theme::bold_label`) and, for non-modal resizable ones, `theme::window` (same frame
  and title bar, a × button, opens centred; Settings, KiCad import). Bus prompts are `name_prompt.rs`.
- **Recovery copies** (`recovery.rs`): saving stays explicit. Each running app has a
  slot in the settings folder's `recovery/` (unsaved projects too, nothing in project
  folders), with a recovery copy written 5 minutes (`INTERVAL`) after the first change
  not in it, on a thread (a clone of the project), into `project.next/` and then swapped
  in, the meta file last. The slot empties when the document is unmodified again (saved,
  undone) or replaced, and goes on a clean quit (`on_exit`). The app holds an exclusive
  lock on the slot's `lock` file (`File::try_lock`) while it runs; the OS lets go when it
  crashes, so unlocked slots are what `left_over` offers at start and when opening their
  project (Restore / Discard / Later). Restore opens the copy with `DocCore::mark_unsaved`
  and its folder, if it still exists; the copy then moves to this app's slot. Scripted
  runs keep copies only with `PCB_DESIGNER_CONFIG`.
- **Native file dialogs** (`file_dialog.rs`) never block the frame. A blocking
  `rfd::FileDialog` runs a nested event loop inside winit's event handler, and on macOS
  the save panel can deliver an event winit queued meanwhile: winit aborts ("tried to
  handle event while another event is currently being handled"). So `Dialog<T>` opens
  `rfd::AsyncFileDialog` (a sheet on macOS) and its owner polls it each frame; `T` says
  what to do with the path (`Chosen` in the app). A save that needs a dialog (an
  unsaved project, Save As) takes a `Then`: what the save interrupted (an export,
  opening another project, quitting) runs again once it saved (gotcha: save first,
  then run the `Then` if it worked; `then.filter(|_| save())` never saved when nothing
  waited). A script's `dialog PATH` / `dialog cancel` step answers the next dialog
  (`Dialog::answered`) instead of showing it, so saves can be tested headlessly.
- **Question dialogs** (`ask.rs`) are in-app modals (`theme::dialog`, `Prompt<T>`),
  never `rfd::MessageDialog`. The button Enter picks (`default_primary`) is drawn with
  `theme::accent_button`; destructive confirms have none. Gotcha: `rfd`'s Linux portal backend shells out to `zenity`
  for message boxes and silently returns `Cancel` when `zenity` isn't installed, which
  blocked closing the app whenever anything was modified. Window close (`handle_close`
  in `eframe::App::logic`, so occluded/minimized closes are caught too) cancels the close
  and asks once (`ask_close`): the single-item Save question, or for several unsaved
  items `Prompt::save_several` (a checkbox each; Save All, Save Selected (`Answer::Selected`
  with the ticked indices), Don't Save, Cancel). The answer becomes `CloseFlow::to_save`,
  saved in turn by `continue_close` (the `then` of each save, so a Save As file dialog
  continues it once answered; items saved meanwhile are skipped); a failed or cancelled
  save clears `closing` and the window stays.
- **GPU canvases** (`canvas.rs`): each `Canvas` takes a unique id and its own `GpuScene`
  in `CanvasResources`; dropping the canvas queues the id and the next `prepare` frees
  the scene. Gotcha: a new canvas only receives the scene's incremental uploads, so it
  must start with a scene that wasn't uploaded elsewhere (a fresh `ItemView`, or keep
  the canvas with its scene).
  - **Endless pan** (`Canvas::pan_drag`): middle/right drag pans by the pointer's own
    movement, not egui's `drag_delta`. Within `WRAP_MARGIN` of the edge it warps the
    cursor across (`ViewportCommand::CursorPosition`, `wrap_point`). The warp's arrival
    is detected by position: until a pointer position closer to the target than to
    the old point arrives, positions are stale (macOS's warp sends no event; Windows'
    does). A position that stays near the old point means the warp failed; after
    `WARP_TRIES` failures in a row (Wayland can't warp) pans stop warping. Scripted
    input can't test it: the warp moves the real cursor.
  - **Crosshair** (View → Crosshair, Shift+X, `Settings::crosshair`): `Canvas::ui`
    draws it with egui at the raw pointer (not snapped) while the canvas is hovered,
    under the overlays drawn after it. The switch is a global (`canvas::set_crosshair`,
    set each frame) so every `Canvas::ui` (editors, Gerber viewer) follows it without
    threading the setting through; previews only `paint` and never show them. Colour:
    `Palette::crosshair`, the 45° lines at half strength, one physical pixel wide;
    dashed rays from a hole around the pointer (`CROSSHAIR_*` constants).
- **Previews** (`preview.rs`): `Preview` is a view-only `ItemView` + `Canvas` in a box
  (fitted every frame to `ItemView::content_bounds`, no grid, axis or origin, square
  corners with a border, a hint or error text when empty), in its item's editor theme
  (`Canvas::editor` also gives the crosshair its colour). It restyles itself on a
  theme change. Previews switch items instead of being recreated, so their count stays
  fixed (two per part form, two in the import window). The part form shows the symbol
  of a chosen unit and the footprint of a chosen variant (`view::item::PartPreview`,
  falling back to the first); a click opens the item.
- **Dev aids:** `--script` steps (see AGENTS.md), `--screenshot` (captures egui output:
  the native window buttons don't show), `--panel`, `--show`, `--select`.

## Later

Things decided to do later. Remove an entry when it's done; add what a change defers.

- The long-press pick list in library item tabs (cycling by clicking works there).
- Item tabs: a "Keep preview open" action and a "Close tab" key; a way to discard a
  listed library's unsaved changes short of removing it from the project.
- macOS: more content in the title strip; "Fill" on title double-click (no public API,
  zooms today).
- Native menus don't show shortcuts without ⌘ (they would steal typing).
- Remove weird items in native macOS Edit menu: Autofill, Start dictation, Emoji and symbols?
  Is that even possible? It seems to be there in any app...
- CJK text in the editor views: the canvas font (the `font` crate) has Latin only, so
  Chinese part names, values and texts on sheets and boards show boxes (the UI around them
  uses system fonts). Needs SDF glyphs for a CJK font, generated on demand.
