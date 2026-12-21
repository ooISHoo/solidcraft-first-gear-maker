//! The center distance calculator filled from a picked gear: Gear 1 and Gear 2 take a body or a
//! face of a gear made by the plugin, and the hook fills that member's values (doc/09).

mod common;

use common::Design;
use first_gear_maker::center::{self, calculate, dialog_patch, PICKS};
use first_gear_maker::edit::NEWER;
use first_gear_maker::gears::dialog_hook;
use first_gear_maker::last;
use serde_json::{json, Value};

/// Makes a gear and returns the name of its body.
fn make(design: &mut Design, entry: &str, params: Value) -> String {
    design.gear(entry, params);
    design.bodies.last().unwrap()["name"].as_str().unwrap().to_owned()
}

/// A body as a selection field sends it.
fn body(name: &str) -> Value {
    json!([{"type": "body", "name": name}])
}

/// The hook's reply, with the host calls cleared first.
fn hook(design: &mut Design, values: Value) -> Value {
    design.calls.clear();
    dialog_hook(design, center::ENTRY, &values)
}

/// The fills of a reply: every field with a `value` that isn't a result row.
fn fills(reply: &Value) -> Value {
    let mut out = json!({});
    for (k, v) in reply.as_object().unwrap() {
        if !center::RESULT_ROWS.contains(&k.as_str()) && v.get("value").is_some() {
            out[k] = v["value"].clone();
        }
    }
    out
}

fn hint<'r>(reply: &'r Value, field: &str) -> &'r str {
    reply[field]["hint"].as_str().unwrap_or("")
}

/// The values the dialog shows once the fills apply.
fn filled(values: &Value, reply: &Value) -> Value {
    let mut v = values.clone();
    for (k, x) in fills(reply).as_object().unwrap() {
        v[k] = x.clone();
    }
    v
}

#[test]
fn no_pick_reads_nothing_and_replies_as_before() {
    let mut design = Design::new();
    make(&mut design, "spur", json!({}));
    for values in [json!({}), json!(null), json!({"pair": "rack", "teeth_1": 12}), json!({"gear_1": [], "gear_2": []}), json!({"module": "two"})] {
        let reply = hook(&mut design, values.clone());
        assert!(design.calls.is_empty(), "{values}: {:?}", design.commands());
        assert_eq!(reply, dialog_patch(&values), "{values}");
    }
}

#[test]
fn a_picked_spur_fills_gear_1() {
    let mut design = Design::new();
    let name = make(&mut design, "spur", json!({"module": 1.5, "teeth": 25, "profile_shift": 0.3, "pressure_angle": 22.5}));
    let values = json!({"gear_1": body(&name)});
    let reply = hook(&mut design, values.clone());
    assert_eq!(fills(&reply), json!({"pair": "external", "module": 1.5, "teeth_1": 25, "profile_shift_1": 0.3, "pressure_angle": 22.5, "helix_angle": 0}));
    assert!(hint(&reply, "gear_1").starts_with("Filled in from the spur gear"), "{reply}");
    // Only reads: the plugin's data and the bodies (a picked body names no feature).
    assert_eq!(design.commands(), ["storage.get", "document.inspect"]);
    assert_eq!(design.calls[1].1, json!({"timeline": false, "bodies": true}));
    // The result rows already use the filled values.
    let rows = dialog_patch(&filled(&values, &reply));
    for row in center::RESULT_ROWS {
        assert_eq!(reply[row], rows[row], "{row}");
    }
    // Every fill fits its field.
    let props = last::properties(center::ENTRY).unwrap();
    for (k, v) in fills(&reply).as_object().unwrap() {
        assert!(last::fits(&props[k], v), "{k} = {v}");
    }
    // The same gear in Gear 2 fills gear 2.
    let reply = hook(&mut design, json!({"gear_2": body(&name)}));
    assert_eq!(fills(&reply)["teeth_2"], 25);
    assert_eq!(fills(&reply)["profile_shift_2"], 0.3);
    assert!(fills(&reply).get("teeth_1").is_none());
}

#[test]
fn a_picked_face_or_a_selected_body_works_too() {
    let mut design = Design::new();
    let name = make(&mut design, "spur", json!({"teeth": 31}));
    let face = json!([{"type": "face", "body": name, "index": 3, "point": [1.0, 2.0, 3.0]}]);
    let reply = hook(&mut design, json!({"gear_1": face}));
    assert_eq!(fills(&reply)["teeth_1"], 31);
    // A body that names its feature (as `selection.get` gives it) needs no look-up.
    let id = design.bodies.last().unwrap()["feature"].clone();
    let reply = hook(&mut design, json!({"gear_1": [{"type": "body", "name": name, "feature": {"id": id}}]}));
    assert_eq!(fills(&reply)["teeth_1"], 31);
    assert_eq!(design.commands(), ["storage.get"]);
}

