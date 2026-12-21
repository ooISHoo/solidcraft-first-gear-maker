//! Editing a gear in place (doc/11-reedit-and-origin-recheck.md).
//!
//! - After making a gear, [`remember`] keeps a record in the design (`storage.patch`): its
//!   parameters, its full-precision placement, and its features with their ids and names, keyed
//!   by the id of the feature that makes the body.
//! - With `gear` set to that id, the entry plans the gear from its (full) parameters as for a new
//!   one. [`find`] reads the record, and [`Gear::update`] checks it against the plan and the
//!   design and applies the plan to the gear's features. Their list must stay the same. The solid
//!   features keep their ids, so later features survive. A sketch's curves can't be changed, so
//!   each sketch is replaced by a new one.
//! - The entry `edit-gear` ([`open`]) finds the record of the selected gear and asks SolidCraft to
//!   open the gear's dialog filled with it.
//!
//! Whatever can be checked beforehand is checked before the first edit. Anything that goes wrong
//! after it fails the run, and SolidCraft then discards all of the run's edits. SolidCraft itself
//! fails the run as soon as one host call fails, whatever the plugin makes of it, or as soon as a
//! call leaves any feature with a new error.

use crate::gears::{self, invalid, Fail, Host, ENTRIES};
use crate::placement::{v3, Placement};
use crate::plan::{add_sketch, feature_id, log_warning, rename_body, Feature, Ids, Made, Plan, Step, BODY};
use crate::sketch::Frame;
use serde_json::{json, Map, Value};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

/// The entry that opens the dialog of the selected gear.
pub const ENTRY: &str = "edit-gear";

/// The id of the gear to edit, 0 for a new one.
pub const GEAR: &str = "gear";
pub const KEEP: &str = "keep_placement";

/// plugin.json's `runtime.data_format`, and the version in each record.
pub const DATA_FORMAT: u64 = 1;
const RECORD_VERSION: u64 = 1;

const CAN_BE: &str = "only gears made by a version of First Gear Maker with Edit Gear can be";
pub const NEWER: &str = "this design's gear data was saved by a newer version of First Gear Maker (update the plugin)";

fn unsupported(reason: String) -> Fail {
    Fail::Unsupported(format!("{reason} (nothing was changed)"))
}

// ---------------------------------------------------------------------------------------------
// The records

/// This plugin's data in the design, as `storage.get` gives it.
struct Stored(Value);

impl Stored {
    fn read<H: Host>(host: &mut H) -> Result<Stored, Fail> {
        Ok(Stored(host.run("storage.get", &json!({}))?))
    }

    /// Whether a newer version of the plugin wrote it. It may mean something else, and
    /// SolidCraft refuses to change it.
    fn is_newer(&self) -> bool {
        self.0["read_only"] == true || self.0["format"].as_u64().is_some_and(|f| f > DATA_FORMAT)
    }

    fn record(&self, id: u64) -> Option<&Value> {
        self.0["document"]["gears"].get(id.to_string()).filter(|r| r.is_object())
    }

    /// The id of the gear that feature `id` belongs to.
    fn gear_of(&self, id: u64) -> Option<u64> {
        let gears = self.0["document"]["gears"].as_object()?;
        let has = |record: &Value| record["features"].as_array().is_some_and(|list| list.iter().any(|f| f["id"] == id));
        gears.iter().find(|(_, record)| has(record))?.0.parse().ok()
    }

    /// Makes `record` the gear's record.
    fn write<H: Host>(&self, host: &mut H, id: u64, record: &Value) -> Result<(), Fail> {
        let patch = merge_patch(self.record(id).unwrap_or(&Value::Null), record);
        host.run("storage.patch", &json!({"patch": {"gears": {id.to_string(): patch}}}))?;
        Ok(())
    }
}

