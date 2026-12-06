//! LCSC parts: a device (attributes) with its symbol and footprint → library objects, each
//! keeping where it came from ([`Attribution`]).

use std::collections::BTreeMap;

use model::*;
use serde_json::Value;

use crate::doc::Doc;
use crate::{footprint, symbol};

/// The source named when a document doesn't say (EasyEDA's notice asks for this name).
pub const OFFICIAL: &str = "JLCEDA/EasyEDA Official Library";
/// The home pages EasyEDA's notice asks to link.
pub const HOME_PAGES: [&str; 2] = ["https://lceda.cn/", "https://easyeda.com"];

/// What was fetched of one LCSC part: the device and its symbol and footprint documents.
#[derive(Clone, Debug)]
pub struct Fetched {
    /// The LCSC number ("C25804").
    pub code: String,
    pub device: Value,
    pub symbol: Option<String>,
    pub footprint: Option<String>,
}

/// Library objects ready to be inserted, plus notes for the user.
#[derive(Clone, Debug, Default)]
pub struct Imported {
    pub symbols: Vec<Symbol>,
    pub footprints: Vec<Footprint>,
    pub parts: Vec<Part>,
    /// `C25804: message`.
    pub warnings: Vec<String>,
    /// Parts that failed.
    pub errors: Vec<String>,
}

/// A device attribute, trimmed; empty when missing.
pub fn attribute(device: &Value, key: &str) -> String {
    device["attributes"][key].as_str().unwrap_or("").trim().to_string()
}

/// The attribution of `doc` (its notice; the official library's name when it has one)
/// for LCSC part `code`.
fn attribution(doc: Option<&Doc>, device: &Value, code: &str) -> Attribution {
    let notice = doc.and_then(Doc::license).unwrap_or("").to_string();
    let creator = device["creator"]["nickname"].as_str().unwrap_or("");
    let source = if notice.contains("Official") || creator == "LCSC" || creator.is_empty() {
        OFFICIAL.to_string()
    } else {
        format!("EasyEDA, by {creator}")
    };
    let mut links: Vec<String> = HOME_PAGES.iter().map(|s| s.to_string()).collect();
    links.push(format!("https://www.lcsc.com/product-detail/{code}.html"));
    Attribution { source, reference: code.to_string(), links, notice }
}

/// A manufacturer's name without its Chinese name in brackets ("TI(德州仪器)" → "TI").
pub fn manufacturer(name: &str) -> String {
    let name = name.trim();
    if let Some(open) = name.rfind(['(', '（'])
        && open > 0
        && !name[open..].is_ascii()
    {
        return name[..open].trim().to_string();
    }
    name.to_string()
}

/// The part name: the manufacturer's part number, else EasyEDA's title.
pub fn part_name(device: &Value, code: &str) -> String {
    let mpn = attribute(device, "Manufacturer Part");
    if !mpn.is_empty() {
        return mpn;
    }
    device["display_title"].as_str().map(str::trim).filter(|s| !s.is_empty()).unwrap_or(code).to_string()
}

/// Converts fetched parts; a part without a usable symbol fails (reported in `errors`),
/// one without a footprint gets a "no footprint" variant.
pub fn import(items: &[Fetched]) -> Imported {
    let mut out = Imported::default();
    for item in items {
        if let Err(e) = import_one(item, &mut out) {
            out.errors.push(format!("{}: {e}", item.code));
        }
    }
    out
}

