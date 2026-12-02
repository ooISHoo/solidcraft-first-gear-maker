"""Checks editing gears on the real SolidCraft, without its window (doc/11).

`plugin test` runs an entry once per case. Here a session goes on after a refused run, so the
script can edit the same gear again and again, undo, save and reopen, and check that a refusal
changed nothing. What is expected comes from gears newly made with the same values. The first
checks look closely at the spur gear; those for all types (from "Every gear type" on) are run for
each form of each gear in FORMS. They compare volume, bounding box, feature definitions and, with
`inspect.compare`, the shape itself: a wrong hand or phase has the same volume.

It starts `solidcraft-cli mcp --headless`, so it never reaches the app or the installed plugins,
and it writes only to a temporary folder, which it removes. Build the plugin first
(doc/03-build-test-install.md).

    python tools/check_edit.py            all checks (doc/11 says how long they take)
    python tools/check_edit.py keyway     only those with "keyway" in their name
    python tools/check_edit.py worm       ... or only the checks of those forms
"""
import json
import math
import os
import subprocess
import sys
import tempfile
import time

PLUGIN = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "first-gear-maker"))
SMALL = {"teeth": 12, "width": 6, "bore": 0}
HOLE = math.pi * 1.5 ** 2  # the area of a 3 mm hole
CHECKS = []


class Failed(Exception):
    """A command refused; the text says why."""


class Session:
    """A SolidCraft session without a window, kept open across refused commands."""

    def __init__(self, folder):
        args = ["solidcraft-cli", "mcp", "--headless", "--structured", "--allow-path", PLUGIN, "--allow-path", folder]
        self.process = subprocess.Popen(args, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True, encoding="utf-8")
        self.sent = 0
        hello = {"protocolVersion": "2025-03-26", "capabilities": {}, "clientInfo": {"name": "check_edit", "version": "1"}}
        self.request("initialize", hello)
        self.send({"method": "notifications/initialized", "params": {}})
        self.approval = self.run("plugin.inspect", path=PLUGIN)["approval"]

    def send(self, message):
        self.process.stdin.write(json.dumps({"jsonrpc": "2.0", **message}) + "\n")
        self.process.stdin.flush()

    def request(self, method, params):
        self.sent += 1
        self.send({"id": self.sent, "method": method, "params": params})
        for line in self.process.stdout:
            reply = json.loads(line)
            if reply.get("id") == self.sent:
                if "error" in reply:
                    raise Failed(json.dumps(reply["error"]))
                return reply["result"]
        raise SystemExit("solidcraft-cli ended")

    def run(self, command, /, **params):
        result = self.request("tools/call", {"name": "call_command", "arguments": {"id": command, "params": params}})
        if result.get("isError"):
            raise Failed(" ".join(part.get("text", "") for part in result["content"]))
        return result["structuredContent"]["result"]

    def entry(self, name, params, **options):
        return self.run("plugin.run", path=PLUGIN, approval=self.approval, entry=name, params=params, **options)["result"]

    def spur(self, **params):
        return self.entry("spur", params)

    def close(self):
        self.process.stdin.close()
        self.process.wait()

    # What the design holds.

    def new(self):
        self.run("file.new")

    def timeline(self):
        return self.run("document.inspect", timeline="summary", bodies="names")["timeline"]

    def names(self):
        return {f["id"]: f["name"] for f in self.timeline()}

    def problems(self):
        return [f for f in self.timeline() if f.get("error") or f.get("warning")]

    def bodies(self):
        """Volume and bounding box of each body, by name."""
        bodies = self.run("document.inspect", timeline=False, measure=True)["bodies"]
        return {b["name"]: (b["volume_mm3"], b["bbox"]["min"] + b["bbox"]["max"]) for b in bodies}

    def records(self):
        return (self.run("storage.get", plugin="first-gear-maker")["document"] or {}).get("gears", {})

    def record(self, gear):
        return self.records()[str(gear)]

    def features(self, gear):
        """The gear's feature ids, by what they are in the gear."""
        return {f["role"]: f["id"] for f in self.record(gear)["features"]}

    def state(self):
        """Everything a refused run must leave alone."""
        design = self.run("document.inspect", measure=True, sketch_counts=True)
        for feature in design["timeline"]:
            del feature["ms"]
        return {"design": {k: design[k] for k in ("bodies", "marker", "sketches", "timeline", "undo")}, "records": self.records()}


def check(function):
    CHECKS.append(function)
    return function


def close(a, b, tolerance=2e-6):
    return abs(a - b) <= max(tolerance * max(abs(a), abs(b)), 1e-5)


def same(got, want, removed=0.0):
    """Whether two bodies agree, where `got` has `removed` mm3 less."""
    assert close(got[0] + removed, want[0]), "volume %.4f + %.4f, expected %.4f" % (got[0], removed, want[0])
    assert all(close(a, b) for a, b in zip(got[1], want[1])), "bounding box %s, expected %s" % (got[1], want[1])


def fresh(s, **params):
    """The size of a gear newly made with these values. Starts a new design."""
    s.new()
    body = s.spur(**params)["body"]
    return s.bodies()[body]


def refused(s, text, run):
    """Checks that `run` is refused with `text` and changes nothing."""
    before = s.state()
    try:
        done = run()
    except Failed as error:
        assert text in str(error), "refused for another reason: %s" % error
        after = s.state()
        assert after == before, "the refused run changed %s" % [k for k in ("design", "records") if after[k] != before[k]]
        return str(error)
    raise AssertionError("not refused: %s" % done)


def hole(s, x, y=0, z=6):
    return s.run("solid.hole", position=[x, y, z], diameter=3, through=True)["feature"]


# -------------------------------------------------------------------------------------------------


@check
def update_again_and_again_with_a_later_hole(s, tmp):
    sizes = [{"teeth": 20, "width": 10, "bore": 0}, {"teeth": 30, "width": 14, "bore": 8}, {"teeth": 18, "width": 7, "bore": 5, "profile_shift": 0.2},
             {"teeth": 18, "width": 9, "bore": 5, "preset": "printing"}, {"teeth": 20, "width": 10, "bore": 0}]
    want = [fresh(s, **size) for size in sizes]
    s.new()
    made = s.spur(**sizes[0])
    later = hole(s, 10, z=10)
    for size, expected in zip(sizes[1:], want[1:]):
        done = s.spur(gear=made["gear"], **size)
        assert done["edited"] is True and done["gear"] == made["gear"], done
        same(s.bodies()[done["body"]], expected, HOLE * size["width"])
        assert not s.problems() and len(s.timeline()) == 3 and s.timeline()[-1]["id"] == later, s.timeline()
        record = s.record(made["gear"])
        assert record["params"]["teeth"] == size["teeth"] and record["params"].get("preset") == size.get("preset", "custom"), record
        assert s.features(made["gear"]) == {"profile sketch": s.timeline()[0]["id"], "extrude": made["gear"]}, record
    assert len(s.bodies()) == 1
    # The design is what it was at first, except for the sketch ids.
    assert s.names()[made["gear"]] == "Spur Gear m2 z20" and list(s.bodies()) == ["Spur Gear m2 z20"], s.names()


