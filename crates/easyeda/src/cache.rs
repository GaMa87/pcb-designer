//! A folder of fetched parts, so previews and imports don't fetch twice (and work
//! offline later): `<dir>/C25804/{device.json, symbol.esym, footprint.efoo}` (the layout
//! of the `fetch` example).

use std::fs;
use std::path::{Path, PathBuf};

use crate::Fetched;

pub struct Cache {
    dir: PathBuf,
}

impl Cache {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Cache { dir: dir.into() }
    }

    fn folder(&self, code: &str) -> Option<PathBuf> {
        // Only LCSC numbers name folders.
        crate::api::is_code(code).then(|| self.dir.join(code.trim().to_uppercase()))
    }

    /// The cached part `code`.
    pub fn get(&self, code: &str) -> Option<Fetched> {
        let dir = self.folder(code)?;
        let read = |n: &str| fs::read_to_string(dir.join(n)).ok();
        let device = serde_json::from_str(&read("device.json")?).ok()?;
        Some(Fetched {
            code: code.trim().to_uppercase(),
            device,
            symbol: read("symbol.esym"),
            footprint: read("footprint.efoo"),
        })
    }

    /// Keeps `f` (written to a temporary folder, then moved into place).
    pub fn put(&self, f: &Fetched) -> std::io::Result<()> {
        let Some(dir) = self.folder(&f.code) else { return Ok(()) };
        let tmp = self.dir.join(format!(".{}.tmp", f.code));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp)?;
        fs::write(tmp.join("device.json"), serde_json::to_string(&f.device)?)?;
        for (name, doc) in [("symbol.esym", &f.symbol), ("footprint.efoo", &f.footprint)] {
            if let Some(d) = doc {
                fs::write(tmp.join(name), d)?;
            }
        }
        let _ = fs::remove_dir_all(&dir);
        fs::rename(&tmp, &dir)
    }

    /// Part `code` from the cache, else fetched with `client` and kept.
    pub fn fetch(&self, client: &crate::api::Client, code: &str) -> Result<Fetched, crate::api::Error> {
        if let Some(f) = self.get(code) {
            return Ok(f);
        }
        let f = client.fetch(code)?;
        if let Err(e) = self.put(&f) {
            log::warn!("can't cache {}: {e}", f.code);
        }
        Ok(f)
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }
}
