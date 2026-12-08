use serde::de::{self, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;

/// Identifiant Discord. Sérialisé en chaîne pour ne pas perdre de précision côté JavaScript,
/// et accepté en entrée sous forme de chaîne ou de nombre.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct Sf(pub u64);

impl Sf {
    pub fn get(self) -> u64 {
        self.0
    }
    pub fn as_i64(self) -> i64 {
        self.0 as i64
    }
}

impl fmt::Display for Sf {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl From<u64> for Sf {
    fn from(v: u64) -> Self {
        Sf(v)
    }
}

impl From<i64> for Sf {
    fn from(v: i64) -> Self {
        Sf(v as u64)
    }
}

impl Serialize for Sf {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.0.to_string())
    }
}

struct SfVisitor;

impl<'de> Visitor<'de> for SfVisitor {
    type Value = Sf;
    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("un identifiant Discord (chaîne ou nombre)")
    }
    fn visit_u64<E: de::Error>(self, v: u64) -> Result<Sf, E> {
        Ok(Sf(v))
    }
    fn visit_i64<E: de::Error>(self, v: i64) -> Result<Sf, E> {
        if v < 0 {
            return Err(E::custom("identifiant négatif"));
        }
        Ok(Sf(v as u64))
    }
    fn visit_str<E: de::Error>(self, v: &str) -> Result<Sf, E> {
        let v = v.trim();
        if v.is_empty() || v.len() > 20 || !v.chars().all(|c| c.is_ascii_digit()) {
            return Err(E::custom("identifiant Discord invalide"));
        }
        v.parse::<u64>().map(Sf).map_err(|_| E::custom("identifiant Discord invalide"))
    }
}

impl<'de> Deserialize<'de> for Sf {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Sf, D::Error> {
        d.deserialize_any(SfVisitor)
    }
}

/// Sérialise un i64 (identifiant stocké en base) sous forme de chaîne.
pub fn ser_id<S: Serializer>(v: &i64, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_str(&(*v as u64).to_string())
}

/// Idem pour un identifiant optionnel.
pub fn ser_opt_id<S: Serializer>(v: &Option<i64>, s: S) -> Result<S::Ok, S::Error> {
    match v {
        Some(v) => s.serialize_str(&(*v as u64).to_string()),
        None => s.serialize_none(),
    }
}