@check
def the_known_case_of_doc_11(s, tmp):
    s.new()
    made = s.spur(teeth=20, width=10, bore=0)
    hole(s, 10, z=10)
    done = s.spur(gear=made["gear"], teeth=30, width=14, bore=8)
    volume = s.bodies()[done["body"]][0]
    assert abs(volume - 38415.2) < 0.1, volume


@check
def undo_and_redo_take_the_record_along(s, tmp):
    s.new()
    made = s.spur(**SMALL)
    hole(s, 8)
    before = s.state()
    s.spur(gear=made["gear"], teeth=16, width=8, bore=4)
    edited = s.state()
    assert edited["design"]["undo"] == before["design"]["undo"] + 1, "not one undo step"
    s.run("edit.undo")
    assert s.state() == before
    s.run("edit.redo")
    assert s.state() == edited
    s.run("edit.undo")
    want = s.spur(gear=made["gear"], teeth=14, width=6, bore=0)
    got = s.bodies()[want["body"]]
    same(got, fresh(s, teeth=14, width=6, bore=0), HOLE * 6)


@check
def save_reopen_and_edit(s, tmp):
    want = fresh(s, teeth=15, width=9, bore=4)
    s.new()
    made = s.spur(**SMALL, position=[[1 / 3, -2 / 7, 0.1]], axis=[[1, 2, 3]])
    s.spur(gear=made["gear"], teeth=13, width=6, bore=0)
    before = s.state()
    path = os.path.join(tmp, "gear.sc")
    s.run("file.save", path=path)
    s.new()
    s.run("doc.open", path=path)
    assert s.records() == before["records"]
    done = s.spur(gear=made["gear"], teeth=15, width=9, bore=4)
    assert close(s.bodies()[done["body"]][0], want[0])
    assert s.record(made["gear"])["placement"] == before["records"][str(made["gear"])]["placement"]


@check
def keyway_size_change(s, tmp):
    first = {"teeth": 20, "width": 6, "keyway": True}
    for start, end in ((8, 24), (24, 8)):
        want = fresh(s, bore=end, **first)
        s.new()
        made = s.spur(bore=start, **first)
        later = hole(s, 15.5)
        done = s.spur(bore=end, gear=made["gear"], **first)
        same(s.bodies()[done["body"]], want, HOLE * 6)
        order = [made["gear"] if f["type"] == "ExtrudeFeature" and f["name"].endswith("z20") else f["id"] for f in s.timeline()]
        record = s.features(made["gear"])
        assert order == [record["profile sketch"], record["extrude"], record["keyway sketch"], record["keyway cut"], later], (order, record)
        assert not s.problems(), s.problems()


@check
def keyway_added_or_removed_is_refused(s, tmp):
    s.new()
    plain = s.spur(teeth=20, bore=10)
    keyed = s.spur(teeth=20, bore=10, keyway=True)
    refused(s, "can't be added", lambda: s.spur(gear=plain["gear"], teeth=20, bore=10, keyway=True))
    refused(s, "can't be removed", lambda: s.spur(gear=keyed["gear"], teeth=20, bore=10))
    refused(s, "can't be removed", lambda: s.spur(gear=keyed["gear"], teeth=20, bore=0, keyway=True))


@check
def moved_and_tilted_gears_stay_in_place(s, tmp):
    places = [{"position": [[30, -10, 5]]}, {"axis_default": "x", "flip_axis": True}, {"flip_axis": True},
              {"position": [[1 / 3, 1e3 / 7, -0.1]], "axis": [[1, 2, 3]]}, {"axis": [[1e-5, 0, 1]]}]
    for place in places:
        want = fresh(s, teeth=14, width=8, bore=6, keyway=True, **place)
        s.new()
        made = s.spur(teeth=20, width=8, bore=6, keyway=True, **place)
        kept = s.record(made["gear"])["placement"]
        for teeth in (12, 17, 12, 14):
            # These two would choose another axis, but the placement is kept.
            done = s.spur(gear=made["gear"], teeth=teeth, width=8, bore=6, keyway=True, axis_default="y", flip_axis=False)
            assert done["placement"] == made["placement"], done
            assert s.record(made["gear"])["placement"] == kept, "the placement drifted: %s" % place
        same(s.bodies()[done["body"]], want)


@check
def the_placement_can_be_changed(s, tmp):
    size = {"teeth": 14, "width": 8, "bore": 6, "keyway": True}
    places = [{"position": [[30, -10, 5]], "axis": [[1, 2, 3]]}, {"axis_default": "x"}, {}]
    want = [fresh(s, **size, **place) for place in places]
    s.new()
    made = s.spur(**size)
    for place, expected in zip(places, want):
        done = s.spur(gear=made["gear"], keep_placement=False, **size, **place)
        same(s.bodies()[done["body"]], expected)
    # Back at the origin, and a later edit keeps that.
    assert done["placement"] == made["placement"]
    done = s.spur(gear=made["gear"], **size)
    same(s.bodies()[done["body"]], want[-1])
    for given in ({"position": [[1, 0, 0]]}, {"axis": [[0, 1, 0]]}):
        refused(s, "Keep placement off", lambda: s.spur(gear=made["gear"], **size, **given))


@check
def the_second_of_two_identical_gears(s, tmp):
    first = {"teeth": 14, "width": 6, "bore": 8, "keyway": True}
    want = fresh(s, teeth=18, width=6, bore=10, keyway=True)
    s.new()
    one, two = s.spur(**first), s.spur(**first)
    assert two["body"] == "Spur Gear m2 z14 (2)", two
    kept, record = s.bodies()[one["body"]], s.record(one["gear"])
    # The same size: the names stay as they are, also the " (2)".
    assert s.spur(gear=two["gear"], **{**first, "width": 7})["body"] == two["body"]
    done = s.spur(gear=two["gear"], teeth=18, width=6, bore=10, keyway=True)
    assert done["body"] == "Spur Gear m2 z18" and set(s.bodies()) == {one["body"], done["body"]}, s.bodies()
    same(s.bodies()[done["body"]], want)
    assert s.bodies()[one["body"]] == kept and s.record(one["gear"]) == record, "the first gear changed"
    assert s.run("timeline.inspect", feature=s.features(one["gear"])["keyway cut"])["definition"]["targets"] == [one["body"]]
    assert not s.problems(), s.problems()
    # The first one follows: every name it wants is taken.
    last = s.spur(gear=one["gear"], teeth=18, width=6, bore=10, keyway=True)
    assert last["body"] == "Spur Gear m2 z18 (2)" and s.names()[one["gear"]] == "Spur Gear m2 z18 (2)", (last, s.names())
    same(s.bodies()[last["body"]], want)


