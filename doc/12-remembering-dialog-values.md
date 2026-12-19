# 12. Remembering the last values in the gear dialogs: recheck on SolidCraft 0.68.0

Date: 2026-12-19 / SolidCraft 0.68.0 (tag `v0.68.0`, `97d97b0c`), compared with `v0.53.0`. **Source and documentation
only; nothing was run.** Files: `docs/plugins.md`, `crates/ui-egui/src/plugin_menu.rs`, `crates/engine/src/plugin.rs`,
`crates/craft-plugin/src/dialog.rs`, `crates/craft-plugin-wasm/src/native.rs` and `crates/engine/src/plugin/tests.rs`.

Today every gear dialog opens with the manifest's defaults. The earlier reasons for not keeping the last values are in
[09](09-center-distance.md) ("Last gear pre-filled: dropped").

## 1. Result

| Question | On 0.68.0 |
|---|---|
| Does the app remember a command dialog's values by itself? | **No.** Only importer dialogs have "Remember these options" (`remembered()` is used only when the entry is an importer). Unchanged since 0.53.0 |
| Can a command's dialog hook read the plugin's per-user settings (`user-storage@0.1`)? | **Yes, read only.** The hook runs with the plugin as `user_storage_caller`; the host test `dialog_hook_reads_only_its_own_user_settings_without_changing_the_callers_authority` checks it. The test is already in 0.53.0, but only the 0.68.0 documentation says so ("Start a settings dialog from saved data": a hook returns saved values as `default`; "for settings that follow the user between designs, use ... `user-storage@0.1`") |
| Can the hook save? | **No.** `set` and `remove` are refused in hooks. The gear entry itself must save the values when it runs |
| Does a Preview run save? | **No.** Settings written during a run are published only when the host accepts the run; the test `worker_settings_publish_only_on_current_acceptance...` checks that a preview publishes nothing |
| Undo | A settings write is not part of the design and is not undone |
| Can the hook tell the dialog from a script or MCP call? | **No.** `plugin.run` and MCP tools call the same hook once, with the same input (the caller's values with the schema defaults filled in). Keys the caller left out are filled from the hook's `default`/`value`; keys the caller passed are kept |

So the plan that was dropped in [09](09-center-distance.md) is now documented and possible. **The last point is the
one that stays:** whatever the hook pre-fills in the dialog, a script or an agent that leaves a key out gets it too.

## 2. How it would work

1. Add `user-storage@0.1` to the capabilities (a new permission: the user approves the update again, and the Workshop
   listing gets one more permission).
2. Each gear entry, when its run succeeds, saves the values it received under one key per entry (for example
   `last.spur`), without the picks (`position`, `axis`) and without `gear`/`keep_placement`. About 1 KiB per entry, well
   under the 64 KiB limit. Edits made with Edit Gear may or may not count as "last used"; to decide.
3. The dialog hook reads that key and returns each saved value as `default`. It skips this when `gear` > 0 (Edit Gear
   fills the form itself) and checks every value against the current schema first (older versions may have other
   fields or limits).
4. A user-edited field is never overwritten by a hook `default`, and "Restore defaults" in the dialog should still
   give the manifest's values (not checked).

## 3. The choice for scripts and MCP

| Option | Dialog | Scripts and MCP |
|---|---|---|
| A. Always pre-fill | Opens with the last values | **Change:** a left-out key takes the user's last value, so the same call can make a different gear on another day or PC. doc/08 has to say so; agents would have to pass every value |
| B. A "Start from" choice in the dialog (`Defaults` / `Last used`), default `Defaults` | One click, then the last values fill every field the user has not edited | Unchanged: scripts never pass it, so they get `Defaults` |
| C. B, but the choice itself is remembered | Opens with the last values after the first choice | Same problem as A: the hook can't know whether to apply the remembered choice |

B is the only one that keeps the rule that a left-out key takes the schema's default. A is the most convenient in the
dialog.

## 4. Implemented: option B (0.3.0)

The user chose B. Built on 2026-12-19; checked with the native tests and `plugin test` on SolidCraft 0.68.0, **not yet
on screen**.

### What was built

- **The field.** `start_from` (`$defs`, `tools/make_manifest.py`), a string choice `defaults` ("Defaults", the default)
  / `last` ("Last used"), title "Start from", first in each of the eight gear dialogs. Its description says it only fills
  the dialog and that scripts and MCP leave it out. Not in `edit-gear` or `center-distance`. plugin.json grew to
  18,021 bytes.
- **The permission.** `"user-storage@0.1"` in `capabilities`. The component already imported the
  `craft:plugin/user-storage@0.2.0` interface: the `command-plugin` world of the WIT copied for 0.2.0 includes it, and the
  0.68.0 WIT has the same interface (it differs from ours only in an additive `control.usage` and new panel/screen
  worlds), so `wit/plugin.wit` was not changed. **`min_host_version` stays 0.53.0**: the WIT of tag `v0.53.0` is
  byte-for-byte ours but for two comments, its `docs/plugins.md` already documents `user-storage@0.1` for command plugins,
  and its `update_dialog` already sets `user_storage_caller` for the hook (the test named in section 1 is in 0.53.0).
  Only tested on 0.68.0.
- **`Host`** (`src/gears.rs`) got `user_get(key) -> Option<String>` and `user_set(key, value) -> Result<(), String>`, with
  defaults (no settings) so the calculator's test hosts need nothing. The wasm host (`src/lib.rs`) calls
  `user_storage::get`/`set`; the test design (`tests/common/mod.rs`) keeps a map, records the keys read and can refuse
  writes.
- **Saving** (`src/last.rs`, called at the end of `gears::execute`): every successful run of a gear entry, new gear or
  edit, sets `last.<entry>` to the parameters it received without `position`, `axis`, `gear`, `keep_placement`,
  `start_from` and nulls. A few hundred bytes per entry, eight keys at most. The write comes after everything else
  succeeded; the host also drops it if the run fails, and a Preview never publishes. A refused write (a full settings
  file, say) does not fail the gear: the run logs "The values were not kept for Start from: ...". Runs from scripts and
  MCP save too (doc/08 says so).
- **The hook** (`gears::dialog_hook`, `gears::dialog_with`): only for a gear entry, `start_from` = `last` and `gear`
  absent or 0, it reads `last.<entry>`. Each saved key that is still a property of the entry, is not one of the keys
  above, and fits the current schema (type, `minimum`/`maximum`, `oneOf`/`enum`; checked against plugin.json, which is
  built into the component with `include_str!`) is replied as `{"default": value}`. Unreadable JSON, a value that is not
  an object, or a value that no longer fits is left out without a note. With `gear` > 0 nothing is read and `start_from`
  gets `{"visible": false}`. The Gear-to-edit part (`edit::patch_dialog`) is unchanged.
- **With the presets.** The preset part is computed by `presets::dialog_patch` on a view of the values
  (`last::view`): a saved value replaces a received one that is absent or still equals the field's schema default (the
  app sends an untouched field with its value from before the hook's defaults, `hook_values` in
  `crates/ui-egui/src/plugin_menu.rs`). So a remembered *Machining* hides its fields and its hint uses the remembered
  module. Every key gets one patch object: a `default` is added to whatever else the reply says about that field (for
  example `{"visible": false, "default": 0.12}` on a governed field, `{"default": "machining", "hint": "..."}` on
  `preset`, `{"visible": ..., "default": "y"}` on `axis_default`).
