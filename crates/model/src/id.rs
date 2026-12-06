//! Stable object identifiers.

use std::fmt;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(transparent)]
pub struct Id(Uuid);

impl Id {
    /// A new random id.
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        Id(Uuid::new_v4())
    }

    /// Deterministic id (tests, built-in library content).
    pub const fn from_u128(v: u128) -> Self {
        Id(Uuid::from_u128(v))
    }

    /// Deterministic id from a path of names, so that importing the same object again
    /// (from KiCad, from LCSC) produces the same ids and updates it in place.
    pub fn derived(parts: &[&str]) -> Self {
        // Two independent 64-bit FNV-1a hashes.
        let mut a: u64 = 0xcbf2_9ce4_8422_2325;
        let mut b: u64 = 0x8422_2325_cbf2_9ce4;
        for p in parts {
            for byte in p.bytes().chain([0xff]) {
                a = (a ^ byte as u64).wrapping_mul(0x0000_0100_0000_01b3);
                b = (b ^ byte as u64).wrapping_mul(0x0000_0100_0000_01b3).rotate_left(5);
            }
        }
        // Shape it like a UUID v8 (custom) so tools that inspect ids don't choke.
        let mut v = ((a as u128) << 64) | b as u128;
        v = (v & !(0xf << 76)) | (0x8 << 76);
        v = (v & !(0x3 << 62)) | (0x2 << 62);
        Id::from_u128(v)
    }

    pub fn as_uuid(&self) -> Uuid {
        self.0
    }
}

impl fmt::Debug for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Short form keeps debug output readable.
        write!(f, "#{}", &self.0.simple().to_string()[..8])
    }
}

impl fmt::Display for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl std::str::FromStr for Id {
    type Err = uuid::Error;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(Id(Uuid::parse_str(s)?))
    }
}