@check
def names_the_user_gave_stay(s, tmp):
    first, second = {"teeth": 14, "width": 6, "bore": 8, "keyway": True}, {"teeth": 18, "width": 6, "bore": 10, "keyway": True}
    s.new()
    made = s.spur(**first)
    old = s.features(made["gear"])
    s.run("body.rename", body=made["body"], name="Drive")
    s.run("timeline.rename", feature=old["profile sketch"], name="Teeth")
    s.run("timeline.rename", feature=old["keyway cut"], name="Key slot")
    done = s.spur(gear=made["gear"], **second)
    new, names = s.features(made["gear"]), s.names()
    assert done["body"] == "Drive" and list(s.bodies()) == ["Drive"], s.bodies()
    assert [names[new[role]] for role in ("profile sketch", "extrude", "keyway sketch", "keyway cut")] == \
        ["Teeth", "Spur Gear m2 z18", "Spur Gear m2 z18 Keyway Sketch", "Key slot"], names
    done = s.spur(gear=made["gear"], **first)
    new, names = s.features(made["gear"]), s.names()
    assert done["body"] == "Drive" and [names[new[role]] for role in ("profile sketch", "extrude", "keyway cut")] == ["Teeth", "Spur Gear m2 z14", "Key slot"], names


@check
def folders_are_kept(s, tmp):
    first, second = {"teeth": 14, "width": 6, "bore": 8, "keyway": True}, {"teeth": 18, "width": 6, "bore": 8, "keyway": True}

    def folder(group):
        return s.run("timeline.inspect", group=group)

    def gear():
        s.new()
        s.run("solid.box", length=5, width=5, height=5, corner=[40, 0, 0])
        made = s.spur(**first)
        return made["gear"], s.record(made["gear"])

    def features(gear):
        return sorted(s.features(gear).values())

    # The folder keeps its name: a plugin can't find out whether the folder is still there.
    id, record = gear()
    s.spur(gear=id, **second)
    assert folder(record["folder"]["id"])["name"] == "Spur Gear m2 z14" and sorted(folder(record["folder"]["id"])["features"]) == features(id)
    # Renamed, inside another folder.
    id, record = gear()
    s.run("timeline.rename_group", group=record["folder"]["id"], name="Mine")
    outer = s.run("timeline.group", name="Outer", groups=[record["folder"]["id"]])["group"]
    s.spur(gear=id, **second)
    now = folder(record["folder"]["id"])
    assert (now["name"], now["parent"], sorted(now["features"])) == ("Mine", outer, features(id)), now
    # Removed: the sketches go into no folder. Grouped again by the user: into that folder.
    id, record = gear()
    s.run("timeline.ungroup", group=record["folder"]["id"])
    s.spur(gear=id, **second)
    mine = s.run("timeline.group", name="Mine", features=features(id))["group"]
    s.spur(gear=id, **first)
    assert folder(mine)["name"] == "Mine" and sorted(folder(mine)["features"]) == features(id), folder(mine)
    # A known limit: a sketch that is the last feature in its folder (here, the only one) leaves it.
    id, record = gear()
    s.run("timeline.ungroup", group=record["folder"]["id"])
    mine = s.run("timeline.group", name="Mine", features=[s.features(id)["profile sketch"]])["group"]
    s.spur(gear=id, **second)
    try:
        print("      a sketch alone in its folder: the folder then has", folder(mine)["features"])
    except Failed as error:
        print("      a sketch alone in its folder:", str(error)[:100])


@check
def other_features_between_and_before(s, tmp):
    first, second = {"teeth": 20, "width": 6, "bore": 8, "keyway": True}, {"teeth": 24, "width": 6, "bore": 10, "keyway": True}
    want = fresh(s, **second)
    s.new()
    box = s.run("solid.box", length=5, width=5, height=5, corner=[40, 0, 0])["feature"]
    made = s.spur(**first)
    s.run("timeline.ungroup", group=s.record(made["gear"])["folder"]["id"])
    s.run("timeline.rollback", feature=made["gear"])
    between = hole(s, 12)
    s.run("timeline.rollback", position="end")
    last = hole(s, -12)
    s.run("timeline.reorder", feature=s.features(made["gear"])["keyway sketch"], position=1)
    done = s.spur(gear=made["gear"], **second)
    record = s.features(made["gear"])
    order = [f["id"] for f in s.timeline()]
    assert order == [box, record["keyway sketch"], record["profile sketch"], made["gear"], between, record["keyway cut"], last], (order, record)
    same(s.bodies()[done["body"]], want, 2 * HOLE * 6)
    assert not s.problems(), s.problems()


@check
def a_rolled_back_timeline_is_refused(s, tmp):
    s.new()
    made = s.spur(**SMALL)
    hole(s, 8)
    for position in (2, 1, 0):
        s.run("timeline.rollback", position=position)
        refused(s, "rolled back", lambda: s.spur(gear=made["gear"], **SMALL))
        assert s.run("document.inspect")["marker"] == position


@check
def deleted_suppressed_or_changed_features_are_refused(s, tmp):
    keyed = {"teeth": 14, "width": 6, "bore": 8, "keyway": True}

    def after(text, change):
        s.new()
        made = s.spur(**keyed)
        change(made, s.features(made["gear"]))
        print("     ", refused(s, text, lambda: s.spur(gear=made["gear"], **keyed))[:200])

    def other_sketch(made, features):
        other = s.spur(**keyed)["gear"]
        s.run("timeline.ungroup", group=s.record(other)["folder"]["id"])
        sketch = s.features(other)["profile sketch"]
        s.run("timeline.reorder", feature=sketch, position=0)
        s.run("timeline.redefine", feature=features["extrude"], command="solid.extrude", params={"sketch": sketch, "distance": 6, "operation": "new"})

    after("was deleted", lambda made, features: s.run("timeline.delete", features=[features["extrude"]]))
    after("was deleted", lambda made, features: s.run("timeline.delete", features=[features["keyway cut"]]))
    after("was deleted", lambda made, features: s.run("timeline.delete", features=[features["profile sketch"]]))
    after("is suppressed", lambda made, features: s.run("timeline.suppress", feature=features["keyway cut"], suppressed=True))
    after("was changed", other_sketch)
    after("was changed", lambda made, features: s.run("timeline.redefine", feature=features["keyway cut"], command="solid.extrude", params={
        "sketch": features["keyway sketch"], "distance": 2, "operation": "new"}))


