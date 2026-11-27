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
- **No permissions.** The plugin reads no files, has no network access and changes no settings; it only builds geometry in
  the open design.

![Spur gear dialog with the machining preset and its preview](doc/images/dialog-preview.jpg)

## The nine entries

All of them are in the **Gears** dropdown in the Plugins group of the Model tab.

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
| `center-distance` | Nothing: a calculator | Pair (external, internal, pinion and rack, worm and wheel), module, teeth, helix angle, pressure angle, profile shifts | (read only) |

![Gears that can be generated](doc/images/gears.png)

## Install

- **From the SolidCraft Workshop:** the listing page offers "Open in SolidCraft" and a download of the package.
- **From GitHub:** download `first-gear-maker-<version>.zip` from the repository's
  [Releases](https://github.com/ooISHoo/solidcraft-first-gear-maker/releases) page, then in SolidCraft open
  **Preferences › Plugins › Install plugin…**, choose the zip and click **Install**. The confirmation screen lists no
  permissions. A **Gears** button appears in the Plugins group of the Model tab.

Restart SolidCraft after replacing an installed version (the running app keeps the old approval and refuses to run the new
one until it restarts).

## SolidCraft versions

| SolidCraft | First Gear Maker | Tested on |
|---|---|---|
| 0.50.0 or newer | 0.1.0 | 0.50.0 |

## Using it

1. Click **Gears ▾** and choose an entry. The dialog shows the gear's settings, grouped in sections that can be
   collapsed; spur gears and racks show a live Preview.
2. **Placement** (optional): click in **Position** and pick a sketch point, a circular edge or cylindrical face (its
   centre), a flat face (where you click) or a straight edge (its midpoint). **Axis** takes a straight or circular edge,
   a cylindrical or flat face, or a sketch line. With nothing picked the gear is made at the origin; **Default axis**
   chooses X, Y or Z, and **Flip axis** reverses the direction.
3. **Recommended values** (right after the module): *Machining (auto)* or *3D printing (auto)* sets the backlash, addendum,
   dedendum and root fillet from the module and hides those fields; the values in use are in the tooltip of the
   Recommended values row and in the result. *Manual* uses what you type. The rules are starting values; see
   [doc/07](doc/07-recommended-values.md).
4. Click **Run**. To change a gear later, run the entry again (SolidCraft 0.50 has no plugin-defined parametric features).

To mesh two gears, put the second one at the centre distance: the **center-distance** entry computes it, including the
working centre distance with profile shift and, for a rack, the pinion's axis height above the rack. Its results appear in
the dialog as you type; Run shows the full result, which can be copied. See [doc/09](doc/09-center-distance.md).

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

The approval changes with every version, so fetch it each time. Scripts and agents can also place a gear at a world
coordinate (`"position": [[x, y, z]]`) along a direction (`"axis": [[dx, dy, dz]]`). From the command line use
`plugin.run`. Details, the result keys and the errors: [doc/08](doc/08-using-from-mcp.md).

## Known limitations

- Bevel gears are straight-tooth only, with no root fillet; the profile inside the base cone is a straight line.
- The worm wheel is the simple helical form, without a throat.
- No hub (boss), no root corner radius on the internal gear, no relief groove on the herringbone gear.
- The tooth phase (rotation about the axis) cannot be set; turn a gear by half a pitch with Move to mesh it.
- A gear does not follow the geometry it was placed on if that geometry moves later.
- Gears made with a sweep, loft or coil leave their sketches visible (hide them in the browser).
- The origin, origin axes and construction geometry cannot be picked in a dialog (a SolidCraft 0.50 limitation); the
  origin axes are in the Default axis dropdown, and scripts can pass them by name ([doc/06](doc/06-point-and-axis-picking.md)).
- The menu and the dialog heading show the entry names (`spur`, `worm-wheel`, ...): SolidCraft 0.50 has no display title
  for an entry. In a SolidCraft running in another language, a few labels that match SolidCraft's own words (such as
  Teeth, Position, Axis) are shown translated by SolidCraft; the rest stays English ([doc/02](doc/02-manifest-and-dialog.md)).
- The spur gear keeps Preview, so it runs within SolidCraft's 30-second limit; 200 teeth took about 22 seconds.
- The recommended values are first proposals (backlash 0.04 x module, at least 0.15 mm for printing; dedendum 1.25 and
  1.35) and have not been tuned to a particular machine or printer.
- The sketches are handed over in SolidCraft's design format (`solidcraft/69`); a later SolidCraft that changes it may need
  an update of the plugin ([doc/04](doc/04-modeling-findings.md)).

## Build from source

Needs Rust with the `wasm32-unknown-unknown` target, `wasm-tools`, Python 3 and `solidcraft-cli` (SolidCraft 0.50.0).
In PowerShell:

```powershell
./build.ps1 -Test
```

This regenerates the icons, `plugin.json` and the third-party notices, runs the native tests, builds the component, checks
the package with `solidcraft-cli plugin check`, runs the 45 real-host cases in `first-gear-maker/tests/` with
`solidcraft-cli plugin test` (with `-Test`), writes `dist/first-gear-maker-<version>.zip` and prints its SHA-256, and
writes `solidcraft-workshop.json`. Details: [doc/03](doc/03-build-test-install.md); releasing:
[doc/10](doc/10-publishing.md).

## Layout

```text
first-gear-maker/            The plugin package (folder name = plugin id)
  plugin.json                Manifest (generated by tools/make_manifest.py)
  first-gear-maker.wasm      The built component
  icons/                     Icons (generated by tools/make_icons.py)
  tests/                     Real-host test cases for plugin test (not in the zip)
first-gear-maker-src/        Rust source of the component
  src/                       involute.rs, sketch.rs, placement.rs, gears.rs, presets.rs, center.rs, lib.rs
  tests/                     Native tests (a recording host stands in for SolidCraft)
  wit/plugin.wit             SolidCraft's plugin interface (from SolidCraft 0.50.0)
tools/                       Generators: manifest, icons, notices, package, Workshop listing; find_japanese.py
doc/                         Design and investigation notes (start at doc/README.md); doc/images, doc/workshop
experiments/pick-probe/      A probe plugin used to investigate point and axis picking (not part of the release)
solidcraft-workshop.json     The Workshop listing (generated by tools/make_workshop.py)
```

## Licence

MIT, see [LICENSE](LICENSE). The component includes Rust crates under MIT, Apache-2.0 and other permissive licences,
listed in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md), and is built against SolidCraft's plugin interface
(`first-gear-maker-src/wit/plugin.wit`, from SolidCraft, MIT OR Apache-2.0). Changes are listed in
[CHANGELOG.md](CHANGELOG.md); security notes are in [SECURITY.md](SECURITY.md).
