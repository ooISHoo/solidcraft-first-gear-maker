//! Experiment for doc/06-point-and-axis-picking.md: can a plugin dialog take a point and an axis
//! picked in the viewport, and can the plugin turn those picks into world coordinates?
//!
//! - `place`: resolves the picks with read-only commands and puts a cylinder at the point, along
//!   the axis. With `echo` it returns the raw picks as an error instead, so the dialog shows
//!   exactly what the host handed over.
//! - `t-*`: one selection field each, to see which selection categories a dialog accepts. They
//!   only echo what they were given.

wit_bindgen::generate!({ path: "../../../first-gear-maker-src/wit", world: "command-plugin" });

use craft::plugin::commands;
use craft::plugin::types::{FieldFailure, PluginError};
use serde_json::{json, Value};

type V3 = [f64; 3];

struct Plugin;

fn invalid(field: &str, reason: impl ToString) -> PluginError {
    PluginError::InvalidInput(FieldFailure { field: field.into(), reason: reason.to_string() })
}

fn run(command: &str, args: Value) -> Result<Value, PluginError> {
    let reply = commands::run(command, &args.to_string())?;
    serde_json::from_str(&reply).map_err(|e| invalid(command, e))
}

fn v3(v: &Value) -> Option<V3> {
    let a = v.as_array()?;
    Some([a.first()?.as_f64()?, a.get(1)?.as_f64()?, a.get(2)?.as_f64()?])
}

fn unit(v: V3) -> Option<V3> {
    let n = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    (n > 1e-9).then(|| [v[0] / n, v[1] / n, v[2] / n])
}

/// What one pick gives: a point, a direction, or both.
#[derive(Default)]
struct Resolved {
    point: Option<V3>,
    axis: Option<V3>,
    what: String,
}

/// Turns one selection reference into world coordinates.
fn resolve(pick: &Value) -> Result<Resolved, PluginError> {
    let kind = pick["type"].as_str().unwrap_or("");
    let mut out = Resolved { what: kind.to_owned(), ..Default::default() };
    // The origin point is the one construction point `inspect.measure` does not take.
    if kind == "construction_point" && pick["name"] == "O" {
        out.point = Some([0.0; 3]);
        out.what = "origin".into();
        return Ok(out);
    }
    let measured = run("inspect.measure", json!({"items": [pick]}))?;
    let item = &measured["items"][0];
    // A circle, an arc or a cylinder: its centre and its axis.
    if let (Some(c), Some(a)) = (v3(&item["center"]), v3(&item["axis"])) {
        out.point = Some(c);
        out.axis = unit(a);
        out.what = format!("{kind} ({})", item["round"].as_str().unwrap_or("round"));
        return Ok(out);
    }
    match kind {
        // An origin axis or a construction axis.
        "axis" => {
            out.point = v3(&item["origin"]);
            out.axis = v3(&item["direction"]).and_then(unit);
        }
        // An origin plane or a construction plane.
        "plane" => {
            out.point = v3(&item["point"]);
            out.axis = v3(&item["normal"]).and_then(unit);
        }
        "sketch_point" | "external_sketch_point" | "construction_point" | "vertex" => {
            out.point = v3(&item["position"]);
        }
        "edge" => {
            // A straight edge: its direction from the topology. The pick's `point` is the edge's
            // midpoint, not where it was clicked.
            let edges = run("model.edges", json!({"body": pick["body"]}))?;
            let e = edges["edges"].as_array().and_then(|l| l.iter().find(|e| e["index"] == pick["index"]));
            if let Some(e) = e {
                if let (Some(s), Some(t)) = (v3(&e["start"]), v3(&e["end"])) {
                    out.axis = unit([t[0] - s[0], t[1] - s[1], t[2] - s[2]]);
                }
                out.point = v3(&e["mid"]).or_else(|| v3(&pick["point"]));
            }
            out.what = "edge (straight)".into();
        }
        "face" => {
            // A flat face: its normal, and where it was clicked.
            let faces = run("model.faces", json!({"body": pick["body"]}))?;
            let f = faces["faces"].as_array().and_then(|l| l.iter().find(|f| f["index"] == pick["index"]));
            if let Some(f) = f {
                out.axis = v3(&f["plane_normal"]).and_then(unit);
                out.point = v3(&pick["point"]).or_else(|| v3(&f["point"]));
            }
            out.what = "face (plane)".into();
        }
        "sketch_curve" | "external_sketch_curve" => {
            // A sketch line: the world positions of its two ends.
            let sketch = run("sketch.inspect", json!({"sketch": pick["sketch"]}))?;
            let world = |id: &Value| sketch["points"].as_array().and_then(|l| l.iter().find(|p| p["id"] == *id)).and_then(|p| v3(&p["world"]));
            let curve = sketch["curves"].as_array().and_then(|l| l.iter().find(|c| c["id"] == pick["id"]));
            if let Some(c) = curve {
                if let (Some(s), Some(t)) = (world(&c["start"]), world(&c["end"])) {
                    out.axis = unit([t[0] - s[0], t[1] - s[1], t[2] - s[2]]);
                    out.point = Some([(s[0] + t[0]) / 2.0, (s[1] + t[1]) / 2.0, (s[2] + t[2]) / 2.0]);
                }
            }
            out.what = "sketch line".into();
        }
        _ => {}
    }
    Ok(out)
}

