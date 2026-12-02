//! Runs every entry against a recording host: checks the commands each one sends, without
//! SolidCraft. The real geometry is checked by `solidcraft-cli plugin test` (first-gear-maker/tests).
//! Editing a gear is in edit.rs.

mod common;

use common::Design;
use first_gear_maker::edit;
use first_gear_maker::gears::{execute, Fail, Host, CALCULATORS, ENTRIES};
use first_gear_maker::presets::{self, Preset};
use serde_json::{json, Value};

#[derive(Default)]
struct Recorder {
    calls: Vec<(String, Value)>,
    next_feature: u64,
    bodies: u64,
}

impl Host for Recorder {
    fn run(&mut self, command: &str, args: &Value) -> Result<Value, Fail> {
        self.calls.push((command.to_owned(), args.clone()));
        Ok(match command {
            "timeline.add" => {
                self.next_feature += 1;
                json!({"error": null, "feature": self.next_feature, "name": args["feature"]["name"], "warning": null})
            }
            "solid.extrude" | "solid.sweep" | "solid.loft" | "solid.revolve" | "solid.coil" => {
                self.next_feature += 1;
                let created = if args["operation"] == "new" {
                    self.bodies += 1;
                    json!([format!("Body{}", self.bodies)])
                } else {
                    json!([])
                };
                json!({"feature": self.next_feature, "created_bodies": created, "warning": null})
            }
            // What SolidCraft answers for the picks of `PICKS` below (doc/06-point-and-axis-picking.md).
            "inspect.measure" => match args["items"][0]["type"].as_str().unwrap() {
                "edge" if args["items"][0]["index"] == 16 => json!({"items": [{"center": [40.0, 20.0, 35.0], "axis": [0.0, 0.0, 1.0], "round": "circle", "type": "edge"}]}),
                "edge" => json!({"items": [{"length_mm": 60.0, "type": "edge"}]}),
                "face" => json!({"items": [{"area_mm2": 400.0, "planar": true, "type": "face"}]}),
                "external_sketch_point" => json!({"items": [{"id": "p1", "position": [50.0, 8.0, 10.0], "type": "sketch_point"}]}),
                "external_sketch_curve" => json!({"items": [{"id": "l1", "length_mm": 36.0, "type": "sketch_curve"}]}),
                "axis" => json!({"items": [{"direction": [0.0, 1.0, 0.0], "origin": [0.0, 0.0, 0.0], "type": "axis"}]}),
                other => panic!("unexpected pick type {other}"),
            },
            "model.edges" => json!({"body": "Body1", "edges": [{"index": 1, "start": [0.0, 0.0, 10.0], "end": [60.0, 0.0, 10.0], "mid": [30.0, 0.0, 10.0]}]}),
            "model.faces" => json!({"body": "Body1", "faces": [{"index": 4, "plane_normal": [1.0, 0.0, 0.0], "point": [60.0, 4.0, 4.0]}]}),
            "sketch.inspect" => json!({
                "curves": [{"id": "l1", "start": "l1.start", "end": "l1.end", "type": "line"}],
                "points": [{"id": "l1.start", "world": [5.0, 5.0, 10.0]}, {"id": "l1.end", "world": [25.0, 35.0, 10.0]}]}),
            _ => json!({}),
        })
    }
    fn progress(&mut self, _: f32, _: &str) {}
    fn log(&mut self, _: &str) {}
    fn open_form(&mut self, entry: &str, _: &Value) -> Result<(), Fail> {
        panic!("no form should open, but {entry} did")
    }
}

/// Selection references as a dialog hands them over.
fn circle_edge() -> Value {
    json!([{"type": "edge", "body": "Body1", "index": 16, "point": [33.457, 15.397, 35.0]}])
}
fn straight_edge() -> Value {
    json!([{"type": "edge", "body": "Body1", "index": 1, "point": [30.0, 0.0, 10.0]}])
}
fn side_face() -> Value {
    json!([{"type": "face", "body": "Body1", "index": 4, "point": [60.0, 24.0, 8.0]}])
}
fn sketch_point() -> Value {
    json!([{"type": "external_sketch_point", "sketch": 4, "id": "p1"}])
}
fn sketch_line() -> Value {
    json!([{"type": "external_sketch_curve", "sketch": 4, "id": "l1"}])
}

