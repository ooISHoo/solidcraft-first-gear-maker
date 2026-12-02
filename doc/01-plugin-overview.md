# 01. Overview of the SolidCraft plugin mechanism

Survey date: 2026-11-27 / Target: SolidCraft 0.50.0 (commit `eeb366c2`)

## Sources

The installation (`C:\Program Files\SolidCraft`) contains only the exe files, and no documentation is bundled.
The following were used as primary sources.

| Source | Content |
|---|---|
| `solidcraft-cli --help` / `solidcraft-cli plugin --help` | The existence of `plugin check` / `plugin test` and their arguments |
| `solidcraft-cli commands [FILTER]` | The ids and parameter descriptions of all commands (930 of them). These are the same commands a plugin can call |
| MCP `describe_command plugin.*` | The input and output schemas of `plugin.check` / `plugin.inspect` / `plugin.run` / `plugin.install` (= the manifest schema) |
| Public repository `tangency-labs/solidcraft` (same commit as the installed version) | The files in the table below |

Relevant files in the repository (read them at the matching version; during 0.x, a minor release can break compatibility):

| Path | Content |
|---|---|
| `crates/craft-plugin/wit/plugin.wit` | **The WIT definition (the contract itself)**. `craft:plugin@0.2.0` |
| `docs/book/src/dev/plugins.md` | The "Writing a plugin" tutorial (Rust). This is the one to read first |
| `docs/plugins.md` | Reference (dialog annotations, installation, ribbon placement, jobs, exposing tools and so on) |
| `docs/plugin-runtime.md` | Runtime limits, permissions and the consent flow |
| `docs/rfcs/0002-plugins.md` | Design policy (RFC) |

## What a plugin is

- **One folder (a .zip when distributed)** = `plugin.json` (the manifest) + one **WebAssembly component**.
- The folder name must be the same as the plugin's `id`.
- It runs in the wasmtime sandbox. **No WASI and no network**. Files are limited to the folders the user has approved.
- It cannot carry UI code. SolidCraft draws the dialog from the `input_schema` (JSON Schema) in `plugin.json`.
- Kinds: **command** (runs commands on the open design) / **importer** / **exporter** / panel (`ui@0.1`).
  Gear generation is a command plugin.

## How a command plugin works

1. The user picks an entry from the Plugins menu or ribbon, and a dialog built from the schema opens.
2. Run starts `plugin.run`, and the host calls the component's `entry.execute(entry, params_json)`.
3. The plugin calls **the app's commands (the same ones as MCP and the CLI)** with `commands.run(command_id, args_json)` to build the geometry.
   There is no separate geometry API.
4. On success, the edits made in that run are adopted together as **one Undo step**.
   On an error, a trap or an exceeded limit, everything is discarded (the design does not change).
5. The results are **ordinary native features**, so the design can be opened and recomputed without the plugin.
   However, changing the plugin-side parameters requires running it again (plugin-specific parametric features are not implemented yet,
   nor in 0.53.0; [11](11-reedit-and-origin-recheck.md) plans another way to re-edit a gear).

## Key points of the WIT (`command-plugin` world)

```wit
// import (provided by the host)
commands.run(command: string, args: json) -> result<json, plugin-error>
log.log(level, message)
control.progress(fraction: f32, message)   // progress display
control.cancelled() -> bool
files.read-file / write-file               // approved folders only
clock.now()                                // fixed value without the permission
// export (implemented by the plugin)
entry.execute(entry: string, params: json) -> result<json, plugin-error>
```

`plugin-error` is one of `permission-denied` / `command-failed` / `limit-exceeded` / `invalid-manifest` /
`invalid-input{field, reason}` / `trap` / `cancelled` / `unsupported`.
Return `invalid-input` when the input is malformed, and `unsupported` when it is valid but not supported.

## Permissions and consent

- **List the exact ids of the commands to call** in `runtime.commands` (no wildcards, at most 128). Commands that are not listed are rejected.
- Commands that reach outside the design are grouped: `file` / `doc` / `app` / `plugin`.
  To use them, request them in `runtime.permissions.command_groups`, and the user approves them at install time.
  Gear generation needs none of them (= zero permissions).
- **Approval hash**: the `approval` returned by `plugin.inspect` is the SHA-256 of the bytes of `plugin.json` and the wasm.
  `plugin.run` requires this hash to match. If even one byte changes, it must be obtained again.
- Installing a plugin, listing plugins and opening a design never execute any plugin code.

## Limits (default / maximum)

| Item | Default | Maximum |
|---|---|---|
| fuel (roughly the number of Wasm instructions) | 10,000,000 | User cap 100,000,000,000 (can be changed in the settings) |
| Memory | 64 MiB | User cap 128 MiB (anything above is approved at install time) |
| Execution time `deadline_ms` | 5,000 | 30,000 (**includes the execution time of native commands**) |
| Number of host calls | 256 per run | 1,048,576 for an entry with `"job": true` |
| Component size | — | 16 MiB |
| `plugin.json` | — | 64 KiB (this note used to say 16 KiB, which is only in the hint text of `plugin check`; see [11](11-reedit-and-origin-recheck.md)) |
| Entry name | — | 1 to 64 characters of lowercase alphanumerics and hyphens (no underscores), up to 32 per plugin |
| Parameters / one result / final result | — | 1 MiB of JSON each |

An entry with `"job": true` can run for up to 10 minutes, but in exchange the dialog **shows no Preview**
(a progress row appears in the operation panel).

## What is adopted and what is not (confirmed in 0.50.0)

A plugin run is performed on a copy of the design, and on success the result is adopted into the original design.
These are the results confirmed in both the headless CLI and the desktop app:

| Command called | Design after adoption |
|---|---|
| `timeline.add`, feature commands (`solid.*`) | Reflected |
| `body.rename` | Reflected (a duplicate name becomes `Name (2)`) |
| `timeline.group` | Reflected (it goes into `timeline_groups`) |
| `view.fit` | Returned as `view` in the `plugin.run` response, and the window applies it |
| `browser.visibility` | **Not reflected** (even if a sketch is hidden, it is still shown after adoption. The same happens in the desktop app) |

A sketch used for an extrude is hidden automatically, but sketches used for a sweep, loft or coil stay visible.
Since it turned out to have no effect, the `browser.visibility` call was removed from this plugin
(which also reduces the requested commands by one).

## How it looks to agents

The command `plugin.tools` lists the entries of the installed, enabled plugins as tools named `<plugin-id>.<entry>`,
with their `input_schema` and, when asked for one tool by name, the `approval` a call needs. Through SolidCraft's MCP
server, the MCP tool `execute` runs such a name as a command with `{approval, params}`; this was confirmed for this
plugin. The arguments are strictly checked against `input_schema`. SolidCraft's documentation also says that each entry
appears in the MCP tool list as a tool of its own and that the in-app assistant asks before running one; that was not
confirmed (the dedicated tools were not in the tool list of the client used). On the command line the name is not a
command; use `plugin.run`. How to call the entries from MCP is in [08](08-using-from-mcp.md).
