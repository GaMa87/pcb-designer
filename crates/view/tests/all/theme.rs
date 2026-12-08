//! Themes: views are drawn in the style they are given, and redrawn when it changes.

use std::collections::BTreeMap;

use render::scene::LayerData;
use view::demo::demo_project;
use view::style::{self, Editor, Style, Styles, Theme};
use view::{Document, View, ViewId};

/// Instance colors per layer (order-independent), excluding empty slots.
fn colors(view: &View) -> Vec<BTreeMap<[u8; 4], usize>> {
    view.scene
        .snapshot()
        .layers
        .into_iter()
        .map(|l| {
            let mut m = BTreeMap::new();
            if let LayerData::Full { instances, .. } = l.data {
                for i in &instances[..l.len] {
                    if i.kind != render::primitive::kind::EMPTY {
                        *m.entry(i.color.0).or_default() += 1;
                    }
                }
            }
            m
        })
        .collect()
}

fn light() -> Styles {
    Styles { theme: Theme::Light, ..Default::default() }
}

#[test]
fn restyle_matches_a_fresh_build() {
    let mut doc = Document::new(demo_project());
    doc.run_drc();
    let views = [doc.root(), ViewId::Board];
    let dark: Vec<_> = views.map(|k| colors(&doc.view(k))).into();

    doc.restyle(&light());
    let mut fresh = Document::new(doc.project().clone());
    fresh.restyle(&light());
    for (i, k) in views.into_iter().enumerate() {
        let restyled = colors(&doc.view(k));
        assert_ne!(restyled, dark[i], "{k:?} changed colors");
        // The fresh document has no DRC markers: compare everything else.
        let mut expected = colors(&fresh.view(k));
        let mut got = restyled.clone();
        if k == ViewId::Board {
            let marker = style::LIGHT.drc_marker.0;
            for (a, b) in got.iter_mut().zip(expected.iter_mut()) {
                a.remove(&marker);
                b.remove(&marker);
            }
        }
        assert_eq!(got, expected, "{k:?}");
    }
    assert_eq!(light().of(Editor::Pcb).background(1.0).color, style::LIGHT.background);

    doc.restyle(&Styles::default());
    assert_eq!(colors(&doc.view(doc.root())), dark[0]);
}

#[test]
fn layer_colors_override_per_theme() {
    use render::Color;
    use style::{LayerColor, color_hex, parse_color_hex};
    let red = Color::rgba(0xff, 0, 0, 0x80);
    assert_eq!(parse_color_hex(&color_hex(red)), Some(red));
    assert_eq!(parse_color_hex("#00ff00"), Some(Color::rgb(0, 0xff, 0)));
    assert_eq!(parse_color_hex("00ff00"), None);
    assert_eq!(LayerColor::of(model::LayerId(5)), Some(LayerColor::Inner1));

    let silk = model::LayerId::TOP_SILK;
    let before = Style::default().board_layer_color(silk);
    let red_silk = |theme| BTreeMap::from([(theme, BTreeMap::from([(LayerColor::TopSilk, red)]))]);
    assert_eq!(Style::new(Theme::Dark, &red_silk(Theme::Light)).board_layer_color(silk), before, "other theme");
    assert_eq!(Style::new(Theme::Dark, &red_silk(Theme::Dark)).board_layer_color(silk), red);
    // The board view draws with it after a restyle.
    let mut doc = Document::new(demo_project());
    assert!(!colors(&doc.view(ViewId::Board)).iter().any(|l| l.contains_key(&red.0)));
    doc.restyle(&Styles { layer_colors: red_silk(Theme::Dark), ..Default::default() });
    assert!(colors(&doc.view(ViewId::Board)).iter().any(|l| l.contains_key(&red.0)), "silkscreen redrawn");
}

#[test]
fn editors_draw_in_their_own_theme() {
    let mut doc = Document::new(demo_project());
    let sheet = colors(&doc.view(doc.root()));
    let board = colors(&doc.view(ViewId::Board));

    // A light PCB in the dark app: only the board changes.
    let light_pcb = Styles { editors: BTreeMap::from([(Editor::Pcb, Theme::Light)]), ..Default::default() };
    assert_eq!(light_pcb.theme_of(Editor::Pcb), Theme::Light);
    assert_eq!(light_pcb.theme_of(Editor::Schematic), Theme::Dark, "follows the app");
    doc.restyle(&light_pcb);
    assert_eq!(colors(&doc.view(doc.root())), sheet);
    assert_ne!(colors(&doc.view(ViewId::Board)), board);
    let mut in_light_app = Document::new(doc.project().clone());
    in_light_app.restyle(&light());
    assert_eq!(colors(&doc.view(ViewId::Board)), colors(&in_light_app.view(ViewId::Board)), "as in the light app");

    // Every editor in one theme, whatever its own setting (a print).
    assert_eq!(light_pcb.forced(Theme::Dark).theme_of(Editor::Pcb), Theme::Dark);

    doc.restyle(&Styles::default());
    assert_eq!(colors(&doc.view(ViewId::Board)), board);
}

/// A view is drawn in the style it is made with: two views of one project in two
/// themes side by side, with nothing shared between them.
#[test]
fn views_keep_their_own_style() {
    let project = demo_project();
    let dark = View::new(ViewId::Board, &project);
    let light = View::styled(ViewId::Board, &project, &light().of(Editor::Pcb));
    assert_ne!(colors(&dark), colors(&light));
    assert_eq!(dark.style().theme(), Theme::Dark);
    assert_eq!(light.style().theme(), Theme::Light);
    // Drawing one after the other changes neither.
    let again = View::new(ViewId::Board, &project);
    assert_eq!(colors(&dark), colors(&again));
}
