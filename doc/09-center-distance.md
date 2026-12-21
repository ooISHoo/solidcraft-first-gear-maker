# 09. Center distance calculator (`center-distance`)

The ninth entry of First Gear Maker. It computes the centre distance of a gear pair from its numbers and shows it as text.
The entry reads no geometry, makes no host call and changes nothing in the design; its dialog hook reads the record of a
gear picked into Gear 1 or Gear 2 to fill its values in (see "Filling from a picked gear").

- Entry `center-distance`, `effect: "read"` (no undo step, no body), not a job, `dialog_hook: true`.
- In the Gears ribbon group after the eight gears, with the icon `icons/center_distance.svg` (two meshing gears and a
  dimension line between their centres; `tools/make_icons.py`).
- Implementation: `first-gear-maker-src/src/center.rs`. `calculate` is the one calculation; the entry returns its result
  and the dialog hook writes the same numbers into the result rows, so the two cannot disagree (`tests/center.rs` checks it).

## Pairs and formulas

Symbols: m module (normal module for helical gears, axial module for the worm pair), z1 and z2 the teeth of gear 1 and
gear 2, beta the helix angle, alpha_n the normal pressure angle, x1 and x2 the profile shift coefficients (normal),
q the worm's diameter factor.

- m_t = m / cos(beta), tan(alpha_t) = tan(alpha_n) / cos(beta), inv(a) = tan(a) - a.
- Pitch diameters d1 = m_t z1, d2 = m_t z2 (worm pair: d1 = q m, d2 = m z2).

| `pair` | Meaning | Standard centre distance a | Working centre distance |
|---|---|---|---|
| `external` (default) | Spur, helical or herringbone gear with another | m_t (z1 + z2) / 2 | inv(alpha_w) = inv(alpha_t) + 2 tan(alpha_n) (x1 + x2) / (z1 + z2); a_w = a cos(alpha_t) / cos(alpha_w) |
| `internal` | Pinion (gear 1) inside a ring gear (gear 2) | m_t (z2 - z1) / 2 | inv(alpha_w) = inv(alpha_t) + 2 tan(alpha_n) (x2 - x1) / (z2 - z1); a_w as above |
| `rack` | Pinion on a rack | Pinion axis to the rack's pitch line: m_t z1 / 2 | m_t z1 / 2 + x1 m |
| `worm` | Worm and worm wheel | (q m + m z2) / 2 | The same (no profile shift) |

The inverse involute is solved by bisection on (0, 1.5 rad). The profile shift of an internal gear follows the
`internal` entry's convention (a positive x widens the tooth spaces of the ring, as in `gears.rs`), so equal shifts on
pinion and ring keep the standard centre distance.

The worm pair agrees with what the `worm-wheel` entry returns as `center_distance` for the same module, diameter factor and
teeth (tested). The number of starts does not change the distance; it is taken only for the ratio (z2 / starts).

