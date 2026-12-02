//! The center distance calculator: the numbers per pair, the errors, the dialog hook's result
//! rows, and the hook and the entry agreeing.

use first_gear_maker::center::{self, calculate, dialog_patch, fmt3, RESULT_ROWS};
use first_gear_maker::gears::{dialog, execute, Fail, Host};
use serde_json::{json, Value};

/// A host that answers every command; the calculator must not call it at all.
#[derive(Default)]
struct Recorder {
    calls: Vec<String>,
    n: u64,
}

impl Host for Recorder {
    fn run(&mut self, command: &str, args: &Value) -> Result<Value, Fail> {
        self.calls.push(command.to_owned());
        self.n += 1;
        let created = if args["operation"] == "new" { json!(["Body1"]) } else { json!([]) };
        Ok(json!({"feature": self.n, "created_bodies": created}))
    }
    fn progress(&mut self, _: f32, _: &str) {}
    fn log(&mut self, _: &str) {}
    fn open_form(&mut self, entry: &str, _: &Value) -> Result<(), Fail> {
        panic!("no form should open, but {entry} did")
    }
}

fn calc(params: Value) -> Value {
    let mut host = Recorder::default();
    let r = execute(&mut host, center::ENTRY, &params).unwrap_or_else(|e| panic!("{params}: {e:?}"));
    assert!(host.calls.is_empty(), "the calculator called {:?}", host.calls);
    r
}

fn near(a: &Value, b: f64, tol: f64) -> bool {
    a.as_f64().map_or(false, |a| (a - b).abs() <= tol)
}

#[test]
fn external_spur_and_helical() {
    let r = calc(json!({"module": 2, "teeth_1": 20, "teeth_2": 40}));
    assert_eq!(r["pair"], "external");
    assert_eq!(r["center_distance"], 60.0);
    assert_eq!(r["standard_center_distance"], 60.0);
    assert_eq!(r["working_pressure_angle"], 20.0);
    assert_eq!(r["pitch_diameter_1"], 40.0);
    assert_eq!(r["pitch_diameter_2"], 80.0);
    assert_eq!(r["ratio"], 2.0);
    assert_eq!(r["text"], "Center distance 60 mm (standard 60 mm), ratio 2:1");
    // Helical, beta 20 deg: m_t = 2 / cos 20 deg, a = m_t x 30 = 63.8507.
    let r = calc(json!({"module": 2, "teeth_1": 20, "teeth_2": 40, "helix_angle": 20}));
    assert_eq!(r["center_distance"], 63.8507);
    assert_eq!(r["text"], "Center distance 63.851 mm (standard 63.851 mm), ratio 2:1");
    // Transverse working pressure angle without shift: atan(tan 20 / cos 20) = 21.1728 deg.
    assert!(near(&r["working_pressure_angle"], 21.1728, 1e-4), "{}", r["working_pressure_angle"]);
}

#[test]
fn shifted_external_pair_matches_the_published_example() {
    // KHK's worked example (m 3, z 12 / 24, x 0.6 / 0.36, alpha 20): alpha_w 26.0886 deg, a 56.4999 mm.
    let r = calc(json!({"module": 3, "teeth_1": 12, "teeth_2": 24, "profile_shift_1": 0.6, "profile_shift_2": 0.36}));
    assert_eq!(r["standard_center_distance"], 54.0);
    assert!(near(&r["working_pressure_angle"], 26.0886, 1e-4), "{}", r["working_pressure_angle"]);
    assert!(near(&r["center_distance"], 56.4999, 1e-4), "{}", r["center_distance"]);
    // By hand: m 2, z 20 / 40, x 0.5 / 0.2: inv alpha_w = 0.0233966, alpha_w = 23.11 deg, a_w = 61.30 mm.
    let r = calc(json!({"module": 2, "teeth_1": 20, "teeth_2": 40, "profile_shift_1": 0.5, "profile_shift_2": 0.2}));
    assert!(near(&r["working_pressure_angle"], 23.11, 0.01), "{}", r["working_pressure_angle"]);
    assert!(near(&r["center_distance"], 61.30, 0.005), "{}", r["center_distance"]);
}

