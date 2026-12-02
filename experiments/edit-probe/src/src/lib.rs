//! Experiment for doc/11-reedit-and-origin-recheck.md (SolidCraft 0.53.0).
//!
//! - `look`: returns `selection.get`, so a run shows what a plugin sees of the user's selection.
//!   It is an `edit` entry: a `read` entry is refused `selection.get` ("edit command").
//! - `make`: makes a cylinder and keeps its parameters in the design (`storage.patch`), by feature id.
//! - `edit`: reads the selected feature or body, finds its stored parameters and opens `make` filled
//!   with them (`forms.open`). Run from a script, it must refuse with `unsupported`.
//! - `here`: opens `make` with the selected origin point or construction point as x/y/z numbers.

wit_bindgen::generate!({ path: "../../../first-gear-maker-src/wit", world: "command-plugin" });

use craft::plugin::types::{FieldFailure, PluginError};
use craft::plugin::{commands, forms};
use serde_json::{json, Value};

struct Plugin;

fn invalid(field: &str, reason: impl ToString) -> PluginError {
    PluginError::InvalidInput(FieldFailure { field: field.into(), reason: reason.to_string() })
}

fn run(command: &str, args: Value) -> Result<Value, PluginError> {
    let reply = commands::run(command, &args.to_string())?;
    serde_json::from_str(&reply).map_err(|e| invalid(command, e))
}

fn make(p: &Value) -> Result<Value, PluginError> {
    let size = p["size"].as_f64().unwrap_or(10.0);
    let at = [p["x"].as_f64().unwrap_or(0.0), p["y"].as_f64().unwrap_or(0.0), p["z"].as_f64().unwrap_or(0.0)];
    let id = match p["op"].as_i64().filter(|id| *id > 0) {
        Some(id) => {
            run("timeline.edit", json!({"feature": id, "set": {"height": size.to_string()}}))?;
            id
        }
        None => {
            let made = run("solid.cylinder", json!({"diameter": 10, "height": size, "base": at}))?;
            made["feature"].as_i64().ok_or_else(|| invalid("feature", &made))?
        }
    };
    let mut kept = p.clone();
    kept["op"] = json!(id);
    run("storage.patch", json!({"patch": {"ops": {id.to_string(): kept}}}))?;
    Ok(json!({"feature": id, "stored": run("storage.get", json!({}))?["document"]}))
}

fn edit() -> Result<Value, PluginError> {
    let sel = run("selection.get", json!({}))?;
    let stored = run("storage.get", json!({}))?;
    let ops = &stored["document"]["ops"];
    let item = &sel["items"][0];
    // A feature pick has `id`; a body pick has `feature: {id, name}`.
    for id in [&item["id"], &item["feature"]["id"]] {
        if let Some(id) = id.as_i64() {
            let p = &ops[id.to_string()];
            if p.is_object() {
                forms::open("make", &p.to_string())?;
                return Ok(json!({"opened": p}));
            }
        }
    }
    Err(invalid("selection", format!("no stored operation for {sel}; stored: {ops}")))
}

fn here() -> Result<Value, PluginError> {
    let sel = run("selection.get", json!({}))?;
    let item = &sel["items"][0];
    let at = if item["name"] == "O" {
        [0.0; 3]
    } else {
        let m = run("inspect.measure", json!({"items": [item]}))?;
        let v = &m["items"][0]["position"];
        [v[0].as_f64(), v[1].as_f64(), v[2].as_f64()].map(|c| c.unwrap_or(f64::NAN))
    };
    if at.iter().any(|c| c.is_nan()) {
        return Err(invalid("selection", format!("not a point: {sel}")));
    }
    let p = json!({"size": 10, "x": at[0], "y": at[1], "z": at[2]});
    forms::open("make", &p.to_string())?;
    Ok(p)
}

impl exports::craft::plugin::entry::Guest for Plugin {
    fn execute(entry: String, params: String) -> Result<String, PluginError> {
        let p: Value = serde_json::from_str(&params).map_err(|e| invalid("params", e))?;
        Ok(match entry.as_str() {
            "look" => run("selection.get", json!({}))?,
            "make" => make(&p)?,
            "edit" => edit()?,
            "here" => here()?,
            _ => return Err(PluginError::Unsupported(entry)),
        }
        .to_string())
    }
}

export!(Plugin);
