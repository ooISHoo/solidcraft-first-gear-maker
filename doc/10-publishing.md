# 10. Publishing on the SolidCraft Workshop

The plugin is meant to be listed on the SolidCraft Workshop (https://workshop.solidcraft.io/) from the public GitHub
repository `ooISHoo/solidcraft-first-gear-maker`, under the MIT licence. This note records what is known about the
Workshop (as of 2026-11-27), what the repository provides for it, and the release steps.

## Status

**Published on 2026-11-27**: https://workshop.solidcraft.io/plugin/ooishoo/first-gear-maker (version 0.1.0, tier
Unverified), from https://github.com/ooISHoo/solidcraft-first-gear-maker, tag `v0.1.0`, release asset
`first-gear-maker-0.1.0.zip` (SHA-256 `be0343be5e5f5f34d298166e4fafc645e869901f995cf22a317f62f8def57666`).

What the publication showed:

- Publishing is done by giving the Publish page the repository's URL; the Workshop then reads everything from the
  repository and its tagged release and runs its checks.
- All seven automatic checks passed. **`commands:body` is a known permission** (the listing shows "Run body commands"),
  so deriving the permissions from the prefixes of `runtime.commands` is right for every group this plugin uses.
- The listing took the summary, category ("Part generators"), tags, licence, "Needs SolidCraft 0.50.0 or newer" and the
  six files from `solidcraft-workshop.json`. The first image, `doc/workshop/card.png`, is the card in the plugin list and
  the first gallery picture; the 1680 x 640 `gears.png` was accepted. The Files tab shows each file with its SHA-256.
- The About tab renders `README.md` with its headings, tables, code blocks and images (the images are those listed in
  `files`, served by the Workshop). **Relative links to other files are not links there**: `[doc/06](doc/06-...md)` is
  shown as the text "doc/06 (doc/06-point-and-axis-picking.md)". Absolute URLs (the Releases link) stay links. For the
  next version, link the notes with absolute GitHub URLs in the README if they should be reachable from the listing.
- The listing shows the author's Workshop profile (user name and display name), not the copyright line of `LICENSE`.
- Not tried: installing from the listing with "Open in SolidCraft" or its Download.

**0.1.1 released on GitHub on 2026-11-28**: tag `v0.1.1`, release asset `first-gear-maker-0.1.1.zip` (SHA-256
`0397115bb467ba7dce87bbda1a7407eb269143b29c7ee8778819b41b0e91cdc9`, the same on GitHub as printed by the build), release
notes only the 0.1.1 section of `CHANGELOG.md`. The release carries new `dialog-preview.jpg` and `placement-on-boss.jpg`
screenshots and no change to the plugin's behaviour. It was made because the listing reads the images from the tagged
release: changing them on `main` alone does not change the listing, and moving a published tag is not an option.

**0.1.1 on the Workshop on 2026-11-28** (version created 03:20:50 UTC). What the update showed:

- An update is published the same way as the first version: the new tag and GitHub release, then the Publish page again
  with the repository. The listing keeps its URL, views and downloads.
- **Processing takes a while.** For some minutes after publishing, the listing page still showed v0.1.0 and
  "Versions (1)". The public API `https://workshop.solidcraft.io/api/items/at/plugin/ooishoo/first-gear-maker` is a
  quicker way to check: its `latestVersion` and `versions` list (version, `gitRef`, checks, files with size and SHA-256).
- The Versions tab then lists 0.1.1 and 0.1.0; the older version stays listed. All seven checks passed again, now naming
  `v0.1.1`.
- The six files of 0.1.1 have the SHA-256 of the files at tag `v0.1.1` (the zip `0397115b…`, `dialog-preview.jpg`
  `e8bb5f0b…`, `placement-on-boss.jpg` `7b0a42ee…`, the other three unchanged), so the listing serves the new screenshots.
- The version's `changelog` field in the API is empty: the Workshop did not take the GitHub release notes. Where a
  version's changelog comes from is not known.