@check
def what_is_not_an_editable_gear_is_refused(s, tmp):
    s.new()
    refused(s, "is not a gear", lambda: s.spur(gear=1, **SMALL))
    helical = s.entry("helical", {"teeth": 12, "width": 4})
    refused(s, "was made by `helical`: use that entry", lambda: s.spur(gear=helical["gear"], **SMALL))
    refused(s, "is not a gear", lambda: s.spur(gear=1, **SMALL))
    made = s.spur(**SMALL)
    refused(s, "is not a gear", lambda: s.spur(gear=made["gear"] - 1, **SMALL))
    # A copied gear has no record of its own.
    s.run("timeline.copy", features=list(s.features(made["gear"]).values()))
    s.run("timeline.paste", translate=[50, 0, 0])
    copy = s.timeline()[-1]["id"]
    refused(s, "is not a gear", lambda: s.spur(gear=copy, **SMALL))
    refused(s, "must be at least 0", lambda: s.spur(gear=-1, **SMALL))


@check
def an_edit_that_breaks_a_later_feature_is_refused(s, tmp):
    big = {"teeth": 30, "width": 6, "bore": 0}
    s.new()
    made = s.spur(**big)
    hole(s, 24)
    print("      hole:", refused(s, "would break `Hole1`", lambda: s.spur(gear=made["gear"], **SMALL))[:260])

    s.new()
    made = s.spur(**big)
    edges = s.run("model.edges", body=made["body"])["edges"]
    # A long edge at a corner of a tooth's tip.
    tip = max((e for e in edges if abs(e["length"] - 6) < 1e-6), key=lambda e: e["mid"][0] ** 2 + e["mid"][1] ** 2)
    s.run("solid.fillet", edges=[{"body": made["body"], "index": tip["index"]}], radius=0.2)
    print("      fillet:", refused(s, "Fillet1", lambda: s.spur(gear=made["gear"], **SMALL))[:260])
    # With the same teeth the edge is still there.
    s.spur(gear=made["gear"], teeth=30, width=8, bore=4)
    assert not s.problems(), s.problems()


@check
def a_half_changed_gear_breaks_nothing(s, tmp):
    """Both extrudes change at once. A bore of 24 with the keyway of a bore of 8 would have no
    keyway to put a hole in, and SolidCraft refuses a run at the first error it sees."""
    first = {"teeth": 20, "width": 6, "keyway": True}
    s.new()
    made = s.spur(bore=20, **first)
    edges = s.run("model.edges", body=made["body"])["edges"]
    # The edges along the keyway's corners.
    corners = [e for e in edges if abs(e["length"] - 6) < 1e-6 and abs(abs(e["mid"][0]) - 3) < 1e-6 and abs(e["mid"][1] - 12.8) < 1e-6]
    assert len(corners) == 2, corners
    s.run("solid.fillet", edges=[{"body": made["body"], "index": e["index"]} for e in corners], radius=0.5)
    for bore in (8, 24, 20):
        s.spur(bore=bore, gear=made["gear"], **first)
        assert not s.problems(), s.problems()


@check
def another_use_of_the_sketch_is_refused(s, tmp):
    s.new()
    made = s.spur(**SMALL)
    s.run("solid.extrude", sketch=s.features(made["gear"])["profile sketch"], distance=-3, operation="new", name="Second use")
    # SolidCraft refuses to move the old sketch behind a feature that needs it.
    print("     ", refused(s, "breaks Second use", lambda: s.spur(gear=made["gear"], teeth=14, width=6, bore=0))[:260])
    # It doesn't see a feature that isn't built, but timeline.dependents does.
    s.run("timeline.suppress", feature=s.timeline()[-1]["id"], suppressed=True)
    print("     ", refused(s, "also used by `Second use`", lambda: s.spur(gear=made["gear"], teeth=14, width=6, bore=0))[:260])


@check
def a_gear_joined_to_another_body(s, tmp):
    size = {"teeth": 20, "width": 6, "bore": 0}
    for keep_gear in (True, False):
        s.new()
        made = s.spur(**size)
        s.run("solid.cylinder", diameter=10, height=20, base=[0, 0, 0], operation="new", body_name="Hub")
        target, tool = (made["body"], "Hub") if keep_gear else ("Hub", made["body"])
        s.run("solid.combine", target=target, tools=[tool], operation="join")
        before = s.bodies()
        s.spur(gear=made["gear"], **{**size, "width": 8})
        added = list(s.bodies().values())[0][0] - list(before.values())[0][0]
        assert list(s.bodies()) == list(before) and not s.problems(), (s.bodies(), s.problems())
        print("      %s, 2 mm wider: %.1f mm3 more" % (target, added))
        # The other size has another name, which a body that no longer exists can't get.
        done = s.spur(gear=made["gear"], **{**size, "teeth": 24})
        assert done["body"] == ("Spur Gear m2 z24" if keep_gear else made["body"]) and not s.problems(), done


@check
def a_gear_in_a_component_is_refused(s, tmp):
    """Its component may have been moved, and the edit would put the gear back (doc/11)."""
    size = {"teeth": 14, "width": 6, "bore": 8, "keyway": True}
    s.new()
    part = s.run("component.create", name="Part", grounded=False)
    inside = s.spur(**size)
    s.run("component.activate", component=0)
    outside = s.spur(**size)
    s.run("occurrence.move", occurrence=part["occurrence"], translate=[20, 0, 5])
    print("     ", refused(s, "gears in components", lambda: s.spur(gear=inside["gear"], **size))[:220])
    # The design's own gear can be edited, also while the component is the active one.
    before, components = s.bodies(), s.run("component.list")["components"]
    s.run("component.activate", component=part["component"])
    s.spur(gear=outside["gear"], **size)
    assert s.run("component.list")["components"] == components, "a feature changed its component"
    for name, body in before.items():
        same(s.bodies()[name], body)


@check
def a_preview_run_gives_the_same_gear(s, tmp):
    """Without the app, `preview` only tells the plugin that it is one: the result is kept."""
    s.new()
    made = s.spur(**SMALL)
    before = s.state()
    edit = {"gear": made["gear"], "teeth": 16}
    shown, preview = s.entry("spur", edit, preview=True), s.state()
    s.run("edit.undo")
    assert s.state() == before
    assert s.entry("spur", edit) == shown and s.state() == preview, shown


