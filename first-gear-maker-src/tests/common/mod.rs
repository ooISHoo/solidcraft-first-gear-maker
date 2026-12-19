//! A stand-in for SolidCraft that keeps a design: a timeline with its marker, bodies, the
//! selection and the plugin's data. It knows only what making and editing a gear needs, and
//! computes no geometry. A call that SolidCraft would refuse panics: it would fail the whole run.

#![allow(dead_code)] // Each test file uses only a part of it.

use first_gear_maker::edit;
use first_gear_maker::gears::{execute, Fail, Host};
use serde_json::{json, Value};

#[derive(Default)]
pub struct Design {
    pub calls: Vec<(String, Value)>,
    /// `{id, name, type, definition}`, and `error`, `warning` or `suppressed` when set.
    pub timeline: Vec<Value>,
    /// How many features are active.
    pub marker: usize,
    /// `{name, feature}`.
    pub bodies: Vec<Value>,
    /// What else happens when the old sketches are deleted.
    pub on_delete: Option<fn(&mut Design)>,
    /// What `timeline.dependents` finds.
    pub dependents: Value,
    /// The names of the bodies in the design itself when there are components, too.
    pub root_bodies: Option<Vec<String>>,
    pub selection: Vec<Value>,
    /// `storage.get`'s reply.
    pub stored: Value,
    pub forms: Vec<(String, Value)>,
    pub logs: Vec<String>,
    /// How many progress reports there were; SolidCraft counts them and the logs as host calls.
    pub reports: usize,
    /// The user's settings (`user-storage@0.1`): JSON text by key.
    pub user: std::collections::BTreeMap<String, String>,
    /// The keys read from them, in order.
    pub user_reads: Vec<String>,
    /// Set: every write to them is refused.
    pub user_refuses: bool,
    next_id: u64,
}

/// RFC 7396.
fn merge(target: &mut Value, patch: &Value) {
    let Value::Object(patch) = patch else {
        *target = patch.clone();
        return;
    };
    if !target.is_object() {
        *target = json!({});
    }
    for (key, value) in patch {
        if value.is_null() {
            target.as_object_mut().unwrap().remove(key);
        } else {
            merge(&mut target[key.as_str()], value);
        }
    }
}

impl Design {
    pub fn new() -> Design {
        let stored = json!({"document": null, "format": null, "plugin_format": 1, "read_only": false});
        Design { stored, dependents: json!({"deleted_with_it": [], "would_fail": []}), ..Default::default() }
    }

    pub fn run(&mut self, entry: &str, params: Value) -> Result<Value, Fail> {
        self.calls.clear();
        execute(self, entry, &params)
    }

    /// Makes a spur gear and returns its id.
    pub fn spur(&mut self, params: Value) -> u64 {
        self.run("spur", params).unwrap()["gear"].as_u64().unwrap()
    }

    /// Makes a gear and returns its id.
    pub fn gear(&mut self, entry: &str, params: Value) -> u64 {
        self.run(entry, params).unwrap_or_else(|e| panic!("{entry}: {e:?}"))["gear"].as_u64().unwrap()
    }

    /// The recorded features' ids by role.
    pub fn features(&self, gear: u64) -> std::collections::BTreeMap<String, u64> {
        let role = |f: &Value| (f["role"].as_str().unwrap().to_owned(), f["id"].as_u64().unwrap());
        self.record(gear)["features"].as_array().unwrap().iter().map(role).collect()
    }

    /// The recorded (given) names of the features, in order.
    pub fn given(&self, gear: u64) -> Vec<String> {
        self.record(gear)["features"].as_array().unwrap().iter().map(|f| f["name"].as_str().unwrap().to_owned()).collect()
    }

    /// The design, with all its calls, after everything editing can do.
    pub fn after_every_edit() -> Design {
        let mut design = Design::new();
        let gear = design.spur(json!({"bore": 10, "keyway": true}));
        let mut calls = design.calls.clone();
        design.run("spur", json!({"gear": gear, "teeth": 30, "bore": 10, "keyway": true})).unwrap();
        calls.append(&mut design.calls);
        design.selection = vec![json!({"type": "feature", "id": gear})];
        design.run(edit::ENTRY, json!({})).unwrap();
        design.calls.splice(0..0, calls);
        design
    }

    pub fn commands(&self) -> Vec<&str> {
        self.calls.iter().map(|c| c.0.as_str()).collect()
    }

    /// The parameters of every call of `command`.
    pub fn args(&self, command: &str) -> Vec<&Value> {
        self.calls.iter().filter(|c| c.0 == command).map(|c| &c.1).collect()
    }

