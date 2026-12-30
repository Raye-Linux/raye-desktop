#!/usr/bin/env python3
"""Every C++ class the QML files call by name is registered for QML."""
# SPDX-License-Identifier: GPL-3.0-or-later
import pathlib
import re
import sys

host = pathlib.Path(sys.argv[1]) / "host"
known = {}
for header in host.glob("*.h"):
    for name, body in re.findall(r"^class (\w+)[^;{]*\{(.*?)^\};", header.read_text(), re.M | re.S):
        known[name] = "QML_ELEMENT" in body
missing = []
for qml in sorted((host / "qml").rglob("*.qml")):
    for number, line in enumerate(qml.read_text().splitlines(), 1):
        for name in re.findall(r"(?<![\w.])([A-Z]\w*)\.\w", line.split("//")[0]):
            if known.get(name) is False:
                missing.append(f"{qml.name}:{number}: {name} is not registered for QML")
if not known:
    missing.append("no classes found")
print("\n".join(missing) or "ok")
sys.exit(bool(missing))
