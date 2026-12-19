# 11. Re-editing a gear and picking the origin: recheck on SolidCraft 0.53.0, and a plan

Date: 2026-12-01 / SolidCraft 0.53.0 (tag `v0.53.0`, `3e72c48c`). Sources: the public repository at `v0.50.0` and
`v0.53.0` (documents and source), headless runs and, later the same day, the desktop app (section 7). Sections 2 to 4
were written before the app check, and up to section 7 "the plugin" is the released 0.1.1. The experiments are in
`experiments/edit-probe/`. Section 8 describes the implementation of phase 1 for the spur gear (2026-12-01, unreleased). Section 10
extends it to all gear types.

## 1. Result

| Wish | On 0.53.0 | Can it be built? |
|---|---|---|
| Open the gear's dialog from its timeline row (double-click, context menu) | Not supported. There is no parametric plugin feature: RFC 0002 still says "Later". The app's timeline source files never mention plugins | **No** |
| Change an existing gear in a dialog filled with its values | `forms@0.1` opens a filled form, `storage@0.1` keeps the values in the design. **Both were already in 0.50**; the first survey missed them | **Yes, by selecting the gear and choosing Edit gear.** Confirmed in the app with a cylinder (section 7) |
| Keep the gear's feature ids, so later features survive | Works headless (section 3) | **Yes**, while the gear keeps the same list of features |
| Pick the origin, an origin axis or construction geometry in a selection field | Not supported. `accept` still has the same six categories, and a filled form refuses other references in these fields | **No** |
| Use an origin, axis, plane or construction point selected **before** the entry runs | An `edit` entry reads the selection with `selection.get` (section 4) | **Yes, as a separate entry, one pick at a time.** Confirmed in the app (section 7) |

Version 0.1.1 also works unchanged on 0.53.0: `plugin check` has no problems and all 45 `plugin test` cases pass.

## 2. What the host offers

- `forms.open(entry, params)` (capability `forms@0.1`) asks the app to open one of the plugin's own entries filled with
  `params`, after the calling run succeeds. Preview starts off. Apply runs the entry once, as one undo step, and is
  refused if the design changed since the form opened (documentation). From a script it fails with
  `interactive_required` (seen).
- A filled form checks stored picks again. A face or edge that no longer matches turns Apply off until it is picked
  again, so **old picks should not be put back in the form**. Store the resolved position and axis instead.
- `storage.get` / `storage.patch` (`storage@0.1` and `runtime.data_format`) keep one JSON document per plugin in the
  design. Seen: it survives save and open, and `edit.undo` restores it.
- `selection.get` is refused in a `read` entry (`permission denied: edit command selection.get from read entry`). Dialog
  hooks run as read entries, so by inference a hook cannot use it (not tried).
- From the app source: an entry without inputs still opens a dialog with a Run button, so Edit gear as a ribbon entry
  takes a click on Run before the form. A docked panel's button (`ui@0.1`) runs its entry directly. The panel path also
  reaches the code that opens requested forms. It starts without a form guard (`source_guard: None`), though, and that
  code opens no form without one. Whether the guard is filled in between was not traced.

## 3. Changing a gear in place

`timeline.inspect` gives only a sketch's plane, not its curves. Three ways were tried:

| Way | Result |
|---|---|
| `timeline.edit` on the sketch | Refused: `edit sketch geometry with the sketch commands` |
| Delete the gear and make it again | The delete step alone breaks a later hole (the reference `F2:top` no longer exists). Adding the gear again with the same ids was not tried |
| **Insert a new sketch before the old one, point the gear's features at it, delete the old sketch** | **Works.** The solid features keep their ids. The sketches get new ids |

Steps: `timeline.rollback` to before the old sketch, then `timeline.add`; repeat for each sketch; roll to the end;
`timeline.edit` each solid feature; check `timeline.dependents` on each old sketch; `timeline.delete` the old sketches.

`experiments/edit-probe/inplace_update.py` compares the volume with a gear newly made with the new values:

- **All 8 gear types match** in the 10 cases that keep the same features, including a moved gear and a changed hand.
- With a hole made after a spur gear (z20 to z30), the hole survives: 38415.2 mm3, as expected.
- Four changes alter the list of features, so this method does not cover them as it is: adding a keyway, changing an
  internal gear or a rack from straight to helical, and changing the number of worm starts.

These steps were run as a script, not from inside a plugin. The probe plugin only did a `timeline.edit` of a cylinder's
height, together with `storage.patch`.

Traps:

- **`timeline.delete` on a sketch also deletes the features that use it, without an error.** A sweep names its sketches
  in `sketch` and `path_sketch`. A version of the script missed `path_sketch`, and whole gears were deleted. Stop unless
  `timeline.dependents` is empty for every old sketch.
- Leave `body_names`, `requested_body_names` and `param_names` out of the edit, and use the existing body's name as a
  target. Using the new gear's name gave `unknown body` for the herringbone and bevel gears.
- Only volumes and one hole were checked. A later feature on a tooth edge or face (a fillet, for example) may lose its
  reference; `timeline.edit` is documented to list such features in `failing`. Not tried: other features in between,
  several gears, a rolled-back timeline, components and copied gears. Whether the new sketches end up in the gear's
  timeline folder was not checked either.

## 4. Finding the gear, and reading an origin selection

Seen headless with `experiments/edit-probe` (`select.set`, then an edit entry that calls `selection.get`):