    pub fn record(&self, gear: u64) -> &Value {
        &self.stored["document"]["gears"][gear.to_string()]
    }

    pub fn record_mut(&mut self, gear: u64) -> &mut Value {
        &mut self.stored["document"]["gears"][gear.to_string()]
    }

    /// The feature with this id.
    pub fn feature(&mut self, id: &Value) -> &mut Value {
        let i = self.at(id);
        &mut self.timeline[i]
    }

    /// Adds a feature of no gear at the end and returns its id.
    pub fn add(&mut self, name: &str) -> u64 {
        self.insert(json!({"name": name, "type": "hole", "definition": {}}))
    }

    pub fn ids(&self) -> Vec<u64> {
        self.timeline.iter().map(|f| f["id"].as_u64().unwrap()).collect()
    }

    fn at(&self, id: &Value) -> usize {
        self.timeline.iter().position(|f| f["id"] == *id).unwrap_or_else(|| panic!("a call named the unknown feature {id}"))
    }

    fn insert(&mut self, mut feature: Value) -> u64 {
        self.next_id += 1;
        feature["id"] = json!(self.next_id);
        self.timeline.insert(self.marker, feature);
        self.marker += 1;
        self.next_id
    }

    /// A solid feature's definition, as `timeline.inspect` shows it: the same links, SolidCraft's
    /// word for the operation, and sizes under other names.
    fn definition(args: &Value, body: &str) -> Value {
        let mut definition = json!({"operation": args["operation"], "profiles": {"type": "all"}, "size": "1"});
        for key in ["sketch", "path_sketch", "path", "sections"] {
            if let Some(value) = args.get(key) {
                definition[key] = value.clone();
            }
        }
        if args["operation"] == "new" {
            definition["operation"] = json!("new_body");
            definition["body_names"] = json!([body]);
        } else {
            definition["targets"] = args["targets"].clone();
        }
        definition
    }

    /// Whether these parameters or this definition name the sketch.
    fn uses(value: &Value, sketch: &Value) -> bool {
        let text = value.to_string();
        [",", "}"].iter().any(|end| text.contains(&format!("sketch\":{sketch}{end}")))
    }

    fn replace_everywhere(&mut self, old: &str, new: &str) {
        for f in &mut self.timeline {
            for key in ["body_names", "targets"] {
                if f["definition"][key] == json!([old]) {
                    f["definition"][key] = json!([new]);
                }
            }
        }
        self.bodies.iter_mut().filter(|b| b["name"] == old).for_each(|b| b["name"] = json!(new));
    }

    pub fn rename_body(&mut self, old: &str, name: &str) -> String {
        let taken = |n: &String| self.bodies.iter().any(|b| b["name"] == *n && b["name"] != old);
        let free = (1..).map(|n| if n == 1 { name.to_owned() } else { format!("{name} ({n})") }).find(|n| !taken(n)).unwrap();
        self.replace_everywhere(old, &free);
        free
    }
}