**0.2.0 released on GitHub on 2026-12-02**: tag `v0.2.0` (commit `a5c21d2`), release asset `first-gear-maker-0.2.0.zip`
(152,618 bytes, SHA-256 `8778f22495e95a47695d991b315b9f868d7e7dc622b2b44e97f07d690e3add84`, the same on GitHub as
printed by `build.ps1 -Test`, which passed with all 66 cases), release notes only the 0.2.0 section of `CHANGELOG.md`. It
adds Edit Gear and needs SolidCraft 0.53.0, and it carries new `dialog-preview.jpg` and `placement-on-boss.jpg`.
Published on the Workshop by the user on 2026-12-02; the public API then showed `latestVersion` 0.2.0 (gitRef
`v0.2.0`) with all 7 checks passed, including "Declared permissions are known" with the four new permission groups
(`component`, `document`, `selection`, `storage`), and the zip's hash above.

**0.3.0 released on GitHub on 2026-12-19**: tag `v0.3.0` (first at commit `4e1294b`; moved the same day to `9beb590`, which fixes only the listing's permission name, so the release asset is unchanged), release asset `first-gear-maker-0.3.0.zip`
(160,515 bytes, SHA-256 `0aa4dc57a25d78bc9827cc92ad98bdb36dfcfcceadd07dbacd962534094e6743`, the same on GitHub as
printed by `build.ps1 -Test`, which passed with all 68 cases), release notes only the 0.3.0 section of `CHANGELOG.md`. It
adds Start from (per-user settings) and still needs SolidCraft 0.53.0; tested on 0.68.0. **Not yet published on the
Workshop.** The listing at the tag asked for the new permission as `user-storage`, which the Workshop refused on "Refresh from
GitHub"; the right name is `settings` (see "Permissions for capabilities" below).

The user published 0.3.0 on the Workshop with "Refresh from GitHub" after the tag was moved; the public API then showed
`latestVersion` 0.3.0 (gitRef `v0.3.0`) with all 7 checks passed, `settings` among the known permissions.

**0.3.1 released on GitHub on 2026-12-21**: tag `v0.3.1` (commit `6973e42`), release asset `first-gear-maker-0.3.1.zip`
(169,860 bytes, SHA-256 `0d30dd84521a5baa202e507686326e11a271735a1410be9156ce3886221c8385`, the same on GitHub as printed
by `build.ps1 -Test`, which passed with all 70 cases), release notes only the 0.3.1 section of `CHANGELOG.md`. It adds the
gear picks of the Center Distance calculator ([09](09-center-distance.md)); no new permission, so the listing at the tag
has the same 12 permissions as 0.3.0. **Not yet published on the Workshop.**

## What is known about the Workshop

Seen on the Workshop's public pages (2026-11-27):

- It lists plugins **from a public GitHub repository**. A listing page shows "Source: owner/repo" and these automatic
  checks: "solidcraft-workshop.json is valid", "Licence is allowed and matches the repository", "Tagged release vX.Y.Z
  found", "File types match their content, within the size limits", "Release assets match the sha256 GitHub lists",
  "Declared permissions are known", "No network access requested". After upload a plugin is in the tier "Unverified"
  ("Listed after machine checks only").
- The listing shows the description file rendered as the "About" tab (with its images), then "What it can do" from the
  permissions, then Details (licence, category, "Needs SolidCraft X or newer", source, tags). The listing page offers
  "Open in SolidCraft" and a download.
- Category slugs seen: `generators` ("Part generators") and `other`; from /category/ URLs also `brackets`, `enclosures`,
  `tools` and `organizers`. The category list also has Mechanical, Tools & jigs, Productivity, Import & export, Parts
  libraries and others, whose slugs are not known.
- Images must really be PNG, JPEG or WebP. One published card image is 1280 x 640.
- The Terms and Content rules (version 2026-11-26): a plugin must carry an open source code licence such as MIT,
  Apache-2.0 or GPL-3.0; plugins never get network access; a plugin must do what its listing says; no other brands' logos;
  on each publish the author confirms "I made this, or I have the right to share it under the licence I picked".

The publish form's own sample (seen by the author after signing in, 2026-11-27) confirms the format:

```json
{
  "schema": 1,
  "id": "gears",
  "name": "Gears",
  "kind": "plugin",
  "version": "1.2.0",
  "licence": "MIT",
  "min_app_version": "0.40.0",
  "summary": "Spur and helical gear generator.",
  "category": "generators",
  "tags": ["gears", "mechanisms"],
  "permissions": ["commands:sketch"],
  "files": [
    { "asset": "gears-1.2.0.zip", "role": "package" },
    { "path": "docs/screenshot.png", "role": "image" }
  ]
}
```

- Every key of the sample is in this repository's `solidcraft-workshop.json`, with the same spelling (`licence`,
  `min_app_version`) and the same shapes (`asset` + `role: package`, `path` + `role: image`, the asset named
  `<id>-<version>.zip`).