| Selected | What the plugin gets |
|---|---|
| A feature | `type: feature`, `id` |
| A body | `feature: {id, name}`. After a hole was added it still named the feature that made the body |
| Origin axis Z | `type: axis`, `origin`, `direction` |
| Origin plane XZ | `type: plane`, `point`, `normal` |
| Origin O | `type: construction_point`, `name: "O"` (no position: use 0, 0, 0) |
| O and the X axis together | Both, in order |

So a feature or body leads to the stored values. The probe did this for a cylinder, up to the form request. A click on
O or an axis in the app's browser gives the same data for one pick, but not for two (section 7).

## 5. Plan (proposed 0.2.0)

**Phase 0: confirm in the app. Done on 2026-12-01 (section 7).** The filled form and Apply work, single picks of the
origin, axes, planes and construction geometry are read, and the selection survives the entry's dialog. Go on with
phase 1. Phase 2 is possible, with the two changes noted there. A panel button was not tried.

**Phase 1: Edit gear.**

1. After making a gear, store its entry, its parameters, the resolved position and axis, its feature ids by role, its
   folder and a data version, keyed by the id of the main solid feature.
2. Add **Edit gear**: find the stored record from the selected feature (or one of the gear's sketches) or body, and open
   the gear's form with its values. Explain when nothing, several gears or an unknown gear is selected.
3. Pass the gear's id and placement as extra values that the form keeps; the schema must allow them. Leave the picks
   empty, meaning "keep the placement"; a new pick replaces it. Moving back to the origin needs its own choice.
4. Split making a gear into "work out the features" and "add or update them", so both use the same geometry. Update as
   in section 3, with the `dependents` check, and fail the run (which discards everything) if `failing` is not empty.
   Update the folder, names and record too.
5. If the list of features changes, refuse at first and say why. Replacing the gear when nothing depends on it, or
   adding only the extra features (keyway, worm starts), can come later.
6. Scripts need the same update without a form: an optional gear id in the parameters.

Limits: gears made with 0.1.x have no stored values and cannot be edited; a copied gear has no record of its own; edits
made by hand to a gear's sketch are lost on update. Check that a record still matches its features before using it.

**Phase 2: gear at the selection.** Select **one** thing (O, a point, an axis or a plane), then choose the entry. It
reads it and opens a gear form with the placement as values, not as picks. Two changes after phase 0: a point takes its
direction from Default axis, since a point and an axis could not be selected together; and an axis gives only the
line, so the position along it needs a rule (for example, the point nearest the world origin) and an offset. The
entry needs a choice of gear type. Without a selection the origin is already the default, and Default axis already
offers X, Y and Z, so the gain is mainly construction points, axes and planes.

**Phase 3: tests and release.** Native tests for the update commands. On the real host: each gear type, a later feature,
refusal when something still depends on an old sketch, undo, and save and open. Find out whether `plugin test` can start
from a saved gear; if not, use a script like `inplace_update.py`. Forms cannot be opened headless, so check the dialogs
in the app. Update the documents and follow the checklist in [10](10-publishing.md). Review `min_host_version`: forms
and storage exist in 0.50, but everything here was only run on 0.53.

Suggested order (phase 0 is done): phase 1 for the spur gear alone, the other types, then phase 2.

## 6. Other limitations, rechecked

| Earlier note | Now |
|---|---|
| `plugin.json` at most 16 KiB | **Wrong.** The limit is 64 KiB (the constant is the same in 0.50 and 0.53). On 0.53.0, 60,000 bytes passed and 70,000 did not. Only the hint text says 16 KiB. The manifest is 15,324 bytes, so there is room |
| An entry has no display title | **Wrong** (seen in the app on 0.53.0, section 7). In the app source of both 0.50 and 0.53, the name of an entry's `menu` slot is its title in the menu, on the ribbon button and on the dialog. By the documentation, a name other than File or Help adds no menu item elsewhere. |
| The 30-second limit includes SolidCraft's own commands | **Changed.** The 0.53 documents count only the plugin's own computing time. A whole CLI run making a 200-tooth spur gear took 10.7 s (about 22 s was noted on 0.50; not a controlled comparison) |
| The design format in our sketches is `solidcraft/69` | 0.53.0 saves `solidcraft/76`. The plugin still works (45 of 45 tests) |
| Plugins menu | 0.53 nests a plugin's entries under its ribbon groups (documentation) |
| Sweep, loft and coil sketches stay visible | Not rechecked |

## 7. Phase 0: what the desktop app showed

2026-12-01, SolidCraft 0.53.0 (in Japanese), `edit-probe` 0.1.0 installed for the check and removed afterwards. The
cylinder was made in a new design, which was discarded. The construction geometry was in the test design `scene2` from
the earlier investigation, which was not saved.

| Step | Result |
|---|---|
| Make Cylinder, height 17; click its icon in the timeline; Edit Cylinder | A dialog without fields opens, with Run; the cylinder stays selected |
| Run | **The Make Cylinder form opens with height 17 and Operation 1.** Its button says Apply, and Preview is off |
| Height 30, Apply | The cylinder grows. The timeline still shows one feature |
| Undo once | The height goes back. Edit Cylinder, this time from **the body selected in the browser**, shows 17 again, so the stored value went back too |
| Origin O clicked in the browser, then Cylinder Here | The form opens at 0, 0, 0. The row is not highlighted, but O is selected: with nothing selected the same entry fails |
| Origin axis Z, origin plane XZ (browser) | Read, with the same fields as in section 4 (shown in the Preview error) |
| Construction point Corner (browser) | **The form opens with its position, 60, 0, 10** |
| Construction axis HoleAxis (browser) | Read: direction 0, 0, 1 and **origin 15, 20, -151.3** |
| Z then Ctrl+O in the browser | No error, so O came first; the highlight on Z went away. O seems to replace Z |
| O then Ctrl+Z in the browser | Only Z (`count: 1`) |
| HoleAxis, then Shift+Corner in the browser, or Ctrl+click on Corner in the viewport | Only Corner is highlighted. The full selection was not shown |

What follows:

- **Selecting a point and an axis together did not work in any way that was tried**, although `select.set` can do it.
  Phase 2 must not depend on it.
- **An axis's `origin` is not a place to put a gear.** For HoleAxis it is a point on the line, about 150 mm below the
  world origin. In the current `placement.rs`, an axis reference in `axis` gives only the direction, which is fine. Only
  a script that passes an axis reference as `position` puts the gear at that point; decide in phase 2 whether to apply the
  new rule there or refuse it. (Read in the code, not run.)
- Preview runs the entry as soon as the dialog opens, so an error shows before Run. When a face was clicked by accident
  while the dialog was open, **the error changed to show the new selection**. The documentation mentions only
  parameters and the design. Run after such a change was not tried.
- A plugin dialog belongs to the design it was opened on. In another tab it shows a warning and Run is off.
- **Entry titles work**: a `menu` slot named "Edit Cylinder" gave that name to the ribbon button and the dialog. The
  Plugins menu was not opened.

Not checked: Look at Selection (`look`), a click on a timeline folder, a real gear, Preview in the filled form, Apply
after the design changed, redo, and saving and reopening in the app. The window's close button did not close the app
when clicked through screen control; the reason is not known.

## 8. Implementation of phase 1

**This section records the spur phase. [Section 10](#10-all-gear-types) replaces it where they differ:** all types can be
edited, the record has another format, one plan replaces the code for the extrude and keyway, the solid features are
renamed before the sketches are added, the old sketches are moved to the end before they are deleted, and "nothing uses
the old sketch" is usually reported by SolidCraft.

2026-12-01, SolidCraft 0.53.0, spur gear only. Everything in this section was run without the app's window; section 9
has the check in the app. The code is in
`first-gear-maker-src/src/edit.rs`. `gears.rs` works out a new gear and an edited one with the same code.

### How it works

- **Record.** After a spur gear is made, `storage.patch` writes `gears.<extrude id>`: a record version, the entry, the
  parameters as received (with the preset's name, not its values), the full-precision placement (the final axis and the
  position, and where they came from), the feature ids by role, the folder id and the names given. The picks and the two
  editing fields are left out. An update writes only the differences as a merge patch, with `null` for keys that are
  gone. So a kept placement is never written again and can't drift.
- **Update** (`gear` above 0). First it checks the parameters, the record and the design. Then:
  1. `timeline.rollback {feature: old sketch}` and `timeline.add`, for the last sketch first. Right after the old sketch
     means in its folder.
  2. Still rolled back, `timeline.redefine` for the extrude and the keyway cut.
  3. `timeline.rollback` to the end. This is the only rebuild of the changed gear.
  4. `timeline.dependents` must report nothing for each old sketch. Then `timeline.delete` must delete only them.
  5. Compare the design with how it was: the same features in the same order, no new error, no new warning on other
     features, and the same single body from the extrude. Then rename, and write the record.
- **Edit Gear** accepts features (with sketches and keyway), bodies, faces, edges and sketch profiles. A face or an edge
  names its body, and `document.inspect` gives the feature that made the body. It checks the record and the design
  before it asks for the form.
- **Hook.** While `gear` is above 0 and Keep placement is on, `axis_default` and `flip_axis` are hidden. A script can
  still send them: `check_edit.py` does.

### What SolidCraft does, and what had to change

| Found | Consequence |
|---|---|
| **One failed host call fails the whole run, also if the plugin ignores the error** (seen; in the source, the first failure is kept and returned at the end) | The plugin must not make a call that may fail. No other suitable command lists the folders (checked in the schemas of all 1,012 commands; `timeline.export_script` returns the whole history), so it can't find out whether the gear's folder still exists. **So the folder is neither renamed nor used as a target** |
| **After every command, a new error on any feature fails the run** (seen; also in the source) | If only the extrude has changed, a later feature can fail although the finished gear would be fine. With a fillet on the keyway's corners and a bore from 20 to 8 to 24 mm, rolling to the end *before* redefining failed (`Fillet1: the reference ... no longer exists`). Redefining both while rolled back works. The order in section 3 is therefore not used |
| SolidCraft stops at the error before the plugin can compare | Its message names the first broken feature, but begins with `command timeline.rollback failed`. The plugin can't replace it or list the others |
| **A hole that no longer removes material has only a warning** | A new warning on another feature also refuses the update. If it would do no harm, suppress that feature during the edit. If a feature already had a warning, another one isn't noticed |
| `timeline.add` puts a sketch into the design itself even while a component is active; the extrude goes into that component. **After the component moved, an update put the gear back where it was made** (20 mm off) | Gears in components are refused: the body must be one of the design itself. If a later feature used the body up, any component in the design is enough to refuse |
| `timeline.rename` refuses a name that another feature has, but `timeline.add` and `solid.extrude` accept it. In the source, it does not change references to a body of that name; on an identical gear with a keyway it did not | An extrude that needs a new name gets the first free one, such as `Spur Gear m2 z18 (2)` |
| With `plugin.run`, `preview: true` keeps the result. Only the app uses a copy of the design | Only a run with that flag could be checked, not a preview |
| `timeline.redefine` keeps the feature's name and (in the source) its component | As wanted |

### What was measured

| Run | Result |
|---|---|
| `cargo test` | 68 tests pass, 17 of them in `tests/edit.rs` |
| `solidcraft-cli plugin check first-gear-maker` | No problems; `plugin.json` has 16,720 bytes |
| `solidcraft-cli plugin test first-gear-maker --require-cases` | 52 passed, 0 failed, 0 skipped: the 45 old cases, unchanged, and 7 new ones. A design with a stored gear works as a starting point (`gear-with-hole.sc`) |
| `python tools/check_edit.py` | All 22 checks pass (under 3 minutes) |

In most of the checks that edit a gear, `check_edit.py` compares its volume and bounding box with those of a newly made
gear (relative 2e-6; the volume of a later hole is added). After save and reopen it compares only the volume. For the
names, the folders, the fillets and the joined bodies it checks the timeline and the bodies, not the size:

- Four edits in a row with a later hole, also to and from a preset; z20 to z30 with a 14 mm width, an 8 mm bore and the
  hole gives 38,415.2 mm3, as in section 3.
- One undo restores the geometry and the record exactly, and redo applies both again. After save and reopen the records
  are the same, and the gear can be edited.
- Keyways from bore 8 to 24 mm and back, and the fillet case above.
- Five placements (moved, tilted, flipped and nearly vertical), each edited four times and kept: the recorded placement
  stays exactly the same, and the gear is the same size and in the same place as a new one. The placement is changed
  three times, last back to the origin.
- The second of two identical gears: the first gear, its record and its keyway's target don't change. Then the first gear
  is changed to the same size.
- Names given by the user, features in between and a reordered keyway sketch. A folder that is renamed and inside
  another, removed, or made again by the user. A gear joined to another body, as the one that stays or the one used up.
- Refused, with the design (also its undo steps) and all records unchanged: a rolled-back timeline (the marker stays), a keyway added or removed, deleted, suppressed or changed features, a
  copied gear, a gear without a record, a gear in a component, a later hole without material, a later fillet on a tooth
  edge that is gone, and another feature that uses the sketch.
- Edit Gear: each kind of pick, and picks of several kinds on one gear, get as far as the form request, which ends with
  `interactive_required`. The errors for no selection, two gears, another body and a suppressed feature were seen.

The time for a 200-tooth gear with a keyway (one run): 16.8 s to make and 20.6 s to change (another bore and width). The
changed gear is the same size as a new one, and neither run reached a limit.

### The manifest

- `gear` and `keep_placement` are the spur dialog's last two fields. `gear` stays visible: the app was only seen to pass on
  a visible field's value (Operation, section 7), and if the id were lost, Apply would make a second gear.
- Each entry has a `menu` slot with its display name. In the 0.53.0 source this name is the title in the menu, on the
  ribbon button and on the dialog, and the tool name for agents does not use it. Edit Gear comes before Center Distance.
  SolidCraft translates a name that matches one of its own: in Japanese, only `Rack` ([02](02-manifest-and-dialog.md)).
- New capabilities: `forms@0.1` and `storage@0.1`, with `data_format` 1.
- The new commands add four groups to the Workshop listing's permissions: `component`, `document`, `selection` and
  `storage`. `solidcraft-workshop.json` was generated again for that. **Whether the Workshop knows these groups has not
  been checked.** The file still says version 0.1.1, but now with SolidCraft 0.53.0, so it describes no release until the
  version is raised (it was raised to 0.2.0 on 2026-12-02).
- **`min_host_version` is now 0.53.0.** The documents and source of 0.50 have forms, storage, `timeline.redefine` and the
  error check after each command. But there was no 0.50 to run it on, and the update depends on details (redefining while
  rolled back, folder membership, the warning text) that were only seen on 0.53.0.
- The component grew from 275,419 to about 394,000 bytes.

### Known limits

- The folder keeps its first name. A new sketch lands outside its folder if the old one was the last feature in it. With
  a sketch alone in its folder, the empty folder stayed (seen).
- Hand edits to the gear's sketches, or to the extrude's distance, are lost without a warning. Only another sketch, body
  or operation counts as a change. A feature that moves the gear later (such as Move) stays, and it also moves an edited gear.
- The record of a deleted gear stays in the design. It should do no harm: SolidCraft's id counter is saved
  with the design, so a deleted id should not be used again (not tested).
- An edit clears the selection (`timeline.rollback` does that, by its documentation). It leaves the view alone, while a
  new gear still fits it.

### Still to check

- In the desktop app: what section 9 lists as not checked.
- A design whose data is from a newer version of the plugin: only in the native tests, since nothing can write one.
- Linked designs, configurations, and gears placed more than once: not tried.

## 9. Edit Gear in the desktop app

2026-12-01, SolidCraft 0.53.0 (in Japanese). The development build (version 0.1.1 with Edit Gear) temporarily replaced
the installed plugin. Afterwards the installed plugin, a local build of 0.1.0, was put back; its files and approval are
the same as before. The designs were saved only in a temporary folder.

| Step | Result |
|---|---|
| Gears dropdown | All ten display names and the Edit Gear icon. Only "Rack" is translated |
| Spur Gear dialog | The Editing section comes last, with 0 and Keep placement on. Preview works. Run makes a z20 gear |
| Click the gear's **folder** in the timeline, then Edit Gear | The click only folds or unfolds it and selects nothing. Before Run, the dialog says to select a gear first |
| With that dialog open, click a **face** of the gear | The message goes away, and Run opens the form. So the gear can be picked after Edit Gear is opened |
| The form | Filled with the gear's values, number 2, Keep placement on, Preview off. Position and Axis are empty (the picked face is not in them). Default axis and Flip axis are hidden |
| Preview on; 30 teeth, width 14, bore 8 | Shows the changed gear. The design's browser still says z20 |
| Apply | One gear, now z30. Body and sketch are renamed, the folder still says z20, and the view stays as it is |
| Undo, Redo | One step each: z20, then z30 |
| Save As, close, open; select the **extrude** in the timeline; Edit Gear | The form has 30, 14 and 8. In the file, the extrude still has id 2 and the profile has its new id |
| Keep placement off | Default axis and Flip axis appear at once. With X axis, Preview shows the old and the new position, and Apply turns the same gear. Saved: 38,514.2 mm3, axis 1, 0, 0 |
| A copy of `gear-with-hole.sc`, its **body** selected in the browser; module 1, 12 teeth | Preview says the change would break `Hole1`. Apply is refused with the same message in the dialog and as a notification. The design is not marked as changed, and the dialog keeps its values |
| In the same dialog: module 2 | The Preview message goes away and the shape appears. The message from the refused Apply stays until the next Apply |
| Then 30 teeth, width 14, bore 8, Apply | The hole stays. Saved: 38,415.2 mm3, no errors or warnings, `Hole1` still has id 4 |

Not checked in the app: a keyway, a preset while editing, picking a new position, a moved gear that keeps its placement,
an edge pick or several picks, undo followed by Edit Gear, Apply after the design changed, an error (not a warning) in a
later feature, and components. The window's close button again did not respond to screen control, so SolidCraft was left
open and must be restarted before it uses the restored plugin.

Possible improvements: say in the README and in the message that a click on the folder is not enough, and that the gear
can be picked while Edit Gear is open.

## 10. All gear types

2026-12-01, SolidCraft 0.53.0. **Everything in this section was run without the app's window.** The forms of the seven
other types were tried in the desktop app afterwards (section 11).

### Design

- **One plan per gear** (`src/plan.rs`). `gears.rs` works out an ordered list of steps without any host call. A step has
  a role ("upper sweep"), a command and its parameters, where `made("upper profile sketch")` and `BODY` stand for an
  earlier step's id and for the body. `plan::make` runs the steps for a new gear; `edit.rs` applies the same steps to the
  recorded features. The geometry and the parameters exist only once, and nothing in the update is specific to a type.
- **Record:** `version`, `entry`, `params`, `placement`, `label`, `body`, `folder` (`id`, `name`) and the ordered
  `features` (`role`, `command`, `id`, `name`). `label`, `body` and the names are those the plugin gave. The key is the id
  of the feature that makes the body. Nothing with the earlier format was released, so it is not converted.
- **Checks before the edit:** the plan must have the recorded roles and commands. If not, and the record's own values do
  give them, the error is on the field that decides the list. Then come the checks of the design (below).
- **Update:** add the new sketches, the last one first. Before the first sketch (the last to be added), rename the solid
  features, since a worm's first sketch and its extrude have the same name. Redefine all solid features in timeline order,
  still rolled back. Move the old sketches to the end (`timeline.move_many`), then roll to the end. Then ask for the
  dependents of each old sketch, delete exactly these, compare the design, rename the body and patch the record. Compared
  with section 8, no other feature of the gear may make a body either, such as a half that wasn't joined.

### New gears are made as before

`python tools/compare_calls.py` runs the released code (`5201a13`, the same Rust code as 0.1.1) and the present code
natively on the same fake host. It tries every field of every gear entry, also with bad values, and combinations with
bores, keyways, styles, starts, hands, presets and placements. **1,716 cases (1,056 gears and 660 refusals) with 12,264
calls and messages: 0 differ.** Only `storage.get`, `storage.patch` and the result's `gear` are left out. With a changed
progress value and a reversed worm hand (a deliberate error in a copy), 178 cases differed.

### What SolidCraft does

| Found | Consequence |
|---|---|
| A body's `feature` is the feature that created it: the extrude (spur, worm core, straight internal gear or rack), the sweep (the **lower** one of a herringbone gear), or the loft (bevel). Seen for every form, also after the gear's joins, cuts and intersections and after a later hole | It is the record's key, so a picked body leads to it directly |
| `timeline.redefine` works, while rolled back, for `solid.sweep`, `solid.loft`, `solid.revolve` and `solid.coil` too, with the parameters used to make them: targets, paths, twists, sections, an axis by name or as a line, and a sketch axis. Seen in the world's frame and in tilted ones, and when changing between them | Every type can be edited. No command had to be left out, and nothing is deleted and made again |
| A target made only after the marker is no problem: SolidCraft tries each redefined feature on a copy that is built up to it | The solid features are redefined in timeline order |
| **`timeline.dependents` rebuilds everything after the sketch, once per sketch, and so does the delete.** For a small herringbone gear with a keyway, that was 17 of 25 s (an edit took 29 s with profiling on) | The old sketches are moved to the end first, so asking and deleting cost almost nothing (15 s in all). Both guards stay |
| `timeline.reorder_many` can't do that: a folder must stay one unbroken run. `timeline.move_many` takes the sketches out of the folder as well | `move_many` is used |
| `move_many` refuses to move a sketch behind a **working** feature that uses it, with `moving the selected features there breaks Second use (unknown sketch 1 ...)`. If that feature is suppressed, it moves the sketch | For a working feature, SolidCraft's message replaces ours. `timeline.dependents` finds a suppressed one, and our message names it (both seen) |
| In the source, every reference from a feature to a sketch is under `sketch` or `path_sketch`, also in a loft's sections, in path entries and rails, and in an axis (`axis`, or a coil's `axis_ref`) | The check collects all of them |

### What is checked and what is not

Edit Gear and the update both check, before any edit: each feature exists, is not suppressed and (if solid) has its type;
**every place in its definition that names a sketch** has the sketch it was made with, and there are no others; its path
curves, operation and targets; that the main feature makes one body; that the gear is not in a component; and that the
timeline is at its end.

A size edit changes values like `extent.distance`, `twist`, `angle`, `pitch`, `turns` and `profiles`, so these are **not**
compared. Not detected, and set again by the edit if the command takes it:

- sizes and settings: distances, extents (also "to object"), directions, twists, orientation, scale, angles, pitch, turns,
  hand, taper, thin walls, start angle;
- another axis that names no sketch, such as a world or construction axis, or an edge;
- rails and an apex that use only the gear's sketches where it has links already, and chosen regions (`profiles`);
- changes inside a sketch, to its plane or its curves.

In the source, `timeline.redefine` also **keeps** some settings, for example a feature's `participants`. They are not
compared, and the edit does not reset them (not tried). The comparison after the update still applies.

### What is refused because the list of features would change

| Entry | Field of the error | Refused |
|---|---|---|
| spur, helical, herringbone, bevel, worm-wheel | `keyway` | Adding a keyway; removing it, also with `bore` 0 |
| internal | `tooth_style` | Any other style (straight, helical, herringbone) |
| rack | `helix_angle` | From straight to helical or back. The limit is 1e-9 radians (about 5.7e-8 deg): 1e-8 deg is still straight, 1e-6 deg is helical |
| worm | `starts` | Any other number |

Reading the code found no others. A native test gives **every field of every entry in `plugin.json`** many values across
its range, for each form of each gear. The edit must keep the list exactly when a new gear would have the same one, or be
refused. Only the fields above and, for the keyway, `bore` ever changed the list. Bores are part of a profile, and the
starts of a worm **wheel** only change its helix angle. Another gear's entry is refused, naming the right one.

### The results for each form

Measured with `tools/check_edit.py` on small gears. Each value in "Fields" was changed alone. Every time, the edited gear
was compared with a **new gear in the same place**: volume, bounding box, result, feature definitions (with planes, axes
and twists), and `inspect.compare` at 0.001 mm, which must find no differing region. Then the gear went back to its first
values. A separate check shows that `inspect.compare` sees the other hand (helical gear, rack and worm) and a gear turned
by half a pitch, though the volumes are equal.

| Form | Fields changed (all worked) |
|---|---|
| spur, spur with keyway | module, teeth, width, bore, preset, pressure angle, profile shift, backlash, addendum, dedendum, root fillet. With a keyway, bores that keep (7 mm) and change (11 mm, module 2.5) its size; without, also bore 0 with the keyway ticked |
| helical, herringbone (each also with keyway) | as spur, plus helix angle and hand |
| internal: straight, helical, herringbone | module, teeth, width, rim, preset, pressure angle, profile shift, backlash, addendum, dedendum; the twisted ones also helix angle and hand |
| rack: straight, helical | module, teeth, width, base height, preset, pressure angle, backlash, addendum, dedendum, root fillet, hand; helix angle 1e-8 (straight) and 25 with both hands (helical) |
| bevel, bevel with keyway | module, teeth, mating teeth, shaft angle, width, back thickness, bore, preset, pressure angle, backlash, addendum, dedendum |
| worm: 1, 2 and 3 starts | module, diameter factor, length, hand, bore, preset, pressure angle, backlash (with 3 starts, only length, hand and bore) |
| worm wheel, also with keyway | module, teeth, width, bore, starts, diameter factor, hand, preset, pressure angle, backlash |

Each of these 18 forms also passed the following:

- The list changes in the table above are refused. With a later hole in the gear, the design and the records stay the same.
- A later hole stays on the gear: same volume and box as a new gear with that hole, one body, all new sketches in the
  gear's folder. Undo and redo are one step each and restore the geometry **and** the record. After save and reopen, the
  gear can be edited back to its first values.
- From the body (before and after the hole) and from each feature, Edit Gear gets as far as the form request of the right
  entry.
- If the later hole would be left without material, the edit is refused, and nothing changes.
- A tilted, flipped gear is edited three times: the recorded placement stays exactly the same. Then its placement is
  changed three times (moved onto the X axis, flipped onto Y, back to the origin), and each time it matches a new gear.

More checks:

- **One form of each type:** the second of two identical gears is edited, and the first one, its record and its
  definitions don't change. Suppressing or deleting any feature, and a rolled-back timeline, are refused. So is every
  other sketch link or operation that SolidCraft accepted through `timeline.edit`. It didn't accept such a change for
  every feature (none for the helical rack). Natively, every link of every form is changed.
- **Sizes changed by hand** (an extrude's distance, a sweep's twist, a revolve's angle, a coil's turns) are set again.
- **A design with all eight types:** each one is edited, and the other seven and their records don't change. At the end,
  each one matches a new gear.
- **One valid body:** for 11 forms (every type; all bevel and herringbone forms, and the worms with 1 and 3 starts), the
  edited, tilted gear is built again with the kernel's full check after every step (`diagnostics.validation`,
  `each_step`, then `timeline.compute_all`), after three edits. There is always exactly one body, owned by the main
  feature, closed, with one shell, and there are no errors or warnings. Nothing stronger was found in the command list.