fn run(entry: &str, params: Value) -> (Result<Value, Fail>, Recorder) {
    let mut host = Recorder::default();
    let result = execute(&mut host, entry, &params);
    (result, host)
}

fn commands(host: &Recorder) -> Vec<&str> {
    host.calls.iter().map(|c| c.0.as_str()).collect()
}

/// The calls that build something: a gear also keeps a record of its parameters.
fn building(host: &Recorder) -> Vec<&(String, Value)> {
    host.calls.iter().filter(|c| !c.0.starts_with("storage.")).collect()
}

#[test]
fn every_entry_runs_with_its_defaults() {
    for entry in ENTRIES {
        let (result, host) = run(entry, json!({}));
        let summary = result.unwrap_or_else(|e| panic!("{entry}: {e:?}"));
        assert!(summary["body"].is_string(), "{entry}: no body in {summary}");
        assert!(host.calls.len() < 200, "{entry}: {} host calls, the limit is 256", host.calls.len());
        assert_eq!(building(&host).last().unwrap().0, "view.fit", "{entry}");
        let stores = commands(&host).iter().filter(|c| c.starts_with("storage.")).count();
        assert_eq!(stores, 2, "{entry}");
        assert!(summary["gear"].as_u64().is_some(), "{entry}: {summary}");
    }
}

#[test]
fn only_declared_commands_are_called() {
    let manifest: Value = serde_json::from_str(include_str!("../../first-gear-maker/plugin.json")).expect("plugin.json parses");
    let declared: Vec<&str> = manifest["runtime"]["commands"].as_array().unwrap().iter().map(|c| c.as_str().unwrap()).collect();
    let mut used = std::collections::BTreeSet::new();
    let variants = [
        json!({}),
        json!({"bore": 10, "keyway": true}),
        json!({"tooth_style": "helical"}),
        json!({"tooth_style": "herringbone"}),
        json!({"helix_angle": 15, "starts": 2}),
        json!({"position": circle_edge()}),
        json!({"position": side_face(), "axis": straight_edge()}),
        json!({"position": sketch_point(), "axis": sketch_line(), "flip_axis": true}),
    ];
    for entry in ENTRIES {
        for v in &variants {
            let (result, host) = run(entry, v.clone());
            result.unwrap_or_else(|e| panic!("{entry} {v}: {e:?}"));
            used.extend(host.calls.iter().map(|c| c.0.clone()));
        }
    }
    used.extend(Design::after_every_edit().calls.into_iter().map(|c| c.0));
    for c in &used {
        assert!(declared.contains(&c.as_str()), "`{c}` is called but not in plugin.json runtime.commands");
    }
    for c in &declared {
        assert!(used.contains(*c), "`{c}` is in plugin.json runtime.commands but never called");
    }
    // The entries of the manifest are the entries of the code.
    let names: Vec<&str> = manifest["runtime"]["entries"].as_array().unwrap().iter().map(|e| e["name"].as_str().unwrap()).collect();
    let all: Vec<&str> = ENTRIES.iter().chain([&edit::ENTRY]).chain(CALCULATORS.iter()).copied().collect();
    assert_eq!(names, all);
}

#[test]
fn spur_is_one_sketch_and_one_extrude() {
    let (result, host) = run("spur", json!({"module": 2, "teeth": 20, "width": 10, "bore": 0}));
    let s = result.unwrap();
    assert_eq!(s["pitch_diameter"], 40.0);
    assert_eq!(s["tip_diameter"], 44.0);
    assert_eq!(s["root_diameter"], 35.0);
    assert_eq!(commands(&host)[..2], ["timeline.add", "solid.extrude"]);
    let sketch = &host.calls[0].1["feature"]["sketch"];
    assert_eq!(sketch["curves"].as_array().unwrap().len(), 120);
    assert!(sketch["points"].as_array().unwrap().iter().all(|p| p["fixed"] == true));
}