/// The RFC 7396 merge patch that turns `old` into `new` (which holds no null). A merge patch
/// leaves the keys it doesn't name, so those that `new` hasn't are removed with a null. What is
/// equal is left out, so a kept placement is never written again.
pub fn merge_patch(old: &Value, new: &Value) -> Value {
    let (Value::Object(old), Value::Object(new)) = (old, new) else { return new.clone() };
    let mut patch = Map::new();
    for key in old.keys().filter(|key| !new.contains_key(*key)) {
        patch.insert(key.clone(), Value::Null);
    }
    for (key, value) in new {
        match old.get(key) {
            Some(before) if before == value => {}
            before => {
                patch.insert(key.clone(), merge_patch(before.unwrap_or(&Value::Null), value));
            }
        }
    }
    Value::Object(patch)
}

/// What a record keeps of the parameters: as they were received (before a preset replaces
/// values), without the picks (they may no longer match when the form opens), the editing
/// fields and `start_from` (it only fills a dialog).
fn kept_params(received: &Value) -> Value {
    let mut kept = received.as_object().cloned().unwrap_or_default();
    kept.retain(|key, value| !value.is_null() && !["position", "axis", GEAR, KEEP, crate::last::FIELD].contains(&key.as_str()));
    Value::Object(kept)
}

/// The placement at full precision. The axis is the final one, after any flip.
fn kept_placement(placed: &Placement) -> Value {
    json!({"origin": placed.frame.o, "axis": placed.frame.w, "position_from": placed.position_from, "axis_from": placed.axis_from})
}

fn kept_features(features: &[Feature]) -> Value {
    features.iter().map(|f| json!({"role": f.role, "command": f.command, "id": f.id, "name": f.name})).collect()
}

/// A record's features, if they are whole.
fn read_features(record: &Value) -> Option<Vec<Feature>> {
    let text = |v: &Value| v.as_str().map(str::to_owned);
    let read = |f: &Value| Some(Feature { role: text(&f["role"])?, command: text(&f["command"])?, id: f["id"].as_u64()?, name: text(&f["name"])? });
    record["features"].as_array()?.iter().map(read).collect()
}

/// Keeps the record of a new gear and returns its id. `None` if the design's data is from a newer
/// version of the plugin: the gear is made all the same, but has no record.
pub fn remember<H: Host>(host: &mut H, entry: &str, received: &Value, placed: &Placement, label: &str, gear: &Made) -> Result<Option<u64>, Fail> {
    let stored = Stored::read(host)?;
    if stored.is_newer() {
        return Ok(None);
    }
    let mut record = json!({
        "version": RECORD_VERSION,
        "entry": entry,
        "params": kept_params(received),
        "placement": kept_placement(placed),
        "features": kept_features(&gear.features),
        // The names the plugin gave, besides those of the features.
        "label": label,
        "body": gear.body,
    });
    if !gear.folder.is_null() {
        record["folder"] = json!({"id": gear.folder, "name": label});
    }
    stored.write(host, gear.main, &record)?;
    Ok(Some(gear.main))
}

// ---------------------------------------------------------------------------------------------
// Finding a gear

/// The design's timeline and bodies at one moment.
struct Design(Value);

impl Design {
    fn read<H: Host>(host: &mut H) -> Result<Design, Fail> {
        Ok(Design(host.run("document.inspect", &json!({"timeline": "summary", "bodies": true}))?))
    }

    /// Only the bodies, each with the feature that made it (nothing measured): enough to find the
    /// gear a picked body or face belongs to.
    fn read_bodies<H: Host>(host: &mut H) -> Result<Design, Fail> {
        Ok(Design(host.run("document.inspect", &json!({"timeline": false, "bodies": true}))?))
    }

    fn timeline(&self) -> impl Iterator<Item = &Value> {
        self.0["timeline"].as_array().into_iter().flatten()
    }

    fn ids(&self) -> Vec<u64> {
        self.timeline().filter_map(|f| f["id"].as_u64()).collect()
    }

    fn feature(&self, id: u64) -> &Value {
        self.timeline().find(|f| f["id"] == id).unwrap_or(&Value::Null)
    }

    fn name(&self, id: u64) -> &str {
        self.feature(id)["name"].as_str().unwrap_or("")
    }

    fn rolled_back(&self) -> bool {
        self.0["marker"] != self.timeline().count()
    }