impl Host for Design {
    fn run(&mut self, command: &str, args: &Value) -> Result<Value, Fail> {
        self.calls.push((command.to_owned(), args.clone()));
        Ok(match command {
            "timeline.add" => {
                let feature = json!({"name": args["feature"]["name"], "type": "sketch", "plane": args["feature"]["plane"], "definition": {}});
                json!({"feature": self.insert(feature), "name": args["feature"]["name"], "error": null, "warning": null})
            }
            "solid.extrude" | "solid.sweep" | "solid.loft" | "solid.revolve" | "solid.coil" => {
                let body = format!("Body{}", self.next_id);
                let kind = command.trim_start_matches("solid.");
                let id = self.insert(json!({"name": args["name"], "type": kind, "definition": Design::definition(args, &body)}));
                let new = args["operation"] == "new";
                if new {
                    self.bodies.push(json!({"name": body, "feature": id}));
                } else {
                    let target = &args["targets"][0];
                    assert!(self.bodies.iter().any(|b| b["name"] == *target), "no target {target}");
                }
                json!({"feature": id, "name": args["name"], "created_bodies": if new { json!([body]) } else { json!([]) }, "warning": null})
            }
            "body.rename" => {
                let old = args["bodies"][0].as_str().unwrap();
                assert!(self.bodies.iter().any(|b| b["name"] == old), "no body {old}");
                let name = self.rename_body(old, args["name"].as_str().unwrap());
                json!({"body": old, "name": name, "renamed": [{"body": old, "name": name}]})
            }
            "timeline.group" => {
                self.next_id += 1;
                json!({"group": self.next_id, "name": args["name"]})
            }
            "timeline.rollback" => {
                self.marker = if args["position"] == "end" { self.timeline.len() } else { self.at(&args["feature"]) + 1 };
                json!({"marker": self.marker})
            }
            "timeline.redefine" => {
                let at = self.at(&args["feature"]);
                assert!(at >= self.marker, "redefined one by one, not together");
                assert_eq!(args["command"], format!("solid.{}", self.timeline[at]["type"].as_str().unwrap()));
                let later = self.timeline[at..].iter().any(|f| Design::uses(&args["params"], &f["id"]));
                assert!(!later, "{} uses a later sketch", args["feature"]);
                let feature = &mut self.timeline[at];
                let body = feature["definition"]["body_names"][0].as_str().unwrap_or("").to_owned();
                feature["definition"] = Design::definition(&args["params"], &body);
                let target = feature["definition"]["targets"][0].as_str().unwrap_or(&body).to_owned();
                let known = self.timeline.iter().any(|f| f["definition"]["body_names"][0] == target);
                assert!(known, "no target {target}");
                json!({"feature": args["feature"], "rolled_back": true})
            }
            "timeline.dependents" => {
                let used = self.timeline.iter().any(|f| Design::uses(&f["definition"], &args["feature"]));
                assert!(!used, "the gear still uses sketch {}", args["feature"]);
                self.dependents.clone()
            }
            "timeline.move_many" => {
                let moved = args["features"].as_array().unwrap();
                assert!(args.get("group").is_none() && args["active"] == false && args["position"] == self.timeline.len());
                self.marker -= self.timeline[..self.marker].iter().filter(|f| moved.contains(&f["id"])).count();
                let (mut old, rest): (Vec<Value>, Vec<Value>) = std::mem::take(&mut self.timeline).into_iter().partition(|f| moved.contains(&f["id"]));
                self.timeline = rest;
                self.timeline.append(&mut old);
                if self.timeline.iter().any(|f| moved.iter().any(|id| Design::uses(&f["definition"], id))) {
                    return Err(Fail::Host);
                }
                json!({"features": moved})
            }
            "timeline.delete" => {
                self.timeline.retain(|f| !args["features"].as_array().unwrap().contains(&f["id"]));
                self.marker = self.timeline.len();
                let reply = json!({"deleted": args["features"]});
                if let Some(then) = self.on_delete {
                    then(self);
                }
                reply
            }
            "timeline.rename" => {
                assert!(!self.timeline.iter().any(|f| f["name"] == args["name"]), "another feature is called {}", args["name"]);
                self.feature(&args["feature"])["name"] = args["name"].clone();
                json!({})
            }
            "timeline.inspect" => {
                assert!(args.get("group").is_none(), "asking for a folder that is gone fails the run");
                self.feature(&args["feature"]).clone()
            }
            "document.inspect" => json!({"timeline": self.timeline, "marker": self.marker, "bodies": self.bodies}),
            "component.list" => match &self.root_bodies {
                None => json!({"components": [{"id": 0, "bodies": self.bodies.iter().map(|b| &b["name"]).collect::<Vec<_>>()}]}),
                Some(bodies) => json!({"components": [{"id": 0, "bodies": bodies}, {"id": 1, "bodies": []}]}),
            },
            "storage.get" => self.stored.clone(),
            "storage.patch" => {
                assert!(self.stored["read_only"] == false, "saved by a newer version of the plugin");
                merge(&mut self.stored["document"], &args["patch"]);
                self.stored["format"] = self.stored["plugin_format"].clone();
                json!({})
            }
            "selection.get" => json!({"count": self.selection.len(), "items": self.selection}),
            "view.fit" => json!({}),
            "inspect.measure" => json!({"items": [{"center": [40.0, 20.0, 35.0], "axis": [0.0, 0.0, 1.0]}]}),
            other => panic!("unexpected command {other}"),
        })
    }
    fn progress(&mut self, _: f32, _: &str) {
        self.reports += 1;
    }
    fn log(&mut self, message: &str) {
        self.logs.push(message.to_owned());
    }
    fn open_form(&mut self, entry: &str, params: &Value) -> Result<(), Fail> {
        self.forms.push((entry.to_owned(), params.clone()));
        Ok(())
    }
    fn user_get(&mut self, key: &str) -> Option<String> {
        self.user_reads.push(key.to_owned());
        self.user.get(key).cloned()
    }
    fn user_set(&mut self, key: &str, value: &str) -> Result<(), String> {
        if self.user_refuses {
            return Err("user-storage total bytes (65536)".into());
        }
        serde_json::from_str::<Value>(value).expect("JSON text");
        self.user.insert(key.to_owned(), value.to_owned());
        Ok(())
    }
}
