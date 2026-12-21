"""Writes first-gear-maker/plugin.json.

The manifest is generated because its eight gear dialogs share most of their fields. SolidCraft
refuses a plugin.json over 64 KiB: this script keeps it compact and checks the size.

    python tools/make_manifest.py
"""
import json
import os

OUT = os.path.join(os.path.dirname(__file__), "..", "first-gear-maker", "plugin.json")
VERSION = "0.3.1"
DETAIL = "Tooth details"
PLACE = "Placement"
LIMIT = 64 * 1024  # bytes


def num(title, default, lo, hi, unit=None, **more):
    d = {"type": "number", "title": title, "default": default, "minimum": lo, "maximum": hi}
    if unit:
        d["unit"] = unit
    d.update(more)
    return d


def integer(title, default, lo, hi, **more):
    d = {"type": "integer", "title": title, "default": default, "minimum": lo, "maximum": hi}
    d.update(more)
    return d


# The Axis field's description; it names the field that applies when nothing is picked.
AXIS_PICKS = "A straight edge, circular edge, cylindrical face, flat face or sketch line. Nothing picked: "


def choice(title, options, **more):
    d = {"type": "string", "title": title, "default": options[0][0], "oneOf": [{"const": c, "title": t} for c, t in options]}
    d.update(more)
    return d


def selection(title, description, accept, **more):
    """A field that takes one shape picked in the viewport. SolidCraft allows only these
    keywords on such a property (plus a section heading and a help link), and only these
    categories in `accept`: any other leaves the dialog's Run button off."""
    d = {"type": "array", "title": title, "description": description, "maxItems": 1,
         "x-solidcraft-selection": {"version": 1, "accept": accept}}
    d.update(more)
    return d


# Fields several entries share, by `$ref`. A key beside a `$ref` replaces the definition's own.
DEFS = {
    # First in the gear dialogs. The dialog hook (src/gears.rs, src/last.rs) fills the fields with
    # the values the entry kept from its last successful run while "last" is chosen. Scripts and MCP
    # leave it out and so get "defaults": a left-out key never takes a remembered value (doc/08).
    "start_from": choice("Start from", [("defaults", "Defaults"), ("last", "Last used")],
                         description="Fills this dialog: the defaults, or the values of your last run of this gear type. "
                                     "Only for the dialog; scripts and MCP leave it out"),
    "position": selection("Position", "A sketch point, circular edge, cylindrical face, flat face or straight edge. Nothing picked: the origin",
                          ["sketch_point", "edge", "face"], **{"x-solidcraft-section": PLACE}),
    "axis": selection("Axis", AXIS_PICKS + "Axis if none picked",
                      ["edge", "face", "sketch_curve"]),
    "axis_default": choice("Axis if none picked", [("auto", "Auto"), ("x", "X axis"), ("y", "Y axis"), ("z", "Z axis")],
                           description="Auto: the direction of the position pick, else Z"),
    "flip_axis": {"type": "boolean", "title": "Flip axis", "default": False},
    "module": num("Module", 2, 0.05, 100, "mm"),
    # Placed right after the module. The dialog hook (src/presets.rs) fills and greys out the
    # fields it governs while a recommended option is chosen; "custom" keeps today's behaviour.
    "preset": choice("Recommended values", [("machining", "Machining (auto)"), ("printing", "3D printing (auto)"),
                                            ("custom", "Manual")], default="custom"),
    "diameter_factor": num("Diameter factor q", 10, 4, 40, description="Worm pitch diameter / module"),
    "teeth": integer("Teeth", 20, 4, 200),
    "width": num("Face width", 10, 0.1, 5000, "mm"),
    "bore": num("Bore diameter (0 = none)", 5, 0, 10000, "mm"),
    "keyway": {"type": "boolean", "title": "Keyway (JIS B 1301)", "default": False},
    "helix_angle": num("Helix angle", 20, 0.5, 50, "deg"),
    "hand": choice("Hand", [("right", "Right-hand"), ("left", "Left-hand")]),
    "pressure_angle": num("Pressure angle", 20, 10, 35, "deg", **{"x-solidcraft-section": DETAIL}),
    "profile_shift": num("Profile shift coefficient", 0, -1, 1.5),
    "backlash": num("Backlash (circumferential)", 0, 0, 5, "mm"),
    "addendum": num("Addendum coefficient", 1, 0.3, 2),
    "dedendum": num("Dedendum coefficient", 1.25, 0.3, 2.5),
    "root_fillet": num("Root fillet coefficient", 0.38, 0, 0.6),
    # Last in the gear dialogs (src/edit.rs). Edit Gear passes the gear's id in `gear`, and without
    # the id Apply would make another gear, so `gear` must stay a sent field: the dialog hook hides
    # it (the app still sends a hook-hidden field), never an `x-solidcraft-visible-when` condition
    # (a field hidden that way is not sent; doc/11, section 12). The hook shows `keep_placement`,
    # and with it the "Editing" section, only while a gear is edited.
    "gear": {"type": "integer", "title": "Gear to edit (0 = new)", "default": 0, "minimum": 0,
             "description": "The number of the feature that makes the gear's body, 0 for a new gear; Edit Gear fills it in"},
    "keep_placement": {"type": "boolean", "title": "Keep placement", "default": True,
                       "description": "For editing: turn off to move the gear to the placement above (nothing picked: the origin)",
                       "x-solidcraft-section": "Editing"},
}


