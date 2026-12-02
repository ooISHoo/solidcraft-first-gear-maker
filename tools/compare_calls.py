"""Compares what the plugin asks of SolidCraft for a NEW gear with an earlier revision (doc/11).

Both versions of the Rust code run natively against the same stand-in for SolidCraft, with the
same parameters, which include every field of every gear entry. The commands, their arguments and
order, the progress and log messages, the errors and the results must be the same. Only the calls
and keys that editing has added are left out:

- one `storage.get` and then one `storage.patch` for each gear that was made;
- the result's key `gear`.

It needs git, cargo and the crates in cargo's cache (it works offline), and it writes only to a
temporary folder, which it removes.

    python tools/compare_calls.py            compare with the released code (0.1.1)
    python tools/compare_calls.py <revision>
"""
import io
import json
import os
import subprocess
import sys
import tarfile
import tempfile

ROOT = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
RELEASED = "5201a13"
ADDED_CALLS = ["storage.get", "storage.patch"]

CARGO = """[package]
name = "compare"
version = "0.0.0"
edition = "2021"

[dependencies]
serde_json = "1"
first-gear-maker = { path = "%s" }
"""

MAIN = r"""
use first_gear_maker::gears::{execute, Fail, Host};
use serde_json::{json, Value};
use std::io::BufRead;

#[derive(Default)]
struct Recorder { calls: Vec<Value>, next: u64, bodies: u64 }

impl Host for Recorder {
    fn run(&mut self, command: &str, args: &Value) -> Result<Value, Fail> {
        self.calls.push(json!([command, args]));
        Ok(match command {
            "timeline.add" => {
                self.next += 1;
                json!({"error": null, "feature": self.next, "name": args["feature"]["name"], "warning": null})
            }
            "timeline.group" => {
                self.next += 1;
                json!({"group": self.next})
            }
            "body.rename" => json!({"name": format!("{} (2)", args["name"].as_str().unwrap())}),
            "storage.get" => json!({"document": null, "format": null, "read_only": false}),
            "inspect.measure" => json!({"items": [{"center": [40.0, 20.0, 35.0], "axis": [0.0, 0.6, 0.8]}]}),
            c if c.starts_with("solid.") => {
                self.next += 1;
                let mut created = json!([]);
                if args["operation"] == "new" {
                    self.bodies += 1;
                    created = json!([format!("Body{}", self.bodies)]);
                }
                json!({"feature": self.next, "name": args["name"], "created_bodies": created, "warning": format!("warning {}", self.next)})
            }
            _ => json!({}),
        })
    }
    fn progress(&mut self, fraction: f32, message: &str) { self.calls.push(json!(["progress", fraction, message])); }
    fn log(&mut self, message: &str) { self.calls.push(json!(["log", message])); }
    OPEN_FORM
}

fn main() {
    for line in std::io::stdin().lock().lines() {
        let case: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let mut host = Recorder::default();
        let result = match execute(&mut host, case["entry"].as_str().unwrap(), &case["params"]) {
            Ok(summary) => json!({"ok": summary}),
            Err(e) => json!({"error": format!("{e:?}")}),
        };
        println!("{}", json!({"calls": host.calls, "result": result}));
    }
}
"""
OPEN_FORM = "fn open_form(&mut self, _: &str, _: &Value) -> Result<(), Fail> { panic!() }"


def run(crate, work, cases):
    """The calls and the result of every case, with the code in the folder `crate`."""
    os.makedirs(os.path.join(work, "src"))
    with open(os.path.join(crate, "src", "gears.rs"), encoding="utf-8") as fh:
        main = MAIN.replace("OPEN_FORM", OPEN_FORM if "fn open_form" in fh.read() else "")
    for name, text in (("Cargo.toml", CARGO % crate.replace("\\", "/")), (os.path.join("src", "main.rs"), main)):
        with open(os.path.join(work, name), "w", encoding="utf-8") as fh:
            fh.write(text)
    done = subprocess.run(["cargo", "run", "--quiet", "--offline", "--release"], cwd=work, capture_output=True, text=True, encoding="utf-8",
                          input="".join(json.dumps(case) + "\n" for case in cases))
    if done.returncode:
        raise SystemExit(done.stderr)
    return [json.loads(line) for line in done.stdout.splitlines()]