#[test]
fn internal_pair() {
    let r = calc(json!({"pair": "internal", "module": 2, "teeth_1": 20, "teeth_2": 60}));
    assert_eq!(r["center_distance"], 40.0);
    assert_eq!(r["ratio"], 3.0);
    assert_eq!(r["notes"], json!([]));
    // A shift difference x2 - x1 widens the pair like a shift sum does for an external pair.
    let r = calc(json!({"pair": "internal", "module": 2, "teeth_1": 20, "teeth_2": 60, "profile_shift_2": 0.5}));
    let ext = calc(json!({"module": 2, "teeth_1": 20, "teeth_2": 20, "profile_shift_1": 0.25, "profile_shift_2": 0.25}));
    // Same inv(alpha_w) when 2 tan(alpha) dx / dz matches: 0.5 / 40 = 0.5 / 40.
    assert_eq!(r["working_pressure_angle"], ext["working_pressure_angle"]);
    // A small tooth-count difference gets a note.
    let r = calc(json!({"pair": "internal", "module": 2, "teeth_1": 20, "teeth_2": 26}));
    assert_eq!(r["notes"].as_array().unwrap().len(), 1, "{}", r["notes"]);
    assert!(r["notes"][0].as_str().unwrap().starts_with("The tooth counts differ by 6"));
}

#[test]
fn rack_pair_uses_the_rack_entrys_datum() {
    let r = calc(json!({"pair": "rack", "module": 2, "teeth_1": 20, "rack_base_height": 6}));
    assert_eq!(r["center_distance"], 20.0);
    assert_eq!(r["standard_center_distance"], 20.0);
    assert_eq!(r["rack_pitch_line_height"], 8.5);
    assert_eq!(r["pinion_axis_height"], 28.5);
    assert_eq!(r["ratio"], Value::Null);
    assert!(near(&r["rack_travel_per_revolution"], 125.6637, 1e-4));
    // With a shift the pinion moves out by x m.
    let s = calc(json!({"pair": "rack", "module": 2, "teeth_1": 20, "profile_shift_1": 0.4}));
    assert_eq!(s["center_distance"], 20.8);
    // The rack entry with the same base height and dedendum puts its pitch line where the
    // calculator says.
    let mut host = Recorder::default();
    let rack = execute(&mut host, "rack", &json!({"module": 2, "base_height": 6, "dedendum": 1.25})).unwrap();
    assert_eq!(rack["pitch_line_height"], r["rack_pitch_line_height"]);
    let mut host = Recorder::default();
    let rack = execute(&mut host, "rack", &json!({"module": 3, "base_height": 4, "preset": "printing"})).unwrap();
    let r = calc(json!({"pair": "rack", "module": 3, "teeth_1": 15, "rack_base_height": 4, "rack_dedendum": 1.35}));
    assert_eq!(rack["pitch_line_height"], r["rack_pitch_line_height"]);
}

#[test]
fn worm_pair_matches_the_worm_wheel_entry() {
    for (m, q, z, starts) in [(2.0, 10.0, 30, 1), (2.5, 11.0, 33, 2), (1.0, 8.5, 41, 3)] {
        let mut host = Recorder::default();
        let wheel = execute(&mut host, "worm-wheel", &json!({"module": m, "diameter_factor": q, "teeth": z, "starts": starts, "bore": 0})).unwrap();
        let r = calc(json!({"pair": "worm", "module": m, "diameter_factor": q, "teeth_2": z, "starts": starts}));
        assert_eq!(r["center_distance"], wheel["center_distance"], "m {m} q {q} z {z}");
        assert_eq!(r["ratio"], wheel["ratio"], "m {m} q {q} z {z}");
        assert_eq!(r["working_pressure_angle"], Value::Null);
    }
    let r = calc(json!({"pair": "worm"}));
    assert_eq!(r["text"], "Center distance 50 mm, ratio 40:1");
}