def ref(name, **more):
    d = {"$ref": "#/$defs/" + name}
    d.update(more)
    return d


def schema(icon, fields, title):
    return {
        "type": "object",
        "title": title,
        "x-solidcraft-field-order": "declared",
        "x-solidcraft-sections": "collapsible",
        "x-solidcraft-icon": "icons/%s.svg" % icon,
        "properties": dict(fields),
    }


def tooth_details(*names):
    return [(n, ref(n)) for n in names]


PLACEMENT = [("position", ref("position")), ("axis", ref("axis")), ("axis_default", ref("axis_default")), ("flip_axis", ref("flip_axis"))]
RACK_PLACEMENT = [("position", ref("position", title="Position (end of the rack)")), ("axis", ref("axis", title="Tooth direction", description=AXIS_PICKS + "Direction if none picked")),
                  ("axis_default", ref("axis_default", title="Direction if none picked")), ("flip_axis", ref("flip_axis", title="Flip tooth direction"))]
CYLINDRICAL_DETAILS = tooth_details("pressure_angle", "profile_shift", "backlash", "addendum", "dedendum", "root_fillet")
EDITING = [("gear", ref("gear")), ("keep_placement", ref("keep_placement"))]
HELIX = [("helix_angle", ref("helix_angle")), ("hand", ref("hand"))]
BORE = [("bore", ref("bore")), ("keyway", ref("keyway"))]
STYLE_IS_TWISTED = {"x-solidcraft-visible-when": {"field": "tooth_style", "in": ["helical", "herringbone"]}}
WORM_PAIR = [
    ("module", ref("module", title="Axial module")),
    ("starts", integer("Worm starts", 1, 1, 8)),
    ("diameter_factor", ref("diameter_factor")),
]
WORM_DETAILS = [
    ("pressure_angle", ref("pressure_angle", title="Pressure angle (axial)", maximum=30, **{"x-solidcraft-section": "Details"})),
    ("backlash", ref("backlash", title="Backlash (axial)")),
]

