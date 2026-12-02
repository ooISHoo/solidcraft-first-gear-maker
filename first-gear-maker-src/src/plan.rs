//! A gear as a list of steps. `gears` works one out from the parameters, [`make`] runs it for a
//! new gear, and `edit` applies it to the features of a gear that is already there. So the
//! geometry and every command's parameters exist only once.
//!
//! A step's parameters name what earlier steps made with [`made`] and [`BODY`]; [`Step::args_for`]
//! puts in the ids and the body's name. Exactly one step (with the operation "new") makes the
//! body. The others change it, and the sketches are only used by the plan's own features.

use crate::gears::{Fail, Host};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

/// The command that adds a finished sketch.
pub const SKETCH: &str = "timeline.add";

/// Stands for the gear's body in a step's parameters.
pub const BODY: &str = "$body";
const STEP: &str = "$step";

/// Stands for the id of the feature that an earlier step made.
pub fn made(role: &str) -> Value {
    json!({STEP: role})
}

/// The features' ids by role.
pub type Ids = BTreeMap<String, u64>;

pub struct Step {
    /// What the feature is in the gear ("profile sketch"), unique in the plan. It is also the
    /// word for it in messages, and it is kept in the gear's record.
    pub role: String,
    pub command: &'static str,
    args: Value,
    /// Reported before the step.
    progress: Option<(f32, String)>,
}

impl Step {
    /// `feature` is a finished sketch (`Sketch::feature`).
    pub fn sketch(role: impl Into<String>, feature: Value) -> Step {
        Step { role: role.into(), command: SKETCH, args: json!({"feature": feature}), progress: None }
    }

    pub fn solid(role: impl Into<String>, command: &'static str, args: Value) -> Step {
        Step { role: role.into(), command, args, progress: None }
    }

    pub fn progress(mut self, fraction: f32, message: impl Into<String>) -> Step {
        self.progress = Some((fraction, message.into()));
        self
    }

    pub fn is_sketch(&self) -> bool {
        self.command == SKETCH
    }

    pub fn makes_body(&self) -> bool {
        self.args["operation"] == "new"
    }

    /// The name the plugin gives the feature.
    pub fn name(&self) -> &str {
        let holder = if self.is_sketch() { &self.args["feature"] } else { &self.args };
        holder["name"].as_str().unwrap_or("")
    }

    /// The finished command parameters. `ids` has every step that these parameters name.
    pub fn args_for(&self, ids: &Ids, body: &str) -> Value {
        fill(&self.args, ids, body)
    }
}

fn fill(value: &Value, ids: &Ids, body: &str) -> Value {
    match value {
        Value::String(s) if s == BODY => json!(body),
        Value::Array(items) => items.iter().map(|item| fill(item, ids, body)).collect(),
        Value::Object(map) => match map.get(STEP).and_then(Value::as_str) {
            Some(role) => json!(ids[role]),
            None => Value::Object(map.iter().map(|(key, item)| (key.clone(), fill(item, ids, body))).collect::<Map<_, _>>()),
        },
        other => other.clone(),
    }
}

pub struct Plan {
    /// The gear's name ("Spur Gear m2 z20").
    pub label: String,
    pub steps: Vec<Step>,
    /// The result, except for what only making or updating the gear tells.
    pub summary: Value,
    pub notes: Vec<String>,
}

/// A feature of a gear: its step's role and command, its id, and the name the plugin gave it.
#[derive(Clone)]
pub struct Feature {
    pub role: String,
    pub command: String,
    pub id: u64,
    pub name: String,
}

/// A gear that was just made.
pub struct Made {
    pub features: Vec<Feature>,
    /// The feature that makes the body.
    pub main: u64,
    pub body: String,
    /// The id of its timeline folder, or null.
    pub folder: Value,
}

/// Adds a finished sketch (a sketch step's parameters) at the timeline's marker.
pub fn add_sketch<H: Host>(host: &mut H, args: &Value) -> Result<Value, Fail> {
    let reply = host.run(SKETCH, args)?;
    if let Some(e) = reply.get("error").filter(|e| !e.is_null()) {
        return Err(Fail::Unsupported(format!("the sketch could not be added: {e}")));
    }
    Ok(reply)
}

/// The id in the reply to a command that makes a feature.
pub fn feature_id(reply: &Value, command: &str) -> Result<u64, Fail> {
    reply["feature"].as_u64().ok_or_else(|| Fail::Unsupported(format!("{command} returned no feature id")))
}

/// Logs the warning in a feature command's reply, if it has one.
pub fn log_warning<H: Host>(host: &mut H, command: &str, reply: &Value) {
    if let Some(w) = reply.get("warning").and_then(Value::as_str) {
        host.log(&format!("{command}: {w}"));
    }
}

/// Renames a body and returns the name it ended up with ("Spur Gear m2 z20 (2)" when the name
/// was taken).
pub fn rename_body<H: Host>(host: &mut H, body: &str, name: &str) -> Result<String, Fail> {
    let reply = host.run("body.rename", &json!({"bodies": [body], "name": name}))?;
    Ok(find_name(&reply).unwrap_or_else(|| name.to_owned()))
}

/// The new name in a `body.rename` reply, whichever of its shapes it has.
fn find_name(reply: &Value) -> Option<String> {
    for key in ["names", "bodies", "renamed"] {
        if let Some(first) = reply.get(key).and_then(|v| v.get(0)) {
            if let Some(s) = first.as_str() {
                return Some(s.to_owned());
            }
            for inner in ["name", "to", "new"] {
                if let Some(s) = first.get(inner).and_then(Value::as_str) {
                    return Some(s.to_owned());
                }
            }
        }
    }
    reply.get("name").and_then(Value::as_str).map(str::to_owned)
}

/// Makes a new gear: runs the steps, names the body, tidies the timeline and frames the result.
pub fn make<H: Host>(host: &mut H, plan: &Plan) -> Result<Made, Fail> {
    let mut features: Vec<Feature> = Vec::new();
    let (mut ids, mut main, mut body) = (Ids::new(), 0, String::new());
    for step in &plan.steps {
        if let Some((fraction, message)) = &step.progress {
            host.progress(*fraction, message);
        }
        let args = step.args_for(&ids, &body);
        let reply = if step.is_sketch() { add_sketch(host, &args)? } else { host.run(step.command, &args)? };
        let id = feature_id(&reply, step.command)?;
        if !step.is_sketch() {
            log_warning(host, step.command, &reply);
        }
        if step.makes_body() {
            main = id;
            body = reply["created_bodies"][0].as_str().ok_or_else(|| Fail::Unsupported("no body was created".into()))?.to_owned();
        }
        ids.insert(step.role.clone(), id);
        let name = reply["name"].as_str().unwrap_or(step.name()).to_owned();
        features.push(Feature { role: step.role.clone(), command: step.command.to_owned(), id, name });
    }
    host.progress(0.95, "Finishing");
    let body = rename_body(host, &body, &plan.label)?;
    let mut folder = Value::Null;
    if features.len() > 1 {
        let ids: Vec<u64> = features.iter().map(|f| f.id).collect();
        folder = host.run("timeline.group", &json!({"name": plan.label, "features": ids}))?["group"].take();
    }
    host.run("view.fit", &json!({}))?;
    Ok(Made { features, main, body, folder })
}
