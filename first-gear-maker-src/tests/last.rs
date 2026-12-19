//! "Start from: Last used": what a gear entry keeps in the user's settings, and what the dialog
//! hook makes of it. The hook's reply is checked the way SolidCraft checks it: existing properties,
//! the accepted patch keys, defaults inside the field's schema.

mod common;

use common::Design;
use first_gear_maker::gears::{dialog, dialog_hook, dialog_with, ENTRIES};
use first_gear_maker::last::{self, properties};
use first_gear_maker::presets::{self, dialog_patch, Preset};
use serde_json::{json, Map, Value};

const PATCH_KEYS: [&str; 6] = ["visible", "enabled", "choices", "default", "value", "hint"];

fn manifest() -> Value {
    serde_json::from_str(include_str!("../../first-gear-maker/plugin.json")).unwrap()
}

/// What SolidCraft sends for an untouched dialog: every field at its schema default (the picks
/// empty), with `start_from` as given.
fn untouched(entry: &str, start_from: &str) -> Value {
    let mut values = Map::new();
    for (k, p) in properties(entry).unwrap() {
        if let Some(d) = p.get("default") {
            values.insert(k, d.clone());
        }
    }
    values.insert(last::FIELD.into(), json!(start_from));
    Value::Object(values)
}

/// SolidCraft refuses a whole reply if one patch is wrong: check every one.
fn check_reply(entry: &str, reply: &Value) {
    let props = properties(entry).unwrap();
    for (key, patch) in reply.as_object().unwrap() {
        let property = props.get(key).unwrap_or_else(|| panic!("{entry}: the reply names `{key}`, which is no field"));
        for (k, v) in patch.as_object().unwrap_or_else(|| panic!("{entry}.{key}: {patch}")) {
            assert!(PATCH_KEYS.contains(&k.as_str()), "{entry}.{key}: `{k}`");
            if k == "default" || k == "value" {
                assert!(last::fits(property, v), "{entry}.{key}: {v} does not fit {property}");
            }
        }
    }
}

fn saved(design: &Design, entry: &str) -> Value {
    serde_json::from_str(design.user.get(&last::key(entry)).unwrap_or_else(|| panic!("{entry}: nothing kept"))).unwrap()
}

// -------------------------------------------------------------------------------------------------
// The manifest

