"""Writes solidcraft-workshop.json, the SolidCraft Workshop listing file, at the repository root.

The version, the permissions and the release asset's name come from first-gear-maker/plugin.json
and tools/package.py, so the listing cannot drift from the package. The permissions are
`commands:<group>` for each prefix of the commands in `runtime.commands` (the form the published
listings use; doc/10-publishing.md), plus a name for each manifest capability in CAPABILITY_PERMISSIONS. The tool also checks the listed files: every `path` must
exist and be a PNG, JPEG or WebP by its magic bytes.

    python tools/make_workshop.py            write the file and check it
    python tools/make_workshop.py --strict   also fail on a missing image (before a release)

The Workshop's file format is known only from published examples; see doc/10-publishing.md.
"""
import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import package  # noqa: E402  (same folder)

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
OUT = os.path.join(ROOT, "solidcraft-workshop.json")

SUMMARY = ("Involute spur, helical, herringbone, internal, rack, bevel, worm and worm wheel gears, "
           "and a center distance calculator.")
TAGS = ["gears", "involute", "helical", "bevel", "worm", "3d-printing"]
# The listing card first (1280x640, made separately), then the screenshots.
IMAGES = ["doc/workshop/card.png", "doc/images/dialog-preview.jpg", "doc/images/placement-on-boss.jpg",
          "doc/images/center-distance-dialog.jpg", "doc/images/gears.png"]
# Images that may still be missing while the listing is prepared; reported, not fatal, unless --strict.
MAY_BE_MISSING = {"doc/workshop/card.png"}
# Manifest capabilities that grant more than commands, and the permission the listing names for each. The Workshop
# calls per-user settings (`user-storage@0.1`) `settings` ("Read and change application settings"); a published plugin
# with that capability lists it so (doc/10-publishing.md). The design storage (`storage@0.1`) shows as `commands:storage`.
CAPABILITY_PERMISSIONS = {"user-storage@0.1": "settings"}


def image_kind(path):
    with open(path, "rb") as fh:
        head = fh.read(12)
    if head.startswith(b"\x89PNG\r\n\x1a\n"):
        return "png"
    if head.startswith(b"\xff\xd8\xff"):
        return "jpeg"
    if head[:4] == b"RIFF" and head[8:12] == b"WEBP":
        return "webp"
    return None


def listing():
    with open(os.path.join(ROOT, "first-gear-maker", "plugin.json"), encoding="utf-8") as fh:
        manifest = json.load(fh)
    groups = sorted({c.split(".")[0] for c in manifest["runtime"]["commands"]})
    return {
        "schema": 1,
        "id": manifest["id"],
        "name": manifest["name"],
        "kind": "plugin",
        "version": manifest["version"],
        "licence": "MIT",
        "min_app_version": manifest["min_host_version"],
        "summary": SUMMARY,
        "description": "README.md",
        "category": "generators",
        "tags": TAGS,
        "permissions": ["commands:" + g for g in groups]
                       + [CAPABILITY_PERMISSIONS[c] for c in manifest["capabilities"] if c in CAPABILITY_PERMISSIONS],
        "files": [{"asset": package.zip_name(manifest["version"]), "role": "package"}]
                 + [{"path": p, "role": "image"} for p in IMAGES],
    }


def check(data, strict):
    problems, notes = [], []
    if len(data["summary"]) > 120:
        problems.append("the summary is %d characters (keep it to about 120)" % len(data["summary"]))
    if data["files"][0]["asset"] != package.zip_name():
        problems.append("the asset name does not match the zip tools/package.py writes")
    if not os.path.exists(os.path.join(ROOT, data["description"])):
        problems.append("the description file %s is missing" % data["description"])
    for f in data["files"][1:]:
        path = os.path.join(ROOT, f["path"])
        if not os.path.exists(path):
            msg = "%s is missing" % f["path"]
            if f["path"] in MAY_BE_MISSING and not strict:
                notes.append(msg + " (to be added before the release)")
            else:
                problems.append(msg)
            continue
        kind = image_kind(path)
        ext = os.path.splitext(path)[1].lower().lstrip(".")
        if kind is None:
            problems.append("%s is not a PNG, JPEG or WebP file" % f["path"])
        elif {"jpg": "jpeg"}.get(ext, ext) != kind:
            problems.append("%s is a %s file with the wrong extension" % (f["path"], kind))
    return problems, notes


if __name__ == "__main__":
    data = listing()
    text = json.dumps(data, indent=2, ensure_ascii=True) + "\n"
    with open(OUT, "w", encoding="ascii", newline="\n") as fh:
        fh.write(text)
    problems, notes = check(data, "--strict" in sys.argv)
    for n in notes:
        print("note: " + n)
    if problems:
        raise SystemExit("solidcraft-workshop.json: " + "; ".join(problems))
    print("solidcraft-workshop.json: version %s, %d permissions, asset %s" % (data["version"], len(data["permissions"]), data["files"][0]["asset"]))
