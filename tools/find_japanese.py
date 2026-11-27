"""Lists every line of the project that still holds Japanese text.

The plugin's UI text, documents and comments are all English; this is the check.
Exits with 1 when it finds any.

    python tools/find_japanese.py
"""
import os
import re
import sys

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
# CJK punctuation, kana, ideographs and full-width forms, written as code points so that this
# file passes its own check.
RANGES = [(0x3000, 0x30FF), (0x3400, 0x9FFF), (0xFF00, 0xFFEF)]
JAPANESE = re.compile("[%s]" % "".join("%s-%s" % (chr(a), chr(b)) for a, b in RANGES))
TEXT = (".rs", ".py", ".json", ".ps1", ".toml", ".md", ".wit", ".svg")
SKIP_DIRS = {"target", ".git", "__pycache__", "dist"}

found = 0
for folder, dirs, files in os.walk(ROOT):
    dirs[:] = [d for d in dirs if d not in SKIP_DIRS]
    for name in sorted(files):
        if not name.endswith(TEXT):
            continue
        path = os.path.join(folder, name)
        with open(path, encoding="utf-8") as fh:
            for number, line in enumerate(fh, 1):
                if JAPANESE.search(line):
                    found += 1
                    shown = line.strip()[:200].encode("ascii", "backslashreplace").decode()
                    print("%s:%d: %s" % (os.path.relpath(path, ROOT), number, shown))
print("%d line(s) with Japanese text" % found)
sys.exit(1 if found else 0)