#[test]
fn helical_twist_follows_the_hand() {
    let twist = |hand: &str| {
        let (r, host) = run("helical", json!({"module": 2, "teeth": 20, "width": 20, "helix_angle": 20, "hand": hand}));
        r.unwrap();
        let sweep = host.calls.iter().find(|c| c.0 == "solid.sweep").unwrap();
        sweep.1["twist"].as_str().unwrap().trim_end_matches(" deg").parse::<f64>().unwrap()
    };
    // b tan(beta) / r, with r = mn z / (2 cos(beta)).
    let expected = (20.0 * 20f64.to_radians().tan() / (2.0 * 20.0 / (2.0 * 20f64.to_radians().cos()))).to_degrees();
    assert!((twist("right") - expected).abs() < 1e-6);
    assert!((twist("left") + expected).abs() < 1e-6);
}

#[test]
fn herringbone_halves_turn_opposite_ways() {
    let (r, host) = run("herringbone", json!({}));
    r.unwrap();
    let sweeps: Vec<&Value> = host.calls.iter().filter(|c| c.0 == "solid.sweep").map(|c| &c.1).collect();
    assert_eq!(sweeps.len(), 2);
    let t = |v: &Value| v["twist"].as_str().unwrap().trim_end_matches(" deg").parse::<f64>().unwrap();
    assert!((t(sweeps[0]) + t(sweeps[1])).abs() < 1e-9);
    assert_eq!(sweeps[0]["operation"], "new");
    assert_eq!(sweeps[1]["operation"], "join");
}

#[test]
fn bad_parameters_name_their_field() {
    for (entry, params, field) in [
        ("spur", json!({"module": -1}), "module"),
        ("spur", json!({"teeth": 20.5}), "teeth"),
        ("spur", json!({"bore": 39}), "bore"),
        ("spur", json!({"bore": 4, "keyway": true}), "keyway"),
        ("helical", json!({"hand": "up"}), "hand"),
        ("helical", json!({"helix_angle": 0}), "helix_angle"),
        ("bevel", json!({"width": 500}), "width"),
        ("worm", json!({"length": 1}), "length"),
        ("nope", json!({}), "entry"),
    ] {
        match run(entry, params.clone()).0 {
            Err(Fail::Invalid { field: f, .. }) => assert_eq!(f, field, "{entry} {params}"),
            other => panic!("{entry} {params}: expected an invalid `{field}`, got {other:?}"),
        }
    }
}

#[test]
fn sketches_stay_under_the_host_call_size_limit() {
    let (r, host) = run("herringbone", json!({"teeth": 200, "module": 1}));
    r.unwrap();
    for (c, args) in &host.calls {
        let bytes = args.to_string().len();
        assert!(bytes < 1_000_000, "{c}: {bytes} bytes of parameters, the limit is 1 MiB");
    }
}

/// The plane of the first sketch an entry adds, as `[origin, x_dir, y_dir]`, or `None` for the
/// XY origin plane.
fn first_plane(host: &Recorder) -> Option<[Vec<f64>; 3]> {
    let plane = &host.calls.iter().find(|c| c.0 == "timeline.add").unwrap().1["feature"]["plane"];
    if plane["type"] == "origin" {
        assert_eq!(plane["name"], "XY");
        return None;
    }
    let v = |key: &str| plane["plane"][key].as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect::<Vec<f64>>();
    Some([v("origin"), v("x_dir"), v("y_dir")])
}

fn close(a: &[f64], b: [f64; 3]) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-9)
}

#[test]
fn nothing_picked_is_the_origin_and_z() {
    let (r, host) = run("spur", json!({}));
    let s = r.unwrap();
    assert_eq!(first_plane(&host), None);
    assert_eq!(s["placement"]["origin"], json!([0.0, 0.0, 0.0]));
    assert_eq!(s["placement"]["axis"], json!([0.0, 0.0, 1.0]));
    // No pick, no lookups.
    assert!(!commands(&host).contains(&"inspect.measure"));
}

#[test]
fn a_circular_edge_gives_the_position_and_the_axis() {
    let (r, host) = run("spur", json!({"position": circle_edge()}));
    let s = r.unwrap();
    let [origin, x, y] = first_plane(&host).unwrap();
    assert!(close(&origin, [40.0, 20.0, 35.0]) && close(&x, [1.0, 0.0, 0.0]) && close(&y, [0.0, 1.0, 0.0]));
    assert_eq!(s["placement"]["origin"], json!([40.0, 20.0, 35.0]));
}

