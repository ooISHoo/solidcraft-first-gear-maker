# First Gear Maker

Involute gears for SolidCraft: spur, helical, herringbone, internal, rack, bevel, worm and worm wheel, made as ordinary
SolidCraft features, plus a center distance calculator for gear pairs.

![First Gear Maker](doc/workshop/card.png)

- **Real involute teeth.** The tooth profile is an involute with the root trochoid a rack cutter would generate, so
  undercut appears where it really happens (and the result says so). Profile shift, pressure angle, backlash, addendum,
  dedendum and root fillet can all be set.
- **Native features, no plugin needed to open the result.** Each gear is a fixed sketch plus an extrude, sweep, loft,
  revolve or coil, grouped in the timeline under the gear's name (`Spur Gear m2 z20`). A design made with it opens and edits
  anywhere, with or without the plugin. One run is one undo step.
- **Placed where you click.** Pick a sketch point, a circular edge, a cylindrical face, a flat face or a straight edge, and
  the gear is built there, along the picked axis.
- **Recommended values** for machining or for 3D printing set the clearances from the module.
- **Center distance calculator** for external, internal, rack and worm pairs, also with profile shift.
- **Every gear can be changed later.** Select the gear, choose **Edit Gear**, and its dialog opens with its values. The gear
  is changed in place, so a hole or another later feature stays on it ([limits](#editing-a-gear)).
- **Start from the last values.** Each gear dialog can be filled with the values of your last gear of that type, in any
  design ([Start from](#start-from-the-last-values)).
- **No access to your files or the network.** The plugin reads and writes no files, has no network access and changes
  no app settings. It builds and changes its gears in the open design, keeps each gear's values in that design so that
  the gear can be edited, and keeps the last values of each gear dialog in its own per-user settings.

![Spur gear dialog with the machining preset and its preview](doc/images/dialog-preview.jpg)

## The ten entries

All of them are in the **Gears** dropdown in the Plugins group of the Model tab, under display names such as
**Spur Gear** and **Worm Wheel**. Scripts and agents use the names in the table.

| Entry | Makes | Main settings | Preview |
|---|---|---|---|
| `spur` | Spur gear | Module, teeth, face width, bore, keyway, pressure angle, profile shift, backlash | Yes |
| `helical` | Helical gear | As spur, plus helix angle and hand (normal module) | No (runs as a job) |
| `herringbone` | Herringbone gear | As helical; face width is the total width, hand is that of the lower half | No (job) |
| `internal` | Internal (ring) gear | Module, teeth, face width, rim thickness, tooth style (straight, helical, herringbone) | No (job) |
| `rack` | Rack | Module, teeth, face width, base height, helix angle (0 = straight teeth) | Yes |
| `bevel` | Straight bevel gear | Module at the large end, teeth, mating gear teeth, shaft angle, face width, bore | No (job) |
| `worm` | Worm | Axial module, starts, diameter factor, length, hand | No (job) |
| `worm-wheel` | Worm wheel | As the worm, plus teeth and face width | No (job) |
| `edit-gear` | Nothing: opens the dialog of the selected gear | None | (no fields) |
| `center-distance` | Nothing: a calculator | Gear 1 and Gear 2 (optional: pick gears to fill in their values), pair (external, internal, pinion and rack, worm and wheel), module, teeth, helix angle, pressure angle, profile shifts | (read only) |

![Gears that can be generated](doc/images/gears.png)

## Install

- **From the SolidCraft Workshop:** the listing page offers "Open in SolidCraft" and a download of the package.
- **From GitHub:** download `first-gear-maker-<version>.zip` from the repository's
  [Releases](https://github.com/ooISHoo/solidcraft-first-gear-maker/releases) page, then in SolidCraft open
  **Preferences › Plugins › Install plugin…**, choose the zip and click **Install**. The confirmation screen shows what the
  plugin asks for. A **Gears** button appears in the Plugins group of the Model tab.

Restart SolidCraft after replacing an installed version (the running app keeps the old approval and refuses to run the new
one until it restarts).

## SolidCraft versions

| SolidCraft | First Gear Maker | Tested on |
|---|---|---|
| 0.50.0 or newer | 0.1.1 | 0.50.0 |
| 0.53.0 or newer | 0.2.0 | 0.53.0 |
| 0.53.0 or newer | 0.3.0 | 0.68.0 |
| 0.53.0 or newer | 0.3.1 | 0.68.0 |

## Using it

1. Click **Gears ▾** and choose an entry. The dialog shows the gear's settings, grouped in sections that can be
   collapsed; spur gears and racks show a live Preview.
2. **Placement** (optional): click in **Position** and pick a sketch point, a circular edge or cylindrical face (its
   centre), a flat face (where you click) or a straight edge (its midpoint). **Axis** takes a straight or circular edge,
   a cylindrical or flat face, or a sketch line. With nothing picked the gear is made at the origin; **Axis if none picked**
   chooses X, Y or Z, and **Flip axis** reverses the direction.
3. **Recommended values** (right after the module): *Machining (auto)* or *3D printing (auto)* sets the backlash, addendum,
   dedendum and root fillet from the module and hides those fields; the values in use are in the tooltip of the
   Recommended values row and in the result. *Manual* uses what you type. The rules are starting values; see
   [doc/07](doc/07-recommended-values.md).
4. Click **Run**. The gear can be changed later with **Edit Gear** (below).

### Start from the last values

**Start from**, the first field of every gear dialog, chooses what the dialog is filled with:

- *Defaults* (what every dialog opens with): the plugin's default values.
- *Last used*: the values of your last successful run of this gear type, for example of the last spur gear. Picks
  (Position, Axis) are not remembered.

**Fields you already changed in the dialog are not overwritten by *Last used*.** This is how SolidCraft (0.68.0) works:
a plugin can't fill a field the user has edited. To load all the last values, choose *Last used* before changing
anything, or click **Restore defaults** first.

The values are kept per user, outside the design: they follow you from one design to the next on this computer, and they
are not part of undo. Every successful run of a gear entry replaces them: a new gear, an edit with **Edit Gear**, and also
a run from a script or an AI agent. Preview does not. Uninstalling the plugin in Preferences offers to remove them.

Choosing *Defaults* again puts back the default values in the fields you have not changed. The dialog fills the
fields from what you choose but can't tell which ones you changed: if you set a field that *Last used* filled back to its
default value yourself (for example **Recommended values** back to *Manual*), the dialog keeps your value, while the
hidden fields and the hint of **Recommended values** still follow the remembered one. Choose *Defaults* and set the
field again in that case. **Start from** is hidden while a gear is edited (the dialog then shows the gear's values).

### Editing a gear

1. Select the gear: its body, a face or edge of it, or one of its features in the timeline. **Clicking the gear's
   timeline folder is not enough**: that only opens or closes the folder and selects nothing. Open it and select a
   feature inside, or select the body.
2. Choose **Gears ▾ › Edit Gear** and click **Run**. You can also select the gear while this dialog is open. The dialog
   that made the gear opens with the gear's values. (Double-clicking one of the gear's features in the timeline opens
   SolidCraft's own editor, not this dialog.)
3. Change the values and click **Apply**. The dialog carries the gear's number in a hidden field, so Apply changes this
   gear instead of making a second one. For spur gears and racks, Preview starts off here, but you can turn it on. The
   other gears have no Preview.
4. The gear stays where it is. To move it, turn **Keep placement** off (in the **Editing** section, shown only when a
   gear is edited) and choose the new placement as for a new gear (nothing picked: the origin). The gear's position and
   axis are in the result of every run.

**Editing is slow, and this can't be avoided.** An edit takes about 1.1 to 3 times as long as making the gear: seconds
for small gears, but minutes for large ones (a herringbone gear with 200 teeth and a keyway took 15 minutes). SolidCraft
doesn't let a plugin add a feature of its own that the timeline rebuilds, so Edit Gear puts new sketches in place of the
old ones and redefines each of the gear's features. SolidCraft checks every redefined feature and then builds the gear
again, and the plugin can't skip or shorten these steps. An edit that runs as a job can be stopped with the × on its
progress bar; the gear then stays as it was.

Later features stay on the gear, one edit is one undo step, and an edit that fails changes nothing. Names you gave to
the body or to the gear's features stay; names the plugin gave follow the new size, except the timeline folder's.

What cannot be edited, or is refused:

- Gears made with version 0.1.1 or older, copies of a gear, and gears in a component.
- A change that needs other features. Make a new gear instead, and delete the old one. These are:
  - adding or removing a **keyway**, also by setting the bore to 0 (the size of the keyway and of the bore can be changed);
  - the **tooth style** of an internal gear;
  - the **helix angle of a rack** from 0 to another angle, or back to 0 (other angles can be changed);
  - the **starts of a worm** (those of a worm wheel can be changed).
- Editing a gear with another gear type's entry.
- A change that would break a later feature, for example a fillet on a tooth whose edge is gone or a hole that would no
  longer be in the gear. The error names the feature (SolidCraft's own error names only the first).
- A gear whose sketch is used by another feature, whose features were deleted, suppressed or given another sketch or
  body, or any gear while the timeline is rolled back. Roll it to the end first.

Changes made by hand to the gear's sketches, or to a size or setting of its features (a distance, twist, angle, number of
turns, direction or axis), are replaced by the edit. Other changes to its features are listed in
[doc/11](doc/11-reedit-and-origin-recheck.md#what-is-checked-and-what-is-not).

To mesh two gears, put the second one at the centre distance: the **center-distance** entry computes it, including the
working centre distance with profile shift and, for a rack, the pinion's axis height above the rack. Its results appear in
the dialog as you type; Run shows the full result, which can be copied. To skip typing a gear's numbers, click the gear
in **Gear 1** or **Gear 2** (optional, first in the dialog): any gear made by First Gear Maker except a bevel gear fills
in its module, teeth, helix and pressure angle, profile shift and the pair (an internal gear becomes gear 2, a rack fills
the rack fields, a worm or worm wheel the worm pair), and a hint says when two picked gears don't match. Fields you
changed keep your values. See [doc/09](doc/09-center-distance.md).

![Placing a spur gear on a boss by picking the rim of the boss](doc/images/placement-on-boss.jpg)

![The center distance calculator](doc/images/center-distance-dialog.jpg)

## Using it from MCP or scripts

An AI agent connected to SolidCraft's MCP server fetches an entry and its approval hash, then calls the entry by name with
the MCP tool `execute`:

```json
{"command": "plugin.tools", "params": {"name": "first-gear-maker.spur"}}
{"command": "first-gear-maker.spur",
 "params": {"approval": "<approval from plugin.tools>",
            "params": {"module": 2, "teeth": 20, "width": 10, "bore": 0, "preset": "machining"}}}
```

The approval changes with every version, so fetch it each time. Leave **Start from** (`start_from`) out: it only fills
the dialog, and a key a script leaves out always takes its default, never a remembered value. Scripts and agents can also place a gear at a world
coordinate (`"position": [[x, y, z]]`) along a direction (`"axis": [[dx, dy, dz]]`). From the command line use
`plugin.run`. Details, the result keys and the errors: [doc/08](doc/08-using-from-mcp.md).

## Known limitations

- Bevel gears are straight-tooth only, with no root fillet; the profile inside the base cone is a straight line.
- The worm wheel is the simple helical form, without a throat.
- No hub (boss), no root corner radius on the internal gear, no relief groove on the herringbone gear.
- The tooth phase (rotation about the axis) cannot be set; turn a gear by half a pitch with Move to mesh it.
- A gear does not follow the geometry it was placed on if that geometry moves later.
- Gears made with a sweep, loft or coil leave their sketches visible (hide them in the browser).
- The origin, origin axes and construction geometry cannot be picked in a dialog (SolidCraft's selection fields don't accept them); the
  origin axes are in the Axis if none picked dropdown, and scripts can pass them by name ([doc/06](doc/06-point-and-axis-picking.md)).
- Editing a gear is slow, up to minutes for large gears, and not every change is possible: see
  [Editing a gear](#editing-a-gear). The timeline folder keeps
  the name of the gear as it was first made. If a sketch of the gear is the last feature in a folder of yours, its
  replacement is outside that folder.
- In a SolidCraft running in another language, a few labels that match SolidCraft's own words (such as
  Teeth, Position, Axis) are shown translated by SolidCraft; the rest stays English ([doc/02](doc/02-manifest-and-dialog.md)).
- The spur gear keeps Preview, so it runs within SolidCraft's 30-second limit; 200 teeth took about 22 seconds.
- The recommended values are first proposals (backlash 0.04 x module, at least 0.15 mm for printing; dedendum 1.25 and
  1.35) and have not been tuned to a particular machine or printer.
- The sketches are handed over in SolidCraft's design format (`solidcraft/69`); a later SolidCraft that changes it may need
  an update of the plugin ([doc/04](doc/04-modeling-findings.md)).

## Build from source

Needs Rust with the `wasm32-unknown-unknown` target, `wasm-tools`, Python 3 and `solidcraft-cli` (SolidCraft 0.53.0).
In PowerShell:

```powershell
./build.ps1 -Test
```

This regenerates the icons, `plugin.json` and the third-party notices, runs the native tests, builds the component, checks
the package with `solidcraft-cli plugin check`, runs the 66 real-host cases in `first-gear-maker/tests/` with
`solidcraft-cli plugin test` (with `-Test`), writes `dist/first-gear-maker-<version>.zip` and prints its SHA-256, and
writes `solidcraft-workshop.json`. `python tools/check_edit.py` checks editing a gear on SolidCraft, also without its
window (over an hour; with a name such as `worm`, only those checks). Details: [doc/03](doc/03-build-test-install.md); releasing:
[doc/10](doc/10-publishing.md).

## Layout

```text
first-gear-maker/            The plugin package (folder name = plugin id)
  plugin.json                Manifest (generated by tools/make_manifest.py)
  first-gear-maker.wasm      The built component
  icons/                     Icons (generated by tools/make_icons.py)
  tests/                     Real-host test cases for plugin test (not in the zip)
first-gear-maker-src/        Rust source of the component
  src/                       involute.rs, sketch.rs, placement.rs, gears.rs, plan.rs, edit.rs, presets.rs,
                             center.rs, lib.rs
  tests/                     Native tests (a recording host stands in for SolidCraft)
  wit/plugin.wit             SolidCraft's plugin interface (from SolidCraft 0.50.0)
tools/                       Generators: manifest, icons, notices, package, Workshop listing, saved gears for the
                             tests; checks: check_edit.py, compare_calls.py, find_japanese.py
doc/                         Design and investigation notes (start at doc/README.md); doc/images, doc/workshop
experiments/                 Probe plugins used in the investigations (not part of the release)
solidcraft-workshop.json     The Workshop listing (generated by tools/make_workshop.py)
```

## Licence

MIT, see [LICENSE](LICENSE). The component includes Rust crates under MIT, Apache-2.0 and other permissive licences,
listed in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md), and is built against SolidCraft's plugin interface
(`first-gear-maker-src/wit/plugin.wit`, from SolidCraft, MIT OR Apache-2.0). Changes are listed in
[CHANGELOG.md](CHANGELOG.md); security notes are in [SECURITY.md](SECURITY.md).