### Limits: calls and time

The host counts commands, progress reports and logs as calls. An edit that also changes the module makes **20** (spur,
straight rack or internal gear) to **76** calls (a worm with 8 starts). A herringbone gear with a keyway needs 40
(counted natively, without logged warnings). The limit is 256 for `spur` and `rack`, and far higher for jobs. Only the
plugin's own time counts towards the 30 s. No run reached a limit. These are whole calls of `plugin.run`, run once each
without the app:

| Gear | Changed | Make | Edit |
|---|---|---|---|
| spur, 200 teeth, keyway | bore 20 to 30, width | 15.3 s | 17.1 s |
| rack, 500 teeth | width | 7.2 s | 12.0 s |
| rack, 100 teeth, 15 deg | width | 1.3 s | 2.1 s |
| worm, **8 starts**, 120 mm long | length | 23.9 s | 67.8 s |
| worm wheel, keyway: 60 teeth / 200 teeth | width | 14.9 s / 121.8 s | 37.6 s / 360.8 s |
| helical, keyway: 60 teeth / 200 teeth | width | 14.1 s / 119.8 s | 38.2 s / 342.9 s |
| bevel, keyway: 40 teeth / 200 teeth | face width | 14.1 s / 65.5 s | 38.4 s / 181.9 s |
| internal, herringbone, 60 teeth | width | 20.9 s | 45.0 s |
| **herringbone with keyway**: 40 teeth / **200 teeth** | width | 22.7 s / 317.0 s | 59.4 s / **895.6 s** |

