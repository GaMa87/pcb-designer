//! Converts parts fetched by the `fetch` example (`DIR/C25804/…`) into a library file:
//! `cargo run -p easyeda --example convert -- DIR OUT.pcblib` (warnings on stdout).

use std::fs;
use std::path::Path;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [dir, out] = &args[..] else { return Err("usage: convert DIR OUT.pcblib".into()) };
    let mut items = Vec::new();
    let mut entries: Vec<_> = fs::read_dir(dir)?.flatten().filter(|e| e.path().is_dir()).collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let p = e.path();
        let read = |n: &str| fs::read_to_string(p.join(n)).ok();
        let Some(device) = read("device.json") else { continue };
        items.push(easyeda::Fetched {
            code: e.file_name().to_string_lossy().into_owned(),
            device: serde_json::from_str(&device)?,
            symbol: read("symbol.esym"),
            footprint: read("footprint.efoo"),
        });
    }
    let imported = easyeda::import(&items);
    for w in imported.warnings.iter().chain(&imported.errors) {
        println!("{w}");
    }
    let mut lib = view::LibraryDoc::new(model::Library::new("LCSC"));
    lib.upsert(imported.symbols, imported.footprints, imported.parts)?;
    for issue in lib.library().validate() {
        println!("issue: {issue}");
    }
    lib.save_as(Path::new(out))?;
    Ok(())
}
