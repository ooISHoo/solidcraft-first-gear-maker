"""Writes the manifests of the two experiment packages (doc/06-point-and-axis-picking.md).

- pick-probe/   the first probe: documented selection categories only.
- pick-probe-b/ the second: also tries the undocumented categories (axis, plane,
  construction_point, vertex), one test entry per category, and a `place` whose position
  defaults to the origin and whose axis can be an origin axis from a dropdown.

    python make_manifest.py
"""
import json
import os

HERE = os.path.dirname(os.path.abspath(__file__))
COMMANDS = ["inspect.measure", "model.edges", "model.faces", "sketch.inspect", "solid.cylinder"]
LIMITS = {"fuel": 1000000000, "memory_mib": 32, "deadline_ms": 10000}


def selection(title, description, accept):
    return {"type": "array", "title": title, "description": description, "maxItems": 1,
            "x-solidcraft-selection": {"version": 1, "accept": accept}}


def common():
    return {
        "flip": {"type": "boolean", "title": "Flip axis", "default": False},
        "size": {"type": "number", "title": "Marker length", "default": 20, "minimum": 1, "maximum": 1000, "unit": "mm"},
        "echo": {"type": "boolean", "title": "Show the received picks (does not run)", "default": False},
    }


def place(point_accept, axis_accept, with_default):
    props = {"point": selection("Position", "Nothing picked: the origin", point_accept),
             "axis": selection("Axis", "Nothing picked: the default axis below", axis_accept)}
    if with_default:
        props["axis_default"] = {"type": "string", "title": "Default axis", "default": "auto", "oneOf": [
            {"const": "auto", "title": "Auto (follow the position pick, else Z)"},
            {"const": "x", "title": "X axis"}, {"const": "y", "title": "Y axis"}, {"const": "z", "title": "Z axis"}]}
    props.update(common())
    return {"type": "object", "x-solidcraft-field-order": "declared", "properties": props}


def manifest(plugin_id, name, description, entries):
    return {"id": plugin_id, "name": name, "version": "0.1.0", "description": description,
            "capabilities": ["commands@0.2"], "min_host_version": "0.50.0",
            "runtime": {"module": plugin_id + ".wasm", "commands": COMMANDS, "entries": entries, "limits": LIMITS}}


def write(plugin_id, m):
    folder = os.path.join(HERE, plugin_id)
    os.makedirs(folder, exist_ok=True)
    with open(os.path.join(folder, "plugin.json"), "w", encoding="utf-8", newline="\n") as fh:
        fh.write(json.dumps(m, ensure_ascii=False, indent=2) + "\n")


DOCUMENTED_POINT = ["sketch_point", "edge", "face"]
DOCUMENTED_AXIS = ["edge", "face", "sketch_curve"]

write("pick-probe", manifest("pick-probe", "Pick Probe", "Experiment: puts a marker (a cylinder) at a point and along an axis picked in the viewport.", [
    {"name": "place", "effect": "edit", "input_schema": place(DOCUMENTED_POINT, DOCUMENTED_AXIS, False)}]))

tests = [{"name": "t-" + cat.replace("_", "-"), "effect": "edit", "input_schema": {
    "type": "object", "properties": {"pick": selection(cat, "Takes this category only", [cat])}}}
    for cat in ["axis", "plane", "construction_point", "vertex"]]
write("pick-probe-b", manifest("pick-probe-b", "Pick Probe B", "Experiment: can the origin, origin axes, construction axes and vertices be picked too?", [
    {"name": "place", "effect": "edit", "input_schema": place(DOCUMENTED_POINT + ["vertex", "construction_point"], DOCUMENTED_AXIS + ["axis", "plane"], True)},
    {"name": "place-safe", "effect": "edit", "input_schema": place(DOCUMENTED_POINT, DOCUMENTED_AXIS, True)},
] + tests))
print("wrote pick-probe/plugin.json and pick-probe-b/plugin.json")
