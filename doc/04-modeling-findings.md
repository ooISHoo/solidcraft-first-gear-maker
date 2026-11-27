# 04. Verification notes on geometry generation (which commands to build the gears with)

These are the results of trials with the headless CLI of SolidCraft 0.50.0 (`solidcraft-cli run script.json --results --timings`).
The numbers were measured on the development machine and are only a guide.

## 1. Insert the sketch as a "finished product" in one `timeline.add` call

A gear outline has 6 curves per tooth (root arc, root fillet ×2, involute ×2, tip arc), and
the approach of calling `sketch.spline.fit_point` and similar commands one curve at a time could not be used, for the following reasons.

| Method | Result |
|---|---|
| Call a sketch command for each curve | 125 commands and 4.5 s for 20 teeth, and 3402 dof remain. It hits the **limit of 256 host calls per run** at around 40 teeth |
| Draw one tooth, then `sketch.pattern.circular` | 20 teeth is OK. 100 teeth is rejected with `the sketch joins 9202 unknowns ... more than the 4000 the solver takes at once` |
| **Pass the whole sketch feature to `timeline.add`** | Even 100 teeth takes 1 call and 1.2 s. With every point set to `fixed: true`, the result is **dof 0** |

The `feature` of `timeline.add {feature}` has the same format as the design file (saved as `.json`).
The format was checked by saving with `solidcraft-cli run x.json --save out.json` (`"format": "solidcraft/69"`).

```json
{"type": "sketch", "name": "GearProfile",
 "plane": {"type": "origin", "name": "XY"},
 "sketch": {
   "points": [{"id": "origin", "pos": [0,0], "fixed": true},
              {"id": "p1", "pos": [1.0, 2.0], "fixed": true}],
   "curves": [
     {"id": "l1", "type": "line",   "a": 1, "b": 2, "construction": false, "fixed": true},
     {"id": "a1", "type": "arc",    "c": 0, "a": 1, "b": 2, "construction": false, "fixed": true},
     {"id": "c1", "type": "circle", "c": 0, "r": 3.0, "construction": false, "fixed": true},
     {"id": "s1", "type": "spline", "pts": [1,2,3], "degree": 3, "construction": false, "fixed": true}],
   "constraints": [],
   "counters": {"p": 1, "l": 1, "a": 1, "c": 1, "s": 1}}}
```

- `a` / `b` / `c` / `pts` are **indices** into the `points` array (0 is the origin).
- An arc runs **counterclockwise** around the center `c` from `a` → `b`.
- `"type": "spline"` + `"degree": 3` is a fit-point spline (it passes through the points).
  A control-point spline additionally has `"control": true` and `"nurbs": {"knots": [...], "weights": [...]}`.
- If adjacent curves **share the same point index**, they are recognized as a closed outline without coincident constraints.
- Plane: `{"type":"origin","name":"XY"|"XZ"|"YZ"}` or
  `{"type":"custom","plane":{"origin":[x,y,z],"x_dir":[..],"y_dir":[..]}}`.
  Note that on the XZ plane, sketch y is **world −Z**.
- `counters` holds the id numbering counters. Put in the highest number for each prefix used.

This format depends on the design file format, so it may change with a SolidCraft update
(the plugin documentation treats "emitting native features with `timeline.add`" as the official route).
If it breaks, obtain the format again with the procedure above.

## 2. How each gear is built, and measurements

| Shape | Commands | Verification result |
|---|---|---|
| Spur gear | Outline sketch → `solid.extrude` | Volume error 6e-6. 20 teeth 1.4 s / 100 teeth 8.4 s |
| Helical gear | Outline sketch + a straight path along the Z axis → `twist` of `solid.sweep` | The volume matches section area × face width. 20 teeth 3.4 s |
| Herringbone gear | Sweep the lower half → place the rotated outline on the mid-plane and add a sweep with the opposite twist using `operation: join` | 20 teeth 9 s. The faces at the joining plane come out cleanly as one face (face count 244 = 122×2) |
| Internal gear | Outer circle + tooth-form hole in one sketch → `solid.extrude` / `solid.sweep` | A profile with a hole can be both extruded and swept |
| Bevel gear | Two similar outlines, at the small end and the large end → `solid.loft`, then the axial-section blank with `intersect` of `solid.revolve` | 20 teeth 5 s. It fails depending on how the blank is built (see section 4 below) |
| Worm | Trapezoid in the axial section → `solid.coil` (with sketch specified), `join`ed to the core cylinder | 2 s for 6 turns |
| Rack | Outline on the XZ plane → `solid.extrude`; for helical, `orientation: parallel` of `solid.sweep` along an oblique straight line in XY | The volume matches |