#[test]
fn errors_name_their_field() {
    for (params, field, says) in [
        (json!({"pair": "internal", "teeth_1": 40, "teeth_2": 40}), "teeth_2", "the ring gear must have more teeth than the pinion (teeth_2 > teeth_1)"),
        (json!({"teeth_1": 10, "teeth_2": 10, "profile_shift_1": -1, "profile_shift_2": -1}), "profile_shift_1", "these profile shifts give no working pressure angle"),
        (json!({"pair": "bevel"}), "pair", "must be one of external / internal / rack / worm"),
        (json!({"module": 0}), "module", "must be between 0.05 and 100 (got 0)"),
        (json!({"teeth_1": 20.5}), "teeth_1", "must be a whole number"),
    ] {
        match calculate(&params) {
            Err(Fail::Invalid { field: f, reason }) => {
                assert_eq!(f, field, "{params}");
                assert!(reason.starts_with(says), "{params}: {reason}");
            }
            other => panic!("{params}: expected an invalid `{field}`, got {other:?}"),
        }
    }
}

#[test]
fn the_hook_fills_the_result_rows_from_the_same_calculation() {
    for params in [
        json!({"module": 2, "teeth_1": 20, "teeth_2": 40, "helix_angle": 20}),
        json!({"module": 3, "teeth_1": 12, "teeth_2": 24, "profile_shift_1": 0.6, "profile_shift_2": 0.36}),
        json!({"pair": "internal", "teeth_1": 20, "teeth_2": 26}),
        json!({"pair": "rack", "teeth_1": 18, "profile_shift_1": 0.2}),
        json!({"pair": "worm", "teeth_2": 31, "starts": 2}),
    ] {
        let r = calc(params.clone());
        let patch = dialog(center::ENTRY, &params);
        assert_eq!(patch, dialog_patch(&params));
        let obj = patch.as_object().unwrap();
        assert_eq!(obj.len(), RESULT_ROWS.len(), "{params}");
        for row in RESULT_ROWS {
            let p = &obj[row];
            assert_eq!(p["enabled"], false, "{row}");
            assert!(p["value"].is_string(), "{row}: {p}");
            assert_eq!(p.as_object().unwrap().len(), 2, "{row}: only value and enabled");
        }
        assert_eq!(obj["result_center_distance"]["value"], format!("{} mm", fmt3(r["center_distance"].as_f64().unwrap())), "{params}");
        assert_eq!(obj["result_standard"]["value"], format!("{} mm", fmt3(r["standard_center_distance"].as_f64().unwrap())));
        match r["working_pressure_angle"].as_f64() {
            Some(a) => assert_eq!(obj["result_pressure_angle"]["value"], format!("{} deg", fmt3(a))),
            None => assert_eq!(obj["result_pressure_angle"]["value"], "-"),
        }
        let text = r["text"].as_str().unwrap();
        match text.split("ratio ").nth(1) {
            Some(ratio) => assert_eq!(obj["result_ratio"]["value"], ratio),
            None => assert_eq!(obj["result_ratio"]["value"], "-"),
        }
    }
    let rack = dialog_patch(&json!({"pair": "rack", "teeth_1": 20}));
    assert_eq!(rack["result_pinion_axis"]["value"], "27.5 mm");
    assert_eq!(rack["result_notes"]["value"], "-");
    assert_eq!(dialog_patch(&json!({}))["result_pinion_axis"]["value"], "-");
    // The Notes row: short codes; the sentences are in the result's `notes`.
    for (params, code) in [
        (json!({}), "-"),
        (json!({"pair": "internal", "teeth_1": 20, "teeth_2": 26}), "Check interference"),
        (json!({"teeth_1": 12, "teeth_2": 40}), "Undercut: gear 1"),
        (json!({"teeth_1": 12, "teeth_2": 10}), "Undercut: gears 1, 2"),
        (json!({"pair": "internal", "teeth_1": 12, "teeth_2": 20}), "Undercut 1, check mesh"),
        (json!({"pair": "rack", "teeth_1": 12}), "Undercut: gear 1"),
    ] {
        assert_eq!(dialog_patch(&params)["result_notes"]["value"], code, "{params}");
        let n = calc(params.clone())["notes"].as_array().unwrap().len();
        assert_eq!(n == 0, code == "-", "{params}");
    }
}