#[test]
fn the_default_axis_turns_the_sketch_plane() {
    let (r, host) = run("spur", json!({"axis_default": "x"}));
    r.unwrap();
    // The gear's axis is the plane's normal: x_dir x y_dir = +X.
    let [origin, x, y] = first_plane(&host).unwrap();
    assert!(close(&origin, [0.0; 3]) && close(&x, [0.0, 1.0, 0.0]) && close(&y, [0.0, 0.0, 1.0]));
}

#[test]
fn a_picked_axis_wins_over_the_default_and_can_be_flipped() {
    // A sketch point has no direction of its own; the straight edge along +X gives it.
    let (r, _) = run("helical", json!({"position": sketch_point(), "axis": straight_edge(), "axis_default": "z"}));
    let s = r.unwrap();
    assert_eq!(s["placement"]["origin"], json!([50.0, 8.0, 10.0]));
    assert_eq!(s["placement"]["axis"], json!([1.0, 0.0, 0.0]));
    let (r, _) = run("helical", json!({"position": sketch_point(), "axis": straight_edge(), "flip_axis": true}));
    assert_eq!(r.unwrap()["placement"]["axis"], json!([-1.0, 0.0, 0.0]));
    // A flat face: where it was clicked, along its normal. A sketch line: along the line.
    let (r, _) = run("worm", json!({"position": side_face()}));
    let s = r.unwrap();
    assert_eq!(s["placement"]["origin"], json!([60.0, 24.0, 8.0]));
    assert_eq!(s["placement"]["axis"], json!([1.0, 0.0, 0.0]));
    let (r, _) = run("rack", json!({"axis": sketch_line()}));
    assert_eq!(r.unwrap()["placement"]["axis"], json!([0.5547, 0.8321, 0.0]));
}

#[test]
fn a_coordinate_is_a_world_point_without_a_host_lookup() {
    let lookups = ["inspect.measure", "model.edges", "model.faces", "sketch.inspect"];
    for entry in ENTRIES {
        let (r, host) = run(entry, json!({"position": [[60, 0, 5]]}));
        let s = r.unwrap_or_else(|e| panic!("{entry}: {e:?}"));
        assert_eq!(s["placement"], json!({"origin": [60.0, 0.0, 5.0], "axis": [0.0, 0.0, 1.0], "position_from": "point", "axis_from": "z"}), "{entry}");
        assert!(commands(&host).iter().all(|c| !lookups.contains(c)), "{entry}: {:?}", commands(&host));
    }
    // The frame: the first sketch plane of a spur gear sits at the point, axis +Z.
    let (r, host) = run("spur", json!({"position": [[60.5, -2.25, 5]]}));
    r.unwrap();
    let [origin, x, y] = first_plane(&host).unwrap();
    assert!(close(&origin, [60.5, -2.25, 5.0]) && close(&x, [1.0, 0.0, 0.0]) && close(&y, [0.0, 1.0, 0.0]));
}

#[test]
fn a_coordinate_works_with_the_default_axis_a_picked_axis_and_flip() {
    let (r, host) = run("spur", json!({"position": [[60, 0, 5]], "axis_default": "y"}));
    let s = r.unwrap();
    assert_eq!(s["placement"]["axis"], json!([0.0, 1.0, 0.0]));
    assert_eq!(s["placement"]["axis_from"], "axis_default");
    let [origin, _, _] = first_plane(&host).unwrap();
    assert!(close(&origin, [60.0, 0.0, 5.0]));
    let (r, _) = run("spur", json!({"position": [[60, 0, 5]], "flip_axis": true}));
    assert_eq!(r.unwrap()["placement"]["axis"], json!([0.0, 0.0, -1.0]));
    let (r, _) = run("worm", json!({"position": [[1, 2, 3]], "axis": straight_edge()}));
    let s = r.unwrap();
    assert_eq!(s["placement"]["origin"], json!([1.0, 2.0, 3.0]));
    assert_eq!(s["placement"]["axis"], json!([1.0, 0.0, 0.0]));
    // The rack: the coordinate is the end of the rack.
    let (r, _) = run("rack", json!({"position": [[10, 20, 0]], "axis_default": "x"}));
    let s = r.unwrap();
    assert_eq!(s["placement"]["origin"], json!([10.0, 20.0, 0.0]));
    assert_eq!(s["placement"]["axis"], json!([1.0, 0.0, 0.0]));
}

