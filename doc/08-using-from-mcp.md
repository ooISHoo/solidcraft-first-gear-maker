# 08. Using the plugin from MCP

This note is for an AI agent, or any other MCP client, that drives SolidCraft through SolidCraft's own MCP
server and wants to make gears with this plugin. It also gives the command-line equivalent.

Verified on 2026-11-27 with SolidCraft 0.50.0 and `first-gear-maker` 0.1.0 installed. Section 9 lists what was
not verified.

## 1. Prerequisites

- The plugin is installed and enabled (Preferences › Plugins, or the install commands in
  [03](03-build-test-install.md#install)).
- SolidCraft's MCP server is registered with the AI client: `solidcraft-cli mcp setup` registers
  `solidcraft-cli mcp`.

Everything below goes through the MCP tool `execute`, which runs one SolidCraft command.

## 2. Find the entry and its approval

```json
{"command": "plugin.tools", "params": {"name": "first-gear-maker.spur"}}
```

The reply has a `tools` list with one item:

| Key | Content |
|---|---|
| `name` | `first-gear-maker.spur` (`<plugin id>.<entry>`) |
| `entry`, `plugin`, `plugin_name`, `plugin_version` | `spur`, `first-gear-maker`, `First Gear Maker`, `0.1.0` |
| `kind`, `effect` | `command`, `edit` |
| `description` | The plugin's description (the same text for every entry) |
| `input_schema` | Every field with its title, default, minimum and maximum, the `oneOf` options, the selection fields; `additionalProperties: false` |
| `approval` | The hash a call must carry (64 hex characters) |

Without `name`, `plugin.tools` lists every entry of every installed, enabled plugin, without approvals.

**The approval covers the manifest and the component, so it changes with every build or reinstall.** Fetch it from
`plugin.tools` before calling, and do not hard-code it.

## 3. Call an entry

Use the entry's name as the command, with `{approval, params}` as its parameters:

```json
{"command": "first-gear-maker.spur",
 "params": {"approval": "<approval from plugin.tools>",
            "params": {"module": 2, "teeth": 20, "width": 10, "bore": 0, "preset": "machining"}}}
```

The reply is `{"result": {...}, "view": {"kind": "fit"}}`. The `result` part of this call:

```json
{"type": "Spur Gear", "body": "Spur Gear m2 z20", "module": 2.0, "teeth": 20,
 "pitch_diameter": 40.0, "base_diameter": 37.5877, "tip_diameter": 44.0, "root_diameter": 35.0,
 "width": 10.0, "undercut": false, "notes": [],
 "placement": {"origin": [0.0, 0.0, 0.0], "axis": [0.0, 0.0, 1.0], "position_from": "origin", "axis_from": "z"},
 "preset": "machining",
 "recommended": {"backlash": 0.08, "addendum": 1.0, "dedendum": 1.25, "root_fillet": 0.38}}
```

`execute`'s own `expect` option checks the design in the same call. With
`"expect": {"volume_mm3": 12300.9, "tol": 0.0005, "bodies": 1}` the measured volume was 12300.896 mm3, with one body
and a bounding box of ±22 mm in X and Y and 0 to 10 mm in Z.

**Call entries one at a time with `execute`, not inside the MCP tool `batch`.** `batch` checks its steps before running
any of them and does not know plugin entries: a batch with a `first-gear-maker.spur` step (directly, or wrapped in an
`execute` step) was refused with `unknown command first-gear-maker.spur` and "nothing was run: the batch was checked
before its first step" (seen 2026-11-27, headless). Eight separate `execute` calls built the eight gears of
`doc/workshop/card.png`.

**Omitted keys take the schema's defaults** (the host fills them in before the plugin runs, because the entries have a
dialog hook). For example, the schema's `bore` default is 5 mm for spur, helical, herringbone, bevel and worm wheel
(a spur gear run without `bore` came back with `bore_diameter: 5.0`, through MCP and through `plugin.run` alike), so pass `"bore": 0` for a gear without a bore.

### `start_from` is for the dialog only: leave it out

(0.3.0; see [12](12-remembering-dialog-values.md).) Every gear entry has a field `start_from`
(`defaults` / `last`, default `defaults`), shown as **Start from** at the top of its dialog. With *Last used* the dialog
fills its fields with the values of the user's last successful run of that entry, which the plugin keeps in its own
per-user settings (`user-storage@0.1`).

- **Scripts and MCP tools should leave `start_from` out.** A call that leaves it out gets `defaults`, and then **a key
  it leaves out always takes the schema's default, never a remembered value**. The same call makes the same gear on
  any day, for any user, on any computer.
- Passing `"start_from": "last"` explicitly makes the dialog hook offer the remembered values for the keys the call
  leaves out (the keys it passes are kept). That makes the result depend on what the user made last; don't use it
  unless that is what is wanted.
- **Why it was built this way.** SolidCraft calls the same dialog hook before a script, `plugin.run` or an MCP tool
  runs the entry, with the same input as from the dialog, and fills the keys a caller left out with the hook's
  `default` patches. The hook cannot tell a dialog from a script or an MCP call. Had the dialog been pre-filled with the
  last values by default, the same call would have made a different gear depending on what the user made last, on
  another day or computer. A choice that starts at *Defaults* keeps calls reproducible: the remembered values are used
  only when someone asks for them.
- Every successful run of a gear entry replaces its remembered values, **runs from scripts and MCP included** (a new gear
  or an edit with `gear`). So a script changes what the user's next *Last used* fills in. Nothing is kept from a run
  that fails, and the picks (`position`, `axis`) and `gear`, `keep_placement` and `start_from` are never kept.
- `start_from` is not kept in a gear's record in the design either, and has no effect on the gear.

## 4. Place a gear

`position` and `axis` take selection references, in a list of one. A second call in the same session put a worm on
the spur gear's top face:

```json
{"module": 2, "length": 40, "preset": "printing", "axis_default": "y",
 "position": [{"type": "face", "body": "Spur Gear m2 z20", "point": [0, 15, 10]}]}
```

The result had `"placement": {"origin": [0, 15, 10], "axis": [0, 1, 0], "position_from": "face", "axis_from": "axis_default"}`
and `"recommended": {"backlash": 0.15}`, and the design then held two bodies. **The face reference worked with `body`
and `point` only, without `index`.**

- The references a dialog produces (edges, faces, sketch points and lines) work. Scripts and agents can also pass
  references a dialog cannot: `axis` by name (including the origin axes `X`, `Y`, `Z`), `plane`, `construction_point`
  and `vertex`. Their forms are in the table in [06, section 5](06-point-and-axis-picking.md#5-the-origin-origin-axes-and-construction-geometry-cannot-be-picked).
- What the position and the axis mean for each gear (the centre of the bottom face, the heel of a bevel gear, the end of
  a rack, ...) and how they are derived from a reference are in [05, Placement](05-gear-geometry.md#placement-position-and-axis).
- `axis_default` (`auto`, `x`, `y`, `z`) applies when no `axis` is passed; `flip_axis: true` reverses the axis.

### A bare coordinate for the position

`position` also takes a world coordinate in mm instead of a reference: a list of exactly three numbers, still inside the
list of one, so `"position": [[60, 0, 5]]`. The plugin uses it as the origin without looking anything up. It has no
direction of its own, so with no `axis` and `axis_default: "auto"` the axis is +Z (as for a sketch point); `x` / `y` /
`z`, an `axis` reference and `flip_axis` work as with any other position. For a rack the coordinate is the end of the
rack. A dialog cannot produce this form; it is for scripts and agents.

Observed with `plugin.run` on the command line and, after reinstalling, through MCP `execute` (both headless; through
MCP also a worm at `[[0, 10, 20]]` with `axis_default: "y"` and `flip_axis: true`, which ran from Y = 10 to Y = -30):

```json
{"module": 2, "teeth": 20, "width": 10, "bore": 0, "position": [[60, 0, 5]]}
```

gave `"placement": {"origin": [60.0, 0.0, 5.0], "axis": [0.0, 0.0, 1.0], "position_from": "point", "axis_from": "z"}`, a
body with a bounding box of 38 to 82 mm in X, -22 to 22 mm in Y and 5 to 15 mm in Z, and the same volume as the gear at
the origin (12371.96 mm3). A worm with `"position": [[0, 10, 20]], "axis_default": "y"` gave `axis_from: "axis_default"`
and a body from y = 10 to 50 mm (the real-host cases `placed-spur-at-point` and `placed-worm-at-point-y`).

### A direction vector for the axis

`axis` also takes a world direction instead of a reference: three numbers inside the list of one, such as
`"axis": [[1, 1, 0]]`. Any non-zero length is fine; the plugin normalises it and needs no lookup. The result reports
`axis_from: "vector"`. As with an axis reference, it wins over `axis_default`, and `flip_axis` reverses it. It combines
with every position form (nothing, a reference, a coordinate). For a rack it is the tooth direction. A dialog cannot
produce this form either.

Observed with `plugin.run` on the command line and, after reinstalling, through MCP `execute` (both headless; through
MCP also a spur gear along `[[1, 1, 0]]`, whose bounding box was -15.556 to 22.627 mm in X and Y and -22 to 22 mm in Z,
and `[[0, 0, 0]]`, which was refused):

```json
{"module": 2, "length": 40, "position": [[60, 0, 5]], "axis": [[1, 0, 1]]}
```

(a worm) gave `"placement": {"origin": [60.0, 0.0, 5.0], "axis": [0.7071, 0.0, 0.7071], "position_from": "point", "axis_from": "vector"}`
and the same volume as the worm along Z (11917.1 mm3). A spur gear with `"axis": [[1, 1, 0]]` (module 2, 20 teeth,
width 10, no bore) gave the axis [0.7071, 0.7071, 0] and a bounding box of -15.556 to 22.627 mm in X and Y and -22 to
22 mm in Z, which is what the frame predicts; a helical gear with `"axis": [[1, 2, 3]]` gave [0.2673, 0.5345, 0.8018] and
the volume of the gear along Z. These are the real-host cases `placed-spur-vector-diagonal`, `placed-helical-vector`
and `placed-worm-point-vector`.

### Edit a gear

(Version 0.2.0; checked on SolidCraft 0.53.0 with `plugin.run` in a headless session, not as a named tool through MCP.)

Every gear's result has its number as `gear`: the id of the feature that makes its body (an extrude, a sweep or, for a
bevel gear, a loft). To change that gear in place instead of making a new one, call **the entry that made it** and pass
the number as `gear`. For a spur gear:

```json
{"gear": 2, "module": 2, "teeth": 30, "width": 14, "bore": 8}
```

- **Pass every value, as for a new gear.** An omitted key gets its default, not the gear's present value. The present
  values are in `params` under `gears.<gear>` of the document that `storage.get {"plugin": "first-gear-maker"}` returns.
- **`keep_placement`** (default true) leaves the gear exactly where it is. `axis_default` and `flip_axis` then have no
  effect, and a `position` or an `axis` is refused. With `false` the gear goes where a new gear with these values would,
  so to the origin if they give no placement. For a new gear (`gear` omitted or 0) it has no effect.
- The result is that of a new gear, plus `"edited": true`. There is no `view` key: the view stays as it is. Only `body`
  may be unexpected, because the body keeps a name that the user gave it.
- The solid features keep their ids, so `gear` stays valid. The sketches get new ids.
- A change that needs other features is refused, with the error on the field that decides it: `keyway` (also with
  `bore` 0), an internal gear's `tooth_style`, a rack's `helix_angle` from or to 0, and a worm's `starts`.
- A refusal changes nothing. In the plugin's words (seen with `plugin.run`):
  - `feature 1 is not a gear that can be edited (...)`
  - `the timeline is rolled back: roll it to the end first, then edit the gear`
  - ``gear 3 was made by `helical`: use that entry to edit it``
  - `a keyway can't be added to this gear by editing: make a new gear instead and delete this one`
  - `turn Keep placement off to move the gear to another position or axis`
  - ``this change would break `Hole1` (... the hole removes no material) (nothing was changed)``
  - ``the gear can't be changed because its sketch `...` is also used by `...` (nothing was changed)`` (by a suppressed
    feature)

  If a working feature also uses one of the gear's sketches, SolidCraft refuses to move the old sketch and names that
  feature: `command timeline.move_many failed: ... moving the selected features there breaks Second use (unknown sketch 1
  ...)`. If a later feature gets an error, SolidCraft stops the run itself, and its message names the first such feature:
  `command timeline.rollback failed: Fillet1: the reference ... no longer exists as it was picked; reselect it`.

`first-gear-maker.edit-gear` is for the app: it opens a dialog, so from scripts and agents it ends with
`interactive_required`. Call the gear's own entry with `gear` instead.

## 5. The entries

Parameter names, defaults and ranges are taken from `first-gear-maker/plugin.json`. Every gear entry also takes `preset`
(`machining`, `printing`, `custom`; default `custom`, see [07](07-recommended-values.md)) and the placement fields
`position`, `axis`, `axis_default` (default `auto`) and `flip_axis` (default false), for editing (0.2.0) `gear`
(default 0: a new gear) and `keep_placement` (default true), and `start_from` (`defaults` / `last`, default
`defaults`), which only fills the dialog: leave it out (see [section 3](#start_from-is-for-the-dialog-only-leave-it-out)). Lengths are in mm, angles in degrees.

| Entry | Makes | Main parameters (default, range) |
|---|---|---|
| `first-gear-maker.spur` | Spur gear | `module` (2, 0.05 to 100), `teeth` (20, 4 to 200), `width` (10, 0.1 to 5000), `bore` (5, 0 = none), `keyway` (false); details `pressure_angle` (20, 10 to 35), `profile_shift` (0, -1 to 1.5), `backlash` (0, 0 to 5), `addendum` (1, 0.3 to 2), `dedendum` (1.25, 0.3 to 2.5), `root_fillet` (0.38, 0 to 0.6) |
| `first-gear-maker.helical` | Helical gear (job) | As spur, `module` is the normal module, plus `helix_angle` (20, 0.5 to 50), `hand` (`right` / `left`) |
| `first-gear-maker.herringbone` | Herringbone gear (job) | As helical, with `width` the total width (default 20), `helix_angle` default 30, and `hand` for the lower half |
| `first-gear-maker.internal` | Internal (ring) gear (job) | `module` (2), `teeth` (40, 12 to 200), `width` (10), `rim` (5, 0.2 to 5000), `tooth_style` (`straight` / `helical` / `herringbone`), `helix_angle` (20), `hand`; details `pressure_angle`, `profile_shift`, `backlash`, `addendum`, `dedendum` |
| `first-gear-maker.rack` | Rack | `module` (2), `teeth` (10, 1 to 500), `width` (10), `base_height` (5, 0.1 to 5000), `helix_angle` (0 = straight, 0 to 50), `hand`; details `pressure_angle`, `backlash`, `addendum`, `dedendum`, `root_fillet`. Its `axis` is the tooth direction and its `position` the end of the rack |
| `first-gear-maker.bevel` | Straight bevel gear (job) | `module` at the large end (2), `teeth` (20, 6 to 200), `mate_teeth` (20, 6 to 400), `shaft_angle` (90, 30 to 150), `width` (0 = auto), `back_thickness` (0 = auto), `bore` (5), `keyway`; details `pressure_angle`, `backlash`, `addendum`, `dedendum` |
| `first-gear-maker.worm` | Worm (job) | `module` axial (2), `starts` (1, 1 to 8), `diameter_factor` (10, 4 to 40), `length` (40, 0.5 to 5000), `hand`, `bore` (0); details `pressure_angle` axial (20, 10 to 30), `backlash` axial (0, 0 to 5) |
| `first-gear-maker.worm-wheel` | Worm wheel (job) | `module` axial (2), `starts` (1), `diameter_factor` (10), `teeth` (30, 8 to 200), `width` (12), `hand`, `bore` (5), `keyway`; details `pressure_angle` axial, `backlash` axial |
| `first-gear-maker.center-distance` | Center distance of a pair (read entry, no body) | `gear_1`, `gear_2` (optional picks, see below), `pair` (`external` / `internal` / `rack` / `worm`), `module` (2), `teeth_1` (20, 4 to 200), `teeth_2` (40, 4 to 400), `helix_angle` (0), `pressure_angle` (20), `profile_shift_1`, `profile_shift_2` (0), `starts` (1), `diameter_factor` (10), `rack_base_height` (5), `rack_dedendum` (1.25); see [09](09-center-distance.md). No placement fields, no `preset` |

"Job" marks the entries declared `"job": true` in the manifest: they have no Preview in the dialog, and in the app they
took from a few seconds to ten-odd seconds. They are called the same way. For the formulas behind each gear see
[05](05-gear-geometry.md).

### The center distance calculator

The ninth entry, `first-gear-maker.center-distance`, is a **read entry**: it computes a pair's centre distance from
numbers, makes no body and changes nothing in the design (no undo step). It is called like the others, with the approval
from `plugin.tools`; it takes no placement fields and no `preset`, and its `result_*` fields are dialog outputs that a
caller leaves out. Observed with `plugin.run` from the command line (headless; not yet through MCP):

```json
{"pair": "external", "module": 2, "teeth_1": 20, "teeth_2": 40, "helix_angle": 20}
```

returned `{"result": {"pair": "external", "module": 2.0, "center_distance": 63.8507, "standard_center_distance": 63.8507,
"working_pressure_angle": 21.1728, "pitch_diameter_1": 42.5671, "pitch_diameter_2": 85.1342, "ratio": 2.0, "notes": [],
"text": "Center distance 63.851 mm (standard 63.851 mm), ratio 2:1"}}`, without a `view` key, and the design stayed
empty. The pairs (`external`, `internal`, `rack`, `worm`), every input and output, and the rack pair's
`pinion_axis_height` are described in [09](09-center-distance.md). There is no pre-fill from the last gear: pass the
numbers, which every gear entry's result returns.

Or let a gear in the design give them: `gear_1` and `gear_2` are optional selection fields that take one body or face of
a gear made by First Gear Maker each, as SolidCraft's selection references, for example

```json
{"gear_1": [{"type": "body", "name": "Herringbone Gear m2 z10"}], "teeth_2": 30}
```

The dialog hook, which `plugin.run` and the MCP tool call once before the entry, reads that gear's record and fills the
keys left out: module, helix angle, pressure angle, teeth and profile shift of its member, and `pair` (an internal gear
becomes gear 2, a rack fills `rack_base_height` and `rack_dedendum`, a worm or worm wheel `starts` and
`diameter_factor`). Keys passed are kept. The case `center-pick-herringbone` (that call on a design with that herringbone
gear, helix angle 30 deg) returned the external pair m 2, 10 / 30 teeth: `center_distance` 46.188 (through `plugin test`, which runs the hook as `plugin.run` does). A pick
of anything else, or of a bevel gear, fills nothing; the hook's hints are not part of the result, so check `module`,
`pair` and the pitch diameters in it. Without `gear_1` and `gear_2` the hook reads nothing and the call works as before.
## 6. Read the result

Every entry returns:

| Key | Content |
|---|---|
| `type` | The kind of gear (`Spur Gear`, `Worm`, ...) |
| `body` | The name of the body made, such as `Spur Gear m2 z20`; `(2)` is appended when the name was taken. Use it to refer to the gear afterwards |
| `module`, and `teeth` or `starts` | As used |
| `placement` | `origin`, `axis`, and where they came from: `position_from` is `origin` (nothing passed), `point` (a bare coordinate) or the reference's `type` (`face`, `edge`, ...); `axis_from` is `z`, `axis_default`, `vector` (a direction vector), the axis reference's `type`, or `position (...)` when the position's own direction was used |
| `preset` | `machining`, `printing` or `custom` |
| `recommended` | Only while a preset is active: the values used for the governed fields of that entry |
| `gear`, `edited` | Every gear (0.2.0): the number to pass as `gear` to edit it later, and `true` after an edit. `gear` is missing, with a note, if the design's gear data is from a newer version of the plugin |
| `notes` | Adjustments the plugin made (for example a tip circle widened to the base circle), or an empty list |

Plus the dimensions of that gear: for example `pitch_diameter`, `base_diameter`, `tip_diameter`, `root_diameter`,
`width` and `undercut` for a spur gear; `lead`, `lead_angle_deg`, `axial_pitch` and `turns` for a worm;
`center_distance` and `ratio` for a worm wheel; `bore_diameter` and `keyway` when there is a bore.

## 7. Errors

- Every call is one undo step, and an error leaves the design unchanged.
- Because the entries declare a dialog hook, SolidCraft checks the arguments against the schema before the plugin runs.
  Unknown keys, values outside a list of options, numbers out of range and too many picks are refused in the host's
  words; what the plugin checks itself (a bore too large for the gear, a keyway on a small bore, ...) comes back in the
  plugin's words. Both are prefixed with the plugin's display name. Seen from the command line:
  - `First Gear Maker: is not an input of this entry` (an unknown key)
  - `First Gear Maker: must be at most 200` (`teeth: 500`)
  - `First Gear Maker: must be one of "machining", "printing", "custom"` (an unknown `preset`)
  - `First Gear Maker: the bore is too large (use 32 mm or less)` (`bore: 39` on a module 2, 20 tooth spur gear)

  The field name is not in the host's messages. Through MCP the same text comes back as the `execute` tool's error
  (confirmed for the second and the fourth message above), and no body is added.
- A malformed `position` is refused by the plugin before it looks anything up (seen with `plugin.run`):
  - `First Gear Maker: a coordinate must be three numbers [x, y, z] in mm (got [60,0])` (two numbers, four numbers,
    or an item that is not a number)
  - `First Gear Maker: must be a pick or a coordinate [x, y, z]` (an item that is neither a reference object nor a list,
    for example `"origin"`)
- A malformed `axis` direction is refused the same way (the last two seen with `plugin.run`, the first in the native tests):
  - `First Gear Maker: a direction must be three numbers [dx, dy, dz] (got [1,0])` (wrong count or a non-number)
  - `First Gear Maker: the direction [0,0,0] has no length` (a zero or near-zero vector)
  - `First Gear Maker: must be a pick or a direction [dx, dy, dz]` (an item that is neither an object nor a list, for
    example `"z"`)

  An `axis` error is raised before the position is looked up. JSON cannot carry infinity or NaN; a client that sends
  one usually sends `null`, which gets the "three numbers" message.

## 8. Headless session or the running app

The session used for the examples above was headless: the MCP server said so on every reply ("this is a headless
session because the SolidCraft app was not found; the user cannot see this work"), and nothing appeared in the desktop
app. Driving the running app from MCP needs the app's external control turned on (the preference `agent_control`, off by
default; port 27878 in this installation); see the note in [03](03-build-test-install.md#checking-in-the-desktop-app).

## 9. Not verified

- SolidCraft's documentation says that each entry of an installed, enabled plugin also appears in the MCP `tools/list`
  as its own tool named `<plugin>.<entry>` (with a `plugin` field and a description that starts "Plugin tool"), and that
  the in-app assistant always asks before running a plugin tool. In the client used for this check those dedicated tools
  were not in the tool list (the list may have been fixed before the plugin was installed; unknown), so only the route
  through `execute` above is confirmed.
- Driving the running desktop app through external control (`agent_control`) was not tried.

## 10. From the command line

On the command line the entry name is not a command: `solidcraft-cli exec first-gear-maker.spur '{...}'` answers
`error: unknown command first-gear-maker.spur`. Use `plugin.run` with `path`, `approval`, `entry` and `params`
(for example in a `solidcraft-cli run` script); the details, including where the approval comes from, are in
[03, Running an entry from the CLI](03-build-test-install.md#running-an-entry-from-the-cli). For the installed plugin, the
approval from `plugin.tools` and the one from `plugin check --json` on an identical package are the same hash.
