# 06. Investigation of placing a gear by picking a point and an axis in the viewport

Date of investigation: 2026-11-27 / SolidCraft 0.50.0. Rechecked in the source of 0.53.0 on 2026-12-01: a selection
field still accepts the same categories. Rechecked again in the source and documentation of 0.68.0 on 2026-12-19: still the same six
categories (`docs/plugins.md`, and the category match in `crates/engine/src/plugin/form.rs`), so nothing below has changed. [11](11-reedit-and-origin-recheck.md) describes a possible way around it.

This investigation examined whether the position where a gear is generated can be decided by clicking to pick a "point" and an "axis".

**Conclusion**: It can be done. There is one limitation, however.

- Picking "Position" and "Axis" by clicking geometry while the dialog is open worked in the desktop app
  (edges, faces, sketch points and sketch lines; the preview follows as well).
- **The origin, the origin axes (X/Y/Z), the origin planes, construction axes, construction points and vertices cannot be picked in a plugin dialog** (0.50.0).
  The selection mechanism of the app itself can handle them, but they are not among the categories that a plugin selection field accepts.
- Workaround: with "if nothing is picked for Position, use the origin" and "if nothing is picked for Axis, use the default from a drop-down (Auto / X / Y / Z)",
  the origin and the origin axes can be specified without clicking. This was also confirmed to work on screen.

The probe plugins are in `experiments/pick-probe/` (both place a cylinder marker at the picked point, oriented along the picked axis).

| Package | Content |
|---|---|
| `pick-probe` | First version. `place`, which accepts only the categories in the documentation |
| `pick-probe-b` | Second version. `place-safe` (the documented categories + defaults when nothing is picked), and `place` and `t-*` (which try categories that are not in the documentation; they cannot be run) |

## 1. Specification of the selection field (from the documentation)

Adding `x-solidcraft-selection` to an array property of the dialog turns it into a field that receives a selection made in the viewport.

```json
"point": {"type": "array", "title": "Position", "maxItems": 1,
          "x-solidcraft-selection": {"version": 1, "accept": ["sketch_point", "edge", "face"]}},
"axis":  {"type": "array", "title": "Axis", "maxItems": 1,
          "x-solidcraft-selection": {"version": 1, "accept": ["edge", "face", "sketch_curve"]}}
```

- Only six categories can be written in `accept`: `profile` / `edge` / `face` / `body` / `sketch_point` / `sketch_curve`.
  **Vertices, the origin axes (X/Y/Z), and construction axes, construction points and construction planes cannot be picked** (also confirmed on screen; see section 5).
- Only `type`, `title`, `description`, `minItems`, `maxItems`, `items: {"type":"object"}` and annotations can be written in the property.
  Any other keyword disables Run.
- With `maxItems: 1`, a new click replaces the previous selection.
- The first selection field takes over the selection that exists when the dialog is opened. Clicking a field makes that field the selection target.
- If the design changes while the dialog is open, the selection is cleared.
- Selection fields pass `plugin check` (confirmed with `pick-probe`).

The values the plugin receives (selection references):

```json
{"type": "edge", "body": "Body1", "index": 3, "point": [x, y, z]}
{"type": "face", "body": "Body1", "index": 0, "point": [x, y, z]}
{"type": "external_sketch_point", "sketch": 2, "id": "p3"}
{"type": "external_sketch_curve", "sketch": 2, "id": "l1"}
```

## 2. How to obtain a point and an axis from a selection reference (confirmed headless)

They can be obtained with only the read commands that a plugin can call.

| What was picked | Point | Axis | Command used |
|---|---|---|---|
| Circular edge | Centre of the circle | Normal of the circle | `center` and `axis` from `inspect.measure {items: [reference]}` |
| Cylindrical face (boss, hole wall) | A point on the axis (at the mid-height of the face) | Axis of the cylinder | Same as above |
| Sketch circle or arc | Centre | Normal of the sketch plane | Same as above |
| Sketch point | World coordinates of the point | (none) | `position` from `inspect.measure` |
| Flat face | The point clicked (the `point` of the reference) | Normal of the face | `plane_normal` from `model.faces {body}` |
| Straight edge | Midpoint (the `point` of the reference is also the midpoint) | Direction of the edge | `start` / `end` / `mid` from `model.edges {body}` |
| Sketch line | Midpoint | Direction of the line | `points[].world` from `sketch.inspect {sketch}` |

Findings:

- `inspect.measure` returns the centre and the axis for round things (circles, arcs, cylinders), but **only the length for a straight edge and only the area for a flat face**.
  The direction has to be taken from `model.edges` / `model.faces`.
