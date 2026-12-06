//! Fetches LCSC parts into a folder, one subfolder per part: `device.json`, `symbol.json`
//! and `footprint.json` (the components without their documents), `symbol.esym` and
//! `footprint.efoo` (the documents, decrypted). For test fixtures:
//!
//! `cargo run -p easyeda --example fetch -- DIR C25804 C2838500 …`
//! `cargo run -p easyeda --example fetch -- DIR --search WORDS` (writes `search.json`)

use std::fs;
use std::path::Path;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some((dir, codes)) = args.split_first() else {
        return Err("usage: fetch DIR CODE… | fetch DIR --search WORDS".into());
    };
    let dir = Path::new(dir);
    fs::create_dir_all(dir)?;
    let client = easyeda::api::Client::default();
    if codes.first().map(String::as_str) == Some("--search") {
        let result = client.search_raw(&codes[1..].join(" "), 1, 10)?;
        fs::write(dir.join("search.json"), serde_json::to_string_pretty(&result)?)?;
        return Ok(());
    }
    for code in codes {
        let out = dir.join(code);
        fs::create_dir_all(&out)?;
        let uuid = client.device_uuid(code)?;
        let device = client.device(&uuid)?;
        fs::write(out.join("device.json"), serde_json::to_string_pretty(&device)?)?;
        for (kind, ext) in [("Symbol", "esym"), ("Footprint", "efoo")] {
            let Some(id) = device["attributes"][kind].as_str() else { continue };
            let mut component = client.component(id)?;
            let doc = client.document(&component)?;
            if let Some(o) = component.as_object_mut() {
                for k in ["dataStr", "dataStrId", "key", "iv"] {
                    o.remove(k);
                }
            }
            let name = kind.to_lowercase();
            fs::write(out.join(format!("{name}.json")), serde_json::to_string_pretty(&component)?)?;
            fs::write(out.join(format!("{name}.{ext}")), doc)?;
        }
        println!("{code}: {}", device["display_title"].as_str().unwrap_or("?"));
    }
    Ok(())
}