@check
def edit_gear_reads_the_selection(s, tmp):
    keyed = {"teeth": 14, "width": 6, "bore": 8, "keyway": True}
    no_window = "first-gear-maker.spur"  # a form can't open here, so this is how far it gets
    s.new()
    one, two = s.spur(**keyed), s.spur(**keyed, position=[[50, 0, 0]])
    hole(s, 11)
    box = s.run("solid.box", length=5, width=5, height=5, corner=[80, 0, 0])
    item = {"face": {"type": "face", "body": one["body"], "index": 0}, "edge": {"type": "edge", "body": one["body"], "index": 0},
            "body": {"type": "body", "name": one["body"]}, "other": {"type": "body", "name": two["body"]},
            "box": {"type": "body", "name": box["created_bodies"][0]}}
    features = [{"type": "feature", "id": id} for id in s.features(one["gear"]).values()]

    def edit(text, *items):
        s.run("select.set", items=list(items)) if items else s.run("select.clear")
        return refused(s, text, lambda: s.entry("edit-gear", {}))

    for feature in features:
        edit(no_window, feature)
    for kind in ("face", "edge", "body", "other"):
        edit(no_window, item[kind])
    edit(no_window, {"type": "profile", "sketch": s.features(one["gear"])["profile sketch"], "index": 0})
    print("     ", edit(no_window, item["face"], item["body"], *features)[:200])
    print("     ", edit("the folder itself selects nothing")[:200])
    print("     ", edit("more than one gear", item["body"], item["other"])[:200])
    print("     ", edit("not a gear", item["box"])[:200])
    edit("not a gear", item["body"], item["box"])
    edit("not a gear", {"type": "axis", "name": "Z"})
    s.run("timeline.suppress", feature=s.features(one["gear"])["keyway cut"], suppressed=True)
    print("     ", edit("is suppressed", item["body"])[:200])


# -------------------------------------------------------------------------------------------------
# Every gear type

KEYED = {"bore": 6, "keyway": True}
TOOTH = {"pressure_angle": 25, "profile_shift": 0.4, "backlash": 0.1, "addendum": 0.9, "dedendum": 1.1, "root_fillet": 0.2}
TILTED = {"position": [[1 / 3, -7.5, 1e2 / 7]], "axis": [[1, 2, 3]]}
PLACES = [{"position": [[30, -10, 5]], "axis_default": "x"}, {"axis_default": "y", "flip_axis": True}, {}]


class Form:
    """A gear type in one of its forms. A form always has the same features.

    changes: each of these, applied alone to `first`, must work.
    lists: each of these changes the list of features, so it must be refused; with the field the
    error is about, as the text to look for.
    hole: where a 1.5 mm hole can go that also fits after `second`, by the values. `breaks` leaves
    that hole without material: the whole hole is then outside the gear, or inside its bore.
    """

    def __init__(self, entry, first, second, changes, lists, hole, breaks, name=None):
        self.name, self.entry, self.first, self.second = name or entry, entry, first, second
        self.changes, self.lists, self.hole, self.breaks = changes, lists, hole, breaks

    def params(self, change):
        return {**self.first, **change}


def one_by_one(**values):
    return [{field: value} for field, value in values.items()]


ADD_KEYWAY, NO_KEYWAY = "can't be added", "can't be removed"
NO_KEYWAYS = [({"keyway": False}, NO_KEYWAY), ({"bore": 0}, NO_KEYWAY)]
STYLE, ANGLE, STARTS = "tooth style can't be changed", "straight rack can't be made helical", "number of starts can't be changed"
INTERNAL = {"teeth": 16, "width": 5}
RING = one_by_one(module=2.5, teeth=17, width=7, rim=3, preset="printing", pressure_angle=25, profile_shift=0.3, backlash=0.1, addendum=0.8, dedendum=1.1)
TWISTED = RING + one_by_one(helix_angle=30, hand="left")
RACK = one_by_one(module=2.5, teeth=4, width=8, base_height=7, preset="printing", pressure_angle=25, backlash=0.1, addendum=0.8, dedendum=1.1, root_fillet=0.2)
WORM = one_by_one(module=1.5, diameter_factor=12, length=26, hand="left", bore=3, preset="printing", pressure_angle=25, backlash=0.1)


def worm(starts):
    first = {"starts": starts, "length": 14 + 7 * starts, "bore": 4}
    return Form("worm", first, {**first, "length": first["length"] + 4, "hand": "left"}, WORM if starts < 3 else WORM[2:5],
                [({"starts": n}, STARTS) for n in range(1, 9) if n != starts], lambda p: [5, 0, p["length"]], {**first, "module": 1, "diameter_factor": 5, "bore": 0},
                "worm-%d" % starts)


def cylindrical(entry, keyway, hole=lambda p: [-5.5, 0, p["width"]], first=None, **changes):
    """Spur, helical, herringbone and worm wheel, with or without a keyway."""
    bore = KEYED if keyway else {"bore": 4}
    first = {"teeth": 10, "width": 5, **bore, **(first or {})}
    changes = one_by_one(module=2.5, teeth=11, width=7, **changes, preset="printing") + (
        [{"bore": 7}, {"module": 2.5, "bore": 11}] if keyway else [{"bore": 0}, {"bore": 5}, {"bore": 0, "keyway": True}])
    return Form(entry, first, {**first, "teeth": 11, "width": 7, "module": 2.2}, changes, NO_KEYWAYS if keyway else [({"bore": 6, "keyway": True}, ADD_KEYWAY)],
                hole, {**first, "module": 3, "teeth": 12, "bore": 14} if keyway else {**first, "module": 0.8, "teeth": 8, "bore": 0},
                entry + ("-keyway" if keyway else ""))


HELIX = {"helix_angle": 30, "hand": "left"}
BEVEL = {"teeth": 12, "mate_teeth": 14}
BEVELS = one_by_one(module=2.5, teeth=13, mate_teeth=20, shaft_angle=75, width=4, back_thickness=4, preset="printing", pressure_angle=23, backlash=0.1,
                    addendum=0.9, dedendum=1.1)