- **Programmatic calls.** `plugin.run` and MCP fill omitted keys from schema defaults before the hook, so `start_from`
  is `defaults` and nothing is read. A caller that passes `"start_from": "last"` gets the remembered values for the keys
  it leaves out (the app keeps the keys it passes). The plugin itself refuses any other value of `start_from` (the host's
  schema check refuses it first: `must be one of`).
- **Gear records.** `start_from` is also left out of a gear's record in the design (`edit::kept_params`), so Edit Gear
  opens with it at *Defaults*.

### What differs from the plan

- **Governed fields are kept as used.** While a recommended preset is active, the kept backlash, addendum, dedendum and
  root fillet are the values the gear was built with, not what the dialog sent for the hidden fields. With the preset
  restored they are ignored anyway; see the next point for when they matter.
- **A field set back to its default after *Last used* filled it.** The hook gets no list of the fields the user edited:
  an untouched field and a field the user set to its schema default look the same to it. The app keeps the user's
  value (it never overwrites an edited field with a hook `default`), but the hook's own view takes the remembered one.
  This matters only for the preset part, which reads `preset` and `module`: after *Last used* restored *Machining*,
  choosing *Manual* again (the default) leaves the governed fields hidden and the hint on *Machining*, and the run then
  uses the hidden fields' values (the ones the last gear was built with, by the point above). Setting **Module** back
  to 2 after *Last used* restored another module leaves the hint at the remembered module, while the gear uses 2.
  Choosing *Defaults* again clears it. Documented in the README. It can't be fixed in the plugin: from the hook's input
  the two cases are the same.
