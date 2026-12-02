# Security

## What the plugin can do

First Gear Maker is a SolidCraft plugin: a WebAssembly component that SolidCraft runs in its sandbox, with the limits
declared in `first-gear-maker/plugin.json` (`runtime.limits`).

- It requests **no permissions**: no folders or files, no network (SolidCraft never grants plugins network access), no
  clock, no command groups beyond the open design, no per-user settings or storage.
- It keeps data **in the open design** (the capability `storage@0.1`): for each gear its dialog values, its position
  and axis, and the ids and names of its features, timeline folder and body. This data is saved in the design file, so
  anyone who gets the file can read it. It holds nothing about the user or the computer, except names typed in the design.
  SolidCraft keeps the data when the plugin is not installed. The plugin does not change data saved by a newer version.
- The capability `forms@0.1` lets `edit-gear` ask SolidCraft to open this plugin's own gear dialog. It changes nothing
  until the user clicks Apply.
- It calls only these SolidCraft commands, all listed in `runtime.commands` and shown at install time:
  `inspect.measure`, `model.edges`, `model.faces`, `sketch.inspect` (to read picked geometry), `timeline.add`,
  `solid.extrude`, `solid.sweep`, `solid.loft`, `solid.revolve`, `solid.coil` (to build the gear), `body.rename`,
  `timeline.group` and `view.fit`; `storage.get` and `storage.patch` (the plugin's data in the design); `selection.get`
  (only `edit-gear`, to find the selected gear); and `document.inspect`, `component.list`, `timeline.inspect`,
  `timeline.rollback`, `timeline.redefine`, `timeline.move_many`, `timeline.dependents`, `timeline.delete` and `timeline.rename` (to check and
  change an existing gear).
- `timeline.move_many` only moves the gear's own old sketches to the end of the timeline, after new ones have replaced
  them. SolidCraft refuses that if a working feature would break.
- `timeline.delete` only deletes those old sketches, after `timeline.dependents` has reported that nothing uses them. If anything else would be deleted, the run fails and
  SolidCraft discards all of its edits.
- The gear entries change only the open design, and each run is one undo step. `edit-gear` makes no edit; it is an edit
  entry because SolidCraft doesn't let a read entry read the selection. The `center-distance` entry is a read entry and
  changes nothing. The dialog hook makes no command calls at all.

## Reporting a problem

Please report security problems through this repository on GitHub: use private vulnerability reporting
("Report a vulnerability" under the repository's Security tab) if it is enabled, or otherwise open an issue without the
details and ask for a private channel. Other bugs are welcome as ordinary issues.

Only the latest release is maintained.
