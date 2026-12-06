//! Import of LCSC parts from EasyEDA Pro: its web API (search, devices by LCSC number,
//! symbol and footprint documents) and the conversion of its symbols and footprints into
//! parts.
//!
//! The API is EasyEDA's own and undocumented (`pro.easyeda.com/api`); it needs no login.

#[cfg(not(target_arch = "wasm32"))]
pub mod api;
#[cfg(not(target_arch = "wasm32"))]
pub mod cache;
pub mod doc;
pub mod footprint;
pub mod part;
#[doc(hidden)]
pub mod samples;
pub mod symbol;

pub use part::{Fetched, Imported, import};
