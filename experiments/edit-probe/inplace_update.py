"""Can a gear be changed in place, keeping its feature ids? (doc/11-reedit-and-origin-recheck.md)

For each case: make a gear with the first parameters, then give it the geometry of the second by
inserting new sketches before the old ones, pointing the gear's features at them (timeline.edit)
and deleting the old sketches. The volume must match a gear made with the second parameters.
`spur` is also run with a hole made after the gear, which must survive. Headless; writes only to a
temporary folder.

    python inplace_update.py
"""
import json
import math
import os
import subprocess
import tempfile
import zipfile

GEARS = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "first-gear-maker"))
TMP = tempfile.mkdtemp()
DOC = {"command": "document.inspect", "params": {"timeline": "summary", "measure": True}}
HOLE = {"command": "solid.hole", "params": {"position": [10, 0, 10], "diameter": 3, "through": True}}


def tmp(name):
    return os.path.join(TMP, name)


def run(commands, load=None, save=None):
    with open(tmp("s.json"), "w") as fh:
        json.dump({"commands": commands}, fh)
    args = ["solidcraft-cli", "run", tmp("s.json"), "--results", "--quiet", "--json-out", tmp("o.json")]
    args += ["--in", load] if load else []
    args += ["--save", save] if save else []
    done = subprocess.run(args, capture_output=True, text=True, encoding="utf-8")
    if done.returncode:
        return None, done.stderr.strip()[:300]
    with open(tmp("o.json"), encoding="utf-8") as fh:
        return json.load(fh), ""


def features(path):
    return json.loads(zipfile.ZipFile(path).read("document.json"))["features"]


def volume(doc):
    return round(sum(b["volume_mm3"] for b in doc["bodies"]), 1)


APPROVAL = run([{"command": "plugin.inspect", "params": {"path": GEARS}}])[0][0]["approval"]


def gear(entry, params):
    return {"command": "plugin.run", "params": {"path": GEARS, "approval": APPROVAL, "entry": entry, "params": params}}


CASES = [
    ("spur", {"teeth": 20}, {"teeth": 30, "width": 14, "bore": 8}),
    ("spur", {"teeth": 20}, {"teeth": 20, "position": [[30, 0, 5]], "axis": [[1, 0, 0]]}),
    ("spur", {"teeth": 30, "bore": 0}, {"teeth": 30, "bore": 10, "keyway": True}),
    ("helical", {"teeth": 20}, {"teeth": 24, "width": 14, "helix_angle": 25}),
    ("helical", {"teeth": 20, "hand": "right"}, {"teeth": 20, "hand": "left"}),
    ("herringbone", {"teeth": 20}, {"teeth": 24}),
    ("internal", {"teeth": 40}, {"teeth": 44, "width": 14}),
    ("internal", {"teeth": 40}, {"teeth": 40, "tooth_style": "helical"}),
    ("rack", {"teeth": 10}, {"teeth": 12, "width": 14}),
    ("rack", {"teeth": 10}, {"teeth": 10, "helix_angle": 15}),
    ("bevel", {"teeth": 20}, {"teeth": 24}),
    ("worm", {"length": 40}, {"length": 50, "diameter_factor": 12}),
    ("worm", {"starts": 1}, {"starts": 2}),
    ("worm-wheel", {"teeth": 30}, {"teeth": 34}),
]


# Every field that names a sketch by id. Miss one and the old sketch still has a dependent: deleting
# it then silently deletes the gear too, so `case` stops when timeline.dependents reports anything.
SKETCH_KEYS = ("sketch", "profile_sketch", "path_sketch")


def update(old, new, definitions, names):
    """The commands that turn the features `old` into `new` (same types, in the same order)."""
    ids = {b["id"]: 1000 + i for i, b in enumerate(new) if b["type"] == "sketch"}

    def remap(v):
        if isinstance(v, dict):
            return {k: ids.get(x, x) if k in SKETCH_KEYS and isinstance(x, int) else remap(x) for k, x in v.items()}
        if isinstance(v, list):
            return [remap(x) for x in v]
        return names.get(v, v) if isinstance(v, str) else v

    commands, stale = [], []
    for i, (a, b) in enumerate(zip(old, new)):
        if b["type"] == "sketch":
            commands.append({"command": "timeline.rollback", "params": {"position": i + len(stale)}})
            commands.append({"command": "timeline.add", "params": {"feature": {**remap(b), "id": ids[b["id"]]}}})
            stale.append(a["id"])
    commands.append({"command": "timeline.rollback", "params": {"position": "end"}})
    for a, b, d in zip(old, new, definitions):
        if b["type"] != "sketch":
            fields = {k: v for k, v in remap(d).items() if k not in ("body_names", "requested_body_names", "param_names")}
            commands.append({"command": "timeline.edit", "params": {"feature": a["id"], "set": fields}})
    ask = [{"command": "timeline.dependents", "params": {"feature": i}} for i in stale]
    return commands + ask, [{"command": "timeline.delete", "params": {"features": stale}}, DOC]


def case(entry, first, second, hole=False):
    made, error = run([gear(entry, first)] + ([HOLE] if hole else []) + [DOC], save=tmp("a.sc"))
    want, error2 = run([gear(entry, second), DOC], save=tmp("b.sc"))
    if not made or not want:
        return "could not be made: " + error + error2
    new = features(tmp("b.sc"))
    everything = features(tmp("a.sc"))
    old = everything[:-1] if hole else everything
    types = [[f["type"] for f in fs] for fs in (old, new)]
    if types[0] != types[1]:
        return f"different features: {types[0]} -> {types[1]}"
    inspected, _ = run([{"command": "timeline.inspect", "params": {"feature": f["id"]}} for f in new], load=tmp("b.sc"))
    names = dict(zip([b["name"] for b in want[-1]["bodies"]], [b["name"] for b in made[-1]["bodies"]]))
    edits, finish = update(old, new, [x["definition"] for x in inspected], names)
    got, error = run(edits, load=tmp("a.sc"), save=tmp("c.sc"))
    if not got:
        return "FAILED: " + error
    if left := [r for r in got if r.get("deleted_with_it") or r.get("would_fail")]:
        return f"STILL IN USE: {left}"
    got, error = run(finish, load=tmp("c.sc"))
    if not got:
        return "FAILED: " + error
    target = volume(want[-1]) - (math.pi * 1.5 ** 2 * 14 if hole else 0)
    match = abs(volume(got[-1]) - target) < 0.2
    return f"{'ok' if match else 'WRONG VOLUME'}: {volume(got[-1])} mm3, expected {target:.1f}"


if __name__ == "__main__":
    print("spur + hole after it:", case("spur", {"teeth": 20}, {"teeth": 30, "width": 14, "bore": 8}, hole=True))
    for entry, first, second in CASES:
        print(entry, first, "->", second, ":", case(entry, first, second))