FORMS = [
    cylindrical("spur", False, **TOOTH),
    cylindrical("spur", True, **TOOTH),
    cylindrical("helical", False, **HELIX, **TOOTH),
    cylindrical("helical", True, **HELIX, **TOOTH),
    cylindrical("herringbone", False, **HELIX, **TOOTH),
    cylindrical("herringbone", True, **HELIX, **TOOTH),
    Form("internal", INTERNAL, {**INTERNAL, "width": 7, "rim": 4}, RING, [({"tooth_style": "helical"}, STYLE), ({"tooth_style": "herringbone"}, STYLE)],
         lambda p: [20.5, 0, p["width"]], {**INTERNAL, "module": 1}, "internal-straight"),
    Form("internal", {**INTERNAL, "tooth_style": "helical"}, {**INTERNAL, "tooth_style": "helical", "hand": "left", "width": 7}, TWISTED,
         [({"tooth_style": "straight"}, STYLE), ({"tooth_style": "herringbone"}, STYLE)], lambda p: [21.5, 0, p["width"]],
         {**INTERNAL, "tooth_style": "helical", "module": 1}, "internal-helical"),
    Form("internal", {**INTERNAL, "tooth_style": "herringbone"}, {**INTERNAL, "tooth_style": "herringbone", "hand": "left", "width": 7}, TWISTED,
         [({"tooth_style": "straight"}, STYLE), ({"tooth_style": "helical"}, STYLE)], lambda p: [21.5, 0, p["width"]],
         {**INTERNAL, "tooth_style": "herringbone", "module": 1}, "internal-herringbone"),
    Form("rack", {"teeth": 3, "width": 6}, {"teeth": 4, "width": 8, "base_height": 4}, RACK + [{"hand": "left"}, {"helix_angle": 1e-8}],
         [({"helix_angle": 15}, ANGLE), ({"helix_angle": 1e-6}, ANGLE)], lambda p: [13, 0, 2], {"teeth": 1, "width": 6}, "rack-straight"),
    Form("rack", {"teeth": 3, "width": 6, "helix_angle": 15}, {"teeth": 4, "width": 8, "helix_angle": 10, "hand": "left"},
         RACK + [{"hand": "left"}, {"helix_angle": 25}, {"helix_angle": 25, "hand": "left"}], [({"helix_angle": 0}, ANGLE)], lambda p: [13, 0, 2],
         {"teeth": 1, "width": 6, "helix_angle": 15}, "rack-helical"),
    Form("bevel", {**BEVEL, "bore": 4}, {**BEVEL, "bore": 4, "mate_teeth": 16, "width": 5}, BEVELS + one_by_one(bore=0),
         [({"bore": 6, "keyway": True}, ADD_KEYWAY)], lambda p: [-7, 0, 0], {**BEVEL, "module": 0.8, "bore": 0}),
    Form("bevel", {**BEVEL, **KEYED}, {**BEVEL, **KEYED, "mate_teeth": 16, "width": 5}, BEVELS + one_by_one(bore=7), NO_KEYWAYS,
         lambda p: [-7, 0, 0], {"teeth": 14, "mate_teeth": 14, "module": 3.5, "bore": 17, "keyway": True}, "bevel-keyway"),
    worm(1),
    worm(2),
    worm(3),
    cylindrical("worm-wheel", False, hand="left", starts=2, diameter_factor=8, pressure_angle=25, backlash=0.1),
    cylindrical("worm-wheel", True, hand="left", starts=2, diameter_factor=8, pressure_angle=25, backlash=0.1),
]
# One form of each type, for the checks that don't depend on the form.
TYPES = [next(form for form in reversed(FORMS) if form.entry == entry) for entry in dict.fromkeys(form.entry for form in FORMS)]


def for_each(forms):
    """Makes one check of each of these forms."""
    def make(function):
        for form in forms:
            def run(s, tmp, form=form):
                return function(s, tmp, form)
            run.__name__ = "%s: %s" % (function.__name__, form.name)
            CHECKS.append(run)
        return function
    return make


def small_hole(s, form, params):
    return s.run("solid.hole", position=form.hole(params), diameter=1.5, through=True)["feature"]


def recipe(s, gear, body):
    """The gear's features as SolidCraft describes them, with roles for ids and without names."""
    features = s.features(gear)
    roles = {id: role for role, id in features.items()}

    def plain(value, key=""):
        if isinstance(value, dict):
            # `profiles` depends on when SolidCraft resolved it, not on the gear: the same regions.
            return {k: plain(v, k) for k, v in value.items() if k not in ("profiles", "requested_body_names", "omitted")}
        if isinstance(value, list):
            return [plain(v, key) for v in value]
        return roles[value] if key.endswith("sketch") else "the body" if value == body else value

    order = [roles[id] for id in (f["id"] for f in s.timeline()) if id in roles]
    inspected = {role: s.run("timeline.inspect", feature=id) for role, id in features.items()}
    return [(role, inspected[role]["type"], plain(inspected[role]["definition"])) for role in order]


def shape(s, a, b):
    """Whether two bodies have the same shape, with what SolidCraft says about it."""
    result = s.run("inspect.compare", a=a, b=b, tolerance=0.001, spacing=1)
    off = max(result["deviation"][side]["max_mm"] for side in ("a_to_b", "b_to_a"))
    return result["identical"] and off < 0.001 and not result["regions"], result["verdict"]


def matches_new(s, form, done, params, place=None):
    """Checks an edited gear against a new one that it makes in the same place and then undoes.
    The edited gear must have no other features on its body."""
    body, new = done["body"], s.entry(form.entry, {**params, **(place or {})})
    bodies = s.bodies()
    same(bodies[body], bodies[new["body"]])
    got, want = recipe(s, done["gear"], body), recipe(s, new["gear"], new["body"])
    assert got == want, "other definitions: %s" % [pair for pair in zip(got, want) if pair[0] != pair[1]]
    identical, verdict = shape(s, body, new["body"])
    assert identical, "another shape: %s" % verdict
    for key in set(done) | set(new):
        assert key in ("gear", "body", "edited") or done.get(key) == new.get(key), "%s: %s, expected %s" % (key, done.get(key), new.get(key))
    assert not s.problems(), s.problems()
    s.run("edit.undo")
    assert len(s.bodies()) == len(bodies) - 1


def with_hole(s, form, params):
    """The size of a new gear with the later hole, in a new design."""
    s.new()
    body = s.entry(form.entry, params)["body"]
    small_hole(s, form, params)
    return s.bodies()[body]


@check
def the_comparison_sees_what_the_volume_cannot(s, tmp):
    """A wrong hand, a turned gear and a mirrored rack have the same volume."""
    helical, rack = {"teeth": 10, "width": 5, "bore": 0}, {"teeth": 3, "width": 6, "helix_angle": 15}
    for entry, params, change in (("helical", helical, {"hand": "left"}), ("rack", rack, {"hand": "left"}), ("worm", {"length": 20}, {"hand": "left"})):
        s.new()
        a, b, c = (s.entry(entry, {**params, **more}) for more in ({}, {}, change))
        volumes = [s.bodies()[made["body"]][0] for made in (a, b, c)]
        assert all(close(volume, volumes[0], 1e-4) for volume in volumes), volumes
        assert shape(s, a["body"], b["body"])[0]
        identical, verdict = shape(s, a["body"], c["body"])
        assert not identical, "%s %s is taken for the same: %s" % (entry, change, verdict)
        assert recipe(s, a["gear"], a["body"]) == recipe(s, b["gear"], b["body"])
        print("      %s, the other hand: %s" % (entry, verdict[:120]))
    # Turned by half a pitch.
    s.new()
    a, b = s.entry("helical", helical), s.entry("helical", helical)
    s.run("solid.move", bodies=[b["body"]], angle="18 deg")
    identical, verdict = shape(s, a["body"], b["body"])
    assert not identical, verdict
    print("      turned by half a pitch:", verdict[:120])


