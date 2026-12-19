//! Editing a gear: the record in the design, the commands of an update, what is refused before
//! any edit and after it, Edit Gear's selection and the dialog. The same on the real SolidCraft:
//! tools/check_edit.py.

mod common;

use common::Design;
use first_gear_maker::edit::{self, merge_patch};
use first_gear_maker::gears::{dialog, Fail, ENTRIES};
use serde_json::{json, Value};

/// Every command that changes a design.
fn edits(command: &str) -> bool {
    !matches!(
        command,
        "storage.get" | "selection.get" | "document.inspect" | "component.list" | "timeline.inspect" | "timeline.dependents" | "inspect.measure"
    )
}

/// The field and the reason of a refusal.
fn refusal(result: Result<Value, Fail>) -> (String, String) {
    match result {
        Err(Fail::Invalid { field, reason }) => (field, reason),
        Err(Fail::Unsupported(reason)) => (String::new(), reason),
        other => panic!("not refused: {other:?}"),
    }
}

/// Runs the spur entry, which must refuse before any edit.
fn refused_first(design: &mut Design, params: Value) -> (String, String) {
    let result = design.run("spur", params.clone());
    let made: Vec<&str> = design.commands().into_iter().filter(|c| edits(c)).collect();
    assert!(made.is_empty(), "{params}: {made:?} before the refusal");
    refusal(result)
}

fn keyed() -> Value {
    json!({"module": 2, "teeth": 20, "width": 10, "bore": 10, "keyway": true})
}

/// `params` with more of them.
fn with(params: Value, more: Value) -> Value {
    let mut all = params;
    for (key, value) in more.as_object().unwrap() {
        all[key] = value.clone();
    }
    all
}

// -------------------------------------------------------------------------------------------------
// The record

#[test]
fn a_new_gear_leaves_a_record() {
    let mut design = Design::new();
    let sent = json!({"module": 2, "teeth": 20, "bore": 10, "keyway": true, "preset": "printing", "backlash": 1.5, "dedendum": null,
                      "axis": [[1, 2, 3]], "position": [{"type": "edge", "body": "Plate", "index": 16}], "flip_axis": true,
                      "gear": 0, "keep_placement": false});
    let summary = design.run("spur", sent).unwrap();
    assert_eq!(summary["gear"], 2);
    assert!(summary.get("edited").is_none());
    let n = 14f64.sqrt();
    let record = design.record(2).clone();
    assert_eq!(
        record,
        json!({
            "version": 1,
            "entry": "spur",
            // As they were sent, so without the preset's values, and without picks and editing fields.
            "params": {"module": 2, "teeth": 20, "bore": 10, "keyway": true, "preset": "printing", "backlash": 1.5, "flip_axis": true},
            "placement": {"origin": [40.0, 20.0, 35.0], "axis": record["placement"]["axis"], "position_from": "edge", "axis_from": "vector"},
            "features": [
                {"role": "profile sketch", "command": "timeline.add", "id": 1, "name": "Spur Gear m2 z20 Profile"},
                {"role": "extrude", "command": "solid.extrude", "id": 2, "name": "Spur Gear m2 z20"},
                {"role": "keyway sketch", "command": "timeline.add", "id": 3, "name": "Spur Gear m2 z20 Keyway Sketch"},
                {"role": "keyway cut", "command": "solid.extrude", "id": 4, "name": "Spur Gear m2 z20 Keyway"},
            ],
            "label": "Spur Gear m2 z20",
            "body": "Spur Gear m2 z20",
            "folder": {"id": 5, "name": "Spur Gear m2 z20"},
        })
    );
    // The final axis, flipped and not rounded as it is in the result.
    for (kept, want) in record["placement"]["axis"].as_array().unwrap().iter().zip([-1.0 / n, -2.0 / n, -3.0 / n]) {
        assert!((kept.as_f64().unwrap() - want).abs() < 1e-15, "{record}");
    }
    // Without a keyway, and as the second gear of that name.
    let second = design.spur(json!({}));
    assert_eq!(design.features(second), [("profile sketch".into(), second - 1), ("extrude".into(), second)].into());
    assert_eq!(design.record(second)["body"], "Spur Gear m2 z20 (2)");
    assert_eq!(design.record(second)["placement"], json!({"origin": [0.0, 0.0, 0.0], "axis": [0.0, 0.0, 1.0], "position_from": "origin", "axis_from": "z"}));
    assert_eq!(*design.record(2), record);
}

#[test]
fn data_of_a_newer_version_is_left_alone() {
    for newer in [json!({"format": 2, "read_only": true}), json!({"format": 2, "read_only": false}), json!({"format": 1, "read_only": true})] {
        let mut design = Design::new();
        design.stored = with(json!({"document": {"gears": {"2": {"version": 1}}}, "plugin_format": 1}), newer.clone());
        let before = design.stored.clone();
        // A new gear is still made.
        let summary = design.run("spur", json!({})).unwrap();
        assert!(summary.get("gear").is_none() && summary["notes"].to_string().contains("can't be edited later"), "{summary}");
        assert!(design.logs.iter().any(|l| l.contains("newer version")), "{:?}", design.logs);
        let (field, reason) = refused_first(&mut design, json!({"gear": 2}));
        assert!(field == "gear" && reason.contains("newer version"), "{field}: {reason}");
        design.selection = vec![json!({"type": "feature", "id": 2})];
        let (field, reason) = refusal(design.run(edit::ENTRY, json!({})));
        assert!(field == "selection" && reason.contains("newer version"), "{field}: {reason}");
        assert_eq!(design.stored, before);
    }
}

#[test]
fn a_merge_patch_also_removes_what_is_gone() {
    assert_eq!(merge_patch(&Value::Null, &json!({"a": {"b": 1}})), json!({"a": {"b": 1}}));
    assert_eq!(
        merge_patch(&json!({"a": {"b": 1, "c": 2, "d": [1]}, "e": 1, "f": 2, "g": {"h": 1}}), &json!({"a": {"b": 1, "d": [2, 3]}, "e": {"x": 1}, "g": {"h": 1}})),
        json!({"a": {"c": null, "d": [2, 3]}, "e": {"x": 1}, "f": null})
    );
    let mut design = Design::new();
    let gear = design.spur(with(keyed(), json!({"profile_shift": 0.2})));
    design.run("spur", with(keyed(), json!({"gear": gear}))).unwrap();
    assert_eq!(design.record(gear)["params"], keyed(), "a parameter that is no longer given stayed in the record");
}

// -------------------------------------------------------------------------------------------------
// An update