#[test]
fn a_bad_coordinate_is_refused_before_any_host_call() {
    for (position, says) in [
        (json!([[60, 0]]), "a coordinate must be three numbers [x, y, z] in mm (got [60,0])"),
        (json!([[60, 0, 5, 1]]), "a coordinate must be three numbers [x, y, z] in mm (got [60,0,5,1])"),
        (json!([[60, "0", 5]]), "a coordinate must be three numbers [x, y, z] in mm (got [60,\"0\",5])"),
        // JSON has no infinity or NaN: such a number reaches the plugin as null.
        (json!([[f64::INFINITY, 0, 5]]), "a coordinate must be three numbers [x, y, z] in mm (got [null,0,5])"),
        (json!(["origin"]), "must be a pick or a coordinate [x, y, z]"),
        (json!([60]), "must be a pick or a coordinate [x, y, z]"),
    ] {
        let (r, host) = run("spur", json!({"position": position}));
        match r {
            Err(Fail::Invalid { field, reason }) => {
                assert_eq!(field, "position", "{position}");
                assert_eq!(reason, says, "{position}");
            }
            other => panic!("{position}: expected an invalid `position`, got {other:?}"),
        }
        assert!(host.calls.is_empty(), "{position}: {:?}", commands(&host));
    }
}

#[test]
fn a_direction_vector_is_the_axis_normalised_without_a_host_lookup() {
    let lookups = ["inspect.measure", "model.edges", "model.faces", "sketch.inspect"];
    let s = 0.5f64.sqrt();
    for entry in ENTRIES {
        let (r, host) = run(entry, json!({"axis": [[2, 2, 0]]}));
        let out = r.unwrap_or_else(|e| panic!("{entry}: {e:?}"));
        assert_eq!(out["placement"]["axis"], json!([0.7071, 0.7071, 0.0]), "{entry}");
        assert_eq!(out["placement"]["axis_from"], "vector", "{entry}");
        assert_eq!(out["placement"]["position_from"], "origin", "{entry}");
        assert!(commands(&host).iter().all(|c| !lookups.contains(c)), "{entry}: {:?}", commands(&host));
    }
    // The frame of a spur gear: its normal (x_dir x y_dir) is the direction.
    let (r, host) = run("spur", json!({"axis": [[1, 1, 0]]}));
    r.unwrap();
    let [_, x, y] = first_plane(&host).unwrap();
    let n = [x[1] * y[2] - x[2] * y[1], x[2] * y[0] - x[0] * y[2], x[0] * y[1] - x[1] * y[0]];
    assert!(close(&n, [s, s, 0.0]), "{n:?}");
}

#[test]
fn a_direction_wins_over_the_default_axis_flips_and_combines_with_any_position() {
    let (r, _) = run("spur", json!({"axis": [[0, 0, -3]], "axis_default": "x"}));
    let s = r.unwrap();
    assert_eq!(s["placement"]["axis"], json!([0.0, 0.0, -1.0]));
    assert_eq!(s["placement"]["axis_from"], "vector");
    let (r, _) = run("helical", json!({"axis": [[1, 2, 3]], "flip_axis": true}));
    assert_eq!(r.unwrap()["placement"]["axis"], json!([-0.2673, -0.5345, -0.8018]));
    let (r, _) = run("spur", json!({"position": [[60, 0, 5]], "axis": [[1, 0, 1]]}));
    let s = r.unwrap();
    assert_eq!(s["placement"], json!({"origin": [60.0, 0.0, 5.0], "axis": [0.7071, 0.0, 0.7071], "position_from": "point", "axis_from": "vector"}));
    // A picked position with a direction: the circle's centre, the vector's direction.
    let (r, _) = run("worm", json!({"position": circle_edge(), "axis": [[0, 1, 0]]}));
    let s = r.unwrap();
    assert_eq!(s["placement"]["origin"], json!([40.0, 20.0, 35.0]));
    assert_eq!(s["placement"]["axis"], json!([0.0, 1.0, 0.0]));
    // The rack: the direction is the tooth direction.
    let (r, _) = run("rack", json!({"axis": [[0, 0, 1]], "axis_default": "x"}));
    assert_eq!(r.unwrap()["placement"]["axis"], json!([0.0, 0.0, 1.0]));
}