@for_each(FORMS)
def each_change_gives_the_new_gear(s, tmp, form):
    """Each field in turn, from the same start, and then all the way back."""
    with open(os.path.join(PLUGIN, "plugin.json"), encoding="utf-8") as fh:
        entries = json.load(fh)["runtime"]["entries"]
    declared = set(next(entry for entry in entries if entry["name"] == form.entry)["input_schema"]["properties"])
    skipped = {"position", "axis", "axis_default", "flip_axis", "gear", "keep_placement"}  # the placement has its own checks
    touched = {field for change in form.changes for field in change} | {field for change, _ in form.lists for field in change}
    # A straight gear has no use for these two.
    unused = {"helix_angle", "hand"} if form.name == "internal-straight" else set()
    if form.name != "worm-3":
        assert touched == declared - skipped - unused, "not tried: %s" % (declared - skipped - unused - touched)
    s.new()
    made = s.entry(form.entry, form.first)
    start, record = s.bodies()[made["body"]], s.record(made["gear"])
    ids = {role: id for role, id in s.features(made["gear"]).items() if not role.endswith("sketch")}
    for change in form.changes + [{}]:
        params = form.params(change)
        try:
            done = s.entry(form.entry, {**params, "gear": made["gear"]})
            assert done["edited"] is True and done["gear"] == made["gear"], done
            assert {role: id for role, id in s.features(made["gear"]).items() if not role.endswith("sketch")} == ids, "other ids"
            assert len(s.bodies()) == 1, s.bodies()
            matches_new(s, form, done, params)
        except (AssertionError, Failed) as error:
            raise AssertionError("%s: %s" % (change, error))
    same(s.bodies()[made["body"]], start)
    now = s.record(made["gear"])
    for kept in ("entry", "params", "placement", "label", "body", "folder"):
        assert now[kept] == record[kept], (kept, now[kept], record[kept])
    print("      %d changes: %s" % (len(form.changes), "; ".join(", ".join("%s %s" % item for item in change.items()) for change in form.changes)))


@for_each(FORMS)
def a_change_of_the_feature_list_is_refused(s, tmp, form):
    s.new()
    made = s.entry(form.entry, form.first)
    small_hole(s, form, form.first)
    for change, text in form.lists:
        refused(s, text, lambda: s.entry(form.entry, {**form.params(change), "gear": made["gear"]}))
    print("      refused: %s" % "; ".join(", ".join("%s %s" % item for item in change.items()) for change, _ in form.lists))


@for_each(FORMS)
def a_later_hole_undo_and_a_saved_design(s, tmp, form):
    want, start = with_hole(s, form, form.second), with_hole(s, form, form.first)
    s.new()
    made = s.entry(form.entry, form.first)
    # A pick on the body leads to the record by the feature that made the body.
    s.run("select.set", items=[{"type": "body", "name": made["body"]}])
    assert s.run("selection.get")["items"][0]["feature"]["id"] == made["gear"]
    later = small_hole(s, form, form.first)
    s.run("select.set", items=[{"type": "body", "name": made["body"]}])
    assert s.run("selection.get")["items"][0]["feature"]["id"] == made["gear"], "another feature after the hole"
    refused(s, "opening first-gear-maker.%s requires" % form.entry, lambda: s.entry("edit-gear", {}))
    for feature in s.features(made["gear"]).values():
        s.run("select.set", items=[{"type": "feature", "id": feature}])
        refused(s, "opening first-gear-maker.%s requires" % form.entry, lambda: s.entry("edit-gear", {}))
    same(s.bodies()[made["body"]], start)
    s.run("select.clear")

    before = s.state()
    edit = {**form.second, "gear": made["gear"]}
    done = s.entry(form.entry, edit)
    edited = s.state()
    same(s.bodies()[done["body"]], want)
    assert len(s.bodies()) == 1 and not s.problems() and s.timeline()[-1]["id"] == later, (s.bodies(), s.problems())
    folder = s.run("timeline.inspect", group=s.record(made["gear"])["folder"]["id"])
    assert sorted(folder["features"]) == sorted(s.features(made["gear"]).values()), "not all in the folder: %s" % folder
    assert edited["design"]["undo"] == before["design"]["undo"] + 1, "not one undo step"
    s.run("edit.undo")
    assert s.state() == before, "undo"
    s.run("edit.redo")
    assert s.state() == edited, "redo"

    path = os.path.join(tmp, form.name + ".sc")
    s.run("file.save", path=path)
    s.new()
    s.run("doc.open", path=path)
    assert s.records() == edited["records"]
    same(s.bodies()[done["body"]], want)
    s.entry(form.entry, {**form.first, "gear": made["gear"]})
    assert list(s.bodies()) == [made["body"]] and not s.problems() and s.timeline()[-1]["id"] == later, (s.bodies(), s.problems())
    same(s.bodies()[made["body"]], start)


@for_each(FORMS)
def a_later_hole_that_ends_up_outside_is_refused(s, tmp, form):
    s.new()
    made = s.entry(form.entry, form.first)
    small_hole(s, form, form.first)
    print("     ", refused(s, "Hole1", lambda: s.entry(form.entry, {**form.breaks, "gear": made["gear"]}))[:230])


@for_each(FORMS)
def the_placement_is_kept_and_changed(s, tmp, form):
    s.new()
    made = s.entry(form.entry, {**form.first, **TILTED, "flip_axis": True})
    kept = s.record(made["gear"])["placement"]
    for params in (form.second, form.first, form.second):
        # These two would choose another axis, but the placement is kept.
        done = s.entry(form.entry, {**params, "gear": made["gear"], "axis_default": "y", "flip_axis": False})
        assert done["placement"] == made["placement"] and s.record(made["gear"])["placement"] == kept, "the placement drifted"
    matches_new(s, form, done, form.second, {**TILTED, "flip_axis": True})
    for place in PLACES:
        done = s.entry(form.entry, {**form.second, **place, "gear": made["gear"], "keep_placement": False})
        matches_new(s, form, done, form.second, place)
    for given in ({"position": [[1, 0, 0]]}, {"axis": [[0, 1, 0]]}):
        refused(s, "Keep placement off", lambda: s.entry(form.entry, {**form.second, **given, "gear": made["gear"]}))


@for_each(TYPES)
def the_second_of_two_gears_of_a_type(s, tmp, form):
    s.new()
    one, two = s.entry(form.entry, form.first), s.entry(form.entry, form.first)
    assert two["body"] == one["body"] + " (2)", two
    kept, record, first = s.bodies()[one["body"]], s.record(one["gear"]), recipe(s, one["gear"], one["body"])
    wider = {**form.params({}), **(form.second if form.entry in ("worm", "bevel") else {"module": 2.5})}
    done = s.entry(form.entry, {**wider, "gear": two["gear"]})
    assert set(s.bodies()) == {one["body"], done["body"]}, s.bodies()
    assert s.bodies()[one["body"]] == kept and s.record(one["gear"]) == record, "the first gear changed"
    assert recipe(s, one["gear"], one["body"]) == first, "a feature of the first gear changed"
    matches_new(s, form, done, wider)
    # Now the first one gets the same values. The names it wants are taken.
    last = s.entry(form.entry, {**wider, "gear": one["gear"]})
    assert shape(s, last["body"], done["body"])[0] and not s.problems(), s.problems()
    print("      %s and %s" % (done["body"], last["body"]))