#[test]
fn an_update_replaces_the_sketch_and_redefines_the_extrude() {
    let mut design = Design::new();
    let gear = design.spur(json!({"teeth": 20, "bore": 0}));
    let hole = design.add("Hole1");
    let edited = design.run("spur", json!({"gear": gear, "teeth": 30, "width": 14, "bore": 8})).unwrap();
    assert_eq!(
        design.commands(),
        [
            "storage.get", "document.inspect", "timeline.inspect", "component.list", // what is there
            "timeline.rollback", "timeline.rename", "timeline.add", // the new name and the new sketch
            "timeline.redefine", "timeline.move_many", "timeline.rollback", // the extrude; the old sketch to the end
            "timeline.dependents", "timeline.delete", // the old sketch
            "document.inspect", "timeline.inspect", // the comparison
            "body.rename", "storage.patch",
        ]
    );
    assert_eq!(design.args("timeline.rollback"), [&json!({"feature": 1}), &json!({"position": "end"})]);
    assert_eq!(design.args("timeline.delete"), [&json!({"features": [1]})]);
    let sketch = design.ids()[0];
    assert_eq!(design.ids(), [sketch, gear, hole]);
    assert_eq!(design.features(gear), [("profile sketch".into(), sketch), ("extrude".into(), gear)].into());
    assert_eq!(design.record(gear)["params"], json!({"teeth": 30, "width": 14, "bore": 8}));
    assert_eq!(design.record(gear)["label"], "Spur Gear m2 z30");
    assert_eq!(design.given(gear), ["Spur Gear m2 z30 Profile", "Spur Gear m2 z30"]);
    let names: Vec<&Value> = design.timeline.iter().map(|f| &f["name"]).collect();
    assert_eq!(names, ["Spur Gear m2 z30 Profile", "Spur Gear m2 z30", "Hole1"]);
    assert_eq!((&edited["edited"], &edited["gear"], &edited["body"]), (&json!(true), &json!(gear), &json!("Spur Gear m2 z30")));

    // The same geometry, parameters and summary as a new gear.
    let update = design.calls.clone();
    let mut fresh = Design::new();
    let mut new = fresh.run("spur", json!({"teeth": 30, "width": 14, "bore": 8})).unwrap();
    let find = |calls: &[(String, Value)], command: &str| calls.iter().find(|c| c.0 == command).unwrap().1.clone();
    assert_eq!(find(&update, "timeline.add"), find(&fresh.calls, "timeline.add"));
    let mut redefine = find(&update, "timeline.redefine");
    assert_eq!((&redefine["feature"], &redefine["command"], &redefine["params"]["sketch"]), (&json!(gear), &json!("solid.extrude"), &json!(sketch)));
    redefine["params"]["sketch"] = json!(1);
    assert_eq!(redefine["params"], find(&fresh.calls, "solid.extrude"));
    new["edited"] = json!(true);
    assert_eq!(new, edited);
}

#[test]
fn a_keyway_changes_together_with_the_gear() {
    let mut design = Design::new();
    design.add("Before");
    let gear = design.spur(keyed());
    let between = design.add("Between");
    // The user reordered the history: the keyway's sketch comes before the profile.
    let old = design.features(gear);
    let i = design.ids().iter().position(|id| old["keyway sketch"] == *id).unwrap();
    let sketch = design.timeline.remove(i);
    design.timeline.insert(0, sketch);
    design.rename_body("Spur Gear m2 z20", "Drive");

    design.run("spur", with(keyed(), json!({"gear": gear, "bore": 20}))).unwrap();
    // The last sketch first, then both extrudes behind the marker, and only then to the end.
    let order = ["timeline.rollback", "timeline.add", "timeline.rollback", "timeline.add", "timeline.redefine", "timeline.redefine",
                 "timeline.move_many", "timeline.rollback"];
    let made: Vec<&str> = design.commands().into_iter().filter(|c| edits(c)).collect();
    assert_eq!(made[..8], order);
    assert_eq!(design.args("timeline.rollback"), [&json!({"feature": old["profile sketch"]}), &json!({"feature": old["keyway sketch"]}), &json!({"position": "end"})]);
    let new = design.features(gear);
    assert_eq!((new["extrude"], new["keyway cut"]), (old["extrude"], old["keyway cut"]));
    assert!(new["profile sketch"] != old["profile sketch"] && new["keyway sketch"] != old["keyway sketch"]);
    let cut = design.args("timeline.redefine")[1];
    assert_eq!(
        *cut,
        json!({"feature": old["keyway cut"], "command": "solid.extrude",
               "params": {"sketch": new["keyway sketch"], "through_all": true, "operation": "cut", "targets": ["Drive"], "name": "Spur Gear m2 z20 Keyway"}})
    );
    assert_eq!(design.args("timeline.dependents").len(), 2);
    let mut deleted = vec![old["profile sketch"], old["keyway sketch"]];
    deleted.sort();
    assert_eq!(design.args("timeline.delete"), [&json!({"features": deleted})]);
    assert_eq!(design.ids(), [new["keyway sketch"], 1, new["profile sketch"], gear, new["keyway cut"], between]);
    // The label is the same, so nothing is renamed.
    assert!(!design.commands().iter().any(|c| c.ends_with("rename")), "{:?}", design.commands());
}

#[test]
fn only_names_the_plugin_gave_follow_the_label() {
    let mut design = Design::new();
    let first = design.spur(keyed());
    let gear = design.spur(keyed());
    let features = design.features(gear);
    let untouched = (design.record(first).clone(), design.timeline[..4].to_vec(), design.bodies[0].clone());
    design.feature(&json!(features["profile sketch"]))["name"] = json!("Teeth");
    design.feature(&json!(features["keyway cut"]))["name"] = json!("Slot");
    let summary = design.run("spur", with(keyed(), json!({"gear": gear, "teeth": 24}))).unwrap();
    assert_eq!(summary["body"], "Spur Gear m2 z24");
    assert_eq!((design.record(first).clone(), design.timeline[..4].to_vec(), design.bodies[0].clone()), untouched, "the other gear changed");
    let names: Vec<&Value> = design.timeline[4..].iter().map(|f| &f["name"]).collect();
    assert_eq!(names, ["Teeth", "Spur Gear m2 z24", "Spur Gear m2 z24 Keyway Sketch", "Slot"]);

    // The other gear to the same size: its names are taken, also for the extrude.
    let summary = design.run("spur", with(keyed(), json!({"gear": first, "teeth": 24}))).unwrap();
    assert_eq!(summary["body"], "Spur Gear m2 z24 (2)");
    assert_eq!(design.feature(&json!(first))["name"], "Spur Gear m2 z24 (2)");
    assert_eq!(design.given(first)[1], "Spur Gear m2 z24 (2)");
    // Numbered names are the plugin's too, so they follow the next change.
    design.run("spur", with(keyed(), json!({"gear": first, "teeth": 26}))).unwrap();
    assert_eq!(design.feature(&json!(first))["name"], "Spur Gear m2 z26");

    // A body the user named, or one a later feature used up, is not renamed.
    let body = design.record(first)["body"].as_str().unwrap().to_owned();
    design.rename_body(&body, "Drive");
    let summary = design.run("spur", with(keyed(), json!({"gear": first}))).unwrap();
    assert_eq!(summary["body"], "Drive");
    design.bodies.clear();
    let summary = design.run("spur", with(keyed(), json!({"gear": gear}))).unwrap();
    assert_eq!(summary["body"], "Spur Gear m2 z24");
    assert!(!design.commands().contains(&"body.rename"));
}

#[test]
fn the_placement_is_kept_exactly() {
    let mut design = Design::new();
    let place = json!({"position": [[1.0 / 3.0, -1000.0 / 7.0, 0.1]], "axis": [[1, 2, 3]], "flip_axis": true});
    let made = design.run("spur", with(keyed(), place)).unwrap();
    let gear = made["gear"].as_u64().unwrap();
    let placement = design.record(gear)["placement"].clone();
    let plane = design.timeline[0]["plane"].clone();
    for teeth in [21, 30, 8, 20, 20] {
        // `keep_placement` is true by default; the other axis fields have no effect.
        let edit = json!({"gear": gear, "teeth": teeth, "bore": 6, "axis_default": "x", "flip_axis": false, "position": [], "axis": null});
        let edited = design.run("spur", with(keyed(), edit)).unwrap();
        assert_eq!(edited["placement"], made["placement"]);
        assert_eq!(design.timeline[0]["plane"], plane, "another sketch plane");
        assert_eq!(design.record(gear)["placement"], placement);
        assert!(!design.args("storage.patch")[0].to_string().contains("placement"), "the placement was written again");
    }
}