fn import_one(item: &Fetched, out: &mut Imported) -> Result<(), String> {
    let (code, device) = (item.code.as_str(), &item.device);
    let name = part_name(device, code);
    let warn = |out: &mut Imported, w: &str| out.warnings.push(format!("{code}: {w}"));
    let sym_text = item.symbol.as_deref().ok_or("no symbol")?;
    let sym_doc = Doc::parse(sym_text)?;
    let sym = symbol::convert(sym_text, code, &name)?;
    for w in &sym.warnings {
        warn(out, w);
    }
    let sym_attr = attribution(Some(&sym_doc), device, code);
    let footprint = match &item.footprint {
        Some(text) => {
            let doc = Doc::parse(text)?;
            let uuid = attribute(device, "Footprint");
            let fp_name = device["footprint"]["display_title"]
                .as_str()
                .or(doc.title())
                .map(str::to_string)
                .unwrap_or_else(|| attribute(device, "Supplier Footprint"));
            match footprint::convert(text, &uuid, &fp_name) {
                Ok(mut f) => {
                    for w in &f.warnings {
                        warn(out, &format!("footprint {fp_name}: {w}"));
                    }
                    f.footprint.attribution =
                        Some(Attribution { reference: fp_name.clone(), ..attribution(Some(&doc), device, code) });
                    Some(f.footprint)
                }
                Err(e) => {
                    warn(out, &format!("footprint {fp_name}: {e}"));
                    None
                }
            }
        }
        None => None,
    };
    let mut variants = Vec::new();
    if let Some(fp) = &footprint {
        let connections = connect(&sym.numbers, fp);
        let unconnected =
            fp.pads.len() - connections.iter().map(|c| c.pad).collect::<std::collections::BTreeSet<_>>().len();
        if unconnected > 0 {
            warn(out, &format!("{unconnected} pad(s) of {} have no pin", fp.name));
        }
        variants.push(PartVariant {
            id: Id::derived(&["easyeda-variant", code, &fp.id.to_string()]),
            name: fp.name.clone(),
            footprint: Some(fp.id),
            connections,
        });
    } else {
        warn(out, "no footprint; its components aren't placed on the board");
        variants.push(PartVariant::no_footprint(Id::derived(&["easyeda-variant", code, ""])));
    }
    let mut properties = BTreeMap::new();
    properties.insert("LCSC".to_string(), code.to_string());
    for (key, attr) in [("Manufacturer", "Manufacturer"), ("MPN", "Manufacturer Part"), ("Datasheet", "Datasheet")] {
        let mut v = attribute(device, attr);
        if key == "Manufacturer" {
            v = manufacturer(&v);
        }
        if !v.is_empty() {
            properties.insert(key.to_string(), v);
        }
    }
    let class = attribute(device, "JLCPCB Part Class");
    if !class.is_empty() {
        properties.insert("JLCPCB part class".to_string(), class);
    }
    let prefix = attribute(device, "Designator").trim_end_matches('?').to_string();
    let value = Some(attribute(device, "Value")).filter(|v| !v.is_empty()).unwrap_or_else(|| name.clone());
    let description = device["description"].as_str().unwrap_or("").trim().to_string();
    let units =
        sym.units.iter().zip(&sym.unit_names).map(|(s, n)| PartUnit { name: n.clone(), symbol: s.id }).collect();
    for mut s in sym.units {
        s.attribution = Some(Attribution { reference: s.name.clone(), ..sym_attr.clone() });
        if !out.symbols.iter().any(|x| x.id == s.id) {
            out.symbols.push(s);
        }
    }
    if let Some(fp) = footprint
        && !out.footprints.iter().any(|f| f.id == fp.id)
    {
        out.footprints.push(fp);
    }
    out.parts.push(Part {
        id: Id::derived(&["easyeda-part", code]),
        name,
        category: String::new(),
        description,
        prefix: if prefix.is_empty() { "U".into() } else { prefix },
        default_value: value,
        units,
        variants,
        properties,
        sim: None,
        source: None,
        attribution: Some(sym_attr),
    });
    Ok(())
}

/// Pads to the pins with their number (several pads may share one).
fn connect(numbers: &[(u32, Id, String)], fp: &Footprint) -> Vec<PadConnection> {
    let mut by_number: BTreeMap<&str, (u32, Id)> = BTreeMap::new();
    for (unit, pin, number) in numbers {
        by_number.entry(number.as_str()).or_insert((*unit, *pin));
    }
    fp.pads
        .iter()
        .filter_map(|pad| by_number.get(pad.name.as_str()).map(|&(unit, pin)| PadConnection { pad: pad.id, unit, pin }))
        .collect()
}