- `sketch.inspect` returns the `world` (world coordinates) of each point and `world_plane`, so the direction of a sketch line can be calculated from them.
- A sketch point reference must be passed in the form `external_sketch_point` + `sketch` (feature id).
  With `"type": "sketch_point"`, the `sketch` value was ignored and the reference was interpreted as a point of the last sketch.
- `parts.seats` is only for holes (the bore wall and its rim). Passing a flat face is refused with `pick 1 must be on a bore wall or its rim`,
  and a reference without `point` gives `missing field point`. It cannot be used to get the normal of an arbitrary face.
- For a circular edge, a cylindrical face and a flat face, **a single pick determines both the point and the axis**.
  The specification can therefore be that picking only "Position" is enough, and "Axis" is picked only when it should be overridden.

`pick-probe` was called directly with `plugin.run` (passing hand-written selection references), and the following 8 cases were confirmed.
The test geometry is a 60×40×10 plate with a φ16 boss and a φ8 hole, with sketches on the top face and a side face of the plate.

| Position pick | Axis pick | Resulting point | Resulting axis |
|---|---|---|---|
| Circular edge at the top of the boss | — | (40, 20, 35) | (0, 0, 1) |
| Hole wall (cylindrical face) | — | (15, 20, 5) | (0, 0, 1) |
| Click on the top face of the plate (50, 30, 10) | — | (50, 30, 10) | (0, 0, 1) |
| Sketch point | — | Error "Select an axis" (as intended) | |
| Sketch point | Straight edge | (50, 8, 10) | (1, 0, 0) |
| Point of the side-face sketch | Side face (flat face), flipped | (60, 10, 5) | (−1, 0, 0) |
| Click on the top face of the plate | Sketch line | (50, 30, 10) | (0.5547, 0.8321, 0) |
| Straight edge (passed with (20, 40, 10) written in the `point` of the reference) | Cylindrical face | (20, 40, 10) (see note) | (0, 0, 1) |

Note: the first version used the `point` of the reference as the position as it was. The `point` of an edge that comes from the screen turned out to be the midpoint (see section 4), so
the second version uses the midpoint from `model.edges`.

In every case the marker cylinder was created at the expected position and in the expected direction, which was confirmed with the bounding box.

## 3. Policy for building this into the gears (the proposal at the time of the investigation; the form adopted is in section 7)

- Once a point P and a direction d are determined, there are two ways to make the gear there.
  1. Set the sketch plane to `{origin: P, x_dir, y_dir}` (normal = d) and make the gear there from the start.
  2. Make the gear at the origin as it is done now, and move it at the end with `solid.move` (specified by a matrix). This works the same way for all gears.
- The direction of the axis alone does not determine the rotation about the axis (the tooth phase). A numeric "rotation angle" field should be provided alongside.
- The positive direction of the axis (the side toward which the gear extends) is sometimes not determined by the selection alone, so a "flip" checkbox is needed.
- The selection is only used as coordinates at run time, and the gear does not follow if the original geometry moves later.
- When calling from the CLI or an agent, the caller has to assemble the selection references, so specification by numbers is also kept.

## 4. Confirmation in the desktop app (2026-11-27)

The test geometry was opened and the dialog was operated on screen to confirm the behaviour.

| What was checked | Result |
|---|---|
| Clicking a circular edge while the Position field is active | `Body1 · edge 16` is entered in the field, and the preview marker stands at the centre of the circle |
| Where input goes after the first pick | It moves automatically to the next selection field (Axis) |
| Clicking a straight edge in the Axis field | `Body1 · edge 1` is entered, and the preview tilts to that direction |
| Clicking a field to pick again | That field becomes the selection target, and the next click replaces the pick (`maxItems: 1`) |
| Clicking a flat face | `Body1 · face 4` is entered |
| Clicking a sketch point and a sketch line | `Point 1 · Layout` and `Layout · curve l1` (shown in Japanese by the app) are entered |
| Opening with nothing picked (`place-safe`) | The preview appears at the origin along Z |
| Changing "Default axis" to X axis | The preview changes to the X direction |

The values the plugin actually received (confirmed with "Show the received picks"):

```json
{"type": "edge", "body": "Body1", "index": 16, "point": [33.457, 15.397, 35.0]}
{"type": "edge", "body": "Body1", "index": 1,  "point": [30.0, 0.0, 10.0]}
{"type": "face", "body": "Body1", "index": 4,  "point": [60.0, 24.177, 8.706]}
{"type": "external_sketch_point", "sketch": 4, "id": "p1"}
{"type": "external_sketch_curve", "sketch": 4, "id": "l1"}
```

