//! Shared raw-property helpers for the 2.2 visual trigger modules.
//! Each mirrors the tiny `rv`/`num`/`int`/`flag` helpers at the top of the JS files.
use crate::level::LevelObject;
use crate::triggers::raw;

pub fn rv<'a>(o: &'a LevelObject, k: i64) -> Option<&'a str> { raw(o, &k.to_string()).map(|s| s.as_str()) }

pub fn num(o: &LevelObject, k: i64, fb: f64) -> f64 {
    match rv(o, k) {
        Some(s) => crate::js::parse_float(s).filter(|v| v.is_finite()).unwrap_or(fb),
        None => fb,
    }
}

pub fn int(o: &LevelObject, k: i64, fb: i64) -> i64 {
    match rv(o, k) {
        Some(s) => crate::js::parse_int(s).unwrap_or(fb),
        None => fb,
    }
}

pub fn flag(o: &LevelObject, k: i64) -> bool { rv(o, k).unwrap_or("0") == "1" }

pub fn groups_of(o: &LevelObject) -> Vec<i64> {
    o.groups.split('.').filter_map(crate::js::parse_int).filter(|g| *g > 0).collect()
}

pub fn dot_ints(s: &str) -> Vec<i64> {
    s.split('.').filter_map(crate::js::parse_int).collect()
}
