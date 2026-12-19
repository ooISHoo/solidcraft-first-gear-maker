# 02. The manifest (`plugin.json`) and the dialog

## Minimal configuration

```json
{
  "id": "plate-maker",
  "name": "Plate Maker",
  "version": "0.1.0",
  "description": "Adds a square plate.",
  "capabilities": ["commands@0.2"],
  "runtime": {
    "module": "plate-maker.wasm",
    "commands": ["solid.box"],
    "entries": [{
      "name": "plate",
      "effect": "edit",
      "input_schema": {"type": "object", "properties": {
        "size": {"type": "number", "title": "Size", "default": 40, "minimum": 1, "unit": "mm"}
      }},
      "slots": [{"kind": "ribbon", "name": "Model"}]
    }],
    "limits": {"fuel": 1000000000, "memory_mib": 32, "deadline_ms": 5000}
  }
}
```

| Field | Constraints |
|---|---|
| `id` | 1 to 64 characters of lowercase alphanumerics and hyphens. It must **match the folder name** |
| `name` / `version` / `description` | Up to 80 / 32 / 240 characters. Unknown fields are rejected |
| `capabilities` | A command plugin uses `commands@0.2` (plugins written for 0.1 also work) |
| `runtime.module` | The name of a `.wasm` file in the same folder (lowercase, no directories) |
| `runtime.commands` | The list of command ids to call (at most 128) |
| `runtime.entries` | 1 to 32 entries. `name`, `effect` (`edit`/`read`), `input_schema`, `slots`, `job` |
| `runtime.limits` | Write **all three** of `fuel`, `memory_mib`, `deadline_ms` (to omit them, omit the whole object) |
| `runtime.ribbon_groups` | Combines several entries into one ribbon button (a dropdown) |
| `runtime.permissions` | `command_groups` / `files` / `clock`. `net: true` is rejected |

## Entry placement (`slots` / `ribbon_groups`)

- Even with nothing written, every entry appears in the **Plugins group of the Model tab** and in the **Plugins menu**.
- With `{"kind":"ribbon","name":"Model"}` and the like, a group named after the plugin can be created in an existing tab
  (Model, Surface, Assemble, Insert, Inspect, Manage, View, Sketch, Sheet Metal, Weldments).
- `{"kind":"menu","name":"File"}` / `"Help"` adds the entry to a menu. Any other menu name is ignored.
- `ribbon_groups: [{"label": "Gears", "icon": "icons/x.svg", "entries": [...]}]` combines the buttons in the
  Plugins group of the Model tab into one, and lets the user choose an entry from a dropdown.

## Dialog = `input_schema`

Each property becomes one field. The main things that can be used:

| Notation | Effect |
|---|---|
| `"type": "number" / "integer" / "boolean" / "string"` | Number / integer / checkbox / string |
| `"title"`, `"description"`, `"default"`, `"minimum"`, `"maximum"` | Label, description, default value and range (the host checks the range before execution) |
| `"unit": "mm"` | The unit shown after the number |
| `"enum": [...]` | Dropdown (the values are shown as they are) |
| `"oneOf": [{"const": v, "title": "Display name"}]` | Dropdown (with display names) |
| `"x-solidcraft-field-order": "declared"` at the root | Arranges the fields in declared order (the default is required order, then the rest in **alphabetical order**) |
| `"x-solidcraft-section": "Heading"` | A heading above that field (used together with declared order) |
| `"x-solidcraft-sections": "collapsible"` at the root | Each heading can be collapsed |
| `"x-solidcraft-visible-when": {"field": "a", "eq": v}` | Shown only when the condition is met. **Hidden keys are not sent** |
| `"x-solidcraft-enabled-when": {...}` | Greyed out when the condition is not met (the value is still sent) |
| `"x-solidcraft-defaults": [{"when": cond, "value": v}]` | Conditional default values |
| `"x-solidcraft-icon": "icons/x.svg"` at the root | The entry's icon (64×64 viewBox; the colours must be palette colours or `currentColor` only) |
| `"$ref": "#/$defs/name"` | A reference to a shared field definition (`$defs` directly under the manifest also works) |
| `"x-solidcraft-selection": {"version":1,"accept":["edge"]}` | An array field that receives geometry selected in the viewport. Only six kinds are accepted, and the keywords that can be written on the property are also limited ([06](06-point-and-axis-picking.md)) |
| `"dialog_hook": true` on the entry (with `"dialog@0.1"` in `capabilities`) | Not an annotation but a hook: the plugin's `update-fields` export patches fields (value, default, enabled, hint, ...) as the dialog changes. Used for "Recommended values"; see [07](07-recommended-values.md), including how it changes input checking |

Conditions are limited to `{"field","eq"}` / `{"field","in":[...]}` / `{"all":[...]}` / `{"any":[...]}` / `{"not":...}` (expressions cannot be written).

Results confirmed by actually displaying the dialog in the desktop app (`doc/images/dialog-preview.jpg`):