    fn bodies(&self) -> impl Iterator<Item = &Value> {
        self.0["bodies"].as_array().into_iter().flatten()
    }

    /// The names of the bodies feature `id` made that no later feature used up.
    fn bodies_of(&self, id: u64) -> Vec<&Value> {
        self.bodies().filter(|b| b["feature"] == id).map(|b| &b["name"]).collect()
    }
}

/// The definition of a solid feature (what `timeline.edit` would change), if the feature is still
/// of the type that its command makes.
fn definition<H: Host>(host: &mut H, feature: &Feature) -> Result<Option<Value>, Fail> {
    let mut info = host.run("timeline.inspect", &json!({"feature": feature.id}))?;
    let same = feature.command.strip_prefix("solid.").is_some_and(|kind| info["type"] == kind);
    Ok(same.then(|| info["definition"].take()))
}

/// Every place in a command's parameters or in a feature's definition that names a sketch, with
/// the sketch's id. Both use the same keys: `sketch` (also inside a loft's sections, and for a
/// curve of another sketch in a path, a rail or an axis) and `path_sketch`.
pub fn sketch_links(value: &Value) -> BTreeMap<String, Value> {
    fn collect(value: &Value, at: &str, links: &mut BTreeMap<String, Value>) {
        match value {
            Value::Object(map) => {
                for (key, item) in map {
                    let at = format!("{at}/{key}");
                    if (key == "sketch" || key.ends_with("_sketch")) && !item.is_null() {
                        links.insert(at, item.clone());
                    } else {
                        collect(item, &at, links);
                    }
                }
            }
            Value::Array(items) => items.iter().enumerate().for_each(|(i, item)| collect(item, &format!("{at}/{i}"), links)),
            _ => {}
        }
    }
    let mut links = BTreeMap::new();
    collect(value, "", &mut links);
    links
}

/// Whether a feature with this definition is still built as a step with these parameters builds
/// it: from the same sketches and path curves, with the same operation on the same body. What
/// only sets a size or a direction isn't compared (doc/11).
fn built_like(definition: &Value, args: &Value) -> bool {
    let operation = if args["operation"] == "new" { "new_body" } else { args["operation"].as_str().unwrap_or("") };
    sketch_links(definition) == sketch_links(args)
        && definition["path"] == args["path"]
        && definition["operation"] == operation
        && definition["targets"] == args["targets"]
}

/// A recorded gear.
pub struct Gear {
    /// The feature that makes the body.
    id: u64,
    stored: Stored,
    record: Value,
    features: Vec<Feature>,
    /// Where the gear is.
    pub placement: Placement,
}

/// Reads the record of gear `id`, made by `entry` (or by any gear entry). `field` is the one the
/// errors name.
fn read(stored: Stored, id: u64, entry: Option<&str>, field: &str) -> Result<Gear, Fail> {
    let no = |reason: String| invalid(field, reason);
    if stored.is_newer() {
        return Err(no(NEWER.into()));
    }
    let Some(record) = stored.record(id).cloned() else {
        return Err(no(format!("feature {id} is not a gear that can be edited ({CAN_BE})")));
    };
    if record["version"] != RECORD_VERSION {
        return Err(no(format!("the data of gear {id} has version {}, which this version of First Gear Maker can't read", record["version"])));
    }
    let made_by = record["entry"].as_str().unwrap_or("");
    if !ENTRIES.contains(&made_by) {
        return Err(no(format!("gear {id} was made by `{made_by}`, which this version of First Gear Maker doesn't have")));
    }
    if entry.is_some_and(|entry| entry != made_by) {
        return Err(no(format!("gear {id} was made by `{made_by}`: use that entry to edit it")));
    }
    let (kept, features) = (&record["placement"], read_features(&record).unwrap_or_default());
    let whole = record["params"].is_object() && features.iter().any(|f| f.id == id);
    let (Some(origin), Some(axis), true) = (v3(&kept["origin"]), v3(&kept["axis"]), whole) else {
        return Err(damaged(id, field));
    };
    let text = |v: &Value| v.as_str().unwrap_or("").to_owned();
    let placement = Placement { frame: Frame::along(origin, axis), position_from: text(&kept["position_from"]), axis_from: text(&kept["axis_from"]) };
    Ok(Gear { id, stored, record, features, placement })
}