fn first(params: &Value, key: &str) -> Option<Value> {
    params.get(key).and_then(|v| v.get(0)).cloned()
}

fn r3(v: V3) -> V3 {
    v.map(|x| (x * 1e4).round() / 1e4 + 0.0)
}

fn place(p: &Value) -> Result<String, PluginError> {
    if p["echo"].as_bool().unwrap_or(false) {
        return Err(PluginError::Unsupported(format!("received: {p}")));
    }
    // No position picked: the origin.
    let point_pick = first(p, "point");
    let at = match &point_pick {
        Some(pick) => resolve(pick)?,
        None => Resolved { point: Some([0.0; 3]), axis: None, what: "origin (nothing picked)".into() },
    };
    let point = at.point.ok_or_else(|| invalid("point", format!("this pick ({}) does not give a position", at.what)))?;
    // The axis: a picked shape, else the chosen origin axis, else what the position pick implies,
    // else Z.
    let fixed = match p["axis_default"].as_str().unwrap_or("auto") {
        "x" => Some([1.0, 0.0, 0.0]),
        "y" => Some([0.0, 1.0, 0.0]),
        "z" => Some([0.0, 0.0, 1.0]),
        _ => None,
    };
    let (mut axis, axis_from) = match (first(p, "axis"), fixed) {
        (Some(pick), _) => {
            let a = resolve(&pick)?;
            (a.axis.ok_or_else(|| invalid("axis", format!("this pick ({}) does not give a direction", a.what)))?, a.what)
        }
        (None, Some(dir)) => (dir, "origin axis (chosen)".to_owned()),
        (None, None) => match at.axis {
            Some(dir) => (dir, format!("{} (same pick as the position)", at.what)),
            None => ([0.0, 0.0, 1.0], "Z (default)".to_owned()),
        },
    };
    if p["flip"].as_bool().unwrap_or(false) {
        axis = axis.map(|x| -x);
    }
    let size = p["size"].as_f64().unwrap_or(20.0);
    let (point, axis) = (r3(point), r3(axis));
    let name = format!("Marker P({}, {}, {}) A({}, {}, {})", point[0], point[1], point[2], axis[0], axis[1], axis[2]);
    run("solid.cylinder", json!({"radius": size / 8.0, "height": size, "base": point, "axis": axis, "operation": "new", "name": name, "body_name": name}))?;
    Ok(json!({"point": point, "axis": axis, "point_from": at.what, "axis_from": axis_from, "picks": {"point": point_pick, "axis": first(p, "axis")}}).to_string())
}

impl exports::craft::plugin::entry::Guest for Plugin {
    fn execute(entry: String, params: String) -> Result<String, PluginError> {
        let p: Value = serde_json::from_str(&params).map_err(|e| invalid("params", e))?;
        if entry.starts_with("t-") {
            return Err(PluginError::Unsupported(format!("received: {p}")));
        }
        place(&p)
    }
}

export!(Plugin);