All of these left one body and no errors or warnings. An edit takes about 1.1 to 3 times as long as making the gear:
SolidCraft tries each redefined feature, with those before it, and then builds the gear once more. A large gear takes
minutes, up to 15 in this table. **Large straight internal gears can't be made
at all** (other values at their defaults): SolidCraft's check refuses the extrude (`Face Loop has bad orientation`). This
is not caused by the editing work: the released 0.1.1 package, run on 0.53.0, makes the ten sizes tried from 60 to 145
teeth, but not 150, 160, 180 or 200. The cause was not looked into.

### Forms of jobs, presets and hidden fields

The evidence is the 0.53.0 source (`crates/ui-egui/src/plugin_menu.rs`, `crates/engine/src/plugin/form.rs` and
`crates/engine/src/cmd/plugin.rs`). **No job's form was opened in the app.**

- A form can be requested for a job. `request_form` and `open_form_with_guard` only need an entry of the kind "command",
  and `job` is not looked at.
- Apply sends the same `plugin.run` with the `form_guard` for every entry, and the guard is checked without looking at
  `job`. In the form code, `job` only removes the Preview box and the preview run. By the documentation, a job's result is
  dropped if the design changed while it ran.
- A field hidden by **the hook** is still sent (`sends_field`), so the values a preset replaces stay in the record.
- A field hidden by **its condition** is neither sent nor checked. For a straight internal gear, that is the helix angle
  and the hand, which it doesn't use. The tooth style can't be changed, so no value that matters is lost.