#[test]
fn the_placement_can_be_changed() {
    let mut design = Design::new();
    let gear = design.spur(json!({"position": [[10, 0, 0]], "axis_default": "x"}));
    let move_to = |more: Value| with(json!({"gear": gear, "keep_placement": false}), more);
    let edited = design.run("spur", move_to(json!({"position": [{"type": "edge", "body": "Plate", "index": 16}]}))).unwrap();
    assert_eq!(edited["placement"], json!({"origin": [40.0, 20.0, 35.0], "axis": [0.0, 0.0, 1.0], "position_from": "edge", "axis_from": "position (edge)"}));
    assert_eq!(design.record(gear)["placement"], edited["placement"]);
    // The pick is looked up before anything changes.
    let lookup = design.commands().iter().position(|c| *c == "inspect.measure").unwrap();
    assert!(!design.commands()[..lookup].iter().any(|c| edits(c)));
    // Nothing given: back to the origin.
    let edited = design.run("spur", move_to(json!({}))).unwrap();
    assert_eq!(edited["placement"]["position_from"], "origin");
    assert_eq!(design.timeline[0]["plane"], json!({"type": "origin", "name": "XY"}));
    assert_eq!(design.record(gear)["placement"]["origin"], json!([0.0, 0.0, 0.0]));
}

// -------------------------------------------------------------------------------------------------
// Refusals

#[test]
fn what_cannot_be_edited_is_refused_before_any_edit() {
    type Change = fn(&mut Design);
    let cases: [(&str, &str, Change); 23] = [
        ("gear", "is not a gear that can be edited", |d| d.stored["document"] = Value::Null),
        ("gear", "is not a gear that can be edited", |d| d.stored["document"] = json!([])),
        ("gear", "is not a gear that can be edited", |d| *d.record_mut(2) = json!("?")),
        ("gear", "has version 2", |d| d.record_mut(2)["version"] = json!(2)),
        ("gear", "was made by `hypoid`, which", |d| d.record_mut(2)["entry"] = json!("hypoid")),
        ("gear", "was made by ``, which", |d| d.record_mut(2)["entry"] = Value::Null),
        ("gear", "damaged", |d| d.record_mut(2)["features"][1]["id"] = json!(6)),
        ("gear", "damaged", |d| d.record_mut(2)["features"][3]["role"] = Value::Null),
        ("gear", "damaged", |d| d.record_mut(2)["features"] = json!({"extrude": 2})),
        // Not the features that its own values give, so nothing about the keyway.
        ("gear", "damaged", |d| d.record_mut(2)["features"][3]["role"] = json!("slot")),
        ("gear", "damaged", |d| drop(d.record_mut(2)["features"].as_array_mut().unwrap().pop())),
        ("gear", "damaged", |d| d.record_mut(2)["placement"]["axis"] = json!([0, 1])),
        ("gear", "damaged", |d| d.record_mut(2)["params"] = Value::Null),
        ("gear", "rolled back", |d| d.marker = 2),
        ("gear", "keyway sketch (feature 3) was deleted", |d| {
            d.timeline.remove(2);
            d.marker -= 1;
        }),
        ("gear", "profile sketch `Spur Gear m2 z20 Profile` is suppressed", |d| d.timeline[0]["suppressed"] = json!(true)),
        ("gear", "extrude `Spur Gear m2 z20` was changed", |d| d.timeline[1]["type"] = json!("revolve")),
        ("gear", "extrude `Spur Gear m2 z20` was changed", |d| d.timeline[1]["definition"]["sketch"] = json!(3)),
        ("gear", "extrude `Spur Gear m2 z20` was changed", |d| d.timeline[1]["definition"]["operation"] = json!("join")),
        ("gear", "keyway cut `Spur Gear m2 z20 Keyway` was changed", |d| d.timeline[3]["definition"]["sketch"] = json!(1)),
        ("gear", "keyway cut `Spur Gear m2 z20 Keyway` was changed", |d| d.timeline[3]["definition"]["targets"] = json!(["Another"])),
        ("gear", "keyway cut `Spur Gear m2 z20 Keyway` was changed", |d| d.timeline[3]["definition"]["operation"] = json!("join")),
        ("gear", "components can't be edited", |d| d.root_bodies = Some(vec!["Another".into()])),
    ];
    for (want, says, change) in cases {
        let mut design = Design::new();
        assert_eq!(design.spur(keyed()), 2);
        change(&mut design);
        let before = (design.timeline.clone(), design.marker, design.stored.clone());
        let (field, reason) = refused_first(&mut design, with(keyed(), json!({"gear": 2})));
        assert!(field == want && reason.contains(says), "{says}: {field}: {reason}");
        assert_eq!((design.timeline.clone(), design.marker, design.stored.clone()), before);
        // Edit Gear sees the same before it opens a form.
        design.selection = vec![json!({"type": "feature", "id": 1})];
        let result = design.run(edit::ENTRY, json!({}));
        assert!(design.forms.is_empty() && !design.commands().iter().any(|c| edits(c)), "{says}");
        assert_eq!(refusal(result).0, "selection", "{says}");
    }
    // A gear of the design itself can be edited though there are components.
    let mut design = Design::new();
    design.spur(keyed());
    design.root_bodies = Some(vec!["Spur Gear m2 z20".into()]);
    design.run("spur", with(keyed(), json!({"gear": 2}))).unwrap();
}

#[test]
fn bad_parameters_are_refused_before_any_edit() {
    let mut design = Design::new();
    let keyway = design.spur(keyed());
    let plain = design.spur(json!({"bore": 10}));
    for (params, want, says) in [
        (json!({"gear": -1}), "gear", "must be between"),
        (json!({"gear": 1.5}), "gear", "whole number"),
        (json!({"gear": "2"}), "gear", "must be a number"),
        (json!({"gear": 1}), "gear", "feature 1 is not a gear"),
        (json!({"gear": plain, "keep_placement": "no"}), "keep_placement", "true or false"),
        (json!({"gear": plain, "position": [[1, 0, 0]]}), "keep_placement", "turn Keep placement off"),
        (json!({"gear": plain, "keep_placement": true, "axis": [[1, 0, 0]]}), "keep_placement", "turn Keep placement off"),
        (json!({"gear": plain, "keep_placement": false, "axis": [[0, 0, 0]]}), "axis", "has no length"),
        (json!({"gear": plain, "teeth": 1}), "teeth", "must be between"),
        (json!({"gear": plain, "bore": 100}), "bore", "too large"),
        (json!({"gear": plain, "preset": "fast"}), "preset", "must be one of"),
        (json!({"gear": plain, "bore": 10, "keyway": true}), "keyway", "can't be added"),
        (json!({"gear": keyway, "bore": 10}), "keyway", "can't be removed"),
        (json!({"gear": keyway, "bore": 0, "keyway": true}), "keyway", "can't be removed"),
    ] {
        let (field, reason) = refused_first(&mut design, params.clone());
        assert!(field == want && reason.contains(says), "{params}: {field}: {reason}");
    }
}

#[test]
fn only_the_gear_entries_have_the_editing_fields() {
    let manifest: Value = serde_json::from_str(include_str!("../../first-gear-maker/plugin.json")).unwrap();
    for entry in manifest["runtime"]["entries"].as_array().unwrap() {
        let editable = ENTRIES.iter().any(|e| entry["name"] == *e);
        for field in [edit::GEAR, edit::KEEP] {
            assert_eq!(entry["input_schema"]["properties"].get(field).is_some(), editable, "{}.{field}", entry["name"]);
        }
    }
}

/// SolidCraft refuses to move a sketch behind a working feature that uses it.
#[test]
fn a_sketch_that_a_later_feature_uses_is_not_deleted() {
    let mut design = Design::new();
    let gear = design.spur(keyed());
    let boss = design.add("Boss");
    design.feature(&json!(boss))["definition"] = json!({"sketch": 1});
    let before = design.stored.clone();
    let result = design.run("spur", with(keyed(), json!({"gear": gear})));
    assert!(matches!(result, Err(Fail::Host)), "{result:?}");
    assert_eq!(design.commands().last(), Some(&"timeline.move_many"));
    assert_eq!(design.stored, before);
}