def cases():
    """For each gear entry: its defaults, each field at several values, and combinations."""
    with open(os.path.join(ROOT, "first-gear-maker", "plugin.json"), encoding="utf-8") as fh:
        manifest = json.load(fh)
    places = [{}, {"position": [[1 / 3, -2, 5]], "axis": [[1, 2, 3]], "flip_axis": True}, {"axis_default": "y"},
              {"position": [{"type": "edge", "body": "Plate", "index": 16}]}, {"position": [[1, 2]]}]
    for entry in manifest["runtime"]["entries"]:
        fields = entry["input_schema"]["properties"]
        if "preset" not in fields:
            continue
        tried = [{}]
        for key, field in fields.items():
            if key in ("position", "axis", "gear", "keep_placement"):
                continue
            field = {**manifest["$defs"].get(field.get("$ref", "").split("/")[-1], {}), **field}
            if "oneOf" in field:
                values = [option["const"] for option in field["oneOf"]]
            elif field["type"] == "boolean":
                values = [True, False]
            else:
                low, high, default = field["minimum"], field["maximum"], field["default"]
                values = [low, high, default, low - 1, high + 1, default + 1, default * 1.5, "text"]
            tried += [{key: value} for value in values]
        extra = {"bore": 10, "keyway": True} if "keyway" in fields else {"bore": 4} if "bore" in fields else {}
        tried += [extra, {**extra, "preset": "printing", "backlash": 1}]
        for key, values in (("tooth_style", ["helical", "herringbone"]), ("starts", [2, 8]), ("helix_angle", [0, 1e-9, 1e-6, 25])):
            if key in fields:
                tried += [{**extra, key: value, "hand": hand} for value in values for hand in ("right", "left")]
        for params in tried:
            for place in places if params in ({}, extra) or len(params) > 2 else places[:2]:
                yield {"entry": entry["name"], "params": {**params, **place}}


def without_editing(made):
    """What is left without what editing has added."""
    added = [call[0] for call in made["calls"] if call[0].startswith("storage.")]
    if added:
        assert added == ADDED_CALLS and made["result"]["ok"].pop("gear") > 0, made
        made["calls"] = [call for call in made["calls"] if call[0] not in added]
    return made


if __name__ == "__main__":
    revision = sys.argv[1] if len(sys.argv) > 1 else RELEASED
    tried = list(cases())
    with tempfile.TemporaryDirectory() as tmp:
        archive = subprocess.run(["git", "archive", revision, "first-gear-maker-src"], cwd=ROOT, capture_output=True, check=True).stdout
        with tarfile.open(fileobj=io.BytesIO(archive)) as tar:
            tar.extractall(tmp, filter="data")
        before = run(os.path.join(tmp, "first-gear-maker-src"), os.path.join(tmp, "before"), tried)
        after = run(os.path.join(ROOT, "first-gear-maker-src"), os.path.join(tmp, "after"), tried)
    assert len(before) == len(after) == len(tried)
    different = made = calls = 0
    for case, old, new in zip(tried, before, after):
        old, new = without_editing(old), without_editing(new)
        made += "ok" in old["result"]
        calls += len(old["calls"])
        if old != new:
            different += 1
            if different <= 5:
                print("DIFFERENT: %s" % json.dumps(case))
                print("  before: %s\n  after:  %s" % (json.dumps(old["result"])[:400], json.dumps(new["result"])[:400]))
                print("  first different call: %s" % json.dumps(next((p for p in zip(old["calls"], new["calls"]) if p[0] != p[1]), None))[:800])
    print("%d cases (%d gears, %d refusals), %d calls and messages: %d different from %s"
          % (len(tried), made, len(tried) - made, calls, different, revision))
    sys.exit(1 if different else 0)