fn damaged(id: u64, field: &str) -> Fail {
    invalid(field, format!("the data of gear {id} is damaged, so the gear can't be edited"))
}

/// The record of the gear `id` that a run of `entry` is to update, keeping its placement or not.
pub fn find<H: Host>(host: &mut H, entry: &str, params: &Value, id: u64, keep: bool) -> Result<Gear, Fail> {
    let given = |key: &str| match params.get(key) {
        None | Some(Value::Null) => false,
        Some(v) => v.as_array().is_none_or(|picks| !picks.is_empty()),
    };
    if keep && (given("position") || given("axis")) {
        return Err(invalid(KEEP, "turn Keep placement off to move the gear to another position or axis"));
    }
    read(Stored::read(host)?, id, Some(entry), GEAR)
}

/// The design before an edit, with the gear as the record describes it.
struct Found {
    design: Design,
    /// What the body is called now.
    body: String,
}

impl Gear {
    /// The field that decides which features a gear of this entry has, and why its change is
    /// refused. `more` is whether the gear would get more features.
    fn list_field(&self, more: bool) -> (&'static str, &'static str) {
        match self.record["entry"].as_str() {
            Some("internal") => ("tooth_style", "the tooth style can't be changed"),
            Some("rack") => ("helix_angle", "a straight rack can't be made helical, or a helical one straight (other angles above 0 work)"),
            Some("worm") => ("starts", "the number of starts can't be changed"),
            _ if more => ("keyway", "a keyway can't be added to this gear"),
            _ => ("keyway", "this gear's keyway can't be removed (its size and the bore can be changed)"),
        }
    }

    fn has_steps(&self, plan: &Plan) -> bool {
        // The step that makes the body must be the one whose feature is the key of the record.
        let main = plan.steps.iter().position(Step::makes_body);
        main.is_some_and(|i| self.features.get(i).is_some_and(|f| f.id == self.id))
            && self.features.iter().map(|f| (f.role.as_str(), f.command.as_str())).eq(plan.steps.iter().map(|s| (s.role.as_str(), s.command)))
    }

    /// The plan of the gear as it is. An error if its values don't give the recorded features.
    fn plan(&self, field: &str) -> Result<Plan, Fail> {
        let entry = self.record["entry"].as_str().unwrap_or("");
        let plan = gears::plan(entry, &self.record["params"], &self.placement.frame);
        plan.ok().filter(|plan| self.has_steps(plan)).ok_or_else(|| damaged(self.id, field))
    }

    /// Checks that the design still has the gear as it is recorded: each feature with the links
    /// that the plan's steps give it, and the body. The plan must have the recorded steps.
    /// Nothing is changed. `field` is the one the errors name.
    fn check<H: Host>(&self, host: &mut H, plan: &Plan, field: &str) -> Result<Found, Fail> {
        let id = self.id;
        let no = |reason: String| invalid(field, reason);
        let design = Design::read(host)?;
        if design.rolled_back() {
            return Err(no("the timeline is rolled back: roll it to the end first, then edit the gear".into()));
        }
        for Feature { role, id: feature, .. } in &self.features {
            if design.feature(*feature).is_null() {
                return Err(no(format!("gear {id} can't be edited: its {role} (feature {feature}) was deleted")));
            }
            if design.feature(*feature)["suppressed"] == true {
                return Err(no(format!("gear {id} can't be edited while its {role} `{}` is suppressed", design.name(*feature))));
            }
        }
        // That a sketch is still one follows from the links to it.
        let ids: Ids = self.features.iter().map(|f| (f.role.clone(), f.id)).collect();
        let mut body = None;
        for (step, feature) in plan.steps.iter().zip(&self.features).filter(|(step, _)| !step.is_sketch()) {
            let mut found = definition(host, feature)?;
            if step.makes_body() {
                // It names its one body, also when a later feature has used the body up. This
                // name and the targets follow when the user renames the body.
                found = found.filter(|d| d["body_names"].as_array().is_some_and(|names| names.len() == 1));
                body = found.as_ref().and_then(|d| d["body_names"][0].as_str()).map(str::to_owned);
            }
            let args = step.args_for(&ids, body.as_deref().unwrap_or(BODY));
            if !found.is_some_and(|d| built_like(&d, &args)) {
                let (role, name) = (&feature.role, design.name(feature.id));
                return Err(no(format!("gear {id} can't be edited: its {role} `{name}` was changed and is no longer as First Gear Maker made it")));
            }
        }
        let body = body.ok_or_else(|| damaged(id, field))?;
        // A component can be moved, and its gear with it, but not the sketches or the recorded
        // placement, so an update would put the gear back where it was made. A body a later
        // feature used up is in no list, so its gear may be in any component.
        let parts = host.run("component.list", &json!({"compact": true, "bodies": true}))?;
        let parts = parts["components"].as_array().map_or(&[][..], Vec::as_slice);
        let in_design = parts.iter().any(|c| c["id"] == 0 && c["bodies"].as_array().is_some_and(|b| b.contains(&json!(body))));
        if parts.len() > 1 && !in_design {
            return Err(no(format!("gear {id} can't be edited: `{body}` is not a body of the design itself, and gears in components can't be edited yet")));
        }
        Ok(Found { design, body })
    }
}

