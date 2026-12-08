//! Decode only V1 graph rows, independently of best-effort selector replay.
//! These source wire shapes deliberately preserve V1's defaults and open object
//! fields. They are not native schemas or proof of whole-ProjectFile admission.
use serde::{Deserialize, Deserializer};
use std::collections::BTreeMap;
use synth_core::ModuleType;

#[derive(Deserialize)]
struct Position {
    #[serde(rename = "x")]
    _x: f32,
    #[serde(rename = "y")]
    _y: f32,
}
#[derive(Deserialize)]
struct Module {
    #[serde(rename = "id")]
    _id: String,
    #[serde(rename = "type")]
    _kind: ModuleType,
    #[serde(rename = "position")]
    _position: Position,
    #[serde(default, rename = "description")]
    _description: String,
    #[serde(default, rename = "parameters")]
    _parameters: BTreeMap<String, Parameter>,
    #[serde(default, rename = "scripts")]
    _scripts: BTreeMap<String, String>,
}
// Keep V1 ParamValue's untagged ordering and typed deserialization, including
// serde_json feature-union effects. Payloads are discarded after validation.
#[derive(Deserialize)]
#[serde(untagged)]
enum Parameter {
    Bool(#[serde(deserialize_with = "boolean")] ()),
    Int(#[serde(deserialize_with = "integer")] ()),
    Float(#[serde(deserialize_with = "float")] ()),
    Choice(#[serde(deserialize_with = "text")] ()),
    SampleId {
        #[serde(rename = "sample_id")]
        _sample_id: u64,
    },
}
fn boolean<'de, D: Deserializer<'de>>(decoder: D) -> Result<(), D::Error> {
    bool::deserialize(decoder).map(drop)
}
fn integer<'de, D: Deserializer<'de>>(decoder: D) -> Result<(), D::Error> {
    i32::deserialize(decoder).map(drop)
}
fn float<'de, D: Deserializer<'de>>(decoder: D) -> Result<(), D::Error> {
    f32::deserialize(decoder).map(drop)
}
fn text<'de, D: Deserializer<'de>>(decoder: D) -> Result<(), D::Error> {
    String::deserialize(decoder).map(drop)
}
#[derive(Deserialize)]
struct Connection {
    #[serde(rename = "from")]
    _from: (String, String),
    #[serde(rename = "to")]
    _to: (String, String),
}
pub(super) fn module(row: &str) -> bool {
    serde_json::from_str::<Module>(row).is_ok()
}
pub(super) fn connection(row: &str) -> bool {
    serde_json::from_str::<Connection>(row).is_ok()
}