- The placement titles differ (the rack's "Direction if none picked", for example), but the keys are the same, so one hook
  hides `axis_default` and `flip_axis` for all entries. These two have no condition or section heading.

### Tests, manifest and files

| Run (on the final build) | Result |
|---|---|
| `cargo test` | 79 tests pass, 28 of them in `tests/edit.rs` (about a minute) |
| `python tools/compare_calls.py` | 1,716 cases, 0 different |
| `solidcraft-cli plugin check first-gear-maker` | No problems; `plugin.json` has 17,327 bytes |
| `solidcraft-cli plugin test first-gear-maker --require-cases` | 66 passed, 0 failed, 0 skipped (4 min): the 45 original cases, unchanged, the spur gear's 7 and 14 for the other types |
| `python tools/check_edit.py` | All 142 checks pass (77 min): the 22 for the spur gear, 1 for the comparison itself and 119 for all types |

`python tools/make_fixtures.py` writes the eight saved designs (2.5 to 18 KB each) and the 14 cases of the seven new types:
one edit with a later hole and one refused list change for each. The expected values come from new gears. The spur
gear's cases are written by hand. The only new command is `timeline.move_many`, so the Workshop permissions are the same
as in section 8. The component is now 423,561 bytes (394,327 in section 8).

### Not verified

- In the app (section 11): Cancel of a job only for the worm wheel, and a change of the design while a job runs. The
  spur gear on the code of this section.
- The 18 forms don't cover everything. Worms with 4 to 8 starts were not compared with new gears. An edit with 8 starts
  was timed, left one body and gave no errors. Combined changes were not tried systematically, and all values other than
  the timings are for small gears.
- A later fillet on a tooth edge that is gone was only tried with the spur gear. For the other types, it was the hole
  without material.
- Data of a newer plugin version, linked designs, configurations, gears placed more than once, and SolidCraft 0.50 (see
  section 8). The four new permission groups in the Workshop.

## 11. The seven other types in the desktop app

2026-12-02, SolidCraft 0.53.0 (in Japanese), with the build of section 10 temporarily in place of the installed plugin,
as in section 9. Afterwards the installed plugin (the local build of 0.1.0) was put back: its 12 files and its approval
are the same as before. The design was made headless with one gear of each type, the helical gear with a later 3 mm
hole, and opened in the app. It was saved only in a temporary folder.

| Gear (selected by) | In the app | Result |
|---|---|---|
| Helical, keyway (body in the browser) | Form filled (16 teeth, width 8, keyway, gear 3). No Preview box (a job). Default axis and Flip axis hidden. 20 teeth, left hand, Apply | A progress bar while it runs, then z20, left hand. Hole and keyway stay |
| Herringbone (body) | Bore 10 and Keyway ticked, Apply | Refused: "a keyway can't be added to this gear by editing ...", shown in the form, which stays open. Nothing changed |
| | In the same form: keyway off, 18 teeth, Apply | z18 |
| Internal, helical (**a face** in the viewport) | Form shows Tooth style Helical with Helix angle and Hand (shown by their condition). Rim 6, helix angle 25, Apply | Rim and teeth change |
| Rack, helical (**its profile sketch** in the browser) | Preview box present (not a job), off. 8 teeth, left hand, Preview on | The preview shows the new rack |
| | Helix angle 0 with Preview on | The Preview shows the refusal ("a straight rack can't be made helical, or a helical one straight ...") |
| | Back to 15, Apply | z8, left hand |
| Bevel (body) | 20 teeth, 16 mating teeth, Recommended values: 3D printing | The hook hides the fields that the preset sets and shows its values. Apply: z20 |
| Worm, 2 starts (body) | Length 40, left hand, Apply | Longer, other hand |
| Worm wheel (body) | 100 teeth, Apply, then the × on the progress bar at 28% | "stopped: the person at the app stopped ... the design is unchanged". The form stays open with its values |
| | In the same form: 24 teeth, left hand, Apply | z24 |
| | Undo, Redo | One step each: z20, z24 |
| | Edit Gear again after Redo | The form has 24 and Left-hand, so the record followed the redo |

The saved design was then checked headless: no errors or warnings, 7 bodies, and **each gear has the volume and box
of a new gear made with its recorded values in the same place** (with the hole for the helical gear). The values were the
ones set in the app.

Seen as well: the Edit Gear dialog does not always open in the same place, and the job forms have no Preview, as the
source said (section 10). Some sketches of the sweeps and lofts stay visible, as before (section 6).

Not checked in the app: Apply after the design changed, a change of the design while a job runs, a refused list change
other than the keyway, the spur gear on this build, a gear that is moved (Keep placement off) for these types, and
components.
## 12. Hiding "Gear to edit" (recheck on SolidCraft 0.68.0)

2026-12-19, SolidCraft 0.68.0 (tag `v0.68.0`, `97d97b0c`). **Source only; nothing was run.** Files:
`crates/ui-egui/src/plugin_menu.rs` and `docs/plugins.md`, compared with `v0.53.0`.

**Result: the field can be hidden by the dialog hook, and its value is still sent.** This was already so in 0.53.0;
section 8 kept the field visible only because the app had not been seen to send a hidden value.

- `sends_field` sends a field that is visible, **or** one that only the hook hides (`{"visible": false}`) while its
  declarative condition shows it. `gear` has no condition, so it is always sent. The function is the same in 0.53.0
  and 0.68.0. The documentation says the same: a hook "hides presentation only".
- A field hidden by `x-solidcraft-visible-when` is **not** sent, so a declarative condition must not be used for `gear`.
- The values sent to the hook include hook-hidden fields, so `patch_dialog` still reads `gear`.
- The value that `forms::open` puts in the field is kept: the hook reply for `gear` would carry no `value` or `default`.
- Command dialogs don't remember earlier values (only importer dialogs do), so a hidden `gear` can't keep a number from
  an earlier edit: a new dialog starts at the default 0.
- Until the hook's first reply (debounced 120 ms), the field is drawn. If the hook fails or times out, the field shows
  again; its value is still sent.
- A section heading hides with its field, so "Editing" should move to `keep_placement`. The hook could hide
  `keep_placement` for a new gear (`gear` 0), and then the whole section is gone from new-gear dialogs.
- Not used: values given to `forms::open` that match no field (`prefill_extra`) are also sent on Apply, so `gear` could
  leave the schema. Scripts and MCP tools pass `gear` through the same schema, though, so it stays a property.

Not checked at first: the hidden field in the app (checked later, below), and what the dialog's reset does to it (in the source it goes back to the
defaults, so to 0, as a visible field does now).