// ---------------------------------------------------------------------------------------------
// Updating a gear

impl Gear {
    /// Applies the plan to the gear's features, brings the record up to date and returns what
    /// the body is called now. `moved` is the gear's new placement, if it has one: a kept
    /// placement stays exactly as it was recorded, however often the gear is edited.
    pub fn update<H: Host>(&self, host: &mut H, plan: &Plan, received: &Value, moved: Option<&Placement>) -> Result<String, Fail> {
        if !self.has_steps(plan) {
            self.plan(GEAR)?;
            let (field, why) = self.list_field(plan.steps.len() > self.features.len());
            return Err(invalid(field, format!("{why} by editing: make a new gear instead and delete this one")));
        }
        let found = self.check(host, plan, GEAR)?;
        let before = &found.design;
        let timeline = before.ids();
        let place = |id: u64| timeline.iter().position(|other| *other == id);
        let relabel = self.record["label"] != plan.label;

        // From here on, `features` becomes what the record will hold.
        let mut features = self.features.clone();
        let (mut sketches, mut solids): (Vec<usize>, Vec<usize>) = (0..features.len()).partition(|i| plan.steps[*i].is_sketch());
        sketches.sort_by_key(|i| Reverse(place(self.features[*i].id)));
        solids.sort_by_key(|i| place(self.features[*i].id));

        // Each new sketch goes right after the old one: between that and its feature it is in
        // their folder. (A plugin can't ask for a folder that may be gone: that fails the run.)
        // From the last sketch to the first, the marker only moves back, and it stays before
        // all the gear's solid features until they are all redefined. So the rebuild at the end
        // is the only one: no half changed gear can break a later feature.
        host.progress(0.1, "Replacing the sketches");
        let mut replaced = BTreeMap::new();
        for (n, &i) in sketches.iter().enumerate() {
            let old = features[i].id;
            host.run("timeline.rollback", &json!({"feature": old}))?;
            if relabel && n + 1 == sketches.len() {
                // Now no solid feature is built, and the first sketch, which may have the same
                // name as one of them, doesn't have its new name yet.
                self.rename_solids(host, plan, before, &solids, &mut features)?;
            }
            let mut args = plan.steps[i].args_for(&Ids::new(), "");
            if features[i].name == before.name(old) {
                features[i].name = plan.steps[i].name().to_owned();
            } else {
                // The user named it.
                args["feature"]["name"] = json!(before.name(old));
            }
            features[i].id = feature_id(&add_sketch(host, &args)?, "timeline.add")?;
            replaced.insert(old, features[i].id);
        }
        // In the order of the timeline, so each one is tried on what the earlier ones will make.
        let ids: Ids = features.iter().map(|f| (f.role.clone(), f.id)).collect();
        for (n, &i) in solids.iter().enumerate() {
            let step = &plan.steps[i];
            host.progress(0.2 + 0.4 * n as f32 / solids.len() as f32, "Updating the gear");
            let args = json!({"feature": features[i].id, "command": step.command, "params": step.args_for(&ids, &found.body)});
            let reply = host.run("timeline.redefine", &args)?;
            log_warning(host, "timeline.redefine", &reply);
        }
        host.progress(0.6, "Rebuilding the gear");
        // The old sketches go to the end and out of their folders. SolidCraft refuses that if a
        // feature that works still needs one. With nothing after them, asking for their
        // dependents and deleting them is quick; before, each would rebuild the whole gear.
        let old: Vec<u64> = replaced.keys().copied().collect();
        host.run("timeline.move_many", &json!({"features": old, "position": timeline.len() + old.len(), "active": false}))?;
        host.run("timeline.rollback", &json!({"position": "end"}))?;

        self.delete_old(host, before, &replaced)?;
        host.progress(0.95, "Finishing");
        let after = Design::read(host)?;
        self.compare(host, &found, &after, &replaced)?;

        let mut record = self.record.clone();
        let mut body = found.body;
        // A body that a later feature used up can't be renamed, and the user's name stays.
        if relabel && record["body"] == body && after.bodies_of(self.id).contains(&&json!(body)) {
            body = rename_body(host, &body, &plan.label)?;
            record["body"] = json!(body);
        }
        record["label"] = json!(plan.label);
        record["params"] = kept_params(received);
        record["features"] = kept_features(&features);
        if let Some(placed) = moved {
            record["placement"] = kept_placement(placed);
        }
        self.stored.write(host, self.id, &record)?;
        Ok(body)
    }

