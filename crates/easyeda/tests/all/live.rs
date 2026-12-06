//! Against EasyEDA's real API, when `EASYEDA_LIVE` is set (`EASYEDA_LIVE=1 cargo test -p
//! easyeda --test all live`). Nothing is saved: EasyEDA's library data stays theirs.

use easyeda::api::Client;

fn live() -> bool {
    std::env::var_os("EASYEDA_LIVE").is_some()
}

/// Varied parts: chip resistor, LED, MOSFET, QFN with exposed pad, USB-C (slots, polygon
/// pads), dual op amp, SOT-223, LQFN-56, crystal, through-hole header, module.
const PARTS: &[&str] =
    &["C25804", "C2286", "C20917", "C2838500", "C165948", "C7950", "C6186", "C2040", "C9002", "C2337", "C82899"];

#[test]
fn live_parts_import_cleanly() {
    if !live() {
        return;
    }
    let client = Client::default();
    let fetched: Vec<_> = PARTS.iter().map(|c| client.fetch(c).unwrap_or_else(|e| panic!("{c}: {e}"))).collect();
    let out = easyeda::import(&fetched);
    assert!(out.errors.is_empty(), "{:?}", out.errors);
    assert_eq!(out.parts.len(), PARTS.len());
    for w in &out.warnings {
        println!("{w}");
    }
    let mut lib = view::LibraryDoc::new(model::Library::new("LCSC"));
    lib.upsert(out.symbols, out.footprints, out.parts).unwrap();
    assert!(lib.library().validate().is_empty(), "{:?}", lib.library().validate());
    for p in lib.library().parts.iter() {
        let v = &p.variants[0];
        let fp = lib.library().footprints.get(v.footprint.unwrap()).unwrap();
        assert!(!v.connections.is_empty(), "{}: no pad connected", p.name);
        assert!(p.attribution.as_ref().is_some_and(|a| !a.notice.is_empty()), "{}: no notice", p.name);
        assert!(fp.pads.len() >= 2, "{}", fp.name);
    }
}

#[test]
fn live_search_finds_lcsc_parts() {
    if !live() {
        return;
    }
    let page = Client::default().search("AMS1117-3.3", 1, 10).unwrap();
    assert!(page.total > 0 && !page.hits.is_empty());
    assert!(page.hits.iter().any(|h| h.code == "C6186"), "{:?}", page.hits.iter().map(|h| &h.code).collect::<Vec<_>>());
    let found = Client::default().search("C6186", 1, 10).unwrap();
    assert_eq!(found.hits.first().map(|h| h.code.as_str()), Some("C6186"), "an LCSC number finds that part first");
}