ENTRIES = [
    ("spur", False, "spur", [("module", ref("module")), ("teeth", ref("teeth")), ("width", ref("width"))] + BORE + PLACEMENT + CYLINDRICAL_DETAILS),
    ("helical", True, "helical",
     [("module", ref("module", title="Normal module")), ("teeth", ref("teeth")), ("width", ref("width"))] + HELIX + BORE + PLACEMENT + CYLINDRICAL_DETAILS),
    ("herringbone", True, "herringbone",
     [("module", ref("module", title="Normal module")), ("teeth", ref("teeth")), ("width", ref("width", default=20, title="Face width (total)")),
      ("helix_angle", ref("helix_angle", default=30)), ("hand", ref("hand", title="Hand of the lower half"))] + BORE + PLACEMENT + CYLINDRICAL_DETAILS),
    ("internal", True, "internal",
     [("module", ref("module")), ("teeth", ref("teeth", default=40, minimum=12)), ("width", ref("width")),
      ("rim", num("Rim thickness", 5, 0.2, 5000, "mm", description="From the tooth roots to the outside")),
      ("tooth_style", choice("Tooth style", [("straight", "Straight"), ("helical", "Helical"), ("herringbone", "Herringbone")])),
      ("helix_angle", ref("helix_angle", **STYLE_IS_TWISTED)), ("hand", ref("hand", **STYLE_IS_TWISTED))]
     + PLACEMENT + tooth_details("pressure_angle", "profile_shift", "backlash", "addendum", "dedendum")),
    ("rack", False, "rack",
     [("module", ref("module")), ("teeth", ref("teeth", default=10, minimum=1, maximum=500)), ("width", ref("width")),
      ("base_height", num("Base height", 5, 0.1, 5000, "mm", description="From the tooth roots to the bottom")),
      ("helix_angle", ref("helix_angle", default=0, minimum=0, title="Helix angle (0 = straight)")), ("hand", ref("hand"))]
     + RACK_PLACEMENT + tooth_details("pressure_angle", "backlash", "addendum", "dedendum", "root_fillet")),
    ("bevel", True, "bevel",
     [("module", ref("module", title="Module (at the large end)")), ("teeth", ref("teeth", minimum=6)),
      ("mate_teeth", integer("Mating gear teeth", 20, 6, 400)), ("shaft_angle", num("Shaft angle", 90, 30, 150, "deg")),
      ("width", ref("width", default=0, minimum=0, title="Face width (0 = auto)")),
      ("back_thickness", num("Back thickness (0 = auto)", 0, 0, 5000, "mm"))] + BORE + PLACEMENT
     + tooth_details("pressure_angle", "backlash", "addendum", "dedendum")),
    ("worm", True, "worm",
     WORM_PAIR + [("length", num("Length", 40, 0.5, 5000, "mm")), ("hand", ref("hand")), ("bore", ref("bore", default=0))] + PLACEMENT + WORM_DETAILS),
    ("worm-wheel", True, "worm_wheel",
     WORM_PAIR + [("teeth", ref("teeth", default=30, minimum=8, title="Wheel teeth")), ("width", ref("width", default=12)), ("hand", ref("hand"))]
     + BORE + PLACEMENT + WORM_DETAILS),
]

def when_pair(*pairs):
    return {"x-solidcraft-visible-when": {"field": "pair", "in": list(pairs)}}


def output(title, **more):
    """A result row of the calculator: a string the dialog hook fills in, ignored as input."""
    d = {"type": "string", "title": title, "default": "", "description": "Output only"}
    d.update(more)
    return d


# The center distance calculator: a read entry that computes from numbers (src/center.rs).
# The dialog shows about 26 characters of a field title and 24 of an option title, so titles
# stay at 24 and 22 at most (doc/09).
PICK_HINT = "Optional: click a gear made by First Gear Maker to fill in its values"
CENTER_FIELDS = [
    # Optional picks; the dialog hook (src/center.rs) fills the member's values from the gear's
    # record. The calculation ignores them. The first selection field starts with the gear that
    # is selected when the dialog opens.
    ("gear_1", selection("Gear 1", PICK_HINT + " (an internal gear goes to gear 2, a rack to the rack fields)", ["body", "face"],
                         **{"x-solidcraft-section": "Pick gears (optional)"})),
    ("gear_2", selection("Gear 2", PICK_HINT + " (the mating gear)", ["body", "face"])),
    ("pair", choice("Pair", [("external", "Two external gears"), ("internal", "Pinion in a ring gear"),
                             ("rack", "Pinion on a rack"), ("worm", "Worm and worm wheel")], **{"x-solidcraft-section": "Gear pair"})),
    ("module", ref("module", description="Axial module for a worm")),
    ("teeth_1", ref("teeth", title="Teeth, gear 1 (pinion)", **when_pair("external", "internal", "rack"))),
    ("teeth_2", ref("teeth", default=40, maximum=400, title="Teeth, gear 2", description="Ring gear or worm wheel",
                    **when_pair("external", "internal", "worm"))),
    ("starts", integer("Worm starts", 1, 1, 8, **when_pair("worm"))),
    ("diameter_factor", ref("diameter_factor", **when_pair("worm"))),
    ("helix_angle", ref("helix_angle", default=0, minimum=0, description="0 = straight", **when_pair("external", "internal", "rack"))),
    ("pressure_angle", num("Pressure angle (normal)", 20, 10, 35, "deg", **when_pair("external", "internal", "rack"))),
    ("profile_shift_1", num("Profile shift of gear 1", 0, -1, 1.5, **when_pair("external", "internal", "rack"))),
    ("profile_shift_2", num("Profile shift of gear 2", 0, -1, 1.5, **when_pair("external", "internal"))),
    ("rack_base_height", num("Rack base height", 5, 0.1, 5000, "mm", **when_pair("rack"))),
    ("rack_dedendum", num("Rack dedendum", 1.25, 0.3, 2.5, description="Coefficient (printing preset: 1.35)",
                          **when_pair("rack"))),
    # "Calculated", not "Result": after Run the host shows its own "Result" box, and SolidCraft
    # translates "Result"; "Calculated" is not in its catalog (drawn as CALCULATED).
    ("result_center_distance", output("Center distance", **{"x-solidcraft-section": "Calculated"})),
    ("result_standard", output("Standard center distance")),
    ("result_pressure_angle", output("Working pressure angle")),
    ("result_ratio", output("Ratio")),
    ("result_pinion_axis", output("Pinion axis height", description="Above the rack's position", **when_pair("rack"))),
    ("result_notes", output("Notes", description="Short codes; Run shows the notes")),
]
TITLES = {"spur": "Spur gear", "helical": "Helical gear", "herringbone": "Herringbone gear", "internal": "Internal gear", "rack": "Rack",
          "bevel": "Bevel gear", "worm": "Worm", "worm-wheel": "Worm wheel", "center-distance": "Center distance", "edit-gear": "Edit gear"}