    /// Gives the solid features that still have the name the plugin gave them their new names.
    /// timeline.rename refuses a name that another feature has, so it may get a number. The
    /// folder keeps its name: renaming one that is gone would fail the run.
    fn rename_solids<H: Host>(&self, host: &mut H, plan: &Plan, before: &Design, solids: &[usize], features: &mut [Feature]) -> Result<(), Fail> {
        let mut taken: BTreeSet<String> = before.timeline().filter_map(|f| f["name"].as_str().map(str::to_owned)).collect();
        for &i in solids.iter().filter(|i| self.features[**i].name == before.name(self.features[**i].id)) {
            let name = plan.steps[i].name();
            let mut free = name.to_owned();
            let mut n = 1;
            while taken.contains(&free) {
                n += 1;
                free = format!("{name} ({n})");
            }
            host.run("timeline.rename", &json!({"feature": features[i].id, "name": free}))?;
            taken.insert(free.clone());
            features[i].name = free;
        }
        Ok(())
    }

    /// Deletes the old sketches. Deleting a sketch also deletes, without an error, whatever is
    /// built on it, so first nothing may depend on them any more.
    fn delete_old<H: Host>(&self, host: &mut H, before: &Design, replaced: &BTreeMap<u64, u64>) -> Result<(), Fail> {
        for old in replaced.keys() {
            let reply = host.run("timeline.dependents", &json!({"feature": old}))?;
            let mut users = BTreeSet::new();
            for key in ["deleted_with_it", "would_fail"] {
                let names = reply[key].as_array().ok_or_else(|| unsupported(format!("timeline.dependents returned no `{key}`")))?;
                users.extend(names.iter().map(|name| name.as_str().map_or_else(|| name.to_string(), str::to_owned)));
            }
            if !users.is_empty() {
                let users: Vec<String> = users.into_iter().map(|name| format!("`{name}`")).collect();
                return Err(unsupported(format!("the gear can't be changed because its sketch `{}` is also used by {}", before.name(*old), users.join(", "))));
            }
        }
        let old: BTreeSet<u64> = replaced.keys().copied().collect();
        let reply = host.run("timeline.delete", &json!({"features": old}))?;
        let deleted: BTreeSet<u64> = reply["deleted"].as_array().into_iter().flatten().filter_map(Value::as_u64).collect();
        if deleted != old {
            return Err(unsupported(format!("deleting the gear's old sketches {old:?} would delete the features {}", reply["deleted"])));
        }
        Ok(())
    }

