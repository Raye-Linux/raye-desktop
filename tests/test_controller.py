#!/usr/bin/python3
"""Raye's taskbar views, installed by raye-shell, find in our TaskController
all they ask of a controller.
  test_controller.py <TaskController.qml> <org.raye.taskbar/contents/ui>"""
import pathlib
import re
import sys

ours = pathlib.Path(sys.argv[1]).read_text()
have = set(re.findall(r"^    (?:readonly )?(?:property \w+|function) (\w+)", ours, re.M))
asked = {}
for file in sorted(pathlib.Path(sys.argv[2]).iterdir()):
    if file.suffix not in (".qml", ".js") or file.name == "main.qml":
        continue  # main.qml holds Plasma's own controller
    text = file.read_text()
    names = re.findall(r"\bcontroller\.(\w+)", text) + re.findall(r'\bonWindow\([^,]+, "(\w+)"\)', text)
    # asked for only when it is there
    names = set(names) - set(re.findall(r"typeof [\w.]*controller\.(\w+)", text))
    for name in names:
        asked.setdefault(name, file.name)
missing = {name: file for name, file in asked.items() if name not in have}
if len(asked) < 10:
    sys.exit(f"only {len(asked)} calls found: the views changed shape")
for name, file in sorted(missing.items()):
    print(f"{file} asks for controller.{name}: not in TaskController.qml")
sys.exit(bool(missing))