![Spur gear dialog with "Machining (auto)" chosen: Backlash, Addendum, Dedendum and Root fillet are hidden, and the preview is at the origin](images/dialog-preview.jpg)

- The field titles, units (mm / deg), integer spin buttons, checkboxes, `oneOf` dropdowns,
  collapsible sections and declared order all display as intended (it was first checked with Japanese titles, which SolidCraft renders correctly too).
- The top of the dialog shows "plugin name version · description".
- **What appears in the menu and in the dialog heading is the entry's `name`** (`spur`, `worm-wheel` ...).
  Writing a `title` at the root of `input_schema` did not make it the heading.
  Because `name` allows only lowercase alphanumerics and hyphens, 0.50.0 has no way to give the heading a display title.
- When `ribbon_groups` is written, one button (Gears ▾) appears in the Plugins group of the Model tab,
  and the dropdown lists each entry with its icon.
- A normal entry gets a Preview checkbox, and the result is shown in yellow each time a value changes.
  A job entry does not get one.
- A **read** entry (`"effect": "read"`, the `center-distance` calculator) gets no Preview checkbox either; its buttons are
  Close (not Cancel) and Run. Run keeps the dialog open and shows the entry's result JSON, pretty-printed, in a box at the
  bottom under the host's label (the Japanese for "Result" in a Japanese app). The text in the box can be selected and
  copied. It is not refreshed when the inputs change; it keeps the last Run's result until Run is pressed again. A failed
  Run puts the error in the box in red and also raises a notification. Details in [09](09-center-distance.md).