- `commands:<group>` is the permission form, and `generators` is the category slug of a gear generator, as inferred.
- The sample has no `description` key. This repository's file has `"description": "README.md"`, as two of the three
  published listings do; the third omits it, so it is optional.

Not verified:

- **The publish form** (https://workshop.solidcraft.io/publish, after signing in with GitHub or Google) takes the
  repository's URL (see Status); what else it offers is not recorded here.
- **The format of `solidcraft-workshop.json`** has no public specification that could be found; it is inferred from three
  published examples (the Woodwork, Liquid Craft and Code Maker listings and their repositories). The file is at the repository root; `asset` names a
  file attached to the GitHub release of tag `v<version>`, `path` a file in the repository; `description` names the
  Markdown file shown as About (`README.md` or `WORKSHOP.md`; one example omits it).
- **The permission names.** The examples use `commands:<group>`, which appear to be the prefixes of the commands in the
  manifest's `runtime.commands` (for example `solid.extrude` gives `commands:solid`), plus names such as `files:write`
  and `clock` for the manifest's permissions. The publication confirmed the mapping for this plugin's seven groups (see
  Status); the names for manifest permissions such as files and clock were not exercised.
- Limits on the summary, the number of tags and image sizes are not known. The summary here is kept to 120 characters.

## What the repository provides

| File | Purpose |
|---|---|
| `LICENSE` | MIT, `Copyright (c) 2026 ooISHoo` |
| `solidcraft-workshop.json` | The listing, generated by `tools/make_workshop.py` (run by `build.ps1`) |
| `README.md` | The listing's About page and the repository's front page |
| `CHANGELOG.md`, `SECURITY.md` | Release notes; what the plugin can do and how to report a problem |
| `THIRD_PARTY_NOTICES.md` | The Rust crates in the component and the origin of `plugin.wit`, generated by `tools/make_notices.py` |
| `doc/workshop/card.png` | The listing card (1280 x 640), listed first among the images |
| `first-gear-maker/` | The package as released (committed: plugin.json, the component, the icons, the test cases) |
| `dist/first-gear-maker-<version>.zip` | The release asset, written by `tools/package.py` (not committed) |

`tools/make_workshop.py` takes the id, name, version and minimum SolidCraft version from `first-gear-maker/plugin.json`,
derives the permissions from the prefixes of `runtime.commands`, and names the asset as `tools/package.py` names the zip,
so none of them can drift. It checks that every listed `path` exists and is a PNG, JPEG or WebP by its first bytes
(`doc/workshop/card.png` may be missing until it is added; `--strict` makes that an error) and that the summary is at most
120 characters. The current listing:

```json
{"schema": 1, "id": "first-gear-maker", "name": "First Gear Maker", "kind": "plugin", "version": "0.1.0",
 "licence": "MIT", "min_app_version": "0.50.0",
 "summary": "Involute spur, helical, herringbone, internal, rack, bevel, worm and worm wheel gears, and a center distance calculator.",
 "description": "README.md", "category": "generators",
 "tags": ["gears", "involute", "helical", "bevel", "worm", "3d-printing"],
 "permissions": ["commands:body", "commands:inspect", "commands:model", "commands:sketch", "commands:solid",
                 "commands:timeline", "commands:view"],
 "files": [{"asset": "first-gear-maker-0.1.0.zip", "role": "package"},
           {"path": "doc/workshop/card.png", "role": "image"}, {"path": "doc/images/dialog-preview.jpg", "role": "image"},
           {"path": "doc/images/placement-on-boss.jpg", "role": "image"},
           {"path": "doc/images/center-distance-dialog.jpg", "role": "image"}, {"path": "doc/images/gears.png", "role": "image"}]}
```

**Permissions for capabilities (0.3.0).** The next version asks for `user-storage@0.1` (the values
used last in the gear dialogs, [12](12-remembering-dialog-values.md)). The first listing named it
`user-storage`, and "Refresh from GitHub" refused it (2026-12-19). **The Workshop's name for it is `settings`**
("Read and change application settings"): the published plugin `pozek/ball-chain-lab` has `user-storage@0.1` in its
manifest and `settings` in its listing. The other non-command permission ids seen on the 300 listed plugins are
`clock`, `files:read`, `files:write` and `input_folder`. `tools/make_workshop.py` now maps `user-storage@0.1` to
`settings` (its `CAPABILITY_PERMISSIONS`).

The zip holds `first-gear-maker/` with `plugin.json`, the component, the icons, `LICENSE` and `THIRD_PARTY_NOTICES.md`.
SolidCraft accepts the extra text files (`plugin check` on the zip: no problems; `plugin test` on the zip installs it in a
scratch folder and runs every entry).

**Line endings.** `.gitattributes` stores and checks out text with LF everywhere and marks the component, the zip, the
`.sc` fixture and the images as binary. `plugin.json` must keep its exact bytes: the approval hash covers them and the
native tests read the file. A checkout with CRLF would change its bytes and therefore the approval hash of a build made from
that checkout.

## Release checklist

1. Bump the version where it lives: `VERSION` in `tools/make_manifest.py` and `version` in `first-gear-maker-src/Cargo.toml`.
   Add the release to `CHANGELOG.md`, and update the "SolidCraft versions" table in `README.md`.
2. `./build.ps1 -Test` (all native tests, `plugin check` with no problems, every real-host case). It writes
   `dist/first-gear-maker-<version>.zip`, prints its SHA-256 and writes `solidcraft-workshop.json`.
3. `python tools/make_workshop.py --strict` (every image present), `python tools/find_japanese.py` (0 lines).
4. Commit, including the regenerated `first-gear-maker/` package and `solidcraft-workshop.json`.
5. Tag `v<version>` and push it; create the GitHub release for the tag with the zip attached. Check that the SHA-256 GitHub
   shows for the asset is the one the build printed. For the notes, pass only the release's section of `CHANGELOG.md`
   (0.1.1 did: `awk '/^## <version>/{f=1;next} /^## /{f=0} f' CHANGELOG.md > notes.md`, then `--notes-file notes.md`).
6. On https://workshop.solidcraft.io/publish, publish (or update) the listing from the repository. Processing takes some
   minutes; check `latestVersion` in `https://workshop.solidcraft.io/api/items/at/plugin/ooishoo/first-gear-maker`.

### First publication (commands for a person to run)

From the repository root, after step 3 above, with `git` and the GitHub CLI `gh` signed in as `ooISHoo`:

```powershell
git init -b main
git add .
git commit -m "First Gear Maker 0.1.0"
gh repo create ooISHoo/solidcraft-first-gear-maker --public --source . --push --description "Involute gears and a center distance calculator for SolidCraft"
git tag v0.1.0
git push origin v0.1.0
gh release create v0.1.0 dist/first-gear-maker-0.1.0.zip --title "First Gear Maker 0.1.0" --notes-file CHANGELOG.md
```

Then sign in on https://workshop.solidcraft.io/publish and publish from `ooISHoo/solidcraft-first-gear-maker`.

## Open questions

- Whether `generators` is the best category, and the slug of "Mechanical" if that fits better.
- Limits on the summary length, the number of tags and image sizes (120 characters, six tags and images up to
  1680 x 640 were accepted).
- Where the Workshop takes a version's changelog from (the API's `changelog` was empty for 0.1.1; see Status).
- Installing from the listing ("Open in SolidCraft", Download) has not been tried.
- Whether `--notes-file CHANGELOG.md` should be only the section of the release (0.1.1 used only its section; see the release checklist).
