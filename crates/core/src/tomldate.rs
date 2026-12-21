//! Serde helpers so dates in our TOML files are *native* TOML dates
//! (`due = 2027-02-14`, `created = 2026-10-01T09:12:00Z`) instead of strings.

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::str::FromStr;
use toml::value::Datetime;

fn parse_date(dt: &Datetime) -> Result<NaiveDate, String> {
    let d = dt.date.ok_or("missing date")?;
    NaiveDate::from_ymd_opt(d.year as i32, d.month as u32, d.day as u32).ok_or_else(|| "bad date".into())
}

#[derive(Deserialize)]
#[serde(untagged)]
enum DateOrString {
    Dt(Datetime),
    S(String),
}

pub mod date {
    use super::*;
    pub fn serialize<S: Serializer>(d: &NaiveDate, s: S) -> Result<S::Ok, S::Error> {
        Datetime::from_str(&d.format("%Y-%m-%d").to_string()).map_err(serde::ser::Error::custom)?.serialize(s)
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<NaiveDate, D::Error> {
        match DateOrString::deserialize(d)? {
            DateOrString::Dt(dt) => parse_date(&dt).map_err(serde::de::Error::custom),
            DateOrString::S(s) => NaiveDate::from_str(&s).map_err(serde::de::Error::custom),
        }
    }
}

pub mod opt_date {
    use super::*;
    pub fn serialize<S: Serializer>(d: &Option<NaiveDate>, s: S) -> Result<S::Ok, S::Error> {
        match d {
            Some(d) => super::date::serialize(d, s),
            None => s.serialize_none(),
        }
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<NaiveDate>, D::Error> {
        Option::<DateOrString>::deserialize(d)?
            .map(|v| match v {
                DateOrString::Dt(dt) => parse_date(&dt).map_err(serde::de::Error::custom),
                DateOrString::S(s) => NaiveDate::from_str(&s).map_err(serde::de::Error::custom),
            })
            .transpose()
    }
}

pub mod datetime {
    use super::*;
    pub fn serialize<S: Serializer>(d: &DateTime<Utc>, s: S) -> Result<S::Ok, S::Error> {
        Datetime::from_str(&d.format("%Y-%m-%dT%H:%M:%SZ").to_string()).map_err(serde::ser::Error::custom)?.serialize(s)
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<DateTime<Utc>, D::Error> {
        let s = match DateOrString::deserialize(d)? {
            DateOrString::Dt(dt) => dt.to_string(),
            DateOrString::S(s) => s,
        };
        DateTime::parse_from_rfc3339(&s).map(|d| d.with_timezone(&Utc)).map_err(serde::de::Error::custom)
    }
}

pub mod opt_datetime {
    use super::*;
    pub fn serialize<S: Serializer>(d: &Option<DateTime<Utc>>, s: S) -> Result<S::Ok, S::Error> {
        match d {
            Some(d) => super::datetime::serialize(d, s),
            None => s.serialize_none(),
        }
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<DateTime<Utc>>, D::Error> {
        #[derive(Deserialize)]
        struct W(#[serde(with = "super::datetime")] DateTime<Utc>);
        Ok(Option::<W>::deserialize(d)?.map(|w| w.0))
    }
}
