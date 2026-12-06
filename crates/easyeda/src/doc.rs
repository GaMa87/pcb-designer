//! EasyEDA Pro documents (`.esym` symbols, `.efoo` footprints): one JSON array per line,
//! its first element the record kind (`["PIN", "e6", …]`).

use serde_json::Value;

/// A document's records, in order.
pub struct Doc {
    pub records: Vec<Vec<Value>>,
}

impl Doc {
    /// Parses a document; lines that aren't JSON arrays are skipped.
    pub fn parse(text: &str) -> Result<Doc, String> {
        let mut records = Vec::new();
        for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
            match serde_json::from_str::<Value>(line) {
                Ok(Value::Array(a)) if a.first().is_some_and(Value::is_string) => records.push(a),
                Ok(_) => {}
                Err(e) => return Err(format!("not an EasyEDA document: {e}")),
            }
        }
        match records.first().and_then(|r| r.get(1)).and_then(Value::as_str) {
            Some(_) if kind(&records[0]) == "DOCTYPE" => Ok(Doc { records }),
            _ => Err("not an EasyEDA document (no DOCTYPE)".into()),
        }
    }

    /// The document type: `SYMBOL`, `FOOTPRINT`.
    pub fn doctype(&self) -> &str {
        self.records[0].get(1).and_then(Value::as_str).unwrap_or("")
    }

    /// The licence or copyright notice in the `HEAD` record, if any.
    pub fn license(&self) -> Option<&str> {
        self.records
            .iter()
            .find(|r| kind(r) == "HEAD")
            .and_then(|r| r.get(1))
            .and_then(|h| h["license"].as_str())
            .filter(|s| !s.is_empty())
    }

    /// The title in the `HEAD` record (footprints have one).
    pub fn title(&self) -> Option<&str> {
        self.records
            .iter()
            .find(|r| kind(r) == "HEAD")
            .and_then(|r| r.get(1))
            .and_then(|h| h["title"].as_str())
            .filter(|s| !s.is_empty())
    }
}

/// A record's kind.
pub fn kind(r: &[Value]) -> &str {
    r.first().and_then(Value::as_str).unwrap_or("")
}

/// Field `i` as a number (numbers, and numeric strings).
pub fn num(r: &[Value], i: usize) -> Option<f64> {
    match r.get(i)? {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

/// Field `i` as a string (numbers as text).
pub fn text(r: &[Value], i: usize) -> Option<String> {
    match r.get(i)? {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

/// Field `i` is true (`true`, or a non-zero number).
pub fn flag(r: &[Value], i: usize) -> bool {
    match r.get(i) {
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().is_some_and(|v| v != 0.0),
        _ => false,
    }
}

/// The numbers of a flat coordinate list (`[x0, y0, x1, y1, …]`).
pub fn numbers(v: &Value) -> Vec<f64> {
    v.as_array().map(|a| a.iter().filter_map(Value::as_f64).collect()).unwrap_or_default()
}
