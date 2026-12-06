//! EasyEDA Pro's web API: search, devices (a part: attributes plus its symbol and
//! footprint), and components (the symbol and footprint documents).
//!
//! A component's document is either inline (`dataStr`) or a link (`dataStrId`) to a
//! gzipped document encrypted with AES-256-GCM, the key and nonce given in hex beside it.

use std::io::Read;
use std::time::Duration;

use serde_json::Value;

const BASE: &str = "https://pro.easyeda.com";
/// Results per search page, in the app and for agents.
pub const PAGE_SIZE: u32 = 50;
/// Responses are far smaller; this only guards against a misbehaving server.
const MAX_BYTES: u64 = 50_000_000;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("EasyEDA request failed: {0}")]
    Http(String),
    #[error("unexpected answer from EasyEDA: {0}")]
    Format(String),
    #[error("no LCSC part {0}")]
    NotFound(String),
}

impl From<ureq::Error> for Error {
    fn from(e: ureq::Error) -> Self {
        Error::Http(e.to_string())
    }
}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Http(e.to_string())
    }
}

/// A connection to the API.
pub struct Client {
    agent: ureq::Agent,
    base: String,
}

impl Default for Client {
    fn default() -> Self {
        Client::new(BASE)
    }
}

impl Client {
    /// A client of the API at `base` (tests point it at a local server).
    pub fn new(base: &str) -> Self {
        let agent = ureq::Agent::config_builder()
            .timeout_connect(Some(Duration::from_secs(20)))
            .timeout_recv_body(Some(Duration::from_secs(60)))
            .user_agent("pcb-designer")
            .build()
            .into();
        Client { agent, base: base.trim_end_matches('/').into() }
    }

    fn read(response: ureq::http::Response<ureq::Body>) -> Result<Vec<u8>, Error> {
        let mut bytes = Vec::new();
        response.into_body().into_with_config().limit(MAX_BYTES).reader().read_to_end(&mut bytes)?;
        Ok(bytes)
    }

    /// The `result` of a JSON answer (`success` must be true).
    fn result(bytes: &[u8]) -> Result<Value, Error> {
        let mut v: Value = serde_json::from_slice(bytes).map_err(|e| Error::Format(e.to_string()))?;
        if v["success"] != Value::Bool(true) {
            let message = v["message"].as_str().unwrap_or("no success").to_string();
            return Err(Error::Format(message));
        }
        Ok(v["result"].take())
    }

    fn get_json(&self, path: &str) -> Result<Value, Error> {
        let response = self.agent.get(format!("{}{path}", self.base)).call()?;
        Self::result(&Self::read(response)?)
    }

    fn post_form(&self, path: &str, form: &[(&str, &str)]) -> Result<Value, Error> {
        let response = self.agent.post(format!("{}{path}", self.base)).send_form(form.iter().copied())?;
        Self::result(&Self::read(response)?)
    }

    /// One page (from 1) of LCSC parts matching `words`, `page_size` at most: the raw
    /// `result` (`lists.lcsc`, `count`, `totalPage`).
    pub fn search_raw(&self, words: &str, page: u32, page_size: u32) -> Result<Value, Error> {
        let (page, size) = (page.to_string(), page_size.to_string());
        self.post_form(
            "/api/v2/devices/search",
            &[
                ("wd", words),
                ("page", &page),
                ("pageSize", &size),
                ("returnListStyle", "classifyarr"),
                ("uid", "lcsc"),
                ("path", "lcsc"),
            ],
        )
    }

    /// The device uuid of LCSC part `code` ("C25804").
    pub fn device_uuid(&self, code: &str) -> Result<String, Error> {
        let result = self.post_form("/api/v2/devices/searchByCodes", &[("codes[]", code)])?;
        result
            .as_array()
            .and_then(|r| r.iter().find(|d| d["product_code"].as_str() == Some(code)).or(r.first()))
            .and_then(|d| d["uuid"].as_str())
            .map(str::to_string)
            .ok_or_else(|| Error::NotFound(code.into()))
    }

    /// A device: attributes (`Symbol`, `Footprint`, `Manufacturer Part`, …) and more.
    pub fn device(&self, uuid: &str) -> Result<Value, Error> {
        self.get_json(&format!("/api/devices/{uuid}"))
    }

    /// A component (symbol, footprint, 3D model), its document in `dataStr` or `dataStrId`.
    pub fn component(&self, uuid: &str) -> Result<Value, Error> {
        self.get_json(&format!("/api/v2/components/{uuid}"))
    }

    /// The document of `component`: inline, or downloaded and decrypted.
    pub fn document(&self, component: &Value) -> Result<String, Error> {
        if let Some(s) = component["dataStr"].as_str() {
            return Ok(s.to_string());
        }
        let url = component["dataStrId"].as_str().ok_or_else(|| Error::Format("component without data".into()))?;
        let (key, iv) = (component["key"].as_str().unwrap_or(""), component["iv"].as_str().unwrap_or(""));
        let bytes = Self::read(self.agent.get(url).call()?)?;
        decrypt(&bytes, key, iv)
    }
}

