//! The migrations of [`super::MIGRATIONS`], on a file's JSON.

use std::collections::{HashMap, HashSet};

use serde_json::{Map, Value};

/// Library 1 → 2: pins lose their numbers (a placed component shows the pads of its
/// variant instead), and their names become unique within the symbol.
///
/// - Pins of the same name on the same spot (KiCad's stacked pins) merge into the first:
///   the others' pad connections and simulation ports move to it.
/// - An empty or `~` name becomes the number; a repeated name gets the number appended
///   (`GND_10`), or a counter without one (`GND_2`).
/// - `show_number` becomes `show_pad`.
/// - An embedded part still equal to its library version (its stored content hash
///   matches) gets the hash of its migrated content: the library migrates the same way,
///   so "update from library" keeps calling it up to date.
pub(super) fn pins_without_numbers(v: &mut Value) -> Result<(), String> {
    let lib = v.as_object_mut().ok_or("not an object")?;
    let unchanged: Vec<bool> =
        parts(lib).iter().map(|p| stored_hash(p).is_some_and(|h| Some(h) == content_hash(lib, p).as_deref())).collect();

    // Merged pins: (symbol id, pin id) → the pin id that stays.
    let mut merged: HashMap<(String, String), String> = HashMap::new();
    if let Some(Value::Array(symbols)) = lib.get_mut("symbols") {
        for symbol in symbols {
            let sid = id_of(symbol).to_string();
            let Some(Value::Array(pins)) = symbol.get_mut("pins") else { continue };
            let mut first: HashMap<(String, String), String> = HashMap::new();
            pins.retain(|pin| {
                let key = (str_of(pin, "name").to_string(), pin.get("pos").map(Value::to_string).unwrap_or_default());
                match first.get(&key) {
                    Some(keep) => {
                        merged.insert((sid.clone(), id_of(pin).to_string()), keep.clone());
                        false
                    }
                    None => {
                        first.insert(key, id_of(pin).to_string());
                        true
                    }
                }
            });
            let mut used: HashSet<String> = HashSet::new();
            for (i, pin) in pins.iter_mut().enumerate() {
                let (name, number) = (str_of(pin, "name"), str_of(pin, "number"));
                let base = if name.is_empty() || name == "~" {
                    if number.is_empty() { (i + 1).to_string() } else { number.to_string() }
                } else if used.contains(name) && !number.is_empty() {
                    format!("{name}_{number}")
                } else {
                    name.to_string()
                };
                let mut unique = base.clone();
                let mut n = 2;
                while used.contains(&unique) {
                    unique = format!("{base}_{n}");
                    n += 1;
                }
                used.insert(unique.clone());
                let Value::Object(old) = std::mem::take(pin) else { return Err("a pin is no object".into()) };
                let mut new = Map::new();
                for (k, v) in old {
                    match k.as_str() {
                        "number" => {}
                        "name" => {
                            new.insert(k, Value::from(unique.clone()));
                        }
                        "show_number" => {
                            new.insert("show_pad".into(), v);
                        }
                        _ => {
                            new.insert(k, v);
                        }
                    }
                }
                *pin = Value::Object(new);
            }
        }
    }

    if !merged.is_empty()
        && let Some(Value::Array(parts)) = lib.get_mut("parts")
    {
        for part in parts {
            let units: Vec<String> = match part.get("units") {
                Some(Value::Array(u)) => u.iter().map(|u| str_of(u, "symbol").to_string()).collect(),
                _ => Vec::new(),
            };
            let remap = |c: &mut Value| {
                let unit = c.get("unit").and_then(Value::as_u64).unwrap_or(0) as usize;
                let Some(symbol) = units.get(unit) else { return };
                if let Some(keep) = merged.get(&(symbol.clone(), str_of(c, "pin").to_string())) {
                    c["pin"] = Value::from(keep.clone());
                }
            };
            if let Some(Value::Array(variants)) = part.get_mut("variants") {
                for v in variants {
                    if let Some(Value::Array(cs)) = v.get_mut("connections") {
                        cs.iter_mut().for_each(remap);
                    }
                }
            }
            if let Some(Value::Array(pins)) = part.get_mut("sim").and_then(|s| s.get_mut("pins")) {
                pins.iter_mut().for_each(remap);
            }
        }
    }

    let hashes: Vec<Option<String>> =
        parts(lib).iter().zip(&unchanged).map(|(p, &same)| if same { content_hash(lib, p) } else { None }).collect();
    if let Some(Value::Array(parts)) = lib.get_mut("parts") {
        for (part, hash) in parts.iter_mut().zip(hashes) {
            if let (Some(h), Some(source)) = (hash, part.get_mut("source")) {
                source["content_hash"] = Value::from(h);
            }
        }
    }
    Ok(())
}