**Implemented** (0.3.0): `patch_dialog` in `src/edit.rs` now replies `"gear": {"visible": false}` for
the eight gear entries, and `"keep_placement": {"visible": ...}`, true only when `gear` > 0. The "Editing" heading moved
from `gear` to `keep_placement` in `tools/make_manifest.py`, so a new-gear dialog has no Editing section. Neither field
has a declarative condition, and `tests/edit.rs` checks that. If `gear` is not a number (not reachable from the dialog,
whose field is an integer), the hook still says nothing about either field, so `gear` stays in sight and the run reports
the error. The scripting API is unchanged. Checked in the desktop app the same day (SolidCraft 0.68.0, in Japanese; this build temporarily in place of the
installed 0.2.0, which was put back afterwards), in a new design:

| Step | Result |
|---|---|
| Gears ▾ › Spur gear | No Editing section: neither Gear to edit nor Keep placement. Run made z20 |
| Select the body, Edit Gear, Run | The Spur gear form opens filled. Gear to edit shows for a moment, then the hook hides it; Editing shows Keep placement (on); Default axis and Flip axis are hidden |
| 24 teeth, Apply | Still one body, now `Spur Gear m2 z24`, and one sketch: the gear changed in place, so the hidden number was sent |

The Run button of the Edit Gear dialog did not react to mouse clicks sent through screen control, but did to a click
through the accessibility interface; the cause was not looked into. Not checked in the app: the other seven types,
the dialog's reset button, and Keep placement turned off.
