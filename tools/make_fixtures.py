"""Writes the saved gears that the real-host cases of editing start from, and those cases for the
seven types other than the spur gear, into first-gear-maker/tests:

- `gear-with-hole.sc`: the spur gear; its cases (`edit-spur*`, `error-edit-*`) are written by hand;
- `<entry>-with-hole.sc`: a gear with a later hole;
- `edit-<entry>.json`: a changed gear, which must be like a newly made one with the same hole;
- `error-edit-<entry>-list.json`: a change of the feature list, which must be refused.

The designs are saved without SolidCraft's cache, so they stay small. The expected volume and
bounding box are measured on a new gear, not on an edited one.

Build the plugin first. Run this again when the records or the gears' features change. It starts
`solidcraft-cli mcp --headless`, like check_edit.py, which also has the gears' values.

    python tools/make_fixtures.py
"""
import json
import os
import shutil
import tempfile

from check_edit import PLUGIN, TYPES, Session, hole, small_hole

TESTS = os.path.join(PLUGIN, "tests")


def save(s, tmp, name):
    path = os.path.join(tmp, name)
    s.run("file.save", path=path, cache=False, compression="compact")
    shutil.copyfile(path, os.path.join(TESTS, name))
    print("%s: %d bytes" % (name, os.path.getsize(path)))


def case(name, **what):
    with open(os.path.join(TESTS, name + ".json"), "w", encoding="utf-8", newline="\n") as fh:
        fh.write(json.dumps(what, indent=2) + "\n")


def rounded(numbers):
    return [round(n, 4) + 0.0 for n in numbers]


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        s = Session(tmp)
        s.new()
        s.spur(module=2, teeth=20, width=10, bore=0)
        hole(s, 10, z=10)
        save(s, tmp, "gear-with-hole.sc")
        for form in TYPES:
            entry = form.entry
            if entry == "spur":
                continue
            s.new()
            made = s.entry(entry, form.second)
            small_hole(s, form, form.second)
            volume, box = s.bodies()[made["body"]]
            del made["gear"], made["notes"]
            expected = {"reply": {"result": {**made, "edited": True}},
                        "model": {"body_count": 1, "bodies": [{"name": made["body"], "volume_mm3": round(volume, 3),
                                                               "bbox": {"min": rounded(box[:3]), "max": rounded(box[3:])}}]},
                        "tolerance": 0.0002}
            s.new()
            gear = s.entry(entry, form.first)["gear"]
            small_hole(s, form, form.first)
            design = entry + "-with-hole.sc"
            save(s, tmp, design)
            case("edit-" + entry, entry=entry, design=design, params={**form.second, "gear": gear}, expect=expected)
            change, text = form.lists[0]
            case("error-edit-%s-list" % entry, entry=entry, design=design, params={**form.params(change), "gear": gear},
                 expect={"error": "invalid_input", "message": text})
        s.close()