/// Deleting a sketch that something still uses would delete the gear without an error.
#[test]
fn nothing_is_deleted_while_a_sketch_is_in_use() {
    for (found, says) in [
        (json!({"deleted_with_it": ["Boss"], "would_fail": ["Boss", "Fillet1"]}), "is also used by `Boss`, `Fillet1`"),
        (json!({"deleted_with_it": [], "would_fail": ["Fillet1"]}), "is also used by `Fillet1`"),
        // Not the answer that is expected: not deleted either.
        (json!({"deleted_with_it": []}), "returned no `would_fail`"),
    ] {
        let mut design = Design::new();
        let gear = design.spur(keyed());
        design.dependents = found;
        let before = design.stored.clone();
        let (_, reason) = refusal(design.run("spur", with(keyed(), json!({"gear": gear}))));
        assert!(reason.contains(says), "{reason}");
        assert!(!design.commands().contains(&"timeline.delete"));
        assert_eq!(design.stored, before);
    }
}

#[test]
fn an_update_that_breaks_something_fails() {
    type Change = fn(&mut Design);
    let cases: [(&str, Change); 9] = [
        ("would break `Later` (gone)", |d| d.feature(&json!(6))["error"] = json!("gone")),
        // A hole without material is only a warning.
        ("would break `Later` (removes no material)", |d| d.feature(&json!(6))["warning"] = json!("removes no material")),
        ("would break `Spur Gear m2 z20 Keyway` (failed), `Later` (gone)", |d| {
            d.feature(&json!(4))["error"] = json!("failed");
            d.feature(&json!(6))["error"] = json!("gone");
        }),
        ("no longer be the one body `Spur Gear m2 z20`", |d| d.bodies.push(json!({"name": "Half", "feature": 2}))),
        ("no longer be the one body `Spur Gear m2 z20`", |d| d.bodies.clear()),
        ("no longer be the one body `Spur Gear m2 z20`", |d| d.feature(&json!(2))["definition"]["body_names"] = json!(["Spur Gear m2 z20", "Half"])),
        ("would not leave the timeline as expected", |d| {
            d.timeline.pop();
            d.marker -= 1;
        }),
        ("would not leave the timeline as expected", |d| d.timeline.swap(0, 1)),
        ("would not leave the timeline as expected", |d| d.marker -= 1),
    ];
    for (says, change) in cases {
        let mut design = Design::new();
        let gear = design.spur(keyed());
        assert_eq!((gear, design.add("Later")), (2, 6));
        design.on_delete = Some(change);
        let before = design.stored.clone();
        let (_, reason) = refusal(design.run("spur", with(keyed(), json!({"gear": gear, "teeth": 30}))));
        assert!(reason.contains(says) && reason.contains("nothing was changed"), "{says}: {reason}");
        assert_eq!(design.stored, before, "{says}: the record changed");
    }
    // What didn't work before, or only with a warning, doesn't count, nor does a warning on the gear.
    for (before, after) in [("error", "error"), ("error", "warning"), ("warning", "warning")] {
        let mut design = Design::new();
        let gear = design.spur(keyed());
        let later = design.add("Later");
        design.feature(&json!(later))[before] = json!("was like this");
        design.on_delete = Some(match after {
            "error" => |d| d.feature(&json!(6))["error"] = json!("still"),
            _ => |d| {
                *d.feature(&json!(6)) = json!({"id": 6, "name": "Later", "warning": "still"});
                d.feature(&json!(4))["warning"] = json!("on the keyway");
            },
        });
        design.run("spur", with(keyed(), json!({"gear": gear}))).unwrap_or_else(|e| panic!("{before} -> {after}: {e:?}"));
    }
}

// -------------------------------------------------------------------------------------------------
// Edit Gear

#[test]
fn edit_gear_opens_the_form_of_the_selected_gear() {
    let mut design = Design::new();
    let sent = with(keyed(), json!({"preset": "machining", "backlash": 1.5, "position": [[1, 2, 3]], "axis": [[1, 0, 0]]}));
    let gear = design.spur(sent);
    let other = design.spur(json!({}));
    design.add("Hole1");
    let body = json!("Spur Gear m2 z20");
    let items = [
        json!({"type": "feature", "id": 1}),
        json!({"type": "feature", "id": gear}),
        json!({"type": "feature", "id": 3}),
        json!({"type": "feature", "id": 4}),
        json!({"type": "body", "name": body, "feature": {"id": gear, "name": "Anything"}}),
        json!({"type": "face", "body": body, "index": 0}),
        json!({"type": "edge", "body": body, "index": 0}),
        json!({"type": "profile", "sketch": 1, "index": 0}),
    ];
    let mut selections: Vec<Vec<Value>> = items.iter().map(|item| vec![item.clone()]).collect();
    selections.push(items.to_vec());
    for selection in selections {
        design.selection = selection.clone();
        design.forms.clear();
        let result = design.run(edit::ENTRY, json!({})).unwrap_or_else(|e| panic!("{selection:?}: {e:?}"));
        assert_eq!(result, json!({"gear": gear, "entry": "spur"}));
        // The values as they were sent, no picks, and the gear's id.
        let form = with(keyed(), json!({"preset": "machining", "backlash": 1.5, "gear": gear, "keep_placement": true}));
        assert_eq!(design.forms, [("spur".to_owned(), form)]);
        assert!(!design.commands().iter().any(|c| edits(c)), "{:?}", design.commands());
    }
    // What the form sends back is an update.
    let (entry, params) = design.forms[0].clone();
    assert_eq!(design.run(&entry, params).unwrap()["edited"], true);

    for (selection, says) in [
        (vec![], "select a gear (you can do it now)"),
        (vec![], "the folder itself selects nothing"),
        (vec![items[1].clone(), json!({"type": "feature", "id": other})], "more than one gear"),
        // The update replaced the old profile sketch.
        (vec![items[0].clone()], "not a gear that can be edited"),
        (vec![json!({"type": "feature", "id": 99})], "not a gear that can be edited"),
        (vec![items[4].clone(), json!({"type": "body", "name": "Plate", "feature": {"id": 99}})], "not a gear that can be edited"),
        (vec![json!({"type": "face", "body": "Plate", "index": 0})], "not a gear that can be edited"),
        (vec![json!({"type": "axis", "name": "Z"})], "not a gear that can be edited"),
    ] {
        design.selection = selection;
        design.forms.clear();
        let (field, reason) = refusal(design.run(edit::ENTRY, Value::Null));
        assert!(field == "selection" && reason.contains(says), "{says}: {field}: {reason}");
        assert!(design.forms.is_empty(), "{says}");
    }
}

#[test]
fn edit_gear_is_an_edit_entry_without_fields_or_a_hook() {
    let manifest: Value = serde_json::from_str(include_str!("../../first-gear-maker/plugin.json")).unwrap();
    let runtime = &manifest["runtime"];
    let entry = runtime["entries"].as_array().unwrap().iter().find(|e| e["name"] == edit::ENTRY).unwrap();
    // A read entry can't read the selection.
    assert_eq!(entry["effect"], "edit");
    assert_eq!(entry["input_schema"]["properties"], json!({}));
    assert!(entry.get("dialog_hook").is_none() && entry.get("job").is_none());
    assert!(runtime["ribbon_groups"][0]["entries"].as_array().unwrap().contains(&json!(edit::ENTRY)));
    assert_eq!(runtime["data_format"], edit::DATA_FORMAT);
    for capability in ["forms@0.1", "storage@0.1"] {
        assert!(manifest["capabilities"].as_array().unwrap().contains(&json!(capability)));
    }
    // Every entry has a title. File and Help would put it into that menu as well.
    let titles: Vec<&str> = runtime["entries"].as_array().unwrap().iter().map(|e| e["slots"][0]["name"].as_str().unwrap()).collect();
    assert_eq!(
        titles,
        ["Spur Gear", "Helical Gear", "Herringbone Gear", "Internal Gear", "Rack", "Bevel Gear", "Worm", "Worm Wheel", "Edit Gear", "Center Distance"]
    );
}

