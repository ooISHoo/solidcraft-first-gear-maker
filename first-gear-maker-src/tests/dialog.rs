//! The dialog hook's reply ("Recommended values"), checked against plugin.json the way SolidCraft
//! checks it: existing properties only, the accepted patch keys only, values inside the field's
//! schema, hints of printable text up to 1024 bytes.

use first_gear_maker::gears::ENTRIES;
use first_gear_maker::presets::{self, dialog_patch, Preset};
use serde_json::{json, Value};

const PATCH_KEYS: [&str; 6] = ["visible", "enabled", "choices", "default", "value", "hint"];
const MODULES: [f64; 6] = [0.05, 0.3, 1.0, 2.0, 7.5, 100.0];

fn manifest() -> Value {
    serde_json::from_str(include_str!("../../first-gear-maker/plugin.json")).unwrap()
}

/// An entry's properties with every `$ref` resolved (a key beside a `$ref` wins).
fn properties(m: &Value, entry: &str) -> Vec<(String, Value)> {
    let e = m["runtime"]["entries"].as_array().unwrap().iter().find(|e| e["name"] == entry).unwrap();
    e["input_schema"]["properties"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| {
            let mut field = match v.get("$ref").and_then(Value::as_str) {
                Some(r) => m["$defs"][r.trim_start_matches("#/$defs/")].clone(),
                None => v.clone(),
            };
            for (kk, vv) in v.as_object().unwrap() {
                if kk != "$ref" {
                    field[kk] = vv.clone();
                }
            }
            (k.clone(), field)
        })
        .collect()
}

fn check_hint(entry: &str, field: &str, hint: &Value) -> String {
    let h = hint.as_str().unwrap_or_else(|| panic!("{entry}.{field}: the hint is not text"));
    assert!(!h.is_empty() && h.len() <= 1024, "{entry}.{field}: {} bytes of hint", h.len());
    assert!(h.chars().all(|c| c.is_ascii_graphic() || c == ' '), "{entry}.{field}: unprintable hint {h:?}");
    h.to_owned()
}

/// SolidCraft cuts a field title after about 26 characters and a closed dropdown's option after
/// about 19 to 24 (proportional font, narrower in the gear dialogs), with an ellipsis (doc/02).
/// Enforced: titles at most 26, option titles at most 24. Guideline for new labels: titles at
/// most 24, option titles at most 18.
#[test]
fn titles_and_options_fit_the_dialog() {
    let m = manifest();
    for e in m["runtime"]["entries"].as_array().unwrap() {
        let entry = e["name"].as_str().unwrap();
        let props: Vec<(String, Value)> = {
            let mut v = Vec::new();
            for (k, p) in e["input_schema"]["properties"].as_object().unwrap() {
                let mut f = match p.get("$ref").and_then(Value::as_str) {
                    Some(r) => m["$defs"][r.trim_start_matches("#/$defs/")].clone(),
                    None => p.clone(),
                };
                for (kk, vv) in p.as_object().unwrap() {
                    if kk != "$ref" {
                        f[kk] = vv.clone();
                    }
                }
                v.push((k.clone(), f));
            }
            v
        };
        for (name, f) in props {
            let title = f["title"].as_str().unwrap_or("");
            assert!(title.chars().count() <= 26, "{entry}.{name}: title {title:?} is {} characters", title.chars().count());
            if let Some(section) = f["x-solidcraft-section"].as_str() {
                assert!(section.chars().count() <= 26, "{entry}.{name}: section {section:?}");
            }
            for o in f["oneOf"].as_array().into_iter().flatten() {
                let t = o["title"].as_str().unwrap();
                assert!(t.chars().count() <= 24, "{entry}.{name}: option {t:?} is {} characters", t.chars().count());
            }
        }
    }
}

#[test]
fn the_manifest_declares_the_hook_and_the_field() {
    let m = manifest();
    assert!(m["capabilities"].as_array().unwrap().contains(&json!("dialog@0.1")));
    for entry in ENTRIES {
        let e = m["runtime"]["entries"].as_array().unwrap().iter().find(|e| e["name"] == entry).unwrap();
        assert_eq!(e["dialog_hook"], true, "{entry}");
        let props = properties(&m, entry);
        let names: Vec<&str> = props.iter().map(|p| p.0.as_str()).collect();
        let preset = &props.iter().find(|p| p.0 == "preset").unwrap_or_else(|| panic!("{entry}: no preset")).1;
        assert_eq!(preset["title"], "Recommended values");
        assert_eq!(preset["default"], "custom");
        let consts: Vec<&str> = preset["oneOf"].as_array().unwrap().iter().map(|o| o["const"].as_str().unwrap()).collect();
        assert_eq!(consts, presets::CHOICES);
        for f in presets::governed(entry) {
            assert!(names.contains(f), "{entry}: governs `{f}`, which its dialog does not have");
        }
    }
}