@for_each(TYPES)
def changed_by_hand_is_refused(s, tmp, form):
    """Deletes or suppresses each feature in turn, with its sketch's link and target changed
    natively (tests/edit.rs) and, where the host lets a script do it, here."""
    s.new()
    made = s.entry(form.entry, form.first)
    edit = {**form.second, "gear": made["gear"]}
    for role, id in s.features(made["gear"]).items():
        s.run("timeline.suppress", feature=id, suppressed=True)
        refused(s, "its %s `" % role, lambda: s.entry(form.entry, edit))
        s.run("edit.undo")
    for role, id in reversed(s.features(made["gear"]).items()):
        s.run("timeline.delete", features=[id])
        text = refused(s, "was deleted", lambda: s.entry(form.entry, edit))
        s.run("edit.undo")
    print("     ", text[:150])
    s.run("timeline.rollback", position=1)
    refused(s, "rolled back", lambda: s.entry(form.entry, edit))
    assert s.run("document.inspect")["marker"] == 1
    s.run("timeline.rollback", position="end")

    # Another sketch, by timeline.edit: every key that names one.
    s.run("timeline.ungroup", group=s.record(made["gear"])["folder"]["id"])
    tried = []
    for role, id in s.features(made["gear"]).items():
        if role.endswith("sketch"):
            continue
        definition = s.run("timeline.inspect", feature=id)["definition"]
        ids = [v for v in s.features(made["gear"]).values() if v != definition.get("sketch")]
        for key in ("sketch", "path_sketch"):
            for other in ids if key in definition else []:
                if other >= id or other == definition[key]:
                    continue
                try:
                    s.run("timeline.edit", feature=id, set={key: other})
                except Failed:
                    continue  # it would not build
                refused(s, "its %s `" % role, lambda: s.entry(form.entry, edit))
                tried.append("%s.%s" % (role, key))
                s.run("edit.undo")
        if definition["operation"] != "new_body":
            for operation in ("cut", "join", "intersect"):
                if operation == definition["operation"]:
                    continue
                try:
                    s.run("timeline.edit", feature=id, set={"operation": operation})
                except Failed:
                    continue
                refused(s, "its %s `" % role, lambda: s.entry(form.entry, edit))
                tried.append("%s.operation" % role)
                s.run("edit.undo")
    print("      changed with timeline.edit: %s" % (", ".join(dict.fromkeys(tried)) or "nothing that SolidCraft accepts"))


@check
def sizes_changed_by_hand_are_replaced(s, tmp):
    """A changed size is no structural change: the edit sets it again."""
    sizes = {"spur": ("extrude", {"extent.distance": "9"}), "helical": ("sweep", {"twist": "3 deg"}), "bevel": ("revolve", {"angle": "300 deg"}),
             "worm": ("thread 1 coil", {"turns": "1"})}
    for form in (form for form in TYPES if form.entry in sizes):
        role, change = sizes[form.entry]
        s.new()
        made = s.entry(form.entry, form.first)
        before = recipe(s, made["gear"], made["body"])
        s.run("timeline.edit", feature=s.features(made["gear"])[role], set=change)
        assert recipe(s, made["gear"], made["body"]) != before, "%s changed nothing" % change
        done = s.entry(form.entry, {**form.first, "gear": made["gear"]})
        matches_new(s, form, done, form.first)


@check
def a_design_with_every_type(s, tmp):
    s.new()
    made = []
    for form in TYPES:
        place = {"position": [[60 * len(made), 0, 0]]}
        made.append((form, place, s.entry(form.entry, {**form.first, **place})))
    assert len(s.bodies()) == len(TYPES) == 8, s.bodies()
    for form, place, gear in made:
        others = {g["gear"]: (s.record(g["gear"]), s.bodies()[g["body"]]) for _, _, g in made if g is not gear}
        done = s.entry(form.entry, {**form.second, "gear": gear["gear"]})
        for _, _, other in made:
            if other is not gear:
                assert others[other["gear"]] == (s.record(other["gear"]), s.bodies()[other["body"]]), "%s changed %s" % (form.entry, other)
            else:
                gear["body"] = done["body"]
        for other in TYPES:
            if other.entry != form.entry:
                refused(s, "was made by `%s`" % form.entry, lambda: s.entry(other.entry, {**other.second, "gear": gear["gear"]}))
                break
    # All at once at the end: each is like a new one.
    for form, place, gear in made:
        matches_new(s, form, {**s.entry(form.entry, {**form.second, "gear": gear["gear"]})}, form.second, place)


@for_each([form for form in FORMS if form.name in ("herringbone", "herringbone-keyway", "internal-herringbone", "bevel", "bevel-keyway", "worm-1",
                                                   "worm-3", "spur", "helical", "rack-helical", "worm-wheel-keyway")])
def one_whole_valid_body(s, tmp, form):
    """No body is left over, and the kernel's full check accepts every step of the edited gear."""
    s.new()
    made = s.entry(form.entry, {**form.first, **TILTED})
    s.run("diagnostics.validation", mode="each_step")
    try:
        for params in (form.second, form.first, form.second):
            done = s.entry(form.entry, {**params, "gear": made["gear"]})
            s.run("timeline.compute_all")
            design = s.run("document.inspect", bodies=True, measure=True)
            bodies = design["bodies"]
            assert [b["name"] for b in bodies] == [done["body"]] and not s.problems(), (bodies, s.problems())
            assert bodies[0]["closed"] and bodies[0]["kernel"]["shells"] == 1 and bodies[0]["volume_mm3"] > 0 and not bodies[0]["notes"], bodies
            owners = s.run("document.inspect", bodies=True, timeline=False)["bodies"]
            assert [(b["name"], b["feature"]) for b in owners] == [(done["body"], made["gear"])], owners
    finally:
        s.run("diagnostics.validation", mode="each_feature")


if __name__ == "__main__":
    sys.stdout.reconfigure(errors="backslashreplace")  # SolidCraft's texts have characters a console may lack
    wanted = sys.argv[1] if len(sys.argv) > 1 else ""
    failures = 0
    with tempfile.TemporaryDirectory() as tmp:
        session = Session(tmp)
        for function in CHECKS:
            if wanted not in function.__name__:
                continue
            started = time.time()
            try:
                function(session, tmp)
                print("ok    %s (%.0f s)" % (function.__name__, time.time() - started), flush=True)
            except (AssertionError, Failed) as error:
                failures += 1
                print("FAIL  %s: %s: %s" % (function.__name__, type(error).__name__, str(error)[:1500]), flush=True)
        session.close()
    print("%d check(s) failed" % failures)
    sys.exit(1 if failures else 0)