#[test]
fn every_gear_dialog_starts_with_start_from() {
    let m = manifest();
    assert!(m["capabilities"].as_array().unwrap().contains(&json!("user-storage@0.1")));
    assert_eq!(m["min_host_version"], "0.53.0");
    let def = &m["$defs"][last::FIELD];
    assert_eq!((&def["type"], &def["title"], &def["default"]), (&json!("string"), &json!("Start from"), &json!("defaults")));
    let consts: Vec<&str> = def["oneOf"].as_array().unwrap().iter().map(|o| o["const"].as_str().unwrap()).collect();
    assert_eq!(consts, last::CHOICES);
    let titles: Vec<&str> = def["oneOf"].as_array().unwrap().iter().map(|o| o["title"].as_str().unwrap()).collect();
    assert_eq!(titles, ["Defaults", "Last used"]);
    let description = def["description"].as_str().unwrap();
    assert!(description.contains("Only for the dialog") && description.contains("scripts"), "{description}");
    // No heading and no condition: it is always there (the hook hides it only while editing).
    for k in ["x-solidcraft-section", "x-solidcraft-visible-when", "x-solidcraft-enabled-when", "x-solidcraft-defaults"] {
        assert!(def.get(k).is_none(), "{k}");
    }
    // First in declared order; serde_json sorts keys, so this reads the text.
    let text = include_str!("../../first-gear-maker/plugin.json");
    assert_eq!(text.matches(r##""properties":{"start_from":{"$ref":"#/$defs/start_from"},"##).count(), ENTRIES.len());
    assert_eq!(text.matches(r##""start_from":{"$ref""##).count(), ENTRIES.len());
    for entry in ["edit-gear", "center-distance"] {
        assert!(!properties(entry).unwrap().contains_key(last::FIELD), "{entry}");
    }
}

// -------------------------------------------------------------------------------------------------
// Saving

#[test]
fn a_successful_run_keeps_its_values_without_the_picks_and_the_editing_fields() {
    for entry in ENTRIES {
        let mut design = Design::new();
        let params = json!({"start_from": "last", "position": [], "axis": [], "gear": 0, "keep_placement": true, "module": 3, "axis_default": "y", "flip_axis": true, "bore": null});
        design.run(entry, params).unwrap_or_else(|e| panic!("{entry}: {e:?}"));
        assert_eq!(saved(&design, entry), json!({"module": 3, "axis_default": "y", "flip_axis": true}), "{entry}");
        assert_eq!(design.user.len(), 1, "{entry}: one key per entry");
        // The gear's own record doesn't keep `start_from` either.
        let gear = design.stored["document"]["gears"].as_object().unwrap().values().next().unwrap().clone();
        assert!(gear["params"].get(last::FIELD).is_none(), "{entry}: {gear}");
    }
}

#[test]
fn a_recommended_preset_keeps_the_values_the_gear_was_built_with() {
    for entry in ENTRIES {
        let mut design = Design::new();
        design.run(entry, json!({"module": 3, "preset": "printing", "backlash": 1.5})).unwrap();
        let rec = presets::recommended(Preset::Printing, 3.0).unwrap();
        let mut want = json!({"module": 3, "preset": "printing"});
        for f in presets::governed(entry) {
            want[*f] = json!(rec.get(f).unwrap());
        }
        assert_eq!(saved(&design, entry), want, "{entry}");
    }
}

#[test]
fn an_edit_keeps_its_values_too_and_each_run_replaces_them() {
    let mut design = Design::new();
    let gear = design.spur(json!({"teeth": 24, "bore": 8}));
    assert_eq!(saved(&design, "spur"), json!({"teeth": 24, "bore": 8}));
    design.run("spur", json!({"gear": gear, "keep_placement": true, "teeth": 30, "bore": 8})).unwrap();
    assert_eq!(saved(&design, "spur"), json!({"teeth": 30, "bore": 8}));
    // Another type keeps its own.
    design.run("rack", json!({"teeth": 12})).unwrap();
    assert_eq!(saved(&design, "spur"), json!({"teeth": 30, "bore": 8}));
    assert_eq!(saved(&design, "rack"), json!({"teeth": 12}));
}

#[test]
fn a_failed_run_keeps_nothing_and_other_entries_keep_nothing() {
    let mut design = Design::new();
    assert!(design.run("spur", json!({"teeth": 500})).is_err());
    assert!(design.run("spur", json!({"start_from": "previous"})).is_err());
    design.run("center-distance", json!({})).unwrap();
    assert!(design.run("edit-gear", json!({})).is_err(), "nothing is selected");
    assert!(design.user.is_empty(), "{:?}", design.user);
}

#[test]
fn a_bad_start_from_names_its_field() {
    let mut design = Design::new();
    for bad in [json!("previous"), json!(1)] {
        match design.run("spur", json!({"start_from": bad})) {
            Err(first_gear_maker::gears::Fail::Invalid { field, .. }) => assert_eq!(field, last::FIELD),
            other => panic!("{other:?}"),
        }
    }
    for good in [json!("defaults"), json!("last"), Value::Null] {
        design.run("spur", json!({"start_from": good})).unwrap();
    }
}

#[test]
fn a_refused_write_does_not_fail_the_gear() {
    let mut design = Design::new();
    design.user_refuses = true;
    let result = design.run("spur", json!({"teeth": 30})).unwrap();
    assert_eq!(result["teeth"], 30);
    assert!(design.user.is_empty());
    assert!(design.logs.iter().any(|l| l.starts_with("The values were not kept for Start from")), "{:?}", design.logs);
}

// -------------------------------------------------------------------------------------------------
// The dialog hook

#[test]
fn defaults_read_nothing() {
    for entry in ENTRIES {
        let mut design = Design::new();
        design.user.insert(last::key(entry), json!({"module": 3}).to_string());
        // As the dialog sends it, as a script that leaves the key out gets it, and with no values.
        for values in [untouched(entry, "defaults"), json!({"module": 2}), json!({}), Value::Null] {
            let reply = dialog_hook(&mut design, entry, &values);
            assert_eq!(reply, dialog(entry, &values), "{entry} {values}");
            assert!(reply.get(last::FIELD).is_none(), "{entry}: {reply}");
        }
        assert!(design.user_reads.is_empty(), "{entry}: {:?}", design.user_reads);
    }
    // Entries without the field never read.
    let mut design = Design::new();
    for entry in ["center-distance", "edit-gear", "nope"] {
        dialog_hook(&mut design, entry, &json!({"start_from": "last"}));
    }
    assert!(design.user_reads.is_empty());
}

#[test]
fn last_used_fills_the_dialog_with_what_the_entry_kept() {
    for entry in ENTRIES {
        let mut design = Design::new();
        let made = json!({"module": 3, "preset": "machining", "flip_axis": true, "axis_default": "x", "pressure_angle": 25});
        design.run(entry, made.clone()).unwrap();
        let kept = saved(&design, entry);
        let values = untouched(entry, "last");
        let reply = dialog_hook(&mut design, entry, &values);
        assert_eq!(design.user_reads, [last::key(entry)], "{entry}");
        check_reply(entry, &reply);
        // Every kept value comes back as the field's default, and nothing else does.
        let defaults: Map<String, Value> =
            reply.as_object().unwrap().iter().filter_map(|(k, p)| p.get("default").map(|d| (k.clone(), d.clone()))).collect();
        assert_eq!(Value::Object(defaults), kept, "{entry}");
        // The preset part follows the kept preset and module, and the other parts stay.
        let shown = last::view(entry, &values, kept.as_object().unwrap());
        let presets = dialog_patch(entry, &shown);
        assert!(presets["preset"]["hint"].as_str().unwrap().contains("at module 3, recommended for machining"), "{entry}: {presets}");
        for (key, patch) in presets.as_object().unwrap() {
            for (k, v) in patch.as_object().unwrap() {
                assert_eq!(&reply[key][k], v, "{entry}.{key}.{k}");
            }
        }
        for f in presets::governed(entry) {
            assert_eq!(reply[*f]["visible"], false, "{entry}.{f}: {reply}");
        }
        assert_eq!(reply["gear"], json!({"visible": false}));
        assert_eq!(reply["keep_placement"], json!({"visible": false}));
        assert!(reply.get(last::FIELD).is_none(), "{entry}: shown, and no patch");
    }
}

#[test]
fn an_untouched_dialog_filled_from_last_used_makes_the_same_gear() {
    // What the dialog then sends: the defaults the hook replied, the rest as it was.
    for entry in ENTRIES {
        let mut design = Design::new();
        // As SolidCraft sends it: the schema defaults filled in (the code's own defaults differ for
        // a few fields, such as the bore).
        let mut made = untouched(entry, "defaults");
        for (k, v) in json!({"module": 2.5, "preset": "custom", "backlash": 0.1, "pressure_angle": 22.5, "hand": "left", "axis_default": "y"}).as_object().unwrap() {
            if made.get(k).is_some() {
                made[k] = v.clone();
            }
        }
        let first = design.run(entry, made).unwrap();
        let values = untouched(entry, "last");
        let reply = dialog_hook(&mut design, entry, &values);
        let mut sent = values.clone();
        for (k, p) in reply.as_object().unwrap() {
            if let Some(d) = p.get("default") {
                sent[k] = d.clone();
            }
        }
        let mut second = design.run(entry, sent).unwrap();
        // The same result, but for the new gear's number and its body's name ("... (2)").
        let mut first = first;
        for result in [&mut first, &mut second] {
            let obj = result.as_object_mut().unwrap();
            assert!(obj.remove("gear").is_some() && obj.remove("body").is_some());
        }
        assert_eq!(first, second, "{entry}");
    }
}

#[test]
fn values_that_no_longer_fit_are_left_out_quietly() {
    let entry = "spur";
    let mut design = Design::new();
    let stored = json!({
        "module": 500, "teeth": 20.5, "width": "10", "preset": "fast", "hand": "left", "unknown": 1,
        "gear": 5, "keep_placement": false, "position": [[1, 2, 3]], "axis": [], "start_from": "last",
        "keyway": true, "profile_shift": 0.5
    });
    design.user.insert(last::key(entry), stored.to_string());
    let values = untouched(entry, "last");
    let reply = dialog_hook(&mut design, entry, &values);
    check_reply(entry, &reply);
    let defaults: Vec<&String> = reply.as_object().unwrap().iter().filter(|(_, p)| p.get("default").is_some()).map(|(k, _)| k).collect();
    assert_eq!(defaults, ["keyway", "profile_shift"]);
    assert_eq!(reply["gear"], json!({"visible": false}), "the editing part stays");
    // Unreadable or not an object: as Defaults.
    for text in ["not JSON", "[1, 2]", "null", "{}", "\"spur\""] {
        design.user.insert(last::key(entry), text.to_owned());
        assert_eq!(dialog_hook(&mut design, entry, &values), dialog(entry, &values), "{text}");
    }
    // Nothing kept yet.
    design.user.clear();
    assert_eq!(dialog_hook(&mut design, entry, &values), dialog(entry, &values));
}

#[test]
fn editing_a_gear_reads_nothing_and_hides_start_from() {
    for entry in ENTRIES {
        let mut design = Design::new();
        design.user.insert(last::key(entry), json!({"module": 3, "preset": "machining"}).to_string());
        for gear in [json!(2), json!(2.0)] {
            let mut values = untouched(entry, "last");
            values["gear"] = gear;
            let reply = dialog_hook(&mut design, entry, &values);
            assert_eq!(reply[last::FIELD], json!({"visible": false}), "{entry}");
            assert!(reply.as_object().unwrap().values().all(|p| p.get("default").is_none()), "{entry}: {reply}");
            check_reply(entry, &reply);
            // With "defaults" (Edit Gear's form leaves it at its default), the same.
            values[last::FIELD] = json!("defaults");
            assert_eq!(dialog_hook(&mut design, entry, &values)[last::FIELD], json!({"visible": false}));
            // Even with saved values handed in.
            assert_eq!(dialog_with(entry, &values, Some(&json!({"module": 3})))[last::FIELD], json!({"visible": false}));
            assert!(dialog_with(entry, &values, Some(&json!({"module": 3})))["module"].is_null());
        }
        assert!(design.user_reads.is_empty(), "{entry}");
        // A new gear: `start_from` is shown (no patch).
        assert!(dialog(entry, &json!({"gear": 0})).get(last::FIELD).is_none());
    }
}

#[test]
fn the_preset_part_uses_what_the_dialog_will_show() {
    let saved = json!({"module": 5, "preset": "printing", "backlash": 0.2});
    let reply = |values: Value| dialog_with("spur", &values, Some(&saved));
    let base = untouched("spur", "last");
    // Untouched: the kept preset and module.
    let r = reply(base.clone());
    assert!(r["preset"]["hint"].as_str().unwrap().ends_with("at module 5, recommended for 3D printing"), "{r}");
    assert_eq!(r["preset"]["default"], "printing");
    assert_eq!(r["backlash"], json!({"visible": false, "default": 0.2}));
    // A module the user typed (not the schema default) is kept by the app, and by the hint.
    let mut edited = base.clone();
    edited["module"] = json!(7);
    let r = reply(edited);
    assert!(r["preset"]["hint"].as_str().unwrap().contains("at module 7,"), "{r}");
    assert_eq!(r["module"], json!({"default": 5}), "offered all the same; the app keeps the typed value");
    // A preset the user chose: its part, with the kept preset only as the (ignored) default.
    let mut edited = base.clone();
    edited["preset"] = json!("machining");
    let r = reply(edited);
    assert!(r["preset"]["hint"].as_str().unwrap().ends_with("at module 5, recommended for machining"), "{r}");
    // Kept as Manual: the fields are shown, with their kept values.
    let r = dialog_with("spur", &base, Some(&json!({"preset": "custom", "backlash": 0.3, "addendum": 0.9})));
    assert_eq!(r["backlash"], json!({"visible": true, "default": 0.3}));
    assert_eq!(r["addendum"], json!({"visible": true, "default": 0.9}));
    assert_eq!(r["dedendum"], json!({"visible": true}));
    check_reply("spur", &r);
}

#[test]
fn a_script_that_asks_for_last_used_gets_it_only_for_the_keys_it_leaves_out() {
    // `plugin.run` and MCP: the caller's keys are kept by the app; the hook offers the rest.
    let mut design = Design::new();
    design.run("helical", json!({"module": 3, "teeth": 31, "helix_angle": 15})).unwrap();
    let mut values = untouched("helical", "last");
    values["teeth"] = json!(40);
    let reply = dialog_hook(&mut design, "helical", &values);
    assert_eq!(reply["module"]["default"], 3);
    assert_eq!(reply["helix_angle"]["default"], 15);
    assert_eq!(reply["teeth"]["default"], 31, "offered, but the app keeps the caller's 40");
}

#[test]
fn the_view_replaces_only_untouched_values() {
    let saved: Map<String, Value> = json!({"module": 3, "teeth": 30, "hand": "left"}).as_object().unwrap().clone();
    let view = last::view("helical", &json!({"module": 2.0, "teeth": 25}), &saved);
    assert_eq!(view, json!({"module": 3, "teeth": 25, "hand": "left"}));
    assert_eq!(last::view("helical", &json!({"module": 2}), &Map::new()), json!({"module": 2}));
}

#[test]
fn fits_follows_the_schema() {
    let props = properties("internal").unwrap();
    let ok = |k: &str, v: Value| last::fits(&props[k], &v);
    assert!(ok("module", json!(0.05)) && ok("module", json!(100)) && !ok("module", json!(100.5)) && !ok("module", json!("2")));
    assert!(ok("teeth", json!(12)) && !ok("teeth", json!(11)) && !ok("teeth", json!(20.5)));
    assert!(ok("tooth_style", json!("helical")) && !ok("tooth_style", json!("spur")));
    assert!(ok("flip_axis", json!(false)) && !ok("flip_axis", json!(0)));
    assert!(!ok("position", json!([])));
    assert!(ok("helix_angle", json!(20)), "a field a condition may hide is still offered; the app drops it while hidden");
}
