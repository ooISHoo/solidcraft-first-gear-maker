# Changelog

All notable changes to First Gear Maker. Versions follow [Semantic Versioning](https://semver.org/); the version lives in
`tools/make_manifest.py` (`VERSION`) and `first-gear-maker-src/Cargo.toml`.

## 0.3.1

Needs SolidCraft 0.53.0 or newer (tested on 0.68.0).

- **Center distance: fill from a picked gear.** Two optional fields first in the calculator, **Gear 1** and **Gear 2**,
  take a body or face of a gear made by First Gear Maker. The gear's module, teeth, helix angle, pressure angle and
  profile shift go into its member, and Pair is set: an internal gear becomes gear 2 of an internal pair, a rack fills the
  rack fields (base height and dedendum), a worm or worm wheel the worm pair (starts, diameter factor). With both picked,
  a hint says when they differ in module, helix or pressure angle, or have the wrong hands. Bevel gears and other bodies
  fill nothing and get a hint. Fields you changed keep your values. Scripts and MCP may pass
  `"gear_1": [{"type": "body", "name": ...}]` to fill the keys they leave out; without a pick nothing changes (doc/08,
  doc/09). No new permission.

## 0.3.0

Needs SolidCraft 0.53.0 or newer (tested on 0.68.0).

- The gear dialogs no longer show **Gear to edit**: the dialog hook hides it, and the gear's number is still sent on
  Apply. The **Editing** section (**Keep placement**) shows only when a gear is edited. Scripts and MCP tools still pass
  `gear` and `keep_placement` as before.
- **Start from**, the first field of every gear dialog: *Defaults* (as before) or *Last used*, which fills the dialog
  with the values of your last successful run of that gear type (fields you changed keep your values). The values are
  kept per user, outside the design, for each of the eight gear entries; every successful run replaces them, a new gear,
  an edit and a run from a script or MCP alike (Preview does not). Picks, `gear` and `keep_placement` are not kept.
- New permission: per-user settings (`user-storage@0.1`), where those values are kept. SolidCraft asks to approve the
  update again.
- Scripts and MCP are unchanged: `start_from` only fills the dialog, so leave it out; a key left out always takes its
  default, never a remembered value (doc/08).
- **Default axis** is now titled **Axis if none picked** (the rack's **Default tooth direction**: **Direction if none
  picked**, short enough for the dialog), since it applies only when nothing is picked in Axis. The key stays
  `axis_default`.

## 0.2.0

Needs SolidCraft 0.53.0 or newer (tested on 0.53.0).

- **Edit Gear** (`edit-gear`): select a gear of any type (its body, a face, an edge or one of its features) and open its
  dialog filled with its values. Apply changes the gear in place, so later features stay on it.
- New fields of all eight gear entries, also for scripts: `gear` (the number of the gear to edit, 0 for a new one) and `keep_placement`.
  The result has the gear's number as `gear`, and `edited: true` after an edit.
- The plugin now keeps each gear's values in the design (`storage@0.1`). Gears made with 0.1.1 or older have none and
  cannot be edited. New gears are made with exactly the same steps as before.
- The entries have display names (Spur Gear, Worm Wheel, Center Distance, ...).
- New icons for the helical and herringbone gears: a gear with slanted strokes or chevrons instead of a striped
  rectangle, which looked like a plain rectangle at menu size.
- Not possible by editing: changes that need other features (adding or removing a keyway, an internal gear's tooth
  style, a rack between straight and helical, the number of worm starts), and editing copied gears or gears in
  components.
- Edit Gear was tried in the desktop app for every type; the detailed checks ran without its window (doc/11).

## 0.1.1

Needs SolidCraft 0.50.0 or newer (tested on 0.50.0). No change to the plugin's behaviour.

- New screenshots of the spur dialog with its preview and of a gear placed on a boss, for the README and the Workshop
  listing.

## 0.1.0 (first release)

Needs SolidCraft 0.50.0 or newer (tested on 0.50.0).

- Eight gear entries, each building ordinary SolidCraft features grouped in the timeline:
  `spur`, `helical`, `herringbone`, `internal` (straight, helical or herringbone teeth), `rack` (straight or helical),
  `bevel` (straight), `worm` and `worm-wheel`.
- Involute tooth profiles with the rack cutter's root trochoid (undercut reproduced and reported), profile shift,
  pressure angle, backlash, addendum, dedendum and root fillet; bore and JIS B 1301 keyway where it applies.
- Placement by picking a position and an axis in the viewport (sketch points and lines, circular and straight edges,
  cylindrical and flat faces), a default axis and a flip; from scripts and agents also references to origin axes, planes,
  construction points and vertices, a bare world coordinate and a direction vector.
- "Recommended values" for machining and for 3D printing, which set the clearances from the module (starting values).
- `center-distance`, a calculator for external, internal, rack and worm pairs, with the working centre distance and
  pressure angle for shifted gears; results shown live in the dialog.
- Usable from SolidCraft's MCP server and from `solidcraft-cli` scripts (`plugin.run`).
- No permissions requested: no files, no network, no settings.