- **The `point` of a face is the point clicked**. It can be used as the "Position" when a flat face is picked.
- **The `point` of an edge is not the point clicked but a representative point of the edge** (the same value as `mid` from `model.edges`).
  Picking a straight edge as "Position" gives the midpoint. An arbitrary point on the edge cannot be obtained.

## 5. The origin, origin axes and construction geometry cannot be picked

The origin (O) and the origin axes (X/Y/Z) do not go into a selection field. The following was confirmed on screen.

| What was tried | Result |
|---|---|
| Clicking the origin axis Z in the browser while the Axis field is active | Not entered |
| Clicking the origin O in the browser while the Position field is active | Not entered |
| Clicking a construction axis and a construction point in the browser | Not entered |
| Clicking a construction axis in the viewport | Not entered |
| An entry with `axis` / `plane` / `construction_point` / `vertex` written in `accept` | The dialog shows "This entry must be run from an agent or the CLI" (the app displayed it in Japanese), the fields do not appear, and the Run button is disabled |

Additional notes:

- `plugin check` does not inspect the contents of `accept` (even a non-existent category such as `origin` gives "no problems").
  Whether a category can be used can only be found out on screen.
- If even one unsupported category is mixed in with the six documented ones, the whole entry can no longer be run from the dialog.
- The selection of the app itself (`select.set` / `selection.get`) can handle `axis` / `plane` / `construction_point` / `vertex`.
  The forms of the references and how `inspect.measure` resolves them are as follows; in headless mode they were passed to `place` and placed correctly.

| Reference | What `inspect.measure` returns |
|---|---|
| `{"type": "axis", "name": "Z"}` (origin axis) / `"name": "name of the construction axis"` | `origin` and `direction` |
| `{"type": "plane", "name": "XZ"}` | `point` and `normal` |
| `{"type": "construction_point", "name": "name of the construction point"}` | `position` |
| `{"type": "construction_point", "name": "O"}` (origin) | Refused (`an item can't be measured`). It is identified by name and set to (0, 0, 0) |
| `{"type": "vertex", "body": "Body1", "point": [x, y, z]}` | `position` |
| `[x, y, z]` (a bare world coordinate in mm, `position` only) | Not a reference: `inspect.measure` is not called. The plugin uses the numbers as the position (`position_from: "point"`), with no direction. A dialog cannot produce it |
| `[dx, dy, dz]` (a world direction, `axis` only, any non-zero length) | Not a reference: `inspect.measure` is not called. The plugin normalises it and uses it as the axis (`axis_from: "vector"`). A dialog cannot produce it |

In other words, the plugin side can already handle them, and only the acceptance on the dialog side is missing. If a SolidCraft update adds categories,
they can be used just by adding them to `accept`.

## 6. Recommended specification