#[test]
fn a_herringbone_fills_its_helix_angle() {
    let mut design = Design::new();
    // Left out: the record has no helix angle, so the schema's default (30) is what was built.
    let name = make(&mut design, "herringbone", json!({"teeth": 18}));
    let reply = hook(&mut design, json!({"gear_1": body(&name)}));
    assert_eq!(fills(&reply)["helix_angle"], 30);
    let name = make(&mut design, "herringbone", json!({"teeth": 18, "helix_angle": 25}));
    let reply = hook(&mut design, json!({"gear_1": body(&name)}));
    assert_eq!(fills(&reply)["helix_angle"], 25);
    assert_eq!(fills(&reply)["pair"], "external");
}

#[test]
fn an_internal_gear_is_gear_2_of_an_internal_pair() {
    let mut design = Design::new();
    let ring = make(&mut design, "internal", json!({"teeth": 60, "tooth_style": "helical", "helix_angle": 15, "profile_shift": 0.1}));
    let pinion = make(&mut design, "helical", json!({"teeth": 20, "helix_angle": 15}));
    // Picked into Gear 1, the ring still becomes gear 2.
    let reply = hook(&mut design, json!({"gear_1": body(&ring), "gear_2": body(&pinion)}));
    let f = fills(&reply);
    assert_eq!(f["pair"], "internal");
    assert_eq!(f["teeth_2"], 60);
    assert_eq!(f["profile_shift_2"], 0.1);
    assert_eq!(f["teeth_1"], 20);
    assert_eq!(f["helix_angle"], 15);
    assert!(!hint(&reply, "gear_2").contains("hand"), "{reply}");
    // Standard center distance (60 - 20) x 2 / cos 15 deg / 2.
    assert!(reply["result_standard"]["value"].as_str().unwrap().starts_with("41.411"), "{reply}");
    // A straight ring gear has no helix, whatever its record holds.
    let straight = make(&mut design, "internal", json!({"teeth": 50, "tooth_style": "straight", "helix_angle": 25}));
    let reply = hook(&mut design, json!({"gear_2": body(&straight)}));
    assert_eq!(fills(&reply)["helix_angle"], 0);
    assert_eq!(fills(&reply)["pair"], "internal");
}

#[test]
fn mismatched_gears_get_a_hint() {
    let mut design = Design::new();
    let a = make(&mut design, "spur", json!({"module": 2}));
    let b = make(&mut design, "spur", json!({"module": 3, "pressure_angle": 25}));
    let reply = hook(&mut design, json!({"gear_1": body(&a), "gear_2": body(&b)}));
    let text = hint(&reply, "gear_2");
    assert!(text.contains("module, pressure angle"), "{text}");
    // Gear 1's values are used.
    assert_eq!(fills(&reply)["module"], 2);
    // Two helical gears of the same hand don't mesh on parallel axes.
    let r1 = make(&mut design, "helical", json!({"hand": "right"}));
    let r2 = make(&mut design, "helical", json!({"hand": "right"}));
    let l = make(&mut design, "helical", json!({"hand": "left"}));
    let reply = hook(&mut design, json!({"gear_1": body(&r1), "gear_2": body(&r2)}));
    assert!(hint(&reply, "gear_2").contains("opposite hands"), "{reply}");
    let reply = hook(&mut design, json!({"gear_1": body(&r1), "gear_2": body(&l)}));
    assert!(!hint(&reply, "gear_2").contains("hand"), "{reply}");
    assert!(!hint(&reply, "gear_2").contains("differ"), "{reply}");
    // Gears that make no pair: the second is left out.
    let rack = make(&mut design, "rack", json!({}));
    let ring = make(&mut design, "internal", json!({}));
    let reply = hook(&mut design, json!({"gear_1": body(&rack), "gear_2": body(&ring)}));
    assert!(hint(&reply, "gear_2").contains("can't mesh"), "{reply}");
    assert_eq!(fills(&reply)["pair"], "rack");
}