// -------------------------------------------------------------------------------------------------
// The dialog

#[test]
fn the_editing_fields_come_last_and_only_the_hook_hides_them() {
    // serde_json sorts keys, so the order is read from the text.
    let text = include_str!("../../first-gear-maker/plugin.json");
    assert_eq!(text.matches(r##"},"gear":{"$ref":"#/$defs/gear"},"keep_placement":{"$ref":"#/$defs/keep_placement"}}}"##).count(), ENTRIES.len());
    let manifest: Value = serde_json::from_str(text).unwrap();
    let (gear, keep) = (&manifest["$defs"]["gear"], &manifest["$defs"]["keep_placement"]);
    assert_eq!((&gear["type"], &gear["default"], &gear["minimum"]), (&json!("integer"), &json!(0), &json!(0)));
    assert_eq!((&keep["type"], &keep["default"]), (&json!("boolean"), &json!(true)));
    // The section heading hides with its field, so it goes with the field that can show.
    assert!(gear.get("x-solidcraft-section").is_none());
    assert_eq!(keep["x-solidcraft-section"], "Editing");
    // A field hidden by a condition is not sent on Apply: `gear` must never have one.
    assert!(!text.contains(r#""x-solidcraft-visible-when":{"field":"gear""#));
    for field in [gear, keep] {
        assert!(field.get("x-solidcraft-visible-when").is_none());
    }
}

#[test]
fn the_hook_hides_the_gear_number_and_shows_keep_placement_only_when_editing() {
    let (hidden, shown) = (json!({"visible": false}), json!({"visible": true}));
    for entry in ENTRIES {
        for (values, keep) in [
            // A new gear.
            (json!({}), &hidden),
            (json!({"gear": null}), &hidden),
            (json!({"gear": 0}), &hidden),
            (json!({"gear": 0, "keep_placement": false}), &hidden),
            // An edited gear.
            (json!({"gear": 2}), &shown),
            (json!({"gear": 2.0, "keep_placement": true}), &shown),
            (json!({"gear": 2, "keep_placement": false}), &shown),
            (json!({"gear": 2, "preset": "fast"}), &shown),
        ] {
            let reply = dialog(entry, &values);
            assert_eq!(reply[edit::GEAR], hidden, "{entry} {values}: {reply}");
            assert_eq!(reply[edit::KEEP], *keep, "{entry} {values}: {reply}");
        }
        // Not a number (not reached from the dialog): the run reports it, and the field stays in sight.
        let reply = dialog(entry, &json!({"gear": "2"}));
        assert!(reply.get(edit::GEAR).is_none() && reply.get(edit::KEEP).is_none(), "{entry}: {reply}");
    }
    // Other entries don't have the fields.
    for entry in [edit::ENTRY, "center-distance"] {
        let reply = dialog(entry, &json!({"gear": 2}));
        assert!(reply.get(edit::GEAR).is_none() && reply.get(edit::KEEP).is_none(), "{entry}: {reply}");
    }
}

#[test]
fn a_kept_placement_hides_the_axis_fields() {
    let patch = |values: Value| {
        for entry in ENTRIES {
            let reply = dialog(entry, &values);
            assert_eq!(reply["axis_default"], reply["flip_axis"]);
            assert_eq!(reply["axis_default"], dialog("spur", &values)["axis_default"], "{entry}");
        }
        dialog("spur", &values)["axis_default"].clone()
    };
    let (hidden, shown) = (json!({"visible": false}), json!({"visible": true}));
    for (values, want) in [
        (json!({}), &shown),
        (json!({"gear": null, "keep_placement": true}), &shown),
        (json!({"gear": 0, "keep_placement": true}), &shown),
        (json!({"gear": 2}), &hidden),
        (json!({"gear": 2.0, "keep_placement": true}), &hidden),
        (json!({"gear": 2, "keep_placement": null}), &hidden),
        (json!({"gear": 2, "keep_placement": false}), &shown),
        // The preset can't be read: its part is left out, but not this one.
        (json!({"gear": 2, "preset": "fast"}), &hidden),
        // Not a number: nothing to say about these fields.
        (json!({"gear": "2"}), &Value::Null),
    ] {
        assert_eq!(patch(values.clone()), *want, "{values}");
    }
    // The presets' part of the reply is unchanged.
    for entry in ENTRIES {
        for preset in ["custom", "machining"] {
            let values = json!({"preset": preset, "gear": 2, "keep_placement": true});
            let mut reply = dialog(entry, &values);
            let keys = reply.as_object_mut().unwrap();
            let ours = [keys.remove("axis_default"), keys.remove("flip_axis"), keys.remove(edit::GEAR), keys.remove(edit::KEEP), keys.remove("start_from")];
            assert!(ours.iter().all(Option::is_some), "{entry}");
            assert_eq!(reply, first_gear_maker::presets::dialog_patch(entry, &values), "{entry}");
        }
    }
    assert_eq!(dialog(edit::ENTRY, &json!({"gear": 2})), json!({}));
    assert!(dialog("center-distance", &json!({"gear": 2})).get("axis_default").is_none());
}

// -------------------------------------------------------------------------------------------------
// Every gear type

/// Each gear type in each form that has its own list of features: the entry, its parameters,
/// other ones that keep the list, and others that change it, with the field that is refused.
fn forms() -> Vec<(&'static str, Value, Value, Vec<(Value, &'static str)>)> {
    let bored = || json!({"bore": 10, "keyway": true});
    let plain = || json!({"bore": 10, "keyway": false});
    let mut forms = Vec::new();
    for entry in ["spur", "helical", "herringbone", "bevel", "worm-wheel"] {
        let no_keyway = vec![(plain(), "keyway"), (json!({"bore": 0, "keyway": true}), "keyway"), (json!({}), "keyway")];
        forms.push((entry, bored(), json!({"bore": 12, "keyway": true, "module": 2.5}), no_keyway));
        forms.push((entry, plain(), json!({"bore": 0, "keyway": true, "teeth": 24}), vec![(bored(), "keyway")]));
    }
    let style = |name: &str| json!({"tooth_style": name});
    for name in ["straight", "helical", "herringbone"] {
        let others = ["straight", "helical", "herringbone"].into_iter().filter(|other| *other != name);
        let changes = others.map(|other| (style(other), "tooth_style")).collect();
        forms.push(("internal", style(name), with(style(name), json!({"teeth": 50, "rim": 8, "helix_angle": 10, "hand": "left"})), changes));
    }
    let angle = |degrees: f64| json!({"helix_angle": degrees});
    // Below this angle the code makes a straight rack.
    forms.push(("rack", angle(0.0), json!({"teeth": 4, "hand": "left", "helix_angle": 1e-8}), vec![(angle(1e-6), "helix_angle"), (angle(15.0), "helix_angle")]));
    forms.push(("rack", angle(15.0), json!({"helix_angle": 1e-6, "hand": "left"}), vec![(angle(0.0), "helix_angle"), (json!({}), "helix_angle")]));
    let starts = |n: u32| json!({"starts": n, "length": 60});
    for n in [1, 2, 8] {
        let changes = (1..=8).filter(|other| *other != n).map(|other| (starts(other), "starts")).collect();
        forms.push(("worm", starts(n), with(starts(n), json!({"bore": 4, "hand": "left", "length": 70})), changes));
    }
    forms
}

/// The sketches that each feature is built from, by role.
fn links(design: &Design, gear: u64) -> Vec<(String, Vec<(String, String)>)> {
    let features = design.features(gear);
    let role = |id: &Value| features.iter().find(|f| *id == *f.1).unwrap_or_else(|| panic!("{id} is none of {features:?}")).0.clone();
    let of = |f: &Value| edit::sketch_links(&f["definition"]).into_iter().map(|(at, id)| (at, role(&id))).collect();
    design.timeline.iter().filter(|f| features.values().any(|id| f["id"] == *id)).map(|f| (role(&f["id"]), of(f))).collect()
}

#[test]
fn every_gear_is_updated_by_the_plan_that_makes_it() {
    for (entry, first, second, _) in forms() {
        let what = format!("{entry} {first} -> {second}");
        let mut design = Design::new();
        let place = json!({"position": [[1.0 / 3.0, 5, -7]], "axis": [[1, 2, 3]]});
        let before = design.add("Before");
        let other = design.gear(entry, first.clone());
        let gear = design.gear(entry, with(first.clone(), place.clone()));
        let later = design.add("Later");
        let old = design.features(gear);
        let untouched = (design.record(other).clone(), design.features(other));
        let placement = design.record(gear)["placement"].clone();
        // The record's key is the feature that makes the body, so a picked body leads to it.
        assert_eq!(design.bodies[1]["feature"], gear, "{what}");
        assert_eq!(design.record(gear)["entry"], entry, "{what}");
        let at_first = links(&design, gear);

        let order = |design: &Design| -> Vec<u64> {
            let sketches: Vec<u64> = design.features(gear).iter().filter(|f| f.0.ends_with("sketch")).map(|f| *f.1).collect();
            design.ids().into_iter().map(|id| if sketches.contains(&id) { 0 } else { id }).collect()
        };
        let order_before = order(&design);
        let edited = design.run(entry, with(second.clone(), json!({"gear": gear}))).unwrap_or_else(|e| panic!("{what}: {e:?}"));
        let update = design.calls.clone();
        let new = design.features(gear);

        // The same geometry, parameters and result as a new gear in the same place.
        let mut fresh = Design::new();
        let mut made = fresh.run(entry, with(second.clone(), place.clone())).unwrap();
        let made_id = made["gear"].as_u64().unwrap();
        let of_new = fresh.features(made_id);
        for (key, value) in [("edited", json!(true)), ("gear", json!(gear)), ("body", edited["body"].clone())] {
            made[key] = value;
        }
        // A first axis that was given is still reported as that.
        assert_eq!(made, edited, "{what}");
        let steps: Vec<&str> = fresh.record(made_id)["features"].as_array().unwrap().iter().map(|f| f["role"].as_str().unwrap()).collect();
        let mut solids = Vec::new();
        for (role, (command, args)) in steps.iter().zip(&fresh.calls) {
            assert_eq!(new.contains_key(*role), of_new.contains_key(*role), "{what}");
            if command == "timeline.add" {
                let added = update.iter().filter(|c| c.0 == *command).any(|c| c.1 == *args);
                assert!(added, "{what}: another {role}");
                assert_ne!(new[*role], old[*role], "{what}");
                continue;
            }
            solids.push(*role);
            assert_eq!(new[*role], old[*role], "{what}: the {role} lost its id");
            let redefine = update.iter().find(|c| c.0 == "timeline.redefine" && c.1["feature"] == old[*role]).unwrap();
            assert_eq!(redefine.1["command"], *command, "{what}");
            // The same parameters, apart from the sketches' ids and the body's name.
            let (mut got, mut want) = (redefine.1["params"].clone(), args.clone());
            for (params, ids) in [(&mut got, &new), (&mut want, &of_new)] {
                for (at, id) in edit::sketch_links(params) {
                    let role = ids.iter().find(|f| id == *f.1).unwrap_or_else(|| panic!("{what}: {at} is no sketch of the gear"));
                    *params.pointer_mut(&at).unwrap() = json!(role.0);
                }
                if let Some(targets) = params.get_mut("targets") {
                    *targets = json!("the body");
                }
            }
            assert_eq!(got, want, "{what}: another {role}");
        }
        assert_eq!(links(&design, gear), at_first, "{what}");

        // All sketches, then all solid features, in order, and one rebuild.
        let made: Vec<(&str, &Value)> = update.iter().filter(|c| edits(&c.0) && c.0 != "timeline.rename").map(|c| (c.0.as_str(), &c.1)).collect();
        let sketches = steps.len() - solids.len();
        let mut expected = ["timeline.rollback", "timeline.add"].repeat(sketches);
        expected.extend(vec!["timeline.redefine"; solids.len()]);
        expected.extend(["timeline.move_many", "timeline.rollback", "timeline.delete"]);
        let names: Vec<&str> = made.iter().map(|c| c.0).collect();
        assert_eq!(names[..expected.len()], expected, "{what}");
        assert!(names[expected.len()..].iter().all(|c| ["body.rename", "storage.patch"].contains(c)), "{what}: {names:?}");
        let rolled: Vec<Option<u64>> = made.iter().filter(|c| c.0 == "timeline.rollback").map(|c| c.1["feature"].as_u64()).collect();
        let mut back: Vec<Option<u64>> = old.iter().filter(|f| f.0.ends_with("sketch")).map(|f| Some(*f.1)).collect();
        back.sort_by(|a, b| b.cmp(a));
        back.push(None);
        assert_eq!(rolled, back, "{what}");
        let redefined: Vec<u64> = made.iter().filter(|c| c.0 == "timeline.redefine").map(|c| c.1["feature"].as_u64().unwrap()).collect();
        assert!(redefined.is_sorted(), "{what}: {redefined:?}");
        // Every old sketch was asked about, and exactly those were deleted.
        let mut olds: Vec<u64> = back.iter().flatten().copied().collect();
        olds.sort();
        let asked: Vec<u64> = update.iter().filter(|c| c.0 == "timeline.dependents").map(|c| c.1["feature"].as_u64().unwrap()).collect();
        assert_eq!(asked, olds, "{what}");
        let deleted = update.iter().find(|c| c.0 == "timeline.delete").unwrap();
        assert_eq!(deleted.1, json!({"features": olds}), "{what}");
        let moved = update.iter().find(|c| c.0 == "timeline.move_many").unwrap();
        assert_eq!(moved.1["features"], json!(olds), "{what}");

        assert_eq!(order(&design), order_before, "{what}");
        assert!(design.ids().contains(&before) && design.ids().last() == Some(&later), "{what}");
        assert_eq!(design.record(gear)["params"], second, "{what}");
        assert_eq!(design.record(gear)["placement"], placement, "{what}");
        assert_eq!((design.record(other).clone(), design.features(other)), untouched, "{what}: the other gear changed");
        // The names are those of a new gear, or have a number if the other gear has them.
        for (given, want) in design.given(gear).iter().zip(fresh.given(made_id)) {
            assert!(*given == want || *given == format!("{want} (2)"), "{what}: {given} for {want}");
        }
        for (role, id) in &new {
            let given = design.given(gear);
            let name = &design.timeline.iter().find(|f| f["id"] == *id).unwrap()["name"];
            assert!(given.iter().any(|g| name == g), "{what}: the {role} is called {name}");
        }
        // Back to the first values: the same features again, at the same place.
        design.run(entry, with(first.clone(), json!({"gear": gear}))).unwrap();
        assert_eq!(design.record(gear)["params"], first, "{what}");
        assert_eq!(design.record(gear)["placement"], placement, "{what}");
        assert_eq!(links(&design, gear), at_first, "{what}");
        assert!(update.len() < 120, "{what}: {} host calls", update.len());
    }
}

/// A worm's first sketch and its extrude have the same name, which a rename would refuse.
#[test]
fn names_are_the_same_as_for_a_new_gear() {
    for (entry, first, _, _) in forms() {
        let second = with(first.clone(), json!({"module": 3}));
        let (mut design, mut fresh) = (Design::new(), Design::new());
        let gear = design.gear(entry, first.clone());
        design.run(entry, with(second.clone(), json!({"gear": gear}))).unwrap_or_else(|e| panic!("{entry}: {e:?}"));
        let new = fresh.gear(entry, second.clone());
        assert_eq!(design.given(gear), fresh.given(new), "{entry} {first}");
        let names = |design: &Design| design.timeline.iter().map(|f| f["name"].clone()).collect::<Vec<_>>();
        assert_eq!(names(&design), names(&fresh), "{entry} {first}");
        assert_eq!(design.bodies[0]["name"], fresh.bodies[0]["name"], "{entry} {first}");
    }
}

#[test]
fn a_change_of_the_feature_list_is_refused_first() {
    for (entry, first, second, changes) in forms() {
        for (change, field) in changes {
            let mut design = Design::new();
            let gear = design.gear(entry, first.clone());
            let before = (design.timeline.clone(), design.stored.clone());
            // Only from the record: the design isn't even read.
            let (got, reason) = refusal(design.run(entry, with(change.clone(), json!({"gear": gear}))));
            assert!(got == field && reason.ends_with("make a new gear instead and delete this one"), "{entry} {first} -> {change}: {got}: {reason}");
            assert_eq!(design.commands(), ["storage.get"], "{entry}");
            assert_eq!((design.timeline.clone(), design.stored.clone()), before);
            // Also when other values change with it.
            let both = with(with(second.clone(), json!({"gear": gear})), change.clone());
            if change.as_object().unwrap().contains_key(field) {
                assert_eq!(refusal(design.run(entry, both.clone())).0, field, "{entry} {both}");
            }
        }
    }
}

/// Goes through every field of every gear entry in plugin.json: whatever value it gets, an edit
/// either keeps the list of features or is refused on the field that decides the list.
#[test]
fn every_field_keeps_the_feature_list_or_is_refused() {
    let manifest: Value = serde_json::from_str(include_str!("../../first-gear-maker/plugin.json")).unwrap();
    let mut seen = std::collections::BTreeSet::new();
    for entry in ENTRIES {
        let schema = &manifest["runtime"]["entries"].as_array().unwrap().iter().find(|e| e["name"] == entry).unwrap()["input_schema"];
        for (first_entry, first, _, _) in forms() {
            if first_entry != entry {
                continue;
            }
            for (field, property) in schema["properties"].as_object().unwrap() {
                let mut property = property.clone();
                if let Some(shared) = property["$ref"].as_str() {
                    property = with(manifest["$defs"][shared.trim_start_matches("#/$defs/")].clone(), property.clone());
                }
                let values: Vec<Value> = match (property["type"].as_str().unwrap(), property["oneOf"].as_array()) {
                    ("array", _) => vec![json!([[1, 2, 3]])],
                    (_, Some(options)) => options.iter().map(|o| o["const"].clone()).collect(),
                    ("boolean", _) => vec![json!(true), json!(false)],
                    _ if field == edit::GEAR => continue,
                    (kind, _) => {
                        let (low, high) = (property["minimum"].as_f64().unwrap(), property["maximum"].as_f64().unwrap());
                        let default = property["default"].as_f64().unwrap();
                        let mut values = vec![low, high, default];
                        values.extend((1..20).map(|i| low + (high - low) * f64::from(i) / 20.0));
                        values.extend([0.3, 0.6, 0.9, 1.1, 1.2, 1.5, 2.0].map(|k| default * k));
                        values.retain(|v| (low..=high).contains(v));
                        values.into_iter().map(|v| if kind == "integer" { json!(v.round() as i64) } else { json!(v) }).collect()
                    }
                };
                for value in values {
                    let mut design = Design::new();
                    let gear = design.gear(entry, first.clone());
                    let roles = |design: &Design| design.record(gear)["features"].as_array().unwrap().iter().map(|f| f["role"].clone()).collect::<Vec<_>>();
                    let before = (roles(&design), design.stored.clone());
                    let keep = !["position", "axis"].contains(&field.as_str());
                    let mut changed = with(first.clone(), json!({"gear": gear, "keep_placement": keep}));
                    changed[field] = value.clone();
                    // What a new gear with these values would have.
                    let new = Design::new().run(entry, with(changed.clone(), json!({"gear": 0})));
                    let edit = design.run(entry, changed.clone());
                    let what = format!("{entry} {first}, {field} = {value}");
                    match (new, edit) {
                        (Ok(_), Ok(_)) => {
                            let mut fresh = Design::new();
                            let id = fresh.gear(entry, with(changed, json!({"gear": 0})));
                            let fresh: Vec<Value> = fresh.record(id)["features"].as_array().unwrap().iter().map(|f| f["role"].clone()).collect();
                            assert_eq!(roles(&design), fresh, "{what}");
                            assert_eq!(roles(&design), before.0, "{what}");
                        }
                        (Ok(_), Err(Fail::Invalid { field: on, reason })) => {
                            assert!(reason.contains("make a new gear instead"), "{what}: {on}: {reason}");
                            assert_eq!(design.stored, before.1, "{what}");
                            seen.insert((entry, field.clone(), on));
                        }
                        // Not a possible gear at all: the edit says the same.
                        (Err(new), Err(edit)) => assert_eq!(format!("{new:?}"), format!("{edit:?}"), "{what}"),
                        other => panic!("{what}: {other:?}"),
                    }
                }
            }
        }
    }
    // These fields, and no others, can change the list.
    let mut expected = vec![("internal", "tooth_style"), ("rack", "helix_angle"), ("worm", "starts")];
    for entry in ["spur", "helical", "herringbone", "bevel", "worm-wheel"] {
        // Without a bore there is no keyway.
        expected.extend([(entry, "keyway"), (entry, "bore")]);
    }
    let on = |field: &str| if field == "bore" { "keyway" } else { field }.to_owned();
    let expected: std::collections::BTreeSet<_> = expected.into_iter().map(|(entry, field)| (entry, field.to_owned(), on(field))).collect();
    assert_eq!(seen, expected);
}

#[test]
fn another_entry_is_refused_and_the_right_one_is_named() {
    for made_by in ENTRIES {
        let mut design = Design::new();
        let gear = design.gear(made_by, json!({}));
        for entry in ENTRIES.into_iter().filter(|entry| *entry != made_by) {
            let (field, reason) = refusal(design.run(entry, json!({"gear": gear})));
            assert_eq!((field.as_str(), reason), ("gear", format!("gear {gear} was made by `{made_by}`: use that entry to edit it")));
            assert_eq!(design.commands(), ["storage.get"]);
        }
    }
}

/// For every feature of every gear, and for each way it can have been changed: the edit and Edit
/// Gear refuse it before any edit. A changed size alone is no reason to refuse.
#[test]
fn every_feature_of_every_gear_is_checked() {
    for (entry, first, second, _) in forms() {
        let mut made = Design::new();
        let gear = made.gear(entry, first.clone());
        for i in 0..made.timeline.len() {
            let sketch = made.timeline[i]["type"] == "sketch";
            let mut changes: Vec<(String, Value)> = vec![("suppressed".into(), json!(true)), ("deleted".into(), Value::Null)];
            if !sketch {
                changes.push(("/type".into(), json!("shell")));
                for (at, value) in [("operation", json!("surface")), ("targets", json!(["Another"])), ("path", json!(["l9"])), ("path", json!([{"sketch": 1, "curve": "l1"}]))] {
                    changes.push((format!("/definition/{at}"), value));
                }
                // Another sketch at each place that names one, and one more.
                for at in edit::sketch_links(&made.timeline[i]["definition"]).keys() {
                    changes.push((format!("/definition{at}"), json!(99)));
                }
                for (at, value) in [("rails", json!([{"sketch": 99, "curves": ["l1"]}])), ("axis", json!({"sketch": 99, "curve": "l1"}))] {
                    changes.push((format!("/definition/{at}"), value));
                }
            }
            if made.timeline[i]["id"] == gear {
                changes.push(("/definition/body_names".into(), json!(["One", "Two"])));
                changes.push(("/definition/body_names".into(), json!([])));
            }
            for (at, value) in changes {
                let what = format!("{entry} {first}: {} {at} = {value}", made.timeline[i]["name"]);
                let mut design = Design::new();
                assert_eq!(design.gear(entry, first.clone()), gear);
                let says = match at.as_str() {
                    "deleted" => {
                        design.timeline.remove(i);
                        design.marker -= 1;
                        "was deleted"
                    }
                    "suppressed" => {
                        design.timeline[i]["suppressed"] = value;
                        "is suppressed"
                    }
                    _ => {
                        let (parent, key) = at.rsplit_once('/').unwrap();
                        let parent = design.timeline[i].pointer_mut(parent).unwrap();
                        match key.parse::<usize>() {
                            Ok(index) => parent[index] = value,
                            Err(_) => parent[key] = value,
                        }
                        "was changed"
                    }
                };
                let role = made.record(gear)["features"][i]["role"].as_str().unwrap().to_owned();
                let before = (design.timeline.clone(), design.stored.clone());
                let result = design.run(entry, with(second.clone(), json!({"gear": gear})));
                assert!(!design.commands().into_iter().any(edits), "{what}: {:?}", design.commands());
                let (field, reason) = refusal(result);
                assert!(field == "gear" && reason.contains(says) && reason.contains(&format!("its {role} ")), "{what}: {field}: {reason}");
                design.selection = vec![json!({"type": "feature", "id": gear})];
                let (field, again) = refusal(design.run(edit::ENTRY, json!({})));
                assert!(field == "selection" && again == reason && design.forms.is_empty(), "{what}: {field}: {again}");
                assert_eq!((design.timeline.clone(), design.stored.clone()), before, "{what}");
            }
            if !sketch {
                let mut design = Design::new();
                design.gear(entry, first.clone());
                design.timeline[i]["definition"]["size"] = json!("9");
                design.timeline[i]["definition"]["profiles"] = json!({"type": "whole_boundaries"});
                design.run(entry, with(second.clone(), json!({"gear": gear}))).unwrap_or_else(|e| panic!("{entry} {first}: {e:?}"));
            }
        }
    }
}

#[test]
fn every_gear_is_guarded_after_the_change_too() {
    for (entry, first, second, _) in forms() {
        let run = |before: &dyn Fn(&mut Design), on_delete: Option<fn(&mut Design)>| {
            let mut design = Design::new();
            let gear = design.gear(entry, first.clone());
            assert_eq!(design.ids()[0], 1);
            before(&mut design);
            design.on_delete = on_delete;
            let record = design.stored.clone();
            let (_, reason) = refusal(design.run(entry, with(second.clone(), json!({"gear": gear}))));
            assert_eq!(design.stored, record, "{entry} {first}");
            (reason, design)
        };
        let (reason, design) = run(&|d| d.dependents["deleted_with_it"] = json!(["Boss"]), None);
        assert!(reason.contains("is also used by `Boss`"), "{entry} {first}: {reason}");
        assert!(!design.commands().contains(&"timeline.delete"));
        for (says, change) in [
            ("no longer be the one body", (|d| d.bodies.clear()) as fn(&mut Design)),
            // A body left over by the last feature: its join missed, for example.
            ("no longer be the one body", |d| {
                let last = d.timeline.iter().rev().find(|f| f["type"] != "sketch").unwrap()["id"].clone();
                d.bodies.push(json!({"name": "Left over", "feature": last}));
            }),
            ("would break", |d| d.timeline.last_mut().unwrap()["error"] = json!("failed")),
        ] {
            let (reason, _) = run(&|_| {}, Some(change));
            assert!(reason.contains(says) && reason.ends_with("(nothing was changed)"), "{entry} {first}: {reason}");
        }
        let (reason, _) = run(
            &|d| {
                d.add("Later");
            },
            Some(|d| d.timeline.last_mut().unwrap()["warning"] = json!("removes nothing")),
        );
        assert!(reason.contains("would break `Later` (removes nothing)"), "{entry} {first}: {reason}");
    }
}

#[test]
fn edit_gear_opens_the_form_of_every_type() {
    let manifest: Value = serde_json::from_str(include_str!("../../first-gear-maker/plugin.json")).unwrap();
    let mut design = Design::new();
    let mut gears = Vec::new();
    for (entry, first, _, _) in forms() {
        // Values a preset or a condition of the dialog replaces or hides are kept as they were sent.
        let sent = with(first, json!({"preset": "printing", "backlash": 0.7, "axis": [[0, 1, 0]], "flip_axis": true}));
        gears.push((entry, sent.clone(), design.gear(entry, sent)));
    }
    for (entry, sent, gear) in gears {
        let mut form = with(sent, json!({"gear": gear, "keep_placement": true}));
        form.as_object_mut().unwrap().remove("axis");
        let body = design.record(gear)["body"].clone();
        let mut picks: Vec<Value> = design.features(gear).values().map(|id| json!({"type": "feature", "id": id})).collect();
        picks.push(json!({"type": "body", "name": body, "feature": {"id": gear}}));
        picks.push(json!({"type": "face", "body": body, "index": 3}));
        for pick in picks {
            design.selection = vec![pick.clone()];
            design.forms.clear();
            design.run(edit::ENTRY, json!({})).unwrap_or_else(|e| panic!("{entry} {pick}: {e:?}"));
            assert_eq!(design.forms, [(entry.to_owned(), form.clone())], "{pick}");
        }
        // Every value is of a field that the form has.
        let schema = &manifest["runtime"]["entries"].as_array().unwrap().iter().find(|e| e["name"] == entry).unwrap()["input_schema"];
        for key in form.as_object().unwrap().keys() {
            assert!(schema["properties"].get(key).is_some(), "{entry} has no field {key}");
        }
        // What Apply then runs.
        assert_eq!(design.run(entry, form).unwrap()["edited"], true);
    }
}

/// SolidCraft allows an entry that is no job 256 host calls: the commands, the progress reports
/// and the logs. Asking whether the run was cancelled (lib.rs) is not counted.
#[test]
fn an_edit_stays_far_below_the_limit_of_host_calls() {
    let mut most = (0, String::new());
    for (entry, first, _, _) in forms() {
        let mut design = Design::new();
        let gear = design.gear(entry, first.clone());
        (design.reports, design.logs) = (0, Vec::new());
        // Another module, so everything is renamed too.
        design.run(entry, with(first.clone(), json!({"module": 3, "gear": gear}))).unwrap_or_else(|e| panic!("{entry} {first}: {e:?}"));
        let calls = design.calls.len() + design.reports + design.logs.len();
        println!("{entry} {first}: {calls} host calls");
        most = most.max((calls, format!("{entry} {first}")));
    }
    assert!(most.0 < 100 && most.1.starts_with("worm {") && most.1.contains("\"starts\":8"), "{most:?}");
}

#[test]
fn a_link_is_found_wherever_a_definition_can_have_one() {
    let definition = json!({
        "sketch": 1, "path_sketch": 2, "path": ["l1", {"sketch": 3, "curve": "l2"}], "rails": [{"sketch": 4, "curves": ["l1"]}],
        "sections": [{"sketch": 5, "profiles": {"type": "all"}}, {"face": [0, 0, 0]}, {"sketch": 6, "point": "p1"}],
        "axis": {"type": "line", "sketch": 7, "curve": "l1"}, "axis_ref": {"type": "sketch_axis", "axis": "y"}, "operation": "cut"
    });
    let links: Vec<(String, Value)> = edit::sketch_links(&definition).into_iter().collect();
    let want = [("/axis/sketch", 7), ("/path/1/sketch", 3), ("/path_sketch", 2), ("/rails/0/sketch", 4), ("/sections/0/sketch", 5),
                ("/sections/2/sketch", 6), ("/sketch", 1)];
    assert_eq!(links, want.map(|(at, id)| (at.to_owned(), json!(id))));
    assert!(edit::sketch_links(&json!({"sketch": null, "name": "sketch"})).is_empty());
}