Specific points to note:

- **The `twist` of `solid.sweep`**, with a positive value, rotates **counterclockwise as seen from +Z** as it advances toward +Z (= right-hand).
  This was confirmed by checking with `inspect.classify_points` whether points at the tooth tip are inside or outside. The upper limit is 4 revolutions.
- **A herringbone gear can also be built with `solid.mirror` + `combine: true`**, but it took 11 s for 20 teeth
  (the method that joins two sweeps takes 5 s).
- The method of **building the worm with a twisted sweep** (twisting the transverse section = an Archimedean-spiral outline) gives an exact volume, but
  it took 24 s for 3.5 turns and is also subject to the 4-revolution limit, so it was not adopted. `solid.coil` is more than 10 times faster.
- **When passing `sketch` to `solid.coil`**, `diameter` and `section_size` must not be given
  (rejected with `diameter does not apply with sketch`). The radius and phase are determined by the position of the sketch.
- When `profiles` is omitted in `solid.extrude` / `solid.sweep`, the meaning is "all regions, inner loops are holes", so
  a sketch of an outer circle + a tooth-form hole becomes a ring as is.
- `inspect.measure` is slow when there are many faces (41 s for the twisted-sweep worm). It is not called from the plugin itself.

## 3. Execution time and limits

The upper limit of `deadline_ms` is 30 s, and it includes the execution time of native commands.
Helical and herringbone gears with many teeth can exceed this, so heavy entries are made `"job": true` (up to 10 minutes, no Preview).

Measurements through the plugin (`plugin test`):

| Case | Time |
|---|---|
| Spur gear z = 20 / z = 200 (with bore and keyway) | 1.0 s / 22 s |
| Helical gear z = 20 / z = 60 | 3.7 s / 18 s |
| Herringbone gear z = 20 / z = 40 | 8 s / 25 s |
| Internal gear z = 40, straight teeth / herringbone | 1.8 s / 12 s |
| Bevel gear z = 20 / z = 60 | 5 s / 32 s |
| Worm 5 turns / 24 turns | 2.5 s / 14 s |
| Rack | 0.1 to 0.2 s |

Based on these results, only the spur gear and the rack, for which Preview should be kept, are normal entries (30 s); the others were made jobs.

## 4. Notes on keeping booleans from failing

Two kinds of failure were encountered in the bevel gear's "lofted tooth solid ∩ revolved blank".

1. When **the spline's through points are unevenly spaced**, the result is rejected with
   `SMLib's check refuses the result ... Bad CurveCusp: Extremely small radius of curvature`.
   The cause was a point layout that clusters points near the base circle (the spacing grows quadratically);
   with even spacing, all 12 configurations passed. Even with clustering of exponent 1.5, the 3 configurations with many teeth failed.
   An extrude or sweep on its own passes without being caught by the check, so faces that will be cut later are built with even spacing from the start.
2. When **faces or edges coincide exactly**, it fails with `two proto edges overlap along less than their definitions can split`
   and similar errors. The causes were that the tip cone of the blank was the same surface as the tip cone of the teeth, and
   that vertices of the blank's polygon lay on the root cone. Drawing the blank 0.5 m larger than the teeth and
   moving the vertices away from the tooth surfaces resolved it, and the time also went from 12 s → 5 s.

The failure message of `plugin test` is cut to one line, so read the details in the `--json` output
(the `--out` log was empty for failed cases).
