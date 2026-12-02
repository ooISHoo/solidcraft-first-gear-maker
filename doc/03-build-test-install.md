# 03. Build, test, install

These are the steps that were actually carried out in this environment (Windows 11 / SolidCraft 0.50.0).

## Requirements

| Tool | Purpose | Installation |
|---|---|---|
| Rust (verified with 1.98) | Building the component | rustup |
| `wasm32-unknown-unknown` target | Plain Wasm that does not use WASI | `rustup target add wasm32-unknown-unknown` |
| `wasm-tools` (verified with 1.263) | Core module → component conversion | `cargo install wasm-tools --locked` |
| `solidcraft-cli` | `plugin check` / `plugin test` | Bundled with SolidCraft (it is on the PATH) |
| Python 3 | Generating the manifest, icons and zip (`tools/`) | — |

**Do not build with a WASI target (`wasm32-wasip1` / `wasip2`).** The host does not link WASI, so
a component that imports `wasi:*` is rejected. `cargo-component` is not needed either.

## Build

```powershell
./build.ps1
```

It does the following, in this order:

1. `python tools/make_icons.py` … `first-gear-maker/icons/*.svg`
2. `python tools/make_manifest.py` … `first-gear-maker/plugin.json` (an error if it exceeds 64 KiB)
3. `cargo test` (native. It checks the tooth-profile calculation and the command sequence each entry sends)
4. `cargo build --release --target wasm32-unknown-unknown`
5. `wasm-tools component new …/first_gear_maker.wasm -o first-gear-maker/first-gear-maker.wasm`
6. `solidcraft-cli plugin check first-gear-maker`
7. `python tools/package.py` … `dist/first-gear-maker-<version>.zip` (with its SHA-256), then `python tools/make_workshop.py` … `solidcraft-workshop.json` ([10](10-publishing.md))

Key points on the Rust side (`first-gear-maker-src/`):

- `Cargo.toml`: `crate-type = ["cdylib", "rlib"]` (the rlib is for the native tests),
  `wit-bindgen` is a dependency only for wasm32, and release uses `opt-level = "s"`, `lto`, `strip`, `panic = "abort"`.
- `wit/plugin.wit`: a copy of `crates/craft-plugin/wit/plugin.wit` from the SolidCraft repository, taken **from the same version**.
  If you build with a WIT of a different version, `plugin check` says `built against craft:plugin@...`.
- `src/lib.rs`: `wit_bindgen::generate!({ path: "wit", world: "command-plugin" })` and
  the implementation of `exports::craft::plugin::entry::Guest`. Only this part depends on Wasm; the rest can also be built natively.
- The result is about 230 KB.

## Check

```powershell
solidcraft-cli plugin check first-gear-maker
```

