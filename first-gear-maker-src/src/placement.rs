//! Where a gear goes: a position and an axis picked in the viewport, or the origin and an
//! origin axis when nothing is picked (doc/06-point-and-axis-picking.md).
//!
//! A pick arrives as SolidCraft's selection reference. Read-only commands turn it into world
//! coordinates:
//!
//! | pick | position | direction |
//! |---|---|---|
//! | circular edge, cylinder face, sketch circle | its centre | its axis |
//! | flat face | where it was clicked | its normal |
//! | straight edge | its midpoint | along it |
//! | sketch line | its midpoint | along it |
//! | sketch point, vertex, construction point | the point | none |
//! | origin or construction axis | its origin | along it |
//! | origin or construction plane | its origin | its normal |
//!
//! A dialog can pick only the first five rows' edges, faces and sketch geometry (SolidCraft 0.50);
//! the others reach here from scripts and agents. Scripts and agents can also give `position` as
//! a bare world coordinate `[x, y, z]` in mm (no host call, no direction; `position_from: "point"`),
//! and `axis` as a world direction `[dx, dy, dz]` of any non-zero length (normalised, no host call;
//! `axis_from: "vector"`). Both are refused in the plugin's words when malformed.

use crate::gears::{Fail, Host};
use crate::sketch::{Frame, V3};
use serde_json::{json, Value};

fn invalid(field: &str, reason: impl Into<String>) -> Fail {
    Fail::Invalid { field: field.into(), reason: reason.into() }
}

pub(crate) fn v3(v: &Value) -> Option<V3> {
    let a = v.as_array()?;
    Some([a.first()?.as_f64()?, a.get(1)?.as_f64()?, a.get(2)?.as_f64()?])
}

fn unit(v: V3) -> Option<V3> {
    let n = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    (n > 1e-9).then(|| [v[0] / n, v[1] / n, v[2] / n])
}

fn between(a: V3, b: V3) -> Option<V3> {
    unit([b[0] - a[0], b[1] - a[1], b[2] - a[2]])
}

/// What one pick gives: a point, a direction, or both.
#[derive(Default)]
struct Resolved {
    point: Option<V3>,
    axis: Option<V3>,
    what: String,
}

fn find<'a>(list: &'a Value, key: &str, value: &Value) -> Option<&'a Value> {
    list.as_array()?.iter().find(|item| item[key] == *value)
}

/// Turns one selection reference into world coordinates.
fn resolve<H: Host>(host: &mut H, pick: &Value) -> Result<Resolved, Fail> {
    let kind = pick["type"].as_str().unwrap_or("");
    let mut out = Resolved { what: kind.to_owned(), ..Default::default() };
    // The origin point is the one construction point `inspect.measure` does not take.
    if kind == "construction_point" && pick["name"] == "O" {
        out.point = Some([0.0; 3]);
        return Ok(out);
    }
    let measured = host.run("inspect.measure", &json!({"items": [pick]}))?;
    let item = &measured["items"][0];
    // A circle, an arc or a cylinder: its centre and its axis.
    if let (Some(centre), Some(axis)) = (v3(&item["center"]), v3(&item["axis"])) {
        out.point = Some(centre);
        out.axis = unit(axis);
        return Ok(out);
    }
    match kind {
        "axis" => {
            out.point = v3(&item["origin"]);
            out.axis = v3(&item["direction"]).and_then(unit);
        }
        "plane" => {
            out.point = v3(&item["point"]);
            out.axis = v3(&item["normal"]).and_then(unit);
        }
        "sketch_point" | "external_sketch_point" | "construction_point" | "vertex" => {
            out.point = v3(&item["position"]);
        }
        "edge" => {
            // A straight edge. The pick's own `point` is the edge's midpoint too, not the click.
            let edges = host.run("model.edges", &json!({"body": pick["body"]}))?;
            if let Some(e) = find(&edges["edges"], "index", &pick["index"]) {
                if let (Some(start), Some(end)) = (v3(&e["start"]), v3(&e["end"])) {
                    out.axis = between(start, end);
                }
                out.point = v3(&e["mid"]);
            }
            out.point = out.point.or_else(|| v3(&pick["point"]));
        }
        "face" => {
            // A flat face: its normal, and where it was clicked.
            let faces = host.run("model.faces", &json!({"body": pick["body"]}))?;
            let face = find(&faces["faces"], "index", &pick["index"]);
            out.axis = face.and_then(|f| v3(&f["plane_normal"])).and_then(unit);
            out.point = v3(&pick["point"]).or_else(|| face.and_then(|f| v3(&f["point"])));
        }
        "sketch_curve" | "external_sketch_curve" => {
            // A sketch line: the world positions of its two ends.
            let sketch = host.run("sketch.inspect", &json!({"sketch": pick["sketch"]}))?;
            let world = |id: &Value| find(&sketch["points"], "id", id).and_then(|p| v3(&p["world"]));
            if let Some(curve) = find(&sketch["curves"], "id", &pick["id"]) {
                if let (Some(start), Some(end)) = (world(&curve["start"]), world(&curve["end"])) {
                    out.axis = between(start, end);
                    out.point = Some([(start[0] + end[0]) / 2.0, (start[1] + end[1]) / 2.0, (start[2] + end[2]) / 2.0]);
                }
            }
        }
        _ => {}
    }
    Ok(out)
}

