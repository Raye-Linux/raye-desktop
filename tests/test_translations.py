#!/usr/bin/python3
"""Every text of ours is in every translation, and nothing else is.
  test_translations.py <raye-desktop folder>"""
import pathlib
import re
import sys

root = pathlib.Path(sys.argv[1])
texts = {t for f in (root / "host").rglob("*") if f.suffix in (".qml", ".cpp") for t in re.findall(r'i18nd\("raye_desktop", "([^"]+)"', f.read_text())}
files = sorted((root / "po").glob("*/raye_desktop.po"))
wrong = [] if files and texts else ["no texts or no translations found"]
for file in files:
    there = dict(re.findall(r'^msgid "(.+)"\nmsgstr "(.*)"', file.read_text(), re.M))
    wrong += [f"{file.parent.name}: {t!r} is not translated" for t in sorted(texts) if not there.get(t)]
    wrong += [f"{file.parent.name}: {t!r} is not used" for t in sorted(set(there) - texts)]
print("\n".join(wrong) or f"{len(texts)} texts, {len(files)} languages")
sys.exit(bool(wrong))