| Field | Content |
|---|---|
| Position (selection) | Sketch point, circular edge or cylindrical face (centre), flat face (the point clicked), straight edge (midpoint). **If nothing is picked, the origin** |
| Axis (selection) | Straight edge, circular edge or cylindrical face (its axis), flat face (normal), sketch line. **If nothing is picked, "Default axis"** |
| Default axis (drop-down) | Auto (follows the Position pick; Z if there is none; the explanation is in the field's description) / X axis / Y axis / Z axis |
| Flip axis (checkbox) | Reverses the positive direction of the axis |

- Making the gear at the origin along Z (the current behaviour) is the same as the default state in which nothing is picked.
- The origin axes are chosen with "Default axis". To use the X/Y/Z direction at a position other than the origin, it is enough to pick only the position and set the default to X/Y/Z.
- There are two conceivable ways to use construction axes and construction points (neither is implemented).
  - Draw a sketch point or line at the same place and pick that.
  - Provide a field for typing the name as text, and have the plugin assemble the reference in the table above and resolve it (it was confirmed that this can be resolved in headless mode).
- If an offset from the position (X/Y/Z numbers) and a rotation angle about the axis are provided alongside, even the meshing adjustment can be done in a single dialog.

## 7. Integration into First Gear Maker (2026-11-27)

The specification in section 6 was built into all 8 entries. The parameters are `position` / `axis` (selections), `axis_default` (auto / x / y / z) and
`flip_axis`. In the dialog they are grouped in the "Placement" section.

- The approach taken was to make the gear on a sketch plane at the picked position and direction from the start. This adds no move feature, and
  the sketch also stays at the same place as the gear. How the coordinate system is determined is described under "Placement" in [05](05-gear-geometry.md).
- The keywords that can be attached to a selection field were read from the app binary (the strings of `plugin_menu.rs`) as
  `type` / `title` / `description` / `minItems` / `maxItems` / `items` / `x-solidcraft-selection` /
  `x-solidcraft-section` / `x-solidcraft-help`. In practice, **the entry could still be run with `x-solidcraft-section` (a heading) attached**.
  Sharing through `$defs` + `$ref`, and overriding by writing `title` next to `$ref`, also caused no problems.
- The result JSON returns `placement: {origin, axis, position_from, axis_from}`.
- From the CLI or an agent, the `axis` / `plane` / `construction_point` / `vertex` references in the table in section 5 can also be passed
  (they cannot be picked in the dialog, but the plugin can resolve them).
- Also from the CLI or an agent only: `position` can be a bare world coordinate, `"position": [[x, y, z]]` (mm). It is used as the
  position without any host call and gives no direction, so "auto" falls back to Z as for a sketch point. A dialog cannot produce it.
  Anything in `position` that is neither a reference object nor three numbers is refused by the plugin
  (`a coordinate must be three numbers [x, y, z] in mm (got ...)`, `must be a pick or a coordinate [x, y, z]`).
  The host's schema check lets such an item through (the selection field declares no item type), as seen with `plugin.run`,
  `plugin test` and MCP `execute`.
- Likewise `axis` can be a world direction, `"axis": [[dx, dy, dz]]`, of any non-zero length. It is normalised and used as the
  axis without any host call (`axis_from: "vector"`); it wins over "Default axis", "Flip axis" reverses it, and it combines with
  any position. A dialog cannot produce it. A malformed one is refused before any lookup
  (`a direction must be three numbers [dx, dy, dz] (got ...)`, `the direction [0,0,0] has no length`,
  `must be a pick or a direction [dx, dy, dz]`). The host lets an array item through `axis` as it does for `position`
  (seen with `plugin.run` and `plugin test`).
Confirmation:

| Method | Content |
|---|---|
| Native tests | No selection = origin and Z, circular edge, default axis, priority of the picked axis, flip, flat face, sketch line, revolve and coil axes, input errors |
| `plugin test` (real host) | All 8 types are generated with the boss rim, the hole wall, a side face, a sketch point + sketch line, a straight edge, the default axis X / Y, and flip. The tests check that the volume matches the gear made at the origin and that the bounding box of the body is at the expected position |
| Desktop app | Spur gear: click the boss rim → the preview moves onto the boss → Run. Helical gear: click a side face of the plate → generated at the point clicked, along the normal |

![Placing a spur gear by picking the rim of the boss](images/placement-on-boss.jpg)

Not included: the rotation angle about the axis (tooth phase), an offset from the position, and entry of construction axis and construction point names.

## 8. Not yet confirmed


- Whether the plugin can read, with `selection.get` at run time, the selection made before the dialog is opened. If it can,
  it may be possible to pick an origin axis or a construction axis in the browser first and then run the entry.
  On 0.53.0 this works from an `edit` entry, also in the app, for one pick at a time ([11](11-reedit-and-origin-recheck.md)).
- Whether conditional display (`x-solidcraft-visible-when`) can be attached to a selection field.

## 9. Why the axis is specified this way

The natural design would let the user click an origin axis (X, Y or Z) or a construction axis
for the gear's axis. SolidCraft 0.50.0 does not allow it: a dialog whose selection field lists
`axis` in `accept` cannot be run from the dialog at all. The dialog shows "This entry must be
run from an agent or the CLI", draws no field, and leaves Run disabled. The same happens with
`plane`, `construction_point` and `vertex`, and one such category in any field disables the
whole entry (section 5).

The current specification follows from that constraint:

- The **Axis** field accepts only what a dialog can pick: a straight edge, a circular edge, a
  cylindrical face, a flat face or a sketch line (`accept: ["edge", "face", "sketch_curve"]`).
- The origin axes are offered through the **Axis if none picked** dropdown (Auto / X axis / Y axis /
  Z axis; titled "Default axis" until 0.2.0, "Direction if none picked" in the rack) instead of by
  picking, and **Flip axis** reverses the direction.
- The origin itself is "nothing picked" in the **Position** field.
- Construction axes and construction points cannot be chosen from the dialog. Scripts and
  agents can still pass them as selection references (`{"type": "axis", "name": "..."}`),
  because the plugin resolves them; only the dialog cannot hand them over.

Scripts and agents are not limited by this: besides references, they can give the axis directly as a world direction
(`"axis": [[dx, dy, dz]]`, section 7), and the position as a world coordinate. The dialog still relies on picks and
the **Axis if none picked** dropdown.

If a later SolidCraft accepts `axis` in a plugin dialog, adding it to the Axis field's `accept`
list in `tools/make_manifest.py` is enough: `placement.rs` already resolves axis references.