/// The one pick of a selection field, if any.
fn pick<'a>(params: &'a Value, key: &str) -> Result<Option<&'a Value>, Fail> {
    match params.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Array(items)) if items.len() <= 1 => Ok(items.first()),
        Some(Value::Array(_)) => Err(invalid(key, "pick one item only")),
        Some(_) => Err(invalid(key, "must be a list of picks")),
    }
}

/// Exactly three finite numbers, for `field`; `what` names them in the messages ("a coordinate
/// must be three numbers [x, y, z] in mm").
fn three(xyz: &[Value], field: &str, what: &str, form: &str) -> Result<V3, Fail> {
    if xyz.len() != 3 || xyz.iter().any(|v| !v.is_number()) {
        return Err(invalid(field, format!("{what} must be three numbers {form} (got {})", Value::Array(xyz.to_vec()))));
    }
    let p = [xyz[0].as_f64().unwrap(), xyz[1].as_f64().unwrap(), xyz[2].as_f64().unwrap()];
    if p.iter().any(|x| !x.is_finite()) {
        return Err(invalid(field, format!("{what} must be finite numbers")));
    }
    Ok(p)
}

/// A position given as a world coordinate in mm.
fn coordinate(xyz: &[Value]) -> Result<V3, Fail> {
    three(xyz, "position", "a coordinate", "[x, y, z] in mm")
}

/// An axis given as a world direction: any length but zero, normalised.
fn direction(xyz: &[Value]) -> Result<V3, Fail> {
    let d = three(xyz, "axis", "a direction", "[dx, dy, dz]")?;
    unit(d).ok_or_else(|| invalid("axis", format!("the direction {} has no length", Value::Array(xyz.to_vec()))))
}
/// What the axis field holds: a world direction, or a pick to resolve.
enum AxisItem<'a> {
    Direction(V3),
    Pick(&'a Value),
}

/// Where the gear goes and what decided it.
#[derive(Clone)]
pub struct Placement {
    pub frame: Frame,
    pub position_from: String,
    pub axis_from: String,
}

/// Reads `position`, `axis`, `axis_default` and `flip_axis`.
pub fn read<H: Host>(host: &mut H, params: &Value) -> Result<Placement, Fail> {
    let fixed = match params.get("axis_default") {
        None | Some(Value::Null) => None,
        Some(v) => match v.as_str() {
            Some("auto") => None,
            Some("x") => Some([1.0, 0.0, 0.0]),
            Some("y") => Some([0.0, 1.0, 0.0]),
            Some("z") => Some([0.0, 0.0, 1.0]),
            _ => return Err(invalid("axis_default", "must be one of auto / x / y / z")),
        },
    };
    let flip = match params.get("flip_axis") {
        None | Some(Value::Null) => false,
        Some(v) => v.as_bool().ok_or_else(|| invalid("flip_axis", "must be true or false"))?,
    };
    // The axis item first, so a bad direction is refused before any host call. A direction
    // [dx, dy, dz] needs no lookup; a pick is resolved below.
    let axis_pick = match pick(params, "axis")? {
        Some(Value::Array(d)) => Some(AxisItem::Direction(direction(d)?)),
        Some(p @ Value::Object(_)) => Some(AxisItem::Pick(p)),
        Some(_) => return Err(invalid("axis", "must be a pick or a direction [dx, dy, dz]")),
        None => None,
    };
    // No position picked: the origin. A coordinate [x, y, z] is a world point, with no direction
    // of its own (so "auto" falls back to Z, as for a sketch point).
    let at = match pick(params, "position")? {
        Some(Value::Array(xyz)) => Resolved { point: Some(coordinate(xyz)?), axis: None, what: "point".into() },
        Some(p @ Value::Object(_)) => resolve(host, p)?,
        Some(_) => return Err(invalid("position", "must be a pick or a coordinate [x, y, z]")),
        None => Resolved { point: Some([0.0; 3]), axis: None, what: "origin".into() },
    };
    let origin = at.point.ok_or_else(|| invalid("position", format!("this pick ({}) does not give a position", at.what)))?;
    // The axis: a picked shape, else the chosen origin axis, else what the position pick implies,
    // else Z.
    let (mut axis, axis_from) = match (axis_pick, fixed) {
        (Some(AxisItem::Direction(dir)), _) => (dir, "vector".to_owned()),
        (Some(AxisItem::Pick(p)), _) => {
            let a = resolve(host, p)?;
            (a.axis.ok_or_else(|| invalid("axis", format!("this pick ({}) does not give a direction", a.what)))?, a.what)
        }
        (None, Some(dir)) => (dir, "axis_default".to_owned()),
        (None, None) => match at.axis {
            Some(dir) => (dir, format!("position ({})", at.what)),
            None => ([0.0, 0.0, 1.0], "z".to_owned()),
        },
    };
    if flip {
        axis = axis.map(|x| -x);
    }
    Ok(Placement { frame: Frame::along(origin, axis), position_from: at.what, axis_from })
}