#[test]
fn a_bad_direction_is_refused_before_any_host_call() {
    for (params, says) in [
        (json!({"axis": [[1, 0]]}), "a direction must be three numbers [dx, dy, dz] (got [1,0])"),
        (json!({"axis": [[1, 0, 0, 0]]}), "a direction must be three numbers [dx, dy, dz] (got [1,0,0,0])"),
        (json!({"axis": [["x", 0, 0]]}), "a direction must be three numbers [dx, dy, dz] (got [\"x\",0,0])"),
        (json!({"axis": [[0, 0, 0]]}), "the direction [0,0,0] has no length"),
        (json!({"axis": [[1e-12, 0, 0]]}), "the direction [1e-12,0,0] has no length"),
        (json!({"axis": ["z"]}), "must be a pick or a direction [dx, dy, dz]"),
        // Refused before the position pick is looked up.
        (json!({"position": circle_edge(), "axis": [[0, 0, 0]]}), "the direction [0,0,0] has no length"),
    ] {
        let (r, host) = run("spur", params.clone());
        match r {
            Err(Fail::Invalid { field, reason }) => {
                assert_eq!(field, "axis", "{params}");
                assert_eq!(reason, says, "{params}");
            }
            other => panic!("{params}: expected an invalid `axis`, got {other:?}"),
        }
        assert!(host.calls.is_empty(), "{params}: {:?}", commands(&host));
    }
}

#[test]
fn revolve_and_coil_follow_the_frame() {
    let (r, host) = run("bevel", json!({"axis_default": "y"}));
    r.unwrap();
    let revolve = &host.calls.iter().find(|c| c.0 == "solid.revolve").unwrap().1;
    assert_eq!(revolve["axis"], json!({"origin": [0.0, 0.0, 0.0], "dir": [0.0, 1.0, 0.0]}));
    let (r, host) = run("bevel", json!({}));
    r.unwrap();
    assert_eq!(host.calls.iter().find(|c| c.0 == "solid.revolve").unwrap().1["axis"], "Z");
    let (r, host) = run("worm", json!({"axis_default": "y"}));
    r.unwrap();
    assert_eq!(host.calls.iter().find(|c| c.0 == "solid.coil").unwrap().1["axis"], json!({"type": "sketch_axis", "axis": "y"}));
}

/// The governed fields set by hand to what `preset` gives for this module.
fn by_hand(entry: &str, preset: Preset, module: f64) -> Value {
    let rec = presets::recommended(preset, module).unwrap();
    let mut p = json!({"module": module});
    for f in presets::governed(entry) {
        p[*f] = json!(rec.get(f).unwrap());
    }
    p
}

#[test]
fn a_preset_builds_what_its_values_build_by_hand() {
    for entry in ENTRIES {
        for (preset, name) in [(Preset::Machining, "machining"), (Preset::Printing, "printing")] {
            for module in [0.5, 2.0, 5.0] {
                // Whatever was sent for the governed fields is ignored.
                let sent = json!({"module": module, "preset": name, "backlash": 1.5, "addendum": 0.8, "dedendum": 1.6, "root_fillet": 0.1});
                let (with_preset, h1) = run(entry, sent);
                let (manual, h2) = run(entry, by_hand(entry, preset, module));
                let s = with_preset.unwrap_or_else(|e| panic!("{entry} {name} m{module}: {e:?}"));
                manual.unwrap();
                assert_eq!(building(&h1), building(&h2), "{entry} {name} m{module}: the preset built something else");
                assert_eq!(s["preset"], name);
                assert_eq!(s["recommended"], presets::recommended(preset, module).unwrap().to_json(entry), "{entry}");
                let keys: Vec<&String> = s["recommended"].as_object().unwrap().keys().collect();
                assert_eq!(keys.len(), presets::governed(entry).len(), "{entry}");
            }
        }
    }
}

