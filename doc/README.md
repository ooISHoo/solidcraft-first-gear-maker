# Research and design notes

These are the notes written while building First Gear Maker and investigating the plugin feature (`craft:plugin@0.2.0`) of SolidCraft 0.50.0.
Read from top to bottom, they serve as a basis for building another plugin.

| File | Contents |
|---|---|
| [01-plugin-overview.md](01-plugin-overview.md) | Overview of the plugin mechanism: information sources, execution model, WIT, permissions, limits, what is adopted |
| [02-manifest-and-dialog.md](02-manifest-and-dialog.md) | How to write `plugin.json`, and the dialog built with `input_schema` |
| [03-build-test-install.md](03-build-test-install.md) | Build, `plugin check` / `plugin test`, running from the CLI, installation |
| [04-modeling-findings.md](04-modeling-findings.md) | Verification results for shape generation: how to insert a sketch with `timeline.add`, the behaviour and measurements of each command, boolean pitfalls |
| [05-gear-geometry.md](05-gear-geometry.md) | Gear formulas, how each gear is built, and the mesh conditions |
| [06-point-and-axis-picking.md](06-point-and-axis-picking.md) | Investigation of the specification for setting the generation position by clicking a point and an axis (selectable kinds, conversion to coordinates, the issue that the origin cannot be selected, and the workaround) |
| [07-recommended-values.md](07-recommended-values.md) | The "Recommended values" dropdown: the rules (starting values), the dialog hook (`dialog@0.1`) and what it returns, and how the hook changes input checking |
| [08-using-from-mcp.md](08-using-from-mcp.md) | Using the plugin from an MCP client: finding an entry and its approval with `plugin.tools`, the call through `execute`, placement with selection references, the result, errors, and the command-line equivalent |
| [09-center-distance.md](09-center-distance.md) | The center distance calculator (a read entry): the formulas per pair, the inputs and outputs, the rack datum, how the result reaches the dialog, and why the last-gear pre-fill was dropped |
| [10-publishing.md](10-publishing.md) | Publishing on the SolidCraft Workshop: what is known about the Workshop, the listing file, the licence and notices, the release checklist and the first-publication commands |
| [11-reedit-and-origin-recheck.md](11-reedit-and-origin-recheck.md) | Recheck on SolidCraft 0.53.0: re-editing a gear in place, reading an origin or axis selection, corrected limits, the plan for 0.2.0, and how editing gears (Edit Gear) was implemented and checked, first for the spur gear and then for all types, also in the app |
| [12-remembering-dialog-values.md](12-remembering-dialog-values.md) | Recheck on SolidCraft 0.68.0: whether the gear dialogs can open with the last values (per-user settings read by the dialog hook), what that would change for scripts and MCP, and the **Start from** choice that was built |

## Findings that mattered most

1. **Insert a sketch as a finished product in one `timeline.add` call.** Calling a command for each curve hits the limit of
   256 host calls per run, and an in-sketch pattern hits the solver limit of 4000 unknowns.
   Passing a sketch feature in which every point is `fixed` inserts even 200 teeth in one call, and the dof becomes 0.
2. **Refer to features by id, not by name.** Running twice in the same design duplicates the feature names,
   and a name reference picks up the first match. Pass the `feature` (id) in the response of `timeline.add` and similar commands to the next command.
3. **Space the fit points evenly, and do not make faces coincide exactly.** Either one causes a later boolean to fail.
4. **`deadline_ms` is at most 30 seconds and includes native processing.** Heavy entries use `"job": true`.
5. **Put the logic behind a host abstraction.** If commands are called through the `Host` trait,
   the tooth profile calculation and the command sequence can be checked with native `cargo test`, and checking on the real host can be left to `plugin test`.

## Not yet confirmed

- In the desktop app, the dialog and execution of the spur, helical and herringbone gears and the placement selection of the spur and helical gears were confirmed
  ("Checking in the desktop app" in [03](03-build-test-install.md)). All eight dialogs have now been opened on screen, but the conditional display of the internal gear
  (the `x-solidcraft-visible-when` that shows or hides the helix angle depending on Tooth style) has not been checked, and the internal gear, rack, bevel gear,
  worm and worm wheel have not been run from the dialog (their execution has been confirmed with `plugin test`).
- "Recommended values" (current version, fields hidden while a preset is chosen) was checked on screen in all eight dialogs, one preset each
  ([07](07-recommended-values.md)). Not checked on screen: running an entry from the dialog with a preset active (covered by the real-host
  test cases only), and the tooltip of the "Recommended values" row in the seven dialogs other than spur.