- Edits with Edit Gear count as "last used" (section 2 left it open).
- "Restore defaults" in the dialog was not checked (section 2, point 4).

### Tests

- Native, `tests/last.rs` (16): the manifest (the field first in all eight dialogs, its choices, title and description,
  the capability, `min_host_version`); saving (the excluded keys, values as used with a preset, edits saving and each
  run replacing the key, nothing kept by a failed run, the calculator or Edit Gear, a bad `start_from`, a refused write
  not failing the gear); the hook (*Defaults* and a script's omitted key read nothing; *Last used* replies every kept
  value as a default that fits the schema, with the preset part from the remembered values; an untouched dialog filled
  that way makes the same gear as the run it remembers, for every entry; values that no longer fit, unreadable or empty
  settings are left out; `gear` > 0 reads nothing and hides `start_from`; edited preset and module win in the preset
  part; a script passing `last`). `tests/edit.rs` now expects the `start_from` patch while editing.
- Real host (`first-gear-maker/tests/`): `spur-start-from-last` (each case gets an empty settings folder, so *Last used*
  finds nothing and the defaults apply; the hook reads and the run writes user settings without an error) and
  `error-bad-start-from`.

- Real host, headless (`solidcraft-cli run` with four `plugin.run` calls on the package folder in one script,
  `SOLIDCRAFT_SETTINGS_DIR` pointing at a scratch folder, SolidCraft 0.68.0):
  1. `{"module": 3, "teeth": 30, "bore": 0, "preset": "machining", "axis_default": "y"}` made `Spur Gear m3 z30`.
  2. `{"start_from": "last"}` made `Spur Gear m3 z30 (2)`: module 3, 30 teeth, machining, axis from `axis_default`, no
     bore. So the hook read the settings on the real host, SolidCraft accepted its reply, and the omitted keys took the
     remembered values.
  3. `{"start_from": "last", "teeth": 12}` made `Spur Gear m3 z12`: the key the caller passed was kept.
  4. `{}` made `Spur Gear m2 z20` with a 5 mm bore and the Z axis: without `start_from` nothing remembered is used.

  The settings file then held one key, `last.spur`, with the 14 values of the last run (the host fills in the schema
  defaults before the plugin runs, so every field but the picks and the editing fields is kept), about 230 bytes.

Not checked at first: the dialog on screen (see "In the desktop app" below for what was checked later).

### In the desktop app

2026-12-19, SolidCraft 0.68.0 (in Japanese), this build temporarily in place of the installed 0.2.0, in a new design:

| Step | Result |
|---|---|
| Gears ▾ › Spur gear | **Start from** is the first field, set to Defaults. SolidCraft translates the title "Start from" with its own catalog, as a Japanese word meaning "start shape" |
| Module 3, 30 teeth, Run | The gear is made, and the user settings file (`%APPDATA%/SolidCraft/data/plugin-user-data/first-gear-maker.json`) has `last.spur` with module 3 and 30 teeth, without `position`, `axis`, `gear`, `keep_placement` or `start_from` |
| Spur gear again | Opens with Defaults (module 2, 20 teeth) |
| Select the body, Edit Gear, Run | The filled form has no Start from field (hidden while editing) and shows module 3, 30 teeth |

Not checked in the app: choosing **Last used** in the dropdown. The dropdowns of the dialog did not open through screen
control (mouse, keyboard or accessibility), so the filling itself was only seen headless (above).

Later the same day the user tried *Last used* in the app: the dialog filled with module 3 and the remembered teeth, and
*Defaults* put back module 2 and 20 teeth. **A field changed before choosing *Last used* keeps the user's value. This
is SolidCraft's design, not a plugin bug:** when the app applies a hook reply, it skips every field the user has
edited (`apply_hook_reply` in `crates/ui-egui/src/plugin_menu.rs`: `if field.edited { continue; }`), and the run treats
those fields as protected. Only the dialog's **Restore defaults** clears that mark. A plugin has no way to ask for an
overwrite, so the README says to choose *Last used* first or click **Restore defaults** before it. If a later
SolidCraft lets a hook overwrite edited fields, revisit this.
