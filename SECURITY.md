# Security

## What the plugin can do

First Gear Maker is a SolidCraft plugin: a WebAssembly component that SolidCraft runs in its sandbox, with the limits
declared in `first-gear-maker/plugin.json` (`runtime.limits`).

- It requests **no permissions**: no folders or files, no network (SolidCraft never grants plugins network access), no
  clock, no command groups beyond the open design, no settings or plugin storage.
- It calls only these SolidCraft commands, all listed in `runtime.commands` and shown at install time:
  `inspect.measure`, `model.edges`, `model.faces`, `sketch.inspect` (to read picked geometry), `timeline.add`,
  `solid.extrude`, `solid.sweep`, `solid.loft`, `solid.revolve`, `solid.coil` (to build the gear), `body.rename`,
  `timeline.group` and `view.fit`.
- The gear entries change only the open design, and each run is one undo step. The `center-distance` entry is a read entry
  and changes nothing. The dialog hook makes no command calls at all.

## Reporting a problem

Please report security problems through this repository on GitHub: use private vulnerability reporting
("Report a vulnerability" under the repository's Security tab) if it is enabled, or otherwise open an issue without the
details and ask for a private channel. Other bugs are welcome as ordinary issues.

Only the latest release is maintained.