    /// Checks that only the sketches were exchanged, that every feature that worked still does
    /// and that the gear still makes its one body. `timeline.redefine` reports none of this;
    /// SolidCraft itself stops a run at a new error, but not at a warning.
    fn compare<H: Host>(&self, host: &mut H, found: &Found, after: &Design, replaced: &BTreeMap<u64, u64>) -> Result<(), Fail> {
        let before = &found.design;
        let now = |id: u64| replaced.get(&id).copied().unwrap_or(id);
        let expected: Vec<u64> = before.ids().into_iter().map(now).collect();
        if after.ids() != expected || after.rolled_back() {
            return Err(unsupported("the change would not leave the timeline as expected".into()));
        }
        let mut broken = Vec::new();
        for id in before.ids() {
            let (was, is) = (before.feature(id), after.feature(now(id)));
            let own = self.features.iter().any(|f| f.id == id);
            let worked = was["error"].is_null();
            let problem = if !is["error"].is_null() && (own || worked) {
                &is["error"]
            } else if !own && worked && was["warning"].is_null() {
                // For a hole or a cut that no longer removes anything, SolidCraft gives only a
                // warning, so a warning a feature didn't have before counts as well.
                &is["warning"]
            } else {
                &Value::Null
            };
            if !problem.is_null() {
                let text = problem.as_str().map_or_else(|| problem.to_string(), str::to_owned);
                broken.push(format!("`{}` ({text})", before.name(id)));
            }
        }
        if !broken.is_empty() {
            return Err(unsupported(format!("this change would break {}", broken.join(", "))));
        }
        // The other features must not make a body either, for example a half that isn't joined.
        let main = self.features.iter().find(|f| f.id == self.id);
        let makes = definition(host, main.expect("checked when it was read"))?.map(|mut d| d["body_names"].take());
        let same = self.features.iter().all(|f| after.bodies_of(now(f.id)) == before.bodies_of(f.id));
        if makes != Some(json!([found.body])) || !same {
            return Err(unsupported(format!("with this change the gear would no longer be the one body `{}`", found.body)));
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------------------------
// The Edit Gear entry

/// Opens the dialog of the selected gear, filled with its values. Anything of the gear will do
/// (its body, a face or edge of it, any of its features), also several at once.
pub fn open<H: Host>(host: &mut H) -> Result<Value, Fail> {
    let no = |reason: &str| invalid("selection", reason);
    let selection = host.run("selection.get", &json!({}))?;
    let items = selection["items"].as_array().map_or(&[][..], Vec::as_slice);
    if items.is_empty() {
        return Err(no("select a gear (you can do it now): its body, or a feature inside its timeline folder (the folder itself selects nothing)"));
    }
    let stored = Stored::read(host)?;
    if stored.is_newer() {
        return Err(no(NEWER));
    }
    // A face or an edge only names its body.
    let on_body = items.iter().any(|item| item["type"] == "face" || item["type"] == "edge");
    let design = if on_body { Some(Design::read(host)?) } else { None };
    let mut gears = BTreeSet::new();
    for item in items {
        let gear = feature_of(item, design.as_ref()).and_then(|id| stored.gear_of(id));
        gears.insert(gear.ok_or_else(|| no(&format!("the selection is not a gear that can be edited ({CAN_BE})")))?);
    }
    if gears.len() > 1 {
        return Err(no("more than one gear is selected: select only one"));
    }
    let Some(id) = gears.pop_first() else { unreachable!("there is at least one item") };
    let gear = read(stored, id, None, "selection")?;
    let entry = gear.record["entry"].as_str().unwrap_or("");
    let mut params = gear.record["params"].clone();
    gear.check(host, &gear.plan("selection")?, "selection")?;
    params[GEAR] = json!(id);
    params[KEEP] = json!(true);
    host.open_form(entry, &params)?;
    Ok(json!({"gear": id, "entry": entry}))
}

/// The feature behind a selected or picked item: a feature itself, the sketch of a profile, or
/// the feature that made a body (also after a later feature changed it). A body as
/// `selection.get` gives it names its feature; a body picked into a field (`{"type": "body",
/// "name": ...}`), a face and an edge name only the body, which `design` maps to its feature.
fn feature_of(item: &Value, design: Option<&Design>) -> Option<u64> {
    let by_name = |name: &Value| design.into_iter().flat_map(Design::bodies).find(|b| b["name"] == *name).map_or(&Value::Null, |b| &b["feature"]);
    let feature = match item["type"].as_str().unwrap_or("") {
        "feature" => &item["id"],
        "body" if item["feature"]["id"].is_u64() => &item["feature"]["id"],
        "body" => by_name(&item["name"]),
        "profile" => &item["sketch"],
        "face" | "edge" => by_name(&item["body"]),
        _ => &Value::Null,
    };
    feature.as_u64()
}

/// What a pick in the center distance calculator's Gear 1 or Gear 2 field is.
#[derive(Clone, Debug, PartialEq)]
pub enum Picked {
    /// A gear with a record this version reads: its id and record (`entry`, `params`, `label`).
    Gear { id: u64, record: Value },
    /// Not part of a gear made by this plugin (or made before records were kept).
    NotAGear,
    /// A gear whose record can't be read, and why.
    Unreadable(String),
}

/// The gears that picks belong to (bodies or faces, as a selection field sends them). Reads the
/// plugin's data, and the bodies only for a pick that names no feature. The records are read as
/// stored, without the checks Edit Gear makes against the design.
pub fn picked<H: Host>(host: &mut H, picks: &[&Value]) -> Result<Vec<Picked>, Fail> {
    if picks.is_empty() {
        return Ok(Vec::new());
    }
    let stored = Stored::read(host)?;
    if stored.is_newer() {
        return Ok(picks.iter().map(|_| Picked::Unreadable(NEWER.into())).collect());
    }
    let by_name = picks.iter().any(|item| item["type"] != "feature" && !item["feature"]["id"].is_u64());
    let design = if by_name { Some(Design::read_bodies(host)?) } else { None };
    let found = |item: &Value| {
        let Some(id) = feature_of(item, design.as_ref()).and_then(|f| stored.gear_of(f)) else { return Picked::NotAGear };
        let Some(record) = stored.record(id) else { return Picked::NotAGear };
        let made_by = record["entry"].as_str().unwrap_or("");
        if record["version"] != RECORD_VERSION {
            Picked::Unreadable(format!("the data of this gear has version {}, which this version of First Gear Maker can't read", record["version"]))
        } else if !ENTRIES.contains(&made_by) || !record["params"].is_object() {
            Picked::Unreadable("the data of this gear is damaged".into())
        } else {
            Picked::Gear { id, record: record.clone() }
        }
    };
    Ok(picks.iter().map(|item| found(item)).collect())
}

// ---------------------------------------------------------------------------------------------
// The dialog

/// Adds its part to a dialog hook's reply.
///
/// - `gear` is always hidden. Only the hook may hide it: the app still sends a field that the
///   hook hides, but not one hidden by `x-solidcraft-visible-when` (doc/11, section 12), and
///   without the gear's number Apply would make another gear.
/// - `keep_placement` shows only while a gear is edited (`gear` > 0).
/// - While a gear keeps its placement, the fields that choose a default axis have no effect, so
///   they are hidden.
pub fn patch_dialog(entry: &str, values: &Value, reply: &mut Value) {
    if !ENTRIES.contains(&entry) {
        return;
    }
    let edited = match values.get(GEAR) {
        None | Some(Value::Null) => 0.0,
        Some(v) => match v.as_f64() {
            Some(id) => id,
            // Not reached from the dialog, whose field is an integer. The run reports the error,
            // so `gear` is left visible, where the value can be seen and fixed.
            None => return,
        },
    };
    reply[GEAR] = json!({"visible": false});
    reply[KEEP] = json!({"visible": edited > 0.0});
    let kept = edited > 0.0 && values.get(KEEP) != Some(&json!(false));
    for field in ["axis_default", "flip_axis"] {
        reply[field] = json!({"visible": !kept});
    }
}