/// One search result: an LCSC part.
#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    /// LCSC number ("C25804").
    pub code: String,
    /// EasyEDA's title (usually the manufacturer part number).
    pub title: String,
    pub manufacturer: String,
    /// LCSC's package name ("0603", "SOIC-8").
    pub package: String,
    /// The footprint's name.
    pub footprint: String,
    /// JLCPCB's assembly class ("Basic Part", "Extended Part"); empty when unknown.
    pub class: String,
    pub description: String,
}

impl Hit {
    fn of(d: &Value) -> Option<Hit> {
        let attr = |k: &str| d["attributes"][k].as_str().unwrap_or("").trim().to_string();
        let code = d["product_code"]
            .as_str()
            .map(str::to_string)
            .filter(|c| !c.is_empty())
            .or_else(|| Some(attr("Supplier Part")).filter(|c| !c.is_empty()))?;
        Some(Hit {
            code,
            title: d["display_title"].as_str().unwrap_or("").to_string(),
            manufacturer: crate::part::manufacturer(&attr("Manufacturer")),
            package: Some(attr("Supplier Footprint")).filter(|p| p != "-").unwrap_or_default(),
            footprint: d["footprint"]["display_title"].as_str().unwrap_or("").to_string(),
            class: attr("JLCPCB Part Class"),
            description: d["description"].as_str().unwrap_or("").trim().to_string(),
        })
    }
}

/// A page of search results.
#[derive(Clone, Debug, Default)]
pub struct Page {
    pub hits: Vec<Hit>,
    /// Matches in all pages.
    pub total: usize,
    pub pages: usize,
}

/// `C` and digits: an LCSC number.
pub fn is_code(s: &str) -> bool {
    let s = s.trim();
    s.len() > 1 && s.starts_with(['C', 'c']) && s[1..].bytes().all(|b| b.is_ascii_digit())
}

impl Client {
    /// Page `page` (from 1) of the LCSC parts matching `words`. An LCSC number finds
    /// that part (or, unknown, what the words find).
    pub fn search(&self, words: &str, page: u32, page_size: u32) -> Result<Page, Error> {
        if page <= 1 && is_code(words) {
            let code = words.trim().to_uppercase();
            match self.device_uuid(&code).and_then(|uuid| self.device(&uuid)) {
                Ok(d) => return Ok(Page { hits: Hit::of(&d).into_iter().collect(), total: 1, pages: 1 }),
                Err(Error::NotFound(_)) => {}
                Err(e) => return Err(e),
            }
        }
        let r = self.search_raw(words, page, page_size)?;
        let hits: Vec<Hit> =
            r["lists"]["lcsc"].as_array().map(|a| a.iter().filter_map(Hit::of).collect()).unwrap_or_default();
        // `count` and `totalPage` cover all sources (users' parts too); `facets` has LCSC's.
        let total = r["facets"]["lcsc"].as_u64().unwrap_or(hits.len() as u64) as usize;
        let pages = total.div_ceil(page_size.max(1) as usize).max(1);
        Ok(Page { hits, total, pages })
    }

    /// LCSC part `code`: its device, symbol and footprint.
    pub fn fetch(&self, code: &str) -> Result<crate::Fetched, Error> {
        let code = code.trim().to_uppercase();
        let device = self.device(&self.device_uuid(&code)?)?;
        let doc = |key: &str| -> Result<Option<String>, Error> {
            match device["attributes"][key].as_str().filter(|s| !s.is_empty()) {
                Some(id) => self.document(&self.component(id)?).map(Some),
                None => Ok(None),
            }
        };
        let (symbol, footprint) = (doc("Symbol")?, doc("Footprint")?);
        Ok(crate::Fetched { code, device, symbol, footprint })
    }
}

fn hex(s: &str) -> Result<Vec<u8>, Error> {
    if !s.len().is_multiple_of(2) {
        return Err(Error::Format("odd hex length".into()));
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).map_err(|e| Error::Format(e.to_string())))
        .collect()
}

/// An encrypted document: AES-256-GCM (`key`, nonce `iv`, both hex; the tag is the last
/// 16 bytes) of gzipped UTF-8.
pub fn decrypt(bytes: &[u8], key: &str, iv: &str) -> Result<String, Error> {
    use aes_gcm::aead::{Aead, KeyInit};
    let (key, iv) = (hex(key)?, hex(iv)?);
    let cipher = aes_gcm::Aes256Gcm::new_from_slice(&key).map_err(|_| Error::Format("bad key length".into()))?;
    let nonce = aes_gcm::Nonce::try_from(&iv[..]).map_err(|_| Error::Format("bad nonce length".into()))?;
    let gz = cipher.decrypt(&nonce, bytes).map_err(|_| Error::Format("can't decrypt the document".into()))?;
    let mut text = String::new();
    flate2::read::GzDecoder::new(&gz[..]).read_to_string(&mut text)?;
    Ok(text)
}