- A dialog shows about 26 characters of a field title and about 24 of an option title, then cuts them with an ellipsis; a
  string field shows about 23 characters of its value (seen on the calculator's dialog). An **open** dropdown list shows
  its option titles in full (the list is wider than the field), but the **closed** dropdown shows the selected option cut
  to the field's width. In the gear dialogs, whose label column is wider, the dropdown is narrower: about 19 characters of
  "Recommended for machining (auto)" and about 24 of "Auto (follow the position pick, else Z)" fitted (the font is
  proportional, so the count depends on the letters), while "Rim thickness (root to outside)" was cut as a title and
  "Backlash (circumferential)" (26) fitted. The labels were therefore shortened ("Machining (auto)", "3D printing (auto)",
  "Auto", "Rim thickness", "Base height", "Diameter factor q", with the rest in the field's `description`). A native test
  (`titles_and_options_fit_the_dialog` in `tests/dialog.rs`) keeps every title at 26 characters or fewer and every option
  title at 24 or fewer; the guideline for new labels is 24 and 18. Seen on screen with the shortened labels: the closed
  dropdown shows "Machining (auto)" and "3D printing (auto)" whole in the spur dialog, and "Rim thickness" (internal),
  "Base height" (rack) and "Diameter factor q" (worm) are no longer cut; the bevel, helical, herringbone and worm-wheel
  dialogs were not opened again.

Points to note:

- **The manifest has no localisation mechanism**: there is one `title` per field, and this plugin writes its titles in English.
  SolidCraft itself translates the labels it recognises when it runs in another language. With the app in Japanese,
  `Teeth`, `Placement`, `Position` and `Axis` were shown in Japanese while every other label stayed English, as the
  screenshot above shows; the worm dialog later showed that the field `Length` and the section heading `Details` are
  translated too. The app's own controls (Run, Cancel, Preview, the "pick" placeholder) are in the app's language too.
  A section heading it does not translate stays English and is drawn in capitals (`TOOTH DETAILS`).
  Where these translations come from is established below.

### Which labels SolidCraft translates, and how this was established (2026-11-27)

The Japanese seen in the dialogs does not come from this plugin:

- Everything the plugin can show is English. `first-gear-maker/plugin.json` and the installed copy
  (`%LOCALAPPDATA%\SolidCraft\plugins\first-gear-maker\plugin.json`, byte-identical) contain only printable ASCII; the icons
  contain no non-ASCII; the Rust sources contain no non-ASCII outside one degree sign in a comment; the installed `.wasm` contains
  no run of two or more Japanese characters. `tools/find_japanese.py` reports 0 lines for the project.
- SolidCraft 0.50.0 carries its UI translations inside `solidcraft.exe` as zlib-compressed JSON catalogs, one per language
  (an English catalog and a Japanese one, each with about 8,600 keys such as `ui.placement` or `ui.plugin_dialog_run`; a few keys
  are English text, such as `Position`). They were found by a read-only scan of the binary: decompressing the zlib streams in it
  and keeping those that parse as JSON. `solidcraft-cli.exe` has no such catalogs (its messages are English).
- **Every plugin label seen translated is exactly the English text of an entry in SolidCraft's English catalog, and the
  Japanese shown is that entry's Japanese.** Labels that match no entry (for example `Tooth details`, `Module`, `Face width`,
  `Position (end of the rack)`) stayed English. The whole label must match; a label that merely contains a catalog word is not
  translated.

| Label (plugin's English) | Where it is defined | Shown in Japanese as | Catalog entry with this English text (evidence) |
|---|---|---|---|
| `Teeth` | `$defs.teeth.title` | the Japanese for "number of teeth" | `ui.comb_teeth` (a curvature-comb setting in SolidCraft) |
| `Placement` | section heading on `position` | the Japanese for "placement" | `ui.placement`, `prefs.placement`, `ui.drawing_panel.placement` |
| `Position` | `$defs.position.title` | the Japanese for "position" | `Position` (a key in English) and four `...position` ids |
| `Axis` | `$defs.axis.title` | the Japanese for "axis" (one character) | `ui.axis`, `prefs.axis`, `cmd.construct.axis` |
| `Length` | worm field `length` | the Japanese for "length" | `Length`, `ui.length` and two more |
| `Details` | worm section heading on `pressure_angle` | the Japanese for "details" | `ui.panel_layout.details` and three more |
| Preview checkbox | SolidCraft (not in the manifest) | the katakana for "preview" | `Preview` |
| Cancel button | SolidCraft | the katakana for "cancel" | `ui.cancel` |
| Run button | SolidCraft | the Japanese for "execute" | `ui.plugin_dialog_run` |
| Placeholder in an empty selection field | SolidCraft (the manifest has no placeholder text) | Japanese | not pinned to one entry: the exact on-screen text was not recorded, and several catalog entries say "select" or "pick" (for example `ui.select`) |

Seen across all eight dialogs (2026-11-27, app in Japanese, current build):

| Label | Translated in | Near-matches that stayed English |
|---|---|---|
| `Teeth` | spur, helical, herringbone, internal, rack, bevel | `Mating gear teeth` (bevel), `Wheel teeth` (worm-wheel) |
| Section heading `Placement` | all eight | |
| `Position`, `Axis` | the seven dialogs that use these titles | rack: `Position (end of the rack)`, `Tooth direction`, `Default tooth direction`, `Flip tooth direction` |
| `Length` | worm | |
| Section heading `Details` | worm, worm-wheel | `Tooth details` in the other six (drawn in capitals) |
| Option `Auto` of Default axis (since the labels were shortened) | seen in spur, internal, rack and worm; the other four use the same definition | The Japanese shown means "automatic", which is right for this option |
| Tooth style option `Straight` | internal | `Helical` and `Herringbone` were not looked at (neither matches a catalog entry) |
| SolidCraft's own controls (selection placeholder, Preview, Cancel, Run) | all | |
| Section heading `Result` and row title `Ratio` | center-distance (the ninth dialog, seen later) | The heading was renamed `Calculated` (not in the catalog) so that it no longer repeats the host's own "Result" label above the Run result box |

Everything else was English, including the entry names in the menu and the dialog headings (`spur`, `worm-wheel`, ...).
Every Japanese label seen is one that the catalog comparison explains, and nothing Japanese was seen outside this list.
(The table keeps the titles of that time: Default axis and Default tooth direction are now Axis if none picked and
Direction if none picked.)

Predictions from the catalog comparison, and how they turned out:

- `Straight` (the internal gear's Tooth style option): **confirmed**. The Japanese word shown means "straight line", which
  is not the gear term for straight teeth, so it reads oddly in that dropdown.
- The entry titles `Internal gear` and `Rack` (catalog entries from SolidCraft's coupling feature) also match, but **cannot be
  observed**: an entry's `title` is not displayed (see above).
- No other title, description, option title or section heading matched at the time. Since the labels were shortened, the
  Default axis option `Auto` matches the catalog entry `Auto` too (its Japanese means "automatic", a correct translation;
  **confirmed** on screen);
  the other new labels (`Machining (auto)`, `3D printing (auto)`, `Manual`, `Rim thickness`, `Base height`,
  `Diameter factor q`) match nothing and stay English. The calculator's `Ratio` matches (seen translated).

The check can be repeated without looking at the screen: compare every label in `plugin.json` with the values of the English
catalog. The matching rule is inferred from this evidence (every label seen translated matches, and every label seen that
does not match stayed English, including the near-matches above); SolidCraft's documentation does not describe it.
`Number of teeth` and `Tooth count` match no catalog entry, so rewording `Teeth` that way would presumably keep it English
(not tried on screen).
- On the plugin side, do not trust `params` too much. Values that come through the dialog have been range-checked, but
  a direct call against a schema without conditional annotations passes straight through, so validate in the code as well.
- Edit entries have **Preview** enabled by default: each time a field changes, the entry is run on a scratch copy and the result is shown in the viewport.
  An entry with `"job": true` has no Preview.
- The `view.fit` / `view.home` called last in the run is applied to the camera after the result is adopted.

## Execution result

The JSON string returned by `execute` goes into `result` in the `plugin.run` response.
It can be verified with `expect.reply` in `plugin test`, so it is convenient to return the computed gear data (such as the pitch circle diameter).