#[test]
fn no_solution_goes_into_the_center_distance_row() {
    let patch = dialog_patch(&json!({"pair": "internal", "teeth_1": 40, "teeth_2": 30}));
    assert_eq!(patch["result_center_distance"]["value"], "No solution (teeth 2)");
    for row in &RESULT_ROWS[1..] {
        assert_eq!(patch[*row], json!({"value": "-", "enabled": false}));
    }
    // Anything unreadable still gives a well-formed reply.
    assert_eq!(dialog_patch(&json!({"module": "two"}))["result_center_distance"]["value"], "No solution (module)");
    assert_eq!(dialog_patch(&json!({"teeth_1": 10, "teeth_2": 10, "profile_shift_1": -1, "profile_shift_2": -1}))["result_center_distance"]["value"], "No solution (shift 1)");
    // No values at all: the defaults (m 2, 20 and 40 teeth).
    assert_eq!(dialog_patch(&Value::Null)["result_center_distance"]["value"], "60 mm");
}

#[test]
fn every_row_value_fits_the_row() {
    let mut inputs = vec![json!({}), json!(null), json!({"module": "two"}), json!({"pair": "bevel"})];
    for pair in center::PAIRS {
        for (m, z1, z2, beta, x1, x2) in [
            (100.0, 200, 400, 50.0, 1.5, 1.5),
            (0.05, 4, 4, 0.0, -1.0, -1.0),
            (99.99, 199, 397, 49.9, 1.234, -0.987),
            (2.0, 20, 40, 20.0, 0.5, 0.2),
            (2.0, 40, 30, 0.0, 0.0, 0.0),
            (2.0, 10, 10, 0.0, -1.0, -1.0),
        ] {
            inputs.push(json!({"pair": pair, "module": m, "teeth_1": z1, "teeth_2": z2, "helix_angle": beta, "profile_shift_1": x1,
                               "profile_shift_2": x2, "starts": 7, "diameter_factor": 39.9, "rack_base_height": 4999.9, "rack_dedendum": 2.5}));
        }
    }
    for field in ["module", "teeth_1", "teeth_2", "starts", "diameter_factor", "helix_angle", "pressure_angle", "profile_shift_1",
                  "profile_shift_2", "rack_base_height", "rack_dedendum"] {
        inputs.push(json!({field: -1000}));
    }
    for v in &inputs {
        let patch = dialog_patch(v);
        for row in RESULT_ROWS {
            let s = patch[row]["value"].as_str().unwrap_or_else(|| panic!("{v}: {row}"));
            assert!(s.chars().count() <= center::ROW_CHARS, "{v}: {row} = {s:?} ({} chars)", s.chars().count());
        }
    }
}

#[test]
fn the_manifest_matches_the_code() {
    let m: Value = serde_json::from_str(include_str!("../../first-gear-maker/plugin.json")).unwrap();
    let e = m["runtime"]["entries"].as_array().unwrap().iter().find(|e| e["name"] == center::ENTRY).unwrap();
    assert_eq!(e["effect"], "read");
    assert_eq!(e["dialog_hook"], true);
    assert!(e.get("job").is_none());
    let props = e["input_schema"]["properties"].as_object().unwrap();
    // The defaults the code uses are the schema's (omitted keys arrive as schema defaults).
    let resolve = |name: &str| {
        let v = &props[name];
        let mut f = match v.get("$ref").and_then(Value::as_str) {
            Some(r) => m["$defs"][r.trim_start_matches("#/$defs/")].clone(),
            None => v.clone(),
        };
        for (k, x) in v.as_object().unwrap() {
            if k != "$ref" {
                f[k] = x.clone();
            }
        }
        f
    };
    let mut defaults = json!({});
    for name in props.keys() {
        defaults[name] = resolve(name)["default"].clone();
    }
    assert_eq!(calculate(&defaults).unwrap(), calculate(&json!({})).unwrap());
    for row in RESULT_ROWS {
        assert_eq!(resolve(row)["type"], "string", "{row}");
    }
    let pair = resolve("pair");
    let pairs: Vec<&str> = pair["oneOf"].as_array().unwrap().iter().map(|o| o["const"].as_str().unwrap()).collect();
    assert_eq!(pairs, center::PAIRS);
    // The calculator is in the ribbon after the gears.
    let ribbon: Vec<&str> = m["runtime"]["ribbon_groups"][0]["entries"].as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect();
    assert_eq!(ribbon.last(), Some(&center::ENTRY));
}
