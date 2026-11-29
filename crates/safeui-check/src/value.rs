//! The IR value tree produced by staging and read by `model::machine_from_value`, and the
//! `Unsupported` error for values that do not fit the machine schema.

use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Obj(u32, BTreeMap<String, Value>),
    Arr(Vec<Value>),
    Str(String),
    Num(f64),
    Bool(bool),
    /// `undefined` / `null`: an object property with this value is left out.
    Undef,
}

/// A construct that cannot be evaluated statically.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unsupported {
    pub offset: u32,
    pub what: String,
}

pub(crate) fn unsupported<T>(offset: u32, what: &str) -> Result<T, Unsupported> {
    Err(Unsupported {
        offset,
        what: what.to_string(),
    })
}