Without running the plugin, it performs all the checks the host makes at install time and at run time
(manifest, size, permissions, limits, the component's world and WIT version, icons).
For each problem it shows how to fix it. With `--json` you also get the `approval` hash.

Errors actually encountered:

| Message | Cause |
|---|---|
| `entry "worm_wheel" is not a valid name` | Entry names may contain only lowercase letters, digits and hyphens. **Underscores are not allowed** |

## Test (`plugin test`)

```powershell
solidcraft-cli plugin test first-gear-maker --require-cases
```

- It installs the package into a scratch folder with the real installer and runs `plugin.run` on each
  `first-gear-maker/tests/*.json` case, one at a time, in a **new session**. It does not touch the user's plugins or designs.
- With `--out DIR` you can keep each case's resulting design (`.sc`) and log. `--json` gives machine-readable results.
- `--require-cases` makes it fail if any entry has no test case.
- The `tests/` folder goes into neither the zip nor the install location.

How to write a case (one case per file):

```json
{
  "entry": "spur",
  "params": {"module": 2, "teeth": 20, "width": 10, "bore": 0},
  "expect": {
    "reply": {"result": {"pitch_diameter": 40, "tip_diameter": 44}},
    "model": {"body_count": 1, "total": {"volume_mm3": 12371.96}},
    "tolerance": 0.0002
  }
}
```

- `expect.reply.result` is a partial match against the JSON the entry returned, and `expect.model` is a partial match against the result of `inspect.measure`.
- If you write `"design": "plate.sc"`, the case runs on top of that design in the `tests/` folder (the default is an empty design).
  This is used for the cases that pass existing geometry as a selection reference (`placed-*.json`).
- For objects, only the keys you wrote are matched; for arrays, all elements are matched. The position of each body can be checked with
  `"model": {"bodies": [{"name": "Body1"}, {"name": "Spur Gear m2 z20", "bbox": {"min": [...], "max": [...]}}]}`
  (this was confirmed by deliberately writing a wrong value and seeing it fail with `model.bodies[1].bbox.max[0] is 68.5, and the test expects 70.5`).
- `expect.tolerance` is the tolerance for numbers (relative; the default is 1e-6). Because of the spline approximation, it is set to 2e-4 for volume.
- To check an error, use `"expect": {"error": "invalid_input", "message": "text the error must contain"}`.
  `message` is matched against the text of the `reason` the plugin returned (the field name is not included).

- The design may hold the plugin's own data. `gear-with-hole.sc` has a recorded spur gear (feature 2) and a later hole. The
  spur gear's editing cases start from it, and their expected values are written by hand. `<entry>-with-hole.sc` is the
  same for each of the other seven types. **`python tools/make_fixtures.py` writes all eight designs, saved without the
  cache, and the cases `edit-<entry>` and `error-edit-<entry>-list` of the seven types** (build the plugin first). It
  measures the expected volume and box on a newly made gear with the same hole. Run it again when the records or the
  gears' features change.

`python tools/check_edit.py` covers what one run per case can't: edit after edit, undo and redo, save and reopen, and
whether a refused run left everything as it was. It drives `solidcraft-cli mcp --headless`, whose session goes on after a
refused command (a `solidcraft-cli run` script stops there). The checks and their results are in
[11](11-reedit-and-origin-recheck.md#10-all-gear-types).

`python tools/compare_calls.py` shows that new gears are still made in the same way: it runs the released code and the
present code natively with the same parameters and compares every call. `cargo test` compiles the tests with optimisation,
since some of them try every field of every gear.

To look at the results:

```powershell
solidcraft-cli plugin test first-gear-maker --out out
```

```powershell
solidcraft-cli snapshot --in out/helical-right.sc --out helical.png --no-grid
```

## Running an entry from the CLI

Pass the approval hash to `plugin.run`. The hash is the `approval` from `plugin check --json`.

```json
{"commands": [
  {"command": "plugin.run", "params": {
    "path": "first-gear-maker",
    "approval": "<the approval from plugin check --json>",
    "entry": "helical",
    "params": {"module": 2, "teeth": 24, "width": 15, "helix_angle": 20}}}
]}
```

```powershell
solidcraft-cli run run.json --results --save gear.sc
```

- The folder name in `path` must be the same as the plugin id.
- One `plugin.run` = one Undo step (it was confirmed that a single `edit.undo` removes one whole gear).
- Changing even one byte of `plugin.json` or the wasm changes the hash.
- A name of the form `<plugin-id>.<entry>` (for example `first-gear-maker.spur`) is a **tool name for agents**: through
  SolidCraft's MCP server it is run with the MCP tool `execute` and `{approval, params}` (see [08](08-using-from-mcp.md)).
  It cannot be used as a command id on the command line (`solidcraft-cli exec first-gear-maker.spur ...` gives
  `error: unknown command first-gear-maker.spur`). From a script, use `plugin.run`.
- For an installed plugin, `plugin.tools {"name": "first-gear-maker.spur"}` also returns the approval; it equals the one
  from `plugin check --json` on the identical package.
- The entries declare a dialog hook, so `plugin.run` checks the parameters against the schema first and fills omitted keys
  with the schema's defaults (for example `bore` 5 mm for the spur gear); pass `"bore": 0` for a gear without a bore.

## Install

Desktop app: choose `dist/first-gear-maker-0.2.0.zip` in **Preferences › Plugins › Install plugin…**.
The confirmation screen shows the requested permissions (none for this plugin); click **Install**. No restart is needed, and
a **Gears** button appears in the Plugins group of the Model tab.

To do it with a command (no dialog appears):

```powershell
solidcraft-cli --keep-plugin-approvals exec plugin.install '{"path":"dist/first-gear-maker-0.2.0.zip","dry_run":true}'
```

Then do the real install, adding the `approval` and `archive` from the `dry_run` response:

```powershell
solidcraft-cli --keep-plugin-approvals exec plugin.install '{"path":"dist/first-gear-maker-0.2.0.zip","approval":"…","archive":"…","approve":{}}'
```

- The form above is for PowerShell 7 (a `"` inside single quotes is passed through as is). In Windows PowerShell 5.1 it must be escaped as `\"`.
- The install location is `%LOCALAPPDATA%\SolidCraft\plugins\first-gear-maker\`.
- To replace an installed package, add `"replace": true`.
- `--plugins-dir DIR` lets you use a different plugins folder (in verification, this was used to install into a scratch folder and check).
- To remove it, use `plugin.remove {"id": "first-gear-maker"}` or Remove in Preferences. Gears already created remain as they are.
- **If you replace the package while the app is running, restart the app.** The running app still holds the old approval hash, so
  running an entry is rejected with `approval does not match this manifest and component; inspect and review again`, and
  Preview no longer shows anything either (reopening the Plugins page of Preferences did not fix it).

## Checking in the desktop app

On 2026-11-27, the following was checked in the app after installation (done by operating the screen).
The first rows were checked before the plugin was renamed (it was then called "Gear Maker", id `gear-maker`); the
rows from "Dialog header" on were checked with `first-gear-maker` 0.1.0, the "Preset" rows with the current (hidden-fields)
version of the dialog hook. Details are in [07-recommended-values.md](07-recommended-values.md).

| What was checked | Result |
|---|---|
| Preferences › Plugins | The plugin (then "Gear Maker 0.1.0"; it would now read "First Gear Maker 0.1.0", not rechecked in this list) appears in the list in the enabled state |
| The Plugins group of the Model tab | Gears button and dropdown (8 entries, with icons) |
| Dialog | The field labels, units and collapsible sections are displayed |
| Spur gear Preview | It is shown as soon as the dialog opens and follows changes to the tooth count, bore and keyway |
| Spur gear Run | Body `Spur Gear m2 z30`, a group of the same name in the timeline, and the view fits automatically |
| Helical and herringbone (job) Run | The gear is generated in a few seconds to ten-odd seconds. The dialog has no Preview |
| Placement (spur gear) | Clicking the edge of a boss with the "Position" field moves the preview onto the boss, and the gear can be generated as is |
| Placement (helical gear) | Clicking the side face of a plate generates the gear at the clicked position, along the face normal |
| Dialog header (after the rename) | "First Gear Maker 0.1.0 · Generates involute gears: ..." |
| Recommended values (spur gear) | The dropdown sits right after Module, shows "Manual" by default and lists the three options |
| Preset: hiding, all eight dialogs | With a recommended option chosen (one per dialog), the governed fields disappear: Backlash, Addendum, Dedendum and Root fillet for spur, helical, herringbone and rack; the first three for internal and bevel; Backlash (axial) for worm and worm-wheel. Every section keeps at least Pressure angle, no heading is left without a field, no error or warning note. Preview keeps working (spur, rack) |
| Preset: back to Manual (spur) | The four fields reappear with 0.00 mm, 1.00, 1.25 and 0.380 |
| Preset: tooltip (spur, machining, module 2) | The "Recommended values" row's tooltip lists the values in use, as the hook returns them |
| Preset: previous version | An earlier build greyed the fields out and wrote the numbers into them, which could leave a hand-edited number on screen that was not used; it was replaced by hiding the fields |

Note: to operate the running app from SolidCraft's MCP server, external control on the app side
(`agent_control` in the settings, off by default) must be enabled. While it is off, MCP runs in a headless session and
nothing appears on the app's screen. For this check the setting was not changed, and the check was done by operating the screen.

## Contents of the distribution zip

`dist/first-gear-maker-<version>.zip` (the version from `plugin.json`):

```text
first-gear-maker/
  plugin.json
  first-gear-maker.wasm
  icons/*.svg
  LICENSE
  THIRD_PARTY_NOTICES.md
```

The host accepts the two extra text files: `plugin check` on the zip reports "no problems", and `plugin test` on the zip
(which installs it into a scratch folder with the app's installer) ran every entry (2026-11-27, SolidCraft 0.50.0).

In the zip, the files are either "placed at the top level" or "placed inside a single top-level folder". The limits are 256 entries, 16 MiB per file and 64 MiB in total.
