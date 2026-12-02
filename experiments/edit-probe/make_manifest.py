"""Writes edit-probe/plugin.json (doc/11-reedit-and-origin-recheck.md).

    python make_manifest.py
"""
import json
import os

HERE = os.path.dirname(os.path.abspath(__file__))
EMPTY = {"type": "object", "properties": {}}
num = lambda title, default: {"type": "number", "title": title, "default": default, "unit": "mm"}
MAKE = {"type": "object", "x-solidcraft-field-order": "declared", "properties": {
    "size": num("Height", 10), "x": num("X", 0), "y": num("Y", 0), "z": num("Z", 0),
    "op": {"type": "integer", "title": "Operation (0 = new)", "default": 0}}}
m = {"id": "edit-probe", "name": "Edit Probe", "version": "0.1.0",
     "description": "Experiment: read the selection, keep parameters in the design, reopen a filled form.",
     "capabilities": ["commands@0.2", "forms@0.1", "storage@0.1"], "min_host_version": "0.50.0",
     "runtime": {"module": "edit-probe.wasm", "data_format": 1,
                 "commands": ["inspect.measure", "selection.get", "solid.cylinder", "storage.get", "storage.patch",
                              "timeline.edit"],
                 "entries": [{"name": "look", "slots": [{"kind": "menu", "name": "Look at Selection"}], "effect": "edit", "input_schema": EMPTY},
                             {"name": "make", "slots": [{"kind": "menu", "name": "Make Cylinder"}], "effect": "edit", "input_schema": MAKE},
                             {"name": "edit", "slots": [{"kind": "menu", "name": "Edit Cylinder"}], "effect": "edit", "input_schema": EMPTY},
                             {"name": "here", "slots": [{"kind": "menu", "name": "Cylinder Here"}], "effect": "edit", "input_schema": EMPTY}],
                 "limits": {"fuel": 1000000000, "memory_mib": 32, "deadline_ms": 10000}}}
with open(os.path.join(HERE, "edit-probe", "plugin.json"), "w", encoding="utf-8", newline="\n") as fh:
    fh.write(json.dumps(m, indent=2) + "\n")