COMMANDS = ["inspect.measure", "model.edges", "model.faces", "sketch.inspect", "timeline.add", "solid.extrude", "solid.sweep", "solid.loft", "solid.revolve", "solid.coil",
            "body.rename", "timeline.group", "view.fit",
            # The records of the gears, and editing a gear (src/edit.rs).
            "storage.get", "storage.patch", "selection.get", "document.inspect", "component.list", "timeline.inspect", "timeline.rollback", "timeline.redefine", "timeline.move_many",
            "timeline.dependents", "timeline.delete", "timeline.rename"]


def entry(name, effect, icon, fields, **more):
    """The name of the `menu` slot is what the app shows for the entry: in the menu, on the ribbon
    and on its dialog. A menu other than File and Help gets no item of its own (doc/11)."""
    title = TITLES[name]
    return {"name": name, "slots": [{"kind": "menu", "name": title.title()}], "effect": effect, **more,
            "input_schema": schema(icon, fields, title)}


def manifest():
    entries = []
    for name, job, icon, fields in ENTRIES:
        at = [k for k, _ in fields].index("module") + 1
        fields = [("start_from", ref("start_from"))] + fields[:at] + [("preset", ref("preset"))] + fields[at:] + EDITING
        more = {"job": True} if job else {}
        entries.append(entry(name, "edit", icon, fields, dialog_hook=True, **more))
    entries.append(entry("edit-gear", "edit", "edit_gear", []))
    entries.append(entry("center-distance", "read", "center_distance", CENTER_FIELDS, dialog_hook=True))
    return {
        "id": "first-gear-maker",
        "name": "First Gear Maker",
        "version": VERSION,
        "description": "Generates involute gears: spur, helical, herringbone, internal, rack, bevel, worm and worm wheel, and calculates center distances.",
        "capabilities": ["commands@0.2", "dialog@0.1", "forms@0.1", "storage@0.1", "user-storage@0.1"],
        "min_host_version": "0.53.0",
        "$defs": DEFS,
        "runtime": {
            "module": "first-gear-maker.wasm",
            "data_format": 1,
            "commands": COMMANDS,
            "entries": entries,
            "ribbon_groups": [{"label": "Gears", "icon": "icons/gears.svg", "entries": [e["name"] for e in entries]}],
            "limits": {"fuel": 5000000000, "memory_mib": 64, "deadline_ms": 30000},
        },
    }


if __name__ == "__main__":
    text = json.dumps(manifest(), ensure_ascii=False, separators=(",", ":"))
    size = len(text.encode("utf-8"))
    if size + 1 > LIMIT:
        raise SystemExit("plugin.json would be %d bytes; SolidCraft refuses more than %d" % (size + 1, LIMIT))
    with open(OUT, "w", encoding="utf-8", newline="\n") as fh:
        fh.write(text + "\n")
    print("plugin.json: %d bytes (limit %d)" % (size + 1, LIMIT))
