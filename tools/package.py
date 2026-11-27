"""Zips the package for Preferences > Plugins > Install plugin... and for the GitHub release:
dist/first-gear-maker-<version>.zip, the version read from first-gear-maker/plugin.json.

Holds plugin.json, the component, the icons, the licence and the third-party notices, all under
one top-level folder `first-gear-maker/`; the tests folder is left out. Written with Python so
that entry names use forward slashes and the archive is the same on every run. Prints the
archive's SHA-256, which GitHub lists for a release asset.

    python tools/package.py
"""
import hashlib
import json
import os
import zipfile

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
PACKAGE = os.path.join(ROOT, "first-gear-maker")
DIST = os.path.join(ROOT, "dist")
# Files from the repository root that travel inside the package folder.
EXTRA = ["LICENSE", "THIRD_PARTY_NOTICES.md"]


def version():
    with open(os.path.join(PACKAGE, "plugin.json"), encoding="utf-8") as fh:
        return json.load(fh)["version"]


def zip_name(v=None):
    """The archive's file name, also the Workshop asset name (tools/make_workshop.py)."""
    return "first-gear-maker-%s.zip" % (v or version())


def files():
    """(name inside the package folder, path on disk)."""
    yield "plugin.json", os.path.join(PACKAGE, "plugin.json")
    yield "first-gear-maker.wasm", os.path.join(PACKAGE, "first-gear-maker.wasm")
    for name in sorted(os.listdir(os.path.join(PACKAGE, "icons"))):
        if name.endswith(".svg"):
            yield "icons/" + name, os.path.join(PACKAGE, "icons", name)
    for name in EXTRA:
        yield name, os.path.join(ROOT, name)


if __name__ == "__main__":
    os.makedirs(DIST, exist_ok=True)
    name = zip_name()
    out = os.path.join(DIST, name)
    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as z:
        for rel, path in files():
            info = zipfile.ZipInfo("first-gear-maker/" + rel, date_time=(2026, 1, 1, 0, 0, 0))
            info.compress_type = zipfile.ZIP_DEFLATED
            info.external_attr = 0o644 << 16
            with open(path, "rb") as fh:
                z.writestr(info, fh.read())
    with open(out, "rb") as fh:
        digest = hashlib.sha256(fh.read()).hexdigest()
    print("dist/%s: %d bytes" % (name, os.path.getsize(out)))
    print("sha256 %s  %s" % (digest, name))