**Backlash does not change the centre distance.** The gear entries apply backlash by thinning the teeth (or widening the
spaces of the internal gear and the rack, and narrowing the worm's thread), never by changing a pitch, tip or root
radius (`involute.rs`, `gears.rs`). The distances here are the ones to build with whatever backlash the gears have.

### The rack pair and this plugin's rack

The `rack` entry builds its teeth from the rack's **position** (the corner of the bottom face) along its **tooth direction**
(the gear axis field of the rack): the root line is at `base_height`, the pitch line at `base_height + dedendum x module`
(`pitch_line_height` in the rack's result), and the tips at `base_height + (dedendum + addendum) x module`. The calculator
therefore takes the rack's base height and dedendum coefficient (`rack_base_height`, `rack_dedendum`, defaults 5 mm and
1.25 like the rack entry) and returns:

- `rack_pitch_line_height`: the rack's pitch line above its position, = base height + dedendum x m.
- `pinion_axis_height`: **the pinion's axis above the rack's position, along the rack's tooth direction**
  = `rack_pitch_line_height` + the working centre distance. The pinion's axis runs along the rack's width.
- `rack_travel_per_revolution`: pi d1.

If the rack was made with the "3D printing (auto)" preset, its dedendum is 1.35; pass that as `rack_dedendum`.

Confirmed on the real host (2026-11-27, `solidcraft-cli run`, headless): a rack m 2, 10 teeth, base height 6 measured
from z = 0 to 10.5 mm (root at 6, pitch line at 8.5 as its result says); the calculator gave `pinion_axis_height` 28.5 for
a 20-tooth pinion; a spur pinion placed at `[[31.4159, 0, 28.5]]` along Y measured from z = 6.5 to 50.5, so its tips stop
0.5 mm (0.25 m) above the rack's root and its root circle 0.5 mm above the rack's tips, the expected clearances. The tooth
phase (where along the rack a tooth space is) is not computed; in this check the pinion was put over a tooth space by
hand (x = 10 pitches).

## Inputs

The dialog shows about 26 characters of a field title and about 24 of an option title before it cuts them with an
ellipsis (seen on screen), so this entry's titles are at most 24 and its option titles at most 22 characters; what did not
fit is in the field's `description`.

| Field | Title in the dialog | Default | Range | Shown for |
|---|---|---|---|---|
| `gear_1`, `gear_2` | Gear 1, Gear 2 (heading **Pick gears (optional)**; see "Filling from a picked gear") | none | one body or face | all |
| `pair` | Pair: Two external gears / Pinion in a ring gear / Pinion on a rack / Worm and worm wheel | `external` | external / internal / rack / worm | all |
| `module` | Module (description: axial module for a worm) | 2 | 0.05 to 100 mm | all |
| `teeth_1` | Teeth, gear 1 (pinion) | 20 | 4 to 200 | external, internal, rack |
| `teeth_2` | Teeth, gear 2 (description: ring gear or worm wheel) | 40 | 4 to 400 | external, internal, worm |
| `starts` | Worm starts | 1 | 1 to 8 | worm |
| `diameter_factor` | Diameter factor q | 10 | 4 to 40 | worm |
| `helix_angle` | Helix angle (description: 0 = straight) | 0 | 0 to 50 deg | external, internal, rack |
| `pressure_angle` | Pressure angle (normal) | 20 | 10 to 35 deg | external, internal, rack |
| `profile_shift_1` | Profile shift of gear 1 | 0 | -1 to 1.5 | external, internal, rack |
| `profile_shift_2` | Profile shift of gear 2 | 0 | -1 to 1.5 | external, internal |
| `rack_base_height` | Rack base height | 5 | 0.1 to 5000 mm | rack |
| `rack_dedendum` | Rack dedendum (description: coefficient, 1.35 with the printing preset) | 1.25 | 0.3 to 2.5 | rack |
| `result_*` | Result rows (see below) | "" | text | all (the pinion axis row: rack) |

Fields a pair does not use are hidden with `x-solidcraft-visible-when` (a hidden key is not sent by the dialog) and ignored
by the entry; since the hook is on, omitted keys arrive as the schema's defaults, which are the same as the code's (tested).
## Outputs

The entry returns `pair`, `module`, `center_distance` (the working one, mm), `standard_center_distance`,
`working_pressure_angle` (deg, transverse; the transverse pressure angle for the rack pair, `null` for the worm pair),
`pitch_diameter_1`, `pitch_diameter_2` (`null` for the rack), `ratio` (z2 / z1, z2 / starts for the worm, `null` for the
rack), `notes`, `text` and, for the rack pair, the three rack values above (`starts` too for the worm pair). Example:

```json
{"pair": "external", "module": 2.0, "center_distance": 63.8507, "standard_center_distance": 63.8507,
 "working_pressure_angle": 21.1728, "pitch_diameter_1": 42.5671, "pitch_diameter_2": 85.1342, "ratio": 2.0,
 "notes": [], "text": "Center distance 63.851 mm (standard 63.851 mm), ratio 2:1"}
```

`notes` holds warnings the plugin can state correctly:

- a gear below the undercut limit 2 (1 - x) cos(beta) / sin^2(alpha_t) (gear 1 for every pair with teeth, gear 2 for an
  external pair), with addendum 1;
- for an internal pair, a tooth-count difference below 10: such pairs risk interference and the mesh should be checked.

Errors (invalid input, in the plugin's words; through the host prefixed with `First Gear Maker: `):

- `the ring gear must have more teeth than the pinion (teeth_2 > teeth_1)` (internal pair, field `teeth_2`)
- `these profile shifts give no working pressure angle (inv alpha_w = -0.012345)` (field `profile_shift_1` for an
  external pair, `profile_shift_2` for an internal pair)
- `must be one of external / internal / rack / worm` (field `pair`) and the usual range messages. With the dialog hook on,
  SolidCraft refuses an unknown `pair` or an out-of-range number in its own words before the plugin runs (doc/07).

## How the result reaches the dialog

The result rows are string fields in the input schema, under the section heading **Calculated**:

| Row | Title | Value |
|---|---|---|
| `result_center_distance` | Center distance | `63.851 mm`, or `No solution (teeth 2)` |
| `result_standard` | Standard center distance | `63.851 mm` |
| `result_pressure_angle` | Working pressure angle | `21.173 deg`, `-` for the worm pair |
| `result_ratio` | Ratio | `2:1`, `-` for the rack pair |
| `result_pinion_axis` | Pinion axis height (rack pair only; description: above the rack's position) | `28.5 mm` |
| `result_notes` | Notes (description: short codes; Run shows the notes) | `-`, `Undercut: gear 1`, `Undercut: gear 2`, `Undercut: gears 1, 2`, `Check interference`, `Undercut 1, check mesh` |

The dialog hook computes the result from the current field values and patches each row with `value` and `enabled: false`.
Strings, not numbers, because the host would round a number field to its own digits. A result row shows about 23 monospace
characters (seen on screen), so every value is at most 22 characters (`ROW_CHARS` in `center.rs`; a native test runs the
hook over extreme and invalid inputs and checks every value). The full sentences of the notes and the full reason of a
no-solution are in the result JSON, which the dialog shows after Run (below).

When the inputs have no solution, the hook does not fail (a failing or malformed reply would be ignored whole): it writes
`No solution (<input>)` into the Center distance row, naming the input in short (`teeth 2`, `shift 1`, `module`, ...),
and `-` into the others.

The heading is "Calculated", not "Result": after Run, the host shows its own label (the Japanese for "Result" in a
Japanese app) above the result box, and SolidCraft translates a plugin heading `Result` too, so the dialog had two headings
with the same word. "Calculated" is not in SolidCraft's catalog, so it stays English (drawn in capitals, `CALCULATED`).
The row title `Ratio` is in the catalog and is shown translated.

The entry ignores the result rows when it is called from a script or MCP; leave them out.
## Last gear pre-filled: dropped

The idea was that the calculator open with one member set to the gear generated last. It was investigated and
not built:

- **Where the record could live.** Design storage (`storage@0.1`) keeps a plugin's data in the design: every gear run would
  write it into the user's design file, it would be part of each gear's undo step, and a design opened without the plugin
  shows "Contains ... data ... Install it to edit". That changes how the eight existing entries behave. User storage
  (`user-storage@0.1`) keeps it per user and outside undo, but its documentation describes reading from a dialog hook only
  for file-aware importer hooks, and does not say what happens to a write made during a Preview run.
- **The hook needs host access.** The command dialog hook can read design data with `storage.get {}`, but today's hook is a
  pure function with no host; giving it one is extra plumbing.
- **Scripts and MCP would change silently.** The host calls the hook before `plugin.run` and fills omitted keys with the
  hook's `default` patches, so pre-filling `default` would make a script's or an agent's result depend on whatever gear was
  generated last. That contradicts the rule that omitted keys take the schema's defaults.

The cheapest alternative, not built: the hook could read the design with read commands (for example the body list) and parse
the newest gear body's name (`Spur Gear m2 z20` gives the type, module and teeth, not the helix angle or the shift).

Through MCP and scripts there is no pre-fill: pass the numbers. Every gear entry's result already returns them.

Rechecked on SolidCraft 0.68.0 in [12](12-remembering-dialog-values.md): the gear dialogs (not this calculator) got a
**Start from** choice whose *Last used* fills them from the user's settings; scripts and MCP leave it out and so are
unchanged.

## Filling from a picked gear (0.3.1)

Asked for after a herringbone pair was calculated with Helix angle left at 0: with the calculator open, click a gear made
by this plugin and have one member's values filled in. The blockers of the section above are gone:

- **The values are in the design already.** Since 0.2.0 every gear keeps its record in design storage (Edit Gear reads it,
  [11](11-reedit-and-origin-recheck.md)): the entry and all its params (module, teeth, helix angle, hand, pressure angle,
  profile shift, worm starts and diameter factor).
- **The hook may read them.** The command dialog hook runs as a read entry and may call read commands and `storage.get {}`
  (SolidCraft `docs/plugins.md`, "Computed fields with an optional dialog hook"; budget 250 ms).
- **Scripts and MCP stay reproducible.** The fill happens only from a pick the caller passes; without a pick nothing
  is read and the reply is the same as before, and passed keys always win.

### The fields

Two optional selection fields first in the dialog, under the heading **Pick gears (optional)**: `gear_1` (*Gear 1*) and
`gear_2` (*Gear 2*), each `{"type": "array", "maxItems": 1, "x-solidcraft-selection": {"version": 1, "accept": ["body",
"face"]}}`, described "Optional: click a gear made by First Gear Maker to fill in its values". The rest of the inputs
follow under **Gear pair**. Gear 1 is the dialog's first selection field, so it starts with a gear body or face that is
selected when the dialog opens (SolidCraft's rule for the first selection field).

What the plugin receives is SolidCraft's selection reference (`docs/plugins.md`, "Selection fields"; the `Sel` enum of
`crates/engine/src/lib.rs`, serialised with `"type"` as the tag): a body `{"type": "body", "name": "Body1"}`, a face
`{"type": "face", "body": "Body1", "index": 3, "point": [x, y, z]}`. The dialog sends the picks to the hook in the same
form (`hook_values` in `crates/ui-egui/src/plugin_menu.rs` builds them with the same `params` as Run). A picked body
names no feature (unlike `selection.get`, whose body items carry `feature`), so the hook maps the body's name to the
feature that made it with `document.inspect {"timeline": false, "bodies": true}` (each body as `{name, feature}`,
nothing measured), and the feature to a gear with the records (`edit::picked`, sharing Edit Gear's look-up).

### What is filled in

The hook (`center::dialog_hook`) replies `value` patches; the result rows are computed from the values as the dialog
will show them.

| Picked | Pair | Filled in |
|---|---|---|
| Spur, helical or herringbone gear | external (with an internal gear: internal; with a rack: rack) | module, helix angle (0 for a spur gear), pressure angle, and teeth and profile shift of the member of its field |
| Internal gear, in either field | internal; it is gear 2 | module, helix angle (0 for tooth style Straight, whatever the record holds), pressure angle, `teeth_2`, `profile_shift_2` |
| Rack, in either field | rack; the other gear is the pinion | module, helix angle, pressure angle, `rack_base_height` (its base height), `rack_dedendum` (its dedendum; with a recommended preset the preset's, 1.35 for printing) |
| Worm, in either field | worm | module, `starts`, `diameter_factor` |
| Worm wheel, in either field | worm | module, `teeth_2`, and `starts` and `diameter_factor` (the worm's, kept in the wheel's record) unless a worm is picked too |
| Bevel gear | - | nothing; hint: no center distance (the axes of a bevel pair meet) |
| Any other body or face | - | nothing; hint: not a gear made by First Gear Maker |

A key a record lacks takes that gear entry's schema default (what SolidCraft filled in when the gear was made). Shared
values (module, helix and pressure angle) come from gear 1 when both are picked. Each filled value is checked against the
calculator's field (`last::fits`); one outside it is left out and named in a hint. Hints go under the pick fields:
"Filled in from the helical gear "..."", and with both picked, on Gear 2:

- the gears differ in module, helix angle or pressure angle (worm pair: module, pressure angle, starts, diameter
  factor): they don't mesh, gear 1's values were used;
- an external helical or herringbone pair with the same hand (it needs opposite hands); an internal helical pair or a
  worm pair with different hands (they need the same hand). A rack's hand is not compared;
- two gears that make no pair the calculator has (two racks, a rack and a ring gear, a worm and a spur gear, ...): only
  gear 1 is used.

Data saved by a newer version of the plugin (`is_newer`), a record of another version or a damaged record: a hint, no
fill.

### Rules and limits

- **A field the user edited is not overwritten** (host rule: a hook `value` never goes into an edited field). The dialog
  sends an untouched field with its value from before the hook, so the hook works the result rows out as `last::view`
  does for *Start from*: a received value that is no longer the schema default counts as edited and is kept. A field the
  user set to exactly its default after a pick is therefore taken for untouched in the rows (the field itself keeps the
  user's value).
- **The fill lasts as long as the pick.** The hook replies the values on every run while the pick is there; clearing the
  pick drops them and the fields go back to their values from before the hook. Any change to the design clears the picks
  (host rule).
- **Scripts and MCP.** `plugin.run` and MCP tools call the same hook once: pass `"gear_1": [{"type": "body", "name":
  "Spur Gear m2 z20"}]` and the keys left out are filled from that gear; keys passed are kept. Without a pick the hook reads
  nothing.
- **The calculation ignores the picks.** `calculate` reads only its own keys (tested: the same result with and without
  `gear_1` and `gear_2`).
- The record is read as stored, without the full check Edit Gear makes, so a gear whose features were changed by hand
  may fill stale values.
- No new permission: `storage.get` and `document.inspect` were already in `runtime.commands` (for Edit Gear).

## Limits

- No bevel pair: the axes of a bevel pair intersect, so it has no centre distance (its result already gives the cone
  geometry).
- No tooth phase: the calculator does not say how far to turn a gear, or where along a rack a tooth space is.
- The worm pair has no profile shift and uses the worm-wheel entry's simple form (no throat).

## Verified

- Native tests (`tests/center.rs`): external m 2, z 20 / 40 gives 60; helical beta 20 deg gives 63.8507; internal m 2,
  z 20 in z 60 gives 40; the shifted pair of KHK's worked example (m 3, z 12 / 24, x 0.6 / 0.36) gives alpha_w 26.0886 deg
  and a_w 56.4999, and a second shifted pair checked by hand (61.30 mm); the worm pair equals the worm-wheel entry's
  `center_distance` and `ratio`; the rack pair's pitch line equals the rack entry's `pitch_line_height` (also with the
  printing preset); the errors; the hook's rows (string values, `enabled: false`, only `value` and `enabled`, the
  no-solution message), the hook and the entry agreeing, and the schema defaults matching the code's.
- Real host (`plugin test`): `center-external-helical`, `center-external-shifted`, `center-internal`, `center-rack`,
  `center-worm` and `error-center-internal`. A read entry leaves the design empty; the cases expect `body_count: 0`.
- Filling from a picked gear: native tests (`tests/pick.rs`: no pick reads nothing and replies as before; a spur gear,
  also as a face and as a body that names its feature; a herringbone's helix angle, also its schema default; an internal
  gear picked into Gear 1 becomes gear 2; straight ring gear helix 0; a rack with the printing preset; worm and wheel;
  mismatch and hand hints; other bodies, bevel gears and newer data fill nothing; edited values win in the rows; the
  entry ignores the picks). Real host (`plugin test`, which runs the hook before the entry as `plugin.run` does):
  `center-pick-herringbone` (the herringbone of `herringbone-with-hole.sc`, m 2, 10 teeth, helix angle left at its
  default 30, picked as gear 1 with `teeth_2` 30: 46.188 mm, where helix 0 would give 40) and `center-pick-internal` (the ring gear of `internal-with-hole.sc` picked into Gear 1
  becomes gear 2 of an internal pair with `teeth_1` 10: 6.3851 mm). In the desktop app (SolidCraft 0.68.0, app in
  Japanese, 2026-12-21): the dialog opens with a "PICK GEARS (OPTIONAL)" section, Gear 1 active. Clicking a herringbone
  gear (m 1.5, 32 teeth) in the viewport filled module 1.50 mm, 32 teeth and helix angle 30.0 deg, showed the hint
  `Filled in from the herringbone gear "Herringbone Gear m1.5 z32"` under Gear 1, moved the focus to Gear 2 and updated
  the rows (62.354 mm with 40 teeth on gear 2, 5:4) at once. Closing the dialog left the design unchanged. Not seen on
  screen: the mismatch hints with two gears picked.
- `plugin.run` from the command line returns the result without a `view` key (a gear entry's reply has `"view": {"kind": "fit"}`).
- The hook's reply itself cannot be observed headlessly: `plugin test` does not show it, and the hook patches `value`, not
  `default`, so it does not change what `plugin.run` receives.

## Checked in the desktop app (2026-11-27, app in Japanese)

With the build before the title and row fixes of this note (the long titles, a `Result` heading, five rows):

- The entry is in the Gears dropdown as `center-distance`, last, with its icon.
- The dialog opens with the result rows already filled (60 mm, 60 mm, 20 deg, 2:1, "-"), greyed out, in monospace.
  Changing Helix angle to 20 updated them within a second to 63.851 mm / 63.851 mm / 21.173 deg / 2:1, without pressing
  Run. So the hook's `value` with `enabled: false` on string fields works, also when the dialog opens.
- A read entry has **no Preview checkbox**; its buttons are Close (not Cancel) and Run.
- **Run keeps the dialog open and shows the entry's result as pretty-printed JSON in a box at the bottom**, under the
  host's label (the Japanese for "Result"). That text can be selected and copied (click in it, Ctrl+A, Ctrl+C gives the
  whole JSON). The box is not refreshed when the inputs change: it keeps the last Run's JSON until Run is pressed again.
  A failed Run replaces the box with the error in red (the host's "could not run the plugin" in Japanese, then
  `First Gear Maker: the ring gear must have more teeth than the pinion (teeth_2 > teeth_1)`) and also raises a
  notification.
- SolidCraft translated the plugin's section heading `Result` and the row title `Ratio`, so after Run there were two
  headings with the same Japanese word. Hence the heading `Calculated` now.
- Switching Pair shows and hides the right fields (rack: teeth of gear 1, helix, pressure angle, shift 1, base height,
  dedendum; worm: module, teeth of gear 2, starts, diameter factor; internal and external: both teeth, helix, pressure
  angle, both shifts). Values: rack 21.284 mm with helix 20; worm 50 mm, 40:1; internal 21.284 mm; internal with
  50 / 40 teeth shows the no-solution text.
- **Cut off:** field titles longer than about 26 characters and option titles longer than about 24 ended in an ellipsis
  ("Module (normal; axial for...", "Pinion in a ring gear (in..."), and result values longer than about 23 characters
  too ("Pinion axis 28.784 mm a...", "No solution: teeth_2: t..."). Fixed in this build as described above.
- Not tried: copying the text of a greyed-out row (the JSON box covers that need).

## Checked again with this build (2026-11-27, app in Japanese)

![The center-distance dialog after Run: two external gears, module 2, 20 and 40 teeth, helix angle 20; the CALCULATED rows read 63.851 mm, 63.851 mm, 21.173 deg, 2:1, and the host's JSON result box is below them](images/center-distance-dialog.jpg)

- No title, option or row value is cut off any more, in any of the four pairs. The Pair dropdown lists "Two external
  gears", "Pinion in a ring gear", "Pinion on a rack" and "Worm and worm wheel" in full.
- The heading reads `CALCULATED` (not translated, drawn in capitals), so only the host's label above the JSON box carries
  the Japanese for "Result". The row title `Ratio` is still translated.
- The `Pinion axis height` row appears only for the rack pair: module 2, 20 teeth, base height 5, dedendum 1.25 gave
  20 mm / 20 mm / 20 deg / "-" / `27.5 mm` (5 + 2.5 + 20).
- Internal pair with 50 / 40 teeth: the Center distance row reads `No solution (teeth 2)` in full, the other rows "-".
- Internal pair with 36 / 40 teeth: 4 mm, 4 mm, 20 deg, 10:9, and the Notes row reads `Check interference`.
- Not seen on screen: the `Undercut: ...` codes of the Notes row (covered by the native tests only).