fn parts(lib: &Map<String, Value>) -> Vec<Value> {
    match lib.get("parts") {
        Some(Value::Array(p)) => p.clone(),
        _ => Vec::new(),
    }
}

fn str_of<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or("")
}

fn id_of(v: &Value) -> &str {
    str_of(v, "id")
}

fn stored_hash(part: &Value) -> Option<&str> {
    part.get("source")?.get("content_hash")?.as_str()
}

/// [`crate::Library::content_hash`] on the file's JSON: the files keep the fields in the
/// order the types serialize them, so this hashes the same text.
fn content_hash(lib: &Map<String, Value>, part: &Value) -> Option<String> {
    let find = |list: &str, id: &str| match lib.get(list) {
        Some(Value::Array(items)) => items.iter().find(|i| id_of(i) == id).cloned(),
        _ => None,
    };
    let mut p = part.as_object()?.clone();
    p.remove("source");
    let mut symbols: Vec<Value> = Vec::new();
    for u in part.get("units")?.as_array()? {
        let id = str_of(u, "symbol");
        if !symbols.iter().any(|s| id_of(s) == id) {
            symbols.push(find("symbols", id)?);
        }
    }
    let mut footprints: Vec<Value> = Vec::new();
    for v in part.get("variants")?.as_array()? {
        let Some(id) = v.get("footprint").and_then(Value::as_str) else { continue };
        if !footprints.iter().any(|f| id_of(f) == id) {
            footprints.push(find("footprints", id)?);
        }
    }
    let tuple = Value::Array(vec![Value::Object(p), Value::Array(symbols), Value::Array(footprints)]);
    crate::Fnv1a::of_json(&tuple).ok()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::Library;

    #[test]
    fn pins_get_unique_names_and_stacked_pins_merge() {
        let pin = |id: &str, name: &str, number: &str, x: i64| {
            json!({ "id": id, "name": name, "number": number, "pos": [x, 0], "direction": 0, "length": 2540000,
                    "kind": "passive", "show_name": false, "show_number": true })
        };
        let id = |n: u32| format!("00000000-0000-4000-8000-{n:012}");
        let mut v = json!({
            "id": id(99), "name": "L",
            "symbols": [{ "id": id(1), "name": "S", "pins": [
                pin(&id(11), "~", "1", 0),
                pin(&id(12), "", "2", 1),
                pin(&id(13), "GND", "5", 2),
                pin(&id(14), "GND", "6", 2),
                pin(&id(15), "GND", "10", 3),
                pin(&id(16), "1", "", 4),
            ] }],
            "footprints": [],
            "parts": [{ "id": id(2), "name": "P", "prefix": "U", "default_value": "", "units": [{ "name": "", "symbol": id(1) }],
                "variants": [{ "id": id(3), "name": "V", "connections": [{ "pad": id(21), "unit": 0, "pin": id(14) }] }] }]
        });
        pins_without_numbers(&mut v).unwrap();
        let lib: Library = serde_json::from_value(v).unwrap();
        let s = lib.symbols.iter().next().unwrap();
        let names: Vec<&str> = s.pins.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["1", "2", "GND", "GND_10", "1_2"]);
        assert!(s.pins.iter().all(|p| p.show_pad && !p.show_name));
        let c = &lib.parts.iter().next().unwrap().variants[0].connections[0];
        assert_eq!(c.pin.to_string(), id(13), "the stacked pin's pad moves to the first");
    }
}