/// The dialog shows the fields in declared order; serde_json sorts keys, so this reads the text.
#[test]
fn preset_comes_right_after_module() {
    let text = include_str!("../../first-gear-maker/plugin.json");
    let field = r##"},"preset":{"$ref":"#/$defs/preset"}"##;
    let found: Vec<usize> = text.match_indices(field).map(|(i, _)| i).collect();
    assert_eq!(found.len(), ENTRIES.len());
    for i in found {
        let module = text[..i].rfind(r#""module":{"#).expect("a module field before preset");
        assert!(!text[module..i].contains("},\""), "another field sits between module and preset");
    }
}

#[test]
fn a_recommended_preset_hides_its_fields_and_lists_the_values_on_preset() {
    for entry in ENTRIES {
        for (preset, name) in [(Preset::Machining, "machining"), (Preset::Printing, "printing")] {
            for module in MODULES {
                let reply = dialog_patch(entry, &json!({"module": module, "preset": name, "backlash": 0.5, "teeth": 20}));
                let obj = reply.as_object().unwrap_or_else(|| panic!("{entry}: {reply}"));
                let mut expected: Vec<&str> = presets::governed(entry).to_vec();
                expected.push("preset");
                let mut keys: Vec<&str> = obj.keys().map(String::as_str).collect();
                keys.sort();
                expected.sort();
                assert_eq!(keys, expected, "{entry} {name} m{module}");
                // Hidden, and nothing written into them.
                for f in presets::governed(entry) {
                    assert_eq!(obj[*f], json!({"visible": false}), "{entry}.{f}");
                }
                let patch = obj["preset"].as_object().unwrap();
                assert_eq!(patch.keys().collect::<Vec<_>>(), ["hint"], "{entry}");
                for k in patch.keys() {
                    assert!(PATCH_KEYS.contains(&k.as_str()));
                }
                // The hint is the only place the values can be read: it gives every one of them.
                let hint = check_hint(entry, "preset", &patch["hint"]);
                let rec = presets::recommended(preset, module).unwrap();
                for f in presets::governed(entry) {
                    let v = rec.get(f).unwrap();
                    let text = match *f {
                        "backlash" => format!("backlash {v} mm"),
                        "root_fillet" => format!("root fillet {v}"),
                        other => format!("{other} {v}"),
                    };
                    assert!(hint.contains(&text), "{entry} {name} m{module}: {hint:?} does not give {text}");
                }
                // ... and only the fields the entry has.
                for f in ["addendum", "dedendum", "root fillet"] {
                    let has = presets::governed(entry).contains(&f.replace(' ', "_").as_str());
                    assert_eq!(hint.contains(f), has, "{entry}: {hint:?}");
                }
                assert!(hint.contains(&format!("at module {module}")), "{hint}");
                let why = if name == "machining" { "recommended for machining" } else { "recommended for 3D printing" };
                assert!(hint.ends_with(why), "{hint}");
            }
        }
    }
}

/// Hiding a field must not hide a section heading with it, nor fight a declarative condition
/// (the hook cannot reveal a field such a condition hides).
#[test]
fn governed_fields_carry_no_heading_and_no_condition() {
    let m = manifest();
    for entry in ENTRIES {
        for (name, schema) in properties(&m, entry) {
            if presets::governed(entry).contains(&name.as_str()) {
                for k in ["x-solidcraft-section", "x-solidcraft-visible-when", "x-solidcraft-enabled-when", "x-solidcraft-defaults"] {
                    assert!(schema.get(k).is_none(), "{entry}.{name} has `{k}`");
                }
            }
        }
    }
}

#[test]
fn hints_for_spur_and_worm_at_module_2() {
    let hint = |entry: &str, preset: &str, module: f64| dialog_patch(entry, &json!({"module": module, "preset": preset}))["preset"]["hint"].clone();
    assert_eq!(
        hint("spur", "machining", 2.0),
        "Using backlash 0.08 mm (0.04 x module), addendum 1, dedendum 1.25, root fillet 0.38 at module 2, recommended for machining"
    );
    assert_eq!(
        hint("spur", "printing", 2.0),
        "Using backlash 0.15 mm (the larger of 0.15 mm and 0.04 x module), addendum 1, dedendum 1.35, root fillet 0.38 at module 2, recommended for 3D printing"
    );
    assert_eq!(hint("worm", "machining", 2.0), "Using backlash 0.08 mm (0.04 x module) at module 2, recommended for machining");
    // A small module: the floor of 0.15 mm, and 0.012 mm for machining.
    assert!(hint("spur", "printing", 0.3).as_str().unwrap().starts_with("Using backlash 0.15 mm"));
    assert!(hint("spur", "machining", 0.3).as_str().unwrap().starts_with("Using backlash 0.012 mm"));
    // No module in the values: the field's default, 2.
    assert_eq!(dialog_patch("worm", &json!({"preset": "machining"})), dialog_patch("worm", &json!({"preset": "machining", "module": 2})));
}

#[test]
fn manual_shows_the_fields_again() {
    for entry in ENTRIES {
        for values in [json!({"module": 2, "preset": "custom"}), json!({"module": 2})] {
            let r = dialog_patch(entry, &values);
            for f in presets::governed(entry) {
                assert_eq!(r[*f], json!({"visible": true}), "{entry}.{f}");
            }
            check_hint(entry, "preset", &r["preset"]["hint"]);
        }
    }
}
#[test]
fn what_the_hook_cannot_read_gives_an_empty_reply() {
    for values in [
        json!({"module": 2, "preset": "fast"}),
        json!({"module": 0, "preset": "machining"}),
        json!({"module": "two", "preset": "machining"}),
        json!({"module": 500, "preset": "printing"}),
    ] {
        assert_eq!(dialog_patch("spur", &values), json!({}), "{values}");
    }
    assert_eq!(dialog_patch("nope", &json!({"preset": "machining"})), json!({}));
    assert_eq!(dialog_patch("spur", &Value::Null), dialog_patch("spur", &json!({})));
}
