#!/usr/bin/python3
"""Our shell and the interface of raye-shell it depends on agree. The list is
raye-shell's own, copied: shell/lib/data/desktop-api in raye-theme.
  test_shell_api.py <raye-desktop folder> [the list of an installed raye-shell]"""
import pathlib
import re
import sys

root = pathlib.Path(sys.argv[1])
copy = root / "tests/raye-shell-api"
qml = {file.name: re.sub(r"(?<!:)//.*", "", file.read_text()) for file in sorted((root / "host/qml").glob("*.qml"))}
wrong = []


def read(file):
    number, give, ask = None, {}, {}
    for line in file.read_text().splitlines():
        kind, *rest = line.split() or [""]
        if kind == "interface":
            number = rest[0]
        elif kind in ("give", "ask"):
            (give if kind == "give" else ask)[rest[0]] = set(rest[1:])
    return number, give, ask


number, give, ask = read(copy)
control = (root / "debian/control").read_text()
if re.findall(r"raye-shell-api-(\d+)", control) != [number]:
    wrong.append(f"debian/control does not depend on raye-shell-api-{number}")

# the options, tokens and helpers: Name.something
types = {pathlib.Path(file).stem.lower(): names for file, names in give.items() if file.startswith("lib/")}
for file, text in qml.items():
    for name, what in re.findall(r"\b(ShellSettings|ShellTokens|Launcher|ActiveOutput|Motion)\.(\w+)", text):
        if what not in types[name.lower()]:
            wrong.append(f"{file} uses {name}.{what}: not in the list")
    if re.search(r"""Launcher\.invokeShortcut\(\s*["']kwin["']""", text):
        wrong.append(f"{file} requests a shortcut unavailable on labwc")
    # the views, by file
    for applet, view in re.findall(r'Views\.url\("([\w.]+)", "([\w./]+)"\)', text):
        if f"plasmoids/{applet}/contents/ui/{view}" not in give:
            wrong.append(f"{file} loads {applet}/{view}: not in the list")

# what the views ask of us
ours = {"org.raye.taskbar": "TaskController.qml", "org.raye.clock": "CentrePopup.qml"}
for folder, names in ask.items():
    file = ours[folder.split("/")[1]]
    have = set(re.findall(r"^\s*(?:(?:readonly )?property \w+|function) (\w+)", qml[file], re.M))
    wrong += [f"{file} lacks {name}, which {folder} asks for" for name in sorted(names - have) if not name.endswith("?")]

# a raye-shell on this machine with the same number has the same names
if len(sys.argv) > 2:
    there, given, asked = read(pathlib.Path(sys.argv[2]))
    if there == number:
        wrong += [f"installed raye-shell: {file} lacks {names - given.get(file, set())}"
                  for file, names in give.items() if file not in given or names - given[file]]
        wrong += [f"installed raye-shell: {folder} asks for {names - ask.get(folder, set())}"
                  for folder, names in asked.items() if names - ask.get(folder, set())]

print("\n".join(wrong) or f"interface {number}: complete")
sys.exit(bool(wrong))