#[test]
fn preset_values_follow_the_rules() {
    let m = |p, module| presets::recommended(p, module).unwrap();
    assert_eq!(m(Preset::Machining, 2.0), presets::Recommended { backlash: 0.08, addendum: 1.0, dedendum: 1.25, root_fillet: 0.38 });
    assert_eq!(m(Preset::Printing, 2.0), presets::Recommended { backlash: 0.15, addendum: 1.0, dedendum: 1.35, root_fillet: 0.38 });
    // 0.04 x module overtakes the printing floor of 0.15 mm above module 3.75.
    assert_eq!(m(Preset::Printing, 5.0).backlash, 0.2);
    assert_eq!(m(Preset::Machining, 0.3).backlash, 0.012);
    // Rounded to 0.001 mm.
    assert_eq!(m(Preset::Machining, 1.23456).backlash, 0.049);
    assert_eq!(m(Preset::Machining, 100.0).backlash, 4.0);
    assert!(presets::recommended(Preset::Custom, 2.0).is_none());
    assert_eq!(presets::governed("spur"), ["backlash", "addendum", "dedendum", "root_fillet"]);
    assert_eq!(presets::governed("rack"), ["backlash", "addendum", "dedendum", "root_fillet"]);
    assert_eq!(presets::governed("internal"), ["backlash", "addendum", "dedendum"]);
    assert_eq!(presets::governed("bevel"), ["backlash", "addendum", "dedendum"]);
    assert_eq!(presets::governed("worm"), ["backlash"]);
    assert_eq!(presets::governed("worm-wheel"), ["backlash"]);
}

#[test]
fn custom_or_no_preset_changes_nothing() {
    for entry in ENTRIES {
        let p = json!({"module": 3, "backlash": 0.2, "addendum": 0.9, "dedendum": 1.3});
        let (plain, h1) = run(entry, p.clone());
        let mut c = p.clone();
        c["preset"] = json!("custom");
        let (custom, h2) = run(entry, c);
        let (mut plain, mut custom) = (plain.unwrap(), custom.unwrap());
        assert_eq!(building(&h1), building(&h2), "{entry}");
        assert_eq!(plain["preset"], "custom");
        assert!(plain.get("recommended").is_none() && custom.get("recommended").is_none());
        plain.as_object_mut().unwrap().remove("preset");
        custom.as_object_mut().unwrap().remove("preset");
        assert_eq!(plain, custom, "{entry}");
    }
}

#[test]
fn a_bad_preset_names_its_field() {
    for v in [json!("fast"), json!(1), json!("Machining")] {
        match run("spur", json!({"preset": v})).0 {
            Err(Fail::Invalid { field, .. }) => assert_eq!(field, "preset", "{v}"),
            other => panic!("{v}: expected an invalid `preset`, got {other:?}"),
        }
    }
}

/// With the dialog hook on, SolidCraft refuses two picks itself ("has too many items") before the
/// plugin runs; a caller that reaches the plugin without that check still gets the plugin's message.
#[test]
fn two_picks_are_refused_by_the_plugin_too() {
    match run("spur", json!({"position": [circle_edge()[0], circle_edge()[0]]})).0 {
        Err(Fail::Invalid { field, reason }) => {
            assert_eq!(field, "position");
            assert!(reason.contains("pick one item only"), "{reason}");
        }
        other => panic!("expected an invalid `position`, got {other:?}"),
    }
}

#[test]
fn bad_placement_names_its_field() {
    for (params, field) in [
        (json!({"position": [circle_edge()[0], circle_edge()[0]]}), "position"),
        (json!({"position": "origin"}), "position"),
        (json!({"axis": sketch_point()}), "axis"),
        (json!({"axis_default": "up"}), "axis_default"),
        (json!({"flip_axis": "yes"}), "flip_axis"),
    ] {
        match run("spur", params.clone()).0 {
            Err(Fail::Invalid { field: f, .. }) => assert_eq!(f, field, "{params}"),
            other => panic!("{params}: expected an invalid `{field}`, got {other:?}"),
        }
    }
}