#[test]
fn a_rack_fills_the_rack_fields() {
    let mut design = Design::new();
    let rack = make(&mut design, "rack", json!({"module": 1.5, "base_height": 8, "preset": "printing", "dedendum": 1.25, "helix_angle": 10}));
    let pinion = make(&mut design, "helical", json!({"module": 1.5, "teeth": 16, "helix_angle": 10, "hand": "left"}));
    let reply = hook(&mut design, json!({"gear_1": body(&rack), "gear_2": body(&pinion)}));
    let f = fills(&reply);
    assert_eq!(f["pair"], "rack");
    assert_eq!(f["rack_base_height"], 8);
    // The printing preset built it with its own dedendum.
    assert_eq!(f["rack_dedendum"], 1.35);
    assert_eq!(f["teeth_1"], 16);
    assert_eq!(f["helix_angle"], 10);
    assert!(f.get("teeth_2").is_none());
}

#[test]
fn a_worm_and_its_wheel_fill_the_worm_pair() {
    let mut design = Design::new();
    let worm = make(&mut design, "worm", json!({"module": 1.5, "starts": 2, "diameter_factor": 12}));
    let wheel = make(&mut design, "worm-wheel", json!({"module": 1.5, "starts": 2, "diameter_factor": 12, "teeth": 36}));
    let reply = hook(&mut design, json!({"gear_1": body(&wheel), "gear_2": body(&worm)}));
    let f = fills(&reply);
    assert_eq!(f, json!({"pair": "worm", "module": 1.5, "starts": 2, "diameter_factor": 12, "teeth_2": 36}));
    assert!(!hint(&reply, "gear_2").contains("differ"), "{reply}");
    assert_eq!(reply["result_center_distance"]["value"], "36 mm");
    // A wheel alone gives its worm's numbers too.
    let reply = hook(&mut design, json!({"gear_1": body(&wheel)}));
    assert_eq!(fills(&reply)["starts"], 2);
    // A worm for another wheel.
    let other = make(&mut design, "worm", json!({"module": 1.5, "starts": 1, "hand": "left"}));
    let reply = hook(&mut design, json!({"gear_1": body(&other), "gear_2": body(&wheel)}));
    assert!(hint(&reply, "gear_2").contains("starts"), "{reply}");
    assert!(hint(&reply, "gear_2").contains("same hand"), "{reply}");
}

#[test]
fn other_bodies_and_bevel_gears_fill_nothing() {
    let mut design = Design::new();
    let feature = design.add("Box");
    design.bodies.push(json!({"name": "Box", "feature": feature}));
    let bevel = make(&mut design, "bevel", json!({}));
    for (values, field, words) in [
        (json!({"gear_1": body("Box")}), "gear_1", "Not a gear made by First Gear Maker"),
        (json!({"gear_2": body("Nowhere")}), "gear_2", "Not a gear made by First Gear Maker"),
        (json!({"gear_1": body(&bevel)}), "gear_1", "bevel"),
    ] {
        let reply = hook(&mut design, values.clone());
        assert!(hint(&reply, field).contains(words), "{values}: {reply}");
        assert_eq!(fills(&reply), json!({}), "{values}");
        for row in center::RESULT_ROWS {
            assert_eq!(reply[row], dialog_patch(&values)[row]);
        }
    }
}

#[test]
fn newer_data_fills_nothing() {
    let mut design = Design::new();
    let name = make(&mut design, "spur", json!({}));
    design.stored["format"] = json!(2);
    design.stored["read_only"] = json!(true);
    let reply = hook(&mut design, json!({"gear_1": body(&name)}));
    assert_eq!(fills(&reply), json!({}));
    assert!(hint(&reply, "gear_1").contains(NEWER), "{reply}");
}

#[test]
fn edited_or_passed_values_win() {
    let mut design = Design::new();
    let name = make(&mut design, "spur", json!({"teeth": 25}));
    // A value that is no longer the schema default was edited (or passed by a script): the app
    // keeps it, and the result rows use it.
    let reply = hook(&mut design, json!({"gear_1": body(&name), "teeth_1": 30, "teeth_2": 40}));
    assert_eq!(reply["result_center_distance"]["value"], "70 mm");
    assert_eq!(fills(&reply)["teeth_1"], 25, "still offered; the app drops it");
}

#[test]
fn the_entry_ignores_the_picks() {
    for params in [json!({"teeth_1": 17}), json!({"pair": "rack"}), json!({"pair": "worm", "starts": 3})] {
        let mut with = params.clone();
        for f in PICKS {
            with[f] = body("Body1");
        }
        assert_eq!(calculate(&with).unwrap(), calculate(&params).unwrap());
    }
}
